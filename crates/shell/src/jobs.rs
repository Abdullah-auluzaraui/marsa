//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use smooth_core::agents::Agent;
use smooth_core::color::Color;
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::gear::Gear;
use smooth_core::i18n::tr;
use smooth_core::i18n::Tongue;
use smooth_core::ics::{self, Event};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, Picture, StashKind};
use smooth_core::usage::{self, Plan};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    Key(os::keys::Key),
    Track(Option<os::media::Track>),
    /// A better cover: the app, the title, and what was found.
    Cover(String, String, Pixels),
    /// The words of a song, as far as they were found.
    Lyrics(smooth_core::lyrics::Song, smooth_core::lyrics::Found),
    /// The tab a song comes from, found out while it plays: the app, the title and the tab.
    Heard(String, String, os::tabs::Tab),
    /// The page of the music should close, but it could be any of these.
    Doubtful(Vec<os::tabs::Tab>),
    /// Where to go for the music: a window, or some tabs to choose from.
    Source(Result<isize, Vec<os::tabs::Tab>>),
    Levels([f32; os::audio::BANDS]),
    Sound(os::audio::Sound),
    Net(os::net::Net),
    Discord(os::discord::Report),
    /// What is being downloaded, and what has just arrived.
    Downs((Vec<smooth_core::downs::Down>, Vec<String>)),
    Screens(Vec<os::power::Screen>),
    InUse(os::privacy::InUse),
    Notes(os::notify::Event),
    /// From this mailbox.
    Mail((String, os::mail::News)),
    Tray(os::tray::Event),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(String, Option<Pixels>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>),
    /// What is pinned to the taskbar: the id and the program.
    Pins(Vec<(String, String)>),
    StartPins(Vec<String>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    Files(String, Vec<os::files::Hit>),
    /// What money is worth.
    Rates(Option<smooth_core::currency::Rates>),
    Weather(Option<Weather>),
    Towns(Vec<Town>),
    Events(Vec<Event>),
    Github(Vec<(Date, u8, u32)>),
    Limits(Vec<Plan>, Found),
    /// Batteries of wireless devices.
    Gear(Vec<Gear>),
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    Updated(Result<(), String>),
    /// The threads of T3 Code, if they could be read.
    Agents(Option<Vec<Agent>>),
    /// A small picture of the desktop, its colour, and blurred ones for glass, by screen.
    Wallpaper(Pixels, Option<Color>, Vec<(isize, Pixels)>),
    Wallpapers(Vec<String>),
    /// Another picture on the desktop.
    NewWallpaper(()),
    /// Something about the shortcuts in the Start menu is different.
    Relinked(()),
    ChosenIcon(String, String),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<String>);
impl Loader {
    pub fn new(link: &Link) -> Loader {
        let (tx, rx) = channel::<String>();
        let rx = Arc::new(Mutex::new(rx));
        crate::icons::open();
        for _ in 0..4 {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || loop {
                let Ok(key) = rx.lock().unwrap().recv() else { return };
                let p = crate::icons::load(&key);
                link.send(Msg::Icon(key, p));
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String) {
        let _ = self.0.send(key);
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<()> {
    let (tx, rx) = channel::<()>();
    let link = link.clone();
    thread("clipboard", move || {
        while rx.recv().is_ok() {
            // Of several in a row only the last is still there.
            while rx.try_recv().is_ok() {}
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let plain = |kind| Some(Copied { kind, picture: None, small: None });
            let c = os::clipboard::read(0).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, &from),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), &from),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, from: &str) -> Option<Copied> {
    let shot = is_shot(from, os::keys::since_snip());
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = match Some(old).filter(|o| o.exists()).or_else(there) {
        Some(p) => p,
        None => {
            std::fs::create_dir_all(&own).ok()?;
            let what = if shot { tr("Screenshot") } else { tr("Picture") };
            let path = own.join(format!("{what} {}.png", date::stamp(os::util::local_now())));
            match png {
                Some(b) => smooth_core::store::write_atomic(&path, b).ok()?,
                None => os::image::save_png(&path, p).ok()?,
            }
            path
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

/// Measures the computer when asked: `Some(true)` also lists what takes the most memory, `Some(false)` processor.
pub fn stats(link: &Link) -> Sender<Option<bool>> {
    let (tx, rx) = channel::<Option<bool>>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut top) = rx.recv() {
            while let Ok(t) = rx.try_recv() {
                top = t;
            }
            let now = s.sample();
            link.send(Msg::Stats(now, top.map(|m| s.top(6, m))));
        }
    });
    tx
}

pub fn apps(link: &Link) {
    let link = link.clone();
    thread("apps", move || {
        let was = kept_apps();
        let bar = os::apps::taskbar_pins();
        link.send(Msg::Pins(bar.clone()));
        let mut v = os::apps::installed();
        for g in os::apps::steam() {
            // Steam puts shortcuts of its own into the Start menu.
            if !v.iter().any(|a| a.name == g.name) {
                v.push(g);
            }
        }
        v.sort_by_key(|a| a.name.chars().flat_map(|c| smooth_core::search::fold(c).to_lowercase()).collect::<String>());
        link.send(Msg::Apps(v.clone()));
        let pins = ask("powershell.exe".as_ref(), &["-NoProfile", "-NonInteractive", "-Command", START_PINS]).map(|l| os::apps::start_pins(&l, &v));
        // An older Windows cannot tell.
        let pins = pins.filter(|p| !p.is_empty());
        if let Some(p) = &pins {
            link.send(Msg::StartPins(p.clone()));
        }
        let now = (v, bar, pins.unwrap_or_else(|| was.2.clone()));
        if now != was {
            let _ = smooth_core::store::save(&data_dir().join("apps.json"), &now);
        }
    });
}
/// All apps, the pins of the taskbar with their programs, and those of the Start menu, as they were last time. Good enough
/// until Windows has been asked, which takes seconds right after signing in.
pub fn kept_apps() -> (Vec<os::apps::App>, Vec<(String, String)>, Vec<String>) {
    smooth_core::store::load(&data_dir().join("apps.json"))
}
/// Look at the icons again, when there is nothing better to do.
pub fn icons(link: &Link, keys: Vec<String>) {
    let link = link.clone();
    thread("icons", move || {
        os::util::step_back();
        crate::icons::renew(keys, |k, p| link.send(Msg::Icon(k, Some(p))));
    });
}
/// See whether programs were updated in place, and show the icons they have now.
pub fn check_icons(link: &Link, keys: Vec<String>) {
    let link = link.clone();
    thread("new icons", move || crate::icons::check(keys, |k, p| link.send(Msg::Icon(k, Some(p)))));
}
/// Windows gives the pins of its Start menu to nothing but this command, and only into a file.
const START_PINS: &str = "$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$f = Join-Path $env:TEMP \"marsa-start-$PID.json\"
try {
    Export-StartLayout -Path $f
    foreach ($p in (Get-Content -LiteralPath $f -Raw -Encoding UTF8 | ConvertFrom-Json).pinnedList) {
        [Environment]::ExpandEnvironmentVariables([string]$p.packagedAppId + $p.desktopAppId + $p.desktopAppLink)
    }
} finally { Remove-Item -LiteralPath $f -ErrorAction Ignore }";
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
/// Remember the tab while the song is playing: many pages take the title away once it is paused.
pub fn hear(link: &Link, app: String, title: String, windows: Vec<isize>) {
    let link = link.clone();
    thread("hear", move || {
        // The page needs a moment to change its title.
        std::thread::sleep(Duration::from_millis(1500));
        let mut all = os::tabs::list(&windows);
        let names: Vec<&str> = all.iter().map(|t| t.name.as_str()).collect();
        if let [i] = smooth_core::tabs::known(&names, &title, true)[..] {
            link.send(Msg::Heard(app, title, all.swap_remove(i)));
        }
    });
}
/// Look for the music in `windows`, the last used one first. `heard`: the tab remembered for this app, and whether for this very song.
pub fn source(link: &Link, title: String, playing: bool, windows: Vec<isize>, heard: Option<(os::tabs::Tab, bool)>) {
    let link = link.clone();
    thread("source", move || {
        let all = os::tabs::list(&windows);
        let is_heard = |t: &os::tabs::Tab| heard.as_ref().is_some_and(|h| h.0.id == t.id);
        let known = all.iter().find(|t| is_heard(t) && heard.as_ref().is_some_and(|h| h.1)).cloned();
        let names: Vec<&str> = all.iter().map(|t| t.name.as_str()).collect();
        let found = match known {
            Some(t) => vec![t],
            None => {
                let v: Vec<_> = smooth_core::tabs::likely(&names, &title, playing).into_iter().map(|i| all[i].clone()).collect();
                v.iter().find(|t| is_heard(t)).cloned().map_or(v, |t| vec![t])
            }
        };
        match &found[..] {
            [t] => {
                os::tabs::turn_to(t);
                link.send(Msg::Source(Ok(t.window)));
            }
            [_, _, ..] if found.len() <= 6 => link.send(Msg::Source(Err(found))),
            // Better the window alone than a wrong tab.
            _ => link.send(Msg::Source(Ok(windows[0]))),
        }
    });
}
/// Held while a page is being closed. A second click meanwhile would look again, and find another page.
struct Closing;
static CLOSING: AtomicBool = AtomicBool::new(false);
impl Closing {
    fn begin() -> Option<Closing> {
        (!CLOSING.swap(true, SeqCst)).then_some(Closing)
    }
}
impl Drop for Closing {
    fn drop(&mut self) {
        CLOSING.store(false, SeqCst);
    }
}
/// Close the page the music comes from. `back` is the window to return to if the browser came forward for it.
pub fn close_source(link: &Link, back: isize, title: String, playing: bool, windows: Vec<isize>, heard: Option<(os::tabs::Tab, bool)>) {
    let Some(turn) = Closing::begin() else { return };
    let link = link.clone();
    thread("close source", move || {
        let _turn = turn;
        let all = os::tabs::list(&windows);
        let names: Vec<&str> = all.iter().map(|t| t.name.as_str()).collect();
        // By the name it had then: many pages take the title away once they are paused.
        let heard = heard.filter(|(t, this)| *this && smooth_core::tabs::sure(&t.name, &title)).and_then(|h| all.iter().position(|t| t.id == h.0.id));
        match smooth_core::tabs::to_close(&names, &title, playing, heard) {
            Ok(i) => shut(&link, back, &all[i]),
            Err(v) if (1..=6).contains(&v.len()) => link.send(Msg::Doubtful(v.into_iter().map(|i| all[i].clone()).collect())),
            Err(_) => link.send(Msg::Source(Ok(windows[0]))),
        }
    });
}
pub fn close_tab(link: &Link, back: isize, tab: os::tabs::Tab) {
    let Some(turn) = Closing::begin() else { return };
    let link = link.clone();
    thread("close tab", move || {
        let _turn = turn;
        shut(&link, back, &tab);
    });
}
fn shut(link: &Link, back: isize, tab: &os::tabs::Tab) {
    if os::tabs::close(tab) {
        let front = os::wins::root_owner(os::wins::foreground());
        if front == tab.window && back != front && os::wins::exists(back) {
            os::wins::activate(back);
        }
    } else {
        // It may be asking something. Whoever wanted it closed can see to it there.
        os::tabs::turn_to(tab);
        link.send(Msg::Source(Ok(tab.window)));
    }
}
pub fn turn_to(link: &Link, tab: os::tabs::Tab) {
    let link = link.clone();
    thread("tab", move || {
        os::tabs::turn_to(&tab);
        link.send(Msg::Source(Ok(tab.window)));
    });
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
pub fn files(link: &Link, query: String) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        let hits = os::files::search(&query, 8).unwrap_or_default();
        // Something else was typed in the meantime.
        if QUERY.load(SeqCst) == turn {
            link.send(Msg::Files(query, hits));
        }
    });
}

/// Look for the cover of a song, and for the picture of the video it may be. Only its title and its artist are sent.
pub fn cover(link: &Link, app: String, title: String, artist: String) {
    let link = link.clone();
    let get = |u: &str| os::web::fetch(u, 8 << 20, |_| {}).ok();
    let decode = |b: Vec<u8>| os::image::decode(&b, 800).ok();
    thread("cover", move || {
        let (t, a) = (title.clone(), artist.clone());
        // Apple takes a second, or ten.
        let song = std::thread::spawn(move || {
            let url = format!("https://itunes.apple.com/search?media=music&entity=song&limit=10&term={}", smooth_core::search::encode(&feeds::song(&t, &a)));
            get(&feeds::cover(&os::web::get(&url).ok()?, &t, &a)?)
        });
        let url = format!("https://www.youtube.com/results?search_query={}", smooth_core::search::encode(&format!("{title} {artist}")));
        // It translates some titles to the language of the country, and now and then sends a page without data.
        let id = ["", "&hl=en"].iter().find_map(|l| feeds::video(&os::web::get(&format!("{url}{l}")).ok()?, &title, &artist));
        // The large ones are there only if the video is.
        let picture = |id: String| ["maxresdefault", "sddefault", "hqdefault"].iter().find_map(|n| get(&format!("https://i.ytimg.com/vi/{id}/{n}.jpg")));
        if let Some(p) = id.and_then(picture).and_then(decode) {
            link.send(Msg::Cover(app.clone(), title.clone(), p.without_bars()));
        }
        if let Some(p) = song.join().ok().flatten().and_then(decode) {
            link.send(Msg::Cover(app, title, p));
        }
    });
}

/// Look for the words of a song. Only its title and its artist are sent.
pub fn lyrics(link: &Link, song: smooth_core::lyrics::Song, artist: String) {
    use smooth_core::lyrics::Found;
    /// Until then the server wants to be left alone, whatever the song.
    static LATER: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    let link = link.clone();
    thread("lyrics", move || {
        // That there is no answer now and then does not mean that there are no words.
        for wait in [0, 4, 20] {
            std::thread::sleep(Duration::from_secs(wait));
            let mut failed = false;
            let (mut answers, mut found) = (vec![], None);
            for (n, q) in smooth_core::lyrics::questions(&song.title, &artist).iter().enumerate() {
                // Two answers at least, to compare the times in them.
                if n > 1 && found.is_some() {
                    break;
                }
                if LATER.lock().unwrap().is_some_and(|t| Instant::now() < t) {
                    failed = true;
                    break;
                }
                let mut later = None;
                match os::web::ask(q, &mut later) {
                    Ok(json) => answers.push(json),
                    Err(_) => failed = true,
                }
                if let Some(t) = later.and_then(|d| Instant::now().checked_add(d)) {
                    *LATER.lock().unwrap() = Some(t);
                }
                found = smooth_core::lyrics::find(&answers, &song.title, &artist, song.length);
            }
            if found.is_some() || !failed {
                return link.send(Msg::Lyrics(song, found.unwrap_or(Found::Nothing)));
            }
            // Nobody waits longer than that without a word; the last try may still bring them.
            if wait > 0 {
                link.send(Msg::Lyrics(song.clone(), Found::Silent));
            }
        }
    });
}

pub fn weather(link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let link = link.clone();
    thread("weather", move || link.send(Msg::Weather(os::web::get(&url).ok().and_then(|j| feeds::weather(&j)))));
}
/// The rates of all currencies at once, so nobody learns which of them is asked for.
pub fn rates(link: &Link) {
    let link = link.clone();
    thread("rates", move || link.send(Msg::Rates(os::web::get("https://open.er-api.com/v6/latest/USD").ok().and_then(|j| smooth_core::currency::Rates::read(&j)))));
}
pub fn towns(link: &Link, name: &str) {
    let lang = match smooth_core::i18n::tongue() {
        Tongue::English => "en",
        Tongue::Arabic => "ar",
    };
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", smooth_core::search::encode(name));
    let link = link.clone();
    thread("towns", move || link.send(Msg::Towns(os::web::get(&url).map(|j| feeds::towns(&j)).unwrap_or_default())));
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    let link = link.clone();
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = match os::web::get(u) {
                Ok(t) if t.contains("BEGIN:VCALENDAR") => {
                    let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
                    t
                }
                _ => std::fs::read_to_string(&copy).unwrap_or_default(),
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
fn age(p: &std::path::Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
}

/// Where T3 Code keeps the state of its providers, one file for each.
fn t3_files() -> Option<Vec<PathBuf>> {
    let dir = std::fs::read_dir(os::agents::root()?.join("caches")).ok()?;
    let mut v: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v)
}
pub fn agents(link: &Link) {
    let link = link.clone();
    thread("agents", move || {
        let rows = os::agents::root().and_then(|r| os::agents::read(&r));
        link.send(Msg::Agents(rows.map(|r| smooth_core::agents::agents(&r))));
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name.
pub fn limits(link: &Link, cfg: &smooth_core::config::Ai) {
    let (link, cfg) = (link.clone(), cfg.clone());
    thread("limits", move || {
        let f = claude_file();
        let mut all: Vec<Plan> = std::fs::read_to_string(&f).ok().and_then(|t| usage::claude(&t, age(&f)?)).into_iter().collect();
        if cfg.codex {
            all.extend(codex());
        }
        let files = t3_files();
        let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|f| usage::t3(&std::fs::read_to_string(f).ok()?)).collect();
        // It reads all accounts together, so one that stayed behind was removed there.
        let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
        t3.retain(|p| p.seen > newest - 86400);
        let mut found = Found { t3: files.map(|_| t3.len()), own: vec![] };
        if cfg.t3 {
            all.extend(t3);
        }
        // Starting a program for it is worth it only when nobody else has just looked.
        if cfg.claude && !all.iter().any(|p| p.id == "claude" && p.seen > os::util::now() - 600) {
            all.extend(claude());
        }
        for s in &cfg.sources {
            let own = match s.starts_with("https://") {
                true => usage::own(&fetched(s), s, os::util::now()),
                false => std::fs::read_to_string(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
            };
            found.own.push(own.len());
            all.extend(own);
        }
        all = usage::merge(all);
        // Claude and Codex first, accounts of one service together.
        let maker: Vec<String> = all.iter().map(|p| p.maker.clone()).collect();
        all.sort_by_key(|p| match p.id.as_str() {
            "claude" => 0,
            "codex" => 1,
            _ => 2 + maker.iter().position(|m| *m == p.maker).unwrap_or(0),
        });
        link.send(Msg::Limits(all, found));
    });
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == url && k.1.elapsed().as_secs() < 290) {
        return k.2.clone();
    }
    let text = os::web::get(url).unwrap_or_default();
    kept.retain(|k| k.0 != url);
    kept.push((url.into(), Instant::now(), text.clone()));
    text
}
/// Claude Code answers this one without the model; the other switches keep it light and leave no trace.
fn claude() -> Option<Plan> {
    struct Kept {
        at: Option<Instant>,
        plan: Option<Plan>,
        never: bool,
    }
    static KEPT: Mutex<Kept> = Mutex::new(Kept { at: None, plan: None, never: false });
    let mut kept = KEPT.lock().unwrap();
    if kept.never || kept.at.is_some_and(|t| t.elapsed().as_secs() < 290) {
        return kept.plan.clone();
    }
    kept.at = Some(Instant::now());
    let exe = std::env::split_paths(&std::env::var_os("PATH")?).filter(|d| d.is_absolute()).flat_map(|d| [d.join("claude.exe"), d.join("claude.cmd")]).find(|p| p.is_file())?;
    let args = ["-p", "/usage", "--output-format", "json", "--safe-mode", "--no-session-persistence", "--strict-mcp-config", "--model", "haiku", "--max-budget-usd", "0.01"];
    // Without an answer the last one stays; it says how old it is.
    if let Some(json) = ask(&exe, &args) {
        let now = os::util::now();
        match usage::claude_says(&json, now, to_local(now) - now) {
            Ok(Some(p)) => kept.plan = Some(p),
            Ok(None) => {}
            Err(usage::NotTheProgram) => kept.never = true,
        }
    }
    kept.plan.clone()
}
/// What a program prints, if it ends well within half a minute.
fn ask(exe: &std::path::Path, args: &[&str]) -> Option<String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use windows::Win32::System::Threading::CREATE_NO_WINDOW;
    let quiet = |c: &mut Command| c.current_dir(std::env::temp_dir()).stdin(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW.0).stdout(Stdio::piped()).spawn();
    let mut p = quiet(Command::new(exe).args(args)).ok()?;
    let mut out = p.stdout.take()?;
    // Read while it runs: with a full pipe it would wait for ever.
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut b = vec![];
        if out.read_to_end(&mut b).is_ok() {
            let _ = tx.send(String::from_utf8_lossy(&b).into_owned());
        }
    });
    let ok = crate::update::wait(&mut p, Duration::from_secs(30));
    if ok.is_none() {
        // It may have started others, which hold the pipe.
        let _ = quiet(Command::new("taskkill.exe").args(["/T", "/F", "/PID", &p.id().to_string()])).and_then(|mut k| k.wait());
        let _ = (p.kill(), p.wait());
        return None;
    }
    // Something it left running may still hold the pipe.
    rx.recv_timeout(Duration::from_secs(2)).ok().filter(|_| ok == Some(true))
}
/// Batteries of wireless devices. One reading at a time: a device that never answers holds up only itself.
pub fn gear(link: &Link, before: Vec<Gear>) {
    static ONE: Mutex<()> = Mutex::new(());
    let link = link.clone();
    thread("gear", move || {
        let Ok(_one) = ONE.try_lock() else { return };
        // Over before the next reading is due.
        let end = Instant::now() + Duration::from_secs(290);
        let now = smooth_gear::read(&before);
        link.send(Msg::Gear(now.clone()));
        if let Some(now) = smooth_gear::unplugged(&now, end.saturating_duration_since(Instant::now()).as_millis() as u64) {
            link.send(Msg::Gear(now));
        }
    });
}
fn codex() -> Option<Plan> {
    use std::io::{Read, Seek, SeekFrom};
    let root = PathBuf::from(std::env::var_os("USERPROFILE")?).join(r".codex\sessions");
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    let mut files: Vec<_> = days.take(6).flat_map(|d| newest(&d)).filter_map(|f| Some((age(&f)?, f))).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.iter().take(5).find_map(|(at, f)| {
        // The limits are repeated all the time, so the end of the file is enough.
        let mut f = std::fs::File::open(f).ok()?;
        let len = f.metadata().ok()?.len();
        f.seek(SeekFrom::Start(len.saturating_sub(512 << 10))).ok()?;
        let mut b = vec![];
        f.read_to_end(&mut b).ok()?;
        usage::codex(&String::from_utf8_lossy(&b), *at)
    })
}

/// `screens`: the ones that need a blurred picture, as id, x, y, width, height.
pub fn wallpaper(link: &Link, main: (i32, i32), screens: Vec<(isize, i32, i32, i32, i32)>) {
    let link = link.clone();
    thread("wallpaper", move || {
        let small = os::wallpaper::pixels(&os::wallpaper::current(main.0, main.1), 320, 180);
        let accent = smooth_core::color::accent(&small.rgba());
        let blurred = screens
            .into_iter()
            .map(|(id, x, y, w, h)| {
                let mut p = os::wallpaper::pixels(&os::wallpaper::current(x + w / 2, y + h / 2), (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(9);
                (id, p)
            })
            .collect();
        link.send(Msg::Wallpaper(small, accent, blurred));
    });
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::file() {
            link.send(Msg::ChosenIcon(id, p));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_page_closes_at_a_time() {
        let turn = Closing::begin();
        assert!(turn.is_some() && Closing::begin().is_none());
        drop(turn);
        assert!(Closing::begin().is_some());
    }
    #[test]
    fn a_program_left_behind_holds_nothing_up() {
        let cmd = std::path::Path::new("cmd.exe");
        assert_eq!(ask(cmd, &["/c", "echo", "hi"]).as_deref().map(str::trim), Some("hi"));
        assert_eq!(ask(cmd, &["/c", "exit", "3"]), None);
        let t = Instant::now();
        ask(cmd, &["/c", "start", "/b", "ping", "-n", "9", "127.0.0.1"]);
        assert!(t.elapsed() < Duration::from_secs(6));
    }
}

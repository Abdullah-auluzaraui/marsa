//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Config, Edge, Glass, Hide, Island, Lang, Look, MotionSpeed, MotionStyle, Seat, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::i18n::Tongue;
use smooth_core::lyrics::Found;
use smooth_core::mix::Mix;
use smooth_core::release::{Memory, News, Version};
use smooth_core::session::Session;
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, discord, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long the pill keeps what was paused, before it goes back to what is next.
pub const PAUSED: Duration = Duration::from_secs(120);

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    /// The words go back to the line that is sung.
    Leaf,
    Stats,
    Language,
    /// Something the pill shows has run out.
    Pill,
    Windows,
    /// Remember what is open.
    Session,
    /// Is anything covering a screen?
    Look,
    Cover,
    /// Whatever is known from last time may have changed.
    Apps,
    Icons,
    Tip,
    /// Something from another program rests on an app.
    Raise,
    /// Batteries of wireless devices.
    Gear,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    Files,
    Towns,
    Rescan,
    Weather,
    Calendars,
    Github,
    Limits,
    Agents,
    /// Is there a new version?
    Update,
    /// What an update has left behind can go.
    Clean,
    /// Somebody has been in a call, or out of it, for long enough to say so.
    Call,
    Save,
    Restyle,
    Wallpaper,
    Display,
    Trim,
    /// Nobody has fetched the password for the mailbox.
    Unlink,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Is the menu of a tray icon still open?
    Lent,
}

/// The right click on a tray icon: its program needs the keyboard for its menu, while our panel stays.
pub struct Lent {
    pid: u32,
    /// Where the icon was clicked.
    at: crate::acts::At,
    /// The program has had the keyboard, or has been ended.
    took: bool,
    /// Its menu has been seen since then.
    seen: bool,
    /// When something last happened.
    since: Instant,
}
/// How often to look, in milliseconds. Only while a program has the keyboard for its menu.
const LENT: u64 = 16;
/// How long a program may take to answer the right click. Those that do need about 30 ms.
const ANSWER: u64 = 75;
/// How long a program that quits may still pass the keyboard around.
const QUITTING: u64 = 1500;

/// What can be seen while a program has the keyboard for its menu.
#[derive(Clone, Copy, Default)]
struct Sight {
    /// The keyboard is with the program itself.
    theirs: bool,
    /// Its menu is open, or was.
    menu: bool,
    seen: bool,
    took: bool,
    /// In front is a window of an app, and it was there before.
    app: bool,
    known: bool,
    /// The user is clicking on another program. Menus answer when it is let go.
    clicking: bool,
    /// Nothing has happened for a second.
    late: bool,
}
#[derive(Debug, PartialEq)]
enum Next {
    /// The program is not done.
    Wait,
    /// Its menu is gone: the keyboard comes back to the panel.
    Back,
    /// The user has gone on to something else.
    Close,
}
fn next(s: Sight) -> Next {
    match s {
        // Its own window comes forward for good, or for a moment because it quits.
        Sight { theirs: true, menu: false, app: true, late, .. } => {
            if late {
                Next::Close
            } else {
                Next::Wait
            }
        }
        Sight { theirs: true, menu, seen, clicking, late, .. } => {
            if menu || clicking || !seen && !late {
                Next::Wait
            } else {
                Next::Back
            }
        }
        // The user clicked there, or something new was opened.
        Sight { took, app, known, clicking, .. } => {
            if !took || clicking || app && !known {
                Next::Close
            } else {
                Next::Back
            }
        }
    }
}

/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How long the pill tells who came or went, and that nobody is left: that one has a key to press.
const COMINGS: Duration = Duration::from_secs(3);
const ALONE: Duration = Duration::from_secs(8);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub net: Sender<net::Cmd>,
    pub discord: Sender<discord::Cmd>,
    pub notes: Sender<notify::Cmd>,
    pub light: Sender<power::Cmd>,
    pub stats: Sender<Option<bool>>,
    pub clips: Sender<()>,
    pub loader: Loader,
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    /// Held as long as the folder of the downloads is watched.
    downs_wanted: Option<std::sync::Arc<()>>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// The volume mixer is watched for an app that is pointed at.
    pub heeds: bool,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    passing: Option<Passing>,
    /// The tab the last song of each app came from, and its title.
    pub heard: HashMap<String, (String, os::tabs::Tab)>,
    /// Something was paused or played here, and the pointer is still there.
    pub touched: bool,
    /// The title of the window in front, as the music knows it.
    looking: String,
    /// The song whose tab was looked for last.
    listened: (String, String),
    /// Where the way to the music was asked for.
    pub asked: Option<crate::acts::At>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    pub game: bool,
    visible: bool,
    listening: bool,
    /// Somebody can see the call.
    ears: bool,
    mix: Mix,
    used: (String, i64),
    /// Up to when the calendar has been looked through for something to remind of.
    reminded: i64,
    /// What was written down when it was too late to say it ahead: that is said at its start.
    pub soon: Vec<i64>,
    /// When the exchange rates were asked for last.
    rates_at: Option<Instant>,
    /// The last notification shown, and when.
    said: (String, Instant),
    /// The mailboxes that are watched, and the one that was just added.
    mails: HashMap<String, os::mail::Watch>,
    /// The last code on offer, and when it came.
    offered: (String, Instant),
    /// The code that ran out while something covered every screen.
    missed: Option<Code>,
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    pub lent: Option<Lent>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    /// The app something is being dragged over.
    pub over: Option<String>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    /// When the last screenshot was offered.
    pub shot_at: Option<Instant>,
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    /// What was open before this session, until that is dealt with.
    pub last_session: Option<Session>,
    pub places: Vec<smooth_core::session::Place>,
    pub kept_session: bool,
    pub returning: Option<crate::session::Returning>,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let cfg = Config::load(&file("config.toml"));
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = store::load(&file("stash.json"));
        st.screen = store::load(&file("screen.json"));
        st.battery = power::battery();
        st.language = keys::language();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track)),
            net: net::start(link.post(Msg::Net)),
            discord: discord::start(link.post(Msg::Discord), file("lowered.txt")),
            notes: notify::start(link.post(Msg::Notes)),
            light: power::brightness(link.post(Msg::Screens)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            walls: HashMap::new(),
            used_up: HashMap::new(),
            agents_at: None,
            downs_wanted: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            heeds: false,
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            soft: false,
            before: 0,
            passing: None,
            heard: HashMap::new(),
            touched: false,
            looking: String::new(),
            listened: Default::default(),
            asked: None,
            active: false,
            covered: vec![],
            reached: vec![],
            revealed: None,
            game: false,
            visible: true,
            listening: false,
            ears: false,
            mix: Mix::default(),
            used: (String::new(), util::now()),
            reminded: util::local_now(),
            soon: vec![],
            rates_at: None,
            said: (String::new(), Instant::now()),
            mails: HashMap::new(),
            offered: (String::new(), Instant::now()),
            missed: None,
            failed: 0,
            tray_click: None,
            lent: None,
            starting: vec![],
            switch_all: vec![],
            over: None,
            pasting: None,
            flight: None,
            shot_at: None,
            sketch: None,
            taking: None,
            reveal: false,
            apps_at: None,
            memory: store::load(&crate::update::memory_file()),
            pins_were: vec![],
            last_session: None,
            places: vec![],
            kept_session: false,
            returning: None,
            quit: false,
        };
        (a.st.apps, a.st.shortcuts, a.st.start_pins) = jobs::kept_apps();
        a.st.taskbar_pins = a.st.shortcuts.iter().map(|p| p.0.clone()).collect();
        a.mend_pins();
        a.tidy();
        if a.st.stash.drop_written_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        a.look();
        a.windows();
        a.build()?;
        a.take_over();
        let _ = a.to.discord.send(discord::Cmd::Warn(a.st.cfg.home.unheard));
        let _ = a.to.discord.send(discord::Cmd::On(a.st.cfg.home.call));
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::wallpaper::watch(a.link.post(Msg::NewWallpaper));
        os::apps::watch_links(a.link.post(Msg::Relinked));
        a.watch_downs();
        a.watch_mail();
        // With the list from last time there is no hurry, and everything else that starts now has less to wait for.
        a.after(Tick::Apps, if a.st.apps.is_empty() { 0 } else { 8000 });
        a.after(Tick::Icons, 60_000);
        let (boot, logon) = util::logon();
        let was: Session = store::load(&file("session.json"));
        a.last_session = Some(was).filter(|s| !s.places.is_empty() && !s.same(&Session { boot, logon, places: vec![] }));
        a.later(Tick::Session, crate::session::SETTLED);
        a.st.rates = store::load(&file("rates.json"));
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Gear, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.arrived();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                self.to.loader.load(k);
            }
        }
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let bar = self.visible && !self.game && self.screens.iter().any(|s| s.side == Side::Here);
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Disk | Island::Network);
        let stats = widget.is_some_and(|i| measured(&i)) || bar && self.st.cfg.bar.order.iter().any(measured);
        if stats && !self.waiting(Tick::Stats) {
            // Real numbers as soon as possible: the processor's load needs two looks.
            self.after(
                Tick::Stats,
                if self.st.cpu.len() < 2 {
                    250
                } else if widget.is_some() {
                    1000
                } else {
                    2000
                },
            );
        } else if !stats {
            self.cancel(Tick::Stats);
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home);
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let counts = playing || self.st.track.as_ref().is_some_and(|t| t.due.is_some());
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        if let Some(left) = running {
            let up = self.st.timer.as_ref().is_some_and(|t| t.up());
            let ms = if up { 1000 - left.subsec_millis() as u64 } else { left.subsec_millis() as u64 } + 2;
            self.after(Tick::Second, if !up && (ms > 990 || left.is_zero()) { 1 } else { ms });
        } else if home && counts || self.panel() == Some(&What::Call) {
            self.after(Tick::Second, 1000);
        }
        if home && crate::views::song::large(&self.st) {
            self.lyrics();
            // The next line comes when it is sung.
            let next = self.st.track.as_ref().filter(|t| t.playing).and_then(|t| Some((t.now(), self.st.words()?))).and_then(|(now, l)| Some(l.iter().find(|l| l.0 > now)?.0 - now));
            if let Some(s) = next.filter(|s| *s < 1.0) {
                self.after(Tick::Second, (s * 1000.0) as u64 + 5);
            }
        }
        if self.ears != bar {
            self.ears = bar;
            let _ = self.to.discord.send(discord::Cmd::Watch(bar));
        }
        if self.st.call.is_some() || self.st.discord.call.is_some() {
            let h = &self.st.cfg.home;
            let mix = Mix { balance: h.balance, music: if h.quiet_music { self.st.music_programs() } else { vec![] } };
            if self.mix != mix {
                self.mix.clone_from(&mix);
                let _ = self.to.discord.send(discord::Cmd::Mix(mix));
            }
        }
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [
            self.st.volume_until,
            self.st.toast.as_ref().map(|t| t.until),
            self.st.comings.as_ref().map(|n| n.until),
            self.st.code.as_ref().map(|c| c.until),
            self.st.shot.map(|s| s.until),
            self.st.paused_until,
            self.st.back.as_ref().map(|b| b.until),
        ];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let dance = self.visible && !self.game && playing && !self.motion.reduced && (self.st.over == Some(Over::Pill) || self.screens.iter().any(|s| s.has_wave()));
        if dance != self.listening {
            self.listening = dance;
            if dance {
                audio::listen(self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                for s in &self.screens {
                    s.levels(&[0.0; 5], Duration::from_millis(250));
                }
            }
        }
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.remind();
                self.power();
                self.language();
                self.screen_time();
                if self.st.stash.forget_codes(util::now()) {
                    self.forget_pictures(vec![]);
                }
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.timer.as_ref().is_some_and(|t| !t.up() && t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                self.dirty |=
                    topic::TIMER | if self.panel() == Some(&What::Call) { topic::CALL } else { 0 } | if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home) { topic::MEDIA } else { 0 };
            }
            Tick::Leaf => {
                self.st.leaf = None;
                self.dirty |= topic::MEDIA;
            }
            Tick::Language => self.language(),
            Tick::Stats => {
                let top = match self.shown.panel.as_ref().map(|p| &p.what) {
                    Some(What::Widget(Island::Memory)) => Some(true),
                    Some(What::Widget(Island::Cpu)) => Some(false),
                    _ => None,
                };
                let _ = self.to.stats.send(top);
            }
            Tick::Pill => {
                let now = Instant::now();
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.toast = None;
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    let hidden = self.hidden();
                    self.missed = self.st.code.take().filter(|c| !c.copied && hidden);
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                self.shot_expires();
                self.back_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Session => self.session(),
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Look => {
                self.look_around();
                self.after(Tick::Look, 2000);
            }
            Tick::Cover => taskbar::cover(),
            Tick::Apps => self.refresh_apps(),
            Tick::Icons => jobs::icons(&self.link, self.icon_keys()),
            Tick::Call => {
                let was = std::mem::replace(&mut self.st.call, self.st.discord.call.clone());
                match (&was, &self.st.call) {
                    (None, Some(_)) => self.st.call_since = Instant::now(),
                    (_, None) if self.panel() == Some(&What::Call) => self.close(true),
                    _ => {}
                }
                self.dirty |= topic::CALL;
            }
            Tick::Tip => self.show_tip(),
            Tick::Raise => {
                if let Some(w) = self.over.as_ref().and_then(|id| self.st.tasks.iter().find(|t| t.id == *id)?.windows.first()) {
                    wins::raise(*w);
                }
            }
            Tick::Gear => {
                jobs::gear(&self.link, self.st.gear.clone());
                self.after(Tick::Gear, 5 * 60_000);
            }
            Tick::Unhover => {
                // Its menu reaches beyond it, so on the way there the pointer leaves the panel.
                if self.soft && self.shown.menu.is_none() {
                    self.close(false);
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.depth(s).is_some_and(|d| d <= 3)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::Rescan => {
                if matches!(self.panel(), Some(What::Quick(Quick::Wifi | Quick::Bluetooth))) {
                    let _ = self.to.net.send(net::Cmd::Scan);
                    self.after(Tick::Rescan, 10_000);
                }
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.cfg.bar.order.contains(&Island::Ai) { 60_000 } else { 600_000 });
            }
            Tick::Agents if self.st.cfg.alerts.agents != Agents::Off => {
                let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, 2000);
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Update => {
                if self.st.cfg.general.updates && !self.st.update.busy() {
                    crate::update::look(&self.link);
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Wallpaper => self.wallpaper(),
            Tick::Display => self.rebuild(),
            Tick::Unlink => {
                self.st.linking = None;
                self.dirty |= topic::VIEW | topic::PILL;
            }
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => self.tray_click = None,
            Tick::Lent => self.lent(),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                self.active = on;
                if !on && self.lent.is_some() && self.shown.panel.is_some() {
                    return self.lent();
                }
                // Clicking anywhere else closes what is open.
                if !on && !self.soft && self.shown.panel.is_some() && !matches!(self.panel(), Some(What::Switcher | What::Welcome(_))) {
                    self.close(false);
                } else if !on {
                    self.close_menu();
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.mails.values().for_each(|m| m.wake());
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                self.dirty |= topic::CLOCK;
            }
            Ev::Power => self.power(),
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.after(Tick::Cover, 1500);
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        // The second is not documented, and is the one Windows 11 sends.
        const LANGUAGE: [u32; 2] = [8, 56];
        if LANGUAGE.contains(&code) {
            // Windows says so before the window has the new one.
            return self.later(Tick::Language, 150);
        }
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            self.language();
            // Not over a menu that has just opened on top of us.
            if self.lent.is_none() && !wins::menu_open() {
                for s in &self.screens {
                    s.raise();
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// The panel stays while the program of a tray icon has the keyboard for its menu.
    pub fn lend(&mut self, pid: u32, at: crate::acts::At) {
        self.passing = None;
        self.lent = Some(Lent { pid, at, took: false, seen: false, since: Instant::now() });
        self.later(Tick::Lent, ANSWER);
    }
    /// A program is quitting. Its windows go one by one and pass the keyboard on, which is no reason to close the panel.
    pub fn keep_panel(&mut self, pid: u32, at: crate::acts::At) {
        self.passing = None;
        self.lent = self.shown.panel.is_some().then(|| Lent { pid, at, took: true, seen: false, since: Instant::now() });
        self.later(Tick::Lent, QUITTING);
    }
    fn lent(&mut self) {
        let front = wins::foreground();
        let input = self.shown.panel.as_ref().and_then(|p| self.screens.iter().find(|s| s.m.id == p.monitor)).map(|s| s.input);
        let (Some(l), Some(input)) = (self.lent.as_ref(), input) else {
            self.lent = None;
            return;
        };
        let (pid, at) = (l.pid, l.at);
        if self.screens.iter().any(|s| s.input == front) {
            if l.took {
                self.lent = None;
            } else if !wins::is_shell(pid) && !wins::menu_open() && !wins::popup_open(pid) {
                // Some programs do nothing at a right click. They can still be ended.
                self.open_menu(What::Menu(Menu::Tray(pid)), at.monitor, at.x, at.y);
            }
            return;
        }
        // Its own menu came after all.
        self.close_menu();
        let Some(l) = self.lent.as_mut() else { return };
        // Nobody has it while it changes hands.
        if front == 0 {
            return self.later(Tick::Lent, LENT);
        }
        let theirs = wins::pid(util::hwnd(front)) == pid;
        let app = wins::is_app(front);
        let menu = theirs && (wins::menu_open() || !app && wins::shows(front) || wins::popup_open(pid));
        l.took |= theirs;
        if menu {
            (l.seen, l.since) = (true, Instant::now());
        }
        let late = l.since.elapsed() > Duration::from_secs(1);
        let known = self.st.wins.iter().any(|w| w.hwnd == front);
        match next(Sight { theirs, menu, seen: l.seen, took: l.took, app, known, clicking: win::clicking_elsewhere(), late }) {
            Next::Wait => self.later(Tick::Lent, LENT),
            Next::Back => {
                win::focus(input);
                // What was chosen may still open a window.
                self.expect();
                self.later(Tick::Passing, QUITTING);
                let passing = self.passing.take();
                self.keep_panel(pid, at);
                self.passing = passing;
                tray::sweep_after(pid);
            }
            Next::Close => {
                self.lent = None;
                self.close(false);
            }
        }
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let front = wins::foreground();
        let still = front == p.holder && h != p.holder;
        // It may have taken the keyboard by itself and still be behind a game that stays above everything.
        if still || front == h {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        if keys::WIN.load(Relaxed) && keys::their_start() {
            // Perhaps the Windows key got past us because our hook is gone.
            keys::renew();
        }
        let h = wins::root_owner(wins::foreground());
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        if self.st.active != h {
            self.screen_time();
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
        let title = self.st.wins.iter().find(|w| w.hwnd == h).map(|w| w.title.as_str()).unwrap_or_default();
        if title != self.looking {
            self.looking = title.into();
            let _ = self.to.media.send(media::Cmd::Look(self.looking.clone()));
        }
    }

    pub fn message(&mut self, m: Msg) {
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Track(t) => {
                let plays = |t: &Option<media::Track>| t.as_ref().is_some_and(|t| t.playing);
                if plays(&t) {
                    st.paused_until = None;
                } else if plays(&st.track) {
                    st.paused_until = Some(Instant::now() + PAUSED);
                }
                st.track = t;
                st.renew_covers();
                self.dirty |= topic::MEDIA;
                self.clear_cover();
                self.hear();
            }
            Msg::Discord(r) => {
                let discord::Report { unheard: was, news, .. } = std::mem::replace(&mut st.discord, r);
                let news = st.discord.news.clone().filter(|n| Some(n) != news.as_ref());
                self.dirty |= topic::CALL;
                let unheard = st.discord.unheard;
                match (&st.call, &st.discord.call) {
                    (Some(_), Some(c)) => {
                        st.call = Some(c.clone());
                        self.cancel(Tick::Call);
                    }
                    (None, None) => self.cancel(Tick::Call),
                    // It shows at once, but the moment between two rooms is no news.
                    (was, _) => {
                        let ms = if was.is_none() { 0 } else { 400 };
                        if !self.waiting(Tick::Call) {
                            self.after(Tick::Call, ms);
                        }
                    }
                }
                if was != unheard {
                    self.mic_tip(unheard);
                }
                if let Some((_, n)) = news {
                    self.comings(n);
                }
            }
            Msg::Cover(app, title, p) => {
                if let Some(c) = st.clear.iter_mut().find(|c| (&c.0, &c.1) == (&app, &title)) {
                    c.2 = Some(std::sync::Arc::new(p));
                    st.renew_covers();
                    self.dirty |= topic::MEDIA;
                }
            }
            Msg::Lyrics(song, found) => {
                // An earlier search that failed says nothing about a later one that did not.
                let news = |is: &Found| found != Found::Silent || *is == Found::Looking;
                if let Some(l) = st.lyrics.iter_mut().find(|l| l.0 == song && news(&l.1)) {
                    l.1 = found;
                    self.dirty |= topic::MEDIA;
                }
            }
            Msg::Heard(app, title, tab) => drop(self.heard.insert(app, (title, tab))),
            Msg::Source(r) => self.found(r),
            Msg::Doubtful(v) => self.which(v, Menu::CloseTabs),
            Msg::Levels(v) => {
                st.levels = v;
                for s in self.screens.iter().filter(|s| s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                let st = &mut self.st;
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Mail((address, news)) => self.mail(address, news),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                self.dirty |= topic::STATS;
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.dirty |= topic::APPS | topic::SEARCH;
                self.after(Tick::Icons, 60_000);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.apps_at = None;
                self.refresh_apps();
                // Its shortcut may go a moment later, so Start has another look when it opens.
                self.apps_at = None;
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.0.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::StartPins(v) => {
                st.start_pins = v;
                crate::search::pins_changed(st);
                self.dirty |= topic::SEARCH;
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Rates(r) => {
                st.no_rates = r.is_none();
                if let Some(r) = r {
                    let _ = store::save(&file("rates.json"), &r);
                    st.rates = Some(r);
                }
                self.answer_again();
            }
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Limits(accounts, found) => {
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Gear(now) => {
                if st.gear != now {
                    st.gear = now;
                    self.dirty |= topic::POWER;
                }
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                if self.panel() != Some(&What::Update) {
                    self.say(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Downs((now, done)) => {
                if self.downs_wanted.is_none() {
                    return;
                }
                st.downs = now;
                self.dirty |= topic::PILL;
                if st.downs.is_empty() && self.panel() == Some(&What::Downs) {
                    self.close(true);
                }
                if let Some(name) = done.last().filter(|_| !self.quiet()) {
                    self.say(tr("Downloaded"), &done.join(" · "));
                    if let (Some(t), Some(dir)) = (&mut self.st.toast, os::downs::folder()) {
                        t.to = To::File(dir.join(name).to_string_lossy().into());
                    }
                }
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred) => {
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            // One change is written down in several steps.
            Msg::NewWallpaper(()) => self.after(Tick::Wallpaper, 300),
            // An installer may still be at it.
            Msg::Relinked(()) => self.after(Tick::Icons, 5000),
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Picked(p) => self.picked(p),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::speak(match cfg.general.language {
            Lang::Auto => sys.tongue,
            Lang::En => Tongue::English,
            Lang::Ar => Tongue::Arabic,
        });
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let accent = Color::parse(&cfg.look.accent).unwrap_or(self.st.accent);
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: !sys.animations,
        };
        self.st.pal = Palette::new(dark, accent, cfg.look.tint);
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        !self.st.look.transparency || self.st.cfg.look.glass == Glass::Solid
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| self.st.cfg.look.glass == Glass::Wallpaper);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.dirty = topic::ALL;
    }
    pub fn wallpaper(&self) {
        let v = if self.st.cfg.look.glass == Glass::Wallpaper { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        jobs::wallpaper(&self.link, main, v);
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        self.reserve();
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            return;
        }
        // A game may have changed the resolution itself. New windows on top of it could throw it out of full screen.
        if wins::game_running() {
            return self.after(Tick::Display, 2000);
        }
        self.start_over();
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus) = (Shown::default(), None, None, None);
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        keys::WIN.store(on && g.win_key, Relaxed);
        keys::ALT_TAB.store(on && g.alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::GAME.store(self.game, Relaxed);
        // Without the Windows key, its Start menu would open over the game, and ours with the next press.
        if on && (g.win_key || !self.game && (g.alt_tab || g.media_keys || clips)) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Hide everything for a game and leave it the keys, or come back.
    pub fn for_game(&mut self, game: bool) {
        self.game = game;
        if game {
            self.close(false);
        } else {
            keys::renew();
        }
        self.take_keys();
        for s in &self.screens {
            s.vanish(game);
        }
        self.dirty |= topic::CLOCK;
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(c.bar.hide == Hide::Covered, Relaxed);
        let on = c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial;
        for s in &mut self.screens {
            s.reserve(&self.st, on);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link);
        }
    }

    /// Everything whose icon is kept.
    fn icon_keys(&self) -> Vec<String> {
        let st = &self.st;
        let mut keys: Vec<String> = st.apps.iter().map(|a| a.id.clone()).chain(st.recent.iter().map(|r| r.1.clone())).collect();
        // Programs that are in no list, but on the bar.
        keys.extend(st.tasks.iter().map(|t| t.id.clone()).chain(crate::views::start::pinned(st)));
        keys.sort();
        keys.dedup();
        keys
    }

    /// Exchange pins that cannot be started for the apps they stand for, also where an app is hidden or has an icon of its own.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        let (hidden, icons) = (mend(&st.cfg.bar.hidden_apps), smooth_core::tasks::mend_icons(&st.cfg.bar.icons, &st.shortcuts, &apps));
        st.taskbar_pins = mend(&st.taskbar_pins);
        // The app may be open under its real name already; its button belongs where the pin is.
        st.order = mend(&st.order);
        self.set(|c| (c.bar.pins, c.bar.start_pins, c.bar.hidden_apps, c.bar.icons) = (bar, start, hidden, icons));
    }

    /// The pointer has gone elsewhere, so what the pill and the panel show may change again.
    pub fn look_away(&mut self) {
        if std::mem::take(&mut self.touched) {
            let _ = self.to.media.send(media::Cmd::Settle);
        }
    }
    /// A song has begun: see which tab it comes from, once.
    fn hear(&mut self) {
        let Some(t) = self.st.track.as_ref().filter(|t| t.playing && (&t.app, &t.title) != (&self.listened.0, &self.listened.1)) else { return };
        let song = (t.app.clone(), t.title.clone());
        let Some(id) = self.st.source() else { return };
        let windows: Vec<isize> = self.st.wins.iter().filter(|w| self.st.owner.get(&w.hwnd) == Some(&id)).map(|w| w.hwnd).collect();
        if !windows.is_empty() {
            self.listened = song.clone();
            jobs::hear(&self.link, song.0, song.1, windows);
        }
    }
    /// Look for a better cover of what is playing, once for each song.
    fn clear_cover(&mut self) {
        let st = &mut self.st;
        let Some(t) = st.track.as_ref().filter(|_| st.cfg.home.clear_covers && st.small_cover()) else { return };
        if !st.clear.iter().any(|c| (&c.0, &c.1) == (&t.app, &t.title)) {
            jobs::cover(&self.link, t.app.clone(), t.title.clone(), t.artist.clone());
            st.clear.push_back((t.app.clone(), t.title.clone(), None));
            if st.clear.len() > 8 {
                st.clear.pop_front();
            }
        }
    }
    /// Look for the words of the song that has the panel, once for each.
    fn lyrics(&mut self) {
        let st = &mut self.st;
        if let Some(t) = st.track.as_ref().filter(|_| st.asks()) {
            let song = smooth_core::lyrics::Song { app: t.app.clone(), title: t.title.clone(), length: t.duration };
            jobs::lyrics(&self.link, song.clone(), t.artist.clone());
            st.lyrics.push_back((song, Found::Looking));
            if st.lyrics.len() > 8 {
                st.lyrics.pop_front();
            }
        }
    }
    /// Have the exchange rates ready if the search is about money. They are made once a day, so they are asked for only
    /// when somebody wants to know and there are newer ones.
    pub fn rates(&mut self) {
        let st = &mut self.st;
        if !st.cfg.search.currency || st.rates.as_ref().is_some_and(|r| util::now() < r.next) || smooth_core::currency::question(st.draft(Field::Search)).is_none() {
            return;
        }
        // The server wants at most one question an hour; without any rates it is worth trying sooner.
        let rest = Duration::from_secs(if st.rates.is_some() { 3600 } else { 60 });
        if self.rates_at.is_some_and(|t| t.elapsed() < rest) {
            return;
        }
        self.rates_at = Some(Instant::now());
        st.no_rates = false;
        jobs::rates(&self.link);
    }
    /// Something the results are made of has changed while they are on the screen.
    fn answer_again(&mut self) {
        let st = &mut self.st;
        if st.draft(Field::Search).trim().is_empty() {
            return;
        }
        let files: Vec<_> = std::mem::take(&mut st.results).into_iter().filter(|h| matches!(h.icon, IconRef::File(_))).collect();
        st.results = crate::search::results(st, st.draft(Field::Search));
        st.results.extend(files);
        crate::search::sort(&mut st.results);
        st.selected = st.selected.min(st.results.len().saturating_sub(1));
        self.dirty |= topic::SEARCH;
    }
    /// Read the list of windows and match them with apps.
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let id = smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone()).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        // What was just started may have been updated while it was closed.
        let runs = |v: &[smooth_core::tasks::Task], id: &str| v.iter().any(|t| t.id == id && !t.windows.is_empty());
        let started: Vec<String> = tasks.iter().filter(|t| !t.windows.is_empty() && !runs(&st.tasks, &t.id)).map(|t| t.id.clone()).collect();
        if !started.is_empty() {
            jobs::check_icons(&self.link, started);
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        self.activated();
        self.returned();
        if self.last_session.is_none() {
            self.after(Tick::Session, 5000);
        }
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; let go of the keys during games.
    pub fn look_around(&mut self) {
        let front = wins::foreground();
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        // Start may be open over the game. Windows still says that one is running.
        let ours = self.screens.iter().any(|s| s.input == front);
        let game = self.st.cfg.games.step_aside && !ours && !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase()));
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        if game != self.game {
            self.for_game(game);
            if !game {
                self.take_over();
            }
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let full = covered.contains(&m);
            let near = self.screens.iter().any(|s| s.m.id == m && (!full || s.input == front) && self.near(s));
            let busy = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None);
            if !near && !busy {
                self.revealed = None;
                // It had stayed over a game, see `close_panel_only`. An app that is being started gets the keyboard instead.
                if full && ours && self.passing.is_none() && wins::exists(self.before) {
                    wins::activate(std::mem::take(&mut self.before));
                }
            } else {
                self.after(Tick::Look, 400);
            }
        }
        self.covered = covered;
        if self.missed.is_some() && !self.hidden() {
            // Most codes are good for ten minutes.
            if let Some(c) = self.missed.take().filter(|c| c.since.elapsed() < Duration::from_secs(600) && self.st.code.is_none()) {
                self.st.code = Some(Code { until: Instant::now() + CODE, ..c });
                self.dirty |= topic::PILL;
            }
        }
        self.aside();
    }
    /// Nobody can see the pill.
    fn hidden(&self) -> bool {
        self.screens.iter().all(|s| self.covered.contains(&s.m.id))
    }
    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id);
            self.screens[n].keep_off(&self.st, full);
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // The card of a screenshot is the pill still, and the rest of the bar stays away.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot || panel.is_none() && menu,
                middle: panel == Some(true) || cargo,
                news: pointed || shot || self.news(full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume is.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        st.volume_until.is_some_and(|t| t > now) || !full && (shot || st.toast.as_ref().is_some_and(|t| t.until > now) || code || st.back.is_some())
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 80.0 * s.scale)
    }

    fn power(&mut self) {
        let b = power::battery();
        if b != self.st.battery {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
    }
    fn language(&mut self) {
        let l = keys::language();
        if l != self.st.language {
            self.st.language = l;
            self.dirty |= topic::KEYS;
        }
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            What::Widget(i) => self.st.cfg.bar.host(*i),
            What::Weather | What::Calendar | What::Quick(_) => Island::Status,
            What::Windows(_) => Island::Apps,
            What::Timer if self.st.twin() == Some(Twin::Timer) => Island::Twin,
            What::Downs if self.st.twin() == Some(Twin::Downs) => Island::Twin,
            What::Call => Island::Twin,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            s.island(island).or_else(|| s.island(Island::Pill))
        });
        let fresh = self.panel() != Some(&what);
        let flows = self.panel().is_some_and(|p| crate::views::flows(&self.st, p, &what));
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)), over: false });
        self.passing = None;
        self.shown.tip = None;
        self.st.aim = "";
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh || was {
            let mut top = std::mem::take(&mut self.st.top);
            self.prepare(&what);
            if flows {
                // Good enough until the next look, and better than an empty list for a moment.
                match what {
                    What::Widget(Island::Cpu) => top.sort_by(|a, b| b.cpu.total_cmp(&a.cpu)),
                    _ => top.sort_by_key(|p| std::cmp::Reverse(p.memory)),
                }
                self.st.top = top;
            }
        }
        self.dirty |= topic::VIEW;
        if what != What::Switcher && !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
            }
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.panel = Some(Panel { what, monitor, from, over: false });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        let watch = matches!(w, What::Quick(Quick::Sound) | What::Windows(_));
        let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        match w {
            What::Start => {
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                jobs::check_icons(&self.link, self.icon_keys());
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Mail if self.st.linking.as_ref().is_none_or(|l| l.step == Step::On) => self.set_field(Some(Field::Mail)),
            What::Home => {
                self.st.now = util::local_now();
                self.st.large = self.st.cfg.home.keep_music_size && self.st.cfg.home.large_music;
            }
            What::Calendar => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
                self.cities();
            }
            What::Quick(q) => {
                self.st.mode = power::mode();
                self.st.night = power::night();
                self.st.plans = power::plans();
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                self.cities();
                let c = &self.st.cfg;
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::Github, &c.feeds.github)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
            }
            _ => {}
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.close_menu();
        self.shown.tip = None;
        self.lent = None;
        let Some(p) = self.shown.panel.take() else { return };
        self.cancel(Tick::Unhover);
        self.look_away();
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        let _ = self.to.audio.send(audio::Cmd::Watch(false));
        self.focus = None;
        self.soft = false;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        let mine = wins::foreground();
        if back && self.before != 0 && self.screens.iter().any(|s| s.input == mine) && wins::exists(self.before) {
            wins::activate(self.before);
        }
        self.before = 0;
    }
    /// Close the panel but keep the bar, over a game too: the keyboard goes back once the pointer leaves the bar.
    pub fn close_panel_only(&mut self, monitor: isize) {
        let before = self.before;
        self.close(false);
        self.before = before;
        self.revealed = Some(monitor);
        self.look_around();
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.amiss = None;
        self.st.drafts.remove(&Field::WifiPassword);
        self.st.drafts.remove(&Field::MailKey);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
            // The panel stayed for its menu. Now it leaves, unless the next repaint finds the pointer on it.
            if self.soft {
                self.hover = None;
                self.later(Tick::Unhover, crate::input::LEAVE);
            }
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0), over: false });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                if wins::foreground() != h {
                    self.before = wins::foreground();
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        match e {
            notify::Event::Denied => self.st.notes_denied = true,
            notify::Event::All(v, new) => {
                self.st.notes_denied = false;
                self.st.notes = v;
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    self.toast(n);
                }
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // A muted app has nothing to say, except for a code: that is waited for.
        let code = self.st.cfg.alerts.codes.then(|| smooth_core::codes::find(&format!("{}\n{}", n.title, n.body))).flatten();
        if code.is_none() && self.st.cfg.alerts.muted.contains(&n.aumid) {
            return;
        }
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if let Some(d) = code {
            return self.offer_code(d, if n.title.is_empty() { n.app } else { n.title });
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.st.toast = Some(Toast { note: n, until: Instant::now() + secs, to: To::Sender });
            self.dirty |= topic::NOTES;
        }
    }
    fn offer_code(&mut self, digits: String, from: String) {
        // The same one can come twice: as mail, and as the notification of a mail program.
        const TWICE: Duration = Duration::from_secs(60);
        if [&self.st.code, &self.missed].into_iter().flatten().any(|c| c.digits == digits) || self.offered.0 == digits && self.offered.1.elapsed() < TWICE {
            return;
        }
        self.offered = (digits.clone(), Instant::now());
        self.keep(StashKind::Code { code: digits.clone(), from: from.clone() });
        self.missed = None;
        self.st.code = Some(Code { digits, from, copied: false, since: Instant::now(), until: Instant::now() + CODE });
        self.dirty |= topic::PILL;
    }
    /// Watch the mailboxes of the settings, and no others.
    fn watch_mail(&mut self) {
        let a = &self.st.cfg.alerts;
        let wanted = if a.codes { a.mail.clone() } else { vec![] };
        self.mails.retain(|a, _| wanted.contains(a));
        self.st.mail.retain(|a, _| wanted.contains(a));
        for a in wanted {
            if self.mails.contains_key(&a) || self.st.mail.contains_key(&a) {
                continue;
            }
            // The settings may have been written by hand.
            let known = smooth_core::mail::address(&a).filter(|x| *x == a).and_then(|a| smooth_core::mail::provider(&a));
            match (known, os::vault::read(&a)) {
                (Some(p), Some(k)) => drop(self.mails.insert(a.clone(), os::mail::watch(&a, k, p.server, self.link.post(Msg::Mail)))),
                _ => drop(self.st.mail.insert(a, os::mail::News::Refused)),
            }
        }
    }
    /// Here is the password for the mailbox that waits for one.
    pub fn link_mail(&mut self, key: &str) {
        let Some(a) = self.st.linking.as_ref().filter(|l| l.waits()).map(|l| l.address.clone()) else { return };
        self.st.drafts.remove(&Field::MailKey);
        if self.st.field == Some(Field::MailKey) {
            self.set_field(None);
        }
        if let Err(e) = os::vault::keep(&a, key) {
            self.act(Act::MailLink(None), self.keyboard());
            return self.say(tr("That did not work"), &e.message());
        }
        self.link_step(Step::Trying);
        self.mails.remove(&a);
        self.st.mail.remove(&a);
        if self.st.cfg.alerts.mail.contains(&a) {
            self.watch_mail();
        } else {
            self.set(|c| c.alerts.mail.push(a));
        }
    }
    /// The mailbox that is being linked has come this far.
    pub fn link_step(&mut self, step: Step) {
        let Some(l) = &mut self.st.linking else { return };
        l.step = step;
        let said = format!("{}. {}", crate::views::mail::told(l).0, l.address);
        self.later(Tick::Unlink, if step == Step::On { 12_000 } else { 10 * 60_000 });
        crate::uia::announce(self, &said);
        self.dirty |= topic::VIEW | topic::PILL;
    }
    fn mail(&mut self, address: String, news: os::mail::News) {
        use os::mail::News;
        // It may have been removed in the meantime.
        if !self.mails.contains_key(&address) {
            return;
        }
        if let News::Code { digits, from } = news {
            return self.offer_code(digits, if from.is_empty() { address } else { from });
        }
        let new = self.st.linking.as_ref().is_some_and(|l| l.step == Step::Trying && l.address == address);
        match news {
            News::On if new => self.link_step(Step::On),
            News::Refused if new => self.link_step(Step::Refused),
            News::Refused => self.say(tr("The mailbox does not take the password"), &address),
            News::Lost if new => {
                self.act(Act::MailLink(None), self.keyboard());
                self.say(tr("Out of reach; tried again by itself"), &address);
            }
            _ => {}
        }
        self.st.mail.insert(address, news);
        self.dirty |= topic::VIEW;
    }
    /// Who came to the call or left it.
    fn comings(&mut self, what: discord::News) {
        if !self.st.cfg.home.comings || self.quiet() {
            return;
        }
        let until = Instant::now() + if what == discord::News::Alone { ALONE } else { COMINGS };
        let (who, does) = crate::views::call::comings(&what);
        crate::uia::announce(self, &format!("{who} {does}"));
        self.st.comings = Some(Comings { what, until });
        self.dirty |= topic::PILL;
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, link: None };
        self.st.toast = Some(Toast { note: n, until: Instant::now() + Duration::from_secs(self.st.cfg.alerts.seconds as u64), to: To::Sender });
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                let app = self.st.app_name(&id);
                self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None });
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => {
                        self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}, {} {}", limit(w.used), tr("resets in"), smooth_core::date::span(w.resets_at - now)))
                    }
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                let mut timer = Timer { total: t.total, ends: Instant::now(), paused: t.paused.then_some(left), focus: t.focus };
                timer.resume(left);
                self.st.timer = Some(timer);
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("Marsa is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("Marsa {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// Begin or end with the downloads, as the settings say.
    fn watch_downs(&mut self) {
        self.st.downs.clear();
        self.downs_wanted = self.st.cfg.home.downloads.then(Default::default);
        if let (Some(w), Some(dir)) = (&self.downs_wanted, os::downs::folder()) {
            os::downs::watch(dir, std::sync::Arc::downgrade(w), self.link.post(Msg::Downs));
        }
        self.dirty |= topic::PILL;
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Marsa {} is here").replace("{}", &v.to_string()), tr("Click to see what is new"));
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    /// How far ahead the clocks of the chosen cities are; summer time changes that.
    fn cities(&mut self) {
        let here = util::local_now() - util::now();
        self.st.ahead = self.st.cfg.feeds.cities.iter().map(|c| smooth_platform::zones::ahead(&c.1).map_or(0, |a| a - here)).collect();
    }
    fn timer_done(&mut self) {
        let Some(t) = self.end_timer() else { return };
        if self.st.cfg.home.timer_sound {
            audio::alarm();
        }
        let len = smooth_core::date::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
    }
    /// Say what has come due in the calendar since the last look.
    fn remind(&mut self) {
        let since = std::mem::replace(&mut self.reminded, self.st.now);
        let Some(ahead) = self.st.cfg.feeds.remind.ahead() else { return };
        let all: Vec<_> = self.st.timed().collect();
        let mut due = smooth_core::remind::due(all.iter().map(|e| e.0), since, self.st.now, ahead);
        due.extend(smooth_core::remind::due(all.iter().map(|e| e.0), since, self.st.now, 0).into_iter().filter(|i| ahead > 0 && self.soon.contains(&all[*i].0)));
        let Some((start, title, place)) = due.first().map(|i| all[*i]) else { return };
        let more = if due.len() > 1 { tr("{} more").replace("{}", &(due.len() - 1).to_string()) } else { String::new() };
        let body = [self.st.clock(smooth_core::date::minutes(start)).as_str(), place, &more].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · ");
        let title = title.to_string();
        self.say(&title, &body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Calendar;
            // Whoever is not looking at the screen right now should find it there.
            t.until += Duration::from_secs(24);
        }
        if self.st.cfg.feeds.remind_sound && !self.quiet() {
            audio::reminder();
        }
    }
    /// No timer any more, and nothing to see on its panel.
    pub fn end_timer(&mut self) -> Option<Timer> {
        if self.panel() == Some(&What::Timer) {
            self.close(true);
        }
        self.dirty |= topic::TIMER;
        self.st.timer.take()
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        // Whoever turns the words off gets the cover back.
        self.st.sing &= now.home.lyrics || !was.home.lyrics;
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            // How things move, and what is said about the song, is no matter of the glass.
            let paint = |l: &Look| (l.theme, l.glass, l.tint, l.accent.clone(), l.font.clone());
            if paint(&was.look) != paint(&now.look) || was.general.language != now.general.language {
                self.after(Tick::Restyle, 25);
            }
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.all_screens != now.bar.all_screens {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.bar.reserve_space, c.bar.hide)
        };
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if was.search.currency != now.search.currency {
            self.rates();
            self.answer_again();
        }
        if was.feeds.cities != now.feeds.cities {
            self.cities();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if was.home.clear_covers != now.home.clear_covers {
            self.st.renew_covers();
            self.clear_cover();
        }
        if was.general.again != now.general.again {
            let _ = std::fs::remove_file(file("session.json"));
            self.kept_session = false;
            self.stay();
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if (was.alerts.codes, &was.alerts.mail) != (now.alerts.codes, &now.alerts.mail) {
            was.alerts.mail.iter().filter(|a| !now.alerts.mail.contains(a)).for_each(|a| os::vault::forget(a));
            self.watch_mail();
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if was.home.downloads != now.home.downloads {
            self.watch_downs();
        }
        if was.home.call != now.home.call {
            let _ = self.to.discord.send(discord::Cmd::On(now.home.call));
        }
        if was.home.unheard != now.home.unheard {
            let _ = self.to.discord.send(discord::Cmd::Warn(now.home.unheard));
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify {
            self.after(Tick::Restyle, 0);
        }
        self.dirty = topic::ALL;
    }

    /// The song takes the whole panel, or gives it back; the next time it is as it was left.
    pub fn enlarge(&mut self) {
        self.st.large ^= true;
        self.st.cfg.home.large_music = self.st.large;
        self.dirty |= topic::VIEW;
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        self.quit = true;
    }
    fn leave(&mut self) {
        self.screen_time();
        self.save();
        let _ = self.to.discord.send(discord::Cmd::On(false));
        audio::settled(Duration::from_millis(600));
        audio::stop_listening();
        keys::stop();
        tray::stop();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_panel_outlives_the_menu_of_a_tray_icon() {
        let s = Sight { theirs: true, took: true, known: true, ..Default::default() };
        assert_eq!(next(Sight { menu: true, seen: true, late: true, ..s }), Next::Wait, "its menu is open");
        assert_eq!(next(s), Next::Wait, "the menu has yet to come");
        assert_eq!(next(Sight { late: true, ..s }), Next::Back, "it never came");
        assert_eq!(next(Sight { seen: true, ..s }), Next::Back, "the menu is gone");
        assert_eq!(next(Sight { seen: true, clicking: true, ..s }), Next::Wait, "a click closed it, and shows where to in a moment");
        assert_eq!(next(Sight { seen: true, app: true, ..s }), Next::Wait, "its window comes forward, perhaps only to quit");
        assert_eq!(next(Sight { seen: true, app: true, late: true, ..s }), Next::Close, "its window stays");
        let other = Sight { theirs: false, app: true, ..s };
        assert_eq!(next(other), Next::Back, "it quit, and Windows chose who is next");
        assert_eq!(next(Sight { clicking: true, ..other }), Next::Close, "the user clicked elsewhere");
        assert_eq!(next(Sight { known: false, ..other }), Next::Close, "it opened something new");
        assert_eq!(next(Sight { took: false, ..other }), Next::Close, "the program had nothing to do with it");
    }
}

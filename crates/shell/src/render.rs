//! Draws any view into a file, without touching the screen: `smooth --render home out.png`.
//! Used to look at the interface while working on it, and for the pictures in the docs.
use crate::state::*;
use crate::ui::*;
use crate::{layout, views};
use smooth_compose::{Bitmap, Gfx, Painter};
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{rgb, Color, Palette};
use smooth_core::config::{Agents, Config, Island};
use smooth_core::date::Date;
use smooth_core::discord::{Call, News, Person};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Sky, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Note, Release, Version};
use smooth_core::removal::{Entry, Remove};
use smooth_core::stash::{Picture, Sort, StashKind};
use smooth_core::store::{OwnEvent, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;

/// `what out.png [light] [ar] [scale=1.5] [wall=picture.jpg] [accent=#rrggbb] [cover=picture.jpg]`; with an accent the
/// picture is used as it is and the bar is the one people start with, so that several views can be put back into one scene.
pub fn run(args: &[String]) -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_SINGLETHREADED)?;
        let _queue = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?;
        let has = |f: &str| args.iter().any(|a| a == f);
        let val = |f: &str| args.iter().find_map(|a| a.strip_prefix(f)?.strip_prefix('='));
        use smooth_core::i18n::Tongue;
        smooth_core::i18n::speak(if has("ar") { Tongue::Arabic } else { Tongue::English });
        let gfx = Gfx::new()?;
        let scale: f32 = val("scale").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let covered = |st: &mut State| {
            if let Some(p) = val("cover").and_then(|p| os::image::load(p, 640).ok()) {
                st.covers.insert("MSEdge".into(), Cover::new(Arc::new(p)));
            }
        };
        let mut st = demo(!has("light"), val("wall"), val("accent").and_then(Color::parse));
        covered(&mut st);
        let name = args.first().map_or("bar", |s| s.as_str());
        if name == "layers" {
            let dir = std::path::PathBuf::from(args.get(1).map_or(".", |s| s.as_str()));
            let names: Vec<_> = args[2.min(args.len())..].iter().filter(|a| *a != "light" && *a != "ar" && !a.contains('=')).collect();
            // Sharp enough to be seen from up close.
            crate::icons::SIZE.store(256, std::sync::atomic::Ordering::Relaxed);
            let picture = |f: &str| val(f).and_then(|p| os::image::load(p, 512).ok()).map(|p| Bitmap::new(p.w, p.h, p.bgra));
            let mut icons = std::collections::HashMap::from([("Notes".to_string(), picture("icon"))]);
            icons.insert(format!("{}{}", crate::icons::FACE, val("face").unwrap_or("")), picture("face"));
            let staged = || {
                let mut st = demo(!has("light"), None, val("accent").and_then(Color::parse));
                st.notes[0].face = val("face").map(|f| smooth_core::toast::Face { path: f.into(), round: true });
                covered(&mut st);
                st
            };
            return layers(&gfx, staged, icons, &dir, &names, scale);
        }
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            std::process::exit(2);
        };
        let out = args.get(1).cloned().unwrap_or("out.png".into());
        // The first pass finds out which pictures are needed.
        for _ in 0..2 {
            let (w, h, px) = paint(&gfx, &st, &list, scale)?;
            let wanted: Vec<String> = st.wanted.borrow_mut().drain().collect();
            for k in wanted {
                let i = crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra));
                st.icons.borrow_mut().insert(k, i);
            }
            os::image::save_png(std::path::Path::new(&out), &Pixels { w, h, bgra: px })?;
        }
        Ok(())
    }
}

fn pick(st: &mut State, name: &str) -> Option<Vec<What>> {
    let page = |s: &str| Page::ALL.into_iter().find(|p| format!("{p:?}").to_lowercase() == s);
    let island = |s: &str| Island::ALL.iter().copied().find(|i| format!("{i:?}").to_lowercase() == s);
    Some(vec![match name {
        "bar" => return Some(vec![]),
        "home" => What::Home,
        // The timer beside the song.
        "twin" | "timer" | "bar-twin" => {
            (st.timer, st.code) = (Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }), None);
            match name {
                "twin" => What::Island(Island::Twin),
                "timer" => What::Timer,
                _ => return Some(vec![]),
            }
        }
        // The call beside the song, whose artist gives way to the time.
        "call" | "call-quiet" | "call-muted" | "call-unheard" | "call-deaf" | "call-more" | "call-alone" | "call-timer" | "call-panel" | "call-panel-alone" | "call-panel-long" | "bar-call"
        | "bar-came" | "bar-left" | "bar-few" | "bar-alone" => {
            let person = |name: &str, muted| Person { name: name.into(), muted, deaf: false };
            let mut people = vec![person(say("Grace", "نورة"), false), person(say("Linus", "فهد"), true), Person { deaf: true, ..person("سارة", true) }];
            match name {
                "call-more" | "call-panel" => {}
                "call-alone" | "call-panel-alone" | "bar-alone" => people.clear(),
                "call-panel-long" => people.extend((0..5).map(|i| person("عبدالرحمن | Night Shift Captain of the Northern Harbour", i % 2 == 0))),
                _ => people.truncate(1),
            }
            let deaf = name == "call-deaf";
            let muted = deaf || matches!(name, "call-muted" | "call-unheard") || name == "call-panel-alone";
            (st.call, st.code) = (Some(Call { room: say("Harbour", "المرسى").into(), server: say("The Quiet Hours", "ساعات هادئة").into(), there: people.len() + 1, people, muted, deaf }), None);
            st.call_since = Instant::now().checked_sub(Duration::from_secs(754)).unwrap_or_else(Instant::now);
            st.discord.voice = !matches!(name, "call-quiet" | "call-unheard" | "call-alone" | "call-panel-alone" | "bar-alone");
            st.discord.unheard = name == "call-unheard";
            if name == "call-panel-long" {
                st.cfg.home.balance = 0.25;
            }
            if let Some(c) = st.call.as_mut().filter(|_| name == "call-panel-long") {
                (c.room, c.server, c.deaf) = ("سوالف آخر الليل | Late Night Talk Room".into(), "The Quiet Hours of the Northern Harbour".into(), true);
            }
            let sara = || "سارة".to_string();
            st.comings = match name {
                "bar-came" => Some(News::Came(vec![sara()])),
                "bar-left" => Some(News::Left(vec!["عبدالرحمن | Night Shift Captain".into()])),
                "bar-few" => Some(News::Came(vec![sara(), "Linus".into()])),
                "bar-alone" => Some(News::Alone),
                _ => None,
            }
            .map(|what| Comings { what, until: Instant::now() + Duration::from_secs(60) });
            if name == "call-timer" {
                st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true });
            }
            match name {
                "call-timer" => What::Island(Island::Pill),
                "bar-call" | "bar-came" | "bar-left" | "bar-few" | "bar-alone" => return Some(vec![]),
                "call-panel" | "call-panel-alone" | "call-panel-long" => What::Call,
                _ => What::Island(Island::Twin),
            }
        }
        // The song alone, without another one, and pointed at.
        "music" | "music-one" | "music-over" | "music-back" | "music-clip" | "music-paused" | "music-web" | "home-one" | "home-back" | "home-over" | "home-paused" => {
            st.large = name.starts_with("music");
            if let Some(t) = &mut st.track {
                if name.ends_with("one") {
                    t.sources.truncate(1);
                }
                t.music = !name.ends_with("clip");
                if name.ends_with("web") {
                    t.shuffle = None;
                }
                if name.ends_with("paused") {
                    (t.playing, t.waits) = (false, false);
                }
            }
            st.over = name.ends_with("over").then_some(Over::Cover).or(name.ends_with("back").then_some(Over::Back));
            st.on_song = st.over.is_some();
            What::Home
        }
        "music-off" | "music-looking" | "music-none" | "music-silent" | "music-instrumental" | "music-text" => {
            use smooth_core::lyrics::Found;
            (st.large, st.sing) = (true, true);
            st.cfg.home.lyrics = name != "music-off";
            let is = match name {
                "music-none" => Found::Nothing,
                "music-silent" => Found::Silent,
                "music-instrumental" => Found::Instrumental,
                "music-text" => Found::Text(
                    [
                        say("We counted every window on the pier", "عدّينا الشبابيك على طول الرصيف"),
                        say("And the harbour kept its lights on, all the way until the morning came around", "والمرسى خلّى أنواره والعة إلى أن طلع الصباح"),
                        "",
                        "Northern lights, take us home",
                        say("Nobody has to know the way", "ما يلزم أحد يعرف الطريق"),
                        "",
                    ]
                    .repeat(4)
                    .into_iter()
                    .map(String::from)
                    .collect(),
                ),
                _ => Found::Looking,
            };
            st.lyrics = [(smooth_core::lyrics::Song { app: "MSEdge".into(), title: say("Northern Lights", "أنوار المرسى").into(), length: 214.0 }, is)].into();
            What::Home
        }
        "music-words" | "music-note" | "music-latin" => {
            (st.large, st.sing) = (true, true);
            st.cfg.home.lyrics = true;
            let say = |en, ar| if name == "music-latin" { en } else { say(en, ar) };
            let lines = [
                (10.0, say("We counted every window on the pier", "عدّينا الشبابيك على طول الرصيف")),
                (if name == "music-note" { 70.0 } else { 90.0 }, ""),
                (95.0, say("And the harbour kept its lights on, all the way until the morning came around", "والمرسى خلّى أنواره والعة إلى أن طلع الصباح")),
            ];
            st.lyrics = [(
                smooth_core::lyrics::Song { app: "MSEdge".into(), title: st.track.as_ref().map_or(String::new(), |t| t.title.clone()), length: 214.0 },
                smooth_core::lyrics::Found::Lines(lines.map(|l| (l.0, l.1.into())).into()),
            )]
            .into();
            What::Home
        }
        "calendar" => What::Calendar,
        "cities" | "cities-settings" => {
            st.cfg.feeds.cities = [("Riyadh", 3), ("New York", -4), ("طوكيو", 9), ("Port-au-Prince", -9)].map(|(n, _)| (n.into(), n.into())).to_vec();
            st.ahead = [1, -6, 8, -17].map(|h| h * 3600).to_vec();
            if name == "cities" {
                What::Calendar
            } else {
                st.cfg.feeds.cities.truncate(1);
                st.zones = os::zones::all();
                st.drafts.insert(Field::City, TextBox::new("to"));
                What::Settings(Page::Feeds)
            }
        }
        "stopwatch" | "stopwatch-home" | "stopwatch-pill" => {
            st.timer = Some(Timer { total: 0, ends: Instant::now(), paused: Some(Duration::from_secs(754)), focus: false });
            (st.code, st.track) = (None, None);
            match name {
                "stopwatch" => What::Timer,
                "stopwatch-home" => What::Home,
                _ => return Some(vec![]),
            }
        }
        "downs" | "downs-pill" | "downs-twin" | "downs-many" => {
            let down = |name: &str, got: u64, speed: f64| smooth_core::downs::Down { name: name.into(), got: got << 20, speed: speed * 1048576.0 };
            st.downs = vec![down("field-recording.zip", 324, 46.2)];
            if name == "downs-many" {
                st.downs.extend([down("", 3, 0.4), down("تسجيل المحاضرة الأولى من مقرر الخوارزميات المتقدمة.mp4", 1890, 8.1)]);
            }
            st.code = None;
            if name != "downs-twin" {
                st.track = None;
            }
            match name {
                "downs-pill" | "downs-twin" => return Some(vec![]),
                _ => What::Downs,
            }
        }
        "todo" => {
            st.tab = Tab::Todo;
            What::Home
        }
        "notes" => {
            st.tab = Tab::Notes;
            What::Home
        }
        "start" => What::Start,
        s if s == "search" || s.starts_with("search:") => {
            let typed = s.strip_prefix("search:").unwrap_or("no");
            st.drafts.insert(Field::Search, TextBox::new(typed));
            st.field = Some(Field::Search);
            st.results = crate::search::results(st, typed);
            What::Start
        }
        "code" => What::Code,
        s if s.starts_with("bar-mail-") || s.starts_with("link") => {
            let step = match s.rsplit('-').next() {
                Some("key") => Step::Key,
                Some("twice") => Step::Twice,
                Some("trying") => Step::Trying,
                Some("refused") => Step::Refused,
                _ => Step::On,
            };
            let address = if s.contains("apple") { "demo@icloud.com" } else { "demo@gmail.com" };
            (st.linking, st.code) = (Some(Linking { address: address.into(), step }), None);
            if s == "link-wrong" {
                st.drafts.insert(Field::Mail, TextBox::new("demo@school.example"));
                let why = format!("{}. {}", tr("Only Gmail, iCloud and Yahoo work for now"), tr("Mailboxes of a school or a company do not"));
                st.amiss = Some(("demo@school.example".into(), why));
            }
            if s.starts_with("bar") {
                return Some(vec![]);
            }
            What::Mail
        }
        "mail" => {
            use os::mail::News;
            let all = [("demo@gmail.com", Some(News::On)), ("demo@icloud.com", Some(News::Refused)), ("demo@yahoo.com", None)];
            st.cfg.alerts.mail = all.iter().map(|a| a.0.into()).collect();
            st.mail = all.into_iter().filter_map(|(a, n)| Some((a.to_string(), n?))).collect();
            What::Settings(page("alerts")?)
        }
        "update" | "updating" | "updated" | "stuck" => {
            st.update = new_version(name != "updated");
            match name {
                "updating" => st.update.stage = Stage::Fetching(0.46),
                "stuck" => {
                    st.update.stage = Stage::Failed(format!("{} Access is denied. (os error 5)", tr("Another program, often the antivirus, is holding the file of Marsa. Try again in a minute.")))
                }
                _ => {}
            }
            What::Update
        }
        "clips" | "clips-pictures" | "clips-search" | "clips-empty" | "shot" | "pill-shot" => {
            copy(st);
            if name.ends_with("pictures") {
                st.sort = Sort::Pictures;
            }
            if name.ends_with("search") {
                st.drafts.insert(Field::Clips, TextBox::new("the"));
            }
            if name.ends_with("empty") {
                st.stash = Default::default();
            }
            st.field = Some(Field::Clips);
            st.clips = st.stash.find(st.draft(Field::Clips), st.sort);
            st.selected = st.newest();
            match name {
                "shot" => What::Shot,
                "pill-shot" => {
                    (st.track, st.code) = (None, None);
                    What::Island(Island::Pill)
                }
                _ => What::Clips,
            }
        }
        "about" => {
            st.update = new_version(true);
            What::Settings(Page::About)
        }
        "newer" => {
            st.update = new_version(true);
            What::Home
        }
        "switcher" => What::Switcher,
        "switcher-list" => {
            st.cfg.general.switcher = smooth_core::config::Switcher::List;
            What::Switcher
        }
        "windows" => What::Windows("Notes".into()),
        "windows-muted" => {
            st.sound.sessions[0].muted = true;
            st.apps.iter_mut().filter(|a| a.id == "Notes").for_each(|a| a.name = "ملاحظات Notes for work, school and home".into());
            What::Windows("Notes".into())
        }
        "carried" => What::Carried(61),
        "quick" => What::Quick(Quick::Main),
        "wifi" => What::Quick(Quick::Wifi),
        "bluetooth" => What::Quick(Quick::Bluetooth),
        // The headset says how far it is, the mouse does not.
        "quick-charging" | "bluetooth-charging" => {
            (st.gear[0].percent, st.gear[0].charging, st.gear[1].charging) = (None, true, true);
            What::Quick(if name == "quick-charging" { Quick::Main } else { Quick::Bluetooth })
        }
        "sound" => What::Quick(Quick::Sound),
        "power" => What::Quick(Quick::Power),
        "weather" => What::Weather,
        "menu" => What::Menu(Menu::App("Notes".into())),
        "menu-start" => What::Menu(Menu::StartApp("Notes".into())),
        "menu-output" => What::Menu(Menu::Output),
        "menu-song" => What::Menu(Menu::Song(crate::views::settings::goal(st, &What::Home)?)),
        "menu-power" => What::Menu(Menu::Power),
        "menu-uninstall" => What::Menu(Menu::Uninstall("Notes".into())),
        "menu-home" => What::Menu(crate::views::settings::bar_menu(st, &What::Home)),
        "menu-memory" => What::Menu(crate::views::settings::bar_menu(st, &What::Widget(Island::Memory))),
        "menu-tabs" => {
            st.tabs = ["YouTube Music", "Library | YouTube Music"].map(|n| os::tabs::Tab { window: 0, id: vec![], name: n.into() }).into();
            What::Menu(Menu::Tabs)
        }
        "menu-close-tabs" => {
            st.tabs = ["YouTube Music", "Library | YouTube Music"].map(|n| os::tabs::Tab { window: 0, id: vec![], name: n.into() }).into();
            What::Menu(Menu::CloseTabs)
        }
        "tip" => What::Tip("Visual Studio Code".into()),
        "welcome0" => What::Welcome(0),
        "welcome1" => What::Welcome(1),
        "welcome2" => What::Welcome(2),
        _ => match name.split_once('-') {
            Some(("goal", i)) => {
                let to = crate::views::settings::goal(st, &What::Widget(island(i)?))?;
                st.aim = to.row;
                What::Settings(to.page)
            }
            Some(("settings", p)) => What::Settings(page(p)?),
            Some(("widget", i)) => What::Widget(island(i)?),
            Some(("pill", mode)) => {
                if !matches!(mode, "music" | "over" | "paused") {
                    st.track = None;
                }
                let soon = Instant::now() + Duration::from_secs(60);
                match mode {
                    "toast" => st.toast = st.notes.first().map(|n| Toast { note: n.clone(), until: soon, to: To::Sender }),
                    "agent" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Question)]),
                    "agents" => st.agents = Some(vec![agent("Dark theme for the settings", Phase::Working), agent("Release notes", Phase::Working)]),
                    "remind" => {
                        let mut note = st.notes[0].clone();
                        (note.app, note.aumid, note.title, note.body) =
                            (smooth_core::APP.into(), String::new(), say("Design review", "مراجعة التصميم").into(), say("16:30 · Small room", "16:30 · القاعة الصغيرة").into());
                        st.toast = Some(Toast { note, until: soon, to: To::Calendar });
                    }
                    "code" => {}
                    "over" => st.over = Some(Over::Pill),
                    "paused" => {
                        st.paused_until = Some(soon);
                        st.track.iter_mut().for_each(|t| t.playing = false);
                    }
                    "ask" | "opening" | "back" | "partly" => {
                        let stage = [("ask", Return::Ask), ("opening", Return::Opening(2)), ("back", Return::Done(3)), ("partly", Return::Done(2))];
                        st.back = Some(Back { apps: ["MSEdge", "Notes", "Mail"].map(String::from).into(), stage: stage.iter().find(|s| mode == s.0).unwrap().1, until: soon });
                    }
                    "volume" => st.volume_until = Some(soon),
                    "timer" => st.timer = Some(Timer { total: 1500, ends: Instant::now() + Duration::from_secs(1112), paused: None, focus: true }),
                    _ => {}
                }
                st.cfg.alerts.agents = Agents::All;
                if mode != "code" {
                    st.code = None;
                }
                if mode == "next" {
                    st.events[0].start = st.now + 720;
                }
                What::Island(Island::Pill)
            }
            _ => return None,
        },
    }])
}

/// Somebody has been copying for a while; the pictures are the ones Windows comes with.
fn copy(st: &mut State) {
    let utc = os::util::now();
    let mut put = |k, ago, p| {
        st.stash.push(k, utc - ago, p);
    };
    let mut at = 86400 * 3;
    for (i, name) in [
        "Screen\\img105",
        "Wallpaper\\ThemeB\\img25",
        "Wallpaper\\ThemeC\\img30",
        "Screen\\img104",
        "Wallpaper\\ThemeD\\img33",
        "Wallpaper\\ThemeA\\img21",
        "Wallpaper\\Windows\\img19",
        "Screen\\img101",
    ]
    .into_iter()
    .enumerate()
    {
        let path = format!("C:\\Windows\\Web\\{name}.jpg");
        if let Ok(Pixels { w, h, .. }) = os::image::load(&path, 4096) {
            let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
            put(StashKind::Image(path), at, Some(Picture { w, h, bytes, shot: i % 2 == 1 }));
            at /= 3;
        }
    }
    put(StashKind::Text("#2f7cf6".into()), 400, None);
    put(
        StashKind::Text("The harbour office opens at eight. Bring the blue folder and both sets of keys, and ask for the tide table at the desk.\n\nThe boat leaves from the second pier.".into()),
        200,
        None,
    );
    put(StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), r"C:\Windows\win.ini".into()]), 120, None);
    put(StashKind::Text("https://www.rust-lang.org/learn".into()), 50, None);
    if let Some(i) = st.stash.items.iter().find(|i| i.shot()) {
        st.shot = Some(Shot { id: i.id, until: Instant::now() + Duration::from_secs(60), away: false });
    }
}

/// The parts of views, each in a file of its own and without the glass, for putting them together elsewhere.
/// `layers.json` says where everything goes. A view can have a value: `pill-volume:0.4`, `search:timer 10`.
fn layers(gfx: &Rc<Gfx>, demo: impl Fn() -> State, mut icons: std::collections::HashMap<String, Option<Rc<Bitmap>>>, dir: &std::path::Path, names: &[&String], scale: f32) -> Result<()> {
    let _ = std::fs::create_dir_all(dir);
    let sh = &gfx.shared;
    let four = |r: Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    let hex = |c: Color| serde_json::json!([c.r, c.g, c.b, c.a]);
    let mut all = serde_json::Map::new();
    for (n, full) in names.iter().enumerate() {
        let (name, value) = full.split_once(':').unwrap_or((full, ""));
        let mut st = demo();
        let Some(list) = pick(&mut st, name) else {
            eprintln!("unknown view: {name}");
            continue;
        };
        let number = value.parse::<f32>().ok();
        match (name, number) {
            ("pill-volume", Some(v)) => st.sound.volume = v,
            ("pill-timer", Some(v)) => st.timer = Some(Timer { total: 600, ends: Instant::now(), paused: None, focus: false }).map(|t| Timer { ends: t.ends + Duration::from_secs_f32(v), ..t }),
            ("switcher", Some(v)) => {
                st.selected = v as usize;
                st.switch.truncate(6);
            }
            ("search", _) if !value.is_empty() => {
                st.drafts.insert(Field::Search, TextBox::new(value));
                st.results = crate::search::results(&st, value);
                st.selected = 0;
            }
            _ => {}
        }
        let mut ctx = Ctx { apps: 10, squeezed: false, folded: None, monitor: 1, w: 1920.0, h: 1080.0 };
        let whole = list.is_empty();
        let parts: Vec<(What, Rect)> = if whole {
            layout::islands(&st, sh, &mut ctx, None).into_iter().map(|(i, r)| (What::Island(i), r)).collect()
        } else {
            let s = views::size(&st, sh, ctx, &list[0]);
            vec![(list[0].clone(), rect(0.0, 0.0, s.0, s.1))]
        };
        for (what, r) in parts {
            let key = match &what {
                What::Island(i) if whole => format!("{full}/{}", format!("{i:?}").to_lowercase()),
                _ => full.to_string(),
            };
            let file = |k: &str| format!("{n}{}{k}.png", if whole { key.rsplit('/').next().unwrap_or("") } else { "" });
            let mut out = Out::default();
            // Twice: the first time finds out which pictures are needed.
            for _ in 0..2 {
                st.icons.borrow_mut().extend(icons.clone());
                let (w, h) = ((r.w * scale).ceil() as u32, (r.h * scale).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale, |p| {
                    p.inner(rect(0.0, 0.0, r.w, r.h), |p| {
                        let mut ui = Ui::new(p, &st, ctx);
                        views::under(&mut ui, &what);
                        views::draw(&mut ui, &what);
                        out = ui.finish();
                        slides(p, &out);
                    });
                    if let Some((a, h)) = out.body {
                        p.clip(a);
                        p.inner(rect(a.x, a.y, a.w, h), |p| {
                            let mut ui = Ui::new(p, &st, ctx);
                            views::body(&mut ui, &what);
                            let o = ui.finish();
                            slides(p, &o);
                        });
                        p.unclip();
                    }
                })?;
                os::image::save_png(&dir.join(file("")), &Pixels { w, h, bgra })?;
                for k in st.wanted.borrow_mut().drain() {
                    icons.entry(k.clone()).or_insert_with(|| crate::icons::load(&k).map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                }
            }
            let mut sprites = vec![];
            for (i, s) in out.sprites.iter().enumerate() {
                let (w, h) = ((s.r.w * scale * 1.5).ceil() as u32, (s.r.h * scale * 1.5).ceil() as u32);
                let bgra = gfx.offscreen(w, h, scale * 1.5, |p| draw_sprite(p, &st.pal, &s.draw, p.area()))?;
                let name = file(&format!("-{i}"));
                os::image::save_png(&dir.join(&name), &Pixels { w, h, bgra })?;
                sprites.push(serde_json::json!({ "key": s.key, "at": four(s.r), "file": name }));
            }
            let view = serde_json::json!({
                "file": file(""), "at": four(r), "radius": views::radius(&what, r.h), "sprites": sprites,
                "ring": out.ring.map(|(r, q)| serde_json::json!([r.x, r.y, r.w, r.h, q])),
                "wave": out.wave.map(|(r, c)| serde_json::json!({ "at": four(r), "colour": hex(c) })),
                "caret": out.caret.map(four),
                "windows": out.thumbs.iter().map(|(h, r)| serde_json::json!({ "id": h, "at": four(*r) })).collect::<Vec<_>>(),
                "spots": out.spots.iter().map(|s| serde_json::json!({ "name": s.label, "at": four(s.r) })).collect::<Vec<_>>(),
            });
            all.insert(key, view);
        }
        let p = &st.pal;
        all.insert("palette".into(), serde_json::json!({ "accent": hex(p.accent), "text": hex(p.text), "dim": hex(p.dim), "rim": hex(p.rim), "top": hex(p.tint.0), "bottom": hex(p.tint.1) }));
    }
    let _ = std::fs::write(dir.join("layers.json"), serde_json::Value::Object(all).to_string());
    Ok(())
}

fn new_version(newer: bool) -> Update {
    let own = Version::own();
    let item = |t: &str| Note::Item(t.into());
    let notes = vec![
        Note::Head("New".into()),
        item("Marsa updates itself: the pill tells when there is a new version, one click brings it."),
        item("Windows can be moved to another screen by dragging their preview."),
        Note::Head("Better".into()),
        item("Alt+Tab lays windows out wider than tall."),
        item("Notifications show the picture of whoever wrote."),
    ];
    let version = if newer { Version(own.0, own.1 + 1, 0) } else { own };
    let release = Release { version, notes, url: String::new(), api: String::new(), size: 1, sum: String::new(), page: String::new() };
    Update { release: Some(release), stage: Stage::Rest, looked: Some(Date::new(2026, 5, 14).at(16 * 60)) }
}

fn agent(title: &str, phase: Phase) -> Agent {
    Agent { id: title.into(), title: title.into(), project: "Notes".into(), run: String::new(), phase }
}

fn glass(p: &mut Painter, st: &State, r: Rect, radius: f32) {
    for i in (1..=14).rev() {
        let g = i as f32 * 1.6;
        p.fill(rect(r.x - g, r.y - g + 5.0, r.w + 2.0 * g, r.h + 2.0 * g), radius + g, Color::BLACK.alpha(if st.pal.dark { 0.018 } else { 0.007 }));
    }
    p.fill_gradient(r, radius, &[(0.0, st.pal.tint.0), (1.0, st.pal.tint.1)], false);
    p.stroke(r, radius, 1.0, st.pal.rim);
}

fn slides(p: &mut Painter, out: &Out) {
    for s in &out.slides {
        s.chips.iter().for_each(|(r, q, col)| p.fill(*r, *q, *col));
        let hole = s.chips.first().filter(|_| s.inlay).map(|c| c.0);
        hole.into_iter().for_each(|r| p.clip(r));
        draw_front(p, &s.front);
        hole.into_iter().for_each(|_| p.unclip());
    }
}

/// One view the way the compositor would show it.
pub fn view(p: &mut Painter, st: &State, ctx: Ctx, w: &What, r: Rect) -> Out {
    let mut out = Out::default();
    p.inner(r, |p| {
        // What lies under it may reach out for the glass to cut it off.
        p.clip(p.area());
        views::under(&mut Ui::new(p, st, ctx), w);
        p.unclip();
        let mut ui = Ui::new(p, st, ctx);
        views::draw(&mut ui, w);
        out = ui.finish();
        slides(p, &out);
        if let Some((r, q)) = out.ring {
            p.stroke(r, q, 2.0, st.pal.accent);
        }
        for s in &out.sprites {
            draw_sprite(p, &st.pal, &s.draw, s.r);
        }
        if let Some((r, c)) = out.wave {
            for i in 0..5 {
                let h = r.h * [0.45, 0.8, 1.0, 0.6, 0.3][i];
                p.fill(rect(r.x + i as f32 * 5.6, r.cy() - h / 2.0, 3.4, h), 1.7, c);
            }
        }
        if let Some((r, t, s)) = &out.marquee {
            p.text(t, *r, *s);
        }
        if let Some(r) = out.caret {
            p.fill(r, 0.8, st.pal.accent);
        }
        for (_, r) in &out.thumbs {
            p.fill_gradient(*r, 9.0, &[(0.0, rgb(0x2b3350)), (1.0, rgb(0x10131f))], false);
        }
        if let Some((r, h)) = out.body {
            p.clip(r);
            p.inner(rect(r.x, r.y, r.w, h), |p| {
                let mut ui = Ui::new(p, st, ctx);
                views::body(&mut ui, w);
                let o = ui.finish();
                slides(p, &o);
                for (r, q) in o.ring.into_iter().chain(o.ring_too) {
                    p.stroke(r, q, 2.0, st.pal.accent);
                }
                if let Some(c) = o.caret {
                    p.fill(c, 0.8, st.pal.accent);
                }
            });
            p.unclip();
        }
    });
    out
}
fn paint(gfx: &Rc<Gfx>, st: &State, list: &[What], scale: f32) -> Result<(u32, u32, Vec<u8>)> {
    let sh = &gfx.shared;
    let mut ctx = Ctx { apps: 10, squeezed: false, folded: None, monitor: 1, w: 1920.0, h: 1080.0 };
    let (w, h) = match list.first() {
        None => (1920.0, 130.0),
        Some(x) => {
            let s = views::size(st, sh, ctx, x);
            (s.0 + 80.0, s.1 + 80.0)
        }
    };
    let (pw, ph) = ((w * scale) as u32, (h * scale) as u32);
    let px = gfx.offscreen(pw, ph, scale, |p| {
        match &st.wallpaper {
            Some(b) => p.image(b, p.area(), 0.0, 1.0),
            None => p.fill_gradient(p.area(), 0.0, &[(0.0, rgb(0x3a4a7a)), (1.0, rgb(0xb0688c))], true),
        }
        match list.first() {
            None => {
                let all = layout::islands(st, sh, &mut ctx, None);
                for (i, r) in all {
                    let r = r.offset(0.0, h - ctx.h);
                    let what = What::Island(i);
                    glass(p, st, r, views::radius(&what, r.h));
                    view(p, st, ctx, &what, r);
                }
            }
            Some(x) => {
                let r = rect(40.0, 40.0, w - 80.0, h - 80.0);
                glass(p, st, r, views::radius(x, r.h));
                view(p, st, ctx, x, r);
            }
        }
    })?;
    Ok((pw, ph, px))
}

/// What the made-up day says, in the language of the picture.
fn say(english: &'static str, arabic: &'static str) -> &'static str {
    if smooth_core::i18n::rtl() {
        arabic
    } else {
        english
    }
}

/// A made-up day, so that every view has something to show.
fn demo(dark: bool, wall: Option<&str>, accent: Option<Color>) -> State {
    let mut cfg = Config::default();
    cfg.general.name = say("Ada", "سارة").into();
    cfg.bar.order = vec![Island::Wallpaper, Island::Github, Island::Cpu, Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Ai, Island::Disk];
    cfg.weather.town = Some(Town { name: "Kraków".into(), region: "Małopolskie, Polska".into(), lat: 50.0, lon: 20.0 });
    cfg.feeds.github = "ada".into();
    cfg.bar.hidden_apps = vec!["Hidden".into()];
    let mut st = State::new(cfg, os::util::SystemLook { dark, transparency: true, animations: true, h24: true, tongue: Default::default() });
    let day = Date::new(2026, 5, 14);
    (st.now, st.day) = (day.at(16 * 60 + 29), day);
    st.user = say("Ada Nowak", "سارة").into();
    let picture = match wall {
        Some(f) => os::image::load(f, if accent.is_some() { 4096 } else { 480 }).ok(),
        None => None,
    };
    if let (None, Some(a)) = (&picture, accent) {
        st.accent = a;
        st.cfg.bar.order = Config::default().bar.order;
    }
    if let Some(mut p) = picture {
        match accent {
            Some(a) => {
                st.accent = a;
                st.cfg.bar.order = Config::default().bar.order;
            }
            None => {
                st.accent = smooth_core::color::accent(&p.rgba()).unwrap_or(st.accent);
                p.blur(9);
            }
        }
        st.wallpaper = Some(Bitmap::new(p.w, p.h, p.bgra));
    }
    st.pal = Palette::new(dark, st.accent, st.cfg.look.tint);
    let app = |id: &str, name: &str, t: &str| os::apps::App { id: id.into(), name: name.into(), target: t.into(), ..Default::default() };
    st.apps = vec![
        app("Microsoft.Windows.Explorer", say("Explorer", "الملفات"), ""),
        app("Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", say("Notepad", "المفكرة"), ""),
        app("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", say("Calculator", "الحاسبة"), ""),
        app("Microsoft.Paint_8wekyb3d8bbwe!App", say("Paint", "الرسام"), ""),
        app("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", say("Terminal", "الطرفية"), ""),
        app("MSEdge", "Microsoft Edge", ""),
        app("Notes", say("Notes", "ملاحظات"), ""),
        app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", say("Settings", "الإعدادات"), ""),
    ];
    let notes = &mut st.apps[6];
    (notes.target, notes.remove) = (r"C:\Program Files\Notes\notes.exe".into(), Remove::Entry(Entry { name: "Notes".into(), ..Default::default() }));
    let ids: Vec<String> = st.apps.iter().map(|a| a.id.clone()).collect();
    st.taskbar_pins = ids[..5].to_vec();
    st.tasks = ids
        .iter()
        .enumerate()
        .map(|(i, id)| Task { id: id.clone(), windows: if i % 2 == 0 { (0..1 + i as isize / 3).map(|k| (i * 10) as isize + k + 1).collect() } else { vec![] }, pinned: i < 5 })
        .collect();
    for t in &st.tasks {
        for w in &t.windows {
            st.owner.insert(*w, t.id.clone());
            let title = match w {
                1 => say("Pictures", "الصور"),
                21 => say("Calculator", "الحاسبة"),
                41 => "cargo build",
                42 => "~/projects",
                61 => say("Packing list", "قائمة السفر"),
                62 => say("Recipes", "وصفات"),
                _ => say("Ideas for the garden", "أفكار للحديقة"),
            };
            st.wins.push(os::wins::Win { hwnd: *w, title: title.into(), aumid: t.id.clone(), exe: String::new(), pid: 1, minimized: w % 4 == 3, monitor: 1 });
        }
    }
    st.active = 21;
    st.attention.insert(61);
    st.switch = st.wins.iter().map(|w| w.hwnd).collect();
    st.selected = 1;
    let mut cover = vec![];
    for y in 0..96u32 {
        for x in 0..96u32 {
            let d = ((x as f32 - 60.0).hypot(y as f32 - 38.0) / 26.0).min(1.0);
            cover.extend_from_slice(&[(150.0 - 70.0 * d) as u8, (120.0 + 60.0 * (1.0 - d)) as u8, (240.0 - 60.0 * d - y as f32 * 0.6) as u8, 255]);
        }
    }
    let cover = Arc::new(Pixels { w: 96, h: 96, bgra: cover });
    let other = Arc::new(Pixels { w: 96, h: 96, bgra: (0..96 * 96).flat_map(|i| if (i / 96 + i % 96 / 8) % 24 < 5 { [214, 211, 111, 255] } else { [86, 60, 18, 255] }).collect() });
    st.covers = [("MSEdge", &cover), ("Notes", &other)].map(|(id, c)| (id.to_string(), Cover::new(c.clone()))).into();
    st.track = Some(os::media::Track {
        app: "MSEdge".into(),
        title: say("Northern Lights", "أنوار المرسى").into(),
        artist: say("The Quiet Hours", "ساعات هادئة").into(),
        cover: Some(cover.clone()),
        playing: true,
        position: 83.0,
        duration: 214.0,
        at: Instant::now(),
        can_next: true,
        can_prev: true,
        can_seek: true,
        music: true,
        shuffle: Some(false),
        repeat: Some(os::media::Repeat::All),
        sources: [("MSEdge", say("Northern Lights", "أنوار المرسى"), cover), ("Notes", say("Harbour Talk", "سوالف المرسى"), other)]
            .map(|(a, t, c)| os::media::Source { app: a.into(), title: t.into(), cover: Some(c) })
            .into(),
        waits: true,
        due: None,
    });
    let dev = |id: &str, name: &str, h| os::audio::Device { id: id.into(), name: name.into(), headphones: h };
    let ses = |exe: &str, volume, muted| os::audio::Session { exe: exe.into(), volume, muted, playing: true };
    st.sound = os::audio::Sound {
        volume: 0.62,
        muted: false,
        device: "a".into(),
        devices: vec![dev("a", "Headphones", true), dev("b", "Desk speakers", false)],
        mic: "d".into(),
        mics: vec![dev("c", "Headset microphone", true), dev("d", "Desk microphone", false)],
        sessions: vec![ses(r"C:\Program Files\Notes\notes.exe", 0.7, false), ses(r"C:\Windows\explorer.exe", 0.8, false), ses(r"C:\Windows\notepad.exe", 0.4, true), ses("", 0.5, false)],
    };
    let wifi = |s: &str, signal, secure, known, connected| os::net::Wifi { ssid: s.into(), signal, secure, known, connected, profile: String::new() };
    let bt = |n: &str, connected, battery| os::net::Bluetooth { name: n.into(), connected, battery };
    st.net = os::net::Net {
        online: true,
        name: "Lighthouse".into(),
        wireless: true,
        bars: 3,
        wifi: Some(true),
        bluetooth: Some(true),
        networks: vec![wifi("Lighthouse", 90, true, true, true), wifi("Harbour Guest", 70, false, false, false), wifi("Library", 40, true, false, false)],
        blocked: false,
        failed: Some("Harbour Guest".into()),
        devices: vec![bt("Headphones", true, Some(80)), bt("Keyboard", false, None)],
    };
    st.wifi_ask = Some("Library".into());
    st.language = Some(if smooth_core::i18n::rtl() { "ع" } else { "EN" }.into());
    let gear = |name: &str, percent, kind| smooth_core::gear::Gear { id: name.into(), name: name.into(), percent, charging: false, kind };
    st.gear = vec![gear("Mouse X11", Some(12), smooth_core::gear::Kind::Mouse), gear("Cloud II", Some(80), smooth_core::gear::Kind::Headset)];
    st.battery = Some(os::power::Battery { percent: 78, charging: false, plugged: false, saver: false, minutes: Some(312) });
    st.screens = vec![os::power::Screen { monitor: 1, level: 0.7 }];
    st.mode = Some(os::power::Mode::Balanced);
    st.night = Some(true);
    st.plans = vec![os::power::Plan { id: 1, name: "Balanced".into(), active: true }, os::power::Plan { id: 2, name: "High performance".into(), active: false }];
    const GB: u64 = 1 << 30;
    let disk = |letter, label: &str, free, total| os::stats::Disk { letter, label: label.into(), free: free * GB, total: total * GB };
    st.stats = os::stats::Stats { cpu: 0.41, mem_used: 27 * GB, mem_total: 32 * GB, disks: vec![disk('C', "", 296, 953), disk('D', "Games", 120, 1862)], down: 1.4e6, up: 9.2e4 };
    st.cpu = (0..60).map(|i| 0.25 + 0.2 * (i as f32 * 0.35).sin().abs() + if i % 13 == 0 { 0.25 } else { 0.0 }).collect();
    st.traffic = (0..60).map(|i| (6e5 + 5e5 * (i as f32 * 0.3).sin(), 1e5 + 8e4 * (i as f32 * 0.5).cos())).collect();
    st.top = [("explorer", 0.12, 900), ("notepad", 0.06, 420), ("regedit", 0.02, 300), ("write", 0.01, 210), ("hh", 0.01, 120), ("splwow64", 0.0, 80)]
        .iter()
        .map(|p| os::stats::Process { exe: format!(r"C:\Windows\{}.exe", p.0), cpu: p.1, memory: p.2 << 20 })
        .collect();
    let utc = os::util::now();
    let note = |id, app: &str, aumid: &str, title: &str, body: &str, ago| os::notify::Note {
        id,
        app: app.into(),
        aumid: aumid.into(),
        title: title.into(),
        body: body.into(),
        at: utc - ago,
        face: None,
        link: None,
    };
    st.notes = vec![
        note(1, say("Mail", "البريد"), "MSEdge", say("Olek Kowal", "محمد"), say("Are we still on for tomorrow? I can bring the prints.", "موعدنا بكرة باقي؟ أقدر أجيب المطبوعات معي."), 240),
        note(
            2,
            say("Calendar", "التقويم"),
            "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App",
            say("Design review", "مراجعة التصميم"),
            say("Starts in 15 minutes in the small room", "يبدأ بعد 15 دقيقة في القاعة الصغيرة"),
            3000,
        ),
    ];
    st.code = Some(Code { digits: "482913".into(), from: say("Messages", "الرسائل").into(), copied: false, since: Instant::now(), until: Instant::now() + Duration::from_secs(60) });
    for (t, k) in [
        (500, StashKind::Text("https://www.rust-lang.org/learn".into())),
        (90, StashKind::Files(vec![r"C:\Windows\notepad.exe".into(), "b".into()])),
        (40, StashKind::Text(say("Meet at the north entrance, 13:00", "نتقابل عند المدخل الشمالي، 13:00").into())),
        (5, StashKind::Code { code: "482913".into(), from: say("Messages", "الرسائل").into() }),
    ] {
        st.stash.push(k, utc - t, None);
    }
    st.stash.items[1].pinned = true;
    st.todos = [(say("Send the invoice", "أرسل الفاتورة"), false), (say("Water the plants", "اسقِ الزرع"), false), (say("Book train tickets", "احجز تذاكر القطار"), true)]
        .iter()
        .map(|t| Todo { text: t.0.into(), done: t.1, day })
        .collect();
    let ev = |t: &str, place: &str, d: i64, m: i64, len: i64| Event { title: t.into(), place: place.into(), start: day.add(d).at(m), end: day.add(d).at(m + len), all_day: false };
    st.events = vec![
        ev(say("Design review", "مراجعة التصميم"), say("Small room", "القاعة الصغيرة"), 0, 990, 45),
        ev(say("Dinner with Ola", "عشاء مع العائلة"), "", 0, 1140, 90),
        ev(say("Dentist", "موعد الأسنان"), "", 2, 600, 30),
        ev(say("Release day", "يوم الإصدار"), "", 4, 540, 60),
    ];
    st.own = vec![OwnEvent { title: say("Call the bank", "اتصل بالبنك").into(), start: day.at(17 * 60 + 30) }];
    st.cfg.search.currency = true;
    st.rates = Some(smooth_core::currency::Rates { at: st.now, next: i64::MAX, rates: [("USD".to_string(), 1.0), ("SAR".to_string(), 3.75), ("EUR".to_string(), 0.935)].into() });
    st.weather = Some(Weather {
        temp: 17.0,
        feels: 15.4,
        wind: 14.0,
        humidity: 62.0,
        sky: Sky::Partly,
        day: true,
        hours: (0..24).map(|i| (((16 + i) % 24) as u8, 17.0 - i as f32 * 0.4, if i % 5 == 3 { Sky::Rain } else { Sky::Partly }, i as f32 * 7.0 % 60.0)).collect(),
        days: (0..7).map(|i| (day.add(i), 6.0 + i as f32, 15.0 + (i % 3) as f32 * 2.0, [Sky::Partly, Sky::Rain, Sky::Clear][i as usize % 3])).collect(),
    });
    let win = |label: &str, used, left, length| Window { label: label.into(), used, resets_at: utc + left, length };
    let plan = |id: &str, name: &str, maker: &str, windows, ago| Plan { id: id.into(), name: name.into(), maker: maker.into(), windows, seen: utc - ago, spare: 0 };
    st.accounts = vec![
        plan("claude", "Claude", "Claude", vec![win("", 58.0, 7200, 18000), win("", 34.0, 4 * 86400, 7 * 86400)], 0),
        plan("codex", "Codex", "Codex", vec![win("", 81.0, 9000, 18000), win("", 61.0, 2 * 86400, 7 * 86400)], 4000),
    ];
    st.found = crate::jobs::Found { t3: Some(2), own: vec![] };
    st.github = (0..200).map(|i| (day.add(i - 199), [0, 2, 1, 3, 4, 0, 1][(i * i) as usize % 7], (i * i) as u32 % 7 * 2)).map(|(d, l, n)| (d, l, if l == 0 { 0 } else { n.max(1) })).collect();
    for d in 0..7 {
        for (i, a) in ids.iter().enumerate().take(5) {
            st.screen.add(day.add(-d), a, 900 * (5 - i as i64) + d * 700);
        }
    }
    st.recent = vec![("notepad.exe".into(), r"C:\Windows\notepad.exe".into()), ("win.ini".into(), r"C:\Windows\win.ini".into())];
    st.wallpapers = os::wallpaper::choices(12);
    st.towns = vec![];
    st
}

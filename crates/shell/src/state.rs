//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Config, Island};
use smooth_core::date::Date;
use smooth_core::discord::Call;
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::lyrics;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Timer,
    /// The voice call.
    Call,
    Calendar,
    Start,
    Code,
    /// Linking a mailbox.
    Mail,
    /// What was copied, to choose from.
    Clips,
    /// Files on their way.
    Downs,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Wifi,
    Bluetooth,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    /// Of the bar: the island that was clicked, if it can be taken off, and where the settings of that place are.
    Bar(Option<Island>, Option<Goal>),
    /// Of an empty part of a panel.
    Panel(Goal),
    /// Of the large song, with where the settings of its panel are.
    Song(Goal),
    /// Where the sound comes out.
    Output,
    /// Of the Start button.
    Start,
    Power,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(u32),
    /// Which tab the music comes from.
    Tabs,
    /// Which of them to close.
    CloseTabs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Pill,
    Music,
    Search,
    Feeds,
    Alerts,
    Ai,
    Keys,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 12] = [Page::General, Page::Look, Page::Bar, Page::Pill, Page::Music, Page::Search, Page::Feeds, Page::Alerts, Page::Ai, Page::Keys, Page::Privacy, Page::About];
}

/// Where in the settings something is decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Goal {
    pub page: Page,
    /// The title of the row to point out; empty for the page as a whole.
    pub row: &'static str,
    /// What it is about.
    pub name: &'static str,
}
impl Goal {
    pub fn label(&self) -> String {
        smooth_core::i18n::tr("{} settings").replace("{}", self.name)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    City,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The address of a mailbox, and the password for it.
    Mail,
    MailKey,
}
impl Field {
    /// Never shown, read out or copied.
    pub fn secret(self) -> bool {
        matches!(self, Field::WifiPassword | Field::MailKey)
    }
}

/// Where Windows has everything about it.
pub const NIGHT: &str = "ms-settings:nightlight";

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    /// Between the call and everything else.
    Balance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Settings(Goal),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    CloseWindow(isize),
    Media(os::media::Cmd),
    /// Go to where the music comes from.
    Source,
    /// The song takes the whole panel, or gives it back.
    Enlarge,
    /// The words of the large song, or its cover again.
    Sing,
    /// Look for the words of songs from now on.
    Words,
    /// Look for those of this song once more.
    Again,
    /// Go to the line that begins there, in seconds.
    Verse(f64),
    /// So many seconds on, or back.
    Leap(f64),
    /// It is this tab of those in `State::tabs`.
    SourceTab(usize),
    /// Close the page the music comes from.
    CloseSource,
    /// It is this one of `State::tabs` that should close.
    CloseTab(usize),
    Timer(i64),
    Focus,
    TimerPause,
    /// The keys of the voice call.
    Call(os::discord::Cmd),
    TimerStop,
    Tab(Tab),
    /// The notifications in the home panel, or away again.
    Waiting,
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CopyCode,
    /// Get a password for this mailbox, or leave it.
    MailLink(Option<String>),
    /// Open the page for this step of linking it.
    MailPage(Step),
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    NightLight,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Microphone(String),
    Mute,
    MuteApp(String, bool),
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    /// What Marsa is made from, and under which terms.
    Licences,
    Reveal(String),
    Copy(String),
    Town(Town),
    /// Its name and time zone.
    City(String, String),
    Set(Change),
    Autostart(bool),
    ClaudeSetup,
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    NextLanguage,
    Quit,
    /// Open again what was open before the restart, or do not.
    BringBack(bool),
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
    /// When it was chosen the first time, if it has to be chosen twice.
    pub asked: Option<Instant>,
}
impl Hit {
    /// What closes everything happens the second time, and not with a double click.
    pub fn sure(&mut self) -> bool {
        if !matches!(self.act, Act::Session(Session::Restart | Session::ShutDown | Session::SignOut)) {
            return true;
        }
        if self.asked.is_none() {
            self.sub = smooth_core::i18n::tr("Once more to confirm").into();
        }
        self.asked.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(600)
    }
}

#[derive(Clone, Debug)]
pub struct Timer {
    /// Seconds; 0 is a stopwatch.
    pub total: i64,
    /// Or when it began.
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| if self.up() { self.ends.elapsed() } else { self.ends.saturating_duration_since(Instant::now()) })
    }
    /// It counts up, and has no end.
    pub fn up(&self) -> bool {
        self.total == 0
    }
    /// What it says.
    pub fn reads(&self) -> String {
        let s = self.left().as_secs_f32();
        smooth_core::date::countdown(if self.up() { s.floor() } else { s.ceil() } as i64)
    }
    /// How much of the ring is there: what is left, or the seconds of this minute.
    pub fn part(&self) -> f32 {
        let s = self.left().as_secs_f32();
        if self.up() {
            s % 60.0 / 60.0
        } else {
            s / self.total as f32
        }
    }
    /// Goes on from what was `left`.
    pub fn resume(&mut self, left: Duration) {
        let now = Instant::now();
        self.ends = if self.up() { now.checked_sub(left).unwrap_or(now) } else { now + left };
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
    Calendar,
    /// A file, in its folder.
    File(String),
}

/// Who came to the call or left it, for a few seconds.
#[derive(Clone, Debug)]
pub struct Comings {
    pub what: smooth_core::discord::News,
    pub until: Instant,
}

/// Bringing back what was open before a restart.
#[derive(Clone, Debug)]
pub struct Back {
    pub apps: Vec<String>,
    pub stage: Return,
    pub until: Instant,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Return {
    Ask,
    /// How many are there already.
    Opening(usize),
    Done(usize),
}
impl Back {
    pub fn finish(&mut self) {
        if let Return::Opening(n) = self.stage {
            (self.stage, self.until) = (Return::Done(n), Instant::now() + Duration::from_secs(4));
        }
    }
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub since: Instant,
    pub until: Instant,
}

/// What shows more while it is pointed at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Pill,
    Twin,
    Cover,
    /// The song to go back to.
    Back,
}
/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// How far the linking of a mailbox is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// The password for it is made in the browser, and taken when it is copied.
    Key,
    /// There are none before 2-step verification is on.
    Twice,
    Trying,
    On,
    Refused,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Linking {
    pub address: String,
    pub step: Step,
}
impl Linking {
    /// A password that is copied now is meant for it.
    pub fn waits(&self) -> bool {
        self.step != Step::On
    }
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Comings,
    Code,
    /// A mailbox is being linked, mostly in the browser.
    Mail(Step),
    Back,
    Timer,
    Media,
    /// What comes next in the calendar, and when.
    Next(String, i64),
    Downs,
    Idle,
}

/// What has the second pill.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Twin {
    Call,
    /// The song keeps the first.
    Timer,
    /// The same, or whatever else matters more does.
    Downs,
}

pub struct Cover {
    pub px: Arc<Pixels>,
    pub pic: Rc<Bitmap>,
    /// For what is drawn in its colour, if it has one.
    pub tint: Option<Color>,
}
impl Cover {
    pub fn new(px: Arc<Pixels>) -> Cover {
        // Nothing may shine through from the one behind.
        let mut bgra = px.bgra.clone();
        for q in bgra.as_chunks_mut::<4>().0.iter_mut().filter(|q| q[3] < 255) {
            let bare = (255 - q[3]) / 8;
            *q = [q[0].saturating_add(bare), q[1].saturating_add(bare), q[2].saturating_add(bare), 255];
        }
        Cover { pic: Bitmap::new(px.w, px.h, bgra), tint: smooth_core::color::accent(&px.shrink(96, 96).rgba()), px }
    }
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// Those of the Start menu of Windows; empty if it does not tell.
    pub start_pins: Vec<String>,
    /// The same pins as Windows keeps them: the id and the program.
    pub shortcuts: Vec<(String, String)>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    /// The row of the settings that somebody was sent to.
    pub aim: &'static str,
    /// The tabs it may come from, while that is being asked.
    pub tabs: Vec<os::tabs::Tab>,
    /// By player.
    pub covers: HashMap<String, Cover>,
    /// The app, the title, and the better cover, if there was one. The last few.
    pub clear: VecDeque<(String, String, Option<Arc<Pixels>>)>,
    /// The songs whose words were looked for, and what was found. The last few.
    pub lyrics: VecDeque<(smooth_core::lyrics::Song, lyrics::Found)>,
    /// The line the wheel went to, and what is left of its turn. Soon it is the one that is sung again.
    pub leaf: Option<(usize, i32)>,
    /// The song takes the whole panel.
    pub large: bool,
    /// Something was paused just now: until then the pill keeps it at hand.
    pub paused_until: Option<Instant>,
    pub over: Option<Over>,
    /// The pointer is somewhere on the song in the panel.
    pub on_song: bool,
    /// The large song shows its words instead of its cover.
    pub sing: bool,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    /// What the keyboard writes, if it can write more than one language.
    pub language: Option<String>,
    /// Wireless mice and headsets.
    pub gear: Vec<smooth_core::gear::Gear>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub night: Option<bool>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    /// How it stands with each mailbox; one that is not here is being connected.
    pub mail: HashMap<String, os::mail::News>,
    /// The mailbox that is being linked.
    pub linking: Option<Linking>,
    /// What was typed for it and cannot be used, and why. Said until it is changed.
    pub amiss: Option<(String, String)>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub back: Option<Back>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    /// What money is worth, and whether the last question for that went unanswered.
    pub rates: Option<smooth_core::currency::Rates>,
    pub no_rates: bool,
    pub towns: Vec<Town>,
    /// All time zones, once somebody looks for a city.
    pub zones: Vec<(String, String)>,
    /// How many seconds the cities of `Feeds::cities` are ahead of the clock here, in the same order.
    pub ahead: Vec<i64>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub downs: Vec<smooth_core::downs::Down>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,
    /// The voice call the second pill shows.
    pub call: Option<Call>,
    /// Since when, as far as we have seen it.
    pub call_since: Instant,
    /// What Discord says right now.
    pub discord: os::discord::Report,
    pub comings: Option<Comings>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            start_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            aim: "",
            tabs: vec![],
            covers: Default::default(),
            clear: VecDeque::new(),
            lyrics: VecDeque::new(),
            leaf: None,
            large: false,
            paused_until: None,
            over: None,
            on_song: false,
            sing: false,
            levels: Default::default(),
            sound: Default::default(),
            net: Default::default(),
            battery: None,
            language: None,
            gear: vec![],
            screens: vec![],
            mode: None,
            night: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            code: None,
            mail: HashMap::new(),
            linking: None,
            amiss: None,
            shot: None,
            volume_until: None,
            back: None,
            tray: vec![],
            weather: None,
            rates: None,
            no_rates: false,
            towns: vec![],
            zones: vec![],
            ahead: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            downs: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            call: None,
            call_since: Instant::now(),
            discord: Default::default(),
            comings: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: true,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    /// The cover of what is playing.
    pub fn cover(&self) -> Option<&Cover> {
        self.covers.get(&self.track.as_ref()?.app)
    }
    /// Whether what is playing has only a small cover, although a better one could be found.
    pub fn small_cover(&self) -> bool {
        self.track.as_ref().is_some_and(|t| !t.artist.is_empty() && t.cover.as_ref().is_none_or(|p| p.w.min(p.h) < 300))
    }
    /// How far it is with the words of what is playing; `None` while they are off.
    pub fn found(&self) -> Option<&lyrics::Found> {
        use lyrics::Found;
        let t = self.track.as_ref().filter(|_| self.cfg.home.lyrics)?;
        let is = self.lyrics.iter().find(|l| l.0.is(&t.app, &t.title, t.duration)).map(|l| &l.1);
        // It is asked for as soon as this has been drawn.
        Some(is.unwrap_or(if self.asks() { &Found::Looking } else { &Found::Nothing }))
    }
    /// Whether to look for the words of what is playing. Without its length nobody can say whether it is the same recording.
    pub fn asks(&self) -> bool {
        let t = self.track.as_ref().filter(|t| self.cfg.home.lyrics && t.duration > 0.0 && !t.artist.is_empty());
        t.is_some_and(|t| lyrics::wanted(self.lyrics.iter().map(|l| &l.0), &t.app, &t.title, t.duration))
    }
    /// The words of what is playing.
    pub fn words(&self) -> Option<&[lyrics::Line]> {
        match self.found()? {
            lyrics::Found::Lines(l) => Some(l),
            _ => None,
        }
    }
    /// The covers of all players; clear ones where they have been found.
    pub fn renew_covers(&mut self) {
        let mut old = std::mem::take(&mut self.covers);
        for s in self.track.iter().flat_map(|t| &t.sources) {
            let clear = self.clear.iter().find(|c| self.cfg.home.clear_covers && (&c.0, &c.1) == (&s.app, &s.title)).and_then(|c| c.2.as_ref());
            let Some(p) = clear.or(s.cover.as_ref()) else { continue };
            let c = old.remove(&s.app).filter(|c| Arc::ptr_eq(&c.px, p)).unwrap_or_else(|| Cover::new(p.clone()));
            self.covers.insert(s.app.clone(), c);
        }
    }
    /// The app that plays the music.
    pub fn source(&self) -> Option<String> {
        self.player(&self.track.as_ref()?.app)
    }
    /// The app behind a player. What it calls itself may be an id, the one of its window, or just the program.
    pub fn player(&self, id: &str) -> Option<String> {
        let program = |p: &str| !p.is_empty() && os::util::file_stem(p).eq_ignore_ascii_case(id.strip_suffix(".exe").unwrap_or(id));
        let window = self.wins.iter().find(|w| w.aumid == id).or_else(|| self.wins.iter().find(|w| program(&w.exe)));
        let app = || self.apps.iter().find(|a| a.id == id).or_else(|| self.apps.iter().find(|a| program(&a.target)));
        window.and_then(|w| self.owner.get(&w.hwnd).cloned()).or_else(|| Some(app()?.id.clone()))
    }
    /// Whether the song comes from a page that can be closed.
    pub fn has_page(&self) -> bool {
        self.music_programs().iter().any(|p| smooth_core::tabs::browser(p))
    }
    /// The programs that may be playing the song, by their file names.
    pub fn music_programs(&self) -> Vec<String> {
        let Some(t) = &self.track else { return vec![] };
        let id = self.player(&t.app);
        let mine = |w: &&os::wins::Win| id.is_some() && self.owner.get(&w.hwnd) == id.as_ref();
        let target = id.as_ref().and_then(|i| self.app(i)).map(|a| os::util::file_stem(&a.target).to_string());
        let mut v: Vec<String> = self.wins.iter().filter(mine).map(|w| os::util::file_stem(&w.exe).to_string()).chain(target).chain([t.app.trim_end_matches(".exe").to_string()]).collect();
        v.retain(|p| !p.is_empty());
        v.sort();
        v.dedup();
        v
    }
    /// The paths of the programs that belong to an app.
    pub fn programs(&self, id: &str) -> Vec<String> {
        let target = self.app(id).map(|a| a.target.clone()).filter(|t| !t.is_empty());
        let mut v: Vec<String> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).map(|w| w.exe.clone()).chain(target).collect();
        v.sort();
        v.dedup();
        v
    }
    /// The line of an app in the volume mixer. Only known while someone is looking.
    pub fn line_of(&self, id: &str) -> Option<&os::audio::Session> {
        let exes = self.programs(id);
        self.sound.sessions.iter().find(|s| exes.iter().any(|e| e.eq_ignore_ascii_case(&s.exe)))
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    pub fn pill(&self) -> Pill {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.call.is_some() && self.comings.as_ref().is_some_and(|n| n.until > now) {
            Pill::Comings
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Pill::Code
        } else if let Some(l) = &self.linking {
            Pill::Mail(l.step)
        } else if self.back.as_ref().is_some_and(|b| b.until > now) {
            Pill::Back
        } else if self.timer.is_some() && !self.listens() {
            Pill::Timer
        } else if self.listens() {
            Pill::Media
        } else if let Some((title, start)) = self.next_event() {
            Pill::Next(title, start)
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if !self.downs.is_empty() {
            Pill::Downs
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// Music plays, or was paused a moment ago.
    fn listens(&self) -> bool {
        self.track.as_ref().is_some_and(|t| t.playing || self.paused_until.is_some_and(|t| t > Instant::now()))
    }
    /// The second pill. There are never three: during a call the time goes to the song.
    pub fn twin(&self) -> Option<Twin> {
        match () {
            _ if self.call.is_some() => Some(Twin::Call),
            _ if self.timer.is_some() && self.listens() => Some(Twin::Timer),
            _ if !self.downs.is_empty() && (self.timer.is_some() || self.listens() || self.next_event().is_some() || !self.busy_agents().is_empty()) => Some(Twin::Downs),
            _ => None,
        }
    }
    pub fn split(&self) -> bool {
        self.twin().is_some()
    }
    /// T3 Code, if it is installed.
    pub fn discord_app(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("Discord"))
    }
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// An event starting within the hour.
    fn next_event(&self) -> Option<(String, i64)> {
        self.timed().filter(|e| e.0 >= self.now - 300 && e.0 <= self.now + 3600).min_by_key(|e| e.0).map(|e| (e.1.to_string(), e.0))
    }
    /// Everything in the calendar that has a time: when, what and where.
    pub fn timed(&self) -> impl Iterator<Item = (i64, &str, &str)> {
        let own = self.own.iter().filter(|e| smooth_core::remind::timed(e.start)).map(|e| (e.start, e.title.as_str(), ""));
        self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str(), e.place.as_str())).chain(own)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_download_hides_neither_an_event_nor_an_agent_that_waits() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, tongue: Default::default() });
        st.downs = vec![smooth_core::downs::Down { name: "a.zip".into(), got: 1, speed: 1.0 }];
        assert!(st.pill() == Pill::Downs && st.twin().is_none());
        st.agents = Some(vec![Agent { id: "1".into(), title: String::new(), project: String::new(), run: String::new(), phase: Phase::Question }]);
        assert!(st.pill() == Pill::Agents && st.twin() == Some(Twin::Downs));
        st.now = 1000;
        st.events = vec![Event { title: "Exam".into(), place: String::new(), start: 1600, end: 2000, all_day: false }];
        assert!(st.pill() == Pill::Next("Exam".into(), 1600) && st.twin() == Some(Twin::Downs));
    }
    #[test]
    fn a_password_is_taken_only_while_a_mailbox_waits_for_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, tongue: Default::default() });
        for (step, waits) in [(Step::Key, true), (Step::Twice, true), (Step::Trying, true), (Step::On, false), (Step::Refused, true)] {
            st.linking = Some(Linking { address: "a@gmail.com".into(), step });
            assert!(st.pill() == Pill::Mail(step) && st.linking.as_ref().unwrap().waits() == waits);
        }
        st.linking = None;
        assert!(!matches!(st.pill(), Pill::Mail(_)));
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, tongue: Default::default() });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
}

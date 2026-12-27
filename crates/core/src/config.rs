//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// Whether the disk, the memory and the processor share one island.
    Gauges { Together, Apart }
);
choice!(
    /// When the pill says that something in the calendar is due.
    Remind { Start, Before, Off }
);
choice!(
    /// Whether what was open comes back after a restart.
    Again { Never, Ask, Always }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Lang { Auto, En, Ar });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    /// The second pill, beside the first while both have something to show. It comes and goes by itself, so no order names it.
    #[serde(skip)]
    Twin,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
}

impl Island {
    /// Those that have a place in the order.
    pub const ALL: &'static [Island] =
        &[Island::Status, Island::Pill, Island::Apps, Island::Memory, Island::Cpu, Island::Disk, Island::Network, Island::Ai, Island::Github, Island::ScreenTime, Island::Wallpaper];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Twin | Island::Apps | Island::Status)
    }
    /// Those that can share one island.
    pub fn gauge(self) -> bool {
        matches!(self, Island::Disk | Island::Memory | Island::Cpu)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
    pub spaces: Vec<crate::spaces::Space>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub language: Lang,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub switcher: Switcher,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    /// What was open before the restart.
    pub again: Again,
}

/// What Alt+Tab looks like.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Switcher {
    #[default]
    Grid,
    /// Titles, and a picture of the one that is chosen.
    List,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub gauges: Gauges,
    pub all_screens: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    pub magnify: bool,
    /// The wheel over an app changes how loud it is.
    pub app_volume: bool,
    pub labels: bool,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    /// The same for Start, which begins with the pins of the Start menu.
    pub start_pins: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    /// Open with the music as large as it was left.
    pub keep_music_size: bool,
    /// How it was left.
    pub large_music: bool,
    /// Look for a better cover where the player has only a small one. That tells Apple what is playing.
    pub clear_covers: bool,
    /// Show the words of the song that has the panel. That tells LRCLIB what is playing.
    pub lyrics: bool,
    pub timer: bool,
    /// Voice calls in Discord.
    pub call: bool,
    /// The music makes way while others talk.
    pub quiet_music: bool,
    /// Tell when one talks in a call while muted.
    pub unheard: bool,
    /// Between the call and everything else, 0–1.
    pub balance: f32,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    /// What browsers are fetching.
    pub downloads: bool,
    pub focus_minutes: i64,
    /// Ring when the time is up.
    pub timer_sound: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    /// What it goes back to when a quiet space ends.
    pub undisturbed: bool,
    pub in_pill: bool,
    pub codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    /// How many wait is said beside the clock.
    pub count: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub remind: Remind,
    /// With a sound, unless somebody wants quiet.
    pub remind_sound: bool,
    /// Cities whose time is shown too: their name, and the time zone Windows has for them.
    pub cities: Vec<(String, String)>,
    pub clipboard: bool,
}
impl Remind {
    /// How many seconds before the start, if at all.
    pub fn ahead(self) -> Option<i64> {
        match self {
            Remind::Start => Some(0),
            Remind::Before => Some(600),
            Remind::Off => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Ask Claude Code itself.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: Lang::Auto,
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            switcher: Switcher::Grid,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
            again: Again::Never,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai],
            gauges: Gauges::Together,
            all_screens: true,
            hide: Hide::Never,
            reserve_space: true,
            magnify: true,
            app_volume: true,
            labels: true,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
        }
    }
}
impl Bar {
    /// The gauges that share an island, in their order. Empty when each has its own; one alone does too.
    pub fn together(&self) -> Vec<Island> {
        let v: Vec<_> = self.order.iter().copied().filter(|i| i.gauge()).collect();
        if self.gauges == Gauges::Together && v.len() > 1 {
            v
        } else {
            vec![]
        }
    }
    /// The island that shows `i`: the first of the gauges stands for all that share one.
    pub fn host(&self, i: Island) -> Island {
        let v = self.together();
        if v.contains(&i) {
            v[0]
        } else {
            i
        }
    }
    /// What is really on the bar, from left to right.
    pub fn islands(&self) -> Vec<Island> {
        self.order.iter().copied().filter(|i| self.host(*i) == *i).collect()
    }
    /// Put an island before another one, or at the end. Gauges that share one move as one.
    pub fn place(&mut self, i: Island, before: Option<Island>) {
        let all = self.together();
        let moved = if all.contains(&i) { all } else { vec![i] };
        self.order.retain(|o| !moved.contains(o));
        let at = before.and_then(|k| self.order.iter().position(|o| *o == k)).unwrap_or(self.order.len());
        self.order.splice(at..at, moved);
    }
}
impl Default for Home {
    fn default() -> Self {
        Self {
            media: true,
            keep_music_size: true,
            large_music: false,
            clear_covers: false,
            lyrics: false,
            timer: true,
            call: true,
            quiet_music: true,
            unheard: true,
            balance: 0.5,
            stash: true,
            todo: true,
            notifications: true,
            downloads: true,
            focus_minutes: 25,
            timer_sound: true,
        }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, undisturbed: false, in_pill: true, codes: true, seconds: 6, agents: Agents::Off, shots: true, count: true, muted: vec![] }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], remind: Remind::Start, remind_sound: true, cities: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
            spaces: t.get("spaces").and_then(|v| v.clone().try_into().ok()).unwrap_or_default(),
        };
        c.repair();
        c
    }
    pub fn repair(&mut self) {
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        if !self.look.accent.is_empty() && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
        self.home.balance = if self.home.balance.is_finite() { self.home.balance.clamp(0.0, 1.0) } else { 0.5 };
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn spaces_come_back_as_they_were_written() {
        let c = Config { spaces: vec![crate::spaces::Space { name: "عمل".into(), apps: vec!["C:\\a.exe".into()], keep: true, ..Default::default() }], ..Default::default() };
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()), c);
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn gauges_share_an_island_unless_told_otherwise() {
        use Island::*;
        let bar = |s: &str| Config::parse(&format!("[bar]\n{s}")).bar;
        let mut b = bar("order = [\"cpu\", \"status\", \"pill\", \"memory\", \"apps\", \"disk\"]");
        assert_eq!(b.islands(), [Cpu, Status, Pill, Apps]);
        assert_eq!((b.host(Disk), b.host(Memory), b.host(Ai)), (Cpu, Cpu, Ai));
        b.place(Cpu, Some(Apps));
        assert_eq!(b.order, [Status, Pill, Cpu, Memory, Disk, Apps], "they move as one");
        b.place(Status, None);
        assert_eq!(b.order, [Pill, Cpu, Memory, Disk, Apps, Status]);
        b.gauges = Gauges::Apart;
        assert_eq!((b.islands(), b.host(Disk)), (b.order.clone(), Disk));
        b.place(Disk, Some(Pill));
        assert_eq!(b.order, [Disk, Pill, Cpu, Memory, Apps, Status]);
        let one = bar("order = [\"status\", \"pill\", \"apps\", \"disk\"]");
        assert!(one.together().is_empty() && one.islands().contains(&Disk));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
    }
}

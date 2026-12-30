//! The bar: the islands and the pill at rest.
use super::call::{ear_key, face, mic_key, EAR_KEY, MIC_KEY};
use super::settings::bar_menu;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Count, Detail, Island};
use smooth_core::date::{countdown, minutes, span, Date};
use smooth_core::discord::News;
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, tr, weekday_short};
use smooth_core::{rect, Rect};
use smooth_platform::media::Cmd;

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
const ICON: f32 = 26.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = height(st, ctx, i);
    if ctx.folded == Some(i) {
        return (h, h);
    }
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
pub fn height(st: &State, ctx: Ctx, i: Island) -> f32 {
    match i {
        Island::Pill if ctx.folded != Some(i) && st.pill() == Pill::Toast => 62.0,
        Island::Pill | Island::Twin => PILL_H,
        _ => H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    let folded = ctx.folded == Some(i);
    if let Some(whole) = whole(st, i, folded) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, super::radius(&What::Island(i), a.h), whole.1);
        s.alt = Act::Open(What::Menu(bar_menu(st, &What::Island(i))));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = (i == Island::Ai && st.cfg.ai.detail == Detail::Rings).then(|| s.detail.clone()).or_else(|| folded.then(|| s.label.clone()));
    }
    if folded {
        return circle(ui, i);
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| format!("{}: {} {}", d.letter, bytes(d.free), tr("free"))),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        Island::Twin if st.call.is_some() => {
            let c = st.call.as_ref().unwrap();
            let names: Vec<_> = c.people.iter().map(|p| p.name.as_str()).collect();
            [c.room.as_str(), &names.join(", "), if c.muted { tr("Muted") } else { "" }].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", ")
        }
        Island::Twin if st.twin() == Some(Twin::Downs) => super::downs::total(st),
        Island::Twin => st.timer.as_ref().map_or(String::new(), |t| t.reads()),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island, folded: bool) -> Option<(String, Act)> {
    if st.cfg.bar.together().contains(&i) {
        return None;
    }
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Twin if st.call.is_some() => Some((tr("Voice call").into(), Act::Toggle(What::Call))),
        Island::Twin if st.twin() == Some(Twin::Downs) => Some((super::downs::name(st), Act::Toggle(What::Downs))),
        Island::Twin => Some((timer_name(st).into(), Act::Toggle(What::Timer))),
        Island::Pill if folded => Some((st.track.as_ref().map_or(tr("Home").to_string(), |t| t.title.clone()), Act::Toggle(What::Home))),
        Island::Pill => Some(match st.pill() {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Update => Act::Open(What::Update),
                        To::Calendar => Act::Open(What::Calendar),
                        To::File(p) => Act::Reveal(p.clone()),
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Comings => {
                let (who, does) = super::call::comings(&st.comings.as_ref()?.what);
                (format!("{who} {does}"), Act::Toggle(What::Call))
            }
            Pill::Code => {
                let k = st.code.as_ref()?;
                (format!("{}: {}, {}", tr("Copy"), k.digits, k.from), Act::CopyCode)
            }
            Pill::Mail(_) => {
                let l = st.linking.as_ref()?;
                (format!("{}. {}", super::mail::told(l).0, l.address), Act::Toggle(What::Mail))
            }
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            Pill::Next(title, _) => (title, Act::Toggle(What::Calendar)),
            Pill::Back => (tr("Open apps again after a restart").into(), Act::Toggle(What::Home)),
            Pill::Downs => (super::downs::name(st), Act::Toggle(What::Downs)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::Status | Island::Apps => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    format!("{}%", (v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}/s", bytes(v as u64))
}

/// How full or busy it is, and that in a few letters.
pub fn load(st: &State, i: Island) -> (f32, String) {
    let s = &st.stats;
    match i {
        Island::Memory => {
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            (v, percent(v))
        }
        Island::Disk => s.disks.first().map_or((0.0, bytes(0)), |d| (if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 }, bytes(d.free))),
        _ => (s.cpu, percent(s.cpu)),
    }
}
/// A part of an island with a click of its own.
fn chunk(f: &mut Flow, pad: f32, label: &str, detail: String, act: Act, draw: impl FnOnce(&mut Flow)) {
    let from = f.x;
    f.gap(pad);
    draw(f);
    f.gap(pad);
    let r = rect(from, 4.0, f.x - from, f.h - 8.0);
    if let Some(ui) = &mut f.ui {
        let menu = match &act {
            Act::Toggle(w) => bar_menu(ui.st, w),
            Act::Waiting => Menu::Bar(None, Some(Goal { page: Page::Alerts, row: tr("Count on the bar"), name: tr("Notifications") })),
            _ => Menu::Bar(None, None),
        };
        let s = ui.spot(r, label, 16.0, act);
        s.alt = Act::Open(What::Menu(menu));
        s.detail = detail;
    }
}
/// The gauges in one island: rings, and a number only next to the one that needs a look.
fn gauges(f: &mut Flow, st: &State, all: &[Island]) {
    let c = f.c;
    f.gap(5.0);
    for i in all.iter().copied() {
        let (v, words) = load(st, i);
        // The processor is often busy for a moment, and the whole bar would jump each time.
        let high = v > 0.8 && (i != Island::Cpu || st.cpu.len() >= 5 && st.cpu.iter().rev().take(5).all(|v| *v > 0.8));
        let (name, now) = (super::settings::island_name(i), detail(st, i));
        let tip = format!("{name}: {now}");
        chunk(f, 5.0, name, now, Act::Toggle(What::Widget(i)), |f| {
            gauge(
                f,
                v,
                match i {
                    Island::Memory => g::MEMORY,
                    Island::Disk => g::DISK,
                    _ => g::CPU,
                },
            );
            if high {
                f.gap(6.0);
                f.sized(&words, if i == Island::Disk { "" } else { "88%" }, 13.0, 600, load_color(&c, v));
            }
        });
        if let Some(s) = f.ui.as_mut().and_then(|ui| ui.out.spots.last_mut()) {
            s.tip = Some(tip);
        }
    }
    f.gap(5.0);
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(volume: f32, muted: bool) -> char {
    match (volume * 100.0) as u32 {
        _ if muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn gear_glyph(d: &smooth_core::gear::Gear) -> char {
    use smooth_core::gear::Kind::*;
    match d.kind {
        Mouse => g::MOUSE,
        Headset => g::HEADPHONES,
        Keyboard => g::KEYBOARD,
        Gamepad => g::GAMEPAD,
    }
}
/// Empty while it charges and does not say how far it is.
pub fn level(d: &smooth_core::gear::Gear) -> String {
    d.percent.map(|p| format!("{p}%")).unwrap_or_default()
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st, ctx),
        Island::Twin => return twin(f, st),
        Island::Apps => return apps(f, st, ctx),
        Island::Status => {
            f.gap(6.0);
            if let Some(w) = &st.weather {
                chunk(f, 9.0, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            chunk(f, 9.0, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), |f| {
                if !st.in_use.microphone.is_empty() {
                    f.icon(g::MIC, 13.0, c.warn);
                    f.gap(7.0);
                }
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0, c.good);
                    f.gap(7.0);
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st.sound.volume, st.sound.muted), 15.0, if st.sound.muted { c.dim } else { c.text });
                for d in st.gear.iter().filter(|d| d.low()) {
                    f.gap(8.0);
                    f.icon(gear_glyph(d), 14.0, c.bad);
                    f.gap(3.0);
                    f.text(&level(d), 12.5, 600, c.bad);
                }
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(3.0);
                    f.sized(&format!("{}%", b.percent), "88%", 12.5, 400, c.dim);
                }
            });
            if let Some(l) = &st.language {
                chunk(f, 9.0, tr("Keyboard language"), l.clone(), Act::NextLanguage, |f| {
                    let w = ["EN", l].map(|s| f.sh.measure(s, 13.0, 600, None).0).into_iter().fold(0.0, f32::max).ceil() + 1.0;
                    // The tail of the letter hangs below the line and would pull it out of the middle.
                    let up = if l == "ع" { 3.0 } else { 0.0 };
                    f.add(w, |ui, r| ui.center(l, r.offset(0.0, -up), 13.0, 600, c.text));
                });
            }
            if st.cfg.alerts.count && st.cfg.home.notifications && st.unread() > 0 {
                let n = if st.unread() > 99 { "99+".into() } else { st.unread().to_string() };
                chunk(f, 9.0, tr("Notifications"), n.clone(), Act::Waiting, |f| {
                    f.icon(g::BELL, 14.0, c.text);
                    f.gap(4.0);
                    f.sized(&n, "8", 12.5, 600, c.text);
                });
            }
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            chunk(f, 9.0, tr("Calendar"), now, Act::Toggle(What::Calendar), |f| {
                f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
                f.gap(7.0);
                f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
            });
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    let all = st.cfg.bar.together();
    if all.contains(&i) {
        return gauges(f, st, &all);
    }
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let (v, words) = load(st, i);
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&words, "88%", 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let (v, words) = load(st, i);
            gauge(f, v, g::DISK);
            f.gap(8.0);
            f.text(&words, 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("free"), 12.5, 400, c.dim);
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    f.gap(5.0);
    f.add(SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(ICON, ICON), draw: Drawn::Mark, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Start));
        s.pic = Some(START.into());
    });
    let n = st.tasks.len().min(ctx.apps);
    for t in &st.tasks[..n] {
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() {
                String::new()
            } else {
                format!(", {}", plural(t.windows.len() as u64, "window", "windows", ["نافذة واحدة", "نافذتان", "نوافذ", "نافذة"]))
            };
            let s = ui.spot(r.center(38.0, 34.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - ICON / 2.0, r.cy() - ICON / 2.0 - 1.0, ICON, ICON);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < st.tasks.len() {
        // Without the open panel there is room for them again.
        let more = if ctx.squeezed { Act::Close } else { Act::Toggle(What::Widget(Island::Apps)) };
        f.add(SLOT, |ui, r| {
            let alert = st.tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, more);
        });
    }
    f.gap(5.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}{} {name}", if smooth_core::i18n::arabic() { "،" } else { "," })
    }
}
/// The key that plays and pauses, the same wherever there is music. It is quiet: colour is for what plays.
/// `key` tells whose it is: from one page to the next it stays the same thing, and moves.
pub fn play_key(ui: &mut Ui, key: &str, r: Rect, playing: bool) {
    ui.out.sprites.push(Sprite { key: key.into(), r, draw: Drawn::Key(playing, ui.c.text, ui.c.track), magnify: false });
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover().and_then(|c| c.tint).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

/// The keys that play and pause, by whose they are.
pub const MUSIC_KEY: &str = "key";
const TIMER_KEY: &str = "timer-key";
/// The cover of the song. It is the same thing in the pill, in the circle and on its panel.
fn cover(ui: &mut Ui, st: &State, r: Rect, round: f32) {
    let Some(t) = &st.track else { return };
    let (icon, name) = (st.icon(&t.app), st.app_name(&t.app));
    let draw = match (st.cover(), icon) {
        (Some(k), icon) => Drawn::Cover { pic: Some(k.pic.clone()), icon, name, behind: false, round },
        (None, Some(b)) => Drawn::Icon(b, 1.0),
        (None, None) => Drawn::Letter(name),
    };
    ui.out.sprites.push(Sprite { key: format!("cover:{}", t.app), r, draw, magnify: false });
}

/// What the timer is for.
fn timer_name(st: &State) -> &'static str {
    match &st.timer {
        Some(t) if t.paused.is_some() => tr("Paused"),
        Some(t) if t.focus => tr("Focus"),
        Some(t) if t.up() => tr("Stopwatch"),
        _ => tr("Timer"),
    }
}
/// The widest it is going to be, to make room for.
fn most(t: &Timer) -> String {
    if t.up() {
        t.reads()
    } else {
        countdown(t.total)
    }
}
/// How much of the timer is left. The ring is `size` across.
pub fn timer_ring(ui: &mut Ui, r: Rect, size: f32) {
    let Some(t) = &ui.st.timer else { return };
    let draw = Drawn::Ring(t.part(), if t.focus { g::FOCUS } else { g::TIMER });
    ui.out.sprites.push(Sprite { key: "timer".into(), r: r.center(size, size), draw, magnify: false });
}
/// The key of the timer, the same as that of the music.
pub fn timer_key(ui: &mut Ui, r: Rect) {
    let Some(t) = &ui.st.timer else { return };
    let runs = t.paused.is_none();
    play_key(ui, TIMER_KEY, r, runs);
    let l = if runs { tr("Pause") } else { tr("Resume") };
    let s = ui.spot(r, l, r.h / 2.0, Act::TimerPause);
    (s.tip, s.pic) = (Some(l.into()), Some(TIMER_KEY.into()));
}
/// The timer beside the song. Pointed at, its ring becomes the key, like the wave of the music does.
fn twin(f: &mut Flow, st: &State) {
    let c = f.c;
    if st.call.is_some() {
        f.gap(9.0);
        f.add(28.0, |ui, r| face(ui, r.center(28.0, 28.0)));
        f.gap(9.0);
        f.add(32.0, |ui, r| mic_key(ui, r.center(32.0, 32.0)));
        f.gap(8.0);
        f.add(32.0, |ui, r| ear_key(ui, r.center(32.0, 32.0)));
        f.gap(7.0);
        return;
    }
    if st.twin() == Some(Twin::Downs) {
        f.gap(10.0);
        f.add(28.0, |ui, r| super::downs::mark(ui, r, 28.0));
        f.gap(9.0);
        f.sized(&super::downs::total(st), "888 MB", 13.0, 600, c.text);
        f.gap(15.0);
        return;
    }
    let Some(t) = &st.timer else { return };
    // The ring and the time are where the first pill has them, so they stay when one becomes the other.
    f.gap(8.0);
    f.add(32.0, |ui, r| {
        let r = r.center(32.0, 32.0);
        if t.paused.is_some() || st.over == Some(Over::Twin) {
            timer_key(ui, r);
        } else {
            timer_ring(ui, r, 28.0);
        }
    });
    f.gap(8.0);
    f.sized(&t.reads(), &most(t), 15.0, 600, c.text);
    f.gap(15.0);
}
/// What is left of a pill while the other one is open.
fn circle(ui: &mut Ui, i: Island) {
    let (st, r) = (ui.st, ui.p.area());
    if i == Island::Twin {
        if st.twin() == Some(Twin::Downs) {
            return super::downs::mark(ui, r, 30.0);
        }
        if st.call.is_none() {
            return timer_ring(ui, r, 30.0);
        }
        face(ui, r.center(30.0, 30.0));
        // Whoever is deaf is muted too, so the worse of the two is told.
        if let Some(c) = st.call.as_ref().filter(|c| c.muted) {
            let (key, glyph) = if c.deaf { (EAR_KEY, g::HEADPHONES) } else { (MIC_KEY, g::MIC_OFF) };
            let b = rect(r.cx() + 4.0, r.cy() + 4.0, 15.0, 15.0);
            super::call::unheard(ui, b);
            ui.out.sprites.push(Sprite { key: key.into(), r: b, draw: Drawn::Mute(glyph, true), magnify: false });
        }
        return;
    }
    cover(ui, st, r.center(30.0, 30.0), 0.5);
}

fn pill(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    // Two pills take no more of the bar than one does.
    let given = if st.split() { size(st, f.sh, Ctx { folded: None, ..ctx }, Island::Twin).0 + crate::layout::GAP } else { 0.0 };
    match st.pill() {
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Downs => {
            f.gap(10.0);
            f.add(28.0, |ui, r| super::downs::mark(ui, r, 28.0));
            f.gap(10.0);
            let (name, total) = (super::downs::name(st), super::downs::total(st));
            let w = f.sh.measure(&name, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(90.0, 200.0), |ui, r| {
                ui.text(&name, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(&total, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(18.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you", ["وكيل ينتظرك", "وكيلان ينتظرانك", "وكلاء ينتظرونك", "وكيلًا ينتظرونك"]),
                _ => plural(n, "agent at work", "agents at work", ["وكيل يعمل", "وكيلان يعملان", "وكلاء يعملون", "وكيلًا يعملون"]),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            let line = if t.playing { t.artist.as_str() } else { tr("Go on listening") };
            f.gap(8.0);
            f.add(30.0, |ui, r| cover(ui, st, r.center(30.0, 30.0), 0.4));
            f.gap(10.0);
            // The call has the second pill, so the time is told here.
            let time = st.timer.as_ref().filter(|_| st.call.is_some());
            let left = time.map(|t| t.reads());
            let told = time.map(|t| format!("{} {}", most(t), timer_name(st)));
            let more = if time.is_some() { 16.0 } else { 0.0 };
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(told.as_deref().unwrap_or(line), 11.5, 400, None).0 + more).ceil() + 2.0;
            let shown = w.min(210.0 - given).max(60.0);
            f.add(shown, |ui, r| {
                let full = ui.p.measure(&t.title, 13.0, 600);
                let (title, artist) = if line.is_empty() && time.is_none() { (r, None) } else { (rect(r.x, 6.0, r.w, 18.0), Some(rect(r.x, 23.0, r.w, 16.0))) };
                let style = Ui::style(13.0, 600, c.text, Align::Left);
                if full > r.w && st.cfg.look.marquee && st.look.animations {
                    ui.out.marquee = Some((title, t.title.clone(), style));
                } else {
                    ui.p.text(&t.title, title, style);
                }
                match (artist, time, &left) {
                    (Some(mut a), Some(t), Some(left)) => {
                        let ring = a.cut_left(more);
                        ui.p.ring(ring.x + 6.0, ring.cy(), 4.5, 2.0, t.part(), c.accent, c.track);
                        ui.text(&format!("{left} {}", timer_name(st)), a, 11.5, 400, c.dim);
                    }
                    (Some(a), ..) => ui.text(line, a, 11.5, 400, c.dim),
                    _ => {}
                }
            });
            f.gap(10.0);
            f.add(34.0, |ui, r| {
                let b = r.center(34.0, 34.0);
                // Pointed at, the wave becomes the key. What is paused shows it anyway: the same key, so nothing jumps at a click.
                if !t.playing || st.over == Some(Over::Pill) {
                    play_key(ui, MUSIC_KEY, b.center(32.0, 32.0), t.playing);
                } else {
                    ui.out.wave = Some((r.center(26.0, 20.0), music_color(st)));
                }
                let s = ui.spot(b, if t.playing { tr("Pause") } else { tr("Play") }, 17.0, Act::Media(Cmd::Toggle));
                (s.alt, s.pic) = (Act::Open(What::Menu(bar_menu(st, &What::Island(Island::Pill)))), Some(MUSIC_KEY.into()));
            });
            f.gap(8.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            f.gap(10.0);
            f.add(28.0, |ui, r| timer_ring(ui, r, 28.0));
            f.gap(10.0);
            f.sized(&t.reads(), &most(t), 15.0, 600, c.text);
            f.gap(8.0);
            let name = timer_name(st);
            let w = f.sh.measure(name, 12.5, 400, None).0.ceil() + 1.0;
            f.add(w, |ui, r| ui.out.sprites.push(Sprite { key: format!("name:{name}"), r: r.center(r.w, 20.0), draw: Drawn::Words(name.into(), 12.5, 400, c.dim), magnify: false }));
            f.gap(10.0);
            f.add(32.0, |ui, r| timer_key(ui, r.center(32.0, 32.0)));
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(t @ Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if t.to == To::Calendar => ui.p.icon(g::CALENDAR, r, 20.0, c.accent),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0 - given).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Comings => {
            let Some(n) = &st.comings else { return };
            let (who, does) = super::call::comings(&n.what);
            f.gap(8.0);
            f.add(28.0, |ui, r| {
                let r = r.center(28.0, 28.0);
                match &n.what {
                    News::Came(w) | News::Left(w) if w.len() == 1 => draw_sprite(ui.p, &c, &Drawn::Face(initial(&w[0])), r),
                    News::Came(w) | News::Left(w) => draw_sprite(ui.p, &c, &Drawn::Face(w.len().min(99).to_string()), r),
                    News::Alone => ui.p.icon(g::PERSON, r, 16.0, c.dim),
                }
            });
            f.gap(10.0);
            if n.what == News::Alone {
                f.text(&who, 13.0, 600, c.text);
                f.gap(14.0);
                let w = f.sh.measure(tr("Leave"), 13.0, 600, None).0.ceil() + 28.0;
                f.add(w, |ui, r| {
                    ui.button(r.center(w, 28.0), None, tr("Leave"), Kind::Normal, Act::Call(smooth_platform::discord::Cmd::Leave));
                });
                f.gap(10.0);
                return;
            }
            let w = f.sh.measure(&who, 13.0, 600, None).0.max(f.sh.measure(does, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w.min(230.0 - given).max(60.0), |ui, r| {
                ui.text(&who, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(does, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(18.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Back => {
            let Some(b) = &st.back else { return };
            let all = b.apps.len();
            let of = |n: usize| tr("{} of {}").replacen("{}", &n.to_string(), 1).replacen("{}", &all.to_string(), 1);
            f.gap(16.0);
            match b.stage {
                Return::Ask => {
                    f.icon(g::RESTART, 15.0, c.accent);
                    f.gap(10.0);
                    f.text(tr("Pick up where you left off?"), 13.0, 600, c.text);
                    f.gap(14.0);
                    for (label, kind, yes) in [(tr("Yes"), Kind::Primary, true), (tr("No"), Kind::Quiet, false)] {
                        let w = f.sh.measure(label, 13.0, 600, None).0.ceil() + 28.0;
                        f.add(w, |ui, r| {
                            ui.button(r.center(w, 28.0), None, label, kind, Act::BringBack(yes));
                        });
                        f.gap(4.0);
                    }
                    f.gap(6.0);
                }
                Return::Opening(n) => {
                    f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, n as f32 / all.max(1) as f32, c.accent, c.track));
                    f.gap(10.0);
                    f.text(tr("Opening your apps"), 13.0, 600, c.text);
                    f.gap(8.0);
                    f.sized(&of(n), &of(all), 12.5, 400, c.dim);
                    f.gap(18.0);
                }
                Return::Done(n) => {
                    f.icon(if n == all { g::CHECK } else { g::RESTART }, 14.0, if n == all { c.good } else { c.dim });
                    f.gap(10.0);
                    f.text(tr(if n == all { "Everything is back" } else { "Some did not open" }), 13.0, 600, c.text);
                    if n != all {
                        f.gap(8.0);
                        f.text(&of(n), 12.5, 400, c.dim);
                    }
                    f.gap(18.0);
                }
            }
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            let w = f.sh.measure(&k.from, 12.5, 400, None).0.min(110.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&k.from, r, 12.5, 400, c.dim));
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Mail(step) => {
            let Some(l) = &st.linking else { return };
            let (title, button) = super::mail::told(l);
            let (glyph, color) = match step {
                Step::On => (g::CHECK, c.good),
                Step::Refused => (g::KEY, c.bad),
                _ => (g::KEY, c.accent),
            };
            f.gap(16.0);
            f.icon(glyph, 15.0, color);
            f.gap(10.0);
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(&l.address, 11.5, 400, None).0.min(220.0)).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(&l.address, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(12.0);
            if let Some((label, act)) = button {
                let kind = if step == Step::Key { Kind::Normal } else { Kind::Primary };
                let w = f.sh.measure(label, 13.0, 600, None).0.ceil() + 28.0;
                f.add(w, |ui, r| {
                    ui.button(r.center(w, 28.0), None, label, kind, act);
                });
                f.gap(4.0);
            }
            if step != Step::Trying {
                f.add(28.0, |ui, r| {
                    ui.icon_button(r.center(28.0, 28.0), g::CLOSE, if step == Step::On { tr("Close") } else { tr("Cancel") }, Act::MailLink(None));
                });
            }
            f.gap(8.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st.sound.volume, st.sound.muted), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(title, start) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { format!("{} {min} {}", tr("in"), tr("min")) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0).center(24.0, 24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&format!("{} {}", tr("Code from"), k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    // A number runs from left to right in every language.
    let rtl = ui.p.mirrored();
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(if rtl { 2.0 * row.cx() - x - w } else { x }, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}

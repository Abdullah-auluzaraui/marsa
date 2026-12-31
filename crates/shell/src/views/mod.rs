//! What each piece of glass shows. Views only read the state; clicking returns an `Act`.
pub mod bar;
pub mod call;
pub mod clips;
mod downs;
pub mod home;
pub mod mail;
pub mod menu;
pub mod quick;
pub mod settings;
pub mod song;
pub mod start;
pub mod switcher;
pub mod update;
pub mod welcome;
pub mod widgets;

use crate::state::*;
use crate::ui::{Ctx, Ui};
use smooth_compose::painter::Shared;

/// Parts of the state. A view is painted again only when one of its parts changed.
pub mod topic {
    pub const CLOCK: u32 = 1;
    pub const MEDIA: u32 = 1 << 1;
    pub const SOUND: u32 = 1 << 2;
    pub const NET: u32 = 1 << 3;
    pub const POWER: u32 = 1 << 4;
    pub const STATS: u32 = 1 << 5;
    pub const APPS: u32 = 1 << 6;
    pub const ICONS: u32 = 1 << 7;
    pub const NOTES: u32 = 1 << 8;
    pub const TRAY: u32 = 1 << 9;
    pub const WEATHER: u32 = 1 << 10;
    pub const AGENDA: u32 = 1 << 11;
    pub const LISTS: u32 = 1 << 12;
    pub const TIMER: u32 = 1 << 13;
    pub const SEARCH: u32 = 1 << 14;
    pub const LIMITS: u32 = 1 << 15;
    pub const GITHUB: u32 = 1 << 16;
    pub const SCREEN: u32 = 1 << 17;
    pub const WALL: u32 = 1 << 18;
    pub const EDIT: u32 = 1 << 19;
    pub const PRIVACY: u32 = 1 << 20;
    pub const PILL: u32 = 1 << 21;
    pub const VIEW: u32 = 1 << 22;
    pub const UPDATE: u32 = 1 << 23;
    pub const KEYS: u32 = 1 << 24;
    pub const CALL: u32 = 1 << 25;
    pub const ALL: u32 = u32::MAX;
}

/// What a surface is called, for those who cannot see it.
pub fn title(st: &State, w: &What) -> String {
    use smooth_core::i18n::tr;
    match w {
        What::Home => tr("Home").into(),
        What::Timer => tr("Timer").into(),
        What::Call => tr("Voice call").into(),
        What::Calendar => tr("Calendar").into(),
        What::Start => tr("Start").into(),
        What::Code => tr("Login code").into(),
        What::Mail => tr("Codes from your mail").into(),
        What::Clips => tr("Clipboard").into(),
        What::Downs => tr("Downloads").into(),
        What::Island(smooth_core::config::Island::Twin) if st.twin() == Some(Twin::Downs) => tr("Downloads").into(),
        What::Shot => tr("Screenshot").into(),
        What::Update => tr("New version").into(),
        What::Quick(_) => tr("Quick settings").into(),
        What::Weather => tr("Weather").into(),
        What::Windows(id) => st.app_name(id),
        What::Carried(w) => st.wins.iter().find(|x| x.hwnd == *w).map_or(String::new(), |x| x.title.clone()),
        What::Settings(_) => tr("Settings").into(),
        What::Welcome(_) => smooth_core::i18n::tr(smooth_core::APP).into(),
        What::Switcher => tr("Switch windows").into(),
        What::Menu(Menu::Uninstall(id)) => menu::question(st, id),
        What::Menu(_) => tr("Menu").into(),
        What::Tip(t) => t.clone(),
        What::Island(i) if st.cfg.bar.together().contains(i) => tr("Disk, memory and processor").into(),
        What::Island(smooth_core::config::Island::Twin) if st.call.is_some() => tr("Voice call").into(),
        What::Island(i) | What::Widget(i) => settings::island_name(*i).into(),
    }
}

pub fn topics(w: &What) -> u32 {
    use smooth_core::config::Island as I;
    use topic::*;
    match w {
        What::Island(I::Pill) => PILL | MEDIA | TIMER | NOTES | ICONS | AGENDA | CLOCK | SOUND | LISTS | CALL,
        What::Island(I::Twin) => TIMER | MEDIA | CALL | ICONS | PILL | AGENDA | CLOCK,
        What::Timer => TIMER | VIEW,
        What::Call => CALL | SOUND | ICONS | VIEW,
        What::Island(I::Status) => NOTES | CLOCK | NET | SOUND | POWER | WEATHER | PRIVACY | KEYS,
        What::Island(I::Apps) | What::Widget(I::Apps) => APPS | ICONS,
        What::Island(I::Memory | I::Cpu | I::Disk | I::Network) => STATS,
        What::Widget(I::Memory | I::Cpu | I::Disk | I::Network) => STATS | ICONS,
        What::Island(I::Ai) | What::Widget(I::Ai) => LIMITS | CLOCK,
        What::Island(I::Github) | What::Widget(I::Github) => GITHUB,
        What::Island(I::ScreenTime) | What::Widget(I::ScreenTime) => SCREEN | ICONS | VIEW,
        What::Island(I::Wallpaper) | What::Widget(I::Wallpaper) => WALL | ICONS,
        What::Widget(_) => VIEW,
        What::Home => MEDIA | SOUND | TIMER | NOTES | ICONS | CLOCK | LISTS | EDIT | VIEW | UPDATE,
        What::Calendar => AGENDA | CLOCK | EDIT | VIEW,
        What::Start => SEARCH | ICONS | APPS | EDIT | VIEW,
        What::Code => PILL | VIEW,
        What::Mail => PILL | VIEW | EDIT,
        What::Clips => LISTS | ICONS | EDIT | VIEW | CLOCK,
        What::Downs => PILL,
        What::Shot => PILL | LISTS | ICONS | VIEW,
        What::Update => UPDATE | VIEW,
        What::Switcher => VIEW | ICONS | EDIT,
        What::Quick(_) => SOUND | NET | POWER | TRAY | ICONS | VIEW | EDIT | TIMER,
        What::Weather => WEATHER,
        What::Windows(_) => APPS | ICONS | SOUND,
        What::Carried(_) => APPS | ICONS,
        What::Menu(_) => VIEW,
        What::Tip(_) => 0,
        What::Settings(_) | What::Welcome(_) => VIEW | EDIT | ICONS | UPDATE | CALL,
    }
}

/// The key of whatever shows the timer and nothing else.
pub const TIMED: &str = "timer";
/// While this stays the same a change is painted in place; when it differs, the content cross-fades.
pub fn key(st: &State, ctx: Ctx, w: &What) -> String {
    use smooth_core::config::Island as I;
    match w {
        What::Island(i) if ctx.folded == Some(*i) => format!("folded{}", st.cover().map_or("", |_| st.track.as_ref().map_or("", |t| t.title.as_str()))),
        // The same as the timer has in the first pill: one becomes the other.
        What::Island(I::Twin) if st.twin() == Some(Twin::Timer) => TIMED.into(),
        What::Island(I::Twin) if st.twin() == Some(Twin::Downs) => "downs".into(),
        What::Island(I::Twin) => "call".into(),
        What::Island(I::Pill) => match st.pill() {
            Pill::Media => format!("m{}", st.track.as_ref().map_or("", |t| t.title.as_str())),
            Pill::Shot => format!("s{}", st.shot.map_or(0, |s| s.id)),
            Pill::Comings => format!("n{:?}", st.comings.as_ref().map(|n| &n.what)),
            Pill::Timer => TIMED.into(),
            Pill::Back => format!("b{:?}", st.back.as_ref().map(|b| std::mem::discriminant(&b.stage))),
            Pill::Toast => st.toast.as_ref().map_or(String::new(), |t| format!("t{}{}", t.note.id, t.note.title)),
            p => format!("{p:?}"),
        },
        What::Island(i) if st.cfg.bar.together().contains(i) => "gauges".into(),
        // A device that runs low, or no longer does, comes and goes softly.
        What::Island(I::Status) => format!("status{:?}", st.gear.iter().filter(|g| g.low()).map(|g| &g.id).collect::<Vec<_>>()),
        What::Island(i) => format!("{i:?}"),
        What::Widget(i) if st.cfg.bar.together().contains(i) => "gauges".into(),
        What::Timer => TIMED.into(),
        What::Call => "call".into(),
        What::Home if song::large(st) => {
            let is = song::sings(st).then(|| st.found());
            // The words of another song begin at the top again.
            let text = matches!(is, Some(Some(smooth_core::lyrics::Found::Text(_)))).then(|| st.track.as_ref().map(|t| (&t.title, &t.artist)));
            format!("music{:?}{text:?}", is.map(|f| f.map(std::mem::discriminant)))
        }
        What::Home => format!("home{:?}", st.tab),
        What::Calendar => format!("calendar{}", st.month),
        // Its number gives way to the bolt, and the other way round.
        What::Quick(q @ (Quick::Main | Quick::Bluetooth)) => format!("quick{q:?}{:?}", st.gear.iter().map(|g| g.charging).collect::<Vec<_>>()),
        What::Clips => format!("clips{:?}", st.sort),
        What::Start => format!("start{}", st.draft(Field::Search).is_empty()),
        What::Update => format!("update{:?}", std::mem::discriminant(&st.update.stage)),
        What::Mail => format!("mail{:?}", st.linking.as_ref().map(|l| l.step)),
        w => format!("{w:?}"),
    }
}

/// Size in units of the interface, before scaling.
pub fn size(st: &State, sh: &Shared, ctx: Ctx, w: &What) -> (f32, f32) {
    match w {
        What::Island(i) => bar::size(st, sh, ctx, *i),
        What::Home => home::size(st, ctx),
        What::Timer => home::TIMER_SIZE,
        What::Call => call::size(st),
        What::Calendar => home::calendar_size(st, ctx),
        What::Start => start::size(st, ctx),
        What::Code => bar::CODE_SIZE,
        What::Mail => mail::size(st, sh),
        What::Clips => clips::size(ctx),
        What::Downs => downs::size(st),
        What::Shot => clips::shot_size(st),
        What::Update => update::size(st, sh, ctx),
        What::Switcher => switcher::size(st, ctx),
        What::Quick(q) => quick::size(st, ctx, *q),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::size(st, ctx, w),
        What::Carried(_) => widgets::PREVIEW,
        What::Menu(m) => menu::size(st, sh, m),
        What::Tip(t) => (sh.measure(t, 12.5, 400, None).0.min(420.0).ceil() + 22.0 + if swatch(t).is_some() { 22.0 } else { 0.0 }, 30.0),
        What::Settings(_) => (settings::W.min(ctx.w - 24.0), settings::H.min(ctx.h - 90.0)),
        What::Welcome(_) => welcome::SIZE,
    }
}

/// One of the gauges that share an island is open: the cards stay where they are at the top, and the rest follows the choice.
pub fn gauges(st: &State, w: &What) -> bool {
    matches!(w, What::Widget(i) if st.cfg.bar.together().contains(i))
}
/// Whether one simply takes the place of the other, as colours under a moving pointer do.
pub fn flows(st: &State, a: &What, b: &What) -> bool {
    use smooth_core::config::Island as I;
    // The timer moves from one pill to the other, if that shows the same.
    if gauges(st, a) && gauges(st, b) || a != b && [a, b].iter().all(|w| matches!(w, What::Island(I::Pill | I::Twin))) {
        return true;
    }
    matches!((a, b), (What::Tip(a), What::Tip(b)) if swatch(a).is_some() && swatch(b).is_some())
}
/// A tip that names a colour shows it too.
fn swatch(t: &str) -> Option<smooth_core::color::Color> {
    t.starts_with('#').then(|| smooth_core::color::Color::parse(t)).flatten()
}

/// Corner radius of the glass.
pub fn radius(w: &What, h: f32) -> f32 {
    match w {
        What::Island(_) => (h / 2.0).min(24.0),
        What::Menu(_) => 18.0,
        What::Carried(_) => 15.0,
        What::Tip(_) => 11.0,
        What::Widget(_) | What::Weather | What::Windows(_) => 24.0,
        _ => 28.0,
    }
}

pub fn draw(ui: &mut Ui, w: &What) {
    match w {
        What::Island(i) => bar::draw(ui, *i),
        What::Home => home::draw(ui),
        What::Timer => home::timer_panel(ui),
        What::Call => call::draw(ui),
        What::Calendar => home::calendar(ui),
        What::Start => start::draw(ui),
        What::Code => bar::code(ui),
        What::Mail => mail::draw(ui),
        What::Clips => clips::draw(ui),
        What::Downs => downs::draw(ui),
        What::Shot => clips::shot(ui),
        What::Update => update::draw(ui),
        What::Switcher => switcher::draw(ui),
        What::Quick(q) => quick::draw(ui, *q),
        What::Widget(_) | What::Weather | What::Windows(_) | What::Carried(_) => widgets::draw(ui, w),
        What::Menu(m) => menu::draw(ui, m),
        What::Tip(t) => {
            let mut a = ui.p.area();
            if let Some(c) = swatch(t) {
                a.cut_left(9.0);
                ui.p.fill(a.cut_left(16.0).center(16.0, 16.0), 5.0, c);
            }
            ui.center(t, a.inset(6.0, 0.0), 12.5, 400, ui.c.text)
        }
        What::Settings(p) => settings::draw(ui, *p),
        What::Welcome(n) => welcome::draw(ui, *n),
    }
}

/// What lies below the rest and changes on its own, if `draw` declared it. In the same places as there.
pub fn under(ui: &mut Ui, w: &What) {
    if *w == What::Home {
        home::under(ui);
    }
}

/// The scrolled part, if `draw` declared one. The area is as wide as the window onto it.
pub fn body(ui: &mut Ui, w: &What) {
    match w {
        What::Home => home::body(ui),
        What::Start => start::body(ui),
        What::Clips => clips::body(ui),
        What::Quick(q) => quick::body(ui, *q),
        What::Settings(p) => settings::body(ui, *p),
        What::Update => update::body(ui),
        What::Widget(_) | What::Weather | What::Windows(_) => widgets::body(ui, w),
        _ => {}
    }
}

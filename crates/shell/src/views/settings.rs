//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
/// What it takes to find clear covers.
pub const CLEAR: &str = "Browsers hand out tiny ones. Sends the title and the artist to the search of Apple and of YouTube";
const NAV: f32 = 216.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Pill => (g::HOME, tr("Pill")),
        Page::Music => (g::MUSIC, tr("Music")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI")),
        Page::Feeds => (g::CLOCK, tr("Clock and weather")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(tr(smooth_core::APP), top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    // On a low screen all of them still fit.
    let each = (nav.h / Page::ALL.len() as f32).min(40.0);
    for x in Page::ALL {
        let r = nav.cut_top(each).inset(0.0, 1.5);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(11.0, 0.0);
        ui.p.icon(gl, q.cut_left(18.0), 15.0, if on { c.accent } else { c.dim });
        q.cut_left(11.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.icon_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true, card: a, nth: None };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    rows(&mut List { ui, a, dry: false, card: a, nth: None }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// The row that was drawn last.
    card: Rect,
    /// Its number in a family; `None`: it stands alone.
    nth: Option<usize>,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    fn section(&mut self, s: &str) {
        self.a.cut_top(8.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(4.0, 0.0), 12.5, 600, self.ui.c.dim);
        }
    }
    /// A setting and those that mean something only with it, in one card. `f` lays out the first row and then the others.
    fn family(&mut self, f: impl Fn(&mut Self)) {
        if self.dry {
            return f(self);
        }
        let all = self.a;
        self.dry = true;
        f(self);
        let h = all.h - self.a.h;
        (self.a, self.dry, self.nth) = (all, false, Some(0));
        self.ui.p.fill(rect(all.x, all.y, all.w, h).inset(0.0, 3.0), 14.0, self.ui.c.card);
        f(self);
        self.nth = None;
    }
    /// The frame of one setting, with a control of width `ctl`; returns the place for it.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.a.cut_top(if sub.is_empty() { 50.0 } else { 62.0 }).inset(0.0, 3.0);
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        let mut q = r.inset(16.0, 0.0);
        match &mut self.nth {
            None => self.ui.p.fill(r, 14.0, c.card),
            Some(n) => {
                if *n > 0 {
                    q.cut_left(20.0);
                    self.ui.p.fill(rect(q.x, r.y - 3.5, q.w, 1.0), 0.0, c.line);
                }
                *n += 1;
            }
        }
        self.card = r;
        if title == self.ui.st.aim {
            self.ui.out.ring = Some((r, 14.0));
        }
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.dim);
        }
        Some(q)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(q) = self.row(title, sub, 44.0) {
            // The whole card is the switch, so all of it lights up.
            let s = self.ui.toggle(q, on, title, act);
            (s.r, s.glow) = (self.card, Some(14.0));
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        let w = items.iter().map(|i| self.ui.p.measure(i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 32.0) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let v: Vec<_> = items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect();
        let from = self.ui.out.spots.len();
        self.ui.segments(r, &v);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 32.0) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn mailbox(&mut self, a: &str) {
        use smooth_platform::mail::News;
        let st = self.ui.st;
        if st.linking.as_deref() == Some(a) {
            let w = (self.a.w - 32.0) * 0.36;
            if let Some(q) = self.row(a, tr("Waiting for the app password"), w + 40.0) {
                self.ui.icon_button(rect(q.right() - 30.0, q.cy() - 15.0, 30.0, 30.0), g::CLOSE, tr("Cancel"), Act::MailLink(None));
                self.ui.field(rect(q.right() - w - 40.0, q.cy() - 17.0, w, 34.0), Field::MailKey, tr("Or paste it here"), None, 13.0);
            }
            return self.steps(a);
        }
        let k = a.to_string();
        let remove = Act::Set(Rc::new(move |c| c.alerts.mail.retain(|x| *x != k)));
        let now = match st.mail.get(a) {
            Some(News::Refused) => {
                let (again, gone) = (tr("Connect again"), tr("Remove"));
                let w = [again, gone].map(|s| self.ui.p.measure(s, 13.0, 600) + 32.0);
                if let Some(mut q) = self.row(a, tr("The password is not accepted"), w[0] + w[1] + 8.0) {
                    let mut place = |w| {
                        let r = q.cut_right(w);
                        q.cut_right(8.0);
                        rect(r.x, r.cy() - 16.0, w, 32.0)
                    };
                    let (r, s) = (place(w[0]), place(w[1]));
                    self.ui.button(r, None, again, Kind::Primary, Act::MailLink(Some(a.into()))).detail = a.into();
                    self.ui.button(s, None, gone, Kind::Normal, remove).detail = a.into();
                }
                return;
            }
            Some(News::Lost) => tr("Out of reach; tried again by itself"),
            Some(_) => tr("Connected"),
            None => tr("Connecting…"),
        };
        self.button(a, now, tr("Remove"), remove);
    }
    /// How to get the password for a mailbox. The browser takes the place of the settings; the pill leads back.
    fn steps(&mut self, address: &str) {
        let Some(p) = smooth_core::mail::provider(address) else { return };
        let mut n = 0;
        if p.twice.is_some() {
            let s = match p.owner {
                // It asks for one whenever a sign-in looks new, and the page for the password then turns people away.
                "Google" => tr("Turn on 2-step verification in your Google account. A code on your phone when you sign in does not mean that it is on: see what the page says").into(),
                _ => tr("Your account needs 2-step verification: besides the password, {} asks you to confirm on your phone").replace("{}", p.owner),
            };
            n += 1;
            self.step(n, &s, Some((tr("Check it").into(), Kind::Normal, Act::MailPage(Errand::Twice))));
        }
        let make = match p.owner {
            "Apple" => tr("On the page, open “Sign-In and Security”, then “App-Specific Passwords”, and make one called Marsa"),
            "Yahoo" => tr("On the page, choose “Create app password” and call it Marsa. If that is not there, Yahoo does not offer it for your account"),
            _ => tr("On the page, type Marsa as the name and create the password. If Google says that the setting is not available, 2-step verification is most likely still off"),
        };
        self.step(n + 1, make, Some((tr("Open the {} page").replace("{}", p.owner), Kind::Primary, Act::MailPage(Errand::Key))));
        self.step(n + 2, tr("Copy the password, sixteen letters. Marsa takes it from the clipboard by itself"), None);
        self.line(tr("This password opens your whole mailbox. Marsa keeps it only on this PC and looks for nothing but codes. You can delete it in your account at any time."), 36.0, 0.0);
        self.a.cut_top(6.0);
    }
    fn step(&mut self, n: usize, s: &str, button: Option<(String, Kind, Act)>) {
        let w = button.as_ref().map_or(0.0, |b| self.ui.p.measure(&b.0, 13.0, 600) + 32.0);
        let r = self.line(s, 66.0, if w > 0.0 { w + 14.0 } else { 0.0 });
        if self.dry {
            return;
        }
        let c = self.ui.c;
        self.ui.p.circle(r.x + 46.0, r.cy(), 10.0, c.track);
        self.ui.center(&n.to_string(), rect(r.x + 36.0, r.cy() - 10.0, 20.0, 20.0), 12.0, 600, c.text);
        if let Some((label, kind, act)) = button {
            self.ui.button(rect(r.right() - 16.0 - w, r.cy() - 16.0, w, 32.0), None, &label, kind, act).detail = s.into();
        }
    }
    /// Words inside a card, on as many lines as they need, with that much free before and after them.
    fn line(&mut self, s: &str, before: f32, after: f32) -> Rect {
        let w = self.a.w - before - after - 16.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h.max(32.0) + 10.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + before, r.cy() - h / 2.0, w, h), 12.5, self.ui.c.dim);
        }
        r
    }
    fn note(&mut self, s: &str) {
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Pill => tr("Pill"),
        Island::Twin => tr("Timer"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
    }
}

/// Where the settings of what somebody is looking at are. `None`: there is nothing to decide about it.
pub fn goal(st: &State, w: &What) -> Option<Goal> {
    let (page, row, name) = match w {
        What::Island(Island::Pill) => match st.pill() {
            Pill::Toast if st.toast.as_ref().is_some_and(|t| t.to == To::Calendar) => (Page::Feeds, tr("Remind me"), tr("Reminders")),
            Pill::Toast => (Page::Alerts, "", tr("Notifications")),
            Pill::Agents => (Page::Ai, tr("Agents"), "T3 Code"),
            Pill::Back => (Page::General, tr("Open apps again after a restart"), tr("Last session")),
            Pill::Comings => (Page::Pill, tr("Tell me who comes and goes"), tr("Voice call")),
            Pill::Shot => return goal(st, &What::Shot),
            Pill::Code | Pill::Key(_) => return goal(st, &What::Code),
            Pill::Next(..) => return goal(st, &What::Calendar),
            Pill::Timer => return goal(st, &What::Timer),
            Pill::Downs => return goal(st, &What::Downs),
            Pill::Media => (Page::Music, "", tr("Music")),
            _ => return goal(st, &What::Home),
        },
        What::Home if super::song::large(st) => (Page::Music, "", tr("Music")),
        What::Home => (Page::Pill, "", tr("Pill")),
        What::Island(Island::Twin) if st.call.is_some() => (Page::Pill, tr("Show the call"), tr("Voice call")),
        What::Call => (Page::Pill, tr("Show the call"), tr("Voice call")),
        What::Island(Island::Twin) if st.twin() == Some(Twin::Downs) => return goal(st, &What::Downs),
        What::Downs => (Page::Pill, tr("Show downloads"), tr("Downloads")),
        What::Timer | What::Island(Island::Twin) => (Page::Pill, tr("Length of a focus"), tr("Timer")),
        What::Shot => (Page::Pill, tr("Screenshots"), tr("Screenshots")),
        What::Code => (Page::Alerts, tr("Offer login codes"), tr("Login code")),
        What::Calendar => (Page::Feeds, "", tr("Clock and calendar")),
        What::Weather => (Page::Feeds, tr("Town"), tr("Weather")),
        What::Start => (Page::Search, "", tr("Start and search")),
        What::Clips => (Page::Pill, tr("Remember what I copy"), tr("Clipboard")),
        What::Island(Island::Status) | What::Widget(Island::Status | Island::Pill | Island::Twin) => return None,
        What::Island(Island::Apps) | What::Widget(Island::Apps) | What::Windows(_) => (Page::Bar, tr("Magnify icons"), tr("Apps")),
        What::Island(Island::Ai) | What::Widget(Island::Ai) => (Page::Ai, "", tr("AI limits")),
        What::Island(i) | What::Widget(i) => (Page::Bar, island_name(*i), island_name(*i)),
        _ => return None,
    };
    Some(Goal { page, row, name })
}
/// The menu of a place on the bar. `w`: the island, or what that part of it opens.
pub fn bar_menu(st: &State, w: &What) -> Menu {
    match w {
        // Between the gauges that share an island none of them is meant.
        What::Island(i) if st.cfg.bar.together().contains(i) => Menu::Bar(None, None),
        What::Island(i) | What::Widget(i) => Menu::Bar(Some(*i).filter(|i| !i.fixed()), goal(st, w)),
        _ => Menu::Bar(None, goal(st, w)),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr(smooth_core::APP));
            l.pick(tr("Language"), "", picks!(cfg.general.language, general.language; tr("Automatic") => Lang::Auto, "English" => Lang::En, "العربية" => Lang::Ar));
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.section("Windows");
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.pick(
                tr("Open apps again after a restart"),
                tr("And put their windows where they were"),
                picks!(cfg.general.again, general.again; tr("Never") => Again::Never, tr("Ask") => Again::Ask, tr("Always") => Again::Always),
            );
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides everything while a game is full screen and leaves it every key but the Windows key"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            l.pick(tr("Theme"), "", picks!(cfg.look.theme, look.theme; tr("Dark") => Theme::Dark, tr("Light") => Theme::Light, tr("Like Windows") => Theme::Auto));
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            l.section(tr("Size and typeface"));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.section(tr("Motion"));
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            if !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            l.family(|l| {
                l.pick(
                    tr("Hide by itself"),
                    tr("Touch the edge of the screen to bring it back"),
                    picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
                );
                if cfg.bar.hide == Hide::Never {
                    l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true);
                }
            });
            match cfg.bar.hide {
                Hide::Never => {}
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.section(tr("Islands"));
            l.note(tr("Drag islands along the bar to arrange them."));
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed()) {
                let on = cfg.bar.order.contains(&i);
                l.family(|l| {
                    l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
                    if on && i == Island::Github {
                        l.field(tr("User name"), tr("Shows public contributions of this user"), Field::Github, "GitHub");
                    }
                });
            }
            l.pick(
                tr("Disk, memory and processor"),
                tr("Together they take less room; each ring still opens its own details"),
                picks!(cfg.bar.gauges, bar.gauges; tr("Together") => Gauges::Together, tr("Apart") => Gauges::Apart),
            );
            l.section(tr("Apps"));
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Pill => {
            l.section(tr("In the panel"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("What you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.section(tr("Timer and focus"));
            let min = |n: i64| format!("{n} {}", tr("min"));
            l.pick(tr("Length of a focus"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; &min(15) => 15, &min(25) => 25, &min(45) => 45, &min(60) => 60, &min(90) => 90));
            l.toggle(tr("Sound when the time is up"), tr("For the timer and for focus"), cfg.home.timer_sound, |c| c.home.timer_sound ^= true);
            l.section(tr("Voice call"));
            l.family(|l| {
                l.toggle(tr("Show the call"), tr("Shows your call in Discord, with keys for the microphone and the sound"), cfg.home.call, |c| c.home.call ^= true);
                if cfg.home.call {
                    l.toggle(tr("Quiet the music while others talk"), tr("It comes back by itself when they are silent"), cfg.home.quiet_music, |c| c.home.quiet_music ^= true);
                    l.toggle(tr("Ring while others talk"), tr("Lights up around the picture of the call"), cfg.home.voice_ring, |c| c.home.voice_ring ^= true);
                    l.toggle(tr("Tell me when I talk while muted"), tr("Goes by how loud your microphone is; nothing is recorded"), cfg.home.unheard, |c| c.home.unheard ^= true);
                    l.toggle(tr("Tell me who comes and goes"), tr("Also when only you are left. The server of the room has to be open in Discord"), cfg.home.comings, |c| c.home.comings ^= true);
                }
            });
            l.section(tr("Downloads"));
            l.toggle(tr("Show downloads"), tr("What your browser is fetching, and a word when it is there"), cfg.home.downloads, |c| c.home.downloads ^= true);
            l.section(tr("Clipboard"));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What passes through"));
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            let sec = |n: u32| format!("{n} {}", tr("s"));
            l.pick(tr("For how long"), tr("Screenshots and notifications in the pill"), picks!(cfg.alerts.seconds, alerts.seconds; &sec(4) => 4, &sec(6) => 6, &sec(10) => 10, &sec(20) => 20));
        }
        Page::Music => {
            l.section(tr("Song"));
            // These two belong to the panel, whose own switch is on the page of the pill.
            if cfg.home.media {
                l.toggle(tr("Remember the size of the song"), tr("The panel opens the way you left it: large or small"), cfg.home.keep_music_size, |c| c.home.keep_music_size ^= true);
                l.toggle(tr("Words of the song"), tr("Shown in time on the large song. Sends the title and the artist to LRCLIB"), cfg.home.lyrics, |c| c.home.lyrics ^= true);
            } else {
                l.note(tr("Music is hidden in the panel, and with it the large song and its words. You can show it under Pill."));
            }
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.section(tr("Cover"));
            l.toggle(tr("Find clear covers"), tr(CLEAR), cfg.home.clear_covers, |c| c.home.clear_covers ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
        }
        Page::Search => {
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.toggle(tr("Convert currencies"), tr("“100 usd to sar”. Gets the rates of the day from Exchange Rate API; what you type is not sent"), cfg.search.currency, |c| {
                c.search.currency ^= true
            });
            l.note(tr("Type a sum to calculate it, “10 km in miles” to convert, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("How they arrive"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.toggle(tr("Count on the bar"), tr("Beside the clock; a click shows them"), cfg.alerts.count, |c| c.alerts.count ^= true);
            l.section(tr("Login codes"));
            l.family(|l| {
                l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
                if !cfg.alerts.codes {
                    return;
                }
                let known = cfg.alerts.mail.iter();
                let new = st.linking.iter().filter(|a| !cfg.alerts.mail.contains(a));
                known.chain(new).for_each(|a| l.mailbox(a));
                if st.linking.is_none() {
                    l.field(tr("Codes from your mail"), tr("Gmail, iCloud or Yahoo"), Field::Mail, "name@gmail.com");
                }
            });
            if !cfg.alerts.muted.is_empty() {
                l.section(tr("Muted programs"));
            }
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            l.section("Windows");
            if st.notes_denied {
                l.button(tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"), tr("Open settings"), Act::Url("ms-settings:privacy-notifications".into()));
            }
            l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.family(|l| {
                l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
                if cfg.general.alt_tab {
                    use smooth_core::config::Switcher::*;
                    l.pick(tr("How it looks"), "", picks!(cfg.general.switcher, general.switcher; tr("Pictures") => Grid, tr("List") => List));
                }
            });
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle("Win+V", if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Pill") }, cfg.general.clips_key, |c| {
                c.general.clips_key ^= true
            });
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("Where the limits come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub =
                        format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits", ["حساب واحد له حدود", "حسابان لهما حدود", "حسابات لها حدود", "حسابًا لها حدود"]));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            l.toggle("Claude Code", tr("Asks the program itself, which costs nothing"), cfg.ai.claude, |c| c.ai.claude ^= true);
            if cfg.ai.claude {
                // Its status line says the same.
            } else if st.claude_ready {
                l.row("Claude Code", tr("Connected: limits update while you use it"), 0.0);
            } else {
                l.button("Claude Code", tr("Reads your limits from its status line, never your account"), tr("Connect"), Act::ClaudeSetup);
            }
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits", ["حساب واحد له حدود", "حسابان لهما حدود", "حسابات لها حدود", "حسابًا لها حدود"]),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Clock"));
            l.pick(tr("Time format"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, &format!("24 {}", tr("h")) => Clock::H24, &format!("12 {}", tr("h")) => Clock::H12));
            for (i, (name, _)) in cfg.feeds.cities.iter().enumerate() {
                l.button(
                    name,
                    tr("In the calendar"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.cities.len() {
                            c.feeds.cities.remove(i);
                        }
                    })),
                );
            }
            // As many as the calendar has room for.
            if cfg.feeds.cities.len() < 4 {
                l.field(tr("The time elsewhere"), tr("A large city; shown in the calendar"), Field::City, tr("Search for a city"));
                let typed = st.draft(Field::City).trim();
                for (n, z) in smooth_core::zones::cities(&st.zones, typed).into_iter().take(if typed.is_empty() { 0 } else { 5 }) {
                    l.button(n, st.zones.iter().find(|x| x.0 == z).map_or("", |x| &x.1), tr("Choose"), Act::City(n.into(), z.into()));
                }
            }
            l.section(tr("Calendar"));
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.family(|l| {
                l.pick(
                    tr("Remind me"),
                    tr("The pill says when an event is due"),
                    picks!(cfg.feeds.remind, feeds.remind; tr("At the start") => Remind::Start, tr("10 min before") => Remind::Before, tr("Off") => Remind::Off),
                );
                if cfg.feeds.remind != Remind::Off {
                    l.toggle(tr("Sound of a reminder"), tr("Silent while you focus or do not want to be disturbed"), cfg.feeds.remind_sound, |c| c.feeds.remind_sound ^= true);
                }
            });
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.family(|l| {
                    l.button(
                        tr("Town"),
                        &[&t.name, &t.region].map(|s| s.as_str()).into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(", "),
                        tr("Remove"),
                        Act::Set(Rc::new(|c| c.weather.town = None)),
                    );
                    l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
                }),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere. Login codes are forgotten when Marsa closes, unless you pin one."));
            if let Some(to) = goal(st, &What::Clips) {
                l.button(tr("What you copied"), tr("Passwords from password managers are always skipped"), tr("Open settings"), Act::Settings(to));
            }
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub, clear covers (the title and the artist go to Apple and YouTube), the words of songs (the same goes to LRCLIB), exchange rates (Exchange Rate API, without what you type), and the mailboxes you add (Gmail, iCloud or Yahoo; Marsa looks for login codes on this PC, keeps no message and sends nothing on). Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section(tr(smooth_core::APP));
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| format!("{} {}", tr("looked at"), st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Marsa {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            l.toggle(tr("Look for new versions"), tr("Asks GitHub a few times a day; nothing is installed by itself"), cfg.general.updates, |c| c.general.updates ^= true);
            l.note(tr("Based on Smooth by fursonek. Free software under the GPL 3.0 licence, not connected with Microsoft."));
            l.button(tr("Licences"), tr("What Marsa is made from, and under which terms"), tr("Open"), Act::Licences);
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 290.0) else { return };
    let c = l.ui.c;
    let choices = ["", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let col = smooth_core::color::Color::parse(hex).unwrap_or(st.accent);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if hex.is_empty() {
            l.ui.center("A", r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = if hex.is_empty() { tr("Automatic") } else { hex };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A renamed row would silently no longer be pointed out.
    #[test]
    fn goals_lead_to_rows_that_exist() {
        let source = include_str!("settings.rs").split("fn rows(").nth(1).unwrap();
        let st = State::new(Config::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, tongue: Default::default() });
        let panels = [
            What::Home,
            What::Timer,
            What::Call,
            What::Island(Island::Twin),
            What::Shot,
            What::Code,
            What::Calendar,
            What::Weather,
            What::Start,
            What::Clips,
            What::Downs,
            What::Windows(String::new()),
        ];
        for w in panels.into_iter().chain(Island::ALL.iter().map(|i| What::Widget(*i))) {
            let Some(to) = goal(&st, &w) else { continue };
            let island = Island::ALL.iter().any(|i| !i.fixed() && island_name(*i) == to.row);
            let source = source.split(&format!("\n        Page::{:?} => {{", to.page)).nth(1).unwrap().split("\n        }\n").next().unwrap();
            assert!(to.row.is_empty() || island || source.contains(&format!("(tr(\"{}\")", to.row)) || source.contains(&format!("tr(\"{}\"),", to.row)), "{w:?}: {to:?}");
        }
        assert_eq!(goal(&st, &What::Home).unwrap().page, Page::Pill);
        assert_eq!(bar_menu(&st, &What::Widget(Island::Memory)), Menu::Bar(Some(Island::Memory), goal(&st, &What::Widget(Island::Memory))));
        assert_eq!(goal(&st, &What::Switcher), None);
    }
}

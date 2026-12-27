//! The pill's main panel: music, timer, things kept. And the clock's: the calendar.
use super::bar::{greeting, music_color, play_key, timer_key, timer_ring, MUSIC_KEY};
use crate::scene::{self, Scene};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::color::Color;
use smooth_core::date::{clock, countdown, minutes};
use smooth_core::i18n::{long_date, month, tr, weekday_short};
use smooth_core::lyrics;
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};
use smooth_platform::media::{Cmd, Repeat, Source, Track};
use std::rc::Rc;

pub const W: f32 = 456.0;
const PAD: f32 = 18.0;
/// The same for the large song.
const SIDE: f32 = 24.0;
const LIST: f32 = 186.0;
/// The greeting and the clock, with the space below them.
const HEAD: f32 = 62.0;
const CARD: f32 = 116.0;
/// What to go back to, below the song.
const BACK: f32 = 56.0;
/// What the large song has below its cover: the title, how far it is, and its keys.
pub const FOOT: f32 = 155.0;
/// The line that is sung and the next one, below the artist.
const WORDS: f32 = 62.0;
const CALENDAR_W: f32 = 400.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.notifications, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1);
    let start = first.week_start(st.cfg.general.week_starts_monday);
    ((first.days() - start.days()) as usize + first.month_len() as usize).div_ceil(7)
}
fn agenda_height(st: &State) -> f32 {
    let n = st.agenda(st.day).len();
    if n == 0 {
        40.0
    } else {
        n.min(4) as f32 * 40.0
    }
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let h = &st.cfg.home;
    if large(st) {
        return (W, (scene::height(st.cover().map(|c| &*c.px)) + words(st) + back(st)).min(ctx.h - 24.0));
    }
    let mut y = PAD + HEAD;
    if h.media && st.track.is_some() {
        y += CARD + back(st) + 10.0;
    }
    if h.timer {
        y += 52.0 + 10.0;
    }
    if tab(st).is_some() {
        y += 36.0 + 10.0 + LIST + 10.0;
    }
    // Below the last part there is the margin instead of the gap.
    (W, (y - 10.0 + PAD).min(ctx.h - 24.0))
}
/// Elsewhere, in the calendar; as many as fit beside each other.
const CITIES: usize = 4;
fn cities_height(st: &State) -> f32 {
    if st.cfg.feeds.cities.is_empty() {
        0.0
    } else {
        56.0
    }
}
fn cities(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let n = st.cfg.feeds.cities.len().min(CITIES);
    for (((name, _), ahead), r) in st.cfg.feeds.cities.iter().zip(&st.ahead).zip(r.columns(n.max(1), 8.0)) {
        ui.p.fill(r, 12.0, c.card);
        let q = r.inset(10.0, 0.0);
        let (m, day) = smooth_core::zones::there(st.now, *ahead);
        let mut top = rect(q.x, q.y + 6.0, q.w, 16.0);
        ui.text(&clock(m, st.h24()), rect(q.x, q.y + 21.0, q.w, 20.0), 13.5, 600, c.text);
        if day != 0 {
            // The mark keeps the sign in front in Arabic.
            ui.right(&format!("\u{200e}{day:+}"), top.cut_right(18.0), 11.0, 600, c.dim);
        }
        ui.text(name, top, 11.5, 400, c.dim);
        // What the mark means, and all of a long name.
        let tip = format!("{name} · {}", long_date(st.today().add(day)));
        let s = ui.spot(r, &tip, 0.0, Act::None);
        (s.glow, s.tip) = (None, Some(tip.clone()));
    }
}

pub fn calendar_size(st: &State, ctx: Ctx) -> (f32, f32) {
    let y = PAD + 28.0 + 8.0 + 34.0 + 22.0 + weeks(st) as f32 * 40.0 + 8.0 + cities_height(st) + agenda_height(st) + 8.0 + 40.0 + PAD - 4.0;
    (CALENDAR_W, y.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    if large(st) {
        return song_large(ui);
    }
    let (c, h) = (ui.c, &st.cfg.home);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut head = a.cut_top(HEAD);
    head.cut_bottom(12.0);
    let set = head.cut_right(36.0);
    if let Some(to) = super::settings::goal(st, &What::Home) {
        ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, &to.label(), Act::Settings(to));
    }
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&long_date(st.today()), rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if h.media && st.track.is_some() {
        a.cut_top(CARD + back(st));
        media(ui);
        a.cut_top(10.0);
    }
    if h.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(10.0);
    }
    if let Some(on) = tab(st) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Stash => (tr("Stash"), 0),
                    Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
            })
            .collect();
        ui.segments(a.cut_top(36.0), &items);
        a.cut_top(10.0);
        let mut list = a.cut_top(LIST);
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
            }
        } else {
            let extra = if on == Tab::Todo { 0.0 } else { 34.0 };
            ui.out.body = Some((list, rows as f32 * row_height(on) + extra));
        }
    }
}

/// Whether the song has the whole panel.
pub fn large(st: &State) -> bool {
    st.large && st.cfg.home.media && st.track.is_some()
}
/// What the panel is made of while the song has all of it.
fn scene(st: &State) -> Option<&Scene> {
    st.cover().filter(|_| large(st)).map(|k| k.scene())
}

/// The one to go back to.
fn other(t: &Track) -> Option<&Source> {
    t.sources.iter().find(|s| s.app != t.app)
}
/// How much room that needs.
fn back(st: &State) -> f32 {
    st.track.as_ref().and_then(other).map_or(0.0, |_| BACK)
}

fn words(st: &State) -> f32 {
    st.words().map_or(0.0, |_| WORDS)
}
/// Where the pointer is on the song, in a panel of this size.
pub fn song_area(st: &State, w: f32, h: f32) -> Rect {
    let panel = rect(0.0, 0.0, w, h);
    if !st.cfg.home.media || st.track.is_none() {
        rect(0.0, 0.0, 0.0, 0.0)
    } else if large(st) {
        panel
    } else {
        card(panel, st)
    }
}
/// The cross on the card of the song.
const SHUT: f32 = 24.0;

/// Where the parts of the song are.
struct Places {
    cover: Rect,
    /// The one to go back to.
    back: Rect,
    title: Rect,
    artist: Rect,
    /// What is sung, where the song has the panel.
    words: Rect,
    /// Where it has got to, and the numbers and keys below.
    line: Rect,
    times: Rect,
    keys: Rect,
}
fn places(st: &State, panel: Rect) -> Places {
    let mut a = panel.inset(PAD, PAD);
    a.cut_top(HEAD);
    if large(st) {
        let mut a = panel;
        let back = a.cut_bottom(back(st));
        let foot = FOOT + words(st);
        let mut a = rect(a.x + SIDE, a.bottom() - foot, a.w - 2.0 * SIDE, foot);
        let mut cover = rect(panel.x, panel.y, panel.w, panel.w * st.cover().map_or(1.0, |c| scene::ratio(&c.px)));
        if st.cover().is_none() {
            // Only an icon to show, so it does not need all of the room.
            cover = rect(panel.x, panel.y + 24.0, panel.w, a.y - panel.y - 24.0).center(132.0, 132.0);
        }
        let mut head = a.cut_top(56.0);
        let (title, artist) = (head.cut_top(32.0), head.cut_top(20.0));
        let words = a.cut_top(words(st));
        let (line, times) = (a.cut_top(14.0), a.cut_top(16.0));
        return Places { cover, back, title, artist, words, line, times, keys: a.cut_top(52.0) };
    }
    let mut a = a.cut_top(CARD + back(st));
    let back = a.cut_bottom(back(st));
    let mut a = a.inset(12.0, 12.0);
    let cover = a.cut_left(a.h);
    a.cut_left(14.0);
    let (mut title, artist) = (a.cut_top(20.0), a.cut_top(20.0));
    if st.has_page() {
        // Always, so the title does not move when the cross appears.
        title.cut_right(SHUT);
    }
    let keys = a.cut_bottom(32.0);
    Places { cover, back, title, artist, words: Rect::default(), line: rect(a.x, a.y + 3.0, a.w, 14.0), times: keys, keys }
}

/// The song itself. It lies below the buttons, which stay as they are when another one comes.
pub fn song(ui: &mut Ui) {
    let st = ui.st;
    let Some(t) = st.track.as_ref().filter(|_| st.cfg.home.media) else { return };
    let panel = ui.p.area();
    let at = places(st, panel);
    let ink = |ui: &Ui| if ui.c.text.luminance() > 0.5 { Color::BLACK } else { Color::WHITE };
    if large(st) {
        if let Some(s) = scene(st) {
            // Made for the panel without the part at its end.
            let mut whole = panel;
            whole.cut_bottom(at.back.h);
            ui.p.image_beyond(&s.back, whole, beyond(panel), 0.0, 1.0);
            ui.c = st.pal.on(s.mean);
        }
        if at.back.h > 0.0 {
            ui.p.fill(rect(at.back.x - 24.0, at.back.y, at.back.w + 48.0, at.back.h + 300.0), 0.0, ink(ui).alpha(0.2));
        }
        ui.text(&t.title, at.title, 24.0, 700, ui.c.text);
    } else {
        let tint = music_color(st);
        let card = card(panel, st);
        ui.p.fill_gradient(card, 18.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
        if at.back.h > 0.0 {
            ui.p.clip(at.back);
            ui.p.fill(card, 18.0, ink(ui).alpha(if st.pal.dark { 0.2 } else { 0.4 }));
            ui.p.unclip();
        }
        ui.text(&t.title, at.title, 14.5, 600, ui.c.text);
    }
    let size = by_size(st);
    let (line, wide) = (by_line(st, t), ui.p.measure(&by_line(st, t), size, 400));
    let r = beside(at.artist, st);
    ui.text(&line, r, size, 400, ui.c.dim);
    if st.source().is_some() && wide + 20.0 < r.w {
        ui.p.icon(g::WINDOW, rect(r.x + wide + 5.0, r.y, 14.0, r.h), size - 2.5, ui.c.dim);
    }
}
fn by_size(st: &State) -> f32 {
    if large(st) {
        14.0
    } else {
        12.5
    }
}
/// Who it is by, and which app plays it.
fn by_line(st: &State, t: &Track) -> String {
    let app = st.app_name(&st.player(&t.app).unwrap_or(t.app.clone()));
    // Each name keeps its own direction.
    if t.artist.is_empty() {
        app
    } else {
        format!("\u{2068}{}\u{2069} · \u{2068}{app}\u{2069}", t.artist)
    }
}
/// What becomes of the one to go back to.
fn fate(t: &Track) -> String {
    match t.left() {
        Some(s) => tr("Paused, goes on in {}").replace("{}", &countdown(s as i64)),
        None if t.waits => tr("Paused, goes on when this is closed").into(),
        None => tr("Paused").into(),
    }
}
/// The card of the music on the whole panel, right below the head.
fn card(panel: Rect, st: &State) -> Rect {
    rect(panel.x + PAD, panel.y + PAD + HEAD, panel.w - 2.0 * PAD, CARD + back(st))
}
/// The colour goes on past the edge of the panel, which swings a little and may still be on its way from a
/// much taller one; the glass cuts it off.
fn beyond(panel: Rect) -> Rect {
    panel.inset(-24.0, -300.0)
}

/// The artist, next to the icon of the app.
fn beside(mut r: Rect, st: &State) -> Rect {
    if st.cover().is_some() {
        r.cut_left(23.0);
    }
    r
}

/// The song has the whole panel: its cover, and the rest on what becomes of it further down.
fn song_large(ui: &mut Ui) {
    let st = ui.st;
    ui.out.pal = scene(st).map(|s| st.pal.on(s.mean));
    ui.c = ui.out.pal.unwrap_or(ui.c);
    media(ui);
    // Above the cover, so it is a picture as well.
    let mut head = ui.p.area().inset(14.0, 12.0).cut_top(34.0);
    if st.has_page() {
        let r = head.cut_right(34.0);
        shut(ui, r);
        head.cut_right(8.0);
    }
    let mut label = |ui: &mut Ui, key: &str, words: String, glyph| {
        let r = head.cut_right(ui.p.measure(&words, 15.0, 600) + 40.0);
        ui.out.sprites.push(Sprite { key: key.into(), r, draw: Drawn::Label(words, glyph, ui.c.text), magnify: false });
        head.cut_right(8.0);
        r
    };
    let mut r = label(ui, "clock", st.clock(minutes(st.now)), g::SETTINGS);
    if let Some(to) = super::settings::goal(st, &What::Home) {
        ui.spot(r.cut_right(34.0), &to.label(), 17.0, Act::Settings(to));
    }
    if !st.cfg.home.clear_covers && st.small_cover() {
        let r = label(ui, "clear", tr("Clear cover").into(), g::PICTURE);
        ui.spot(r, tr("Clear cover"), 17.0, Act::Set(Rc::new(|c| c.home.clear_covers = true))).tip = Some(tr(super::settings::CLEAR).into());
    }
}

/// The cross that closes the page the song comes from.
fn shut(ui: &mut Ui, r: Rect) {
    let large = large(ui.st);
    if large || ui.st.on_song {
        ui.out.sprites.push(Sprite { key: "shut".into(), r, draw: Drawn::Hint(g::CLOSE), magnify: false });
    }
    // It is there without the pointer too, for the keyboard and for those who cannot see it.
    let words = tr("Close the page of the song");
    let s = ui.spot(r, words, r.h / 2.0, Act::CloseSource);
    (s.tip, s.pic) = (Some(words.into()), Some("shut".into()));
}

fn media(ui: &mut Ui) {
    let (st, c, panel) = (ui.st, ui.c, ui.p.area());
    let Some(t) = &st.track else { return };
    let (large, at) = (large(st), places(st, panel));
    let tint = if ui.out.pal.is_some() {
        c.text
    } else if t.playing {
        music_color(st)
    } else {
        c.faint
    };
    let colour = ui.out.pal.map_or(String::new(), |p| p.solid.hex());
    ui.out.under = Some((if large { beyond(panel) } else { card(panel, st) }, format!("{}\n{}\n{}\n{colour}\n{}", t.app, t.title, t.artist, at.back.h + at.words.h)));

    let go = st.source().map(|id| tr("Open in {}").replace("{}", &st.app_name(&id)));
    if let Some(go) = &go {
        let wide = ui.p.measure(&t.title, if large { 24.0 } else { 14.5 }, 700).max(ui.p.measure(&by_line(st, t), by_size(st), 400) + 44.0) + 16.0;
        let r = rect(at.title.x - 8.0, at.title.y - 2.0, wide.min(at.title.w + 8.0), if large { 56.0 } else { 42.0 });
        ui.spot(r, go, 10.0, Act::Source).tip = Some(go.clone());
    }
    if !large && st.has_page() {
        let card = card(panel, st);
        shut(ui, rect(card.right() - 8.0 - SHUT, card.y + 8.0, SHUT, SHUT));
    }
    let cover = |ui: &mut Ui, s: &Source, r: Rect, front: bool| {
        let app = st.player(&s.app).unwrap_or(s.app.clone());
        let (name, icon, key) = (st.app_name(&app), st.icon(&app), format!("cover:{}", s.app));
        let pic = st.covers.get(&s.app).map(|k| if large && front { k.scene().art.clone() } else { k.pic.clone() });
        let whole = large && front && pic.is_some();
        let round = if whole { super::radius(&What::Home, 0.0) / W } else { COVER_ROUND };
        ui.out.sprites.push(Sprite { key: key.clone(), r, draw: Drawn::Cover { pic, icon, name: name.clone(), behind: !front, round }, magnify: false });
        (key, name, whole, r.w * round)
    };
    let front = Source { app: t.app.clone(), title: t.title.clone(), cover: None };
    let (key, _, whole, round) = cover(ui, &front, at.cover, true);
    // The title has its own.
    let r = if whole { rect(at.cover.x, at.cover.y, at.cover.w, at.title.y - at.cover.y - 4.0) } else { at.cover };
    let s = ui.spot(r, tr(if large { "Make the song smaller" } else { "Make the song larger" }), round, Act::Enlarge);
    s.pic = Some(key);
    if whole {
        // The sign says enough; a highlight would end in the middle of the picture.
        s.glow = None;
    }
    if let Some(icon) = st.icon(&st.player(&t.app).unwrap_or(t.app.clone())).filter(|_| st.cover().is_some()) {
        let q = if large { 17.0 } else { 16.0 };
        ui.out.sprites.push(Sprite { key: format!("player:{}", t.app), r: rect(at.artist.x, at.artist.cy() - q / 2.0, q, q), draw: Drawn::Icon(icon, 1.0), magnify: false });
    }
    if st.over == Some(Over::Cover) {
        let r = if whole { rect(at.cover.x + 14.0, at.cover.y + 12.0, 34.0, 34.0) } else { at.cover.center(36.0, 36.0) };
        ui.out.sprites.push(Sprite { key: "hint".into(), r, draw: Drawn::Hint(if large { g::SMALLER } else { g::LARGER }), magnify: false });
    }
    if let Some(s) = other(t) {
        let mut a = at.back.inset(if large { SIDE } else { 12.0 }, 0.0);
        let r = a.cut_left(38.0).center(38.0, 38.0);
        let (key, name, _, _) = cover(ui, s, r, false);
        a.cut_left(12.0);
        let words = tr("Go back");
        // Looks like any other button.
        let b = a.cut_right(ui.p.measure(words, 13.0, 600) + 24.0);
        let b = b.center(b.w, 32.0);
        ui.p.fill(b, 14.0, c.track);
        ui.center(words, b, 13.0, 600, c.text);
        a.cut_right(10.0);
        let fate = fate(t);
        ui.text(&s.title, rect(a.x, a.cy() - 19.0, a.w, 20.0), 13.0, 600, c.text);
        ui.text(&fate, rect(a.x, a.cy() + 1.0, a.w, 18.0), 12.0, 400, c.dim);
        // All of it is the button.
        let spot = ui.spot(at.back.inset(4.0, 4.0), &format!("{words}: {} · {name}", s.title), 14.0, Act::Media(Cmd::Play(s.app.clone())));
        (spot.detail, spot.pic) = (fate, Some(key));
    }

    let now = t.now();
    if let Some(lines) = st.words().filter(|_| large) {
        let is = lyrics::at(lines, now);
        let first = is.map_or(0, |i| i + 1);
        // While nobody sings there is a note, and what comes next stays where it is.
        let sung = is.map_or("", |i| &lines[i].1);
        let mut line = |key: String, words: &str, y: f32, big: bool| {
            let words = if words.is_empty() { "♪" } else { words };
            let (size, weight) = if big { (17.0, 600) } else { (13.5, 400) };
            // A long line is written smaller rather than cut.
            let size = (size * at.words.w / (ui.p.measure(words, size, weight) + 2.0)).clamp(12.0, size);
            // As wide as the words, so that they begin where the title does in both directions.
            let w = (ui.p.measure(words, size, weight).ceil() + 2.0).min(at.words.w);
            let r = rect(at.words.x, at.words.y + y, w, 24.0);
            ui.out.sprites.push(Sprite { key, r, draw: Drawn::Words(words.into(), size, weight, if big { c.text } else { c.dim }), magnify: false });
        };
        line(is.map_or("words".into(), |i| format!("words:{i}")), sung, 6.0, true);
        if let Some(next) = lines.get(first) {
            line(format!("words:{first}"), &next.1, 32.0, false);
        }
    }
    // The keys of a player and the way a piece runs are the same in every language.
    let whole = at.line;
    let rtl = ui.p.mirrored();
    let ltr = |r: Rect| if rtl { rect(whole.x + whole.right() - r.right(), r.y, r.w, r.h) } else { r };
    if t.duration > 0.0 {
        let line = at.line;
        let h = if large { 5.0 } else { 4.0 };
        let bar = rect(line.x, line.cy() - h / 2.0, line.w, h);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, h / 2.0, c.track);
        ui.p.fill(ltr(rect(bar.x, bar.y, (bar.w * v).max(h), h)), h / 2.0, tint);
        if t.can_seek {
            if !large {
                ui.p.circle(ltr(rect(bar.x + bar.w * v, bar.y, 0.0, 0.0)).x, bar.cy(), h / 2.0 + 3.0, tint.mix(c.text, 0.3));
            }
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        let (mut from, mut to) = (countdown(now as i64), countdown(t.duration as i64));
        if large {
            // What is left. The mark keeps the minus in front in Arabic.
            to = format!("\u{200e}-{}", countdown((t.duration - now).max(0.0) as i64));
        }
        if rtl {
            std::mem::swap(&mut from, &mut to);
        }
        let mut times = at.times;
        ui.text(&from, times.cut_left(w), 11.5, 400, c.dim);
        ui.right(&to, times.cut_right(w), 11.5, 400, c.dim);
    }
    let (big, step, size) = if large { (54.0, 66.0, 42.0) } else { (32.0, 48.0, 32.0) };
    let at = |n: f32, s: f32| ltr(rect(at.keys.cx() + n * step - s / 2.0, at.keys.cy() - s / 2.0, s, s));
    let k = at(0.0, big);
    let mut key = |r: Rect, glyph, label, act| {
        ui.p.icon(glyph, r, if large { 20.0 } else { 15.0 }, c.text);
        ui.spot(r, label, r.h / 2.0, act);
    };
    if t.can_prev {
        key(at(-1.0, size), g::PREV, tr("Previous"), Act::Media(Cmd::Prev));
    }
    if t.can_next {
        key(at(1.0, size), g::NEXT, tr("Next"), Act::Media(Cmd::Next));
    }
    play_key(ui, MUSIC_KEY, k, t.playing);
    ui.spot(k, if t.playing { tr("Pause") } else { tr("Play") }, big / 2.0, Act::Media(Cmd::Toggle)).pic = Some(MUSIC_KEY.into());
    if !large {
        return;
    }
    let mut mode = |r: Rect, glyph, label: &str, on: bool, act| {
        ui.p.icon(glyph, r, 17.0, if on { c.text } else { c.dim });
        if on {
            ui.p.circle(r.cx(), r.bottom() - 4.0, 2.0, c.text);
        }
        let s = ui.spot(r, label, r.h / 2.0, act);
        s.role = Role::Toggle(on);
        s.tip = Some(label.into());
    };
    if let Some(on) = t.shuffle {
        mode(at(-2.6, size), g::SHUFFLE, tr("Shuffle"), on, Act::Media(Cmd::Shuffle(!on)));
    }
    if let Some(r) = t.repeat {
        let next = match r {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        };
        let one = r == Repeat::One;
        mode(at(2.6, size), if one { g::REPEAT_ONE } else { g::REPEAT }, tr(if one { "Repeat this one" } else { "Repeat" }), r != Repeat::Off, Act::Media(Cmd::Repeat(next)));
    }
}

pub const TIMER_SIZE: (f32, f32) = (320.0, 146.0);
/// The timer on a panel of its own, which grows out of the second pill.
pub fn timer_panel(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.timer else { return };
    let mut a = ui.p.area().inset(18.0, 18.0);
    ui.button(a.cut_bottom(36.0), None, tr("End"), Kind::Normal, Act::TimerStop);
    a.cut_bottom(14.0);
    timer_ring(ui, a.cut_left(60.0), 60.0);
    a.cut_left(14.0);
    timer_key(ui, a.cut_right(44.0).center(44.0, 44.0));
    a.cut_right(8.0);
    ui.text(&t.reads(), rect(a.x, a.y + 2.0, a.w, 36.0), 30.0, 600, c.text);
    let line = match (t.paused.is_some(), t.focus) {
        (true, _) => tr("Paused"),
        (_, true) => tr("Focus: alerts are quiet"),
        _ if t.up() => tr("Stopwatch"),
        _ => tr("Timer"),
    };
    ui.text(line, rect(a.x, a.y + 39.0, a.w, 18.0), 12.0, 400, c.dim);
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let ring = a.cut_left(34.0);
        timer_ring(ui, ring, 30.0);
        a.cut_left(10.0);
        ui.text(&t.reads(), a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop).tip = Some(tr("End").into());
        a.cut_right(4.0);
        timer_key(ui, a.cut_right(34.0).center(32.0, 32.0));
        ui.text(
            if t.focus {
                tr("Focus: alerts are quiet")
            } else if t.up() {
                tr("Stopwatch")
            } else {
                tr("Timer")
            },
            a,
            12.5,
            400,
            c.dim,
        );
        return;
    }
    let focus = a.cut_right(118.0);
    let m = st.cfg.home.focus_minutes;
    ui.button(focus, Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    for n in [15, 5] {
        ui.button(a.cut_right(if n > 9 { 62.0 } else { 55.0 }), None, &format!("{n} {}", tr("min")), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} {}", tr("Timer"), tr("min"));
        a.cut_right(6.0);
    }
    let s = ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer));
    s.role = Role::Field;
    s.glow = None;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Notes => st.notes.len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days", ["يوم", "يومان", "أيام", "يومًا"]),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if !t.done {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                let check = t.done.then_some(Ink::Icon(g::CHECK, b, 11.0, c.on_accent));
                ui.slide(&t.text, b, vec![(b, 6.0, c.accent.alpha(t.done as u8 as f32))], check.into_iter().collect());
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Notes => {
            for n in &st.notes {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::NoteOpen(n.id));
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
            ui.button(a.center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
        }
    }
}

pub fn calendar(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let mut top = a.cut_top(28.0);
    a.cut_top(8.0);
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 22.0, 600) + 6.0;
    ui.right(&time, top.cut_right(w), 22.0, 600, c.text);
    top.cut_right(10.0);
    ui.text(&long_date(st.today()), top, 15.0, 600, c.text);
    let monday = st.cfg.general.week_starts_monday;
    let today = st.today();
    let mut head = a.cut_top(34.0);
    let step = |n: i64| Act::Day(if st.month { st.day.add_months(n as i32) } else { st.day.add(n * 7) });
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = format!("{} {}", month(st.day.m), st.day.y);
    let w = ui.p.measure(&title, 14.0, 600) + 34.0;
    let mut t = head.cut_left(w);
    ui.spot(rect(t.x - 9.0, t.y + 3.0, t.w + 13.0, t.h - 6.0), tr("Whole month"), 9.0, Act::Month).role = Role::Toggle(st.month);
    ui.p.icon(g::DOWN, t.cut_right(20.0), 10.0, c.dim);
    ui.text(&title, t, 14.0, 600, c.text);

    let first = if st.month { smooth_core::date::Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(monday);
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    let (mut chosen, mut front, grid) = (vec![], vec![], rect(a.x, a.y, a.w, weeks(st) as f32 * 40.0));
    for week in 0..weeks(st) {
        for (i, r) in a.cut_top(40.0).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, 36.0);
            if on {
                chosen.push((q, 12.0, c.accent));
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if on {
                c.text
            } else if st.month && d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            let at = rect(q.x, q.y - 1.0, q.w, q.h - 4.0);
            ui.center(&d.d.to_string(), at, 13.5, 600, col);
            front.push(Ink::Text(d.d.to_string(), at, 13.5, 600, c.on_accent));
            for k in 0..st.agenda(d).len().min(3) {
                let n = st.agenda(d).len().min(3) as f32;
                let x = q.cx() + (k as f32 - (n - 1.0) / 2.0) * 5.0;
                let dot = rect(x - 1.7, q.bottom() - 8.2, 3.4, 3.4);
                ui.p.fill(dot, 1.7, c.accent);
                front.push(Ink::Dot(dot, c.on_accent));
            }
            ui.spot(q, &long_date(d), 12.0, Act::Day(d)).role = Role::Radio(on);
        }
    }
    ui.slide("days", grid, chosen, front).inlay = true;
    a.cut_top(8.0);
    if !st.cfg.feeds.cities.is_empty() {
        let mut r = a.cut_top(cities_height(st));
        r.cut_bottom(8.0);
        cities(ui, r);
    }
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for (i, (start, end, title, place, own)) in list.iter().take(4).enumerate() {
        let mut r = a.cut_top(40.0).inset(0.0, 2.0);
        ui.p.fill(r, 11.0, c.card);
        let all_day = end - start >= 86400 || minutes(*start) == 0 && (own.is_some() || end > start && minutes(*end) == 0);
        let past = if all_day { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(*start), st.h24()) };
        ui.text(&when, r.cut_left(62.0), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if i == 3 && list.len() > 4 {
            ui.right(&format!("+{}", list.len() - 4), r.cut_right(34.0).inset(6.0, 0.0), 12.0, 600, c.dim);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    ui.field(a.cut_top(40.0), Field::Agenda, hint, Some(g::ADD), 13.0);
}

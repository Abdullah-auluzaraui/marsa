//! The voice call: what the second pill shows of it, and its panel.
use crate::state::*;
use crate::ui::*;
use smooth_core::date::countdown;
use smooth_core::discord::News;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::discord::Cmd;

pub const MIC_KEY: &str = "mic-key";
pub const EAR_KEY: &str = "ear-key";
const W: f32 = 340.0;
const PAD: f32 = 18.0;
const HEAD: f32 = 46.0;
/// Between two cards.
const GAP: f32 = 8.0;
const ROW: f32 = 38.0;
const SOUND: f32 = 56.0;
/// More people than that are only counted.
const ROWS: usize = 6;

/// Whoever is there with us, if it is only one; else how many, or Discord itself if it does not say. Nobody can tell who
/// of several is talking, so the ring is around them all.
pub fn face(ui: &mut Ui, r: Rect) {
    let st = ui.st;
    let Some(c) = &st.call else { return };
    if st.discord.voice && st.cfg.home.voice_ring {
        ui.out.sprites.push(Sprite { key: "halo".into(), r: r.center(r.w + 6.0, r.h + 6.0), draw: Drawn::Halo(ui.c.accent), magnify: false });
    }
    let icon = st.discord_app().and_then(|a| st.icon(&a.id));
    let draw = match (&c.people[..], icon) {
        ([], Some(b)) => Drawn::Icon(b, 1.0),
        ([], None) => Drawn::Face(initial(&c.room)),
        ([p], _) => Drawn::Face(initial(&p.name)),
        (all, _) => Drawn::Face(all.len().min(99).to_string()),
    };
    ui.out.sprites.push(Sprite { key: "face".into(), r, draw, magnify: false });
}
fn key(ui: &mut Ui, r: Rect, name: &str, glyph: char, off: bool, label: &'static str, c: Cmd) {
    ui.out.sprites.push(Sprite { key: name.into(), r, draw: Drawn::Mute(glyph, off), magnify: false });
    let s = ui.spot(r, label, r.h / 2.0, Act::Call(c));
    (s.tip, s.pic) = (Some(label.into()), Some(name.into()));
}
/// Around the key that is the way out of it.
pub fn unheard(ui: &mut Ui, r: Rect) {
    if ui.st.discord.unheard {
        ui.out.sprites.push(Sprite { key: "unheard".into(), r: r.center(r.w + 6.0, r.h + 6.0), draw: Drawn::Halo(ui.c.bad), magnify: false });
    }
}
pub fn mic_key(ui: &mut Ui, r: Rect) {
    unheard(ui, r);
    let off = ui.st.call.as_ref().is_some_and(|c| c.muted);
    key(ui, r, MIC_KEY, if off { g::MIC_OFF } else { g::MIC }, off, if off { tr("Unmute") } else { tr("Mute") }, Cmd::Mute);
}
pub fn ear_key(ui: &mut Ui, r: Rect) {
    let deaf = ui.st.call.as_ref().is_some_and(|c| c.deaf);
    key(ui, r, EAR_KEY, g::HEADPHONES, deaf, if deaf { tr("Hear the others again") } else { tr("Stop hearing the others") }, Cmd::Deafen);
}
/// Who, and what they did.
pub fn comings(n: &News) -> (String, &'static str) {
    let who = |all: &[String]| all.iter().map(|n| format!("\u{2068}{n}\u{2069}")).collect::<Vec<_>>().join(" · ");
    match n {
        News::Came(w) => (who(w), tr("Joined the call")),
        News::Left(w) => (who(w), tr("Left the call")),
        News::Alone => (tr("Only you are left").into(), ""),
    }
}
/// How high the card of the people is.
fn list(st: &State) -> f32 {
    match st.call.as_ref().map_or(0, |c| c.people.len()) {
        0 => 102.0,
        n => (n.min(ROWS) + (n > ROWS) as usize) as f32 * ROW + 12.0,
    }
}

pub fn size(st: &State) -> (f32, f32) {
    (W, PAD * 2.0 + HEAD + 12.0 + list(st) + GAP + SOUND + GAP + 36.0)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(call) = &st.call else { return };
    let mut a = ui.p.area().inset(PAD, PAD);
    // Who, what and the key lie as in the panel of the timer, and as in the pill this grows from.
    let mut top = a.cut_top(HEAD);
    face(ui, top.cut_left(HEAD).center(44.0, 44.0));
    top.cut_left(12.0);
    mic_key(ui, top.cut_right(44.0).center(44.0, 44.0));
    top.cut_right(12.0);
    let time = countdown(st.call_since.elapsed().as_secs() as i64);
    // Each name keeps its own direction.
    let line = if call.server.is_empty() { time } else { format!("{time} · \u{2068}{}\u{2069}", call.server) };
    ui.text(&call.room, rect(top.x, top.cy() - 20.0, top.w, 21.0), 15.0, 600, c.text);
    let under = rect(top.x, top.cy() + 2.0, top.w, 18.0);
    ui.text(&line, under, 12.0, 400, c.dim);
    if let Some(app) = st.discord_app() {
        let wide = ui.p.measure(&line, 12.0, 400);
        if wide + 20.0 < under.w {
            ui.p.icon(g::WINDOW, rect(under.x + wide + 5.0, under.y, 14.0, under.h), 9.5, c.dim);
        }
        let wide = (wide + 22.0).max(ui.p.measure(&call.room, 15.0, 600)) + 16.0;
        ui.spot(rect(top.x - 8.0, top.y, wide.min(top.w + 12.0), top.h), tr("Open Discord"), 12.0, Act::App(app.id.clone())).tip = Some(tr("Open Discord").into());
    }
    a.cut_top(12.0);

    let card = a.cut_top(list(st));
    ui.card(card);
    if call.people.is_empty() {
        ui.empty(card, g::PERSON, tr("Nobody else is to be seen"), tr("Open the server of the room in Discord"));
    }
    let mut rows = card.inset(12.0, 6.0);
    for p in call.people.iter().take(ROWS) {
        let mut r = rows.cut_top(ROW);
        let i = r.cut_left(28.0).center(28.0, 28.0);
        draw_sprite(ui.p, &c, &Drawn::Face(initial(&p.name)), i);
        r.cut_left(12.0);
        if p.muted {
            // As in Discord, the sound stands outside of the microphone. There is no glyph of it with a line through.
            if p.deaf {
                let i = r.cut_right(20.0);
                ui.p.icon(g::HEADPHONES, i, 14.0, c.dim);
                ui.p.chart(i.center(14.0, 14.0), &[1.0, 0.0], 1.3, c.dim, false);
            }
            ui.p.icon(g::MIC_OFF, r.cut_right(20.0), 14.0, c.dim);
            r.cut_right(8.0);
        }
        ui.text(&p.name, r, 13.5, 400, c.text);
    }
    if call.people.len() > ROWS {
        ui.text(&tr("{} more").replace("{}", &(call.people.len() - ROWS).to_string()), rows.cut_top(ROW), 12.0, 400, c.dim);
    }
    a.cut_top(GAP);

    // What is heard: whether at all, and how loud beside the rest.
    let card = a.cut_top(SOUND);
    ui.card(card);
    let mut r = card.inset(12.0, 8.0);
    ear_key(ui, r.cut_left(32.0).center(32.0, 32.0));
    r.cut_left(12.0);
    let v = st.cfg.home.balance;
    let mut top = r.cut_top(22.0);
    // The side that is louder stands out.
    let (one, other) = (if v > 0.5 { c.dim } else { c.text }, if v < 0.5 { c.dim } else { c.text });
    ui.right(tr("Everything else"), top.cut_right(top.w / 2.0), 13.5, 400, other);
    ui.text(tr("Call"), top, 13.5, 400, one);
    ui.thin_slider(r.cut_top(18.0), 0.5, v, tr("Balance of the call and everything else"), Slide::Balance);

    ui.button(a.cut_bottom(36.0), None, tr("Leave"), Kind::Normal, Act::Call(Cmd::Leave));
}

//! The song on the whole panel: its cover in front of the one to go back to, or its words.
use super::bar::{music_color, play_key, MUSIC_KEY};
use super::home::{by_line, fate, other, PAD};
use crate::state::*;
use crate::ui::*;
use smooth_core::color::{Color, Palette};
use smooth_core::date::countdown;
use smooth_core::i18n::tr;
use smooth_core::{lyrics, rect, Rect};
use smooth_platform::image::Pixels;
use smooth_platform::media::{Cmd, Repeat, Source, Track};

const W: f32 = 380.0;
const ROUND: f32 = 16.0;
/// What is below the cover: the title, how far it is, and its keys.
const FOOT: f32 = 192.0;
/// How far the cover of the one to go back to looks out above, and how much room it has to come up.
const PEEK: f32 = 22.0;
const RISE: f32 = 42.0;
/// The cover beside the title, while the words have its place.
const SMALL: f32 = 46.0;
/// How far one key goes in a clip, in seconds.
const LEAP: f64 = 10.0;

/// Whether the song has the whole panel.
pub fn large(st: &State) -> bool {
    st.large && st.cfg.home.media && st.track.is_some()
}
/// Whether its words take the place of the cover.
fn sings(st: &State) -> bool {
    st.sing && st.words().is_some()
}
/// Height by width as it is shown: covers are square, the pictures of videos are wide, anything beyond is cut.
fn ratio(p: &Pixels) -> f32 {
    (p.h as f32 / p.w.max(1) as f32).clamp(9.0 / 16.0, 1.0)
}
fn room(st: &State) -> f32 {
    st.track.as_ref().and_then(other).map_or(0.0, |_| RISE)
}
/// The same with the words, so that the keys stay where they are.
pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let cover = (W - 2.0 * PAD) * st.cover().map_or(9.0 / 16.0, |c| ratio(&c.px));
    (W, (PAD + room(st) + cover + FOOT).round().min(ctx.h - 24.0))
}
/// The colour of the cover, dark and calm enough to lie around it: above and below.
fn ground(tint: Option<Color>) -> (Color, Color) {
    let (h, s, _) = tint.unwrap_or(Color::BLACK).hsl();
    // Dark orange is brown; with little of it, it stays a warm grey.
    let s = s.min(if (15.0..70.0).contains(&h) { 0.16 } else { 0.34 });
    // Yellow and green are bright even then.
    let calm = |l| {
        let c = Color::from_hsl(h, s, l);
        c.mix(Color::BLACK, c.yield_to(Color::WHITE, Palette::DIM))
    };
    (calm(0.29), calm(0.14))
}
/// The colours on that ground. `None`: those of the theme, if nobody wants the colour of the cover.
pub fn palette(st: &State) -> Option<Palette> {
    st.cover().filter(|_| st.cfg.look.album_colour).map(|c| st.pal.on(ground(c.tint).0))
}

struct Places {
    cover: Rect,
    title: Rect,
    artist: Rect,
    /// The keys beside the title.
    tools: Rect,
    /// Where the words are, while they are shown.
    words: Rect,
    line: Rect,
    times: Rect,
    keys: Rect,
}
fn places(st: &State, panel: Rect) -> Places {
    let mut a = panel.inset(PAD, PAD);
    let mut foot = a.cut_bottom(FOOT - PAD);
    let mut head = foot.cut_top(20.0 + 48.0);
    head.cut_top(20.0);
    foot.cut_top(12.0);
    let (line, times) = (foot.cut_top(14.0), foot.cut_top(16.0));
    let keys = foot.cut_bottom(54.0);
    let mut words = Rect::default();
    let cover = if sings(st) {
        words = rect(a.x, a.y + SMALL + 14.0, a.w, a.h + 68.0 - SMALL - 14.0);
        head = rect(a.x, a.y, a.w, SMALL);
        let r = head.cut_left(SMALL);
        head.cut_left(12.0);
        r
    } else {
        a.cut_top(room(st));
        a
    };
    let tools = head.cut_right(tools(st) as f32 * 36.0);
    let tight = sings(st);
    head.cut_right(8.0);
    let title = head.cut_top(if tight { 24.0 } else { 27.0 });
    Places { cover, title, artist: head.cut_top(20.0), tools, words, line, times, keys }
}
fn tools(st: &State) -> usize {
    st.words().is_some() as usize + (st.sound.devices.len() > 1) as usize
}
/// The colour goes on past the edge of the panel, which swings a little and may still be on its way from a
/// much taller one; the glass cuts it off.
const BEYOND: f32 = 300.0;

/// What lies below the buttons, which stay as they are when another one comes.
pub fn under(ui: &mut Ui, t: &Track) {
    let st = ui.st;
    let panel = ui.p.area();
    let at = places(st, panel);
    if let Some(p) = palette(st) {
        let (top, end) = ground(st.cover().and_then(|c| c.tint));
        let all = panel.h + 2.0 * BEYOND;
        ui.p.fill_gradient(panel.inset(-24.0, -BEYOND), 0.0, &[(BEYOND / all, top), (1.0 - BEYOND / all, end)], false);
        ui.c = p;
    }
    let big = if sings(st) { 15.0 } else { 20.0 };
    // A long title is written smaller before it is cut.
    let size = (big * at.title.w / (ui.p.measure(&t.title, big, 600) + 2.0)).clamp(big * 0.8, big);
    ui.text(&t.title, at.title, size, 600, ui.c.text);
    let line = by_line(st, t);
    let mut r = at.artist;
    if st.cover().is_some() {
        r.cut_left(21.0);
    }
    ui.text(&line, r, 13.0, 400, ui.c.dim);
}

pub fn draw(ui: &mut Ui) {
    let st = ui.st;
    let Some(t) = &st.track else { return };
    ui.out.pal = palette(st);
    ui.c = ui.out.pal.unwrap_or(ui.c);
    let (c, panel) = (ui.c, ui.p.area());
    let at = places(st, panel);
    let colour = ui.out.pal.map_or(String::new(), |p| p.solid.hex());
    ui.out.under = Some((panel.inset(-24.0, -BEYOND), format!("{}\n{}\n{}\n{colour}\n{panel:?}\n{}{}", t.app, t.title, t.artist, sings(st), tools(st))));

    covers(ui, t, &at);
    if let Some(id) = st.source() {
        let go = tr("Open in {}").replace("{}", &st.app_name(&id));
        let wide = ui.p.measure(&t.title, 20.0, 600).max(ui.p.measure(&by_line(st, t), 13.0, 400) + 21.0) + 16.0;
        let r = rect(at.title.x - 8.0, at.title.y - 3.0, wide.min(at.title.w + 8.0), at.title.h + at.artist.h + 6.0);
        ui.spot(r, &go, 12.0, Act::Source).tip = Some(go.clone());
    }
    if let Some(icon) = st.icon(&st.player(&t.app).unwrap_or(t.app.clone())).filter(|_| st.cover().is_some()) {
        ui.out.sprites.push(Sprite { key: format!("player:{}", t.app), r: rect(at.artist.x, at.artist.cy() - 7.5, 15.0, 15.0), draw: Drawn::Icon(icon, 1.0), magnify: false });
    }
    let mut a = at.tools;
    let mut tool = |ui: &mut Ui, glyph, label: &str, on: bool, act| {
        let r = a.cut_right(36.0).center(32.0, 32.0);
        if on {
            ui.p.fill(r, 14.0, c.accent);
            ui.p.icon(glyph, r, 15.0, c.on_accent);
            ui.spot(r, label, 14.0, act)
        } else {
            ui.icon_button(r, glyph, label, act)
        }
        .tip = Some(label.into());
    };
    if st.sound.devices.len() > 1 {
        let phones = st.sound.devices.iter().any(|d| d.id == st.sound.device && d.headphones);
        tool(ui, if phones { g::HEADPHONES } else { g::SPEAKER }, tr("Where the sound comes out"), false, Act::Open(What::Menu(Menu::Output)));
    }
    if st.words().is_some() {
        tool(ui, g::WORDS, tr("Words of the song"), sings(st), Act::Sing);
        ui.out.spots.last_mut().unwrap().role = Role::Toggle(sings(st));
    }
    if sings(st) {
        words(ui, t, at.words);
    }
    progress(ui, t, &at);
    keys(ui, t, at.keys);
}

/// The cover of a player. In the small song and in the large one it is the same thing, and moves.
pub fn cover(ui: &mut Ui, s: &Source, r: Rect, behind: bool, round: f32) -> String {
    let st = ui.st;
    let app = st.player(&s.app).unwrap_or(s.app.clone());
    let key = format!("cover:{}", s.app);
    let draw = Drawn::Cover { pic: st.covers.get(&s.app).map(|k| k.pic.clone()), icon: st.icon(&app), name: st.app_name(&app), behind, round: round / r.w };
    ui.out.sprites.push(Sprite { key: key.clone(), r, draw, magnify: false });
    key
}
/// The cover, and behind it the one to go back to. A click brings that to the front, and this one behind it.
fn covers(ui: &mut Ui, t: &Track, at: &Places) {
    let st = ui.st;
    let sings = sings(st);
    let back = other(t).filter(|_| !sings).map(|s| {
        let up = st.over == Some(Over::Back);
        let (k, y) = if up { (0.94, at.cover.y - RISE) } else { (0.88, at.cover.y - PEEK) };
        let r = rect(at.cover.cx() - at.cover.w * k / 2.0, y, at.cover.w * k, at.cover.h * k);
        (s, r, up, cover(ui, s, r, true, ROUND))
    });
    if let Some((s, r, up, key)) = back {
        let (fate, go) = (fate(t), tr("Go back"));
        if up {
            // Its name, on the part that has come up.
            let mut a = rect(r.x + 14.0, r.y + (RISE - 20.0) / 2.0, r.w - 28.0, 20.0);
            let mut write = |key: &str, words: &str, r: Rect, size, weight| {
                ui.out.sprites.push(Sprite { key: key.into(), r, draw: Drawn::Words(words.into(), size, weight, Color::WHITE), magnify: false });
            };
            let w = ui.p.measure(&fate, 12.0, 400).ceil() + 2.0;
            write("back:fate", &fate, a.cut_right(w.min(a.w * 0.6)), 12.0, 400);
            a.cut_right(10.0);
            let w = ui.p.measure(&s.title, 13.0, 600).ceil() + 2.0;
            write("back:title", &s.title, a.cut_left(w.min(a.w)), 13.0, 600);
        }
        // All the way up to the edge, so that it does not get away from under the pointer.
        let r = rect(at.cover.x, at.cover.y - RISE - PAD, at.cover.w, RISE + PAD);
        let spot = ui.spot(r, &format!("{go}: {}", s.title), ROUND, Act::Media(Cmd::Play(s.app.clone())));
        (spot.detail, spot.pic, spot.glow) = (fate, Some(key), None);
    }
    let key = cover(ui, &Source { app: t.app.clone(), title: t.title.clone(), cover: None }, at.cover, false, if sings { 10.0 } else { ROUND });
    // From the words back to the cover first, and from there to the small song.
    let (label, act) = if sings { (tr("Show the cover"), Act::Sing) } else { (tr("Make the song smaller"), Act::Enlarge) };
    let s = ui.spot(at.cover, label, ROUND, act);
    (s.pic, s.glow) = (Some(key), None);
    if sings {
        s.tip = Some(label.into());
        return;
    }
    let sign = |ui: &mut Ui, key: &str, glyph, r: Rect| ui.out.sprites.push(Sprite { key: key.into(), r, draw: Drawn::Hint(glyph), magnify: false });
    let over = st.over == Some(Over::Cover);
    let mut top = at.cover.inset(10.0, 10.0).cut_top(24.0);
    if over {
        sign(ui, "hint", g::SMALLER, top.cut_left(24.0));
    }
    if st.has_page() {
        let r = top.cut_right(24.0);
        if over {
            sign(ui, "shut", g::CLOSE, r);
        }
        // It is there without the pointer too, for the keyboard and for those who cannot see it.
        let words = tr("Close the page of the song");
        let s = ui.spot(r, words, 12.0, Act::CloseSource);
        (s.tip, s.pic) = (Some(words.into()), Some("shut".into()));
    }
}

/// The line that is sung in the middle, the one before it above, and what comes below as far as there is room.
fn words(ui: &mut Ui, t: &Track, a: Rect) {
    let Some(lines) = ui.st.words() else { return };
    let c = ui.c;
    let is = lyrics::at(lines, t.now());
    // While nobody sings there is a note.
    let text = |i: Option<usize>| i.map(|i| lines[i].1.as_str()).filter(|w| !w.is_empty()).unwrap_or("♪");
    let tall = |ui: &Ui, i, size| ui.p.shared().measure(text(i), size, 600, Some(a.w));
    let put = |ui: &mut Ui, i: Option<usize>, y: f32, size: f32| {
        let (w, h) = tall(ui, i, size);
        // As wide as the words, so that they begin where the title does in both directions.
        let r = rect(a.x, y, (w.ceil() + 2.0).min(a.w), h.ceil() + 1.0);
        let key = i.map_or("words".into(), |i| format!("words:{i}"));
        ui.out.sprites.push(Sprite { key, r, draw: Drawn::Words(text(i).into(), size, 600, if size == SUNG { c.text } else { c.dim }), magnify: false });
    };
    const SUNG: f32 = 22.0;
    const REST: f32 = 17.0;
    const GAP: f32 = 14.0;
    let h = tall(ui, is, SUNG).1;
    let y = a.cy() - h / 2.0 - 8.0;
    put(ui, is, y, SUNG);
    if let Some(before) = is.and_then(|i| i.checked_sub(1)) {
        let top = y - GAP - tall(ui, Some(before), REST).1;
        if top >= a.y {
            put(ui, Some(before), top, REST);
        }
    }
    let mut y = y + h + GAP;
    for i in is.map_or(0, |i| i + 1)..lines.len() {
        let h = tall(ui, Some(i), REST).1;
        if y + h > a.bottom() {
            break;
        }
        put(ui, Some(i), y, REST);
        y += h + GAP;
    }
}

/// The keys of a player and the way a piece runs are the same in every language.
fn ltr(ui: &Ui, r: Rect) -> Rect {
    let all = ui.p.area();
    if ui.p.mirrored() {
        rect(all.x + all.right() - r.right(), r.y, r.w, r.h)
    } else {
        r
    }
}
fn progress(ui: &mut Ui, t: &Track, at: &Places) {
    if t.duration <= 0.0 {
        return;
    }
    let (c, now) = (ui.c, t.now());
    let h = 6.0;
    let bar = rect(at.line.x, at.line.cy() - h / 2.0, at.line.w, h);
    let v = (now / t.duration) as f32;
    let tint = if ui.out.pal.is_some() {
        c.text
    } else if t.playing {
        music_color(ui.st)
    } else {
        c.faint
    };
    ui.p.fill(bar, h / 2.0, c.track);
    ui.p.fill(ltr(ui, rect(bar.x, bar.y, (bar.w * v).max(h), h)), h / 2.0, tint);
    if t.can_seek {
        let s = ui.spot(at.line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
        (s.role, s.glow, s.value) = (Role::Slider, None, v);
    }
    // What is left. The mark keeps the minus in front in Arabic.
    let (mut from, mut to) = (countdown(now as i64), format!("\u{200e}-{}", countdown((t.duration - now).max(0.0) as i64)));
    if ui.p.mirrored() {
        std::mem::swap(&mut from, &mut to);
    }
    let mut times = at.times;
    ui.text(&from, times.cut_left(60.0), 11.5, 400, c.dim);
    ui.right(&to, times.cut_right(60.0), 11.5, 400, c.dim);
}
fn keys(ui: &mut Ui, t: &Track, a: Rect) {
    let c = ui.c;
    let k = |ui: &Ui, n: f32, s: f32| {
        // Those at the ends stand where the line does.
        let x = a.cx() + n * (a.w - 32.0) / 4.0;
        ltr(ui, rect(x - s / 2.0, a.cy() - s / 2.0, s, s))
    };
    let r = k(ui, 0.0, 54.0);
    play_key(ui, MUSIC_KEY, r, t.playing);
    ui.spot(r, if t.playing { tr("Pause") } else { tr("Play") }, 27.0, Act::Media(Cmd::Toggle)).pic = Some(MUSIC_KEY.into());
    for (is, n, glyph, label, act) in [(t.can_prev, -1.0, g::PREV, tr("Previous"), Cmd::Prev), (t.can_next, 1.0, g::NEXT, tr("Next"), Cmd::Next)] {
        if is {
            let r = k(ui, n, 42.0);
            ui.p.icon(glyph, r, 20.0, c.text);
            ui.spot(r, label, 21.0, Act::Media(act)).tip = Some(label.into());
        }
    }
    if leaps(t.music, t.can_seek, t.shuffle.is_some() || t.repeat.is_some()) {
        for (n, label) in [(-2.0, tr("Back 10 seconds")), (2.0, tr("Forward 10 seconds"))] {
            let r = k(ui, n, 32.0);
            leap(ui, r, n > 0.0);
            ui.spot(r, label, 16.0, Act::Leap(LEAP * f64::from(n) / 2.0)).tip = Some(label.into());
        }
        return;
    }
    let mut mode = |n: f32, glyph, label: &str, on: bool, act| {
        let r = k(ui, n, 32.0);
        ui.p.icon(glyph, r, 16.0, if on { c.text } else { c.dim });
        if on {
            ui.p.circle(r.cx(), r.bottom() - 1.0, 2.0, c.text);
        }
        let s = ui.spot(r, label, 16.0, Act::Media(act));
        (s.role, s.tip) = (Role::Toggle(on), Some(label.into()));
    };
    if let Some(on) = t.shuffle {
        mode(-2.0, g::SHUFFLE, tr("Shuffle"), on, Cmd::Shuffle(!on));
    }
    if let Some(r) = t.repeat {
        let next = match r {
            Repeat::Off => Repeat::All,
            Repeat::All => Repeat::One,
            Repeat::One => Repeat::Off,
        };
        let one = r == Repeat::One;
        mode(2.0, if one { g::REPEAT_ONE } else { g::REPEAT }, tr(if one { "Repeat this one" } else { "Repeat" }), r != Repeat::Off, Cmd::Repeat(next));
    }
}
/// Nobody shuffles a clip, but goes back to hear something again. Browsers let nobody shuffle or repeat, not even a song.
fn leaps(music: bool, can_seek: bool, modes: bool) -> bool {
    can_seek && !(music && modes)
}
/// A turn with a number in it; the font has none for both ways.
fn leap(ui: &mut Ui, r: Rect, on: bool) {
    let c = ui.c.dim;
    // It ends at the top, and the head of the arrow lies on that end. Neither turns around in Arabic.
    let (from, to) = if on { (0.12, 1.0) } else { (0.0, 0.88) };
    ui.p.arc(r.cx(), r.cy(), 10.5, 1.5, from, to, c);
    ui.p.icon(if on != ui.p.mirrored() { g::RIGHT } else { g::LEFT }, rect(r.cx() - 5.0, r.cy() - 15.5, 10.0, 10.0), 8.0, c);
    ui.center("10", rect(r.x, r.y + 0.5, r.w, r.h), 9.5, 600, c);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn white_can_be_read_around_every_cover() {
        for n in 0..36 {
            for s in [0.0, 0.5, 1.0] {
                let (top, end) = ground(Some(Color::from_hsl(n as f32 * 10.0, s, 0.6)));
                for c in [top, end] {
                    let p = Palette::new(false, Color::WHITE, 0.7).on(top);
                    assert!(p.text == Color::WHITE && c.mix(Color::WHITE, Palette::DIM).contrast(c) >= 4.5, "{}", c.hex());
                }
            }
        }
    }
    #[test]
    fn the_ends_of_the_row_are_not_left_empty() {
        assert!(leaps(true, true, false) && leaps(false, true, true));
        assert!(!leaps(true, true, true) && !leaps(true, false, false));
    }
    #[test]
    fn covers_are_square_or_as_wide_as_a_video() {
        let of = |w, h| ratio(&Pixels { w, h, bgra: vec![] });
        assert_eq!((of(160, 90), of(640, 640), of(300, 900), of(900, 100)), (0.5625, 1.0, 1.0, 0.5625));
    }
}

//! Alt+Tab: live pictures of every window, numbered, filtered by typing.
use crate::state::*;
use crate::ui::*;
use smooth_core::config::Switcher;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 16.0;
const HEAD: f32 = 32.0;
const LINE: f32 = 44.0;
/// The picture beside a list.
const SIDE: f32 = 400.0;
const ICON: f32 = 76.0;

/// Columns and tile size for `n` windows on this screen.
fn cells(style: Switcher, n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let (w, h) = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    match style {
        // Smaller than this nobody could tell them apart any more.
        Switcher::Row if w / n as f32 >= 150.0 => {
            let t = (w / n as f32).min(330.0);
            (n, t, t / 1.6 + HEAD)
        }
        Switcher::Row | Switcher::Grid => grid(n, ctx),
        Switcher::List => {
            let cols = n.div_ceil((h / LINE) as usize);
            (cols, ((w - side(style, ctx)) / cols as f32).min(380.0), LINE)
        }
        Switcher::Icons => {
            let cols = n.min(10).min((w / ICON) as usize);
            // Many of them get smaller instead of leaving the screen.
            let q = ICON.min((h - HEAD) / n.div_ceil(cols) as f32);
            (cols, q, q)
        }
    }
}
/// What is beside the windows, and below them.
fn side(style: Switcher, ctx: Ctx) -> f32 {
    if style == Switcher::List && ctx.w >= 1200.0 {
        SIDE + 12.0
    } else {
        0.0
    }
}
fn below(style: Switcher) -> f32 {
    if style == Switcher::Icons {
        HEAD
    } else {
        0.0
    }
}
fn grid(n: usize, ctx: Ctx) -> (usize, f32, f32) {
    let n = n.max(1);
    let room = (ctx.w * 0.86 - 2.0 * PAD, ctx.h * 0.74 - 2.0 * PAD);
    let tile = |cols: usize| (room.0 / cols as f32).min(330.0).min((room.1 / n.div_ceil(cols) as f32 - HEAD) * 1.6);
    // As big as possible while everything fits. Several ways to do that: rather wide than tall, and full rows.
    let most = (1..=n.min(9)).map(tile).fold(0.0, f32::max);
    let shape = |cols: usize| {
        let rows = n.div_ceil(cols);
        let wide = cols as f32 * most / (rows as f32 * (most / 1.6 + HEAD));
        (wide / 2.2).ln().abs() + 0.3 * (cols * rows - n) as f32
    };
    let cols = (1..=n.min(9)).filter(|c| tile(*c) > most - 0.5).min_by(|a, b| shape(*a).total_cmp(&shape(*b))).unwrap_or(1);
    (cols, most, most / 1.6 + HEAD)
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let n = st.switch.len();
    let filter = if st.draft(Field::Filter).is_empty() { 0.0 } else { 40.0 };
    if n == 0 {
        return (380.0, 130.0 + filter);
    }
    let style = st.cfg.general.switcher;
    let (cols, w, h) = cells(style, n, ctx);
    let high = n.div_ceil(cols) as f32 * h + below(style);
    // The picture next to a list has to fit as well.
    let high = if side(style, ctx) > 0.0 { high.max(SIDE / 1.6) } else { high };
    let least = if style == Switcher::Icons { 420.0 } else { 260.0 };
    ((cols as f32 * w + side(style, ctx) + 2.0 * PAD).max(least), high + 2.0 * PAD + filter)
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if !st.draft(Field::Filter).is_empty() {
        let mut f = a.cut_top(34.0);
        a.cut_top(6.0);
        ui.p.icon(g::SEARCH, f.cut_left(28.0), 14.0, c.dim);
        ui.edit(f, Field::Filter, "", 14.0);
    }
    if st.switch.is_empty() {
        return ui.empty(a, g::WINDOW, tr("No windows"), if st.draft(Field::Filter).is_empty() { "" } else { tr("Nothing matches") });
    }
    let style = st.cfg.general.switcher;
    let (cols, w, h) = cells(style, st.switch.len(), ui.ctx);
    let chosen = st.switch.get(st.selected).and_then(|h| st.wins.iter().find(|x| x.hwnd == *h));
    if let Some(win) = chosen.filter(|_| side(style, ui.ctx) > 0.0) {
        let r = a.cut_right(SIDE);
        a.cut_right(12.0);
        shot(ui, win, r.center(SIDE, r.h.min(SIDE / 1.6)));
    }
    if let Some(win) = chosen.filter(|_| style == Switcher::Icons) {
        let r = a.cut_bottom(HEAD);
        ui.center(&win.title, rect(r.x, r.y + 6.0, r.w, r.h - 6.0), 13.5, 600, c.text);
    }
    let left = a.cx() - cols as f32 * w / 2.0;
    for (i, hwnd) in st.switch.iter().enumerate() {
        let Some(win) = st.wins.iter().find(|x| x.hwnd == *hwnd) else { continue };
        let id = st.owner.get(hwnd).cloned().unwrap_or_default();
        let r = rect(left + (i % cols) as f32 * w, a.y + (i / cols) as f32 * h, w, h).inset(4.0, 4.0);
        let on = i == st.selected;
        if on {
            ui.out.ring = Some((r, 16.0));
        }
        let s = ui.spot(r, &win.title, 16.0, Act::Window(*hwnd));
        s.role = Role::Radio(on);
        s.glow = None;
        if style == Switcher::Icons {
            ui.picture(&IconRef::App(id), r.center(r.h * 0.65, r.h * 0.65));
            continue;
        }
        if style == Switcher::List {
            let mut t = r.inset(12.0, 0.0);
            ui.picture(&IconRef::App(id), t.cut_left(24.0).center(24.0, 24.0));
            t.cut_left(12.0);
            tail(ui, win, i, &mut t);
            ui.text(&win.title, t, 13.5, if on { 600 } else { 400 }, c.text);
            continue;
        }
        let mut t = rect(r.x + 10.0, r.y + 5.0, r.w - 14.0, 22.0);
        ui.picture(&IconRef::App(id.clone()), t.cut_left(18.0).center(17.0, 17.0));
        t.cut_left(7.0);
        tail(ui, win, i, &mut t);
        ui.text(&win.title, t, 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
        shot(ui, win, rect(r.x + 7.0, r.y + 30.0, r.w - 14.0, r.h - 37.0));
    }
}
/// The number that goes there, or the way to close it.
fn tail(ui: &mut Ui, win: &smooth_platform::wins::Win, i: usize, t: &mut Rect) {
    if i == ui.st.selected {
        // Where the number was, as in Windows: only the window being pointed at can be closed.
        ui.icon_button(t.cut_right(24.0).center(22.0, 22.0), g::CLOSE, &format!("{} {}", tr("Close"), win.title), Act::CloseWindow(win.hwnd));
    } else if i < 9 {
        ui.center(&(i + 1).to_string(), t.cut_right(18.0), 11.0, 600, ui.c.faint);
    }
}
fn shot(ui: &mut Ui, win: &smooth_platform::wins::Win, r: Rect) {
    ui.p.fill(r, 11.0, ui.c.card);
    if win.minimized {
        ui.picture(&IconRef::App(ui.st.owner.get(&win.hwnd).cloned().unwrap_or_default()), r.center(48.0, 48.0));
    } else {
        ui.out.thumbs.push((win.hwnd, r));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn any_number_of_windows_fits_the_screen() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (1080.0, 1920.0), (2560.0, 1440.0)] {
            let ctx = Ctx { apps: 0, squeezed: false, folded: None, monitor: 0, w, h };
            for n in 1..60 {
                for style in [Switcher::Grid, Switcher::Row, Switcher::List, Switcher::Icons] {
                    let (cols, tw, th) = cells(style, n, ctx);
                    assert!(cols as f32 * tw + side(style, ctx) + 2.0 * PAD <= w && n.div_ceil(cols) as f32 * th + below(style) + 2.0 * PAD <= h * 0.8, "{style:?} {n} on {w}x{h}");
                    assert!(tw > 40.0, "{style:?} {n} on {w}x{h}: {tw}");
                }
            }
        }
    }

    #[test]
    fn wide_rather_than_tall() {
        let ctx = Ctx { apps: 10, squeezed: false, folded: None, monitor: 1, w: 1920.0, h: 1080.0 };
        let cols = |n| grid(n, ctx).0;
        assert_eq!((cols(1), cols(2), cols(3), cols(4)), (1, 2, 3, 2));
        assert_eq!((cols(5), cols(6), cols(7), cols(8), cols(9)), (3, 3, 4, 4, 3));
    }
}

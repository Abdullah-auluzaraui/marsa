//! What browsers are fetching: how much of each has arrived, and how fast.
use super::bar::speed;
use crate::state::*;
use crate::ui::*;
use smooth_core::downs::Down;
use smooth_core::i18n::{plural, tr};
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const ROW: f32 = 52.0;
const MOST: usize = 5;

pub fn size(st: &State) -> (f32, f32) {
    (340.0, 2.0 * PAD + 30.0 + st.downs.len().clamp(1, MOST) as f32 * ROW + 10.0 + 36.0)
}

fn called(d: &Down) -> &str {
    if d.name.is_empty() {
        tr("Has no name yet")
    } else {
        &d.name
    }
}
/// The one, or how many.
pub fn name(st: &State) -> String {
    match &st.downs[..] {
        [d] => called(d).into(),
        all => plural(all.len() as u64, "download", "downloads", ["تنزيل واحد", "تنزيلان", "تنزيلات", "تنزيلًا"]),
    }
}
/// How much of all has arrived.
pub fn total(st: &State) -> String {
    bytes(st.downs.iter().map(|d| d.got).sum())
}
pub fn mark(ui: &mut Ui, r: Rect, size: f32) {
    let r = r.center(size, size);
    ui.p.circle(r.cx(), r.cy(), size / 2.0, ui.c.accent.alpha(0.18));
    ui.p.icon(g::DOWNLOAD, r, size * 0.5, ui.c.accent);
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    ui.text(tr("Downloads"), a.cut_top(30.0), 15.0, 600, c.text);
    if let Some(dir) = smooth_platform::downs::folder() {
        ui.button(a.cut_bottom(36.0), Some(g::FOLDER), tr("Open the folder"), Kind::Normal, Act::Url(dir.to_string_lossy().into()));
    }
    for d in st.downs.iter().take(MOST) {
        let mut r = a.cut_top(ROW);
        let m = r.cut_left(36.0);
        mark(ui, m, 36.0);
        r.cut_left(12.0);
        ui.text(called(d), rect(r.x, r.cy() - 20.0, r.w, 20.0), 13.5, 400, c.text);
        ui.text(&format!("{} · {}", bytes(d.got), speed(d.speed)), rect(r.x, r.cy() + 1.0, r.w, 18.0), 12.0, 400, c.dim);
    }
}

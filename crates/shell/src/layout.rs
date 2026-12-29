//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::i18n::rtl;
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// What an open panel leaves free next to the side of the screen, if it can.
const SIDE: f32 = 40.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let split = st.split();
    // The other pill makes room for the one that opens.
    ctx.folded = match grown {
        Some((Island::Pill, _)) if split => Some(Island::Twin),
        Some((Island::Twin, _)) => Some(Island::Pill),
        _ => None,
    };
    let mut placed = arrange(st, sh, ctx, grown, split);
    // Nobody leaves the bar for the second pill: it folds first, and goes below the open panel if even that is too much.
    if split && grown.is_none_or(|g| g.0 != Island::Twin) {
        let open = ctx.folded.is_some();
        let mut less = Ctx { folded: Some(Island::Twin), ..*ctx };
        let v = arrange(st, sh, &mut less, grown, !open);
        if v.len() + open as usize > placed.len() || !open && v.len() == placed.len() && less.apps > ctx.apps {
            (placed, *ctx) = (v, less);
        }
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if matches!(p.kind, Island::Pill | Island::Twin) { bar::PILL_H } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ => bar::height(st, *ctx, p.kind),
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}
/// The row, as wide as `ctx.folded` makes it, with one pill or two.
fn arrange(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>, two: bool) -> Vec<Placed<Island>> {
    let mut order = st.cfg.bar.islands();
    if two {
        // At the end of what the first pill says.
        let at = order.iter().position(|i| *i == Island::Pill).unwrap_or(0) + !rtl() as usize;
        order.insert(at, Island::Twin);
    }
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    ctx.squeezed = false;
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // The apps take what the others leave.
    let n = st.tasks.len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (10.0 + bar::SLOT, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, bar::SLOT, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = row(&items, ctx.w, GAP);
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill. At the end of the
        // row it opens both ways, or it would run into the side of the screen.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let ends = [placed.first(), placed.last()].into_iter().flatten().any(|p| p.kind == i);
        let hold = match at.cmp(&mid) {
            _ if ends || i == Island::Twin => 0.5,
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        if matches!(i, Island::Pill | Island::Twin) && two {
            // Both open in the middle of the two, so from one to the other the panel stays where it is.
            let rest = arrange(st, sh, &mut Ctx { folded: None, ..*ctx }, None, true);
            let two: Vec<_> = rest.iter().filter(|p| matches!(p.kind, Island::Pill | Island::Twin)).collect();
            if let ([a, b], Some(p)) = (&two[..], placed.iter_mut().find(|p| p.kind == i)) {
                p.x = (a.x + b.x + b.w - p.w) / 2.0;
            }
        }
        let mut all = placed;
        let open = |row: &[Placed<Island>]| grow(row, i, s.0, hold, ctx.w, GAP, [MARGIN, SIDE]);
        placed = open(&all);
        // The apps give up places so that everybody can stay, but the last few only to stay themselves.
        let mut less = Ctx { squeezed: true, ..*ctx };
        while placed.len() < all.len() && less.apps > if placed.iter().any(|p| p.kind == Island::Apps) { 4 } else { 0 } {
            less.apps -= 1;
            let w = bar::size(st, sh, less, Island::Apps).0;
            all.iter_mut().filter(|p| p.kind == Island::Apps).for_each(|p| p.w = w);
            let v = open(&all);
            if v.len() > placed.len() {
                placed = v;
                (ctx.apps, ctx.squeezed) = (less.apps, true);
            }
        }
    }
    placed
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(MARGIN + bar::PILL_H - 3.0) + gap };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A bubble of size `s` in the place of `r`, never off the screen.
pub fn over(ctx: Ctx, r: Rect, s: (f32, f32)) -> Rect {
    let at = |c: f32, len: f32, room: f32| (c - len / 2.0).clamp(MARGIN, (room - len - MARGIN).max(MARGIN));
    rect(at(r.cx(), s.0, ctx.w), at(r.cy(), s.1, ctx.h), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}
/// How far something in the middle may go when it is dragged by this much: enough of it stays to take it back.
pub fn within(ctx: Ctx, s: (f32, f32), by: (f32, f32)) -> (f32, f32) {
    const STAYS: f32 = 120.0;
    let r = middle(ctx, s);
    (by.0.clamp(STAYS - r.right(), ctx.w - STAYS - r.x), by.1.clamp((MARGIN - r.y).min(0.0), (ctx.h - STAYS - r.y).max(0.0)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, tongue: Default::default() };
        (Ctx { apps: 0, squeezed: false, folded: None, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    #[test]
    fn a_dragged_sheet_can_always_be_taken_back() {
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (700.0, 400.0)] {
            let (ctx, _) = screen(w, h);
            let size = (860.0f32.min(w - 24.0), 620.0f32.min(h - 24.0));
            assert_eq!(within(ctx, size, (0.0, 0.0)), (0.0, 0.0));
            for by in [(-1e4, -1e4), (1e4, 1e4)] {
                let (x, y) = within(ctx, size, by);
                let r = middle(ctx, size).offset(x, y);
                assert!(r.right() >= 119.0 && r.x <= w - 119.0 && r.y >= 0.0 && r.y <= h - 100.0, "{r:?} on {w}x{h}");
            }
        }
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0))), Some((Island::Ai, (404.0, 600.0))), Some((Island::Memory, (340.0, 480.0)))] {
                let (mut ctx, mut st) = screen(w, h);
                st.cfg.bar.order = vec![Island::Memory, Island::Status, Island::Pill, Island::Apps, Island::Ai];
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                    assert!(r.x >= SIDE && r.right() <= w - SIDE, "{i:?} {r:?} on {w}x{h}");
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    /// A song with a long title, and a timer.
    fn two_pills(st: &mut State) {
        use std::time::{Duration, Instant};
        let title = "A title that is far too long for any pill to show all of it".to_string();
        st.track = Some(smooth_platform::media::Track {
            app: String::new(),
            title,
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 200.0,
            at: Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            music: true,
            shuffle: None,
            repeat: None,
            sources: vec![],
            waits: false,
            due: None,
        });
        st.timer = Some(crate::state::Timer { total: 1500, ends: Instant::now() + Duration::from_secs(900), paused: None, focus: true });
    }
    #[test]
    fn a_second_pill_pushes_nobody_off_the_bar() {
        let sh = shared();
        for w in [1920.0, 1536.0, 1366.0, 1280.0, 1080.0] {
            for order in [vec![Island::Disk, Island::Memory, Island::Cpu, Island::Status, Island::Pill, Island::Apps, Island::Ai], Island::ALL.to_vec()] {
                let (mut ctx, mut st) = screen(w, 900.0);
                st.cfg.bar.order = order;
                two_pills(&mut st);
                let timer = st.timer.take();
                let one = islands(&st, &sh, &mut ctx, None);
                let (apps, song) = (ctx.apps, one.iter().find(|p| p.0 == Island::Pill).unwrap().1.w);
                st.timer = timer;
                let two = islands(&st, &sh, &mut ctx, None);
                assert!(one.iter().all(|p| two.iter().any(|q| q.0 == p.0)) && ctx.apps >= apps, "{one:?} {two:?}");
                let at = |v: &[(Island, Rect)], i| v.iter().find(|p| p.0 == i).map(|p| p.1);
                assert!(at(&two, Island::Twin).unwrap().right() - at(&two, Island::Pill).unwrap().x <= song);
                // While one is open the other is a circle, and takes nobody's place either.
                let size = (456.0, 700.0);
                let alone = {
                    let timer = st.timer.take();
                    let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, size)));
                    st.timer = timer;
                    v
                };
                let open = |st: &State, ctx: &mut Ctx, i| islands(st, &sh, ctx, Some((i, size)));
                for (i, other) in [(Island::Pill, Island::Twin), (Island::Twin, Island::Pill)] {
                    let v = open(&st, &mut ctx, i);
                    assert!(at(&v, other).is_none_or(|r| r.w == bar::PILL_H));
                    assert!(v.iter().all(|p| p.1.x >= 0.0 && p.1.right() <= w));
                    let rest = |v: &[(Island, Rect)]| v.iter().filter(|p| !matches!(p.0, Island::Pill | Island::Twin)).count();
                    assert!(i == Island::Twin || rest(&v) >= rest(&alone), "{alone:?} {v:?} on {w}");
                }
            }
        }
    }
    #[test]
    fn both_pills_open_in_the_same_place() {
        let (sh, (mut ctx, mut st)) = (shared(), screen(1920.0, 1080.0));
        two_pills(&mut st);
        let [a, b] = [Island::Pill, Island::Twin].map(|i| {
            let v = islands(&st, &sh, &mut ctx, Some((i, (456.0, 700.0))));
            assert!(v.iter().any(|p| p.1.w == bar::PILL_H));
            v.iter().find(|p| p.0 == i).unwrap().1
        });
        assert!((a.x - b.x).abs() <= 1.0, "{a:?} {b:?}");
        // A song that has been paused for long gives its place back to the timer.
        st.track.as_mut().unwrap().playing = false;
        assert!(st.pill() == crate::state::Pill::Timer && islands(&st, &sh, &mut ctx, None).iter().all(|p| p.0 != Island::Twin));
    }
    #[test]
    fn a_call_has_the_second_pill_and_the_timer_the_first() {
        use crate::state::{Pill, Twin};
        let (sh, (mut ctx, mut st)) = (shared(), screen(1920.0, 1080.0));
        two_pills(&mut st);
        let timer = st.timer.take();
        let pill = |v: &[(Island, Rect)], i| v.iter().find(|p| p.0 == i).map(|p| p.1);
        let song = pill(&islands(&st, &sh, &mut ctx, None), Island::Pill).unwrap().w;
        (st.timer, st.call) = (timer, Some(Default::default()));
        let v = islands(&st, &sh, &mut ctx, None);
        assert!(st.pill() == Pill::Media && st.twin() == Some(Twin::Call));
        assert!(pill(&v, Island::Twin).unwrap().right() - pill(&v, Island::Pill).unwrap().x <= song);
        // With nobody singing the timer has the whole first pill.
        st.track = None;
        assert!(st.pill() == Pill::Timer && pill(&islands(&st, &sh, &mut ctx, None), Island::Twin).is_some());
        (st.timer, st.call) = (None, None);
        assert_eq!(st.twin(), None);
    }
    #[test]
    fn the_apps_stay_next_to_an_open_panel() {
        let sh = shared();
        for w in [1920.0, 1536.0, 1366.0] {
            for order in [[Island::Status, Island::Pill, Island::Apps, Island::Ai], [Island::Ai, Island::Apps, Island::Pill, Island::Status]] {
                let (mut ctx, mut st) = screen(w, 864.0);
                st.cfg.bar.order = order.to_vec();
                st.tasks = (0..40).map(|i| smooth_core::tasks::Task { id: i.to_string(), ..Default::default() }).collect();
                two_pills(&mut st);
                islands(&st, &sh, &mut ctx, None);
                let apps = ctx.apps;
                assert!(!ctx.squeezed);
                // The size of Start.
                let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (640.0, 800.0))));
                let r = v.iter().find(|p| p.0 == Island::Apps).unwrap().1;
                assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.w == bar::size(&st, &sh, ctx, Island::Apps).0, "{v:?}");
                assert!(ctx.squeezed && (1..apps).contains(&ctx.apps), "{} of {apps} on {w}", ctx.apps);
                islands(&st, &sh, &mut ctx, None);
                assert_eq!((ctx.apps, ctx.squeezed), (apps, false));
            }
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
            let r = over(ctx, rect(x, 400.0, 60.0, 20.0), (200.0, 30.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.cy() == 410.0);
        }
    }
}

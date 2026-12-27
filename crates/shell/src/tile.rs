//! Windows side by side.
use crate::app::App;
use crate::state::State;
use smooth_core::i18n::tr;
use smooth_core::layout::tiles;
use smooth_platform::{util, wins};

/// Between two windows, and between them and the edge of the screen.
const GAP: f32 = 8.0;

#[derive(Default)]
pub struct Tiles {
    /// Who comes first, so that a window keeps its place while others come and go.
    order: Vec<isize>,
    /// What there was last time: windows and their screens.
    was: Vec<(isize, isize)>,
    /// Where they were before.
    back: Vec<(isize, wins::Landing)>,
}

/// Those that can be arranged on screen `m`, front to back.
fn on(st: &State, m: isize) -> Vec<isize> {
    let hidden = |h: &isize| st.owner.get(h).is_some_and(|id| st.cfg.bar.hidden_apps.contains(id));
    st.wins.iter().filter(|w| !w.minimized && w.monitor == m && !hidden(&w.hwnd) && wins::arrangeable(w.hwnd)).map(|w| w.hwnd).collect()
}

impl App {
    /// Side by side, or back to how they were.
    pub fn arrange(&mut self, m: isize) {
        self.windows();
        let list = on(&self.st, m);
        self.close(false);
        if list.is_empty() {
            return self.say(tr("There are no windows to arrange here"), "");
        }
        if self.st.cfg.general.tile {
            // Each has its place already; only what was moved away goes back to it.
            return self.keep_tiled(true);
        }
        let back = std::mem::take(&mut self.tiles.back);
        if back.len() == list.len() && back.iter().all(|b| list.contains(&b.0)) {
            for (h, l) in &back {
                wins::move_to(*h, l);
            }
            // Maximising brings a window to the front, over the one that lay there.
            back.iter().rev().for_each(|b| wins::raise(b.0));
            wins::activate(back[0].0);
            return;
        }
        self.tiles.back = list.iter().filter_map(|h| Some((*h, wins::stand(*h)?))).collect();
        self.lay(m, &list);
    }
    fn lay(&mut self, m: isize, list: &[isize]) {
        let Some((area, scale)) = wins::work(m) else { return };
        let gap = GAP * scale;
        let mut again = false;
        for (h, r) in list.iter().zip(tiles(list.len(), area.inset(gap, gap), gap)) {
            again |= wins::fit(*h, m, r) == Some(false);
        }
        if again {
            self.later(crate::app::Tick::Tile, 250);
        }
    }
    /// The edges of a window that was maximised are only known now.
    pub fn lay_again(&mut self) {
        for m in util::monitors() {
            let list = on(&self.st, m.id);
            let mine: Vec<isize> = self.tiles.back.iter().map(|b| b.0).filter(|h| list.contains(h)).collect();
            if self.st.cfg.general.tile {
                self.lay(m.id, &self.sorted(&list));
            } else if !mine.is_empty() && mine.len() == list.len() {
                self.lay(m.id, &mine);
            }
        }
    }
    fn sorted(&self, list: &[isize]) -> Vec<isize> {
        self.tiles.order.iter().copied().filter(|h| list.contains(h)).collect()
    }
    /// By itself: after a window has come or gone, or was `dropped` somewhere.
    pub fn keep_tiled(&mut self, dropped: bool) {
        if !self.st.cfg.general.tile || self.game {
            return self.tiles.was.clear();
        }
        // Whoever holds a window is not done yet; that it was let go is told as well.
        if !dropped && util::dragging() {
            return;
        }
        let screens: Vec<(isize, Vec<isize>)> = util::monitors().iter().map(|m| (m.id, on(&self.st, m.id))).collect();
        let mut now: Vec<(isize, isize)> = screens.iter().flat_map(|(m, l)| l.iter().map(move |h| (*h, *m))).collect();
        now.sort_unstable();
        if now == self.tiles.was && !dropped {
            return;
        }
        self.tiles.order.retain(|h| now.iter().any(|n| n.0 == *h));
        for (h, _) in screens.iter().flat_map(|(m, l)| l.iter().map(move |h| (*h, *m))) {
            if !self.tiles.order.contains(&h) {
                self.tiles.order.push(h);
            }
        }
        for (m, list) in &screens {
            // The rest of a screen on which something else fills everything is not to be seen anyway.
            if self.st.wins.iter().any(|w| w.monitor == *m && !w.minimized && wins::fullscreen(w.hwnd).is_some()) {
                continue;
            }
            let mut mine = self.sorted(list);
            if dropped {
                self.swap(*m, &mut mine);
            }
            let changed = |v: &[(isize, isize)]| v.iter().filter(|x| x.1 == *m).copied().collect::<Vec<_>>();
            if dropped || changed(&now) != changed(&self.tiles.was) {
                self.lay(*m, &mine);
            }
        }
        self.tiles.was = now;
    }
    /// A window dropped on the place of another takes it, and the other one gets its own.
    fn swap(&mut self, m: isize, list: &mut [isize]) {
        let (Some((area, scale)), Some(i)) = (wins::work(m), list.iter().position(|h| *h == wins::foreground())) else { return };
        let Some(at) = wins::stand(list[i]).map(|l| l.seen) else { return };
        let all = tiles(list.len(), area.inset(GAP * scale, GAP * scale), GAP * scale);
        let Some(j) = all.iter().position(|r| r.contains(at.cx(), at.cy())).filter(|j| *j != i) else { return };
        let place = |h: isize| self.tiles.order.iter().position(|o| *o == h);
        if let (Some(a), Some(b)) = (place(list[i]), place(list[j])) {
            self.tiles.order.swap(a, b);
            list.swap(i, j);
        }
    }
}

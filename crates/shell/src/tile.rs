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
    /// Where they were before.
    back: Vec<(isize, wins::Landing)>,
    /// Those that have just gone back, front to back.
    order: Vec<isize>,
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
        let back = std::mem::take(&mut self.tiles.back);
        if back.len() == list.len() && back.iter().all(|b| list.contains(&b.0)) {
            for (h, l) in &back {
                wins::move_to(*h, l);
            }
            // Maximising brings a window to the front, over the one that lay there.
            back.iter().rev().for_each(|b| wins::raise(b.0));
            wins::activate(back[0].0);
            // Each moves in its own time, and a slow one ends up over the others.
            self.tiles.order = back.iter().map(|b| b.0).collect();
            self.later(crate::app::Tick::Tile, 250);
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
        wins::pile(&std::mem::take(&mut self.tiles.order));
        for m in util::monitors() {
            let list = on(&self.st, m.id);
            let mine: Vec<isize> = self.tiles.back.iter().map(|b| b.0).filter(|h| list.contains(h)).collect();
            if !mine.is_empty() && mine.len() == list.len() {
                self.lay(m.id, &mine);
            }
        }
    }
}

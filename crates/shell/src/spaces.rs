//! Going from one group of apps to another.
use crate::app::{App, Tick};
use crate::state::*;
use crate::views::topic;
use smooth_core::i18n::tr;
use smooth_core::spaces::{go, Space};
use smooth_platform::{apps, util, wins};
use std::time::Duration;

/// The apps with a window, as they are on the bar.
fn open(st: &State) -> Vec<String> {
    st.tasks.iter().filter(|t| !t.windows.is_empty()).map(|t| t.id.clone()).collect()
}

/// What going to a space has changed.
pub struct Before {
    /// The windows that were open, front to back, and those that were not.
    open: Vec<isize>,
    away: Vec<isize>,
    here: Option<String>,
}

impl App {
    pub fn space(&mut self, n: usize) {
        self.windows();
        let Some(to) = self.st.cfg.spaces.get(n).cloned() else { return };
        let windows: Vec<_> = self.st.wins.iter().filter_map(|w| Some((w.hwnd, self.st.owner.get(&w.hwnd)?.as_str(), w.minimized))).collect();
        let m = to.moves(&windows, &self.st.cfg.bar.hidden_apps);
        self.before_space = Some(Before {
            open: windows.iter().filter(|w| !w.2).map(|w| w.0).collect(),
            away: windows.iter().filter(|w| w.2 && m.show.contains(&w.0)).map(|w| w.0).collect(),
            here: self.st.cfg.spaces.iter().find(|s| s.here).map(|s| s.name.clone()),
        });
        if !m.start.is_empty() {
            self.expect();
        }
        self.close(false);
        m.away.iter().for_each(|h| wins::minimize(*h));
        self.stack(m.show);
        m.start.iter().for_each(|id| self.starts(id));
        if !m.start.is_empty() {
            util::thread("launch", move || {
                for id in &m.start {
                    apps::launch(id, false);
                }
            });
        }
        self.set(|c| go(&mut c.spaces, n));
        self.say(&to.name, if m.away.is_empty() { "" } else { tr("Other windows are put away") });
        if let Some(t) = &mut self.st.toast {
            (t.to, t.until) = (To::Before, t.until + Duration::from_secs(6));
        }
    }
    /// Bring these up so that they lie in this order, front to back.
    fn stack(&mut self, list: Vec<isize>) {
        list.iter().skip(1).rev().for_each(|h| wins::raise(*h));
        if let Some(h) = list.first() {
            wins::activate(*h);
            // Each comes in its own time, and a slow one ends up over the others.
            self.raised = list;
            self.later(Tick::Raised, 250);
        }
    }
    pub fn raise_again(&mut self) {
        wins::pile(&std::mem::take(&mut self.raised));
    }
    /// The windows as they were before the last space. Apps it has started stay open.
    pub fn space_back(&mut self) {
        self.st.toast = None;
        self.dirty |= topic::NOTES;
        let Some(b) = self.before_space.take() else { return };
        self.windows();
        let there = |h: &&isize| self.st.owner.contains_key(*h);
        b.away.iter().filter(there).for_each(|h| wins::minimize(*h));
        let open: Vec<isize> = b.open.iter().filter(there).copied().collect();
        self.stack(open);
        self.set(|c| c.spaces.iter_mut().for_each(|s| s.here = b.here.as_ref() == Some(&s.name)));
    }
    /// A space of this name, with what is open now. One there is already takes it over.
    pub fn new_space(&mut self, name: &str) {
        let apps = open(&self.st);
        if apps.is_empty() {
            return self.say(tr("Open the apps it should have first"), "");
        }
        let name = name.to_string();
        self.set(|c| match c.spaces.iter_mut().find(|s| s.name == name) {
            Some(s) => s.apps = apps,
            None => c.spaces.push(Space { name, apps, ..Default::default() }),
        });
    }
    pub fn space_take(&mut self, n: usize) {
        if let Some(name) = self.st.cfg.spaces.get(n).map(|s| s.name.clone()) {
            self.new_space(&name);
        }
    }
}

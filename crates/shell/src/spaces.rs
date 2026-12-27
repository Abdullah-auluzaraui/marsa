//! Going from one group of apps to another.
use crate::app::App;
use crate::state::*;
use smooth_core::i18n::tr;
use smooth_core::spaces::{quiet, Space};
use smooth_platform::{apps, util, wins};

/// The apps with a window, as they are on the bar.
fn open(st: &State) -> Vec<String> {
    st.tasks.iter().filter(|t| !t.windows.is_empty()).map(|t| t.id.clone()).collect()
}

impl App {
    pub fn space(&mut self, n: usize) {
        self.windows();
        let Some(to) = self.st.cfg.spaces.get(n).cloned() else { return };
        let windows: Vec<_> = self.st.wins.iter().filter_map(|w| Some((w.hwnd, self.st.owner.get(&w.hwnd)?.as_str(), w.minimized))).collect();
        let m = to.moves(&windows, &self.st.cfg.bar.hidden_apps);
        if !m.start.is_empty() {
            self.expect();
        }
        self.close(false);
        m.away.iter().for_each(|h| wins::minimize(*h));
        // From the back, so that they lie as they did.
        m.show.iter().skip(1).rev().for_each(|h| wins::raise(*h));
        if let Some(h) = m.show.first() {
            wins::activate(*h);
        }
        m.start.iter().for_each(|id| self.starts(id));
        if !m.start.is_empty() {
            util::thread("launch", move || {
                for id in &m.start {
                    apps::launch(id, false);
                }
            });
        }
        let from = self.st.cfg.spaces.iter().find(|s| Some(&s.name) == self.st.space.as_ref());
        if let Some(q) = quiet(from, &to) {
            self.set(|c| c.alerts.do_not_disturb = q);
        }
        self.say(&to.name, "");
        self.st.space = Some(to.name);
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

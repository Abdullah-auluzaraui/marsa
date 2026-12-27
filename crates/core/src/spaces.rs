//! Apps that belong together, brought up and put away as one.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Space {
    pub name: String,
    pub apps: Vec<String>,
    /// Leave the windows of other apps where they are.
    pub keep: bool,
    /// Do not disturb while it lasts.
    pub quiet: bool,
    /// The one gone to last.
    pub here: bool,
}

#[derive(Debug, Default, PartialEq)]
pub struct Moves {
    /// Apps without a window.
    pub start: Vec<String>,
    /// Front to back.
    pub show: Vec<isize>,
    pub away: Vec<isize>,
}

impl Space {
    /// `windows`: (window, app, minimised), front to back. An app hidden from the bar is left alone: nothing there would bring it back.
    pub fn moves(&self, windows: &[(isize, &str, bool)], hidden: &[String]) -> Moves {
        let mine = |id: &str| self.apps.iter().any(|a| a == id);
        Moves {
            start: self.apps.iter().filter(|a| !windows.iter().any(|w| w.1 == **a)).cloned().collect(),
            show: windows.iter().filter(|w| mine(w.1)).map(|w| w.0).collect(),
            away: windows.iter().filter(|w| !self.keep && !w.2 && !mine(w.1) && !hidden.iter().any(|h| h == w.1)).map(|w| w.0).collect(),
        }
    }
}

/// Whether the space somebody is in wants quiet. It ends when this does: by going elsewhere, or by changing or removing the space.
pub fn quiet(all: &[Space]) -> bool {
    all.iter().any(|s| s.here && s.quiet)
}
/// Go to one of them.
pub fn go(all: &mut [Space], n: usize) {
    all.iter_mut().enumerate().for_each(|(i, s)| s.here = i == n);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn work() -> Space {
        Space { name: "Work".into(), apps: vec!["code".into(), "mail".into()], ..Default::default() }
    }
    #[test]
    fn a_space_starts_shows_and_puts_away() {
        let open = [(1, "music", false), (2, "code", true), (3, "code", false), (4, "game", true), (5, "secret", false)];
        let m = work().moves(&open, &["secret".into()]);
        assert_eq!(m, Moves { start: vec!["mail".into()], show: vec![2, 3], away: vec![1] });
        assert!(Space { keep: true, ..work() }.moves(&open, &[]).away.is_empty());
    }
    #[test]
    fn quiet_ends_with_the_space_that_wanted_it() {
        let mut all = vec![work(), Space { quiet: true, ..work() }];
        assert!(!quiet(&all));
        go(&mut all, 1);
        assert!(quiet(&all) && !quiet(&all[..1]), "or it is removed");
        go(&mut all, 0);
        assert!(!quiet(&all) && all[0].here);
    }
}

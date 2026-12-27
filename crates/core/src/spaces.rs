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

/// Do not disturb after going from one space to the next. `None`: nothing changes, so that what somebody switched on by hand stays.
pub fn quiet(from: Option<&Space>, to: &Space) -> Option<bool> {
    (to.quiet || from.is_some_and(|f| f.quiet)).then_some(to.quiet)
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
        let study = Space { quiet: true, ..work() };
        assert_eq!((quiet(None, &work()), quiet(None, &study), quiet(Some(&study), &work())), (None, Some(true), Some(false)));
    }
}

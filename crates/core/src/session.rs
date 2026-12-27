//! What was open when the user signed out, to bring it back the next time.
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Place {
    /// Only the app; the names of documents and pages are nobody's business.
    pub app: String,
    /// Left, top, width, height on the desktop.
    pub at: [i32; 4],
    pub maximized: bool,
    pub minimized: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    /// When the computer was started, in seconds since 1970, and which sign-in since then it is.
    pub boot: i64,
    pub logon: u64,
    pub places: Vec<Place>,
}

impl Session {
    /// The clock may have been set in between.
    pub fn same(&self, o: &Session) -> bool {
        self.logon == o.logon && (self.boot - o.boot).abs() < 300
    }
}
/// What is not open, each app once.
pub fn missing(places: &[Place], open: &[String]) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for p in places {
        if !p.app.is_empty() && !open.contains(&p.app) && !v.contains(&p.app) {
            v.push(p.app.clone());
        }
    }
    v
}
/// Windows that have come since: which goes where. Used places are taken off the list.
pub fn settle(places: &mut Vec<Place>, fresh: &[(isize, String)]) -> Vec<(isize, Place)> {
    fresh.iter().filter_map(|(w, app)| Some((*w, places.remove(places.iter().position(|p| p.app == *app)?)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn place(app: &str, x: i32) -> Place {
        Place { app: app.into(), at: [x, 0, 800, 600], ..Default::default() }
    }
    #[test]
    fn only_what_is_closed_comes_back() {
        let all = [place("mail", 0), place("code", 1), place("mail", 2), place("", 3), place("web", 4)];
        assert_eq!(missing(&all, &["code".into()]), ["mail", "web"]);
        assert!(missing(&all, &["code".into(), "mail".into(), "web".into()]).is_empty());
    }
    #[test]
    fn each_window_gets_a_place_of_its_app() {
        let mut all = vec![place("mail", 0), place("code", 1), place("mail", 2)];
        let got = settle(&mut all, &[(7, "mail".into()), (8, "chat".into()), (9, "mail".into()), (10, "mail".into())]);
        assert_eq!(got.iter().map(|(w, p)| (*w, p.at[0])).collect::<Vec<_>>(), [(7, 0), (9, 2)]);
        assert_eq!(all, [place("code", 1)]);
    }
    #[test]
    fn a_restart_of_marsa_is_not_a_new_session() {
        let s = |boot, logon| Session { boot, logon, places: vec![] };
        assert!(s(1000, 5).same(&s(1020, 5)));
        assert!(!s(1000, 5).same(&s(1000, 6)) && !s(1000, 5).same(&s(9000, 5)));
    }
}

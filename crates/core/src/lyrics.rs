//! The words of a song with the time each line is sung, as LRCLIB has them.
use crate::feeds::{plain, same_singer, words};
use serde_json::Value;

/// When it starts, in seconds, and the line; empty while nobody sings.
pub type Line = (f64, String);

/// How far the length of a recording may be off. A video with another beginning would be out of step.
const APART: f64 = 3.0;

/// What is playing. A player may tell the new title while the length is still that of the song before.
#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub app: String,
    pub title: String,
    pub length: f64,
}
impl Song {
    pub fn is(&self, app: &str, title: &str, length: f64) -> bool {
        self.app == app && self.title == title && (self.length - length).abs() <= APART
    }
}
/// Whether to ask for this one: not again, and not for ever where the length grows, as with something live.
pub fn wanted<'a>(asked: impl Iterator<Item = &'a Song>, app: &str, title: &str, length: f64) -> bool {
    let same: Vec<_> = asked.filter(|s| s.app == app && s.title == title).collect();
    same.len() < 3 && !same.iter().any(|s| s.is(app, title, length))
}

/// Where to look, the better question first.
pub fn questions(title: &str, artist: &str) -> [String; 2] {
    let title = plain(title);
    let own = title.contains(" - ") || title.contains(" – ");
    let name = artist.strip_suffix(" - Topic").unwrap_or(artist);
    [if own { title.clone() } else { format!("{title} {name}").trim().into() }, title].map(|q| format!("https://lrclib.net/api/search?q={}", crate::search::encode(&q)))
}

/// The lines of the very recording that is playing, out of an answer. The wrong words are worse than none.
pub fn find(json: &str, title: &str, artist: &str, length: f64) -> Option<Vec<Line>> {
    let all: Vec<Value> = serde_json::from_str(json).ok()?;
    let parts = |t: &str| plain(t).replace(" – ", " - ").replace(" | ", " - ").split(" - ").map(words).filter(|p| !p.is_empty()).collect::<Vec<_>>();
    let ours = parts(title);
    all.iter()
        .filter_map(|r| {
            let (t, a) = (r["trackName"].as_str()?, r["artistName"].as_str()?);
            let off = (r["duration"].as_f64()? - length).abs();
            let fits = off <= APART && parts(t).iter().any(|p| ours.contains(p)) && (words(a) == words(artist) || same_singer(a, &format!("{artist} {title}")));
            let lines = if fits { read(r["syncedLyrics"].as_str()?) } else { vec![] };
            (!lines.is_empty()).then_some((off, lines))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|x| x.1)
}
/// `[01:02.50] words`; a line that is sung again has several times.
fn read(text: &str) -> Vec<Line> {
    let mut out = vec![];
    for line in text.lines() {
        let (mut rest, mut times) = (line.trim(), vec![]);
        while let Some((stamp, more)) = rest.strip_prefix('[').and_then(|r| r.split_once(']')) {
            let time = stamp.split_once(':').and_then(|(m, s)| Some(m.parse::<u32>().ok()? as f64 * 60.0 + s.replace(':', ".").parse::<f64>().ok()?));
            let Some(time) = time.filter(|t| t.is_finite() && *t >= 0.0) else { break };
            times.push(time);
            rest = more.trim_start();
        }
        out.extend(times.into_iter().map(|t| (t, rest.to_string())));
    }
    out.sort_by(|a, b| a.0.total_cmp(&b.0));
    out
}
/// The line that is being sung, if the first has begun.
pub fn at(lines: &[Line], now: f64) -> Option<usize> {
    lines.partition_point(|l| l.0 <= now).checked_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;
    const LRC: &str = "[ar: Somebody]\n[00:10.50] First\n[00:12.00]\n[00:20.00][00:40.25] Again\nno time\n[00:30.00] Third";
    fn answer(all: &[(&str, &str, f64, Option<&str>)]) -> String {
        serde_json::json!(all.iter().map(|(t, a, d, l)| serde_json::json!({"trackName": t, "artistName": a, "duration": d, "syncedLyrics": l})).collect::<Vec<_>>()).to_string()
    }
    #[test]
    fn lines_are_read_in_order() {
        let l = read(LRC);
        assert_eq!(l.iter().map(|l| (l.0, l.1.as_str())).collect::<Vec<_>>(), [(10.5, "First"), (12.0, ""), (20.0, "Again"), (30.0, "Third"), (40.25, "Again")]);
        assert_eq!([0.0, 10.5, 11.0, 25.0, 99.0].map(|t| at(&l, t)), [None, Some(0), Some(0), Some(2), Some(4)]);
        assert!(read("[99999999999:00] x\n[nan:00] y\n[00:inf] z\n[").is_empty());
    }
    #[test]
    fn only_the_same_recording_counts() {
        let json = answer(&[
            ("Harbour Lights", "The Quiet Hours", 240.0, Some("[00:01.00] live")),
            ("Harbour Lights", "Somebody Else", 200.0, Some("[00:01.00] other")),
            ("Harbour Lights", "The Quiet Hours", 200.0, None),
            ("The Quiet Hours - Harbour Lights", "The Quiet Hours", 202.0, Some("[00:01.00] near")),
            ("Harbour Lights (Remastered)", "The Quiet Hours", 201.0, Some("[00:01.00] nearest")),
        ]);
        let of = |t: &str, a: &str, d| find(&json, t, a, d).map(|l| l[0].1.clone());
        assert_eq!(of("Harbour Lights", "The Quiet Hours", 200.0).as_deref(), Some("nearest"));
        assert_eq!(of("The Quiet Hours - Harbour Lights (Official Video)", "QuietHoursVEVO", 201.0).as_deref(), Some("nearest"));
        assert_eq!(of("Harbour Lights", "The Quiet Hours", 220.0), None, "another length");
        assert_eq!(of("Harbour", "The Quiet Hours", 200.0), None);
        assert_eq!(find("<html>", "a", "b", 1.0), None);
        assert!(find(&answer(&[("تملي معاك", "عمرو دياب", 200.0, Some("[00:01.00] x"))]), "تملي معاك", "Amr Diab", 200.0).is_some(), "the singer in other letters");
        assert!(find(&answer(&[("Harbour", "U2", 200.0, Some("[00:01.00] x"))]), "Harbour", "U2", 200.0).is_some(), "a short name");
    }
    #[test]
    fn a_late_length_is_asked_about_again() {
        let song = |length| Song { app: "p".into(), title: "New".into(), length };
        let asks = |v: &[Song], d| wanted(v.iter(), "p", "New", d);
        assert!(asks(&[], 200.0) && !asks(&[song(200.0)], 201.0));
        assert!(asks(&[song(180.0)], 200.0), "that was the length of the song before");
        assert!(!asks(&[song(10.0), song(20.0), song(30.0)], 40.0), "a live one grows");
    }
    #[test]
    fn what_is_asked() {
        assert!(questions("Harbour Lights (Official Video)", "The Quiet Hours - Topic")[0].ends_with("q=Harbour%20Lights%20The%20Quiet%20Hours"));
        assert!(questions("The Quiet Hours - Harbour Lights", "QuietVEVO")[0].ends_with("Harbour%20Lights"));
    }
}

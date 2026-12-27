//! The words of a song with the time each line is sung, as LRCLIB has them.
use crate::feeds::{bones, plain, same_singer, words};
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

/// The parts of a title, in the groups it has them in: “Artist - Title | the same in other letters”.
fn parts(title: &str) -> Vec<Vec<String>> {
    // Vowel marks and apostrophes are written or left out as people like.
    let t: String = title
        .chars()
        .filter(|c| !matches!(c, '\u{64b}'..='\u{652}' | '\u{640}' | '’' | '`'))
        .map(|c| match c {
            '（' => '(',
            '）' => ')',
            '|' | '｜' | '／' => '\n',
            '–' | '—' | '"' | '“' | '”' | '「' | '」' | '『' | '』' | '【' | '】' | '…' => '\t',
            c => c,
        })
        .collect();
    let t = plain(&t).replace(" / ", "\n");
    let t = [" - ", " '", "' ", "..."].iter().fold(t, |t, m| t.replace(m, "\t")).replace('\'', "");
    t.split('\n').map(|g| g.split('\t').map(bare).filter(|p| !words(p).is_empty()).map(String::from).collect::<Vec<_>>()).filter(|g| !g.is_empty()).collect()
}
/// Without what videos add at the end.
fn bare(part: &str) -> &str {
    const ADDED: [&str; 17] = ["official", "video", "audio", "lyric", "lyrics", "mv", "m/v", "hd", "hq", "4k", "clip", "visualizer", "فيديو", "كليب", "حصريا", "حصري", "كلمات"];
    let whole = part.trim();
    let is = |w: &str, or: &[&str]| ADDED.contains(&w) || or.contains(&w);
    if whole.contains(' ') && whole.to_lowercase().split_whitespace().all(|w| is(w, &["music", "version"])) || whole == "حصريا" {
        return "";
    }
    let mut p = whole;
    while let Some((rest, last)) = p.rsplit_once(' ') {
        let last = last.to_lowercase();
        // These two may well belong to a name.
        if !is(&last, if p == whole { &[] } else { &["music", "version"] }) {
            break;
        }
        p = rest.trim_end();
    }
    p
}
fn singer(artist: &str) -> &str {
    artist.strip_suffix(" - Topic").unwrap_or(artist)
}

/// What makes another recording of a song, with its words at other times.
const VERSIONS: [&str; 22] = [
    "remix",
    "live",
    "acoustic",
    "instrumental",
    "karaoke",
    "cover",
    "slowed",
    "sped",
    "nightcore",
    "reverb",
    "unplugged",
    "demo",
    "orchestral",
    "mashup",
    "extended",
    "ريمكس",
    "لايف",
    "كوفر",
    "جلسه",
    "حفله",
    "مسرعه",
    "بطيء",
];
fn versions(title: &str) -> Vec<String> {
    let mut v: Vec<String> = words(title).split(' ').filter(|w| VERSIONS.contains(w)).map(String::from).collect();
    v.sort();
    v.dedup();
    v
}

/// Where to look, the better question first.
pub fn questions(title: &str, artist: &str) -> Vec<String> {
    let (all, name) = (parts(title), singer(artist));
    let whole = all.iter().take(2).map(|g| if g.len() > 1 { g.join(" ") } else { format!("{} {name}", g[0]) });
    // The name comes first more often than last.
    let alone = all.iter().take(2).flat_map(|g| g.iter().rev().take(2)).cloned();
    let mut out: Vec<String> = vec![];
    if !versions(title).is_empty() {
        // Which one it is stands in what is left out otherwise.
        out.push(words(title));
    }
    for q in whole.chain(alone) {
        if !out.contains(&q) {
            out.push(q);
        }
    }
    out.truncate(5);
    out.iter().map(|q| format!("https://lrclib.net/api/search?q={}", crate::search::encode(q))).collect()
}

/// Whether two have their lines at the same times.
fn alike(a: &[Line], b: &[Line]) -> bool {
    let first = |l: &[Line], w: &str| l.iter().find(|x| words(&x.1) == w).map(|x| x.0);
    let mut seen = vec![];
    let mut apart: Vec<f64> = vec![];
    for (t, line) in a {
        let w = words(line);
        if !w.is_empty() && !seen.contains(&w) {
            apart.extend(first(b, &w).map(|o| (o - t).abs()));
            seen.push(w);
        }
    }
    apart.sort_by(f64::total_cmp);
    apart.len() >= 3 && apart[apart.len() / 2] < 0.5
}

/// The lines of the very recording that is playing, out of all answers. The wrong words are worse than none.
pub fn find(answers: &[String], title: &str, artist: &str, length: f64) -> Option<Vec<Line>> {
    let flat = |t: &str| parts(t).concat().iter().map(|p| words(p)).collect::<Vec<_>>();
    let (ours, full, version) = (flat(title), words(title), versions(title));
    let singers = words(artist);
    let among = format!("{full} {singers}");
    let same = |a: &str, b: &str| a == b || a.is_ascii() != b.is_ascii() && Some(bones(a)).is_some_and(|a| a.chars().count() > 2 && a == bones(b));
    // How far off, and the lines.
    let mut all: Vec<(f64, Vec<Line>)> = vec![];
    let mut ids = std::collections::HashSet::new();
    for r in answers.iter().filter_map(|a| serde_json::from_str::<Vec<Value>>(a).ok()).flatten() {
        let (Some(t), Some(a), Some(d), Some(l)) = (r["trackName"].as_str(), r["artistName"].as_str(), r["duration"].as_f64(), r["syncedLyrics"].as_str()) else { continue };
        if r["id"].as_i64().is_some_and(|id| !ids.insert(id)) {
            continue;
        }
        let (off, theirs, v) = ((d - length).abs(), flat(t), versions(t));
        // Another version, the remix of somebody else, or another evening.
        let within = |a: &str, b: &str| a.split(' ').all(|w| b.split(' ').any(|o| o == w));
        let other = || !within(&words(t), &among) || v.iter().any(|w| w == "live") && !within(&full, &format!("{} {singers} {}", words(t), words(a)));
        if v != version || !v.is_empty() && other() {
            continue;
        }
        // That both name the singer says nothing about the song.
        let song = |p: &str| ours.len() == 1 || theirs.len() == 1 || p != words(a) && p != words(singer(artist));
        let named = theirs.iter().any(|p| song(p) && ours.iter().any(|o| same(o, p))) && (words(a) == words(artist) || same_singer(a, &format!("{artist} {title}")));
        // The same piece from somebody else's channel: so long a name is no coincidence, down to the second.
        let again = off <= 1.0 && full.split(' ').count() >= 5 && words(t) == full;
        let lines = if off <= APART && (named || again) { read(l) } else { vec![] };
        // One that goes on singing after the end is from a longer recording.
        if lines.iter().rfind(|l| !l.1.is_empty()).is_some_and(|l| l.0 < length) {
            all.push((off, lines));
        }
    }
    // Many write down the times of another recording under this length. What most agree on is right more often than what is nearest.
    let votes = |l: &[Line]| all.iter().filter(|x| alike(l, &x.1)).count();
    all.iter().map(|x| (votes(&x.1), x)).max_by(|a, b| a.0.cmp(&b.0).then(b.1 .0.total_cmp(&a.1 .0))).map(|x| x.1 .1.clone())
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
        let of = |t: &str, a: &str, d| find(std::slice::from_ref(&json), t, a, d).map(|l| l[0].1.clone());
        assert_eq!(of("Harbour Lights", "The Quiet Hours", 200.0).as_deref(), Some("nearest"));
        assert_eq!(of("The Quiet Hours - Harbour Lights (Official Video)", "QuietHoursVEVO", 201.0).as_deref(), Some("nearest"));
        assert_eq!(of("Harbour Lights", "The Quiet Hours", 220.0), None, "another length");
        assert_eq!(of("Harbour", "The Quiet Hours", 200.0), None);
        assert_eq!(find(&["<html>".into()], "a", "b", 1.0), None);
        assert!(find(&[answer(&[("تملي معاك", "عمرو دياب", 200.0, Some("[00:01.00] x"))])], "تملي معاك", "Amr Diab", 200.0).is_some(), "the singer in other letters");
        assert!(find(&[answer(&[("Harbour", "U2", 200.0, Some("[00:01.00] x"))])], "Harbour", "U2", 200.0).is_some(), "a short name");
    }
    #[test]
    fn titles_of_videos_are_understood() {
        let line = Some("[00:01.00] x");
        let is = |theirs: (&str, &str, f64), t, a, d| find(&[answer(&[(theirs.0, theirs.1, theirs.2, line)])], t, a, d).is_some();
        let trio = "Harbour Lights - Trio (One/Two/Three)";
        assert!(is((trio, "somebody", 307.0), trio, "Another Channel", 307.1));
        assert!(!is((trio, "somebody", 305.0), trio, "Another Channel", 307.1), "another cut of it");
        assert!(!is(("Harbour Lights", "somebody", 307.0), "Harbour Lights", "Another Channel", 307.0), "too common a name");
        assert!(is(("نسم علينا الهوى", "فيروز", 229.0), "Fairuz - Nassam Alayna El Hawa (Lyric Video) | فيروز - نسّم علينا الهوى", "UMMENAVEVO", 229.0));
        assert!(is(("アイドル", "YOASOBI", 226.0), "YOASOBI「アイドル」 Official Music Video", "YOASOBI", 226.0));
        assert!(!is(("The Quiet Hours - Other", "The Quiet Hours", 200.0), "The Quiet Hours - Harbour", "The Quiet Hours", 200.0), "only the singer is the same");
        assert_eq!(parts("A Song - B | Official Music Video - HD Version | C MV"), [vec!["A Song", "B"], vec!["C"]]);
        assert_eq!(parts("Madonna - Music"), [["Madonna", "Music"]]);
    }
    #[test]
    fn the_version_that_plays_is_found() {
        let at = |t: f64| Some(format!("[00:{t:05.2}] One line\n[00:{:05.2}] Two lines\n[00:{:05.2}] Three lines", t + 5.0, t + 9.0));
        let (remix, live, first) = (at(1.0), at(20.0), at(9.0));
        let of = |all: &[(&str, f64, &Option<String>)], t: &str| {
            find(&[answer(&all.iter().map(|a| (a.0, "The Quiet Hours", a.1, a.2.as_deref())).collect::<Vec<_>>())], t, "Some Channel", 207.8).map(|l| l[0].0)
        };
        let all = [("Lights (Live Off The Floor)", 208.0, &live), ("Lights", 207.0, &first), ("Lights (Harbour Remix)", 207.0, &remix), ("Lights (Other Remix)", 207.8, &first)];
        let title = |v: &str| format!("The Quiet Hours - Lights{v}");
        assert_eq!(of(&all, &title(" (Harbour Remix)")), Some(1.0));
        assert_eq!(of(&all, &title("")), Some(9.0));
        assert_eq!(of(&all, &title(" (Live in Oslo)")), None, "another evening");
        assert!(questions(&title(" (Harbour Remix)"), "Some Channel")[0].ends_with("harbour%20remix"));
        // One is nearer, but the others agree.
        assert_eq!(of(&[("Lights", 207.8, &live), ("Lights", 207.0, &first), ("Lights", 209.0, &first)], &title("")), Some(9.0));
        assert_eq!(find(&[answer(&[("Lights", "The Quiet Hours", 12.0, first.as_deref())])], "Lights", "The Quiet Hours", 12.0), None, "it goes on after the end");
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

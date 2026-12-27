//! Files that are still on their way, from how the folder of the downloads changes. No browser tells
//! how large a file will be before all of it is there, so only what has arrived is known.

/// One that is growing.
#[derive(Clone, Debug, PartialEq)]
pub struct Down {
    /// Empty as long as the browser has not given it one.
    pub name: String,
    pub got: u64,
    /// Bytes a second.
    pub speed: f64,
}

/// How long one that stands still is counted as coming.
const PATIENCE: i64 = 8000;

struct Seen {
    file: String,
    down: Down,
    /// When it was first seen, and when it last grew.
    at: i64,
    grew: Option<i64>,
}

#[derive(Default)]
pub struct Folder {
    seen: Vec<Seen>,
    whole: Option<Vec<String>>,
}

/// The name it will have. `None` for a file that is complete.
fn coming(file: &str) -> Option<&str> {
    let name = [".crdownload", ".part", ".partial", ".opdownload"].iter().find_map(|e| file.strip_suffix(e))?;
    let number = name.rsplit_once(' ').is_some_and(|(_, n)| n.bytes().all(|b| b.is_ascii_digit()));
    // Browsers wait with the name until it is known to be safe: "Unconfirmed 786018.crdownload".
    Some(if number && file.ends_with(".crdownload") && !name.contains('.') { "" } else { name })
}

impl Folder {
    /// The files in it now, with their sizes. Returns what is on its way, and the names of those that have just arrived.
    pub fn look(&mut self, now: i64, files: &[(String, u64)]) -> (Vec<Down>, Vec<String>) {
        let whole: Vec<String> = files.iter().filter(|f| coming(&f.0).is_none()).map(|f| f.0.clone()).collect();
        let was = self.whole.replace(whole.clone());
        let before = std::mem::take(&mut self.seen);
        let mut old: Vec<Seen> = vec![];
        for s in before {
            if let Some((_, size)) = files.iter().find(|f| f.0 == s.file) {
                let step = size.saturating_sub(s.down.got);
                let rate = step as f64 / ((now - s.at.max(s.grew.unwrap_or(0))).max(1) as f64 / 1000.0);
                let speed = match s.grew {
                    _ if step == 0 => s.down.speed,
                    // The speed of a single second jumps too much to be read.
                    Some(_) => s.down.speed * 0.6 + rate * 0.4,
                    None => rate,
                };
                old.push(Seen { grew: if step > 0 { Some(now) } else { s.grew }, down: Down { got: *size, speed, ..s.down }, ..s });
            } else if s.grew.is_some() {
                self.seen.push(s);
            }
        }
        // What is gone from there has arrived under its own name, or was given up.
        let gone = std::mem::take(&mut self.seen);
        let mut done: Vec<String> = vec![];
        for s in &gone {
            // By its own name first, and no file for two of them.
            let fits = |f: &&(String, u64)| f.1 >= s.down.got && coming(&f.0).is_none() && !done.contains(&f.0);
            let own = files.iter().filter(fits).find(|f| f.0 == s.down.name);
            let new = || files.iter().filter(fits).find(|f| was.as_ref().is_some_and(|w| !w.contains(&f.0)) && !gone.iter().any(|g| g.down.name == f.0));
            if let Some(f) = own.or_else(new) {
                done.push(f.0.clone());
            }
        }
        for (file, size) in files {
            if let Some(name) = coming(file).filter(|_| !old.iter().any(|s| s.file == *file)) {
                old.push(Seen { file: file.clone(), down: Down { name: name.into(), got: *size, speed: 0.0 }, at: now, grew: None });
            }
        }
        self.seen = old;
        (self.seen.iter().filter(|s| s.grew.is_some_and(|t| now - t < PATIENCE)).map(|s| s.down.clone()).collect(), done)
    }
    /// Whether to look again soon. Without that only a change in the folder is a reason to.
    pub fn busy(&self, now: i64) -> bool {
        self.seen.iter().any(|s| now - s.grew.unwrap_or(s.at) < PATIENCE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn files(f: &[(&str, u64)]) -> Vec<(String, u64)> {
        f.iter().map(|(n, s)| (n.to_string(), *s)).collect()
    }
    #[test]
    fn a_file_comes_and_arrives() {
        let mut f = Folder::default();
        let old = ("old.zip", 5);
        assert_eq!(f.look(0, &files(&[old, ("left over.zip.crdownload", 900)])), (vec![], vec![]));
        assert!(f.busy(100) && !f.busy(PATIENCE), "one that was given up long ago does not keep it awake");
        f.look(10_000, &files(&[old, ("left over.zip.crdownload", 900), ("film.mp4.crdownload", 1000)]));
        let (now, done) = f.look(11_000, &files(&[old, ("left over.zip.crdownload", 900), ("film.mp4.crdownload", 3000)]));
        assert_eq!((now, done), (vec![Down { name: "film.mp4".into(), got: 3000, speed: 2000.0 }], vec![]));
        let (now, done) = f.look(12_000, &files(&[old, ("left over.zip.crdownload", 900), ("film.mp4", 4000)]));
        assert_eq!((now, done), (vec![], vec!["film.mp4".to_string()]));
        assert!(!f.busy(12_000));
    }
    #[test]
    fn a_name_that_comes_late() {
        let mut f = Folder::default();
        f.look(0, &files(&[("a.txt", 9000), ("Unconfirmed 786018.crdownload", 10)]));
        assert_eq!(f.look(1000, &files(&[("a.txt", 9000), ("Unconfirmed 786018.crdownload", 50)])).0[0].name, "");
        assert_eq!(f.look(2000, &files(&[("a.txt", 9000), ("b.zip", 60)])).1, ["b.zip"]);
        // Firefox lays an empty file next to it. And one that is given up has not arrived.
        f.look(3000, &files(&[("c.iso", 0), ("c.iso.part", 10)]));
        f.look(4000, &files(&[("c.iso", 0), ("c.iso.part", 30)]));
        assert_eq!(f.look(5000, &files(&[("c.iso", 40)])).1, ["c.iso"]);
        f.look(6000, &files(&[("d.iso.part", 10)]));
        f.look(7000, &files(&[("d.iso.part", 30)]));
        assert_eq!(f.look(8000, &files(&[])).1, Vec::<String>::new());
    }
    #[test]
    fn two_that_arrive_together() {
        for names in [["a.zip.crdownload", "b.zip.crdownload"], ["Unconfirmed 1.crdownload", "Unconfirmed 2.crdownload"], ["Unconfirmed 1.crdownload", "a.zip.crdownload"]] {
            let mut f = Folder::default();
            f.look(0, &files(&names.map(|n| (n, 10))));
            f.look(1000, &files(&names.map(|n| (n, 20))));
            let mut done = f.look(2000, &files(&[("a.zip", 30), ("b.zip", 30)])).1;
            done.sort();
            assert_eq!(done, ["a.zip", "b.zip"], "{names:?}");
        }
    }
    #[test]
    fn standing_still() {
        let mut f = Folder::default();
        f.look(0, &files(&[("a.part", 1)]));
        assert_eq!(f.look(1000, &files(&[("a.part", 2)])).0.len(), 1);
        assert_eq!(f.look(1000 + PATIENCE, &files(&[("a.part", 2)])).0.len(), 0);
        assert!(!f.busy(1000 + PATIENCE));
        assert_eq!(f.look(60_000, &files(&[("a.part", 3)])).0.len(), 1, "it goes on");
    }
}

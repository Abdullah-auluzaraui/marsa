//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::util::data_dir;
use smooth_platform::{apps, image};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Error, Result};
use std::os::windows::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

/// Pixels of an app icon; depends on how fine the screens are.
pub static SIZE: AtomicI32 = AtomicI32::new(64);

/// Pictures that came with notifications.
pub const FACE: &str = "face:";

/// Pictures to look at closely: only a few of them are kept.
pub const BIG: &str = "big:";

/// Slow; runs on a worker thread.
pub fn load(key: &str) -> Option<Pixels> {
    if let Some(p) = key.strip_prefix("preview:") {
        return apps::preview(p, 256);
    }
    if let Some(p) = key.strip_prefix(BIG) {
        return image::load(p, crate::jobs::BIG).ok().or_else(|| apps::preview(p, 256));
    }
    if let Some(p) = key.strip_prefix("wall:") {
        return image::load(p, 280).ok();
    }
    if let Some(p) = key.strip_prefix(FACE) {
        return image::load(p, 128).ok();
    }
    if key.starts_with("tray:") || key.is_empty() {
        return None;
    }
    let ext = std::path::Path::new(key).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    // An icon chosen by the user.
    if key.contains(":\\") && ["png", "jpg", "jpeg", "ico", "webp", "bmp"].contains(&ext.as_str()) {
        return image::load(key, 96).ok();
    }
    SHELF.load(key)
}
fn fresh(key: &str) -> Option<Pixels> {
    apps::icon(key, SIZE.load(Relaxed)).or_else(|| apps::sender_icon(key))
}

/// The icons of all apps in one file, as they are painted. Asking Windows takes 25 ms for each, and far
/// longer right after signing in; from here it takes none. The first line says what is in it, the rest is pixels.
struct Book {
    file: File,
    px: i32,
    /// Where each picture is, and its width and height.
    at: HashMap<String, (u64, u32, u32)>,
}
type Index = (i32, Vec<(String, u32, u32)>);
impl Book {
    fn open(path: &Path) -> Result<Book> {
        let mut r = BufReader::new(File::open(path)?);
        let mut line = String::new();
        let mut pos = r.read_line(&mut line)? as u64;
        let (px, list): Index = serde_json::from_str(&line)?;
        let mut at = HashMap::new();
        for (k, w, h) in list {
            at.insert(k, (pos, w, h));
            pos += w as u64 * h as u64 * 4;
        }
        let file = r.into_inner();
        if file.metadata()?.len() != pos {
            return Err(Error::other("not whole"));
        }
        Ok(Book { file, px, at })
    }
    fn get(&self, key: &str) -> Option<Pixels> {
        let (pos, w, h) = *self.at.get(key)?;
        let mut bgra = vec![0; w as usize * h as usize * 4];
        (self.file.seek_read(&mut bgra, pos).ok()? == bgra.len()).then_some(Pixels { w, h, bgra })
    }
}
fn write(path: &Path, px: i32, icons: &[(String, Pixels)]) -> Result<()> {
    let index: Index = (px, icons.iter().map(|(k, p)| (k.clone(), p.w, p.h)).collect());
    let mut out = serde_json::to_vec(&index)?;
    out.push(b'\n');
    icons.iter().for_each(|(_, p)| out.extend(&p.bgra));
    smooth_core::store::write_atomic(path, &out)
}

/// What tells whether a file is still the same: when it was written, and how long it is.
type Stamp = (SystemTime, u64);
fn stamp(f: &Path) -> Option<Stamp> {
    let m = f.metadata().ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// The icons there are, and the files they were taken from.
struct Shelf {
    path: PathBuf,
    book: Mutex<Option<Book>>,
    /// Which file each icon is in, and what that was like when it was read.
    from: Mutex<HashMap<String, (PathBuf, Stamp)>>,
    /// One at a time goes through them.
    turn: Mutex<()>,
}
static SHELF: LazyLock<Shelf> = LazyLock::new(|| Shelf::new(data_dir().join("icons.bin")));
impl Shelf {
    fn new(path: PathBuf) -> Shelf {
        Shelf { path, book: Default::default(), from: Default::default(), turn: Default::default() }
    }
    fn open(&self) {
        *self.book.lock().unwrap() = Book::open(&self.path).ok();
    }
    fn kept(&self, key: &str) -> Option<Pixels> {
        self.book.lock().unwrap().as_ref().filter(|b| b.px == SIZE.load(Relaxed))?.get(key)
    }
    fn load(&self, key: &str) -> Option<Pixels> {
        self.kept(key).or_else(|| self.read(key))
    }
    /// Ask Windows, and remember the file.
    fn read(&self, key: &str) -> Option<Pixels> {
        // Looked at first: if it is written to in the meantime, it counts as changed the next time.
        let from = apps::icon_file(key).and_then(|f| stamp(&f).map(|s| (f, s)));
        let p = fresh(key)?;
        if let Some(f) = from {
            self.from.lock().unwrap().insert(key.into(), f);
        }
        Some(p)
    }
    /// Whether an icon that was read is in a file that is no longer the same. Takes no longer than looking at that file.
    fn stale(&self, key: &str) -> bool {
        let Some((f, was)) = self.from.lock().unwrap().get(key).cloned() else { return false };
        stamp(&f) != Some(was)
    }
    fn renew(&self, keys: Vec<String>, changed: impl Fn(String, Pixels)) {
        let _turn = self.turn.lock().unwrap();
        let px = SIZE.load(Relaxed);
        let mut same = true;
        let mut icons = vec![];
        for k in keys {
            let Some(p) = self.read(&k) else { continue };
            let old = self.kept(&k);
            if old.as_ref() != Some(&p) {
                same = false;
                if old.is_some() {
                    changed(k.clone(), p.clone());
                }
            }
            icons.push((k, p));
        }
        if same && self.book.lock().unwrap().as_ref().is_some_and(|b| b.at.len() == icons.len()) {
            return;
        }
        self.keep(px, &icons);
    }
    fn check(&self, keys: Vec<String>, changed: impl Fn(String, Pixels)) {
        let _turn = self.turn.lock().unwrap();
        let px = SIZE.load(Relaxed);
        let mut new = HashMap::new();
        for k in keys.into_iter().filter(|k| self.stale(k)) {
            // In the middle of an update there may be no program, and Windows has only a blank page to offer.
            // It stays as it is until there is one again.
            if apps::icon_file(&k).is_none() {
                continue;
            }
            let Some(p) = self.read(&k) else { continue };
            let old = self.kept(&k);
            if old.as_ref() == Some(&p) {
                continue;
            }
            changed(k.clone(), p.clone());
            if old.is_some() {
                new.insert(k, p);
            }
        }
        if new.is_empty() {
            return;
        }
        let icons: Vec<(String, Pixels)> = {
            let book = self.book.lock().unwrap();
            let Some(b) = book.as_ref().filter(|b| b.px == px) else { return };
            b.at.keys().filter_map(|k| Some((k.clone(), new.remove(k).or_else(|| b.get(k))?))).collect()
        };
        self.keep(px, &icons);
    }
    /// Put them into the file for the next start.
    fn keep(&self, px: i32, icons: &[(String, Pixels)]) {
        // Written next to it, since whoever wants an icon meanwhile should not have to wait for the disk.
        let new = self.path.with_extension("new");
        let written = write(&new, px, icons).is_ok();
        let mut book = self.book.lock().unwrap();
        if !written || px != SIZE.load(Relaxed) {
            let _ = std::fs::remove_file(new);
            return;
        }
        // An open file cannot be replaced.
        *book = None;
        let _ = std::fs::rename(&new, &self.path);
        *book = Book::open(&self.path).ok();
    }
}

pub fn open() {
    SHELF.open();
}
/// Read them all again and keep them for the next start. Tells about those that look different now.
pub fn renew(keys: Vec<String>, changed: impl Fn(String, Pixels)) {
    SHELF.renew(keys, changed);
}
/// Read those again whose file has changed since, as an update does it in the same place. Quick if there are none.
pub fn check(keys: Vec<String>, changed: impl Fn(String, Pixels)) {
    SHELF.check(keys, changed);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_kept_comes_back() {
        let f = std::env::temp_dir().join(format!("smooth-icons-{}.bin", std::process::id()));
        let one = |w: u32, c: u8| Pixels { w, h: 2, bgra: vec![c; w as usize * 8] };
        write(&f, 64, &[("a\nb".into(), one(3, 1)), ("مرسى".into(), one(5, 2))]).unwrap();
        let b = Book::open(&f).unwrap();
        assert!(b.px == 64 && b.get("a\nb") == Some(one(3, 1)) && b.get("مرسى") == Some(one(5, 2)) && b.get("c").is_none());
        drop(b);
        // Cut short, or something else altogether.
        let whole = std::fs::read(&f).unwrap();
        for bad in [&whole[..whole.len() - 1], b"oops", b""] {
            std::fs::write(&f, bad).unwrap();
            assert!(Book::open(&f).is_err());
        }
        std::fs::remove_file(f).unwrap();
    }
    #[test]
    fn a_program_updated_in_place_gets_its_new_icon() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED);
        }
        let dir = std::env::temp_dir().join(format!("smooth-shelf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Not copies of programs of Windows: Defender may keep those from being opened, as a virus does the same.
        let paint = |to: &Path, c: u8| {
            let png = dir.join("icon.png");
            image::save_png(&png, &Pixels { w: 64, h: 64, bgra: [c, c, c, 255].repeat(64 * 64) }).unwrap();
            let png = std::fs::read(png).unwrap();
            // One picture of 64×64 in 32 bits, right behind these 22 bytes.
            let mut ico = vec![0, 0, 1, 0, 1, 0, 64, 64, 0, 0, 1, 0, 32, 0];
            ico.extend((png.len() as u32).to_le_bytes());
            ico.extend(22u32.to_le_bytes());
            ico.extend(png);
            std::fs::write(to, ico).unwrap();
        };
        let (one, two) = (dir.join("one.ico"), dir.join("two.ico"));
        paint(&one, 60);
        paint(&two, 60);
        let keys = || vec![one.to_string_lossy().into_owned(), two.to_string_lossy().into_owned()];
        let (k1, k2) = (keys()[0].clone(), keys()[1].clone());

        let shelf = Shelf::new(dir.join("icons.bin"));
        let told = Mutex::new(vec![]);
        let check = || {
            shelf.check(keys(), |k, p| told.lock().unwrap().push((k, p)));
            std::mem::take(&mut *told.lock().unwrap())
        };
        shelf.renew(keys(), |_, _| panic!("there was nothing before"));
        let old = shelf.load(&k1).unwrap();
        assert!(check().is_empty());

        // Halfway through an update: what was there stays.
        std::fs::remove_file(&one).unwrap();
        assert!(check().is_empty() && shelf.load(&k1) == Some(old.clone()));

        // The new version is there, under the same name. Only that one is told about.
        paint(&one, 200);
        let new = apps::icon(&k1, SIZE.load(Relaxed)).unwrap();
        assert!(new != old);
        assert!(check() == [(k1.clone(), new.clone())]);
        assert!(check().is_empty());

        // The next start begins with it too, and the other one is still there.
        let next = Shelf::new(dir.join("icons.bin"));
        next.open();
        assert!(next.kept(&k1) == Some(new) && next.kept(&k2) == Some(old));
        drop((shelf, next));
        std::fs::remove_dir_all(dir).unwrap();
    }
}

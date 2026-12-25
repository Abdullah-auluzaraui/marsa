//! Where pictures come from. A key is an app id, a path, or one of these prefixes.
use smooth_platform::image::Pixels;
use smooth_platform::util::data_dir;
use smooth_platform::{apps, image};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, Error, Result};
use std::os::windows::fs::FileExt;
use std::path::Path;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
use std::sync::Mutex;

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
    kept(key).or_else(|| fresh(key))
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

static BOOK: Mutex<Option<Book>> = Mutex::new(None);
fn path() -> std::path::PathBuf {
    data_dir().join("icons.bin")
}
pub fn open() {
    *BOOK.lock().unwrap() = Book::open(&path()).ok();
}
fn kept(key: &str) -> Option<Pixels> {
    BOOK.lock().unwrap().as_ref().filter(|b| b.px == SIZE.load(Relaxed))?.get(key)
}
/// Read them all again and keep them for the next start. Tells about those that look different now.
pub fn renew(keys: Vec<String>, changed: impl Fn(String, Pixels)) {
    let px = SIZE.load(Relaxed);
    let mut same = true;
    let mut icons = vec![];
    for k in keys {
        let Some(p) = fresh(&k) else { continue };
        let old = kept(&k);
        if old.as_ref() != Some(&p) {
            same = false;
            if old.is_some() {
                changed(k.clone(), p.clone());
            }
        }
        icons.push((k, p));
    }
    let mut book = BOOK.lock().unwrap();
    if px != SIZE.load(Relaxed) || same && book.as_ref().is_some_and(|b| b.at.len() == icons.len()) {
        return;
    }
    // An open file cannot be replaced.
    *book = None;
    let _ = write(&path(), px, &icons);
    *book = Book::open(&path()).ok();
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
}

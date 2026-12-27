//! Watches the folder of the downloads. Asleep until something changes in it, and looks once a second only while a file grows.
use crate::util::take;
use crate::Post;
use smooth_core::downs::{Down, Folder};
use std::path::{Path, PathBuf};
use std::sync::Weak;
use std::time::Instant;
use windows::core::HSTRING;
use windows::Win32::Foundation::WAIT_FAILED;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
use windows::Win32::UI::Shell::*;

// shortcut: only the folder Windows has for downloads, until somebody saves elsewhere and misses this.
pub fn folder() -> Option<PathBuf> {
    unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) }.ok().map(|p| PathBuf::from(take(p)))
}
fn files(dir: &Path) -> Vec<(String, u64)> {
    let all = std::fs::read_dir(dir).into_iter().flatten().flatten();
    // The size in the folder lags behind; the file itself has the real one.
    all.filter_map(|e| Some((e.file_name().to_string_lossy().into_owned(), std::fs::metadata(e.path()).ok().filter(|m| m.is_file())?.len()))).collect()
}

/// Reports what is on its way whenever that changes, and what has arrived. Ends when nobody holds `wanted` any more.
pub fn watch(dir: PathBuf, wanted: Weak<()>, post: Post<(Vec<Down>, Vec<String>)>) {
    crate::util::thread("downloads", move || unsafe {
        let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE;
        let Ok(h) = FindFirstChangeNotificationW(&HSTRING::from(dir.as_path()), false, what) else { return };
        let (mut f, start, mut told) = (Folder::default(), Instant::now(), vec![]);
        while wanted.strong_count() > 0 {
            let now = start.elapsed().as_millis() as i64;
            let (downs, done) = f.look(now, &files(&dir));
            if downs != told || !done.is_empty() {
                told = downs.clone();
                post((downs, done));
            }
            if f.busy(now) {
                std::thread::sleep(std::time::Duration::from_secs(1));
            } else if WaitForSingleObject(h, INFINITE) == WAIT_FAILED {
                break;
            }
            if FindNextChangeNotification(h).is_err() {
                break;
            }
        }
        let _ = FindCloseChangeNotification(h);
    });
}

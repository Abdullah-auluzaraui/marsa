//! Installed apps, their icons, and what is pinned to the Windows taskbar.
use crate::image::{self, Pixels};
use crate::util::{reg_bytes, reg_keys, reg_text, reg_u32, take};
use crate::Post;
use serde::{Deserialize, Serialize};
use smooth_core::removal::{self, Entries, Entry, Remove};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::DeleteObject;
use windows::Win32::Storage::EnhancedStorage::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::Storage::Packaging::Appx::{GetStagedPackageOrigin, PackageOrigin, PackageOrigin_Inbox};
use windows::Win32::System::Com::*;
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::{HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::System::Threading::{WaitForMultipleObjects, INFINITE};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, HICON};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct App {
    /// The name Windows knows it by, valid under `shell:AppsFolder`; a `steam:` link for games.
    pub id: String,
    pub name: String,
    /// The program behind the shortcut, if there is one.
    pub target: String,
    /// The folder of a package or a game.
    pub place: String,
    pub remove: Remove,
}

fn prop(i: &IShellItem2, k: &PROPERTYKEY) -> String {
    unsafe { i.GetString(k).map(take).unwrap_or_default() }
}

/// Known to Windows by these names, but not to the bindings.
const fn package(pid: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid }
}
const PACKAGE_PLACE: PROPERTYKEY = package(15);
const PACKAGE_NAME: PROPERTYKEY = package(21);

/// Shortcuts that hand something to a common program, such as a prepared command prompt, must
/// not claim every window of that program. The flag says whether the shortcut has arguments.
fn own_targets(v: Vec<(App, bool)>) -> Vec<App> {
    let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase();
    let plain: std::collections::HashSet<String> = v.iter().filter(|a| !a.1).map(|a| a.0.target.to_lowercase()).collect();
    v.into_iter()
        .map(|(mut a, args)| {
            let t = a.target.to_lowercase();
            if args && (t.starts_with(&windows) || plain.contains(&t)) {
                a.target.clear();
            }
            a
        })
        .collect()
}

/// Everything in the Start menu's app list.
pub fn installed() -> Vec<App> {
    let read = || -> Result<Vec<(App, bool)>> {
        unsafe {
            let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
            let list: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let mut out = vec![];
            loop {
                let mut one = [None];
                let mut n = 0;
                if list.Next(&mut one, Some(&mut n)).is_err() || n == 0 {
                    break;
                }
                let Some(i) = one[0].take() else { break };
                let Ok(id) = i.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) else { continue };
                let Ok(name) = i.GetDisplayName(SIGDN_NORMALDISPLAY) else { continue };
                let i = i.cast::<IShellItem2>().ok();
                let get = |k| i.as_ref().map(|i| prop(i, k)).unwrap_or_default();
                let mut a = App { id: take(id), name: take(name), target: get(&PKEY_Link_TargetParsingPath), ..Default::default() };
                if a.id.contains('!') {
                    a.place = get(&PACKAGE_PLACE);
                    a.remove = removable(get(&PACKAGE_NAME));
                }
                out.push((a, !get(&PKEY_Link_Arguments).is_empty()));
            }
            Ok(out)
        }
    };
    let mut v = own_targets(read().unwrap_or_default());
    // Manuals and web links next to programs only get in the way.
    v.retain(|a| {
        let t = a.target.to_lowercase();
        !(t.starts_with("http") || a.id.starts_with("http") || [".url", ".chm", ".txt", ".pdf", ".html", ".htm", ".rtf"].iter().any(|e| t.ends_with(e)))
    });
    let entries = Entries::new(entries());
    let windows = std::env::var("SystemRoot").unwrap_or_default().to_lowercase() + "\\";
    for a in v.iter_mut().filter(|a| !a.id.contains('!')) {
        // What only starts a part of Windows can still have been installed.
        let own = a.target.get(1..3) == Some(":\\") && !a.target.to_lowercase().starts_with(&windows);
        a.remove = match (a.id.strip_prefix(STEAM), entries.find(&a.name, if own { &a.target } else { "" })) {
            (Some(n), _) => Remove::Steam(n.into()),
            (_, Some(e)) => Remove::Entry(e.clone()),
            _ if own => Remove::List,
            _ => Remove::No,
        };
    }
    v
}
fn removable(full: String) -> Remove {
    // Windows says no to these, although they come from the Store.
    let needed = ["Microsoft.SecHealthUI_", "Microsoft.DesktopAppInstaller_"].iter().any(|n| full.starts_with(n));
    let mut from = PackageOrigin::default();
    let known = !full.is_empty() && unsafe { GetStagedPackageOrigin(&HSTRING::from(&full), &mut from) }.is_ok();
    if known && !needed && from != PackageOrigin_Inbox {
        Remove::Package(full)
    } else {
        Remove::No
    }
}

const LISTS: [(HKEY, &str); 3] = [
    (HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"),
    (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"),
];
/// What "Installed apps" in the settings of Windows lists, except packages.
fn entries() -> Vec<Entry> {
    let mut out = vec![];
    for (n, (root, list)) in LISTS.into_iter().enumerate() {
        for k in reg_keys(root, list) {
            let at = format!("{list}\\{k}");
            let text = |v| reg_text(root, &at, v).unwrap_or_default();
            let on = |v| reg_u32(root, &at, v) == Some(1);
            let name = text("DisplayName");
            if name.is_empty() || on("SystemComponent") || on("NoRemove") || !text("ParentKeyName").is_empty() {
                continue;
            }
            let mut command = removal::msi(&text("UninstallString"));
            if command.is_empty() && on("WindowsInstaller") {
                command = format!("MsiExec.exe /X{k}");
            }
            if !command.is_empty() {
                out.push(Entry { key: format!("{n}{k}"), name, place: text("InstallLocation"), icon: text("DisplayIcon"), command });
            }
        }
    }
    out
}
/// Whether an entry is still in the list.
pub fn listed(e: &Entry) -> bool {
    let list = e.key.get(..1).and_then(|n| LISTS.get(n.parse::<usize>().ok()?));
    list.is_some_and(|(root, list)| reg_text(*root, &format!("{list}\\{}", &e.key[1..]), "DisplayName").is_some())
}

/// Start whatever removes an app. `Ok(false)`: somebody has thought better of it.
/// A package is gone when this returns; everything else asks its own questions and takes its time.
pub fn uninstall(r: &Remove) -> std::result::Result<bool, String> {
    let (program, args) = match r {
        Remove::No | Remove::List => return Ok(false),
        Remove::Package(full) => {
            use windows::Management::Deployment::PackageManager;
            let gone = PackageManager::new().and_then(|m| m.RemovePackageAsync(&HSTRING::from(full))).and_then(|o| o.join());
            let error = gone.and_then(|d| Ok((d.ExtendedErrorCode()?, d.ErrorText()?))).map_err(|e| e.message())?;
            return if error.0.is_ok() { Ok(true) } else { Err(Error::from(error.0).message()) };
        }
        Remove::Steam(n) => (format!("steam://uninstall/{n}"), String::new()),
        Remove::Entry(e) => removal::split(&e.command, |p| Path::new(p).is_file()),
    };
    if crate::util::run(&program, &args, false) {
        return Ok(true);
    }
    let e = Error::from_thread();
    if e.code() == ERROR_CANCELLED.to_hresult() {
        Ok(false)
    } else {
        Err(e.message())
    }
}

const STEAM: &str = "steam://rungameid/";
/// Installed Steam games.
pub fn steam() -> Vec<App> {
    use smooth_core::feeds::vdf;
    let Some(root) = reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath") else { return vec![] };
    let mut libs = vec![PathBuf::from(&root)];
    if let Ok(t) = std::fs::read_to_string(PathBuf::from(&root).join("steamapps/libraryfolders.vdf")) {
        libs.extend(vdf(&t, "path").into_iter().map(|p| PathBuf::from(p.replace("\\\\", "\\"))));
    }
    let mut out: Vec<App> = vec![];
    for l in libs {
        for f in std::fs::read_dir(l.join("steamapps")).into_iter().flatten().flatten() {
            let n = f.file_name().to_string_lossy().into_owned();
            if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) {
                continue;
            }
            let Ok(t) = std::fs::read_to_string(f.path()) else { continue };
            if let (Some(id), Some(name)) = (vdf(&t, "appid").first(), vdf(&t, "name").first()) {
                let place = vdf(&t, "installdir").first().map(|d| l.join("steamapps/common").join(d).to_string_lossy().replace('/', "\\")).unwrap_or_default();
                let remove = Remove::Steam(id.to_string());
                let id = format!("{STEAM}{id}");
                if !name.starts_with("Steamworks") && !out.iter().any(|a| a.id == id) {
                    out.push(App { id, name: name.to_string(), place, remove, ..Default::default() });
                }
            }
        }
    }
    out
}

fn item(id: &str) -> Result<IShellItem> {
    unsafe {
        let direct = id.contains(":\\") || id.starts_with("\\\\") || id.starts_with("::");
        let p = if direct { id.to_string() } else { format!("shell:AppsFolder\\{id}") };
        SHCreateItemFromParsingName(&HSTRING::from(p), None)
    }
}

/// The program behind a shortcut, and the arguments it is started with.
fn behind(id: &str) -> (String, String) {
    let Some(i) = item(id).ok().and_then(|i| i.cast::<IShellItem2>().ok()) else { return Default::default() };
    // Windows fills in `%windir%` and the like for a shortcut, but not for a program.
    let mut args = vec![0u16; 32_768];
    unsafe { ExpandEnvironmentStringsW(&HSTRING::from(prop(&i, &PKEY_Link_Arguments)), Some(&mut args)) };
    (prop(&i, &PKEY_Link_TargetParsingPath), crate::util::text(&args))
}

/// The icon of an app id or of any file. `px` is the wanted size in pixels.
pub fn icon(id: &str, px: i32) -> Option<Pixels> {
    if let Some(app) = id.strip_prefix(STEAM) {
        return steam_icon(app, px);
    }
    unsafe {
        let it = item(id).ok()?;
        if let Some(p) = drawn(&it, px) {
            return Some(image::trim(p));
        }
        let f: IShellItemImageFactory = it.cast().ok()?;
        let b = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_ICONONLY).ok()?;
        let p = image::from_hbitmap(b);
        let _ = DeleteObject(b.into());
        p.map(image::trim)
    }
}
/// The icon straight from the file it is in. The usual way leaves every icon it has touched in a
/// list of the shell's, at 256×256 and for as long as the process lives: 48 MB for all apps here.
fn drawn(it: &IShellItem, px: i32) -> Option<Pixels> {
    unsafe {
        let x: IExtractIconW = it.BindToHandler(None, &BHID_SFUIObject).ok()?;
        let (mut path, mut index, mut flags) = ([0u16; 1024], 0, 0);
        x.GetIconLocation(GIL_FORSHELL, &mut path, &mut index, &mut flags).ok()?;
        let mut h = HICON::default();
        if flags & GIL_NOTFILENAME == 0 {
            SHDefExtractIconW(PCWSTR(path.as_ptr()), index, 0, Some(&mut h), None, px as u32).ok().ok()?;
        } else {
            x.Extract(PCWSTR(path.as_ptr()), index as u32, Some(&mut h), None, px as u32).ok()?;
        }
        let p = image::from_hicon(h);
        let _ = DestroyIcon(h);
        p
    }
}
/// The file an icon is in: the program itself, a library, a picture. When it changes, so may the icon.
pub fn icon_file(id: &str) -> Option<PathBuf> {
    if let Some(app) = id.strip_prefix(STEAM) {
        return steam_file(app);
    }
    // Do not wake a sleeping network share just to see how old a file is.
    let local = |p: &PathBuf| !p.as_os_str().to_string_lossy().starts_with("\\\\") && p.is_file();
    let it = item(id).ok()?;
    let told = || unsafe {
        let x: IExtractIconW = it.BindToHandler(None, &BHID_SFUIObject).ok()?;
        let (mut path, mut index, mut flags) = ([0u16; 1024], 0, 0);
        x.GetIconLocation(GIL_FORSHELL, &mut path, &mut index, &mut flags).ok()?;
        let mut full = [0u16; 1024];
        ExpandEnvironmentStringsW(PCWSTR(path.as_ptr()), Some(&mut full));
        let p = crate::util::text(&full);
        // Pictures of packages have their scale behind the name.
        let plain = p.rsplit_once('-').filter(|(_, n)| n.parse::<u32>().is_ok()).map(|(p, _)| PathBuf::from(p));
        Some(PathBuf::from(p)).filter(local).or_else(|| plain.filter(local))
    };
    // For some it is only a number in a list of the shell's; then what the shortcut leads to has to do.
    told().or_else(|| Some(PathBuf::from(prop(&it.cast().ok()?, &PKEY_Link_TargetParsingPath))).filter(local)).or_else(|| Some(PathBuf::from(id)).filter(local))
}
/// Reports when a shortcut in the Start menu comes, goes or changes; sleeps in between.
pub fn watch_links(post: Post<()>) {
    crate::util::thread("shortcuts", move || unsafe {
        let what = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_SIZE;
        let dirs = [FOLDERID_StartMenu, FOLDERID_CommonStartMenu].map(|f| SHGetKnownFolderPath(&f, KF_FLAG_DEFAULT, None).map(take));
        let all: Vec<HANDLE> = dirs.into_iter().flatten().filter_map(|d| FindFirstChangeNotificationW(&HSTRING::from(d), true, what).ok()).collect();
        if all.is_empty() {
            return;
        }
        loop {
            let n = WaitForMultipleObjects(&all, false, INFINITE).0 as usize;
            // Asked for again before telling, so nothing gets lost in between.
            if !all.get(n).is_some_and(|h| FindNextChangeNotification(*h).is_ok()) {
                return;
            }
            post(());
            // An installer writes many of them in a row.
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    });
}
/// A small preview of a file: the picture itself, a page, a video frame, or else its icon.
pub fn preview(path: &str, px: i32) -> Option<Pixels> {
    unsafe {
        let f: IShellItemImageFactory = item(path).ok()?.cast().ok()?;
        let b = f.GetImage(SIZE { cx: px, cy: px }, SIIGBF_RESIZETOFIT).ok()?;
        let p = image::from_hbitmap(b);
        let _ = DeleteObject(b.into());
        p
    }
}
/// Open a picture where it can be drawn on: in the Snipping Tool, or in whatever edits pictures here.
pub fn draw_on(path: &str) -> bool {
    unsafe {
        let snip = || -> Result<u32> {
            let m: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_ALL)?;
            let one: IShellItemArray = SHCreateShellItemArrayFromShellItem(&item(path)?)?;
            m.ActivateForFile(w!("Microsoft.ScreenSketch_8wekyb3d8bbwe!App"), &one, w!("open"))
        };
        snip().is_ok() || crate::util::edit(path)
    }
}
/// What a program that sends notifications calls itself; empty if nobody knows.
pub fn sender_name(id: &str) -> String {
    let key = format!(r"Software\Classes\AppUserModelId\{id}");
    let own = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| reg_text(root, &key, "DisplayName"));
    own.filter(|n| !n.is_empty() && !n.starts_with("ms-resource:") && !n.starts_with('@')).or_else(|| unsafe { item(id).ok()?.GetDisplayName(SIGDN_NORMALDISPLAY).ok().map(take) }).unwrap_or_default()
}
/// The picture a program registered for its notifications, when it is no app Windows knows.
pub fn sender_icon(id: &str) -> Option<Pixels> {
    let key = format!(r"Software\Classes\AppUserModelId\{id}");
    let path = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| reg_text(root, &key, "IconUri"))?;
    image::load(&path, 128).ok()
}
fn steam_file(app: &str) -> Option<PathBuf> {
    let root = PathBuf::from(reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath")?);
    let dir = root.join("appcache/librarycache").join(app);
    // Newer Steam keeps the square icon under a hashed name.
    let hashed = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|f| f.path()).find(|p| p.extension().is_some_and(|e| e == "jpg") && p.file_stem().is_some_and(|s| s.len() == 40));
    let old = root.join(format!("appcache/librarycache/{app}_icon.jpg"));
    Some(hashed.or(old.exists().then_some(old)).unwrap_or_else(|| root.join("steam.exe")))
}
fn steam_icon(app: &str, px: i32) -> Option<Pixels> {
    let f = steam_file(app)?.to_string_lossy().replace('/', "\\");
    if f.ends_with(".exe") {
        icon(&f, px)
    } else {
        image::load(&f, px as u32).ok()
    }
}

pub fn launch(id: &str, admin: bool) -> bool {
    if id.starts_with("steam:") {
        return crate::util::open(id);
    }
    let direct = id.contains(":\\");
    if admin && !direct {
        // Only a real program can be started as administrator.
        let (target, args) = behind(id);
        if !target.is_empty() {
            return crate::util::run(&target, &args, true);
        }
        return crate::util::run(&format!("shell:AppsFolder\\{id}"), "", true);
    }
    crate::util::run(&if direct { id.to_string() } else { format!("shell:AppsFolder\\{id}") }, "", admin)
}

/// What is pinned to the Windows taskbar, in its order: the id, and the program if the shortcut only starts one.
pub fn taskbar_pins() -> Vec<(String, String)> {
    let blob = reg_bytes(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\CurrentVersion\Explorer\Taskband", "Favorites").unwrap_or_default();
    let mut out: Vec<(String, String)> = vec![];
    let mut at = 0;
    // Records of: one byte, a length, an item id list. 0xFF ends them.
    while at + 5 <= blob.len() && blob[at] != 0xFF {
        let n = u32::from_le_bytes(blob[at + 1..at + 5].try_into().unwrap()) as usize;
        let Some(list) = blob.get(at + 5..at + 5 + n) else { break };
        if let Some(p) = pin(list) {
            if !out.iter().any(|o| o.0 == p.0) {
                out.push(p);
            }
        }
        at += 5 + n;
    }
    out
}
fn pin(list: &[u8]) -> Option<(String, String)> {
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    // Check the chain of lengths before letting the shell walk it.
    let mut at = 0;
    loop {
        let n = u16::from_le_bytes(list.get(at..at + 2)?.try_into().ok()?) as usize;
        if n == 0 {
            break;
        }
        if n < 2 {
            return None;
        }
        at += n;
    }
    unsafe {
        let i: IShellItem2 = SHCreateItemFromIDList(list.as_ptr() as *const ITEMIDLIST).ok()?;
        let target = prop(&i, &PKEY_Link_TargetParsingPath);
        let mut id = prop(&i, &PKEY_AppUserModel_ID);
        if id.is_empty() {
            id = target.clone();
        }
        if id.is_empty() {
            id = i.GetDisplayName(SIGDN_FILESYSPATH).ok().map(take)?;
        }
        // With arguments it can be anything that program does, such as a web page in a window of its own.
        let plain = prop(&i, &PKEY_Link_Arguments).is_empty();
        Some((id, if plain { target } else { String::new() }))
    }
}

/// Ids of what is pinned in the Start menu, from its own list: ids of apps and paths of shortcuts.
pub fn start_pins(list: &str, apps: &[App]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in list.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let id = if l.contains(":\\") { link_id(l, apps) } else { apps.iter().find(|a| a.id.eq_ignore_ascii_case(l)).map(|a| a.id.clone()) };
        // Windows also lists apps that are only offered, not installed.
        if let Some(id) = id.filter(|id| !out.contains(id)) {
            out.push(id);
        }
    }
    out
}
fn link_id(lnk: &str, apps: &[App]) -> Option<String> {
    let i: IShellItem2 = unsafe { SHCreateItemFromParsingName(&HSTRING::from(lnk), None).ok()? };
    let (id, target) = (prop(&i, &PKEY_AppUserModel_ID), prop(&i, &PKEY_Link_TargetParsingPath));
    let name = unsafe { i.GetDisplayName(SIGDN_NORMALDISPLAY).map(take).unwrap_or_default() };
    let app = apps.iter().find(|a| a.id == id).or_else(|| apps.iter().find(|a| a.name == name && (a.target.is_empty() || a.target.eq_ignore_ascii_case(&target))));
    // The shortcut itself still starts the right thing, arguments included.
    Some(app.map_or(lnk.into(), |a| a.id.clone()))
}

/// Recently used documents, newest first: name and full path.
pub fn recent(max: usize) -> Vec<(String, String)> {
    let Some(dir) = std::env::var_os("APPDATA") else { return vec![] };
    let dir = PathBuf::from(dir).join(r"Microsoft\Windows\Recent");
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|f| f.path().extension().is_some_and(|e| e == "lnk"))
        .filter_map(|f| Some((f.metadata().ok()?.modified().ok()?, f.path())))
        .collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    let mut out: Vec<(String, String)> = vec![];
    for (_, p) in v.into_iter().take(max * 4) {
        if let Some(t) = link_target(&p.to_string_lossy()) {
            let path = Path::new(&t);
            // Do not wake a sleeping network share just to list it.
            if !t.starts_with("\\\\") && path.is_file() && !out.iter().any(|o| o.1 == t) {
                out.push((path.file_name().unwrap_or_default().to_string_lossy().into_owned(), t));
            }
        }
        if out.len() == max {
            break;
        }
    }
    out
}
fn link_target(lnk: &str) -> Option<String> {
    unsafe {
        let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(lnk), None).ok()?;
        Some(prop(&i, &PKEY_Link_TargetParsingPath)).filter(|t| !t.is_empty())
    }
}

/// Put a shortcut to a program in a folder.
pub fn write_link(at: &Path, exe: &str, args: &str, about: &str) -> Result<()> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe))?;
        l.SetArguments(&HSTRING::from(args))?;
        l.SetDescription(&HSTRING::from(about))?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(at.as_os_str()), true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn start_pins_keep_their_order_and_leave_out_what_is_not_installed() {
        let a = |id: &str| App { id: id.into(), ..Default::default() };
        let v = start_pins("B!App\r\nOffered!App\r\n\r\nC:\\nowhere\\gone.lnk\r\na!app\r\nB!App\r\n", &[a("A!App"), a("B!App")]);
        assert_eq!(v, ["B!App", "A!App"]);
    }
    #[test]
    fn a_shortcut_with_arguments_does_not_own_the_program() {
        let a = |n: &str, t: &str| App { id: n.into(), name: n.into(), target: t.into(), ..Default::default() };
        let cmd = format!("{}\\system32\\cmd.exe", std::env::var("SystemRoot").unwrap());
        let v = own_targets(vec![(a("Build prompt", &cmd), true), (a("Mail", r"C:\B\brave.exe"), true), (a("Brave", r"C:\B\brave.exe"), false), (a("Discord", r"C:\D\Update.exe"), true)]);
        assert_eq!(v.iter().map(|a| a.target.is_empty()).collect::<Vec<_>>(), [true, true, false, false]);
    }
    #[test]
    fn a_shortcut_keeps_its_arguments() {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let windows = std::env::var("SystemRoot").unwrap();
        let at = std::env::temp_dir().join(format!("smooth-arguments-{}.lnk", std::process::id()));
        write_link(&at, &format!(r"{windows}\System32\cmd.exe"), r#"/k dir "%SystemRoot%\Fonts""#, "").unwrap();
        let (target, args) = behind(&at.to_string_lossy());
        let _ = std::fs::remove_file(&at);
        assert_eq!(target.to_lowercase(), format!(r"{windows}\System32\cmd.exe").to_lowercase());
        assert_eq!(args, format!(r#"/k dir "{windows}\Fonts""#));
    }
}

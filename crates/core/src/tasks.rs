//! Which app buttons the bar shows, and matching windows to apps.
use std::collections::BTreeMap;

/// The app that is also the desktop.
pub const EXPLORER: &str = "Microsoft.Windows.Explorer";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Task {
    pub id: String,
    pub windows: Vec<isize>,
    pub pinned: bool,
}

/// `order` is the user's arrangement and survives between calls; new apps go to its end.
/// `windows` are `(window, app id)`, front to back.
pub fn arrange(order: &mut Vec<String>, pins: &[String], windows: &[(isize, String)], hidden: &[String]) -> Vec<Task> {
    let mut seen = std::collections::HashSet::new();
    order.retain(|id| (pins.contains(id) || windows.iter().any(|w| w.1 == *id)) && seen.insert(id.clone()));
    for p in pins {
        if !order.contains(p) {
            // After the pin before it, so that pins keep their order when nothing was moved.
            let i = pins.iter().position(|x| x == p).unwrap_or(0);
            let at = pins[..i].iter().rev().find_map(|q| order.iter().position(|o| o == q)).map_or(0, |x| x + 1);
            order.insert(at, p.clone());
        }
    }
    // Older windows are at the back.
    for (_, id) in windows.iter().rev() {
        if !order.contains(id) {
            order.push(id.clone());
        }
    }
    order.iter().filter(|id| !hidden.contains(id)).map(|id| Task { id: id.clone(), windows: windows.iter().filter(|w| w.1 == *id).map(|w| w.0).collect(), pinned: pins.contains(id) }).collect()
}

/// The window of an app to bring forward when one of its messages is clicked: the one in use, or else the
/// one that was used last. `windows` are front to back.
pub fn to_show(windows: &[isize], active: isize) -> Option<isize> {
    windows.iter().find(|w| **w == active).or(windows.first()).copied()
}

/// Pins first and in their order, then the rest as it was. For when the pins become known after the open windows.
pub fn pins_first(order: &mut [String], pins: &[String]) {
    order.sort_by_key(|id| pins.iter().position(|p| p == id).unwrap_or(pins.len()));
}

/// The app of the Store a program is part of. It lies in `…\WindowsApps\Name_1.2.0_x64__publisher\…`, a folder that every update replaces
/// by another; the ids of its apps start with `Name_publisher!` and stay.
fn packaged(exe: &str, apps: &[(&str, &str)]) -> Option<usize> {
    let exe = exe.to_lowercase();
    let (folder, program) = exe.split_once("\\windowsapps\\")?.1.split_once('\\')?;
    let [name, _, _, _, publisher] = folder.split('_').collect::<Vec<_>>()[..] else { return None };
    let family = format!("{name}_{publisher}!");
    let own: Vec<(usize, String)> = apps.iter().enumerate().filter_map(|(i, a)| Some((i, a.0.to_lowercase().strip_prefix(&family)?.to_string()))).collect();
    if let [one] = &own[..] {
        return Some(one.0);
    }
    // Several in one package: only the name of the program can tell.
    let stem = program.rsplit('\\').next()?.trim_end_matches(".exe");
    own.iter().find(|a| a.1 == stem).map(|a| a.0)
}

/// Finds the installed app a window belongs to. `apps` are `(id, program behind the shortcut)`.
pub fn match_app(aumid: &str, exe: &str, apps: &[(&str, &str)]) -> Option<usize> {
    let same = |a: &str, b: &str| a.eq_ignore_ascii_case(b);
    if !aumid.is_empty() {
        if let Some(i) = apps.iter().position(|a| same(a.0, aumid)) {
            return Some(i);
        }
    }
    if exe.is_empty() {
        return None;
    }
    // Folder windows do not say whose they are.
    if exe.to_lowercase().ends_with("\\explorer.exe") {
        if let Some(i) = apps.iter().position(|a| same(a.0, EXPLORER)) {
            return Some(i);
        }
    }
    if let Some(i) = apps.iter().position(|a| same(a.1, exe)) {
        return Some(i);
    }
    if let Some(i) = packaged(exe, apps) {
        return Some(i);
    }
    // Launchers that update themselves: `…\Name\Update.exe` or `…\Name\Name.exe` starts `…\Name\app-1.2\Name.exe`.
    let split = |p: &str| p.rfind('\\').map(|i| (p[..=i].to_lowercase(), p[i + 1..].to_lowercase()));
    let (dir, name) = split(exe)?;
    let same_name = apps.iter().position(|a| split(a.1).is_some_and(|(d, n)| (n == "update.exe" || n == name) && dir.starts_with(&d)));
    // Games are below the folder of Steam, but they are not Steam.
    if same_name.is_some() || dir.contains("\\steamapps\\") {
        return same_name;
    }
    // Programs that leave their windows to a helper further down: `…\Steam.exe` to `…\bin\steamwebhelper.exe`,
    // `…\Name.Launcher.exe` to `…\v1.2\Name.Client.exe`.
    apps.iter().position(|a| {
        split(a.1).is_some_and(|(d, n)| {
            let own = n.trim_end_matches(".exe").trim_end_matches("launcher").trim_end_matches(['.', '-', '_', ' ']);
            own.len() > 2 && name.starts_with(own) && dir.len() > d.len() && dir.starts_with(&d)
        })
    })
}

/// The pins, with those that cannot be started exchanged for the app they stand for. That is a helper pinned
/// from its window, an app of the Store pinned by a path that an update has taken away, or a name that only the shortcut on the taskbar uses. `shortcuts` are what is pinned there,
/// `(id, program)`. If the program is in no list of apps, it goes by its path. A pin that nobody recognises stays as it is.
pub fn mend(pins: &[String], shortcuts: &[(String, String)], apps: &[(&str, &str)]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for p in pins {
        let known = apps.iter().any(|a| a.0 == p);
        let exe = if p.contains(":\\") { p } else { shortcuts.iter().find(|s| s.0 == *p).map_or("", |s| &s.1) };
        let app = if known { None } else { match_app("", exe, apps) };
        let id = match app {
            Some(i) => apps[i].0,
            None if known || exe.is_empty() || apps.is_empty() => p,
            None => exe,
        };
        let id = id.to_string();
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// The same for the icons the user chose. One chosen for the app itself wins over one from a pin that became it.
pub fn mend_icons(icons: &BTreeMap<String, String>, shortcuts: &[(String, String)], apps: &[(&str, &str)]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for (was, icon) in icons {
        for id in mend(std::slice::from_ref(was), shortcuts, apps) {
            if id == *was || !out.contains_key(&id) {
                out.insert(id, icon.clone());
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }
    fn ids(t: &[Task]) -> String {
        t.iter().map(|t| t.id.as_str()).collect()
    }
    #[test]
    fn a_message_shows_the_window_in_use() {
        assert_eq!(to_show(&[], 7), None);
        assert_eq!(to_show(&[1, 2], 7), Some(1));
        // Already in front: that one stays, instead of the next one coming or it being put away.
        assert_eq!(to_show(&[1], 1), Some(1));
        assert_eq!(to_show(&[1, 2], 2), Some(2));
    }
    #[test]
    fn pins_first_then_open_ones() {
        let mut o = vec![];
        let w = [(1, "x".to_string()), (2, "b".into()), (3, "y".into()), (4, "x".into())];
        let t = arrange(&mut o, &s(&["a", "b"]), &w, &[]);
        assert_eq!(ids(&t), "abxy");
        assert_eq!((t[2].windows.as_slice(), t[2].pinned, t[0].windows.len()), (&[1, 4][..], false, 0));
        // Moved by the user: the arrangement holds, a closed app leaves, a new pin finds its place.
        o = s(&["x", "a", "b", "y"]);
        let t = arrange(&mut o, &s(&["a", "c", "b"]), &w[..2], &[]);
        assert_eq!(ids(&t), "xacb");
        assert_eq!(ids(&arrange(&mut o, &s(&["a"]), &w, &s(&["x"]))), "aby");
    }
    #[test]
    fn a_helper_belongs_to_its_app() {
        let apps = [("Steam", r"C:\Steam\steam.exe"), ("Vpn", r"C:\P\Vpn\Vpn.Launcher.exe"), ("Go", r"C:\P\go.exe")];
        assert_eq!(match_app("", r"C:\Steam\bin\cef\steamwebhelper.exe", &apps), Some(0));
        assert_eq!(match_app("", r"C:\P\Vpn\v5.1\Vpn.Client.exe", &apps), Some(1));
        assert_eq!(match_app("", r"C:\Steam\steamapps\common\World\steamworld.exe", &apps), None, "a game is not Steam");
        assert_eq!(match_app("", r"C:\Steam\steamreport.exe", &apps), None, "next to the app, not below it");
        assert_eq!(match_app("", r"C:\P\Other\gopher.exe", &apps), None, "too short a name to go by");
    }
    #[test]
    fn pins_that_cannot_be_started_are_exchanged() {
        let apps = [("Edge", r"C:\Edge\msedge.exe"), ("Steam", r"C:\Steam\steam.exe"), ("Vpn", r"C:\P\Vpn\Vpn.Launcher.exe")];
        let shortcuts = [("Vpn.Taskbar", r"C:\P\Vpn\Vpn.Launcher.exe"), ("Only.Pinned", r"D:\only.exe"), ("Edge", r"C:\old.exe")];
        let shortcuts = shortcuts.map(|(id, exe)| (id.to_string(), exe.to_string()));
        let pins = s(&["Edge", r"C:\Steam\bin\cef\steamwebhelper.exe", "Vpn.Taskbar", "Gone", r"C:\other.exe", "Steam", "Only.Pinned"]);
        let good = mend(&pins, &shortcuts, &apps);
        assert_eq!(good, s(&["Edge", "Steam", "Vpn", "Gone", r"C:\other.exe", r"D:\only.exe"]));
        assert_eq!(mend(&good, &shortcuts, &apps), good);
        assert_eq!(mend(&pins, &shortcuts, &[]), pins, "before the apps are known");
    }
    #[test]
    fn an_app_of_the_store_is_known_by_its_folder() {
        let apps = [("Chat_abc!Chat", ""), ("Other_abc!App", ""), ("Suite_x!Mail", ""), ("Suite_x!Calendar", ""), ("Edge", r"C:\Edge\msedge.exe")];
        let of = |exe| match_app("", exe, &apps);
        assert_eq!(of(r"C:\Program Files\WindowsApps\Chat_20.1.0_x64__abc\app\chat.exe"), Some(0));
        assert_eq!(of(r"D:\WindowsApps\chat_20.2.0_neutral_split_ABC\chat.exe"), Some(0), "another version, drive and spelling");
        assert_eq!(of(r"C:\Program Files\WindowsApps\Suite_1.0_x64__x\calendar.exe"), Some(3), "several in one package go by the program");
        assert_eq!(of(r"C:\Program Files\WindowsApps\Suite_1.0_x64__x\helper.exe"), None, "nothing tells whose it is");
        assert_eq!(of(r"C:\Program Files\WindowsApps\Chat_1.0_x64__other\chat.exe"), None, "the same name by somebody else");
        assert_eq!(of(r"C:\Chat_1.0_x64__abc\chat.exe"), None, "no app of the Store");
        assert_eq!(of(r"C:\L\Microsoft\WindowsApps\Chat_abc\chat.exe"), None);
    }
    #[test]
    fn a_pinned_app_of_the_store_survives_its_update() {
        let apps = [("Chat_abc!Chat", ""), ("Edge", r"C:\Edge\msedge.exe")];
        let old = r"C:\Program Files\WindowsApps\Chat_1.0_x64__abc\app\chat.exe";
        let new = r"C:\Program Files\WindowsApps\Chat_2.0_x64__abc\app\chat.exe";
        let pins = mend(&s(&[old, "Edge"]), &[], &apps);
        assert_eq!(pins, s(&["Chat_abc!Chat", "Edge"]));
        // Its window joins the pin, whether it says its name or not.
        for (aumid, exe) in [("Chat_abc!Chat", new), ("", new)] {
            let w = [(1, apps[match_app(aumid, exe, &apps).unwrap()].0.to_string())];
            let t = arrange(&mut vec![], &pins, &w, &[]);
            assert_eq!((t.len(), t[0].pinned, t[0].windows.as_slice()), (2, true, &[1][..]));
        }
    }
    #[test]
    fn a_mended_pin_stays_where_it_was() {
        let apps = [("Chat_abc!Chat", ""), ("Edge", r"C:\Edge\msedge.exe")];
        let old = r"C:\Program Files\WindowsApps\Chat_1.0_x64__abc\app\chat.exe";
        // The window of the app has a button of its own at the end.
        let w = [(1, "Chat_abc!Chat".to_string()), (2, "x".into())];
        let mut o = vec![];
        assert_eq!(arrange(&mut o, &s(&[old, "Edge"]), &w, &[]).len(), 4);
        o = mend(&o, &[], &apps);
        assert_eq!(o, s(&["Chat_abc!Chat", "Edge", "x"]));
        assert_eq!(arrange(&mut o, &mend(&s(&[old, "Edge"]), &[], &apps), &w, &[]).len(), 3);
    }
    #[test]
    fn a_chosen_icon_follows_its_app() {
        let apps = [("Chat_abc!Chat", ""), ("Abc_abc!App", "")];
        let of = |v: &[(&str, &str)]| v.iter().map(|(k, i)| (k.to_string(), i.to_string())).collect::<BTreeMap<_, _>>();
        let old = r"C:\Program Files\WindowsApps\Chat_1.0_x64__abc\app\chat.exe";
        let abc = r"C:\Program Files\WindowsApps\Abc_1.0_x64__abc\abc.exe";
        assert_eq!(mend_icons(&of(&[(old, "a.png"), ("gone", "b.png")]), &[], &apps), of(&[("Chat_abc!Chat", "a.png"), ("gone", "b.png")]));
        // The path comes before the name of the one app, and after that of the other.
        for (path, id) in [(old, "Chat_abc!Chat"), (abc, "Abc_abc!App")] {
            assert_eq!(mend_icons(&of(&[(path, "old.png"), (id, "own.png")]), &[], &apps), of(&[(id, "own.png")]));
        }
    }
    #[test]
    fn pins_that_come_late_still_lead() {
        let w = [(1, "c".to_string()), (2, "x".into()), (3, "a".into())];
        let mut o = vec![];
        arrange(&mut o, &[], &w, &[]);
        let pins = s(&["a", "b", "c"]);
        pins_first(&mut o, &pins);
        assert_eq!(ids(&arrange(&mut o, &pins, &w, &[])), "abcx");
    }
    #[test]
    fn whose_window() {
        let apps = [
            ("Brave", r"C:\Brave\brave.exe"),
            ("Discord.Discord", r"C:\L\Discord\Update.exe"),
            ("Edge", r"C:\Edge\msedge.exe"),
            ("Kit", r"C:\Windows\explorer.exe"),
            ("Microsoft.Windows.Explorer", ""),
        ];
        assert_eq!(match_app("", r"C:\Windows\Explorer.EXE", &apps), Some(4));
        assert_eq!(match_app("brave", r"C:\other.exe", &apps), Some(0));
        assert_eq!(match_app("", r"c:\edge\MSEDGE.exe", &apps), Some(2));
        assert_eq!(match_app("", r"C:\L\Discord\app-1.0\Discord.exe", &apps), Some(1));
        let apps = [("Discord.Discord", r"C:\L\Discord\Discord.exe")];
        assert_eq!(match_app("", r"C:\L\discord\app-1.0\Discord.exe", &apps), Some(0));
        assert_eq!(match_app("", r"C:\L\Discord\app-1.0\Tool.exe", &apps), None);
        assert_eq!(match_app("Unknown", r"C:\L\tool.exe", &apps), None);
        assert_eq!(match_app("", "", &[("a", "")]), None);
    }
}

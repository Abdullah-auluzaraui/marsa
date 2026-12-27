//! Right-click menus.
use super::settings;
use crate::search;
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_core::i18n::tr;
use smooth_core::rect;
use smooth_core::removal::{self, Remove};
use smooth_core::stash::StashKind;

struct Item {
    glyph: char,
    label: String,
    act: Act,
    bad: bool,
    /// The chosen one of several.
    on: bool,
}
const ROW: f32 = 34.0;
const GAP: f32 = 9.0;
/// Marks a line that only says something.
const QUESTION: char = ' ';

/// Names what the uninstaller belongs to, which may be more than the app that was clicked.
pub fn question(st: &State, id: &str) -> String {
    let name = match st.app(id).map(|a| &a.remove) {
        Some(Remove::Entry(e)) => removal::title(&st.app_name(id), e),
        _ => st.app_name(id),
    };
    tr("Uninstall {}?").replace("{}", &name)
}
/// How each way to end is drawn, asked about and called.
pub fn leave(s: Session) -> (char, &'static str, &'static str) {
    match s {
        Session::SignOut => (g::SIGN_OUT, tr("Sign out now?"), tr("Sign out")),
        Session::Restart => (g::RESTART, tr("Restart now?"), tr("Restart")),
        _ => (g::POWER, tr("Shut down now?"), tr("Shut down")),
    }
}
fn items(st: &State, m: &Menu) -> Vec<Option<Item>> {
    let i = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: false, on: false });
    let bad = |glyph, label: &str, act| Some(Item { glyph, label: label.into(), act, bad: true, on: false });
    match m {
        Menu::App(id) => {
            let t = st.tasks.iter().find(|t| t.id == *id);
            let open = t.is_some_and(|t| !t.windows.is_empty());
            let game = id.starts_with("steam:");
            let mut v = vec![];
            if open && !game {
                v.push(i(g::ADD, tr("New window"), Act::NewWindow(id.clone())));
            } else if !open {
                v.push(i(g::WINDOW, tr("Open"), Act::Launch(id.clone())));
            }
            if !game {
                v.push(i(g::SHIELD, tr("Run as administrator"), Act::Admin(id.clone())));
            }
            v.extend(search::place(st, id).map(|(glyph, label, act)| i(glyph, label, act)));
            if t.is_some_and(|t| t.windows.len() > 1) {
                // The way to them without a mouse to hover with.
                v.push(i(g::APPS, tr("All windows"), Act::Windows(id.clone())));
            }
            v.push(None);
            v.push(if t.is_some_and(|t| t.pinned) { i(g::UNPIN, tr("Unpin from the bar"), Act::Unpin(id.clone())) } else { i(g::PIN, tr("Pin to the bar"), Act::Pin(id.clone())) });
            v.push(if st.cfg.bar.icons.contains_key(id) { i(g::RESTART, tr("Original icon"), Act::ResetIcon(id.clone())) } else { i(g::PICTURE, tr("Change icon…"), Act::ChooseIcon(id.clone())) });
            v.push(i(g::HIDE, tr("Hide from the bar"), Act::HideApp(id.clone())));
            if open {
                v.push(None);
                let many = t.is_some_and(|t| t.windows.len() > 1);
                v.push(i(g::CLOSE, if many { tr("Close all windows") } else { tr("Close") }, Act::CloseApp(id.clone())));
                // Explorer is also the desktop.
                if !id.eq_ignore_ascii_case(smooth_core::tasks::EXPLORER) {
                    v.push(bad(g::STOP, tr("End task"), Act::EndTask(id.clone())));
                }
            }
            v
        }
        Menu::StartApp(id) => {
            let [run, pins, gone] = search::with_app(st, id);
            let mut v = vec![i(g::WINDOW, tr("Open"), Act::Launch(id.clone()))];
            v.extend(run.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            v.push(None);
            v.extend(pins.into_iter().map(|(glyph, label, act)| i(glyph, label, act)));
            if !gone.is_empty() {
                v.push(None);
                v.extend(gone.into_iter().map(|(glyph, label, act)| bad(glyph, label, act)));
            }
            v
        }
        Menu::Uninstall(id) => {
            // The question comes first, right under the pointer, so a second click hits nothing.
            let first = Item { glyph: QUESTION, label: question(st, id), act: Act::None, bad: false, on: false };
            vec![Some(first), None, bad(g::DELETE, tr("Uninstall"), Act::Uninstall(id.clone())), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::Leave(s) => {
            let (glyph, ask, name) = leave(*s);
            vec![i(QUESTION, ask, Act::None), None, bad(glyph, name, Act::Session(*s)), i(g::CLOSE, tr("Cancel"), Act::None)]
        }
        Menu::File(path) => {
            vec![i(g::WINDOW, tr("Open"), Act::Url(path.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(path.clone())), i(g::COPY, tr("Copy the path"), Act::Copy(path.clone()))]
        }
        Menu::Bar(island, goal) => {
            let mut v = vec![];
            if st.update.newer().is_some() {
                v = vec![i(g::DOWNLOAD, tr("Update Marsa"), Act::Open(What::Update)), None];
            }
            v.extend(goal.map(|to| i(g::SETTINGS, &to.label(), Act::Settings(to))));
            if let Some(x) = *island {
                v.push(i(g::HIDE, tr("Hide from the bar"), Act::Set(std::rc::Rc::new(move |c| c.bar.order.retain(|o| *o != x)))));
            }
            if goal.is_some() {
                v.push(None);
            }
            v.extend([
                i(g::SETTINGS, tr("All settings"), Act::Open(What::Settings(Page::General))),
                i(g::APPS, tr("What is on the bar"), Act::Open(What::Settings(Page::Bar))),
                None,
                i(g::TILE, tr("Arrange windows"), Act::Arrange),
                i(g::SPEED, tr("Task Manager"), Act::Url("taskmgr.exe".into())),
                i(g::RESTART, tr("Restart Explorer"), Act::RestartExplorer),
                None,
                i(g::CLOSE, tr("Quit"), Act::Quit),
            ]);
            v
        }
        Menu::Output => {
            let mut v = vec![i(QUESTION, tr("Where the sound comes out"), Act::None)];
            v.extend(st.sound.devices.iter().map(|d| {
                let glyph = if d.headphones { g::HEADPHONES } else { g::SPEAKER };
                Some(Item { glyph, label: d.name.clone(), act: Act::Output(d.id.clone()), bad: false, on: d.id == st.sound.device })
            }));
            v
        }
        Menu::Song(to) => {
            let mut v = vec![];
            if st.has_page() {
                v.push(i(g::CLOSE, tr("Close the page of the song"), Act::CloseSource));
            }
            if !st.cfg.home.clear_covers && st.small_cover() {
                v.push(i(g::PICTURE, tr("Clear cover"), Act::Set(std::rc::Rc::new(|c| c.home.clear_covers = true))));
            }
            if !v.is_empty() {
                v.push(None);
            }
            v.extend(items(st, &Menu::Panel(*to)));
            v
        }
        Menu::Panel(to) => vec![i(g::SETTINGS, &to.label(), Act::Settings(*to)), i(g::SETTINGS, tr("All settings"), Act::Open(What::Settings(Page::General)))],
        Menu::Start => {
            let mut v = items(st, &Menu::Power);
            v.push(None);
            v.extend(settings::goal(st, &What::Start).map(|to| i(g::SETTINGS, &to.label(), Act::Settings(to))));
            v
        }
        Menu::Power => vec![
            i(g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
            i(g::MOON, tr("Sleep"), Act::Session(Session::Sleep)),
            i(g::SIGN_OUT, tr("Sign out…"), Act::Open(What::Menu(Menu::Leave(Session::SignOut)))),
            None,
            i(g::RESTART, tr("Restart…"), Act::Open(What::Menu(Menu::Leave(Session::Restart)))),
            i(g::POWER, tr("Shut down…"), Act::Open(What::Menu(Menu::Leave(Session::ShutDown)))),
        ],
        Menu::Tabs => {
            let mut v = vec![i(QUESTION, tr("Where is it playing?"), Act::None)];
            v.extend(st.tabs.iter().enumerate().map(|(n, t)| i(g::GLOBE, &t.name, Act::SourceTab(n))));
            v
        }
        Menu::Space(n) => vec![i(g::APPS, tr("Use the open apps"), Act::SpaceTake(*n)), i(g::SETTINGS, tr("Spaces"), Act::Open(What::Settings(Page::Spaces)))],
        Menu::CloseTabs => {
            let mut v = vec![i(QUESTION, tr("Which page should close?"), Act::None)];
            v.extend(st.tabs.iter().enumerate().map(|(n, t)| i(g::CLOSE, &t.name, Act::CloseTab(n))));
            v
        }
        Menu::Tray(pid) => vec![bad(g::STOP, tr("End task"), Act::EndProcess(*pid))],
        Menu::Stash(id) => {
            let Some(x) = st.stash.items.iter().find(|i| i.id == *id) else { return vec![] };
            let mut v = vec![
                i(g::PASTE, tr("Paste"), Act::Paste(*id)),
                i(g::COPY, tr("Copy"), Act::StashCopy(*id)),
                i(if x.pinned { g::UNPIN } else { g::PIN }, if x.pinned { tr("Unpin") } else { tr("Keep") }, Act::StashPin(*id)),
                None,
            ];
            match &x.kind {
                StashKind::Files(f) => {
                    if let Some(f) = f.first() {
                        v.push(i(g::WINDOW, tr("Open"), Act::Url(f.clone())));
                        v.push(i(g::FOLDER, tr("Show in folder"), Act::Reveal(f.clone())));
                    }
                }
                StashKind::Text(_) if x.link().is_some() => v.extend(x.link().map(|l| i(g::GLOBE, tr("Open link"), Act::Url(l.into())))),
                StashKind::Image(p) => {
                    v.extend([i(g::WINDOW, tr("Open"), Act::Url(p.clone())), i(g::EDIT, tr("Draw on it"), Act::Edit(p.clone())), i(g::FOLDER, tr("Show in folder"), Act::Reveal(p.clone()))])
                }
                _ => {}
            }
            if v.last().is_some_and(|l| l.is_some()) {
                v.push(None);
            }
            v.push(bad(g::DELETE, tr("Delete"), Act::StashDelete(*id)));
            v
        }
    }
}

pub fn size(st: &State, sh: &Shared, m: &Menu) -> (f32, f32) {
    let v = items(st, m);
    let w = v.iter().flatten().map(|i| sh.measure(&i.label, 13.0, if i.glyph == QUESTION { 600 } else { 400 }, None).0 - if i.glyph == QUESTION { 28.0 } else { 0.0 });
    let w = w.fold(120.0, f32::max).min(320.0);
    (w.ceil() + 68.0, v.iter().map(|i| if i.is_some() { ROW } else { GAP }).sum::<f32>() + 14.0)
}

pub fn draw(ui: &mut Ui, m: &Menu) {
    let c = ui.c;
    let mut a = ui.p.area().inset(7.0, 7.0);
    for i in items(ui.st, m) {
        let Some(i) = i else {
            let r = a.cut_top(GAP);
            ui.p.fill(rect(r.x + 8.0, r.cy() - 0.5, r.w - 16.0, 1.0), 0.0, c.line);
            continue;
        };
        let r = a.cut_top(ROW);
        if i.glyph == QUESTION {
            ui.text(&i.label, r.inset(11.0, 0.0), 13.0, 600, c.text);
            continue;
        }
        if i.on {
            ui.out.ring = Some((r, 11.0));
        }
        ui.spot(r, &i.label, 11.0, i.act);
        let mut q = r.inset(11.0, 0.0);
        let col = if i.bad { c.bad } else { c.text };
        ui.p.icon(i.glyph, q.cut_left(16.0), 14.0, if i.bad { c.bad } else { c.dim });
        q.cut_left(12.0);
        ui.text(&i.label, q, 13.0, 400, col);
    }
}

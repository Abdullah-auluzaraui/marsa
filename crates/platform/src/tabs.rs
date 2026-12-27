//! The tabs of browser windows, read the way a screen reader does. Works for Chromium and Firefox, minimised too.
use crate::util::hwnd;
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::APPCOMMAND_CLOSE;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetClassNameW, GetWindow, IsIconic, IsWindowVisible, PostMessageW, GW_OWNER, WM_APPCOMMAND};

#[derive(Clone, Debug, PartialEq)]
pub struct Tab {
    pub window: isize,
    /// Stays the same for as long as the tab stays in its window.
    pub id: Vec<i32>,
    pub name: String,
}

/// Nobody waits longer than that for a browser that hangs.
const PATIENCE: Duration = Duration::from_millis(800);

fn has_tabs(window: isize) -> bool {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(hwnd(window), &mut b) };
    let class = String::from_utf16_lossy(&b[..n.max(0) as usize]);
    class.starts_with("Chrome_WidgetWin") || class == "MozillaWindowClass"
}
fn id(e: &IUIAutomationElement) -> Result<Vec<i32>> {
    unsafe {
        let a = e.GetRuntimeId()?;
        let read = || -> Result<Vec<i32>> {
            let mut v = vec![];
            for i in SafeArrayGetLBound(a, 1)?..=SafeArrayGetUBound(a, 1)? {
                let mut n = 0i32;
                SafeArrayGetElement(a, &i, &mut n as *mut i32 as _)?;
                v.push(n);
            }
            Ok(v)
        };
        let v = read();
        let _ = SafeArrayDestroy(a);
        v
    }
}
#[allow(non_upper_case_globals)]
/// The tabs of a window, and whether that is surely all of them: a slow browser may not have told of every one.
fn walk(window: isize) -> Result<(Vec<(Tab, IUIAutomationElement)>, bool)> {
    let (mut out, mut whole) = (vec![], true);
    if !has_tabs(window) {
        return Ok((out, whole));
    }
    let end = Instant::now() + PATIENCE;
    unsafe {
        let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        ui.SetConnectionTimeout(PATIENCE.as_millis() as u32)?;
        ui.SetTransactionTimeout(PATIENCE.as_millis() as u32)?;
        let (all, want) = (ui.CreateTrueCondition()?, ui.CreateCacheRequest()?);
        want.AddProperty(UIA_ControlTypePropertyId)?;
        want.AddProperty(UIA_NamePropertyId)?;
        let mut next = VecDeque::from([ui.ElementFromHandle(hwnd(window))?]);
        while let Some(e) = next.pop_front() {
            if Instant::now() >= end {
                whole = false;
                break;
            }
            let Ok(kids) = e.FindAllBuildCache(TreeScope_Children, &all, &want) else {
                whole = false;
                continue;
            };
            for i in 0..kids.Length()? {
                let k = kids.GetElement(i)?;
                match k.CachedControlType()? {
                    // Pages draw tabs of their own, which are none of our business. Reading a page would also cost the browser a lot.
                    UIA_DocumentControlTypeId => {}
                    UIA_TabItemControlTypeId => out.push((Tab { window, id: id(&k)?, name: k.CachedName()?.to_string() }, k)),
                    _ => next.push_back(k),
                }
            }
        }
    }
    Ok((out, whole))
}
/// Those that could be read.
fn found(window: isize) -> Vec<(Tab, IUIAutomationElement)> {
    walk(window).map(|w| w.0).unwrap_or_default()
}

pub fn list(windows: &[isize]) -> Vec<Tab> {
    windows.iter().flat_map(|w| found(*w)).map(|t| t.0).collect()
}
/// Turn to a tab. Its window stays where it is.
pub fn turn_to(t: &Tab) -> bool {
    let all = found(t.window);
    let Some((_, e)) = all.iter().find(|x| x.0.id == t.id) else { return false };
    select(e)
}
fn choice(e: &IUIAutomationElement) -> Result<IUIAutomationSelectionItemPattern> {
    unsafe { e.GetCurrentPatternAs(UIA_SelectionItemPatternId) }
}
fn select(e: &IUIAutomationElement) -> bool {
    unsafe { choice(e).and_then(|p| p.Select()).is_ok() }
}
fn selected(e: &IUIAutomationElement) -> bool {
    unsafe { choice(e).and_then(|p| p.CurrentIsSelected()).is_ok_and(|b| b.as_bool()) }
}
/// The dialogs of a window. Not only the one that was active last: in the background a new one is not.
fn dialogs(window: isize) -> Vec<isize> {
    let (mut v, mut last) = (vec![], None);
    unsafe {
        while let Ok(w) = FindWindowExW(None, last, w!("Chrome_WidgetWin_1"), None) {
            if GetWindow(w, GW_OWNER).is_ok_and(|o| o == hwnd(window)) && IsWindowVisible(w).as_bool() {
                v.push(w.0 as isize);
            }
            last = Some(w);
        }
    }
    v
}
/// Say yes to a page that asks whether to leave it, as many do while they play. `dialog` may be about something else, such as
/// a download that would be lost: that is not ours to answer.
fn leave(dialog: isize) -> Result<()> {
    unsafe {
        let ui: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        ui.SetConnectionTimeout(PATIENCE.as_millis() as u32)?;
        ui.SetTransactionTimeout(PATIENCE.as_millis() as u32)?;
        let of = |class: &str| ui.CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from(BSTR::from(class)));
        let e = ui.ElementFromHandle(hwnd(dialog))?;
        // By class, as the words are in the language of the browser. Only questions of pages are made of this one.
        e.FindFirst(TreeScope_Descendants, &of("MessageBoxView")?)?;
        let keys = e.FindAll(TreeScope_Descendants, &of("MdTextButton")?)?;
        if keys.Length()? == 2 {
            // The first is the one to leave.
            keys.GetElement(0)?.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke()?;
        }
        Ok(())
    }
}
/// Whether a tab is closed. `seen` has the tabs of its window and whether those are all; a browser that is too busy to tell has
/// closed nothing yet.
fn closed(window_exists: bool, seen: Option<(Vec<&[i32]>, bool)>, id: &[i32]) -> bool {
    !window_exists || seen.is_some_and(|(v, whole)| whole && !v.is_empty() && !v.contains(&id))
}
/// Close a tab, and no other. Its window stays where it is, on the tab it was on. `false` when the tab is still there.
pub fn close(t: &Tab) -> bool {
    let all = found(t.window);
    let Some((_, e)) = all.iter().find(|x| x.0.id == t.id) else { return false };
    let before = all.iter().find(|x| x.0.id != t.id && selected(&x.1)).map(|x| x.0.clone());
    // The command is for whichever tab is on show, so that has to be the right one.
    if !selected(e) && !(select(e) && selected(e)) {
        return false;
    }
    let (open, away) = (dialogs(t.window), unsafe { IsIconic(hwnd(t.window)).as_bool() });
    // What the key for it on some keyboards sends. Browsers take it in the background too, unlike Ctrl+W.
    let to = hwnd(t.window);
    if unsafe { PostMessageW(Some(to), WM_APPCOMMAND, WPARAM(to.0 as usize), LPARAM((APPCOMMAND_CLOSE.0 as isize) << 16)) }.is_err() {
        return false;
    }
    let end = Instant::now() + 3 * PATIENCE;
    let gone = loop {
        std::thread::sleep(Duration::from_millis(60));
        let now = walk(t.window).ok();
        if closed(crate::wins::exists(t.window), now.as_ref().map(|(v, whole)| (v.iter().map(|x| &x.0.id[..]).collect(), *whole)), &t.id) {
            break true;
        }
        if let Some(d) = dialogs(t.window).into_iter().find(|d| !open.contains(d)) {
            // Chromium ignores what comes sooner than a double click after a question appeared, and every try starts that anew.
            std::thread::sleep(Duration::from_millis(unsafe { GetDoubleClickTime() } as u64 + 100));
            let _ = leave(d);
        }
        if Instant::now() > end {
            break false;
        }
    };
    if let Some(b) = before {
        turn_to(&b);
    }
    // A page that asked has brought its window up.
    if gone && away && crate::wins::exists(t.window) {
        crate::wins::minimize(t.window);
    }
    gone
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_browser_that_does_not_answer_has_closed_nothing() {
        let (a, b) = (&[1][..], &[2][..]);
        assert!(closed(true, Some((vec![b], true)), a));
        assert!(closed(false, None, a), "it was the last tab, and the window went with it");
        assert!(!closed(true, Some((vec![a, b], true)), a));
        assert!(!closed(true, None, a));
        assert!(!closed(true, Some((vec![], true)), a));
        assert!(!closed(true, Some((vec![b], false)), a), "it may be among those that were not read");
    }
}

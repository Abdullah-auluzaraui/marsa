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
fn walk(window: isize) -> Result<Vec<(Tab, IUIAutomationElement)>> {
    let mut out = vec![];
    if !has_tabs(window) {
        return Ok(out);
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
        while let Some(e) = next.pop_front().filter(|_| Instant::now() < end) {
            let Ok(kids) = e.FindAllBuildCache(TreeScope_Children, &all, &want) else { continue };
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
    Ok(out)
}

pub fn list(windows: &[isize]) -> Vec<Tab> {
    windows.iter().flat_map(|w| walk(*w).unwrap_or_default()).map(|t| t.0).collect()
}
/// Turn to a tab. Its window stays where it is.
pub fn turn_to(t: &Tab) -> bool {
    let all = walk(t.window).unwrap_or_default();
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
/// Close a tab, and no other. Its window stays where it is, on the tab it was on. `false` when the tab is still there.
pub fn close(t: &Tab) -> bool {
    let all = walk(t.window).unwrap_or_default();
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
        if walk(t.window).unwrap_or_default().iter().all(|x| x.0.id != t.id) {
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

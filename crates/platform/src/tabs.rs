//! The tabs of browser windows, read the way a screen reader does. Works for Chromium and Firefox, minimised too.
use crate::util::hwnd;
use std::collections::VecDeque;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::GetClassNameW;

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
    unsafe { e.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId).and_then(|p| p.Select()).is_ok() }
}

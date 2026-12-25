//! Dragging something from the stash into another program. Windows runs such a drag in a loop of its
//! own until the button is let go. That happens on another thread, so that ours goes on living.
use crate::jobs::{Link, Msg};
use smooth_platform::image::{self, Pixels};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_SWAPBUTTON};

/// What is being dragged.
pub enum Load {
    Files(Vec<String>),
    Text(String),
}

/// One of ours is under way, so our own windows do not want it.
pub static OURS: AtomicBool = AtomicBool::new(false);

/// Begin, while the button is down. The answer is `Msg::Taken`.
pub fn start(link: &Link, load: Load, picture: Option<Pixels>) {
    let link = link.clone();
    let ui = unsafe { GetCurrentThreadId() };
    OURS.store(true, Relaxed);
    let run = move || unsafe {
        let ole = OleInitialize(None);
        let me = GetCurrentThreadId();
        // The button went down in one of our windows. Sharing the state of the input with that
        // thread lets this one take over the pointer.
        let shared = AttachThreadInput(me, ui, true).as_bool();
        let done = drag(&load, picture);
        if shared {
            let _ = AttachThreadInput(me, ui, false);
        }
        OURS.store(false, Relaxed);
        link.send(Msg::Taken(done.unwrap_or(false)));
        if ole.is_ok() {
            OleUninitialize();
        }
    };
    if std::thread::Builder::new().name("drag".into()).spawn(run).is_err() {
        OURS.store(false, Relaxed);
    }
}

unsafe fn drag(load: &Load, picture: Option<Pixels>) -> Result<bool> {
    unsafe {
        let data = match load {
            Load::Files(f) => files(f)?,
            Load::Text(t) => text(t)?,
        };
        if let Some(p) = picture {
            let bmp = image::to_hbitmap(&p)?;
            let helper: IDragSourceHelper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER)?;
            // Held by its lower part, so that the place it goes to can be seen.
            let at = POINT { x: p.w as i32 / 2, y: p.h as i32 * 4 / 5 };
            let look = SHDRAGIMAGE { sizeDragImage: SIZE { cx: p.w as i32, cy: p.h as i32 }, ptOffset: at, hbmpDragImage: bmp, crColorKey: COLORREF(u32::MAX) };
            if helper.InitializeFromBitmap(&look, &data).is_err() {
                let _ = DeleteObject(bmp.into());
            }
        }
        let button = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { VK_RBUTTON } else { VK_LBUTTON };
        if GetAsyncKeyState(button.0 as i32) >= 0 {
            return Ok(false);
        }
        // Only ever a copy: the picture belongs to the stash, and what was copied stays where it is.
        // Letting go over nothing, or Esc, is no error either, only an effect of none.
        Ok(SHDoDragDrop(None, &data, None, DROPEFFECT_COPY)? != DROPEFFECT_NONE)
    }
}

/// The same object Explorer would drag, so that every program knows what to do with it.
unsafe fn files(f: &[String]) -> Result<IDataObject> {
    unsafe {
        let ids: Vec<*const Common::ITEMIDLIST> = f.iter().map(|p| ILCreateFromPathW(&HSTRING::from(p)) as *const Common::ITEMIDLIST).filter(|p| !p.is_null()).collect();
        if ids.is_empty() {
            return Err(E_FAIL.into());
        }
        let all = SHCreateShellItemArrayFromIDLists(&ids);
        ids.iter().for_each(|p| ILFree(Some(*p)));
        all?.BindToHandler(None, &BHID_DataObject)
    }
}
unsafe fn text(t: &str) -> Result<IDataObject> {
    unsafe {
        let data: IDataObject = SHCreateDataObject(None, None, None)?;
        let b: Vec<u16> = t.encode_utf16().chain([0]).collect();
        let g = GlobalAlloc(GMEM_MOVEABLE, b.len() * 2)?;
        let p = GlobalLock(g) as *mut u16;
        if p.is_null() {
            return Err(E_OUTOFMEMORY.into());
        }
        std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
        let _ = GlobalUnlock(g);
        let format = FORMATETC { cfFormat: CF_UNICODETEXT.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
        let medium = STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: g }, ..Default::default() };
        // The object owns the memory from here on.
        data.SetData(&format, &medium, true)?;
        Ok(data)
    }
}

//! What is dragged onto the notch: files, a link, words. The browser part of the window is a chain of windows of two programs, and
//! the ones it makes later than the page (or makes anew) took nothing: files let go on the shelf went back to where they came from.
//! So the notch puts its own receiver on every window in the chain, and looks again whenever a button is held down near it.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::PathBuf;
use tauri::{AppHandle, Emitter, Manager};
use windows62::core::{implement, w, Ref, BOOL};
use windows62::Win32::Foundation::{HGLOBAL, HWND, LPARAM, POINT, POINTL};
use windows62::Win32::Graphics::Gdi::ScreenToClient;
use windows62::Win32::System::Com::{IDataObject, DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL};
use windows62::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
use windows62::Win32::System::Ole::{
    IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium, RevokeDragDrop, CF_HDROP, CF_UNICODETEXT, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_NONE,
};
use windows62::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows62::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows62::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetPropW, IsWindow};

thread_local! {
    /// The windows that have the notch's receiver. (Only the thread the windows belong to asks.)
    static HAS: RefCell<HashMap<isize, IDropTarget>> = RefCell::new(HashMap::new());
}

/// Puts the receiver on the notch and on every window in it that has none, or another one.
pub fn arm(app: &AppHandle) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(top) = a.get_webview_window("notch").and_then(|w| w.hwnd().ok()).map(|h| HWND(h.0)) else { return };
        let mut all = vec![top];
        unsafe extern "system" fn one(h: HWND, all: LPARAM) -> BOOL {
            // SAFETY: EnumChildWindows is over before the list goes away
            unsafe { &mut *(all.0 as *mut Vec<HWND>) }.push(h);
            true.into()
        }
        let _ = unsafe { EnumChildWindows(Some(top), Some(one), LPARAM(&mut all as *mut _ as isize)) };
        HAS.with_borrow_mut(|has| {
            has.retain(|h, _| unsafe { IsWindow(Some(HWND(*h as *mut _))) }.as_bool());
            let (mut new, mut not) = (0, 0);
            for h in &all {
                let key = h.0 as isize;
                if has.contains_key(&key) && !unsafe { GetPropW(*h, w!("OleDropTargetInterface")) }.is_invalid() {
                    continue;
                }
                let t: IDropTarget = Target { app: a.clone(), top: top.0 as isize, takes: Cell::new(false), at: Cell::new((i32::MIN, 0)) }.into();
                unsafe {
                    let _ = RevokeDragDrop(*h);
                    match RegisterDragDrop(*h, &t) {
                        Ok(()) => {
                            has.insert(key, t);
                            new += 1;
                        }
                        Err(_) => not += 1,
                    }
                }
            }
            if new > 0 {
                crate::logs::write("foolmoon", &format!("notch takes drops: {new} new, {not} not, {} in all", all.len()));
            }
        });
    });
}

#[implement(IDropTarget)]
struct Target {
    app: AppHandle,
    top: isize,
    takes: Cell<bool>,
    at: Cell<(i32, i32)>,
}

fn how(cf: u16) -> FORMATETC {
    FORMATETC { cfFormat: cf, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 }
}

fn has(d: &IDataObject, cf: u16) -> bool {
    unsafe { d.QueryGetData(&how(cf)) }.is_ok()
}

fn with<T>(d: &IDataObject, cf: u16, f: impl FnOnce(HGLOBAL) -> T) -> Option<T> {
    unsafe {
        let mut m = d.GetData(&how(cf)).ok()?;
        let out = (m.tymed == TYMED_HGLOBAL.0 as u32).then(|| f(m.u.hGlobal));
        ReleaseStgMedium(&mut m);
        out
    }
}

fn paths(d: &IDataObject) -> Vec<PathBuf> {
    with(d, CF_HDROP.0, |g| unsafe {
        let h = HDROP(g.0);
        (0..DragQueryFileW(h, u32::MAX, None))
            .map(|i| {
                let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
                let n = DragQueryFileW(h, i, Some(&mut b)) as usize;
                PathBuf::from(String::from_utf16_lossy(&b[..n]))
            })
            .collect()
    })
    .unwrap_or_default()
}

fn words(d: &IDataObject) -> String {
    with(d, CF_UNICODETEXT.0, |g| unsafe {
        let p = GlobalLock(g) as *const u16;
        if p.is_null() {
            return String::new();
        }
        let b = std::slice::from_raw_parts(p, GlobalSize(g) / 2);
        let s = String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]);
        let _ = GlobalUnlock(g);
        s.trim().to_string()
    })
    .unwrap_or_default()
}

/// What the program it comes from allows: a copy, or else a link to it. Nothing is ever moved away from there. Pure.
fn effect(takes: bool, allowed: u32) -> DROPEFFECT {
    if !takes {
        DROPEFFECT_NONE
    } else if allowed & DROPEFFECT_COPY.0 != 0 {
        DROPEFFECT_COPY
    } else if allowed & DROPEFFECT_LINK.0 != 0 {
        DROPEFFECT_LINK
    } else {
        DROPEFFECT_NONE
    }
}

impl Target {
    /// Tells the page. The place is in the window's own pixels, as Tauri's own messages have it.
    fn tell(&self, kind: &str, p: Option<&POINTL>, paths: &[String], words: &str) {
        let mut at = p.map(|p| POINT { x: p.x, y: p.y }).unwrap_or_default();
        let _ = unsafe { ScreenToClient(HWND(self.top as *mut _), &mut at) };
        let _ = self.app.emit_to("notch", "notch-drop", serde_json::json!({ "type": kind, "paths": paths, "words": words, "position": { "x": at.x, "y": at.y } }));
    }
}

#[allow(non_snake_case)]
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> windows62::core::Result<()> {
        let d = d.ok()?;
        let takes = has(d, CF_HDROP.0) || has(d, CF_UNICODETEXT.0);
        self.takes.set(takes);
        self.at.set((p.x, p.y));
        if takes {
            self.tell("enter", Some(p), &paths(d).iter().map(|p| p.display().to_string()).collect::<Vec<_>>(), "");
        }
        unsafe { *e = effect(takes, (*e).0) };
        Ok(())
    }

    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> windows62::core::Result<()> {
        // (it is called without end, also while nothing moves)
        if self.takes.get() && self.at.replace((p.x, p.y)) != (p.x, p.y) {
            self.tell("over", Some(p), &[], "");
        }
        unsafe { *e = effect(self.takes.get(), (*e).0) };
        Ok(())
    }

    fn DragLeave(&self) -> windows62::core::Result<()> {
        if self.takes.replace(false) {
            self.tell("leave", None, &[], "");
        }
        Ok(())
    }

    fn Drop(&self, d: Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> windows62::core::Result<()> {
        let d = d.ok()?;
        self.takes.set(false);
        // a file out of an archive or a browser is gone a moment after this returns
        let files = crate::giving::keep(&paths(d));
        let said = if files.is_empty() { words(d) } else { String::new() };
        let some = !files.is_empty() || !said.is_empty();
        self.tell(if some { "drop" } else { "leave" }, Some(p), &files, &said);
        unsafe { *e = effect(some, (*e).0) };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_moved_away_from_where_it_was() {
        let (copy, moved, link) = (1, 2, 4);
        assert_eq!(effect(true, copy | moved | link), DROPEFFECT_COPY);
        assert_eq!(effect(true, moved | link), DROPEFFECT_LINK);
        assert_eq!(effect(true, moved), DROPEFFECT_NONE);
        assert_eq!(effect(false, copy), DROPEFFECT_NONE);
    }

    /// A file as Explorer hands it over is read back whole.
    #[test]
    fn a_file_dragged_from_explorer_is_read() {
        use windows62::core::HSTRING;
        use windows62::Win32::System::Ole::{OleInitialize, OleUninitialize};
        use windows62::Win32::UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName};
        let f = std::env::temp_dir().join(format!("fm-drop-çığ-{}.txt", std::process::id()));
        std::fs::write(&f, "x").unwrap();
        unsafe {
            OleInitialize(None).unwrap();
            let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(f.as_path()), None).unwrap();
            let d: IDataObject = item.BindToHandler(None, &BHID_DataObject).unwrap();
            assert!(has(&d, CF_HDROP.0));
            assert_eq!(paths(&d).iter().map(|p| p.file_name().unwrap().to_owned()).collect::<Vec<_>>(), [f.file_name().unwrap()]);
            drop((d, item));
            OleUninitialize();
        }
        let _ = std::fs::remove_file(&f);
    }
}

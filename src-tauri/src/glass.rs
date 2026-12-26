//! The windows of FoolMoon that are part of the screen rather than windows on it: the notch, the pet,
//! the widgets, Lens. Alt+Tab showed them as cards of their own, the notch as an empty one, because
//! being off the taskbar does not take a window out of Alt+Tab; being a tool window does. It also
//! puts them on every virtual desktop.

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, ShowWindow, STYLESTRUCT, SW_HIDE, SW_SHOWNOACTIVATE, WM_NCDESTROY, WM_STYLECHANGING, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW};

const ID: usize = 0x464D;

fn as_tool(ex: u32) -> u32 {
    (ex | WS_EX_TOOLWINDOW.0) & !WS_EX_APPWINDOW.0
}

/// The window toolkit writes the whole style anew whenever one thing about a window changes (the
/// notch lets clicks through and takes them again all day), so the style is held, not set once.
unsafe extern "system" fn hold(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    if msg == WM_STYLECHANGING && wp.0 as i32 == GWL_EXSTYLE.0 && lp.0 != 0 {
        let s = &mut *(lp.0 as *mut STYLESTRUCT);
        s.styleNew = as_tool(s.styleNew);
        return LRESULT(0);
    }
    if msg == WM_NCDESTROY {
        let _ = RemoveWindowSubclass(h, Some(hold), ID);
    }
    DefSubclassProc(h, msg, wp, lp)
}

/// On the thread the window belongs to.
fn make(h: HWND) {
    unsafe {
        let _ = SetWindowSubclass(h, Some(hold), ID, 0);
        SetWindowLongPtrW(h, GWL_EXSTYLE, as_tool(GetWindowLongPtrW(h, GWL_EXSTYLE) as u32) as isize);
    }
}

/// Takes a window out of Alt+Tab for as long as it lives. Best before it is shown.
pub fn no_window_to_switch_to(w: &tauri::WebviewWindow) {
    let Ok(h) = w.hwnd() else { return };
    let h = h.0 as isize;
    let _ = w.run_on_main_thread(move || make(HWND(h as _)));
}

/// Where a window is built that must be visible to the toolkit from the start (`seen`), before it is put in its place.
pub(crate) const OFF_SCREEN: f64 = -32000.0;

fn see(h: HWND, on: bool) {
    let _ = unsafe { ShowWindow(h, if on { SW_SHOWNOACTIVATE } else { SW_HIDE }) };
}

/// Shows or hides a window without giving it the keyboard. The toolkit's own `show` brings a window to the front even when a click on it
/// would not, so a game or a document lost the keyboard to the pet coming back or to the lyrics of a new song. Only for windows built
/// visible: one the toolkit believes to be hidden is hidden again with the next thing changed about it.
pub fn seen(w: &tauri::WebviewWindow, on: bool) {
    let Ok(h) = w.hwnd() else { return };
    let h = h.0 as isize;
    let _ = w.run_on_main_thread(move || see(HWND(h as _), on));
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP};

    #[test]
    fn a_window_shown_as_seen_does_not_take_the_keyboard() {
        use windows::Win32::UI::Input::KeyboardAndMouse::GetActiveWindow;
        use windows::Win32::UI::WindowsAndMessaging::{IsWindowVisible, SW_SHOW, WS_EX_NOACTIVATE};
        unsafe {
            let new = |ex| CreateWindowExW(ex, w!("STATIC"), w!("FoolMoon show test"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            let (other, h) = (new(WS_EX_TOOLWINDOW), new(WS_EX_NOACTIVATE));
            let _ = ShowWindow(other, SW_SHOW);
            make(h);
            for _ in 0..2 {
                see(h, true);
                assert!(IsWindowVisible(h).as_bool());
                assert_ne!(GetActiveWindow(), h, "shown, and it took the keyboard");
                see(h, false);
                assert!(!IsWindowVisible(h).as_bool());
            }
            let _ = DestroyWindow(h);
            let _ = DestroyWindow(other);
        }
    }

    #[test]
    fn a_glass_window_stays_out_of_alt_tab_whatever_is_changed_about_it() {
        unsafe {
            let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_APPWINDOW, w!("STATIC"), w!("FoolMoon glass test"), WS_POPUP, 0, 0, 10, 10, None, None, None, None).unwrap();
            let ex = || GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            make(h);
            assert_eq!((ex() & WS_EX_TOOLWINDOW.0 != 0, ex() & WS_EX_APPWINDOW.0 != 0, ex() & WS_EX_TOPMOST.0 != 0), (true, false, true));
            // what the toolkit does when clicks are to go through: every flag anew, without this one
            SetWindowLongPtrW(h, GWL_EXSTYLE, (WS_EX_TOPMOST.0 | WS_EX_TRANSPARENT.0 | WS_EX_APPWINDOW.0) as isize);
            assert_eq!((ex() & WS_EX_TOOLWINDOW.0 != 0, ex() & WS_EX_APPWINDOW.0 != 0, ex() & WS_EX_TRANSPARENT.0 != 0), (true, false, true));
            let _ = DestroyWindow(h);
        }
    }
}

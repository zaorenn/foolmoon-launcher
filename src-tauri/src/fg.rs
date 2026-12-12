//! Remembers which window was in front before the launcher opened, so paste-style actions
//! (snippets, clipboard history, emoji, calculator) land in that app, and window-management
//! commands act on it.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_C, VK_CONTROL, VK_V};
use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetForegroundWindow, GetWindowThreadProcessId, IsWindow, SetForegroundWindow, ShowWindow, GA_ROOT, SW_SHOWMINNOACTIVE};

static PREV: AtomicIsize = AtomicIsize::new(0);

/// Called just before the launcher or notch takes focus. `own` is the launcher's HWND; any
/// window of FoolMoon itself is ignored too, so the remembered app is always someone else's.
pub fn remember(own: isize) {
    let fg = unsafe { GetForegroundWindow() };
    let root = unsafe { GetAncestor(fg, GA_ROOT) };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(root, Some(&mut pid)) };
    if !root.is_invalid() && root.0 as isize != own && pid != std::process::id() {
        PREV.store(root.0 as isize, Ordering::Relaxed);
    }
}

pub fn prev() -> Option<HWND> {
    let h = HWND(PREV.load(Ordering::Relaxed) as _);
    (!h.is_invalid() && unsafe { IsWindow(Some(h)).as_bool() }).then_some(h)
}

/// Brings the remembered window back to the front (after the launcher hid).
pub fn restore() {
    if let Some(h) = prev() {
        activate(h);
    }
}

/// The window in front now.
pub fn front_now() -> HWND {
    unsafe { GetForegroundWindow() }
}

/// Whether one of FoolMoon's own windows (the notch, the launcher) has the keyboard.
pub fn ours_in_front() -> bool {
    let fg = front_now();
    let mut pid = 0u32;
    !fg.is_invalid() && unsafe { GetWindowThreadProcessId(fg, Some(&mut pid)) } != 0 && pid == std::process::id()
}

/// Waits up to `within` for what was just opened to come to the front: a window other than
/// `before` and other than FoolMoon's own. False when none came.
pub fn wait_new_front(before: HWND, within: Duration) -> bool {
    let end = Instant::now() + within;
    while Instant::now() < end {
        let now = front_now();
        if !now.is_invalid() && now != before && !ours_in_front() {
            // a window that has just come up takes a moment before it reads keys
            std::thread::sleep(Duration::from_millis(300));
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// A program started in the background (a model server) must not take the front: when the window
/// in front is no longer `before` but one of that program's (`theirs` says so from its path), it
/// is minimised without being activated and `before` gets the front back. A window the user
/// switched to themselves meanwhile belongs to another program and is left alone.
pub fn put_away(before: HWND, theirs: impl Fn(&str) -> bool) {
    let now = front_now();
    if now.is_invalid() || now == before {
        return;
    }
    let Some(exe) = crate::procs::exe_of_window(now) else { return };
    if !theirs(&exe) {
        return;
    }
    unsafe {
        let _ = ShowWindow(now, SW_SHOWMINNOACTIVE);
    }
    if !before.is_invalid() && unsafe { IsWindow(Some(before)).as_bool() } {
        activate(before);
    }
}

/// Brings a window to the front, also when FoolMoon isn't the app in front: Windows only lets the
/// app in front hand it on, so FoolMoon briefly shares its input.
pub fn activate(h: HWND) {
    unsafe {
        let fg_thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let me = GetCurrentThreadId();
        let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool();
        let _ = SetForegroundWindow(h);
        if attached {
            let _ = AttachThreadInput(me, fg_thread, false);
        }
    }
}

/// Copies the selection in the app in front and gives it back, leaving the clipboard as it was
/// and out of clipboard history. None when the app copied nothing, which is what an app with no
/// selection does.
pub fn selection() -> Option<String> {
    use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
    let before = crate::clipboard::Saved::take();
    let seq = unsafe { GetClipboardSequenceNumber() };
    crate::clipboard::quiet(1500);
    send_copy();
    let t0 = std::time::Instant::now();
    while unsafe { GetClipboardSequenceNumber() } == seq && t0.elapsed() < std::time::Duration::from_millis(700) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    if unsafe { GetClipboardSequenceNumber() } == seq {
        return None;
    }
    std::thread::sleep(std::time::Duration::from_millis(40));
    let got = crate::snippets::clipboard_text();
    // what was copied before comes back whole: a picture or files too, and an empty clipboard stays empty
    if let Some(b) = before {
        b.put_back();
    }
    got.filter(|g| !g.trim().is_empty()).map(|g| g.chars().take(12_000).collect())
}

/// Shift, Ctrl, Alt or a Windows key is down.
pub(crate) fn modifiers_held() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LWIN, VK_MENU, VK_RWIN, VK_SHIFT};
    [VK_SHIFT, VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } as u16 & 0x8000 != 0)
}

/// Waits while `held` says so, for at most `limit`. Whether it ended in time.
pub(crate) fn wait_while(held: impl Fn() -> bool, limit: std::time::Duration) -> bool {
    let t0 = std::time::Instant::now();
    while held() {
        if t0.elapsed() >= limit {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    true
}

pub fn send_paste() {
    send_ctrl(VK_V);
}

/// Ctrl+C in the app in front.
pub fn send_copy() {
    send_ctrl(VK_C);
}

fn send_ctrl(key: VIRTUAL_KEY) {
    // A shortcut that started this (AI on Selected Text on Ctrl+Shift+A, say) is often still held:
    // Ctrl+C sent under it reached the app as Ctrl+Shift+C (Chrome's element picker) or, with Alt,
    // as AltGr+C, which types a character. Its keys are waited out instead of released for the
    // user, since a lone Alt or Win let go opens a menu or Start.
    wait_while(modifiers_held, std::time::Duration::from_millis(1000));
    let k = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 } },
    };
    let v = [k(VK_CONTROL, false), k(key, false), k(key, true), k(VK_CONTROL, true)];
    unsafe { SendInput(&v, std::mem::size_of::<INPUT>() as i32) };
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::time::Duration;

    #[test]
    fn keys_still_held_are_waited_out_but_not_for_ever() {
        // let go after a few looks
        let looks = Cell::new(0);
        assert!(wait_while(|| { looks.set(looks.get() + 1); looks.get() < 4 }, Duration::from_secs(2)));
        assert_eq!(looks.get(), 4);
        // never let go: it goes ahead after the limit
        let t0 = std::time::Instant::now();
        assert!(!wait_while(|| true, Duration::from_millis(100)));
        assert!(t0.elapsed() < Duration::from_millis(400));
        // nothing held: no wait at all
        let t0 = std::time::Instant::now();
        assert!(wait_while(|| false, Duration::from_secs(5)));
        assert!(t0.elapsed() < Duration::from_millis(20));
    }
}

//! One notch for the two: while MoonBrowser fills the main screen, its own notch gives way to this one, which then says the site and has
//! its buttons. The browser writes what its tab shows (the shared `site.json`, without the name of a private page); the flag
//! `launcherSite` tells it whether there is a notch here to take it.

use crate::Lock;
use serde::Deserialize;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, GA_ROOT, GetAncestor, GetWindowThreadProcessId, IsIconic, IsZoomed, WindowFromPoint};

pub const FILE: &str = "site.json";
const FLAG: &str = "launcherSite";

#[derive(Deserialize, Clone, Default)]
#[serde(default)]
struct Window {
    hwnd: isize,
    pid: u32,
}
static AT: Mutex<Option<Window>> = Mutex::new(None);

/// What the browser wrote last, for the page; its window is kept here.
pub fn read() -> serde_json::Value {
    let v: serde_json::Value = foolmoon_core::shared::read(&foolmoon_core::shared::path(FILE)).unwrap_or_default();
    *AT.guard() = serde_json::from_value::<Window>(v.clone()).ok().filter(|w| w.hwnd != 0);
    v
}

/// Whether that browser is what lies under the notch. `notch`: where the notch's window is; its scale.
pub fn under(notch: RECT, scale: f64) -> bool {
    static WAS: AtomicBool = AtomicBool::new(false);
    let Some(w) = AT.guard().clone() else { return false };
    let h = HWND(w.hwnd as *mut _);
    let pid = |h: HWND| {
        let mut p = 0u32;
        unsafe { GetWindowThreadProcessId(h, Some(&mut p)) };
        p
    };
    // (a browser that ended without a word: its window's number may be somebody else's by now)
    if pid(h) != w.pid || unsafe { !IsZoomed(h).as_bool() || IsIconic(h).as_bool() } {
        return false;
    }
    let seen = unsafe { GetAncestor(WindowFromPoint(POINT { x: (notch.left + notch.right) / 2, y: notch.top + (56.0 * scale) as i32 }), GA_ROOT) };
    // (the notch itself, open over that place, hides nothing)
    if pid(seen) != std::process::id() {
        WAS.store(seen == h, Ordering::Relaxed);
    }
    WAS.load(Ordering::Relaxed)
}

/// Whether this notch hangs where the browser's would, and takes its place.
pub fn mine(on: bool) {
    static LAST: AtomicU8 = AtomicU8::new(0);
    let code = if on { 2 } else { 1 };
    if LAST.swap(code, Ordering::Relaxed) != code {
        let _ = foolmoon_core::shared::set_flag(FLAG, on);
    }
}

#[tauri::command]
pub fn site_mine(on: bool) {
    mine(on);
}
#[tauri::command]
pub fn site_now() -> serde_json::Value {
    read()
}
/// Its buttons: back, reload, and the address to write in.
#[tauri::command]
pub async fn site_do(word: String) -> bool {
    if !["back", "reload", "address"].contains(&word.as_str()) {
        return false;
    }
    let pid = AT.guard().as_ref().map_or(0, |w| w.pid);
    let _ = unsafe { AllowSetForegroundWindow(pid) };
    tauri::async_runtime::spawn_blocking(move || crate::shell::browser_ask(&format!("do\t{word}\t"), std::time::Duration::from_millis(1500)).is_ok_and(|a| a.trim() == "true")).await.unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_that_is_gone_has_no_say() {
        let at = RECT { left: 0, top: 0, right: 100, bottom: 100 };
        *AT.guard() = None;
        assert!(!under(at, 1.0));
        *AT.guard() = Some(Window { hwnd: 0x7fff_fff0, pid: 4 });
        assert!(!under(at, 1.0));
        *AT.guard() = None;
    }
}

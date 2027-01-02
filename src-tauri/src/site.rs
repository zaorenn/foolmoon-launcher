//! A MoonBrowser that fills the main screen has a notch of its own where this one hangs: this one steps aside for it, and is back when the
//! browser is smaller, gone or behind another window. The browser marks its window while that is so; the flag `launcherSite` tells it
//! whether there is a notch here that does so, or it would keep room for two.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{GA_ROOT, GetAncestor, GetPropW, GetWindowThreadProcessId, IsZoomed, WindowFromPoint};
use windows::core::w;

/// 0: not said yet. 1: no notch hangs there. 2: one does.
static MINE: AtomicU8 = AtomicU8::new(0);

/// Whether such a browser is what lies under the notch. `notch`: where the notch's window is; its scale.
pub fn under(notch: RECT, scale: f64) -> bool {
    static WAS: AtomicBool = AtomicBool::new(false);
    if MINE.load(Ordering::Relaxed) != 2 {
        return false;
    }
    unsafe {
        let h = GetAncestor(WindowFromPoint(POINT { x: (notch.left + notch.right) / 2, y: notch.top + (56.0 * scale) as i32 }), GA_ROOT);
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        // (the notch itself, open over that place, hides nothing)
        if pid != std::process::id() {
            WAS.store(IsZoomed(h).as_bool() && !GetPropW(h, w!("FoolMoon.Notch")).is_invalid(), Ordering::Relaxed);
        }
    }
    WAS.load(Ordering::Relaxed)
}

/// Whether this notch hangs where the browser's does.
#[tauri::command]
pub fn site_mine(on: bool) {
    let code = if on { 2 } else { 1 };
    if MINE.swap(code, Ordering::Relaxed) != code {
        let _ = foolmoon_core::shared::set_flag("launcherSite", on);
    }
}

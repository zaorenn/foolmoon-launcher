//! FoolMoon's icon in the notification area: a click opens the launcher, the menu reaches the
//! settings and quits. Windows 11 tucks new icons into the overflow, so the icon is pinned to
//! the visible part of the taskbar once Windows has recorded it.

use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Wry};

/// The menu's "Listen for Hey Moon" tick, kept in step with the setting.
static WAKE: OnceLock<CheckMenuItem<Wry>> = OnceLock::new();
/// The menu's keyboard tick: the hook's kill switch.
static HOOK: OnceLock<CheckMenuItem<Wry>> = OnceLock::new();

/// Ticks or unticks the keyboard item after the hook was switched anywhere.
pub fn show_hook(on: bool) {
    if let Some(h) = HOOK.get() {
        let _ = h.set_checked(on);
    }
}

/// Ticks or unticks "Listen for Hey Moon" after the wake word was switched anywhere.
pub fn show_wake(on: bool) {
    if let Some(w) = WAKE.get() {
        let _ = w.set_checked(on);
    }
}

pub fn start(app: &AppHandle) {
    let build = || -> tauri::Result<()> {
        let tr = crate::tools::tr();
        let open = MenuItem::with_id(app, "open", "FoolMoon", true, None::<&str>)?;
        let wake = CheckMenuItem::with_id(app, "wake", if tr { "“Hey Moon” dinlensin" } else { "Listen for “Hey Moon”" }, true, crate::settings::stored().wake_word, None::<&str>)?;
        let hook = CheckMenuItem::with_id(app, "hook", if tr { "Windows tuşu ve klavye kısayolları" } else { "Windows key and keyboard shortcuts" }, true, !crate::settings::stored().hook_off, Some("Ctrl+Alt+Shift+F12"))?;
        let apps = MenuItem::with_id(app, "apps", if tr { "Uygulamalar" } else { "Apps" }, true, None::<&str>)?;
        let settings = MenuItem::with_id(app, "settings", if tr { "Ayarlar" } else { "Settings" }, true, None::<&str>)?;
        let quit = MenuItem::with_id(app, "quit", if tr { "Çık" } else { "Quit" }, true, None::<&str>)?;
        let sep = PredefinedMenuItem::separator(app)?;
        let menu = Menu::with_items(app, &[&open, &apps, &wake, &hook, &settings, &sep, &quit])?;
        let _ = WAKE.set(wake);
        let _ = HOOK.set(hook);
        let mut b = TrayIconBuilder::with_id("main").tooltip("FoolMoon").menu(&menu).show_menu_on_left_click(false);
        if let Some(icon) = app.default_window_icon() {
            b = b.icon(icon.clone());
        }
        b.on_menu_event(|app, e| match e.id.as_ref() {
            "open" => crate::toggle_launcher(app),
            "apps" => crate::run_command(app, "apps"),
            "settings" => {
                // Building a window on the event-loop thread would deadlock on Windows.
                let a = app.clone();
                tauri::async_runtime::spawn(async move {
                    let _ = crate::open_settings(&a, None);
                });
            }
            "wake" => {
                std::thread::spawn(crate::wake::toggle);
            }
            "hook" => {
                let off = !crate::settings::stored().hook_off;
                std::thread::spawn(move || crate::winkey::kill_switch(off));
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|t, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                // A double click, as Windows users give a tray icon, comes as two clicks: the
                // second one opens, it does not close what the first one opened.
                if second_click() {
                    let app = t.app_handle();
                    if !app.get_webview_window("launcher").is_some_and(|w| w.is_visible().unwrap_or(false)) {
                        crate::toggle_launcher(app);
                    }
                } else {
                    crate::toggle_launcher(t.app_handle());
                }
            }
        })
        .build(app)?;
        Ok(())
    };
    if let Err(e) = build() {
        crate::logs::write("foolmoon", &format!("tray: {e}"));
        return;
    }
    std::thread::spawn(|| {
        // Windows writes the icon's entry a moment after it first appears.
        for wait in [2, 8, 30] {
            std::thread::sleep(std::time::Duration::from_secs(wait));
            if promote() {
                break;
            }
        }
    });
}

/// Sets IsPromoted on this executable's entry under HKCU\Control Panel\NotifyIconSettings, which
/// is the switch behind "Other system tray icons" in Settings. Returns true once the entry exists.
fn promote() -> bool {
    use windows::core::{w, PCWSTR};
    use windows::Win32::System::Registry::{
        RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_DWORD,
        RRF_RT_REG_DWORD, RRF_RT_REG_SZ,
    };
    let Ok(exe) = std::env::current_exe() else { return false };
    let exe = exe.to_string_lossy().to_lowercase();
    let mut found = false;
    unsafe {
        let mut root = HKEY::default();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w!("Control Panel\\NotifyIconSettings"), Some(0), KEY_READ, &mut root).is_err() {
            return false;
        }
        let mut i = 0;
        loop {
            let mut name = [0u16; 64];
            let mut len = name.len() as u32;
            if RegEnumKeyExW(root, i, Some(windows::core::PWSTR(name.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            i += 1;
            let sub = PCWSTR(name.as_ptr());
            let mut buf = [0u16; 520];
            let mut size = (buf.len() * 2) as u32;
            if RegGetValueW(root, sub, w!("ExecutablePath"), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut size)).is_err() {
                continue;
            }
            let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            if String::from_utf16_lossy(&buf[..n]).to_lowercase() != exe {
                continue;
            }
            found = true;
            // The user's own choice in Settings wins: only pin an icon Windows has not been told about.
            let mut v = 0u32;
            let mut vs = 4u32;
            if RegGetValueW(root, sub, w!("IsPromoted"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut vs)).is_ok() {
                continue;
            }
            let mut k = HKEY::default();
            if RegOpenKeyExW(root, sub, Some(0), KEY_SET_VALUE, &mut k).is_ok() {
                let one = 1u32.to_le_bytes();
                let _ = RegSetValueExW(k, w!("IsPromoted"), Some(0), REG_DWORD, Some(&one));
                let _ = RegCloseKey(k);
            }
        }
        let _ = RegCloseKey(root);
    }
    found
}

/// This click on the tray icon is the second of a double click (within the double-click time).
fn second_click() -> bool {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let gap = Duration::from_millis(u64::from(unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetDoubleClickTime() }).clamp(200, 900));
    let now = Instant::now();
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let second = last.is_some_and(|t| now.duration_since(t) < gap);
    // a third click starts a new pair
    *last = if second { None } else { Some(now) };
    second
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_double_click_is_told_from_single_clicks() {
        assert!(!super::second_click(), "a first click toggles");
        assert!(super::second_click(), "its quick second click only opens");
        assert!(!super::second_click(), "a third click starts a new pair");
    }
}

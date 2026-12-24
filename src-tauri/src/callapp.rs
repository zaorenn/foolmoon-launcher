//! MoonCall and MoonPlay as apps of their own to Windows, although they run in FoolMoon: their windows have their own button and picture
//! on the taskbar, a pin on one opens it, and the Start menu's entries (made by the installer, with the same ids) start
//! `FoolMoon.exe --call` and `--play`.

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, PROPERTYKEY, WPARAM};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand, PKEY_AppUserModel_RelaunchDisplayNameResource, PKEY_AppUserModel_RelaunchIconResource};
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, LoadImageW, SendMessageW, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_LOADFROMFILE, SM_CXICON, SM_CXSMICON, WM_SETICON};

pub struct App {
    /// Also on the shortcut (installer-hooks.nsh).
    id: &'static str,
    name: &'static str,
    icon: &'static str,
    pub arg: &'static str,
    /// The word `run_command` knows it by.
    pub word: &'static str,
}
pub const CALL: App = App { id: "FoolMoon.MoonCall", name: "MoonCall", icon: "mooncall.ico", arg: "--call", word: "call" };
pub const PLAY: App = App { id: "FoolMoon.MoonPlay", name: "MoonPlay", icon: "moonplay.ico", arg: "--play", word: "play" };

/// What a pin on the taskbar runs and wears. Pure.
fn relaunch(a: &App, exe: &std::path::Path) -> (String, String) {
    (format!("\"{}\" {}", exe.display(), a.arg), format!("{},0", exe.with_file_name(a.icon).display()))
}

pub fn dress(w: &tauri::WebviewWindow, a: &App) {
    let (Ok(h), Ok(exe)) = (w.hwnd(), std::env::current_exe()) else { return };
    let h = HWND(h.0 as _);
    let (run, icon) = relaunch(a, &exe);
    // the id comes last: Windows reads the rest when it sees that one
    let all: [(&PROPERTYKEY, &str); 4] = [(&PKEY_AppUserModel_RelaunchCommand, &run), (&PKEY_AppUserModel_RelaunchDisplayNameResource, a.name), (&PKEY_AppUserModel_RelaunchIconResource, &icon), (&PKEY_AppUserModel_ID, a.id)];
    let done = unsafe { SHGetPropertyStoreForWindow::<IPropertyStore>(h) }.and_then(|s| all.iter().try_for_each(|(k, v)| unsafe { s.SetValue(*k, &PROPVARIANT::from(*v)) }));
    if let Err(e) = done {
        crate::logs::write("call", &format!("{}: window id: {e}", a.name));
    }
    let file = HSTRING::from(exe.with_file_name(a.icon).as_os_str());
    for (kind, size) in [(ICON_BIG, SM_CXICON), (ICON_SMALL, SM_CXSMICON)] {
        unsafe {
            let n = GetSystemMetrics(size);
            // (they live as long as the program: the window may be made again)
            if let Ok(i) = LoadImageW(None, PCWSTR(file.as_ptr()), IMAGE_ICON, n, n, LR_LOADFROMFILE) {
                SendMessageW(h, WM_SETICON, Some(WPARAM(kind as usize)), Some(LPARAM(i.0 as isize)));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_pin_opens_mooncall_and_not_the_launcher() {
        let (run, icon) = super::relaunch(&super::CALL, std::path::Path::new(r"C:\Some Where\FoolMoon.exe"));
        assert_eq!(run, r#""C:\Some Where\FoolMoon.exe" --call"#);
        assert_eq!(icon, r"C:\Some Where\mooncall.ico,0");
    }
}

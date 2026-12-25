//! MoonCall and MoonPlay as apps of their own to Windows, although they run in FoolMoon: their windows have their own button and picture
//! on the taskbar, a pin on one opens it, and the Start menu's entries (made by the installer, with the same ids) start
//! `FoolMoon.exe --call` and `--play`.

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, PROPERTYKEY, WPARAM};
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_AppUserModel_RelaunchCommand, PKEY_AppUserModel_RelaunchDisplayNameResource, PKEY_AppUserModel_RelaunchIconResource};
use windows::core::Interface;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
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

fn link(a: &App) -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|d| std::path::PathBuf::from(d).join("Microsoft\\Windows\\Start Menu\\Programs").join(format!("{}.lnk", a.name)))
}
fn of(id: &str) -> Option<&'static App> {
    [&CALL, &PLAY].into_iter().find(|a| a.name.eq_ignore_ascii_case(id))
}
/// Writes a shortcut that starts the app and belongs to its window on the taskbar.
fn write(a: &App, exe: &std::path::Path, at: &std::path::Path) -> windows::core::Result<()> {
    let _com = crate::com::Com::sta();
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&HSTRING::from(exe.as_os_str()))?;
        l.SetArguments(&HSTRING::from(a.arg))?;
        l.SetIconLocation(&HSTRING::from(exe.with_file_name(a.icon).as_os_str()), 0)?;
        let s: IPropertyStore = l.cast()?;
        s.SetValue(&PKEY_AppUserModel_ID, &PROPVARIANT::from(a.id))?;
        s.Commit()?;
        // (by name, not in passing: what a last expression makes is let go only after COM is closed above it)
        let f: IPersistFile = l.cast()?;
        let done = f.Save(&HSTRING::from(at.as_os_str()), true);
        drop((f, s, l));
        done
    }
}

/// Which of the two have their entry in the Start menu.
#[tauri::command]
pub fn own_apps() -> Vec<String> {
    [&CALL, &PLAY].into_iter().filter(|a| link(a).is_some_and(|p| p.is_file())).map(|a| a.name.to_lowercase()).collect()
}
/// Puts one in the Start menu, or takes it out again.
#[tauri::command]
pub async fn own_app_link(id: String, on: bool) -> Result<(), String> {
    let a = of(&id).ok_or("?")?;
    let at = link(a).ok_or("?")?;
    if !on {
        return if at.is_file() { std::fs::remove_file(at).map_err(|e| e.to_string()) } else { Ok(()) };
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || write(a, &exe, &at)).await.map_err(|e| e.to_string())?.map_err(|e| e.message())
}

#[cfg(test)]
mod tests {
    #[test]
    fn its_shortcut_is_a_whole_one() {
        let at = std::env::temp_dir().join(format!("moonplay-{}.lnk", std::process::id()));
        super::write(&super::PLAY, &std::env::current_exe().unwrap(), &at).unwrap();
        let b = std::fs::read(&at).unwrap();
        std::fs::remove_file(&at).unwrap();
        let has = |s: &str| { let w: Vec<u8> = s.encode_utf16().flat_map(u16::to_le_bytes).collect(); b.windows(w.len()).any(|x| x == w) };
        assert!(has("--play") && has("moonplay.ico") && has("FoolMoon.MoonPlay"));
        assert!(super::of("moonplay").is_some() && super::of("other").is_none());
    }


    #[test]
    fn a_pin_opens_mooncall_and_not_the_launcher() {
        let (run, icon) = super::relaunch(&super::CALL, std::path::Path::new(r"C:\Some Where\FoolMoon.exe"));
        assert_eq!(run, r#""C:\Some Where\FoolMoon.exe" --call"#);
        assert_eq!(icon, r"C:\Some Where\mooncall.ico,0");
    }
}

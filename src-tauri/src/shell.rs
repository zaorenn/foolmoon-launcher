//! Opening things the way Explorer does: URLs in the default browser, files with their app,
//! Start-menu apps by AppID, optionally as administrator.

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// `verb` is "open" or "runas". Returns an error text when Windows refuses (ShellExecute
/// returns a value of 32 or less on failure).
pub fn open(target: &str, verb: &str) -> Result<(), String> {
    if crate::veil::outward(target) {
        crate::veil::shut()?;
    }
    let t = HSTRING::from(target);
    let v = HSTRING::from(verb);
    let r = unsafe { ShellExecuteW(None, &v, &t, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    let code = r.0 as isize;
    if code > 32 {
        Ok(())
    } else {
        Err(format!("open failed ({code}): {target}"))
    }
}

pub const BROWSER_PIPE: &str = r"\\.\pipe\FoolMoon.Browser";

/// Finds MoonBrowser's executable when installed on this PC.
pub fn moonbrowser_exe() -> Option<std::path::PathBuf> {
    let said = foolmoon_core::apps::find("moonbrowser")
        .map(|a| std::path::PathBuf::from(a.exe))
        .filter(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case("moonbrowser.exe")));
    let local = std::env::var_os("LOCALAPPDATA")
        .map(|d| std::path::PathBuf::from(d).join("FoolMoon").join("MoonBrowser").join("moonbrowser.exe"));
    said.into_iter().chain(local).find(|p| p.is_file())
}

/// Sends a line to MoonBrowser's bridge pipe with a short timeout.
pub fn browser_ask(line: &str, timeout: std::time::Duration) -> std::io::Result<String> {
    crate::veil::shut().map_err(std::io::Error::other)?;
    foolmoon_core::pipe::ask(BROWSER_PIPE, line, timeout)
}

/// Opens a web address using Windows' default browser handler.
pub fn open_web(target: &str) -> Result<(), String> {
    open(target.trim(), "open")
}

pub fn app(id: &str, admin: bool) -> Result<(), String> {
    open(&format!("shell:AppsFolder\\{id}"), if admin { "runas" } else { "open" })
}

/// Opens the folder a file is in with the file selected, reusing an Explorer window that already
/// shows that folder. `explorer /select,<path>` split a name with a comma in it ("Invoice 1,2.pdf")
/// at the comma and opened another folder, usually Documents.
pub fn reveal(path: &std::path::Path) -> Result<(), String> {
    use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems};
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
    let _com = crate::com::Com::sta();
    unsafe {
        let pidl = ILCreateFromPathW(&HSTRING::from(path.as_os_str()));
        if pidl.is_null() {
            return Err(format!("not found: {}", path.display()));
        }
        // Explorer opens the window, not us: let it come to the front
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let r = SHOpenFolderAndSelectItems(pidl, None, 0);
        ILFree(Some(pidl));
        r.map_err(|e| e.message())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_file_that_is_not_there_is_said_so_and_opens_nothing() {
        let e = super::reveal(std::path::Path::new(r"C:\fm-no-such-folder-1f3a\Invoice 1,2.pdf")).unwrap_err();
        assert!(e.contains("not found"), "{e}");
    }
}

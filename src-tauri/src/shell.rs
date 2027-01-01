//! Opening things the way Explorer does: URLs in the default browser, files with their app,
//! Start-menu apps by AppID, optionally as administrator.

use windows::core::{HSTRING, PCWSTR};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

/// While Windows opens something for the main thread, that thread handles what else comes to it. A page's window made there, in the
/// middle of another page's command, waits for an answer that cannot come: everything stood still, the launcher open on the screen
/// (2027-01-01). So the main thread never waits for Windows; a command that wants to say what went wrong is `command(async)`.
fn aside(f: impl FnOnce() -> Result<(), String> + Send + 'static) -> Result<(), String> {
    if std::thread::current().name() != Some("main") {
        return f();
    }
    std::thread::spawn(move || {
        if let Err(e) = f() {
            crate::logs::write("foolmoon", &e);
        }
    });
    Ok(())
}

/// `verb` is "open" or "runas". Returns an error text when Windows refuses (ShellExecute
/// returns a value of 32 or less on failure).
pub fn open(target: &str, verb: &str) -> Result<(), String> {
    open_with(target, "", verb)
}

/// The same with words for the program.
pub fn open_with(target: &str, args: &str, verb: &str) -> Result<(), String> {
    if crate::veil::outward(target) {
        crate::veil::shut()?;
    }
    let (target, t, a, v) = (target.to_string(), HSTRING::from(target), HSTRING::from(args), HSTRING::from(verb));
    aside(move || {
        let r = unsafe { ShellExecuteW(None, &v, &t, &a, PCWSTR::null(), SW_SHOWNORMAL) };
        let code = r.0 as isize;
        if code > 32 { Ok(()) } else { Err(format!("open failed ({code}): {target}")) }
    })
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

/// Starts an app from the Start menu. One from the Store is sometimes refused on the ordinary way ("access denied"): Windows has
/// another door for those.
pub fn app(id: &str, admin: bool) -> Result<(), String> {
    let id = id.to_string();
    aside(move || app_now(&id, admin))
}
fn app_now(id: &str, admin: bool) -> Result<(), String> {
    use windows::Win32::Foundation::{GetLastError, ERROR_CANCELLED};
    let r = open(&format!("shell:AppsFolder\\{id}"), if admin { "runas" } else { "open" });
    let Err(e) = r else { return Ok(()) };
    // "No" to Windows' question is an answer and no fault
    if admin && unsafe { GetLastError() } == ERROR_CANCELLED {
        return Ok(());
    }
    if admin || !id.contains('!') {
        return Err(e);
    }
    store_app(id).map_err(|why| {
        crate::logs::write("foolmoon", &format!("{e}; then {why}"));
        crate::tools::t("Windows bu uygulamayı açmadı.", "Windows did not open this app.")
    })
}
fn store_app(id: &str) -> Result<(), String> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER};
    use windows::Win32::UI::Shell::{ApplicationActivationManager, IApplicationActivationManager, AO_NONE};
    let _com = crate::com::Com::sta();
    unsafe {
        let door: IApplicationActivationManager = CoCreateInstance(&ApplicationActivationManager, None, CLSCTX_LOCAL_SERVER).map_err(|e| e.to_string())?;
        door.ActivateApplication(&HSTRING::from(id), PCWSTR::null(), AO_NONE).map(|_| ()).map_err(|e| e.to_string())
    }
}

/// Opens the folder a file is in with the file selected, reusing an Explorer window that already
/// shows that folder. `explorer /select,<path>` split a name with a comma in it ("Invoice 1,2.pdf")
/// at the comma and opened another folder, usually Documents.
pub fn reveal(path: &std::path::Path) -> Result<(), String> {
    let path = path.to_path_buf();
    aside(move || reveal_now(&path))
}
fn reveal_now(path: &std::path::Path) -> Result<(), String> {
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
    fn the_main_thread_never_waits_for_windows() {
        let on = |name: &str| {
            std::thread::Builder::new()
                .name(name.into())
                .spawn(|| {
                    let (tx, rx) = std::sync::mpsc::channel();
                    let said = super::aside(move || {
                        tx.send(std::thread::current().id()).unwrap();
                        Err("no".into())
                    });
                    (said, rx.recv().unwrap() == std::thread::current().id())
                })
                .unwrap()
                .join()
                .unwrap()
        };
        assert_eq!(on("main"), (Ok(()), false));
        assert_eq!(on("other"), (Err("no".into()), true));
    }

    #[test]
    fn a_file_that_is_not_there_is_said_so_and_opens_nothing() {
        let e = super::reveal(std::path::Path::new(r"C:\fm-no-such-folder-1f3a\Invoice 1,2.pdf")).unwrap_err();
        assert!(e.contains("not found"), "{e}");
    }
}

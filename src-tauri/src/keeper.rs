//! Brings FoolMoon back after a crash. A second, sleeping copy of foolmoon.exe (`--keep <pid>`) waits for the first to end; it
//! makes no window, reads no settings and does nothing until then. An ordinary end (quitting, an update, Task Manager) ends it
//! too. A crash is written to crashes.json and FoolMoon starts again. Three crashes in ten minutes and it stays down, and the
//! keys FoolMoon had taken (Win, Ctrl+Shift+Esc) go back to Windows, which a crash would otherwise leave dead.
//!
//! From the second crash on it starts plain: without widgets, the pet and the wake word, and the notch says so. What the user set is not touched; the next start by hand is an ordinary one.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

const KEEP: &str = "--keep";
const BACK: &str = "--back-from-crash";
/// Crashes closer together than this belong to one trouble.
const SPAN_MS: u64 = 10 * 60_000;
/// So many of them in that time and starting again is no help.
const MOST: usize = 3;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Crash {
    pub at: u64,
    pub code: u32,
    /// The module and the place in it, when the crash let that be written.
    #[serde(default)]
    pub place: String,
    #[serde(default)]
    pub version: String,
}

/// Started without what is not needed, after more than one crash.
static PLAIN: AtomicBool = AtomicBool::new(false);
pub fn plain() -> bool {
    PLAIN.load(Ordering::Relaxed)
}

fn file() -> PathBuf {
    crate::logs::dir().join("crashes.json")
}
fn place_file() -> PathBuf {
    crate::logs::dir().join("crash-place.txt")
}

/// Whether a program that ended with this code crashed. Windows ends programs at sign-out with codes of the same kind, and
/// Task Manager or an installer with 1. 101 is a panic on the main thread. Pure.
fn crashed(code: u32) -> bool {
    const CTRL_C: u32 = 0xC000_013A;
    const DLL_INIT_FAILED: u32 = 0xC000_0142;
    code >= 0xC000_0000 && !matches!(code, CTRL_C | DLL_INIT_FAILED) || matches!(code, 0x8000_0003 | 101)
}

/// How many of the crashes belong to the trouble at `now`. Pure.
fn lately(all: &[Crash], now: u64) -> usize {
    all.iter().filter(|c| c.at + SPAN_MS > now && c.at <= now).count()
}

fn name_of(code: u32) -> &'static str {
    match code {
        0xC000_0005 => "access violation",
        0xC000_0374 => "heap corruption",
        0xC000_0409 => "stopped itself",
        0xC000_00FD => "stack overflow",
        0xC000_001D => "illegal instruction",
        101 => "panic",
        _ => "crash",
    }
}

/// The copy that waits. None when this start is not one.
pub fn from_args(args: &[String]) -> Option<()> {
    let pid = args.iter().position(|a| a == KEEP).and_then(|i| args.get(i + 1))?.parse().ok()?;
    keep(pid);
    Some(())
}

fn keep(pid: u32) {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, OpenProcess, SetProcessWorkingSetSize, WaitForSingleObject, GetCurrentProcess, INFINITE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE};
    let mut code = 0u32;
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return };
        // it sleeps from here on; what starting read is not needed in memory
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        WaitForSingleObject(h, INFINITE);
        let _ = GetExitCodeProcess(h, &mut code);
        let _ = CloseHandle(h);
    }
    if !crashed(code) {
        return;
    }
    let now = crate::notes::now();
    let mut all: Vec<Crash> = crate::store::read(&file()).unwrap_or_default();
    let place = std::fs::read_to_string(place_file()).unwrap_or_default();
    let _ = std::fs::remove_file(place_file());
    all.push(Crash { at: now, code, place: place.trim().chars().take(200).collect(), version: env!("CARGO_PKG_VERSION").into() });
    let over = all.len().saturating_sub(20);
    all.drain(..over);
    if let Ok(b) = serde_json::to_vec_pretty(&all) {
        let _ = crate::store::write(&file(), &b);
    }
    let c = all.last().cloned().unwrap_or_default();
    let n = lately(&all, now);
    crate::logs::write("foolmoon", &format!("FoolMoon crashed: {} ({:#010x}) {}; {n} in ten minutes", name_of(code), code, c.place));
    if n >= MOST {
        crate::logs::write("foolmoon", "not started again: it keeps crashing");
        for flag in ["launcherWinKey", "launcherNotch", "launcherSite", "launcherTaskKey"] {
            let _ = foolmoon_core::shared::set_flag(flag, false);
        }
        return;
    }
    // Windows lets go of the crashed one's windows, its hook and its place as the only copy
    std::thread::sleep(std::time::Duration::from_millis(700));
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).arg(BACK).arg(n.to_string()).spawn();
    }
}

/// Starts the copy that waits, and notes where a crash happened while it still can be told. For the running FoolMoon.
#[cfg_attr(debug_assertions, allow(dead_code))]
pub fn start(args: &[String]) {
    if let Some(n) = args.iter().position(|a| a == BACK).and_then(|i| args.get(i + 1)).and_then(|n| n.parse::<usize>().ok()) {
        PLAIN.store(n >= 2, Ordering::Relaxed);
    }
    let _ = std::fs::remove_file(place_file());
    unsafe {
        windows::Win32::System::Diagnostics::Debug::SetUnhandledExceptionFilter(Some(note_place));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Err(e) = std::process::Command::new(exe).arg(KEEP).arg(std::process::id().to_string()).spawn() {
            crate::logs::write("foolmoon", &format!("nobody watches for a crash: {e}"));
        }
    }
}

/// Says in the notch that FoolMoon came back, once its page listens.
pub fn tell(app: &tauri::AppHandle, args: &[String]) {
    if !args.iter().any(|a| a == BACK) {
        return;
    }
    let app = app.clone();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(4));
        let tr = crate::updater::tr();
        let (title, text) = match (plain(), tr) {
            (false, true) => ("Kendini toparladı", "FoolMoon beklenmedik şekilde kapandı ve yeniden açıldı. Ne olduğu günlükte yazıyor."),
            (false, false) => ("Back on its feet", "FoolMoon closed unexpectedly and started again. What happened is in the log."),
            (true, true) => ("Sade açıldı", "Arka arkaya kapandığı için widget'lar, maskot ve sesle uyandırma bu sefer kapalı. FoolMoon'u kapatıp açınca geri gelirler."),
            (true, false) => ("Started plain", "It closed several times in a row, so widgets, the pet and the wake word are off this time. They return when you restart FoolMoon."),
        };
        crate::messages::own(&app, title, text);
    });
}

/// Runs inside the crash, on the thread it happened on: no allocation beyond what a small write needs, and Windows' own
/// handling goes on after it.
#[cfg_attr(debug_assertions, allow(dead_code))]
unsafe extern "system" fn note_place(info: *const windows::Win32::System::Diagnostics::Debug::EXCEPTION_POINTERS) -> i32 {
    use windows::Win32::Foundation::HMODULE;
    use windows::Win32::System::LibraryLoader::{GetModuleFileNameW, GetModuleHandleExW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT};
    const CONTINUE_SEARCH: i32 = 0;
    static ONCE: AtomicBool = AtomicBool::new(false);
    if ONCE.swap(true, Ordering::SeqCst) || info.is_null() || (*info).ExceptionRecord.is_null() {
        return CONTINUE_SEARCH;
    }
    let at = (*(*info).ExceptionRecord).ExceptionAddress as usize;
    let mut m = HMODULE::default();
    let mut name = [0u16; 260];
    let mut len = 0;
    if GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, windows::core::PCWSTR(at as *const u16), &mut m).is_ok() {
        len = GetModuleFileNameW(Some(m), &mut name) as usize;
    }
    let path = String::from_utf16_lossy(&name[..len]);
    let module = path.rsplit('\\').next().unwrap_or("");
    let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
    let _ = std::fs::write(place_file(), format!("in {}+{:#x}, thread '{thread}'", if module.is_empty() { "?" } else { module }, at.wrapping_sub(m.0 as usize)));
    CONTINUE_SEARCH
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_crash_brings_it_back() {
        for code in [0xC000_0005, 0xC000_0374, 0xC000_0409, 0xC000_00FD, 0x8000_0003, 101] {
            assert!(crashed(code), "{code:#x}");
        }
        // quit, Task Manager and the installer, sign-out
        for code in [0, 1, 2, 0xC000_013A, 0xC000_0142, 0x4001_0004] {
            assert!(!crashed(code), "{code:#x}");
        }
    }

    #[test]
    fn crashes_long_ago_do_not_count() {
        let c = |at| Crash { at, ..Default::default() };
        let now = 100 * 60_000;
        assert_eq!(lately(&[c(1), c(now - SPAN_MS - 1), c(now - 5000), c(now)], now), 2);
        assert_eq!(lately(&[c(now + 60_000)], now), 0, "a clock set back does not keep it down");
    }

    #[test]
    fn an_ordinary_start_is_not_the_waiting_copy() {
        let a = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(from_args(&a(&["foolmoon.exe", "--apps"])).is_none());
        assert!(from_args(&a(&["foolmoon.exe", KEEP])).is_none());
        // a program that is not there any more: nothing to wait for
        assert!(from_args(&a(&["foolmoon.exe", KEEP, "4294967290"])).is_some());
    }
}

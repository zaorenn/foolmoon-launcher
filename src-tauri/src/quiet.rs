//! Quiet Windows: while FoolMoon does the searching and the dock stands in for the taskbar, the parts of
//! Windows that wait behind them run in efficiency mode, and their memory is the first to be given up.
//!
//! They are not frozen: a suspended Explorer takes every window that sends it a message down with it.
//! Efficiency mode (what Task Manager's leaf does) is safe at any moment, and Windows takes it back by
//! itself when the program starts again.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, ProcessMemoryPriority, ProcessPowerThrottling, SetProcessInformation, MEMORY_PRIORITY, MEMORY_PRIORITY_INFORMATION, MEMORY_PRIORITY_LOW, MEMORY_PRIORITY_NORMAL,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION, PROCESS_POWER_THROTTLING_STATE, PROCESS_SET_INFORMATION,
};

/// What only waits in the background once the launcher answers the Win key.
const BEHIND: &[&str] = &["searchhost.exe", "startmenuexperiencehost.exe", "widgets.exe", "widgetservice.exe", "widgetboard.exe", "phoneexperiencehost.exe", "searchapp.exe"];
/// ...and once the dock is the taskbar.
const SHELL: &str = "explorer.exe";

static RUNS: AtomicBool = AtomicBool::new(false);

fn wants(name: &str, dock: bool) -> bool {
    let n = name.to_ascii_lowercase();
    BEHIND.contains(&n.as_str()) || (dock && n == SHELL)
}

fn set_info<T>(h: HANDLE, class: windows::Win32::System::Threading::PROCESS_INFORMATION_CLASS, v: &T) -> bool {
    unsafe { SetProcessInformation(h, class, v as *const T as *const c_void, std::mem::size_of::<T>() as u32) }.is_ok()
}

/// Efficiency mode and low memory priority for one process, or back to how Windows runs it.
fn ease(pid: u32, on: bool) -> bool {
    let Ok(h) = (unsafe { OpenProcess(PROCESS_SET_INFORMATION, false, pid) }) else { return false };
    let speed = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        // off: nothing is controlled any more, so Windows decides again
        ControlMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    let p: MEMORY_PRIORITY = if on { MEMORY_PRIORITY_LOW } else { MEMORY_PRIORITY_NORMAL };
    let ok = set_info(h, ProcessPowerThrottling, &speed) & set_info(h, ProcessMemoryPriority, &MEMORY_PRIORITY_INFORMATION { MemoryPriority: p });
    unsafe {
        let _ = CloseHandle(h);
    }
    ok
}

/// FoolMoon itself never runs in efficiency mode. Windows puts programs without a window in front into it by itself, and then the
/// notch answered the pointer late, now and then, and the keyboard hook a key.
pub fn stay_quick() {
    let quick = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED | PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
        StateMask: 0,
    };
    set_info(unsafe { GetCurrentProcess() }, ProcessPowerThrottling, &quick);
}

fn all(on: bool, dock: bool) -> usize {
    pids().into_iter().filter(|(_, n)| wants(n, dock)).filter(|(p, _)| ease(*p, on)).count()
}

fn pids() -> Vec<(u32, String)> {
    use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
    let mut out = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(s, &mut e).is_ok();
        while more {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            out.push((e.th32ProcessID, String::from_utf16_lossy(&e.szExeFile[..n])));
            more = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    out
}

/// Follows the switch in Settings: on, it looks again now and then (Windows starts these anew after
/// an update or a crash); off, it lets them all go and the thread ends.
pub fn refresh() {
    if !crate::settings::stored().quiet_shell {
        if RUNS.swap(false, Ordering::SeqCst) {
            std::thread::spawn(|| all(false, true));
        }
        return;
    }
    if RUNS.swap(true, Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        while RUNS.load(Ordering::SeqCst) {
            all(true, crate::winshell::dock_on());
            for _ in 0..24 {
                std::thread::sleep(Duration::from_secs(5));
                if !RUNS.load(Ordering::SeqCst) {
                    return;
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::process::CommandExt;
    use windows::Win32::System::Threading::{GetProcessInformation, PROCESS_QUERY_INFORMATION};

    fn memory_priority(pid: u32) -> u32 {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_INFORMATION, false, pid).unwrap();
            let mut m = MEMORY_PRIORITY_INFORMATION::default();
            GetProcessInformation(h, ProcessMemoryPriority, &mut m as *mut _ as *mut c_void, std::mem::size_of_val(&m) as u32).unwrap();
            let _ = CloseHandle(h);
            m.MemoryPriority.0
        }
    }

    #[test]
    fn a_process_is_eased_and_let_go_again() {
        let mut c = std::process::Command::new("ping").args(["-n", "20", "127.0.0.1"]).stdout(std::process::Stdio::null()).creation_flags(0x0800_0000).spawn().unwrap();
        assert!(ease(c.id(), true));
        assert_eq!(memory_priority(c.id()), MEMORY_PRIORITY_LOW.0);
        assert!(ease(c.id(), false));
        assert_eq!(memory_priority(c.id()), MEMORY_PRIORITY_NORMAL.0);
        let _ = c.kill();
        let _ = c.wait();
    }

    #[test]
    fn explorer_only_rests_behind_the_dock() {
        assert!(wants("SearchHost.exe", false));
        assert!(!wants("explorer.exe", false));
        assert!(wants("Explorer.EXE", true));
        assert!(!wants("dwm.exe", true) && !wants("ShellExperienceHost.exe", true));
    }
}

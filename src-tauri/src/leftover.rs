//! The web engine of a FoolMoon that crashed or was ended can stay behind, stuck. It holds the folder every window of ours
//! needs, and the next FoolMoon could not start ("the requested resource is in use"): no taskbar and no notch until someone
//! found the leftover in Task Manager. Before the first window is made, what is left gets a moment to end, then is ended.
//!
//! Only one FoolMoon runs at a time and this one has no window yet, so an engine on our folder can only be a leftover.

use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, WaitForSingleObject, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE};

const ENGINE: &str = "msedgewebview2.exe";
/// An engine that is only slow to end gets this long: it is writing what the pages keep.
const PATIENCE: Duration = Duration::from_millis(2500);

/// Whether an engine was started on `folder`. Pure.
fn ours(line: &str, folder: &str) -> bool {
    let (line, folder) = (line.to_lowercase(), folder.trim_end_matches('\\').to_lowercase());
    !folder.is_empty() && line.split_once("--user-data-dir=").is_some_and(|(_, d)| {
        d.trim_start_matches('"').strip_prefix(&folder).is_some_and(|rest| rest.starts_with(['\\', '"', ' ']) || rest.is_empty())
    })
}

/// The program itself, not one of the helpers it starts, which end with it. Pure.
fn main_one(line: &str) -> bool {
    !line.contains("--type=")
}

fn command_line(h: HANDLE) -> Option<String> {
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtQueryInformationProcess(process: *mut core::ffi::c_void, class: i32, info: *mut core::ffi::c_void, len: u32, got: *mut u32) -> i32;
    }
    const COMMAND_LINE: i32 = 60;
    // a UNICODE_STRING, and the words it points at behind it; u64 keeps it aligned
    let mut buf = vec![0u64; 8 * 1024];
    let bytes = (buf.len() * 8) as u32;
    let mut got = 0;
    if unsafe { NtQueryInformationProcess(h.0, COMMAND_LINE, buf.as_mut_ptr().cast(), bytes, &mut got) } < 0 {
        return None;
    }
    let len = (buf[0] & 0xffff) as usize / 2;
    let (start, at) = (buf.as_ptr() as usize, buf[1] as usize);
    if at < start || at + len * 2 > start + bytes as usize {
        return None;
    }
    Some(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(at as *const u16, len) }))
}

fn engines() -> Vec<u32> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            let n = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            if String::from_utf16_lossy(&e.szExeFile[..n]).eq_ignore_ascii_case(ENGINE) {
                out.push(e.th32ProcessID);
            }
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// Makes way for the first window.
#[cfg_attr(debug_assertions, allow(dead_code))]
pub fn clear() {
    let Some(folder) = std::env::var_os("LOCALAPPDATA").map(|d| std::path::Path::new(&d).join("app.foolmoon")) else { return };
    let ended = clear_from(&folder.to_string_lossy(), PATIENCE);
    if ended > 0 {
        crate::logs::write("foolmoon", &format!("ended {ended} web engine(s) an earlier FoolMoon had left behind"));
    }
}

/// How many had to be ended.
fn clear_from(folder: &str, patience: Duration) -> usize {
    let until = Instant::now() + patience;
    let mut ended = 0;
    for pid in engines() {
        // (held open from here on: the number cannot come to mean another program)
        let Ok(h) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | PROCESS_TERMINATE, false, pid) }) else { continue };
        if command_line(h).is_some_and(|l| ours(&l, folder) && main_one(&l)) {
            let left = until.saturating_duration_since(Instant::now()).as_millis() as u32;
            unsafe {
                if WaitForSingleObject(h, left).0 != 0 && TerminateProcess(h, 1).is_ok() {
                    WaitForSingleObject(h, 2000);
                    ended += 1;
                }
            }
        }
        let _ = unsafe { CloseHandle(h) };
    }
    ended
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_an_engine_on_our_folder_is_a_leftover() {
        const F: &str = r"C:\Users\a b\AppData\Local\app.foolmoon";
        let line = |d: &str, more: &str| format!(r#""C:\EdgeWebView\msedgewebview2.exe" --embedded-browser-webview=1 --user-data-dir="{d}" {more}"#);
        assert!(ours(&line(r"C:\Users\a b\AppData\Local\app.foolmoon\EBWebView", ""), F));
        assert!(ours(&line(r"c:\users\A B\appdata\local\APP.foolmoon\player\EBWebView", ""), F));
        assert!(!ours(&line(r"C:\Users\a b\AppData\Local\app.foolmoon.notes\EBWebView", ""), F), "another app of ours");
        assert!(!ours(&line(r"C:\Users\a b\AppData\Local\Teams\EBWebView", r"--x=C:\Users\a b\AppData\Local\app.foolmoon\y"), F));
        assert!(!ours("msedgewebview2.exe", F) && !ours(&line("", ""), ""));
        assert!(main_one(&line(F, "")) && !main_one(&line(F, "--type=renderer")));
    }

    /// A program of the engine's name, left running on our folder, is ended; one on another folder is not.
    #[test]
    fn a_leftover_is_really_ended() {
        use std::os::windows::process::CommandExt;
        use std::process::{Command, Stdio};
        let dir = std::env::temp_dir().join(format!("fm-leftover-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join(ENGINE);
        std::fs::copy(std::path::Path::new(&std::env::var("SystemRoot").unwrap()).join("System32/cmd.exe"), &exe).unwrap();
        // (a command window waiting for a line stays until it is ended)
        let start = |folder: &str| {
            let on = dir.join(folder).join("EBWebView");
            Command::new(&exe).raw_arg(format!("/k rem --user-data-dir=\"{}\"", on.display())).creation_flags(0x0800_0000).stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap()
        };
        let (mut left, mut other) = (start("app.foolmoon"), start("app.foolmoon.notes"));
        let ended = clear_from(&dir.join("app.foolmoon").to_string_lossy(), Duration::from_millis(50));
        let (gone, alive) = (left.try_wait().unwrap().is_some(), other.try_wait().unwrap().is_none());
        for c in [&mut left, &mut other] {
            let _ = c.kill();
            let _ = c.wait();
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((ended, gone, alive), (1, true, true));
    }
}

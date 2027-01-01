//! What FoolMoon costs this PC while it runs, and giving memory back.
//!
//! Settings ▸ About shows the memory and processor time of FoolMoon itself, its windows (each a
//! WebView2 page), and the engines it starts: the model server, Whisper for dictation, the neural
//! voice and connected MCP services. Memory is counted the way Task Manager does (private working
//! set), over FoolMoon and everything it started for itself. Apps opened from the launcher are not counted.
//!
//! The heavy engines are stopped after a while unused, ten minutes unless Settings says otherwise,
//! and start again on their own when they are needed: a neural voice can hold gigabytes while
//! nobody is talking to it.

use crate::Lock;
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

/// Minutes in Settings that mean "never stop them".
pub const NEVER: u32 = 9999;
const DEFAULT_IDLE: u32 = 10;

/// How long an engine may sit unused before it is stopped; None to keep it.
pub fn idle() -> Option<Duration> {
    idle_for(crate::settings::stored().engines_idle)
}

/// How long the chat model is kept when nobody asks it anything. It is the slowest of all to load (ten seconds and more), so unless
/// Settings asks for less than usual it stays for an hour; None to keep it.
pub fn model_keep() -> Option<Duration> {
    keep_for(crate::settings::stored().engines_idle)
}
fn keep_for(minutes: u32) -> Option<Duration> {
    idle_for(minutes).map(|d| if d.as_secs() < u64::from(DEFAULT_IDLE) * 60 { d } else { d.max(Duration::from_secs(3600)) })
}
/// How long the model may sit unused while a game needs the graphics card.
const GAME_IDLE: Duration = Duration::from_secs(120);
/// The model has done nothing for `idle`: whether its memory goes back now. Before its hour is over it does when something else
/// needs the graphics card, or when nobody can say how full the card is.
pub fn model_rests(idle: Duration) -> bool {
    let s = crate::settings::stored().engines_idle;
    if s < NEVER && idle > GAME_IDLE && crate::notch::game_open() {
        return true;
    }
    rests(idle, idle_for(s), keep_for(s), crate::stats::vram_free_mb)
}
fn rests(idle: Duration, short: Option<Duration>, long: Option<Duration>, free: impl Fn() -> Option<u64>) -> bool {
    let (Some(short), Some(long)) = (short, long) else { return false };
    idle > long || (idle > short && free().is_none_or(|f| f < GPU_SPARE_MB))
}

fn idle_for(minutes: u32) -> Option<Duration> {
    match minutes {
        0 => Some(Duration::from_secs(DEFAULT_IDLE as u64 * 60)),
        n if n >= NEVER => None,
        n => Some(Duration::from_secs(n as u64 * 60)),
    }
}

/// How long Settings may lie minimized before its page goes. (Only Settings: a chat's page holds what is half written in it.)
const SETTINGS_REST: Duration = Duration::from_secs(5 * 60);
static SETTINGS_AWAY: Mutex<Option<Instant>> = Mutex::new(None);

/// Settings went to the taskbar, or came back from it.
pub fn settings_away(away: bool) {
    *SETTINGS_AWAY.guard() = away.then(Instant::now);
}

fn close_settings_left_open(app: &AppHandle) {
    if !SETTINGS_AWAY.guard().is_some_and(|t| t.elapsed() >= SETTINGS_REST) {
        return;
    }
    settings_away(false);
    if let Some(w) = app.get_webview_window("settings").filter(|w| w.is_minimized().unwrap_or(false)) {
        let _ = w.close();
    }
}

/// Stops the engines nobody has used for a while, once a minute. (The model server keeps its own
/// clock, in engine.rs.)
pub fn start(app: AppHandle) {
    let _ = std::thread::Builder::new().name("foolmoon-idle".into()).spawn(move || loop {
        for _ in 0..3 {
            std::thread::sleep(Duration::from_secs(20));
            // a game gets the graphics card at once, not after minutes
            if idle().is_some() && crate::notch::game_open() && unload_idle() > 0 {
                crate::logs::write("foolmoon", "a game is open: the engines nobody uses gave the graphics card back");
            }
        }
        if let Some(d) = idle() {
            crate::voice::reap_worker(d);
            crate::whisper::reap();
            // (its page is there again at once, an engine in seconds: it need not wait as long)
            crate::nap::rest(&app, d.min(Duration::from_secs(300)));
            crate::doze::rest(&app, d.min(Duration::from_secs(120)));
            crate::nap::leave(&app, d.min(Duration::from_secs(300)));
        }
        close_settings_left_open(&app);
    });
}

/// Room left free on the graphics card for Windows and the apps on screen.
const GPU_SPARE_MB: u64 = 1024;
/// What a neural voice holds on the graphics card while it speaks (Chatterbox: about 3 GB).
const VOICE_GPU_MB: u64 = 3500;

/// A model is about to be loaded onto the graphics card and needs about `need_mb` there. What
/// does not fit spills into system memory, where a model answers ten to a hundred times slower
/// (and drags whatever shares the card down with it), so when the card is short FoolMoon's own
/// engines that sit loaded but idle give theirs back first: the neural voice when it is not
/// speaking, and Whisper unless the wake word listens through it. They start again when needed.
pub fn room_for_model(need_mb: u64) {
    let Some(free) = crate::stats::vram_free_mb() else { return };
    if free >= need_mb + GPU_SPARE_MB {
        return;
    }
    let mut gave = Vec::new();
    if crate::voice::stop_idle_gpu_worker() {
        gave.push("the voice");
    }
    if crate::whisper::stop_idle() {
        gave.push("Whisper");
    }
    if !gave.is_empty() {
        crate::logs::write("foolmoon", &format!("graphics card short for the model ({free} MB free, about {need_mb} MB needed): {} gave its memory back", gave.join(" and ")));
    }
}

/// Whether a neural voice can go on the graphics card now without crowding it: next to a model
/// already loaded there, a voice that does not fit makes both of them crawl, so it speaks from
/// the processor instead (slower, but the model keeps its speed).
pub fn voice_fits_gpu() -> bool {
    fits(crate::stats::vram_free_mb(), VOICE_GPU_MB)
}

fn fits(free: Option<u64>, need_mb: u64) -> bool {
    free.is_none_or(|f| f >= need_mb + GPU_SPARE_MB)
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Part {
    /// app, windows, model, dictation, voice or services.
    pub kind: &'static str,
    pub mb: u64,
    /// Percent of the whole processor since the last look.
    pub cpu: f64,
    pub procs: u32,
}

#[derive(Serialize, Clone, Debug)]
pub struct Usage {
    pub parts: Vec<Part>,
    pub mb: u64,
    pub cpu: f64,
}

const ORDER: [&str; 6] = ["app", "windows", "model", "dictation", "voice", "services"];

/// Which part of FoolMoon a process it started belongs to, by its program.
fn kind_of(exe: &str, path: &str) -> &'static str {
    let e = exe.to_ascii_lowercase();
    let p = path.to_ascii_lowercase().replace('/', "\\");
    match e.as_str() {
        "foolmoon.exe" | "conhost.exe" => "app",
        "msedgewebview2.exe" => "windows",
        _ if e.starts_with("llama") => "model",
        _ if e.starts_with("whisper") => "dictation",
        _ if p.contains("\\app.foolmoon\\bin\\tts\\") => "voice",
        _ => "services",
    }
}

/// Whether a process FoolMoon started directly is a part of it. An app opened from the launcher is the user's, and so is what it starts.
fn part_of_us(pid: u32, exe: &str) -> bool {
    ["msedgewebview2.exe", "foolmoon.exe", "conhost.exe", "moonfind.exe"].iter().any(|n| exe.eq_ignore_ascii_case(n)) || crate::engine::tied(pid)
}

/// FoolMoon, what it started for itself (`ours` says which of its children), and everything under those: (pid, program).
fn family(me: u32, all: &[(u32, u32, String)], ours: impl Fn(u32, &str) -> bool) -> Vec<(u32, String)> {
    let mut out = vec![];
    let mut seen = vec![me];
    let mut i = 0;
    if let Some((_, _, exe)) = all.iter().find(|(p, _, _)| *p == me) {
        out.push((me, exe.clone()));
    }
    while i < seen.len() {
        let parent = seen[i];
        for (pid, ppid, exe) in all {
            if *ppid == parent && *pid != parent && !seen.contains(pid) && (parent != me || ours(*pid, exe)) {
                seen.push(*pid);
                out.push((*pid, exe.clone()));
            }
        }
        i += 1;
    }
    out
}

fn snapshot() -> Vec<(u32, u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            out.push((e.th32ProcessID, e.th32ParentProcessID, String::from_utf16_lossy(&e.szExeFile[..len])));
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// Private working set in bytes, processor time in 100 ns units, and the program's path.
fn measure(pid: u32) -> Option<(u64, u64, String)> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut c = PROCESS_MEMORY_COUNTERS_EX2 { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
        let mem = if K32GetProcessMemoryInfo(h, &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, c.cb).as_bool() {
            c.PrivateWorkingSetSize as u64
        } else {
            // before Windows 10 21H2 there is only the whole working set
            let mut b = PROCESS_MEMORY_COUNTERS { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
            if K32GetProcessMemoryInfo(h, &mut b, b.cb).as_bool() { b.WorkingSetSize as u64 } else { 0 }
        };
        let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let ft = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
        let cpu = if GetProcessTimes(h, &mut a, &mut b, &mut k, &mut u).is_ok() { ft(k) + ft(u) } else { 0 };
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let path = if QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut n).is_ok() { String::from_utf16_lossy(&buf[..n as usize]) } else { String::new() };
        let _ = CloseHandle(h);
        Some((mem, cpu, path))
    }
}

/// Processor time each process had at the last look, and when that was.
static LAST: Mutex<Option<(Instant, HashMap<u32, u64>)>> = Mutex::new(None);

/// What FoolMoon uses right now, part by part. Processor use is since the previous call (the
/// Settings page asks every few seconds); the first call after a while shows none.
pub fn usage() -> Usage {
    let me = std::process::id();
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    let mut now_cpu = HashMap::new();
    let mut parts: Vec<Part> = ORDER.iter().map(|k| Part { kind: k, mb: 0, cpu: 0.0, procs: 0 }).collect();
    let mut last = LAST.guard();
    let since = last.as_ref().map(|(t, m)| (t.elapsed(), m)).filter(|(d, _)| *d < Duration::from_secs(30));
    for (pid, exe) in family(me, &snapshot(), part_of_us) {
        let Some((mem, cpu, path)) = measure(pid) else { continue };
        now_cpu.insert(pid, cpu);
        let kind = if pid == me { "app" } else { kind_of(&exe, &path) };
        let Some(p) = parts.iter_mut().find(|p| p.kind == kind) else { continue };
        p.mb += mem;
        p.procs += 1;
        if let Some((d, before)) = since {
            if let Some(b) = before.get(&pid) {
                p.cpu += cpu.saturating_sub(*b) as f64 / (d.as_secs_f64() * 1e7 * cores) * 100.0;
            }
        }
    }
    *last = Some((Instant::now(), now_cpu));
    for p in &mut parts {
        p.mb = p.mb.div_ceil(1 << 20);
        p.cpu = (p.cpu * 10.0).round() / 10.0;
    }
    let (mb, cpu) = parts.iter().fold((0, 0.0), |(m, c), p| (m + p.mb, c + p.cpu));
    Usage { parts: parts.into_iter().filter(|p| p.procs > 0).collect(), mb, cpu: (cpu * 10.0).round() / 10.0 }
}

/// Stops the neural voice on the graphics card and Whisper where nobody uses them now. Says how many went.
pub fn unload_idle() -> u32 {
    u32::from(crate::voice::stop_idle_gpu_worker()) + u32::from(crate::whisper::stop_idle())
}

/// Stops one of the engines now; it starts again when it is next needed.
pub fn unload(kind: &str) -> bool {
    match kind {
        "voice" => crate::voice::stop_worker(),
        "dictation" => crate::whisper::stop(),
        "model" => crate::engine::stop(),
        _ => return false,
    }
    crate::logs::write("foolmoon", &format!("{kind} engine stopped from Settings"));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_voice_goes_on_the_card_only_with_room_to_spare() {
        assert!(fits(Some(8000), VOICE_GPU_MB));
        assert!(!fits(Some(4000), VOICE_GPU_MB), "3.5 GB for the voice and 1 GB left for Windows");
        assert!(fits(None, VOICE_GPU_MB), "a card Windows says nothing about is left as it was");
    }

    #[test]
    fn processes_are_told_apart() {
        assert_eq!(kind_of("FoolMoon.exe", ""), "app");
        assert_eq!(kind_of("msedgewebview2.exe", r"C:\Program Files (x86)\Microsoft\EdgeWebView\Application\msedgewebview2.exe"), "windows");
        assert_eq!(kind_of("whisper-server.exe", ""), "dictation");
        assert_eq!(kind_of("llama-server.exe", ""), "model");
        assert_eq!(kind_of("python.exe", r"C:\Users\a\AppData\Roaming\app.foolmoon\bin\tts\python\python.exe"), "voice");
        assert_eq!(kind_of("node.exe", r"C:\Program Files\nodejs\node.exe"), "services");
    }

    #[test]
    fn the_family_is_followed_down_and_nowhere_else() {
        let all = vec![
            (1, 0, "explorer.exe".to_string()),
            (10, 1, "foolmoon.exe".into()),
            (11, 10, "msedgewebview2.exe".into()),
            (12, 11, "msedgewebview2.exe".into()),
            (13, 10, "python.exe".into()),
            (14, 13, "python.exe".into()),
            (20, 1, "notepad.exe".into()),
            // opened from the launcher: neither it nor what it starts is FoolMoon's
            (30, 10, "Antigravity.exe".into()),
            (31, 30, "python.exe".into()),
        ];
        let pids: Vec<u32> = family(10, &all, |p, _| p != 30).into_iter().map(|(p, _)| p).collect();
        assert_eq!(pids, vec![10, 11, 13, 12, 14]);
    }

    #[test]
    fn idle_minutes_read_from_settings() {
        assert_eq!(idle_for(0), Some(Duration::from_secs(600)));
        assert_eq!(idle_for(30), Some(Duration::from_secs(1800)));
        assert_eq!(idle_for(NEVER), None);
        let m = |n: u64| Duration::from_secs(n * 60);
        assert_eq!((keep_for(0), keep_for(10), keep_for(5), keep_for(NEVER)), (Some(m(60)), Some(m(60)), Some(m(5)), None));
        // kept for its hour while the card has room, given back early when it has none
        let r = |idle: u64, set: u32, free: Option<u64>| rests(m(idle), idle_for(set), keep_for(set), || free);
        assert!(!r(9, 10, Some(0)) && !r(30, 10, Some(4000)) && r(30, 10, Some(500)) && r(30, 10, None) && r(61, 10, Some(4000)));
        assert!(r(6, 5, Some(4000)) && !r(600, NEVER, Some(0)));
    }

    #[test]
    fn this_process_is_measured() {
        let u = usage();
        let app = u.parts.iter().find(|p| p.kind == "app").expect("the test process itself is counted");
        assert!(app.mb > 0 && u.mb >= app.mb);
    }
}

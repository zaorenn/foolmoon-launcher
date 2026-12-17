//! moonfind.exe: answers `\\.\pipe\FoolMoon.Find` and keeps the index up to date.
//!
//! A question is one line: `<limit>\t<words>`; the answer, the hits as JSON. `?` asks how the index is (JSON), `!` asks for a walk now.
//! `--with <pid>` ends this program when that one ends (the launcher starts it so). `--root <folder>` adds a folder to the user's own.

use moonfind::{own_folders, Find, Walked};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

const EVERY: Duration = Duration::from_secs(20 * 60);

#[derive(Default)]
struct State {
    walking: bool,
    last: Option<Walked>,
    took_ms: u64,
    asked: bool,
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut with, mut roots) = (None, Vec::new());
    while let Some(a) = args.next() {
        match a.as_str() {
            "--with" => with = args.next().and_then(|p| p.parse::<u32>().ok()),
            "--root" => roots.extend(args.next().map(PathBuf::from)),
            _ => {}
        }
    }
    if let Some(list) = std::env::var_os("MOONFIND_ROOTS") {
        roots = std::env::split_paths(&list).collect();
    } else {
        roots.splice(0..0, own_folders());
    }
    let home = std::env::var_os("MOONFIND_HOME").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_default()).join("FoolMoon").join("find")
    });
    let pipe = std::env::var("MOONFIND_PIPE").unwrap_or_else(|_| r"\\.\pipe\FoolMoon.Find".into());

    let find = match Find::open(&home) {
        Ok(f) => Arc::new(f),
        Err(e) => {
            eprintln!("moonfind: {e}");
            std::process::exit(2);
        }
    };
    let state = Arc::new((Mutex::new(State::default()), Condvar::new()));
    let (f2, s2) = (find.clone(), state.clone());
    // (a second copy finds the name taken and goes)
    let _server = match foolmoon_core::pipe::serve(&pipe, 3, move |line| answer(&f2, &s2, line)) {
        Ok(s) => s,
        Err(_) => std::process::exit(0),
    };
    if let Some(pid) = with {
        std::thread::spawn(move || {
            wait_for(pid);
            std::process::exit(0);
        });
    }
    let stop = AtomicBool::new(false);
    loop {
        state.0.lock().unwrap().walking = true;
        background(true);
        let t = Instant::now();
        let w = find.walk(&roots, &stop).unwrap_or_default();
        background(false);
        trim();
        {
            let mut s = state.0.lock().unwrap();
            *s = State { walking: false, last: Some(w), took_ms: t.elapsed().as_millis() as u64, asked: false };
        }
        let (lock, cv) = &*state;
        let g = lock.lock().unwrap();
        let _ = cv.wait_timeout_while(g, EVERY, |s| !s.asked);
    }
}

fn answer(find: &Find, state: &Arc<(Mutex<State>, Condvar)>, line: &str) -> String {
    let line = line.trim_end_matches(['\r', '\n']);
    match line {
        "?" => {
            let s = state.0.lock().unwrap();
            serde_json::json!({ "docs": find.count(), "walking": s.walking, "last": s.last, "tookMs": s.took_ms }).to_string()
        }
        "!" => {
            state.0.lock().unwrap().asked = true;
            state.1.notify_all();
            "true".into()
        }
        _ => {
            let (limit, q) = line.split_once('\t').map_or((20, line), |(l, q)| (l.parse().unwrap_or(20), q));
            serde_json::to_string(&find.search(q, limit)).unwrap_or_else(|_| "[]".into())
        }
    }
}

/// The walking thread asks Windows for the back of the queue: for the disk and for memory as well as for the processor.
fn background(on: bool) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN, THREAD_MODE_BACKGROUND_END};
        SetThreadPriority(GetCurrentThread(), if on { THREAD_MODE_BACKGROUND_BEGIN } else { THREAD_MODE_BACKGROUND_END });
    }
    #[cfg(not(windows))]
    let _ = on;
}

/// Between walks nothing here is needed at once: Windows may take back the pages the walk touched (the index's files are read again
/// from the disk cache when a question comes).
fn trim() {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
        SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
    }
}

fn wait_for(pid: u32) {
    #[cfg(windows)]
    unsafe {
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, INFINITE, PROCESS_SYNCHRONIZE};
        let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
        if !h.is_null() {
            WaitForSingleObject(h, INFINITE);
            CloseHandle(h);
        }
    }
    #[cfg(not(windows))]
    let _ = pid;
}

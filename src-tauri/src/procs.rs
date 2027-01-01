//! What is running and how the PC is doing: the open apps (top-level windows), background
//! processes, closing and focusing apps, and a system summary. Used by MoonAgent's tools.

use crate::text::Fold;
use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};
use windows::core::{BOOL, PCWSTR, PWSTR};
use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives};
use windows::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
use windows::Win32::System::SystemInformation::{GetTickCount64, GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::{
    AttachThreadInput, GetCurrentThreadId, GetSystemTimes, OpenProcess, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetForegroundWindow, GetWindow, GetWindowLongW, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, PostMessageW, SetForegroundWindow, ShowWindow, GWL_EXSTYLE, GW_OWNER,
    SW_RESTORE, WM_CLOSE, WS_EX_TOOLWINDOW,
};

#[derive(Clone, Debug)]
pub struct Win {
    pub hwnd: isize,
    pub pid: u32,
    pub title: String,
    pub exe: String,
}

/// Processes that must never be closed from here.
const PROTECTED: [&str; 26] = [
    "system", "smss", "csrss", "wininit", "winlogon", "services", "lsass", "lsaiso", "svchost", "dwm", "fontdrvhost", "sihost", "ctfmon", "registry", "memory compression",
    "audiodg", "spoolsv", "conhost", "dllhost", "taskhostw", "runtimebroker", "wudfhost", "searchindexer", "securityhealthservice", "msmpeng", "startmenuexperiencehost",
];

/// Friendly names people use for common apps.
const ALIASES: [(&str, &[&str]); 12] = [
    ("code", &["vs code", "vscode", "visual studio code"]),
    ("msedge", &["edge", "microsoft edge"]),
    ("chrome", &["google chrome", "krom"]),
    ("firefox", &["mozilla"]),
    ("explorer", &["file explorer", "dosya gezgini", "gezgin"]),
    ("notepad", &["not defteri"]),
    ("winword", &["word"]),
    ("excel", &["excel"]),
    ("powerpnt", &["powerpoint"]),
    ("windowsterminal", &["terminal"]),
    ("calculatorapp", &["calculator", "hesap makinesi"]),
    ("systemsettings", &["settings", "ayarlar"]),
];

fn stem(exe: &str) -> String {
    Path::new(exe).file_stem().map(|s| s.to_string_lossy().fold()).unwrap_or_default()
}

pub(crate) fn pid_of_window(h: HWND) -> u32 {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid
}

/// The program a window belongs to, as its full path.
pub(crate) fn exe_of_window(h: HWND) -> Option<String> {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    (pid != 0).then(|| exe_path(pid)).flatten()
}

pub(crate) fn exe_path(pid: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; 1024];
        let mut n = buf.len() as u32;
        let r = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        r.ok()?;
        Some(String::from_utf16_lossy(&buf[..n as usize]))
    }
}

fn memory_mb(pid: u32) -> u64 {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return 0 };
        let mut c = PROCESS_MEMORY_COUNTERS { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        let ok = K32GetProcessMemoryInfo(h, &mut c, c.cb).as_bool();
        let _ = CloseHandle(h);
        if ok {
            c.WorkingSetSize as u64 / (1 << 20)
        } else {
            0
        }
    }
}

unsafe extern "system" fn collect(h: HWND, lp: LPARAM) -> BOOL {
    let out = &mut *(lp.0 as *mut Vec<Win>);
    let tool = (GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0) != 0;
    let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
    if !IsWindowVisible(h).as_bool() || tool || owned || GetWindowTextLengthW(h) == 0 {
        return true.into();
    }
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut _, 4);
    if cloaked != 0 {
        return true.into();
    }
    let mut buf = [0u16; 512];
    let n = GetWindowTextW(h, &mut buf);
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, Some(&mut pid));
    out.push(Win { hwnd: h.0 as isize, pid, title: String::from_utf16_lossy(&buf[..n.max(0) as usize]), exe: String::new() });
    true.into()
}

/// Every window of a program that shows, menus and dialogs too, front first.
pub fn tops(exe: &str) -> Vec<HWND> {
    unsafe extern "system" fn each(h: HWND, lp: LPARAM) -> BOOL {
        if IsWindowVisible(h).as_bool() {
            (*(lp.0 as *mut Vec<HWND>)).push(h);
        }
        true.into()
    }
    let mut v: Vec<HWND> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut v as *mut Vec<HWND> as isize));
    }
    v.retain(|h| exe_of_window(*h).is_some_and(|e| e.eq_ignore_ascii_case(exe)));
    v
}

/// What stands in a window's title bar.
pub fn title_of(h: HWND) -> String {
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// Visible app windows, in Z order (front first).
pub fn windows() -> Vec<Win> {
    let mut v: Vec<Win> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(collect), LPARAM(&mut v as *mut Vec<Win> as isize));
    }
    let me = std::process::id();
    let mut names: HashMap<u32, String> = HashMap::new();
    v.retain_mut(|w| {
        if w.pid == me {
            return false;
        }
        w.exe = names.entry(w.pid).or_insert_with(|| exe_path(w.pid).unwrap_or_default()).clone();
        // The shell's own windows (taskbar, desktop) are not apps.
        !(w.exe.is_empty() || (stem(&w.exe) == "explorer" && (w.title == "Program Manager" || w.title.is_empty())))
    });
    v
}

/// The app the user was working in before FoolMoon took focus, as "App — window title", so
/// MoonAgent knows what "this" means in "summarise this" or "close this".
pub fn active_text() -> Option<String> {
    let h = crate::fg::prev()?.0 as isize;
    let w = windows().into_iter().find(|w| w.hwnd == h)?;
    let name = if stem(&w.exe) == "applicationframehost" { w.title.clone() } else { app_name(&w.exe) };
    Some(if w.title.is_empty() || w.title == name { name } else { format!("{name} — {}", w.title) })
}

#[derive(Clone, Debug)]
pub struct Proc {
    pub pid: u32,
    pub exe: String,
}

/// Every process (name and pid).
pub fn processes() -> Vec<Proc> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut ok = Process32FirstW(snap, &mut e).is_ok();
        while ok {
            let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
            out.push(Proc { pid: e.th32ProcessID, exe: String::from_utf16_lossy(&e.szExeFile[..len]) });
            ok = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// How well a name fits a program or its window, the best first: 0 its own name or one it is known by, 1 the name with words around it
/// ("Discord app"), 2 the beginning of its name ("epicgames"), 3 whole words of the window's title. Only the best that fits is meant:
/// "word" is Word when Word is open, not the browser that has "Word tips" in its title.
fn rank(query: &str, exe: &str, title: &str) -> Option<u8> {
    let q = query.trim().fold();
    let q = q.strip_suffix(".exe").unwrap_or(&q);
    fn words(t: &str) -> Vec<&str> {
        t.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect()
    }
    let s = stem(exe);
    let (qw, sw) = (words(q), words(&s));
    if qw.is_empty() || sw.is_empty() {
        return None;
    }
    let (qj, sj) = (qw.concat(), sw.concat());
    if s == q || sj == qj || ALIASES.iter().any(|(e, names)| s == *e && names.contains(&q)) {
        return Some(0);
    }
    let within = |all: &[&str], part: &[&str]| all.windows(part.len()).any(|w| w == part);
    // (short ones say too little: "a" or "co" must not mean every program with an a in it)
    if sw.starts_with(&qw) && qj.chars().count() >= 3 || within(&qw, &sw) && sj.chars().count() >= 3 {
        return Some(1);
    }
    if qj.chars().count() >= 4 && sj.starts_with(&qj) {
        return Some(2);
    }
    (qj.chars().count() >= 3 && within(&words(&title.fold()), &qw)).then_some(3)
}
/// The ones meant by a name, out of these: those it fits best, never Windows' own parts.
fn meant<T>(query: &str, all: Vec<T>, of: impl Fn(&T) -> (String, String)) -> (Option<u8>, Vec<T>) {
    let ranked: Vec<(Option<u8>, T)> = all.into_iter().map(|x| { let (exe, title) = of(&x); (rank(query, &exe, &title), x) }).collect();
    let best = ranked.iter().filter_map(|r| r.0).min();
    (best, ranked.into_iter().filter(|r| r.0.is_some() && r.0 == best).map(|r| r.1).collect())
}
fn meant_windows(query: &str) -> (Option<u8>, Vec<Win>) {
    meant(query, windows().into_iter().filter(|w| !protected(&w.exe)).collect(), |w| (w.exe.clone(), w.title.clone()))
}
/// The names of the programs with a window open, each once.
pub(crate) fn open_names() -> Vec<String> {
    let mut v: Vec<String> = windows().iter().filter(|w| !protected(&w.exe)).map(|w| if stem(&w.exe) == "applicationframehost" { w.title.trim().to_string() } else { app_name(&w.exe) }).filter(|n| !n.is_empty()).collect();
    v.sort();
    v.dedup();
    v.truncate(20);
    v
}
/// The windows that closing a program by this name would close, for the question before it.
pub(crate) fn would_close(query: &str) -> Vec<String> {
    let mut v: Vec<String> = meant_windows(query).1.into_iter().map(|w| w.title).filter(|t| !t.trim().is_empty()).collect();
    v.dedup();
    v
}

fn matches(query: &str, exe: &str, title: &str) -> bool {
    rank(query, exe, title).is_some()
}

/// Whether a program goes by that name.
pub(crate) fn is_app(query: &str, exe: &str) -> bool {
    matches(query, exe, "") && !protected(exe)
}
/// Windows' own parts and FoolMoon: nobody waits for them.
pub(crate) fn shielded(exe: &str) -> bool {
    protected(exe)
}
/// How long a process has worked since it began, in 100 ns.
pub(crate) fn worked(pid: u32) -> Option<u64> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let n = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let ok = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u).is_ok();
        let _ = CloseHandle(p);
        ok.then(|| n(k) + n(u))
    }
}

fn protected(exe: &str) -> bool {
    let s = stem(exe);
    PROTECTED.contains(&s.as_str()) || s == "foolmoon"
}

/// The name an app gives itself (its file description: "Zen Browser", "Discord"), else the file
/// name without .exe. Cached, since the same few apps are asked about again and again.
pub fn app_name(exe: &str) -> String {
    static CACHE: std::sync::Mutex<Option<HashMap<String, String>>> = std::sync::Mutex::new(None);
    use crate::Lock;
    if let Some(n) = CACHE.guard().get_or_insert_with(HashMap::new).get(exe) {
        return n.clone();
    }
    let name = describe(exe).filter(|d| !d.trim().is_empty() && d.len() <= 48).unwrap_or_else(|| {
        let s = Path::new(exe).file_stem().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let mut c = s.chars();
        c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
    });
    let mut g = CACHE.guard();
    let m = g.get_or_insert_with(HashMap::new);
    if m.len() > 512 {
        m.clear();
    }
    m.insert(exe.to_string(), name.clone());
    name
}

fn describe(exe: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    let path: Vec<u16> = exe.encode_utf16().chain(Some(0)).collect();
    unsafe {
        let size = GetFileVersionInfoSizeW(PCWSTR(path.as_ptr()), None);
        if size == 0 {
            return None;
        }
        // u32s, so the block and the UTF-16 strings VerQueryValueW points into stay aligned
        let mut data = vec![0u32; (size as usize).div_ceil(4)];
        GetFileVersionInfoW(PCWSTR(path.as_ptr()), Some(0), size, data.as_mut_ptr() as _).ok()?;
        let query = |q: &str| -> Option<(*const u8, u32)> {
            let q: Vec<u16> = q.encode_utf16().chain(Some(0)).collect();
            let mut p = std::ptr::null_mut();
            let mut n = 0u32;
            VerQueryValueW(data.as_ptr() as _, PCWSTR(q.as_ptr()), &mut p, &mut n).as_bool().then_some((p as *const u8, n))
        };
        // The first language listed, then the usual English fallback.
        let mut langs = vec![(0x0409u16, 0x04B0u16), (0x0409, 0x04E4)];
        if let Some((p, n)) = query("\\VarFileInfo\\Translation") {
            if n >= 4 {
                let t = p as *const u16;
                langs.insert(0, (t.read_unaligned(), t.add(1).read_unaligned()));
            }
        }
        for (l, c) in langs {
            if let Some((p, n)) = query(&format!("\\StringFileInfo\\{l:04x}{c:04x}\\FileDescription")) {
                if n > 1 {
                    let s = std::slice::from_raw_parts(p as *const u16, n as usize - 1);
                    let s = String::from_utf16_lossy(s).trim_end_matches('\0').trim().to_string();
                    if !s.is_empty() {
                        return Some(s);
                    }
                }
            }
        }
        None
    }
}

/// A summary of the open apps and, when asked, the heaviest background processes.
pub fn running_text(background: bool, tr: bool) -> String {
    let fg = unsafe { GetForegroundWindow().0 as isize };
    let wins = windows();
    let mut seen: Vec<u32> = Vec::new();
    let mut out = String::from(if tr { "Açık uygulamalar:\n" } else { "Open apps:\n" });
    for w in &wins {
        if seen.contains(&w.pid) {
            continue;
        }
        seen.push(w.pid);
        let front = if w.hwnd == fg { if tr { " ← önde" } else { " ← in front" } } else { "" };
        let file = Path::new(&w.exe).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default();
        let title = w.title.trim();
        // Store apps (Settings, Calculator…) all run inside ApplicationFrameHost; their window
        // title is the app's name.
        let name = if stem(&w.exe) == "applicationframehost" && !title.is_empty() { title.to_string() } else { app_name(&w.exe) };
        let title = if title.is_empty() || title.eq_ignore_ascii_case(&name) { String::new() } else { format!(" — {title}") };
        out.push_str(&format!("- {name}{title} ({file}, {} MB){front}\n", memory_mb(w.pid)));
    }
    if wins.is_empty() {
        out.push_str(if tr { "(yok)\n" } else { "(none)\n" });
    }
    if background {
        let mut groups: HashMap<String, (u32, u64)> = HashMap::new();
        for p in processes().into_iter().filter(|p| !seen.contains(&p.pid) && p.pid > 4 && !protected(&p.exe)) {
            let g = groups.entry(p.exe.clone()).or_default();
            g.0 += 1;
            g.1 += memory_mb(p.pid);
        }
        let mut top: Vec<(String, (u32, u64))> = groups.into_iter().collect();
        top.sort_by_key(|(_, (_, mb))| std::cmp::Reverse(*mb));
        out.push_str(if tr { "\nArka planda (en çok bellek kullananlar):\n" } else { "\nBackground (most memory first):\n" });
        for (exe, (n, mb)) in top.into_iter().take(15) {
            let count = if n > 1 { format!(" ×{n}") } else { String::new() };
            out.push_str(&format!("- {exe}{count} {mb} MB\n"));
        }
    }
    out
}

/// Closes an app politely (like clicking X, so it can ask to save). With `force`, processes
/// that do not close (or have no window) are ended. Returns what happened.
pub fn close(query: &str, force: bool, tr: bool) -> Result<String, String> {
    let (how, wins) = meant_windows(query);
    let mut pids: Vec<u32> = wins.iter().map(|w| w.pid).collect();
    if force {
        // the program's other processes, by its name as well as the windows were found; found only by a title, the window's own one
        let (by, more) = meant(query, processes(), |p| (p.exe.clone(), String::new()));
        if how.is_none() || by <= how {
            pids.extend(more.into_iter().map(|p| p.pid));
        }
    }
    pids.sort();
    pids.dedup();
    let names: HashMap<u32, String> = pids.iter().map(|&p| (p, exe_path(p).unwrap_or_default())).collect();
    pids.retain(|p| names.get(p).is_some_and(|e| !protected(e)));
    if pids.is_empty() {
        return Err(if tr { format!("\"{query}\" ile eşleşen açık bir uygulama yok.") } else { format!("No running app matches \"{query}\".") });
    }
    for w in &wins {
        unsafe {
            let _ = PostMessageW(Some(HWND(w.hwnd as _)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    let deadline = Instant::now() + Duration::from_secs(if wins.is_empty() { 0 } else { 4 });
    let mut left: Vec<u32> = pids.clone();
    while !left.is_empty() && Instant::now() < deadline {
        left.retain(|&p| alive(p));
        std::thread::sleep(Duration::from_millis(150));
    }
    left.retain(|&p| alive(p));
    let mut ended = 0;
    if force {
        for &p in &left {
            unsafe {
                if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, p) {
                    if TerminateProcess(h, 1).is_ok() {
                        ended += 1;
                    }
                    let _ = CloseHandle(h);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(300));
        left.retain(|&p| alive(p));
    }
    let label: Vec<String> = {
        let mut v: Vec<String> = names.values().filter(|e| !e.is_empty()).map(|e| Path::new(e).file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()).collect();
        v.sort();
        v.dedup();
        v
    };
    let what = label.join(", ");
    Ok(match (left.is_empty(), tr) {
        (true, true) => format!("Kapatıldı: {what}{}", if ended > 0 { " (zorla sonlandırıldı)" } else { "" }),
        (true, false) => format!("Closed {what}{}", if ended > 0 { " (force-ended)" } else { "" }),
        (false, true) => format!("{what} hâlâ açık; kaydetmek isteyip istemediğini soruyor olabilir. Zorla kapatmak için force kullan."),
        (false, false) => format!("{what} is still open; it may be asking to save. Use force to end it."),
    })
}

/// Asks every window of these processes to close, as clicking X does.
pub(crate) fn close_windows(pids: &[u32]) {
    for w in windows().into_iter().filter(|w| pids.contains(&w.pid)) {
        unsafe {
            let _ = PostMessageW(Some(HWND(w.hwnd as _)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
}

/// The program MoonTask told about, still that program (a pid is used again once it ends) and not one Windows needs.
fn still_it(pid: u32, name: &str) -> bool {
    exe_path(pid).is_some_and(|e| {
        let file = e.rsplit(['\\', '/']).next().unwrap_or_default();
        file.eq_ignore_ascii_case(name) && !protected(&e)
    })
}

/// Closes the busy program the notch names, as clicking its X does: "closed", "still" (it may be asking to save) or "gone"
/// (it is not that program any more). With `force` it is ended where it stands.
pub fn close_busy(pid: u32, name: &str, force: bool) -> &'static str {
    if !still_it(pid, name) {
        return "gone";
    }
    if force {
        end(pid);
    } else {
        close_windows(&[pid]);
    }
    let deadline = Instant::now() + Duration::from_secs(4);
    while alive(pid) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(150));
    }
    if alive(pid) { "still" } else { "closed" }
}

/// Ends a process where it stands.
pub(crate) fn end(pid: u32) {
    unsafe {
        if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, pid) {
            let _ = TerminateProcess(h, 1);
            let _ = CloseHandle(h);
        }
    }
}

pub fn alive(pid: u32) -> bool {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return false };
        let still = WaitForSingleObject(h, 0) != WAIT_OBJECT_0;
        let _ = CloseHandle(h);
        still
    }
}

/// Brings an app's window to the front (restoring it if minimised).
pub fn focus(query: &str, tr: bool) -> Result<String, String> {
    let w = meant(query, windows(), |w| (w.exe.clone(), w.title.clone())).1.into_iter().next().ok_or_else(|| if tr { format!("\"{query}\" açık değil.") } else { format!("\"{query}\" is not open.") })?;
    if !bring_front(w.hwnd) {
        return Err(if tr { format!("Windows {} penceresini öne almama izin vermedi.", w.title) } else { format!("Windows did not let {} come to the front.", w.title) });
    }
    Ok(if tr { format!("Öne getirildi: {}", w.title) } else { format!("Brought {} to the front", w.title) })
}

/// Puts a window in front (restoring it if minimised) and says whether Windows allowed it.
/// Windows only lets the process with the last input change the foreground, so when attaching to
/// the foreground thread is not enough, a key event of our own (0xE8, an unassigned key nothing
/// reacts to) makes us that process.
pub fn bring_front(hwnd: isize) -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY};
    let h = HWND(hwnd as _);
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let fg_thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
        let me = GetCurrentThreadId();
        let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool();
        let _ = SetForegroundWindow(h);
        if attached {
            let _ = AttachThreadInput(me, fg_thread, false);
        }
        if GetForegroundWindow() != h {
            let k = |f: KEYBD_EVENT_FLAGS| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), wScan: 0, dwFlags: f, time: 0, dwExtraInfo: 0 } } };
            SendInput(&[k(KEYBD_EVENT_FLAGS(0)), k(KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(h);
        }
        GetForegroundWindow() == h
    }
}

fn ft(f: FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

/// CPU use over a short sample, in percent.
pub fn cpu_percent() -> f64 {
    let sample = || unsafe {
        let (mut i, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u)).ok().map(|_| (ft(i), ft(k) + ft(u)))
    };
    let (Some((i1, t1)), _) = (sample(), ()) else { return 0.0 };
    std::thread::sleep(Duration::from_millis(400));
    let Some((i2, t2)) = sample() else { return 0.0 };
    let total = t2.saturating_sub(t1) as f64;
    if total <= 0.0 {
        return 0.0;
    }
    (100.0 * (1.0 - i2.saturating_sub(i1) as f64 / total)).clamp(0.0, 100.0)
}

/// A text value under HKEY_LOCAL_MACHINE ("" when missing).
pub(crate) fn reg(path: &str, value: &str) -> String {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let p: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let v: Vec<u16> = value.encode_utf16().chain([0]).collect();
    let mut buf = [0u16; 256];
    let mut size = (buf.len() * 2) as u32;
    unsafe {
        if RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(p.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut size)).is_err() {
            return String::new();
        }
    }
    let n = (size as usize / 2).saturating_sub(1).min(buf.len());
    String::from_utf16_lossy(&buf[..n]).trim().to_string()
}

/// The local network address, found without sending anything (a UDP "connect" only picks
/// the outgoing interface).
fn local_ip() -> Option<String> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    Some(s.local_addr().ok()?.ip().to_string())
}

pub fn system_text(tr: bool) -> String {
    let cv = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let os = format!("{} {}", reg(cv, "ProductName"), reg(cv, "DisplayVersion")).trim().to_string();
    let cpu_name = reg(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString");
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(0);
    let cpu = cpu_percent();
    let (ram_used, ram_total) = ram();
    let (d, h, m) = uptime();
    let disks: Vec<String> = fixed_disks()
        .iter()
        .map(|(l, free, total)| if tr { format!("{l}: {free:.0} GB boş / {total:.0} GB") } else { format!("{l}: {free:.0} GB free of {total:.0} GB") })
        .collect();
    let battery = power().map(|(pct, plugged, _)| if tr { format!("%{pct}{}", if plugged { ", şarjda" } else { ", pilde" }) } else { format!("{pct}%{}", if plugged { ", plugged in" } else { ", on battery" }) });
    let ip = local_ip().unwrap_or_default();
    let mut lines = vec![
        format!("{}: {os}", if tr { "Sistem" } else { "System" }),
        format!("CPU: {cpu_name} ({cores} {}) · {cpu:.0}%", if tr { "çekirdek" } else { "threads" }),
        format!("RAM: {ram_used:.1} / {ram_total:.1} GB"),
        format!("{}: {}", if tr { "Diskler" } else { "Disks" }, disks.join(", ")),
        if tr { format!("Açık kalma süresi: {d} gün {h} sa {m} dk") } else { format!("Uptime: {d}d {h}h {m}m") },
    ];
    if let Some(b) = battery {
        lines.push(format!("{}: {b}", if tr { "Pil" } else { "Battery" }));
    }
    if !ip.is_empty() && ip != "0.0.0.0" {
        lines.push(format!("{}: {ip}", if tr { "Yerel IP" } else { "Local IP" }));
    }
    lines.join("\n")
}

/// Memory in use and in all, in GB.
fn ram() -> (f64, f64) {
    let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_ok() {
        ((m.ullTotalPhys - m.ullAvailPhys) as f64 / 1073741824.0, m.ullTotalPhys as f64 / 1073741824.0)
    } else {
        (0.0, 0.0)
    }
}

/// How long Windows has been running: days, hours, minutes.
pub(crate) fn uptime() -> (u64, u64, u64) {
    let up = unsafe { GetTickCount64() } / 1000;
    (up / 86400, up % 86400 / 3600, up % 3600 / 60)
}

/// The PC's own disks (not USB sticks or network drives): letter, free GB, size in GB.
pub(crate) fn fixed_disks() -> Vec<(char, f64, f64)> {
    let mut disks = Vec::new();
    let mask = unsafe { GetLogicalDrives() };
    for i in 0..26u32 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let letter = (b'A' + i as u8) as char;
        let root: Vec<u16> = format!("{letter}:\\").encode_utf16().chain([0]).collect();
        unsafe {
            if GetDriveTypeW(PCWSTR(root.as_ptr())) != 3 {
                continue;
            }
            let (mut free, mut total) = (0u64, 0u64);
            if GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), Some(&mut free), Some(&mut total), None).is_ok() && total > 0 {
                disks.push((letter, free as f64 / 1073741824.0, total as f64 / 1073741824.0));
            }
        }
    }
    disks
}

/// One thing about the PC, asked by voice: "disk ne kadar dolu" ("disk"), "RAM kullanımı"
/// ("ram"), "işlemci kullanımı" ("cpu"), "IP adresim ne" ("ip"), "bilgisayar ne zamandır açık"
/// ("uptime").
pub fn stat_text(kind: &str, tr: bool) -> String {
    match kind {
        "disk" => disk_said(&fixed_disks(), tr),
        "ram" => {
            let (used, total) = ram();
            ram_said(used, total, tr)
        }
        "slow" => crate::slow::said(&crate::slow::look(), tr),
        "cpu" => {
            let c = cpu_percent().round();
            if tr {
                format!("İşlemci kullanımı şu an %{c:.0}.")
            } else {
                format!("The processor is at {c:.0}% right now.")
            }
        }
        "ip" => match local_ip().filter(|ip| ip != "0.0.0.0") {
            Some(ip) if tr => format!("Yerel IP adresin: {ip}."),
            Some(ip) => format!("Your local IP address is {ip}."),
            None if tr => "Bir ağa bağlı değilsin.".into(),
            None => "You're not connected to a network.".into(),
        },
        _ => {
            let (d, h, m) = uptime();
            uptime_said(d, h, m, tr)
        }
    }
}

fn disk_said(disks: &[(char, f64, f64)], tr: bool) -> String {
    if disks.is_empty() {
        return if tr { "Disk bilgisi okunamadı.".into() } else { "Couldn't read the disks.".into() };
    }
    let one = |(l, free, total): &(char, f64, f64)| {
        let full = if *total > 0.0 { (100.0 - free / total * 100.0).round() } else { 0.0 };
        if tr {
            format!("{l}: {total:.0} GB, {free:.0} GB boş (%{full:.0} dolu)")
        } else {
            format!("{l}: {free:.0} GB free of {total:.0} GB ({full:.0}% full)")
        }
    };
    disks.iter().map(one).collect::<Vec<_>>().join("; ") + "."
}

fn ram_said(used: f64, total: f64, tr: bool) -> String {
    let pct = if total > 0.0 { (used / total * 100.0).round() } else { 0.0 };
    if tr {
        let used = format!("{used:.1}").replace('.', ",");
        format!("Bellek kullanımı %{pct:.0}: {total:.0} GB'ın {used} GB'ı dolu.")
    } else {
        format!("{used:.1} of {total:.0} GB of memory in use ({pct:.0}%).")
    }
}

fn uptime_said(d: u64, h: u64, m: u64, tr: bool) -> String {
    match (tr, d) {
        (true, 0) => format!("Bilgisayar {h} sa {m} dk'dır açık."),
        (true, _) => format!("Bilgisayar {d} gün {h} sa {m} dk'dır açık."),
        (false, 0) => format!("The PC has been on for {h} h {m} min."),
        (false, _) => format!("The PC has been on for {d} d {h} h {m} min."),
    }
}

/// The battery: how full it is, whether the charger is in, and how many seconds it lasts when
/// Windows can tell. None on a PC with no battery.
pub(crate) fn power() -> Option<(u8, bool, Option<u32>)> {
    let mut p = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut p) }.ok()?;
    (p.BatteryFlag != 128 && p.BatteryLifePercent <= 100).then(|| (p.BatteryLifePercent, p.ACLineStatus == 1, (p.BatteryLifeTime != u32::MAX).then_some(p.BatteryLifeTime)))
}

/// The battery as MoonAgent says it: "Pil %84, şarja takılı." or "Pil %62, yaklaşık 3 sa 20 dk yeter."
pub fn battery_text(tr: bool) -> String {
    battery_said(power(), tr)
}

fn battery_said(p: Option<(u8, bool, Option<u32>)>, tr: bool) -> String {
    let Some((pct, plugged, secs)) = p else {
        return if tr { "Bu bilgisayarda pil yok.".into() } else { "This PC has no battery.".into() };
    };
    // the time left means something only while it runs on the battery
    let left = secs.filter(|s| !plugged && *s >= 60).map(|s| {
        let (h, m) = (s / 3600, s % 3600 / 60);
        match (h, tr) {
            (0, true) => format!("{m} dk"),
            (0, false) => format!("{m} min"),
            (_, true) => format!("{h} sa {m} dk"),
            (_, false) => format!("{h} h {m} min"),
        }
    });
    match (plugged, left, tr) {
        (true, _, true) => format!("Pil %{pct}, şarja takılı."),
        (true, _, false) => format!("Battery at {pct}%, plugged in."),
        (false, Some(l), true) => format!("Pil %{pct}, yaklaşık {l} yeter."),
        (false, Some(l), false) => format!("Battery at {pct}%, about {l} left."),
        (false, None, true) => format!("Pil %{pct}."),
        (false, None, false) => format!("Battery at {pct}%."),
    }
}

/// Whether an app of that name runs with a window: matched by its program's name ("chrome",
/// "spotify"), never by a window's title, so "youtube" is not a browser showing YouTube.
pub fn running(query: &str) -> bool {
    windows().iter().any(|w| matches(query, &w.exe, "") && !protected(&w.exe))
}

/// Tests that open real windows take turns.
#[cfg(test)]
pub(crate) static UI_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Tests that drive the real desktop (open Notepad, type into the front window, close every
/// Notepad) only run on CI, never on a machine someone is working on. FOOLMOON_DESKTOP_TESTS=1
/// runs them locally.
#[cfg(test)]
pub(crate) fn desktop_tests() -> bool {
    let on = std::env::var_os("CI").is_some() || std::env::var_os("FOOLMOON_DESKTOP_TESTS").is_some();
    if !on {
        eprintln!("skipped: drives the desktop (set FOOLMOON_DESKTOP_TESTS=1 to run)");
    }
    on
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pc_is_described_in_a_sentence() {
        assert_eq!(disk_said(&[('C', 120.4, 476.8)], true), "C: 477 GB, 120 GB boş (%75 dolu).");
        assert_eq!(disk_said(&[('C', 120.4, 476.8), ('D', 900.0, 931.5)], false), "C: 120 GB free of 477 GB (75% full); D: 900 GB free of 932 GB (3% full).");
        assert_eq!(ram_said(9.84, 16.0, true), "Bellek kullanımı %62: 16 GB'ın 9,8 GB'ı dolu.");
        assert_eq!(ram_said(9.84, 16.0, false), "9.8 of 16 GB of memory in use (62%).");
        assert_eq!(uptime_said(0, 3, 5, true), "Bilgisayar 3 sa 5 dk'dır açık.");
        assert_eq!(uptime_said(2, 3, 5, false), "The PC has been on for 2 d 3 h 5 min.");
        let (used, total) = ram();
        assert!(total > 0.0 && used <= total);
    }

    #[test]
    fn the_battery_is_said_plainly() {
        assert_eq!(battery_said(None, true), "Bu bilgisayarda pil yok.");
        assert_eq!(battery_said(Some((84, true, None)), true), "Pil %84, şarja takılı.");
        assert_eq!(battery_said(Some((62, false, Some(12_000))), true), "Pil %62, yaklaşık 3 sa 20 dk yeter.");
        assert_eq!(battery_said(Some((62, false, Some(12_000))), false), "Battery at 62%, about 3 h 20 min left.");
        assert_eq!(battery_said(Some((9, false, Some(1_500))), true), "Pil %9, yaklaşık 25 dk yeter.");
        assert_eq!(battery_said(Some((50, false, None)), false), "Battery at 50%.");
        // while it charges Windows' time is not what is left on the battery
        assert_eq!(battery_said(Some((50, true, Some(3_600))), false), "Battery at 50%, plugged in.");
    }

    #[test]
    fn matching_names() {
        assert!(matches("spotify", r"C:\x\Spotify.exe", "Spotify Premium"));
        assert!(matches("vs code", r"C:\x\Code.exe", "main.rs - foolmoon"));
        assert!(matches("not defteri", r"C:\Windows\notepad.exe", "Untitled"));
        assert!(matches("Discord.exe", r"C:\x\Discord.exe", ""));
        assert!(!matches("", r"C:\x\Discord.exe", "Discord"));
        assert!(!matches("a", r"C:\x\Discord.exe", "Discord - a chat"));
        assert!(!matches("co", r"C:\x\Code.exe", "main.rs"));
        assert!(protected(r"C:\Windows\System32\audiodg.exe"));
        assert!(!matches("word", r"C:\x\chrome.exe", "Google Docs"));
        // parts of words mean nothing
        assert!(!matches("not", r"C:\x\chrome.exe", "Notlar - Google Chrome") && !matches("paint", r"C:\x\chrome.exe", "How to do repainting"));
        assert!(!matches("wordpad", r"C:\x\word.exe", ""), "another program's name around it");
        // the best fit alone is meant
        let open = vec![(r"C:\x\chrome.exe", "Spotify nasıl silinir - Chrome"), (r"C:\x\Spotify.exe", "Artist - Song")];
        let of = |x: &(&str, &str)| (x.0.to_string(), x.1.to_string());
        assert_eq!(meant("spotify", open.clone(), of), (Some(0), vec![open[1]]));
        assert_eq!(meant("spotify", open[..1].to_vec(), of), (Some(3), vec![open[0]]));
        assert_eq!(rank("epic games", r"C:\x\EpicGamesLauncher.exe", ""), Some(2));
        assert_eq!(rank("adobe premiere", r"C:\x\Adobe Premiere Pro.exe", ""), Some(1));
        assert_eq!(rank("discord uygulaması", r"C:\x\Discord.exe", ""), Some(1));
    }

    #[test]
    fn never_closes_system_processes() {
        assert!(protected(r"C:\Windows\System32\lsass.exe"));
        assert!(protected(r"C:\Windows\System32\svchost.exe"));
        assert!(!protected(r"C:\x\notepad.exe"));
    }

    #[test]
    fn lists_processes_and_system() {
        assert!(processes().iter().any(|p| p.exe.eq_ignore_ascii_case("cargo.exe") || p.exe.fold().contains("foolmoon")));
        let s = system_text(false);
        assert!(s.contains("RAM:") && s.contains("CPU:"), "{s}");
        println!("{s}");
    }

    /// Opens Notepad, finds it in the list, brings it forward and closes it again: the same
    /// path MoonAgent takes for "open/what's running/close".
    #[test]
    fn open_list_focus_close_notepad() {
        if !crate::procs::desktop_tests() {
            return;
        }
        let _ui = UI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let mut child = std::process::Command::new("notepad.exe").spawn().expect("notepad");
        let t0 = Instant::now();
        let mut found = false;
        while t0.elapsed() < Duration::from_secs(15) {
            if windows().iter().any(|w| stem(&w.exe) == "notepad") {
                found = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        if !found {
            let _ = child.kill();
            let _ = child.wait();
            panic!("notepad window not found; windows: {:?}", windows());
        }
        let list = running_text(true, false);
        println!("{list}");
        assert!(list.fold().contains("notepad"));
        assert!(focus("notepad", false).is_ok());
        let r = close("notepad", false, false).expect("close");
        println!("{r}");
        let t1 = Instant::now();
        while t1.elapsed() < Duration::from_secs(5) && windows().iter().any(|w| stem(&w.exe) == "notepad") {
            std::thread::sleep(Duration::from_millis(200));
        }
        let still = windows().iter().any(|w| stem(&w.exe) == "notepad");
        let _ = child.kill();
        let _ = child.wait();
        assert!(!still, "notepad still open: {r}");
    }
}

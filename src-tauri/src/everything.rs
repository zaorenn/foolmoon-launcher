//! Whole-PC file search through Everything (voidtools), when it runs: its index covers every
//! NTFS drive and answers in a few milliseconds. FoolMoon asks it the way its SDK does, with a
//! WM_COPYDATA query to its window and the answer coming back to a hidden window of ours, so
//! nothing of Everything has to be bundled. Without it, files.rs searches its own index.

use std::cell::RefCell;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WAIT_TIMEOUT, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowW, MsgWaitForMultipleObjects, PeekMessageW, RegisterClassW, SendMessageTimeoutW, HWND_MESSAGE, MSG, PM_REMOVE, QS_ALLINPUT, SMTO_ABORTIFHUNG, SMTO_BLOCK, WINDOW_EX_STYLE,
    WINDOW_STYLE, WM_COPYDATA, WM_USER, WNDCLASSW,
};

/// Everything 1.4 and the 1.5 alpha, which runs beside it under its own name.
const WINDOWS: [PCWSTR; 2] = [w!("EVERYTHING_TASKBAR_NOTIFICATION"), w!("EVERYTHING_TASKBAR_NOTIFICATION_(1.5a)")];
const IS_DB_LOADED: usize = 401;
const QUERY2: usize = 18;
/// Marks our answers among any other WM_COPYDATA the hidden window might get.
const REPLY: u32 = 0x464d_4f4e;

const NAME: u32 = 0x1;
const PATH: u32 = 0x2;
const FULL_PATH: u32 = 0x4;
const EXTENSION: u32 = 0x8;
const SIZE: u32 = 0x10;
const DATE_CREATED: u32 = 0x20;
const DATE_MODIFIED: u32 = 0x40;
const FOLDER: u32 = 0x1;

pub const SORT_NAME: u32 = 1;
pub const SORT_MODIFIED_NEWEST: u32 = 14;

/// One file or folder Everything found.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    /// The folder it is in.
    pub folder: String,
    pub dir: bool,
    pub size: u64,
    /// Seconds since 1970 (0 when Everything does not keep dates).
    pub mtime: u64,
}

impl Item {
    pub fn path(&self) -> String {
        if self.folder.is_empty() {
            self.name.clone()
        } else if self.folder.ends_with('\\') {
            format!("{}{}", self.folder, self.name)
        } else {
            format!("{}\\{}", self.folder, self.name)
        }
    }
}

/// Tests stand in for Everything under a window name of their own, so the real one may run beside
/// them.
#[cfg(test)]
static STAND_IN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(test)]
const STAND_IN_CLASS: PCWSTR = w!("FOOLMOON_TEST_EVERYTHING");

fn window() -> Option<HWND> {
    let find = |c: &PCWSTR| unsafe { FindWindowW(*c, PCWSTR::null()) }.ok().filter(|h| !h.is_invalid());
    #[cfg(test)]
    if STAND_IN.load(std::sync::atomic::Ordering::SeqCst) {
        return find(&STAND_IN_CLASS);
    }
    WINDOWS.iter().find_map(find)
}

/// Everything runs and has its index loaded.
pub fn ready() -> bool {
    let Some(h) = window() else { return false };
    let mut out = 0usize;
    let sent = unsafe { SendMessageTimeoutW(h, WM_USER, WPARAM(IS_DB_LOADED), LPARAM(0), SMTO_ABORTIFHUNG | SMTO_BLOCK, 300, Some(&mut out)) };
    sent.0 != 0 && out != 0
}

thread_local! {
    static ANSWER: RefCell<Option<Vec<u8>>> = const { RefCell::new(None) };
}

unsafe extern "system" fn reply_proc(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if msg == WM_COPYDATA && l.0 != 0 {
        let cds = &*(l.0 as *const COPYDATASTRUCT);
        if cds.dwData == REPLY as usize && !cds.lpData.is_null() {
            let bytes = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize).to_vec();
            ANSWER.with(|a| *a.borrow_mut() = Some(bytes));
            return LRESULT(1);
        }
    }
    DefWindowProcW(h, msg, w, l)
}

fn reply_class() -> PCWSTR {
    static DONE: OnceLock<()> = OnceLock::new();
    let cls = w!("FoolMoonEverythingReply");
    DONE.get_or_init(|| unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(reply_proc), hInstance: inst.into(), lpszClassName: cls, ..Default::default() });
    });
    cls
}

/// The query as Everything's SDK lays it out: seven 32-bit fields, then the search in UTF-16.
pub(crate) fn query_bytes(reply: u32, search: &str, max: u32, sort: u32) -> Vec<u8> {
    let mut b = Vec::with_capacity(28 + search.len() * 2 + 2);
    for v in [reply, REPLY, 0, 0, max, NAME | PATH | SIZE | DATE_MODIFIED, sort] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    for u in search.encode_utf16().chain([0]) {
        b.extend_from_slice(&u.to_le_bytes());
    }
    b
}

/// Up to `max` results for `search` (Everything's own syntax), sorted as asked; None when
/// Everything is not running or did not answer in time.
pub fn search(search: &str, max: u32, sort: u32) -> Option<Vec<Item>> {
    let ev = window()?;
    unsafe {
        let inst = GetModuleHandleW(None).unwrap_or_default();
        let me = CreateWindowExW(WINDOW_EX_STYLE(0), reply_class(), w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst.into()), None).ok()?;
        ANSWER.with(|a| a.borrow_mut().take());
        let bytes = query_bytes(me.0 as usize as u32, search, max, sort);
        let cds = COPYDATASTRUCT { dwData: QUERY2, cbData: bytes.len() as u32, lpData: bytes.as_ptr() as *mut _ };
        let mut taken = 0usize;
        // not SMTO_BLOCK: an Everything that answers before this returns needs our window to take it
        let sent = SendMessageTimeoutW(ev, WM_COPYDATA, WPARAM(me.0 as usize), LPARAM(&cds as *const _ as isize), SMTO_ABORTIFHUNG, 1000, Some(&mut taken));
        let mut answer = None;
        if sent.0 != 0 && taken != 0 {
            // the answer is sent to our window once the search is done; take messages until then
            let end = Instant::now() + Duration::from_millis(1500);
            loop {
                let mut msg = MSG::default();
                while PeekMessageW(&mut msg, Some(me), 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&msg);
                }
                answer = ANSWER.with(|a| a.borrow_mut().take());
                let left = end.saturating_duration_since(Instant::now());
                if answer.is_some() || left.is_zero() {
                    break;
                }
                if MsgWaitForMultipleObjects(None, false, left.as_millis() as u32, QS_ALLINPUT) == WAIT_TIMEOUT {
                    answer = ANSWER.with(|a| a.borrow_mut().take());
                    break;
                }
            }
        }
        let _ = DestroyWindow(me);
        answer.map(|b| parse(&b))
    }
}

/// Where Everything is installed, when it is: its usual folders, or where its uninstall entry says.
pub fn installed() -> Option<std::path::PathBuf> {
    use std::path::PathBuf;
    let mut c: Vec<PathBuf> = Vec::new();
    for var in ["ProgramW6432", "ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(p) = std::env::var_os(var).map(PathBuf::from) {
            c.push(p.join("Everything").join("Everything.exe"));
            c.push(p.join("Everything 1.5a").join("Everything64.exe"));
        }
    }
    let icon = crate::procs::reg(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\Everything", "DisplayIcon");
    if !icon.is_empty() {
        c.push(PathBuf::from(icon.split(',').next().unwrap_or_default().trim_matches('"')));
    }
    c.into_iter().find(|p| p.is_file())
}

/// Starts an installed Everything that is not running (to the tray, loading its index), at most
/// once a minute: a search asks on every key typed. True when it was started now.
pub fn wake() -> bool {
    static LAST: std::sync::Mutex<Option<Instant>> = std::sync::Mutex::new(None);
    if window().is_some() {
        return false;
    }
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_some_and(|t| t.elapsed() < Duration::from_secs(60)) {
            return false;
        }
        *last = Some(Instant::now());
    }
    start()
}

/// Starts an installed Everything that is not running, now. True when it was started. Tests
/// never start programs on the PC.
fn start() -> bool {
    if cfg!(test) || window().is_some() {
        return false;
    }
    let Some(exe) = installed() else { return false };
    std::process::Command::new(exe).arg("-startup").spawn().is_ok()
}

/// Installs Everything with winget, Windows' own installer, which asks for permission itself;
/// then starts it and waits (up to half a minute) for its index, so the search that follows covers
/// the whole PC. The error says what to do when winget is missing or the install failed.
pub fn install() -> Result<(), String> {
    crate::veil::shut()?;
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let tr = crate::tools::tr();
    let out = std::process::Command::new("winget")
        .args(["install", "--id", "voidtools.Everything", "--exact", "--silent", "--accept-package-agreements", "--accept-source-agreements", "--disable-interactivity"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|_| if tr { "Windows'un uygulama yükleyicisi (winget) bulunamadı. Everything'i voidtools.com'dan indirip kurabilirsin." } else { "Windows' app installer (winget) isn't here. Everything can be downloaded from voidtools.com." }.to_string())?;
    // winget says "already installed" with a non-zero code; then it only needs starting
    if out.status.success() || installed().is_some() {
        // started now, whatever a search tried a moment ago: that is what it was installed for
        start();
        let t = Instant::now();
        while !ready() && t.elapsed() < Duration::from_secs(30) {
            std::thread::sleep(Duration::from_millis(250));
        }
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stdout);
    let last = said.lines().map(str::trim).rfind(|l| !l.is_empty() && !l.chars().all(|c| "-\\|/█▒ ".contains(c))).unwrap_or("").to_string();
    Err(if tr { format!("Everything kurulamadı. {last}") } else { format!("Everything couldn't be installed. {last}") }.trim().to_string())
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
}

fn u64_at(b: &[u8], at: usize) -> Option<u64> {
    b.get(at..at + 8).map(|s| u64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]))
}

/// A length-prefixed UTF-16 string with its terminator; returns it and where the next field starts.
fn text_at(b: &[u8], at: usize) -> Option<(String, usize)> {
    let n = u32_at(b, at)? as usize;
    let start = at + 4;
    let raw = b.get(start..start + n * 2)?;
    let units: Vec<u16> = raw.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    Some((String::from_utf16_lossy(&units), start + n * 2 + 2))
}

/// Windows file time (100 ns since 1601) to seconds since 1970.
fn unix(ft: u64) -> u64 {
    if ft == 0 || ft == u64::MAX {
        0
    } else {
        (ft / 10_000_000).saturating_sub(11_644_473_600)
    }
}

/// Everything's answer (EVERYTHING_IPC_LIST2): a header, an index of items, then each item's
/// fields in a fixed order, only those it was asked for and has.
pub(crate) fn parse(b: &[u8]) -> Vec<Item> {
    let (Some(count), Some(flags)) = (u32_at(b, 4), u32_at(b, 12)) else { return Vec::new() };
    let mut out = Vec::with_capacity(count.min(1000) as usize);
    for i in 0..count as usize {
        let (Some(kind), Some(data)) = (u32_at(b, 20 + i * 8), u32_at(b, 24 + i * 8)) else { break };
        let mut at = data as usize;
        let mut it = Item { name: String::new(), folder: String::new(), dir: kind & FOLDER != 0, size: 0, mtime: 0 };
        let mut ok = true;
        for f in [NAME, PATH, FULL_PATH, EXTENSION, SIZE, DATE_CREATED, DATE_MODIFIED] {
            if flags & f == 0 {
                continue;
            }
            let step = match f {
                NAME | PATH | FULL_PATH | EXTENSION => text_at(b, at).map(|(s, next)| {
                    match f {
                        NAME => it.name = s,
                        PATH => it.folder = s,
                        _ => {}
                    }
                    next
                }),
                _ => u64_at(b, at).map(|v| {
                    match f {
                        SIZE if v != u64::MAX => it.size = v,
                        DATE_MODIFIED => it.mtime = unix(v),
                        _ => {}
                    }
                    at + 8
                }),
            };
            match step {
                Some(next) => at = next,
                None => {
                    ok = false;
                    break;
                }
            }
        }
        if ok && !it.name.is_empty() {
            out.push(it);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An answer laid out as Everything sends it.
    pub(crate) fn answer(items: &[(&str, &str, bool, u64, u64)]) -> Vec<u8> {
        let flags = NAME | PATH | SIZE | DATE_MODIFIED;
        let head = 20 + items.len() * 8;
        let mut data: Vec<u8> = Vec::new();
        let mut index: Vec<u8> = Vec::new();
        for (name, folder, dir, size, ft) in items {
            index.extend_from_slice(&(if *dir { FOLDER } else { 0 }).to_le_bytes());
            index.extend_from_slice(&((head + data.len()) as u32).to_le_bytes());
            for s in [name, folder] {
                let u: Vec<u16> = s.encode_utf16().collect();
                data.extend_from_slice(&(u.len() as u32).to_le_bytes());
                u.iter().chain([0u16].iter()).for_each(|c| data.extend_from_slice(&c.to_le_bytes()));
            }
            data.extend_from_slice(&size.to_le_bytes());
            data.extend_from_slice(&ft.to_le_bytes());
        }
        let mut b = Vec::new();
        for v in [items.len() as u32 + 10, items.len() as u32, 0, flags, SORT_NAME] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend(index);
        b.extend(data);
        b
    }

    #[test]
    fn everythings_answer_is_read_field_by_field() {
        // 2026-12-09 12:00:00 UTC as a Windows file time
        let ft = (1_796_817_600u64 + 11_644_473_600) * 10_000_000;
        let b = answer(&[("Rapor 2026.docx", "C:\\Users\\a\\Belgeler", false, 48_213, ft), ("Ödevler", "D:\\", true, u64::MAX, 0)]);
        let got = parse(&b);
        assert_eq!(got.len(), 2);
        assert_eq!(got[0], Item { name: "Rapor 2026.docx".into(), folder: "C:\\Users\\a\\Belgeler".into(), dir: false, size: 48_213, mtime: 1_796_817_600 });
        assert_eq!(got[0].path(), "C:\\Users\\a\\Belgeler\\Rapor 2026.docx");
        assert_eq!(got[1], Item { name: "Ödevler".into(), folder: "D:\\".into(), dir: true, size: 0, mtime: 0 });
        assert_eq!(got[1].path(), "D:\\Ödevler");
        // cut short anywhere, it keeps what is whole and never reads past the end
        for n in 0..b.len() {
            assert!(parse(&b[..n]).len() <= 2);
        }
        assert!(parse(&[]).is_empty());
    }

    #[test]
    fn a_query_is_laid_out_as_everythings_sdk_does() {
        let b = query_bytes(0x0012_3456, "ödev", 50, SORT_MODIFIED_NEWEST);
        assert_eq!(u32_at(&b, 0), Some(0x0012_3456));
        assert_eq!(u32_at(&b, 4), Some(REPLY));
        assert_eq!(u32_at(&b, 16), Some(50));
        assert_eq!(u32_at(&b, 20), Some(NAME | PATH | SIZE | DATE_MODIFIED));
        assert_eq!(u32_at(&b, 24), Some(14));
        let text: Vec<u16> = b[28..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
        assert_eq!(text, "ödev".encode_utf16().chain([0]).collect::<Vec<_>>());
    }

    static ASKED: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    /// Answer later, after the query has returned, as a busy Everything does.
    static LATER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    static OWED: std::sync::Mutex<Option<(usize, u32)>> = std::sync::Mutex::new(None);
    const SEND_OWED: u32 = WM_USER + 7;

    unsafe fn send_answer(from: HWND, reply: usize, id: u32) {
        use windows::Win32::UI::WindowsAndMessaging::SendMessageW;
        let ans = answer(&[("rapor.docx", r"C:\Users\a\Documents", false, 1234, 0), ("Raporlar", r"D:\", true, 0, 0)]);
        let back = COPYDATASTRUCT { dwData: id as usize, cbData: ans.len() as u32, lpData: ans.as_ptr() as *mut _ };
        SendMessageW(HWND(reply as *mut _), WM_COPYDATA, Some(WPARAM(from.0 as usize)), Some(LPARAM(&back as *const _ as isize)));
    }

    /// A stand-in for Everything's window: it says its index is loaded and answers a query either
    /// at once, from inside the query's own message, or a moment after it.
    unsafe extern "system" fn stand_in(h: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, PostQuitMessage, WM_DESTROY};
        if msg == WM_USER && w.0 == IS_DB_LOADED {
            return LRESULT(1);
        }
        if msg == WM_DESTROY {
            PostQuitMessage(0);
        }
        if msg == SEND_OWED {
            if let Some((reply, id)) = OWED.lock().unwrap().take() {
                send_answer(h, reply, id);
            }
            return LRESULT(0);
        }
        if msg == WM_COPYDATA {
            let cds = &*(l.0 as *const COPYDATASTRUCT);
            if cds.dwData == QUERY2 {
                let q = std::slice::from_raw_parts(cds.lpData as *const u8, cds.cbData as usize);
                let (reply, id) = (u32_at(q, 0).unwrap() as usize, u32_at(q, 4).unwrap());
                let units: Vec<u16> = q[28..].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|u| *u != 0).collect();
                ASKED.lock().unwrap().push(String::from_utf16_lossy(&units));
                if LATER.load(std::sync::atomic::Ordering::Relaxed) {
                    *OWED.lock().unwrap() = Some((reply, id));
                    let _ = PostMessageW(Some(h), SEND_OWED, WPARAM(0), LPARAM(0));
                } else {
                    send_answer(h, reply, id);
                }
                return LRESULT(1);
            }
        }
        DefWindowProcW(h, msg, w, l)
    }

    #[test]
    fn a_search_goes_to_everything_and_its_answer_comes_back() {
        use windows::Win32::UI::WindowsAndMessaging::{GetMessageW, PostMessageW, TranslateMessage, WM_CLOSE};
        STAND_IN.store(true, std::sync::atomic::Ordering::SeqCst);
        let (tx, rx) = std::sync::mpsc::channel::<usize>();
        let t = std::thread::spawn(move || unsafe {
            let inst = GetModuleHandleW(None).unwrap_or_default();
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(stand_in), hInstance: inst.into(), lpszClassName: STAND_IN_CLASS, ..Default::default() });
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), STAND_IN_CLASS, w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, None, None, Some(inst.into()), None).unwrap();
            tx.send(h.0 as usize).unwrap();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
        let h = HWND(rx.recv().unwrap() as *mut _);
        assert!(ready());
        let got = search("rapor ödev", 50, SORT_NAME).expect("an answer");
        assert_eq!(got.iter().map(Item::path).collect::<Vec<_>>(), [r"C:\Users\a\Documents\rapor.docx", r"D:\Raporlar"]);
        assert!(got[1].dir);
        assert_eq!(ASKED.lock().unwrap().as_slice(), ["rapor ödev"]);
        // the hidden window is gone after each search, and the next one works the same
        assert_eq!(search("x", 5, SORT_NAME).map(|v| v.len()), Some(2));
        // an answer that comes after the query has returned is waited for
        LATER.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(search("later", 5, SORT_NAME).map(|v| v.len()), Some(2));
        assert_eq!(ASKED.lock().unwrap().last().map(String::as_str), Some("later"));
        unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap() };
        t.join().unwrap();
        assert!(!ready());
        assert!(search("rapor", 5, SORT_NAME).is_none());
        STAND_IN.store(false, std::sync::atomic::Ordering::SeqCst);
    }

    /// The real Everything, so only run by hand on a PC where it runs (tests start no programs;
    /// the app itself starts it when a search needs it): it finds this very file at once.
    #[test]
    #[ignore]
    fn the_real_everything_finds_a_file_at_once() {
        assert!(window().is_some(), "Everything is not running here: start it (its tray icon), then run this again");
        let t0 = Instant::now();
        while !ready() && t0.elapsed() < Duration::from_secs(90) {
            std::thread::sleep(Duration::from_millis(250));
        }
        assert!(ready(), "Everything did not come up with its index");
        let me = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("everything.rs");
        let me = me.to_string_lossy().to_string();
        let t = Instant::now();
        let got = search(&format!("\"{me}\""), 10, SORT_NAME).expect("an answer");
        let took = t.elapsed();
        eprintln!("{} found in {took:?}", got.len());
        assert!(got.iter().any(|i| i.path().eq_ignore_ascii_case(&me) && !i.dir && i.size > 1000 && i.mtime > 1_700_000_000), "{got:?}");
        assert!(took < Duration::from_millis(500), "took {took:?}");
        // a plain word, sorted by when it changed: many answers, newest first
        let many = search("everything.rs", 50, SORT_MODIFIED_NEWEST).expect("an answer");
        assert!(!many.is_empty());
        assert!(many.windows(2).all(|w| w[0].mtime >= w[1].mtime), "newest first");
    }
}

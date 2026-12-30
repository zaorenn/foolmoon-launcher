//! Clipboard history. A hidden message-only window listens for WM_CLIPBOARDUPDATE and records
//! text, links, colours, images and copied files, with the app they came from. Content that a
//! password manager marks as private (ExcludeClipboardContentFromMonitorProcessing,
//! CanIncludeInClipboardHistory = 0) is never stored. No entry limit beyond a safety cap. The list
//! and its pictures are sealed for this Windows account on disk (vault.rs).

use crate::Lock;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock, TryLockError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::DataExchange::{
    AddClipboardFormatListener, CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardOwner, IsClipboardFormatAvailable, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::Foundation::GlobalFree;
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE, GMEM_ZEROINIT};
use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, GetWindowThreadProcessId, RegisterClassW, TranslateMessage, HWND_MESSAGE, MSG,
    WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW,
};

const CF_UNICODETEXT: u32 = 13;
const CF_HDROP: u32 = 15;
const CF_DIB: u32 = 8;
const WM_CLIPBOARDUPDATE: u32 = 0x031D;
const CAP: usize = 20_000;
/// Password managers whose copies stay out of the history even when they don't mark them private.
const PRIVATE_APPS: [&str; 10] = ["keepass", "keepassxc", "1password", "bitwarden", "lastpass", "dashlane", "enpass", "nordpass", "roboform", "keeper"];
/// Until when (Unix ms) nothing copied is kept: "pause the history" from the launcher.
static PAUSED_UNTIL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Until when (Unix ms) FoolMoon's own short-lived copies are not kept: reading a selection.
static QUIET_UNTIL: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Keeps whatever lands on the clipboard in the next `ms` out of the history.
pub fn quiet(ms: u64) {
    QUIET_UNTIL.store(now() + ms, std::sync::atomic::Ordering::Relaxed);
}

/// Stops keeping copies for `minutes` (0 resumes). Returns until when, in Unix ms (0 = not paused).
pub fn pause(minutes: u32) -> u64 {
    let until = if minutes == 0 { 0 } else { now() + u64::from(minutes.min(24 * 60)) * 60_000 };
    PAUSED_UNTIL.store(until, std::sync::atomic::Ordering::Relaxed);
    if let Some(h) = HIST.get() {
        let _ = h.app.emit("clip-paused", until);
    }
    until
}
/// Until when the history is paused (Unix ms), or 0.
pub fn paused_until() -> u64 {
    let u = PAUSED_UNTIL.load(std::sync::atomic::Ordering::Relaxed);
    if u > now() { u } else { 0 }
}
/// A program the user (or the list above) keeps out of the history. `app` is the file name
/// without ".exe", as `owner_app` gives it.
fn skipped(app: &str, own: &[String]) -> bool {
    let a = app.to_lowercase();
    !a.is_empty() && (PRIVATE_APPS.contains(&a.as_str()) || own.iter().any(|s| s.trim().to_lowercase().trim_end_matches(".exe") == a))
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Clip {
    pub id: String,
    /// text | link | code | color | image | files
    pub kind: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub w: u32,
    #[serde(default)]
    pub h: u32,
    #[serde(default)]
    pub app: String,
    pub time: u64,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub copies: u32,
    /// A picture's sum and how many bytes it takes, so that the same one is known without reading every older one. 0: not known yet.
    #[serde(default, skip_serializing_if = "none")]
    pub sum: u64,
    #[serde(default, skip_serializing_if = "none")]
    pub size: u64,
}
fn none(n: &u64) -> bool {
    *n == 0
}
/// FNV-1a over the bytes; never 0.
fn sum_of(b: &[u8]) -> u64 {
    b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)).max(1)
}
/// The pictures of the history take at most this much; the oldest that are not pinned go first.
const PICTURES: u64 = 1 << 30;

pub struct History {
    dir: PathBuf,
    pub items: Mutex<Vec<Clip>>,
    app: AppHandle,
}

pub static HIST: OnceLock<History> = OnceLock::new();

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// The text copied last; nothing that was marked private is ever in the list.
pub fn newest_text() -> Option<String> {
    let l = HIST.get()?.items.guard();
    l.iter().filter(|c| !c.text.is_empty()).max_by_key(|c| c.time).map(|c| c.text.clone())
}

impl History {
    fn file(&self) -> PathBuf {
        self.dir.join("history.json")
    }
    /// An entry's picture. The id comes from the window, so only its letters and digits are used:
    /// "..\x" cannot reach outside the history's folder.
    pub fn img(&self, id: &str) -> PathBuf {
        let id: String = id.chars().filter(char::is_ascii_alphanumeric).take(40).collect();
        self.dir.join("img").join(format!("{}.png", if id.is_empty() { "none" } else { &id }))
    }
    /// Written in a moment, together with whatever else is copied until then: the whole list is written each time.
    fn save_soon(&self) {
        static WAITS: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let Some(taken) = crate::Taken::take(&WAITS) else { return };
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            drop(taken);
            if let Some(h) = HIST.get() {
                h.save();
            }
        });
    }
    pub fn save(&self) {
        // serialised under the lock, written whole: two saves at once cannot interleave
        let bytes = serde_json::to_vec(&*self.items.guard()).unwrap_or_default();
        let _ = crate::vault::write(&self.file(), &bytes);
    }
    fn add(&self, mut c: Clip, png: Option<Vec<u8>>) -> String {
        if let Some(p) = &png {
            (c.sum, c.size) = (sum_of(p), p.len() as u64);
        }
        let chosen_id = {
            let mut items = self.items.guard();
            // pictures kept by an older version: of those with the same measures the sum is made once
            if c.kind == "image" {
                for o in items.iter_mut().filter(|o| o.kind == "image" && o.sum == 0 && o.w == c.w && o.h == c.h) {
                    if let Some(b) = crate::vault::read(&self.img(&o.id)) {
                        (o.sum, o.size) = (sum_of(&b), b.len() as u64);
                    }
                }
            }
            // Same content again: move the old entry to the top instead of duplicating it.
            let same = |o: &Clip| o.kind == c.kind && o.text == c.text && o.files == c.files && (c.kind != "image" || (o.w == c.w && o.h == c.h && o.sum == c.sum && o.size == c.size && o.sum != 0));
            if let Some(i) = items.iter().position(same) {
                let mut o = items.remove(i);
                o.time = c.time;
                o.copies += 1;
                if !c.app.is_empty() {
                    o.app = c.app.clone();
                }
                let id = o.id.clone();
                items.insert(0, o);
                id
            } else {
                if let Some(p) = &png {
                    let _ = crate::vault::write(&self.img(&c.id), p);
                }
                let id = c.id.clone();
                c.copies = 1;
                items.insert(0, c);
                while items.len() > CAP {
                    if let Some(pos) = items.iter().rposition(|x| !x.pinned) {
                        let old = items.remove(pos);
                        let _ = std::fs::remove_file(self.img(&old.id));
                    } else {
                        break;
                    }
                }
                let mut all: u64 = items.iter().map(|x| x.size).sum();
                while all > PICTURES {
                    let Some(pos) = items.iter().rposition(|x| !x.pinned && x.size > 0).filter(|p| *p > 0) else { break };
                    let old = items.remove(pos);
                    all -= old.size;
                    let _ = std::fs::remove_file(self.img(&old.id));
                }
                id
            }
        };
        self.prune();
        self.save_soon();
        let _ = self.app.emit("clip-changed", ());
        chosen_id
    }
    /// Forgets unpinned entries older than the days set in Settings. Returns whether any went.
    pub fn prune(&self) -> bool {
        let days = crate::settings::get().clip_days;
        if days == 0 {
            return false;
        }
        let cut = now().saturating_sub(u64::from(days) * 86_400_000);
        let mut items = self.items.guard();
        let before = items.len();
        items.retain(|c| {
            let keep = c.pinned || c.time >= cut;
            if !keep {
                let _ = std::fs::remove_file(self.img(&c.id));
            }
            keep
        });
        before != items.len()
    }
}


/* ---------- reading the clipboard ---------- */

/// The clipboard, open for this thread alone; closed when it goes out of scope.
#[must_use = "the clipboard closes again as soon as this is dropped"]
pub struct Held(#[allow(dead_code)] MutexGuard<'static, ()>);

impl Drop for Held {
    fn drop(&mut self) {
        // before the turn is given up, which happens after this
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

static TURN: Mutex<()> = Mutex::new(());

/// This thread's turn at the clipboard, or None when another thread kept it for all of `wait`.
fn turn(wait: Duration) -> Option<MutexGuard<'static, ()>> {
    let end = Instant::now() + wait;
    loop {
        match TURN.try_lock() {
            Ok(g) => return Some(g),
            Err(TryLockError::Poisoned(g)) => return Some(g.into_inner()),
            Err(TryLockError::WouldBlock) if Instant::now() >= end => return None,
            Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(5)),
        }
    }
}

/// Opens the clipboard, waiting a moment while another program has it open: most hold it for a
/// few milliseconds, and giving up at once made a copy or paste fail for no reason anyone could see.
///
/// Windows keeps other programs out while it is open, but not the other threads of this one: a
/// second one opens it too, and the first to close it frees the memory the other is still reading.
/// Two copies in quick succession, one of them a picture, took FoolMoon down that way. So the
/// threads take turns.
pub fn open() -> Option<Held> {
    let turn = turn(Duration::from_secs(2))?;
    for i in 0..10 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            return Some(Held(turn));
        }
        if i < 9 {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    None
}

/// What is on the clipboard now that is not words.
pub enum Things {
    Files(Vec<String>),
    /// As PNG.
    Picture(Vec<u8>),
}
pub fn things() -> Option<Things> {
    let held = open()?;
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP).is_ok() {
            return read_files().map(Things::Files);
        }
        let b = read_dib()?;
        drop(held);
        dib_png(&b).map(|p| Things::Picture(p.0))
    }
}

/// Everything that was on the clipboard, format by format, to put back after borrowing it (to copy
/// the selected text, or to paste a result over it). Only its text was put back before: a picture,
/// files copied in Explorer or formatted text were lost, and an empty clipboard kept the selection.
pub struct Saved(Vec<(u32, Kept)>);

enum Kept {
    Memory(Vec<u8>),
    /// A drawing (Excel, Word) is a handle, not memory; its bytes are kept instead.
    Metafile(Vec<u8>),
}

/// Formats that cannot be copied byte for byte: GDI handles and an app's private ones. A bitmap is
/// still kept, as the CF_DIB Windows offers alongside it, and becomes a bitmap again from that.
fn keepable(f: u32) -> bool {
    const BITMAP: u32 = 2;
    const METAFILEPICT: u32 = 3;
    const PALETTE: u32 = 9;
    !(matches!(f, BITMAP | METAFILEPICT | PALETTE) || (0x80..=0x8F).contains(&f) || (0x200..=0x3FF).contains(&f))
}

const ENHMETAFILE: u32 = 14;

impl Saved {
    pub fn take() -> Option<Saved> {
        use windows::Win32::Graphics::Gdi::{GetEnhMetaFileBits, HENHMETAFILE};
        use windows::Win32::System::DataExchange::EnumClipboardFormats;
        let held = open()?;
        let mut out = Vec::new();
        let mut total = 0usize;
        unsafe {
            let mut list = Vec::new();
            let mut f = 0;
            loop {
                f = EnumClipboardFormats(f);
                if f == 0 {
                    break;
                }
                list.push(f);
            }
            // An app may make a format only when it is asked for (Excel, for a large range, takes its
            // time over each). Past a moment only the ones every app reads are still asked for: text,
            // a picture, files, HTML, RTF, PNG.
            let common: Vec<u32> = [13, 1, 7, 16, 8, 17, 15]
                .into_iter()
                .chain([w!("HTML Format"), w!("Rich Text Format"), w!("PNG"), w!("Preferred DropEffect"), w!("Shell IDList Array"), w!("FileNameW")].map(|n| fmt(n)))
                .collect();
            let t0 = std::time::Instant::now();
            for f in list {
                if !keepable(f) || (t0.elapsed() > std::time::Duration::from_millis(1500) && !common.contains(&f)) {
                    continue;
                }
                let Ok(h) = GetClipboardData(f) else { continue };
                if f == ENHMETAFILE {
                    let e = HENHMETAFILE(h.0);
                    let n = GetEnhMetaFileBits(e, None) as usize;
                    let mut b = vec![0u8; n];
                    if n > 0 && GetEnhMetaFileBits(e, Some(&mut b)) as usize == n {
                        total += n;
                        out.push((f, Kept::Metafile(b)));
                    }
                    continue;
                }
                let g = HGLOBAL(h.0);
                let n = GlobalSize(g);
                // a screenshot is tens of MB; past a few hundred, what is left is not worth the memory
                if n == 0 || total + n > 400 << 20 {
                    continue;
                }
                let p = GlobalLock(g) as *const u8;
                if p.is_null() {
                    continue;
                }
                out.push((f, Kept::Memory(std::slice::from_raw_parts(p, n).to_vec())));
                let _ = GlobalUnlock(g);
                total += n;
            }
        }
        drop(held);
        Some(Saved(out))
    }

    /// Puts it all back, in the order the app that copied it chose.
    pub fn put_back(&self) -> bool {
        use windows::Win32::Graphics::Gdi::{DeleteEnhMetaFile, SetEnhMetaFileBits};
        let Some(_held) = open() else { return false };
        unsafe {
            let _ = EmptyClipboard();
            for (f, k) in &self.0 {
                match k {
                    Kept::Memory(b) => {
                        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, b.len()) else { continue };
                        let p = GlobalLock(g) as *mut u8;
                        if p.is_null() {
                            let _ = GlobalFree(Some(g));
                            continue;
                        }
                        std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
                        let _ = GlobalUnlock(g);
                        // the clipboard owns the memory only once it took it
                        if SetClipboardData(*f, Some(HANDLE(g.0))).is_err() {
                            let _ = GlobalFree(Some(g));
                        }
                    }
                    Kept::Metafile(b) => {
                        let e = SetEnhMetaFileBits(b);
                        if !e.is_invalid() && SetClipboardData(*f, Some(HANDLE(e.0))).is_err() {
                            let _ = DeleteEnhMetaFile(Some(e));
                        }
                    }
                }
            }
            // an empty clipboard stays empty
            if !self.0.is_empty() {
                mark_passing();
            }
        }
        true
    }
}

/// A new entry's id: its time, nudged on when two copies land in the same millisecond, so pinning
/// or deleting one never touches the other.
fn new_id() -> String {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let t = now();
    let prev = LAST.fetch_max(t, std::sync::atomic::Ordering::Relaxed);
    let t = if prev >= t { LAST.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1 } else { t };
    format!("c{t}")
}

unsafe fn fmt(name: PCWSTR) -> u32 {
    RegisterClipboardFormatW(name)
}

/// Marks what FoolMoon just put on the open clipboard as passing through: Windows' clipboard
/// history (Win+V), the cloud clipboard and other clipboard managers leave it out, as they do a
/// password manager's copy. For text put there only to be pasted, and for what was there before
/// coming back, which the history already has: both used to land in Win+V as new copies.
pub unsafe fn mark_passing() {
    for name in [w!("ExcludeClipboardContentFromMonitorProcessing"), w!("CanIncludeInClipboardHistory"), w!("CanUploadToCloudClipboard")] {
        // a DWORD 0 ("no") for the last two; any data at all for the first
        let Ok(g) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 4) else { continue };
        if SetClipboardData(fmt(name), Some(HANDLE(g.0))).is_err() {
            let _ = GlobalFree(Some(g));
        }
    }
}

unsafe fn global_bytes(h: HANDLE) -> Option<Vec<u8>> {
    let g = HGLOBAL(h.0);
    let n = GlobalSize(g);
    let p = GlobalLock(g) as *const u8;
    if p.is_null() || n == 0 {
        return None;
    }
    let v = std::slice::from_raw_parts(p, n).to_vec();
    let _ = GlobalUnlock(g);
    Some(v)
}

/// Text larger than this is left out of the history, as Windows' own does (4 MB). A whole log copied
/// was kept in full, written again with every copy after it and sent to the launcher each time the
/// history opened.
const MAX_TEXT: usize = 4 << 20;

unsafe fn read_text() -> Option<String> {
    let h = GetClipboardData(CF_UNICODETEXT).ok()?;
    if GlobalSize(HGLOBAL(h.0)) > MAX_TEXT {
        return None;
    }
    let b = global_bytes(h)?;
    let u: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&u))
}

unsafe fn read_files() -> Option<Vec<String>> {
    let h = GetClipboardData(CF_HDROP).ok()?;
    let drop = HDROP(h.0);
    let n = DragQueryFileW(drop, u32::MAX, None);
    let mut out = Vec::new();
    for i in 0..n {
        let len = DragQueryFileW(drop, i, None) as usize;
        let mut buf = vec![0u16; len + 1];
        DragQueryFileW(drop, i, Some(&mut buf));
        out.push(String::from_utf16_lossy(&buf[..len]));
    }
    (!out.is_empty()).then_some(out)
}

/// The picture on the open clipboard as it is (CF_DIB), copied out so the clipboard can be closed
/// before the slow part.
unsafe fn read_dib() -> Option<Vec<u8>> {
    global_bytes(GetClipboardData(CF_DIB).ok()?)
}

/// A CF_DIB picture (24/32-bit) as PNG. Other bit depths are skipped.
fn dib_png(b: &[u8]) -> Option<(Vec<u8>, u32, u32)> {
    if b.len() < 40 {
        return None;
    }
    let rd32 = |o: usize| i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let hsize = usize::try_from(rd32(0)).ok().filter(|&n| (40..=124).contains(&n))?;
    let w = rd32(4);
    let hh = rd32(8);
    let bpp = u16::from_le_bytes([b[14], b[15]]) as usize;
    let comp = rd32(16);
    let clr_used = usize::try_from(rd32(32)).ok().filter(|&n| n <= 256)?;
    // 16k on a side is far past any screen; a header claiming more is broken
    if w <= 0 || hh == 0 || w > 16_384 || hh.unsigned_abs() > 16_384 || !(bpp == 24 || bpp == 32) {
        return None;
    }
    let (w, top_down, h) = (w as usize, hh < 0, hh.unsigned_abs() as usize);
    let masks = if comp == 3 && hsize == 40 { 12 } else { 0 };
    let off = hsize + masks + clr_used * 4;
    let stride = (w * bpp / 8 + 3) & !3;
    if stride.checked_mul(h).and_then(|n| n.checked_add(off)).is_none_or(|end| b.len() < end) {
        return None;
    }
    let mut px = Vec::with_capacity(w * h * 4);
    let mut any_alpha = false;
    for y in 0..h {
        let row = if top_down { y } else { h - 1 - y };
        let r = &b[off + row * stride..];
        for x in 0..w {
            let p = &r[x * bpp / 8..];
            let a = if bpp == 32 { p[3] } else { 255 };
            any_alpha |= bpp == 32 && a != 0;
            px.extend_from_slice(&[p[2], p[1], p[0], a]);
        }
    }
    if bpp == 32 && !any_alpha {
        px.chunks_mut(4).for_each(|c| c[3] = 255);
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().ok()?;
        wr.write_image_data(&px).ok()?;
    }
    Some((out, w as u32, h as u32))
}

unsafe fn owner_app() -> String {
    let Ok(hw) = GetClipboardOwner() else { return String::new() };
    let mut pid = 0u32;
    GetWindowThreadProcessId(hw, Some(&mut pid));
    if pid == 0 {
        return String::new();
    }
    let Ok(ph) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
    let mut buf = [0u16; 512];
    let mut len = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(ph, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
    let _ = windows::Win32::Foundation::CloseHandle(ph);
    if !ok {
        return String::new();
    }
    let path = String::from_utf16_lossy(&buf[..len as usize]);
    path.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").trim_end_matches(".EXE").to_string()
}


pub(crate) fn kind_of(t: &str) -> &'static str {
    let s = t.trim();
    if !s.contains(char::is_whitespace) && (s.starts_with("http://") || s.starts_with("https://") || s.starts_with("www.")) {
        "link"
    } else if (s.len() == 7 || s.len() == 4 || s.len() == 9) && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()) || s.starts_with("rgb(") || s.starts_with("rgba(") || s.starts_with("hsl(") {
        "color"
    } else if is_code(s) {
        "code"
    } else {
        "text"
    }
}

/// Whether copied text is code or a command rather than words: a shell command (`git push`, `cargo build`), or lines that
/// end the way code does and hold its signs. Words with a semicolon or a bracket here and there stay text. Pure.
pub(crate) fn is_code(s: &str) -> bool {
    const COMMANDS: [&str; 34] = ["git ", "cargo ", "npm ", "npx ", "pnpm ", "yarn ", "node ", "python ", "py ", "pip ", "cd ", "ls", "dir ", "mkdir ", "rm ", "cp ", "mv ", "docker ", "kubectl ", "winget ", "choco ", "scoop ", "curl ", "wget ", "ssh ", "sudo ", "echo ", "cat ", "grep ", "code ", "Get-", "Set-", "New-", "Remove-"];
    let s = s.trim();
    if s.is_empty() || s.len() > 20_000 {
        return false;
    }
    let lines: Vec<&str> = s.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let first = lines.first().copied().unwrap_or("");
    let first = first.strip_prefix("$ ").or_else(|| first.strip_prefix("> ")).or_else(|| first.strip_prefix("PS> ")).unwrap_or(first);
    if lines.len() <= 3 && COMMANDS.iter().any(|c| first.starts_with(c) && (c.ends_with(' ') || c.ends_with('-') || first.len() == c.len() || first[c.len()..].starts_with(' '))) {
        return true;
    }
    let ends = lines.iter().filter(|l| l.ends_with(';') || l.ends_with('{') || l.ends_with('}') || l.ends_with("};") || l.ends_with("=>") || l.ends_with(':') && (l.starts_with("def ") || l.starts_with("if ") || l.starts_with("for ") || l.starts_with("class "))).count();
    let marks = ["=>", "->", "::", "()", "!=", "==", "&&", "||", "fn ", "let ", "const ", "function ", "return ", "import ", "#include", "public ", "def ", "</"].iter().filter(|m| s.contains(*m)).count();
    (lines.len() >= 2 && ends * 2 >= lines.len() && marks >= 1) || (lines.len() == 1 && ends == 1 && marks >= 2)
}

fn capture() {
    let Some(hist) = HIST.get() else { return };
    // The owner may still be writing; a short wait avoids reading half-set data.
    std::thread::sleep(std::time::Duration::from_millis(40));
    if OWN.load(std::sync::atomic::Ordering::Acquire) == unsafe { windows::Win32::System::DataExchange::GetClipboardSequenceNumber() } {
        return;
    }
    unsafe {
        let Some(held) = open() else { return };
        let private = IsClipboardFormatAvailable(fmt(w!("ExcludeClipboardContentFromMonitorProcessing"))).is_ok()
            || IsClipboardFormatAvailable(fmt(w!("Clipboard Viewer Ignore"))).is_ok()
            || {
                let f = fmt(w!("CanIncludeInClipboardHistory"));
                // a DWORD: 0 means "keep out of history"; only its first byte being 0 is not enough
                IsClipboardFormatAvailable(f).is_ok() && GetClipboardData(f).ok().and_then(|h| global_bytes(h)).is_some_and(|b| b.len() >= 4 && b[..4] == [0, 0, 0, 0])
            };
        let app = owner_app();
        let mut entry: Option<(Clip, Option<Vec<u8>>)> = None;
        let mut dib = None;
        // paused from the launcher, or copied from a program kept out of the history
        let private = private || paused_until() > 0 || QUIET_UNTIL.load(std::sync::atomic::Ordering::Relaxed) > now() || skipped(&app, &crate::settings::get().clip_skip);
        if !private {
            let base = |kind: &str| Clip { id: new_id(), kind: kind.into(), text: String::new(), files: vec![], w: 0, h: 0, app: app.clone(), time: now(), pinned: false, copies: 0, sum: 0, size: 0 };
            if IsClipboardFormatAvailable(CF_HDROP).is_ok() {
                if let Some(files) = read_files() {
                    entry = Some((Clip { files, ..base("files") }, None));
                }
            } else if IsClipboardFormatAvailable(CF_UNICODETEXT).is_ok() {
                if let Some(t) = read_text().filter(|t| !t.trim().is_empty()) {
                    entry = Some((Clip { kind: kind_of(&t).into(), text: t, ..base("text") }, None));
                }
            } else if IsClipboardFormatAvailable(CF_DIB).is_ok() {
                dib = read_dib().map(|b| (b, base("image")));
            }
        }
        drop(held);
        // Turned into PNG with the clipboard closed again: a large screenshot takes a good part of
        // a second to encode, and while FoolMoon held the clipboard that long, the app it was
        // pasted into right after copying could not open it and pasted nothing.
        if let Some((b, base)) = dib {
            if let Some((png, w, h)) = dib_png(&b) {
                entry = Some((Clip { w, h, ..base }, Some(png)));
            }
        }
        if let Some((c, png)) = entry {
            let shot = (c.kind == "image").then_some((c.w, c.h));
            let id = hist.add(c, png);
            // a picture just copied (a screenshot mostly) shows on the notch for a moment
            if let Some((w, h)) = shot {
                let _ = hist.app.emit_to("notch", "shot", serde_json::json!({ "id": id, "w": w, "h": h }));
            }
        }
    }
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if m == WM_CLIPBOARDUPDATE {
        std::thread::spawn(capture);
        return LRESULT(0);
    }
    DefWindowProcW(h, m, wp, lp)
}

pub fn start(app: AppHandle, dir: PathBuf) {
    let f = dir.join("history.json");
    let items: Vec<Clip> = crate::store::parse(&f, crate::vault::read(&f)).unwrap_or_default();
    let _ = std::fs::create_dir_all(&dir);
    // pictures laid out to be dragged away last until the next start
    let _ = std::fs::remove_dir_all(shots());
    let _ = HIST.set(History { dir, items: Mutex::new(items), app });
    // old entries go at start-up and then every hour, not only when something new is copied
    let _ = std::thread::Builder::new().name("foolmoon-clip-expiry".into()).spawn(|| loop {
        if let Some(h) = HIST.get() {
            if h.prune() {
                h.save();
                let _ = h.app.emit("clip-changed", ());
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(3600));
    });
    let _ = std::thread::Builder::new()
        .name("foolmoon-clipboard".into())
        .spawn(|| unsafe {
            let inst = GetModuleHandleW(None).unwrap_or_default();
            let cls = w!("FoolMoonClipboard");
            let wc = WNDCLASSW { lpfnWndProc: Some(wndproc), hInstance: inst.into(), lpszClassName: cls, ..Default::default() };
            RegisterClassW(&wc);
            let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE(0), cls, w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(inst.into()), None) else { return };
            let _ = AddClipboardFormatListener(hwnd);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
}

/* ---------- writing back ---------- */

unsafe fn put(format: u32, bytes: &[u8]) -> bool {
    let Ok(g) = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, bytes.len()) else { return false };
    let p = GlobalLock(g) as *mut u8;
    if p.is_null() {
        let _ = GlobalFree(Some(g));
        return false;
    }
    std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
    let _ = GlobalUnlock(g);
    // the clipboard owns the memory only once it took it
    if SetClipboardData(format, Some(HANDLE(g.0))).is_err() {
        let _ = GlobalFree(Some(g));
        return false;
    }
    true
}

/// The clipboard as FoolMoon itself left it: that copy is put into the history by whoever made it,
/// which already has the picture packed.
static OWN: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Puts a picture on the clipboard as it is in memory, so it can be pasted at once. It is not in
/// the history yet: see add_picture.
pub fn set_pic(p: &foolmoon_core::paint::Pic) -> bool {
    let mut b = Vec::with_capacity(40 + p.px.len() * 4);
    for v in [40i32, p.w, p.h] {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(&[0u8; 24]);
    for row in p.px.chunks_exact(p.w as usize).rev() {
        b.extend(row.iter().flat_map(|c| (c | 0xFF00_0000).to_le_bytes()));
    }
    let Some(held) = open() else { return false };
    unsafe {
        let _ = EmptyClipboard();
        let ok = put(CF_DIB, &b);
        drop(held);
        OWN.store(windows::Win32::System::DataExchange::GetClipboardSequenceNumber(), std::sync::atomic::Ordering::Release);
        ok
    }
}

/// A picture FoolMoon took from the screen, for the history; left out like any other copy while
/// the history is paused or keeps nothing of the app it came from.
pub fn add_picture(png: Vec<u8>, w: u32, h: u32, app: &str) {
    if paused_until() > 0 || skipped(app, &crate::settings::get().clip_skip) {
        return;
    }
    if let Some(hist) = HIST.get() {
        hist.add(Clip { id: new_id(), kind: "image".into(), text: String::new(), files: vec![], w, h, app: app.into(), time: now(), pinned: false, copies: 0, sum: 0, size: 0 }, Some(png));
    }
}

/// Puts a PNG picture on the clipboard, as apps paste pictures.
pub fn set_png(png: &[u8]) -> bool {
    let Some(dib) = png_to_dib(png) else { return false };
    let Some(_held) = open() else { return false };
    unsafe {
        let _ = EmptyClipboard();
        put(CF_DIB, &dib)
    }
}

/// Puts files on the clipboard, as Explorer copies them.
pub fn set_files(files: &[String]) -> bool {
    let Some(_held) = open() else { return false };
    unsafe {
        let _ = EmptyClipboard();
        put(CF_HDROP, &drop_files(files))
    }
}
/// DROPFILES header (20 bytes, wide chars) + double-NUL-terminated path list.
fn drop_files(files: &[String]) -> Vec<u8> {
    let mut b: Vec<u8> = Vec::new();
    b.extend_from_slice(&20u32.to_le_bytes());
    b.extend_from_slice(&[0u8; 12]);
    b.extend_from_slice(&1u32.to_le_bytes());
    for f in files {
        for u in f.encode_utf16().chain(Some(0)) {
            b.extend_from_slice(&u.to_le_bytes());
        }
    }
    b.extend_from_slice(&[0, 0]);
    b
}

/// Puts an entry back on the clipboard in its original form (text, files or image).
pub fn set(c: &Clip) -> bool {
    let Some(hist) = HIST.get() else { return false };
    let Some(_held) = open() else { return false };
    unsafe {
        let _ = EmptyClipboard();
        match c.kind.as_str() {
            "files" => put(CF_HDROP, &drop_files(&c.files)),
            "image" => match crate::vault::read(&hist.img(&c.id)).and_then(|p| png_to_dib(&p)) {
                Some(dib) => put(CF_DIB, &dib),
                None => false,
            },
            _ => {
                let b: Vec<u8> = c.text.encode_utf16().chain(Some(0)).flat_map(|u| u.to_le_bytes()).collect();
                put(CF_UNICODETEXT, &b)
            }
        }
    }
}

fn png_to_dib(png_bytes: &[u8]) -> Option<Vec<u8>> {
    let dec = png::Decoder::new(std::io::Cursor::new(png_bytes));
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let ch = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        _ => return None,
    };
    let mut b = Vec::with_capacity(40 + w * h * 4);
    let hdr = [40i32, w as i32, h as i32];
    for v in hdr {
        b.extend_from_slice(&v.to_le_bytes());
    }
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&32u16.to_le_bytes());
    b.extend_from_slice(&[0u8; 24]);
    for y in (0..h).rev() {
        for x in 0..w {
            let p = &buf[(y * w + x) * ch..];
            b.extend_from_slice(&[p[2], p[1], p[0], if ch == 4 { p[3] } else { 255 }]);
        }
    }
    Some(b)
}

/// An image entry as a picture Windows' OCR can read.
pub fn image_shot(id: &str) -> Option<crate::computer::Shot> {
    let hist = HIST.get()?;
    let bytes = crate::vault::read(&hist.img(id))?;
    let mut r = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    let ch = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        _ => return None,
    };
    let (w, h) = (info.width, info.height);
    let mut bgra = Vec::with_capacity(w as usize * h as usize * 4);
    for p in buf[..w as usize * h as usize * ch].chunks_exact(ch) {
        bgra.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    Some(crate::computer::Shot { w, h, bgra })
}

fn shots() -> PathBuf {
    std::env::temp_dir().join("FoolMoon-shots")
}

/// The pictures laid out to be dragged away go when FoolMoon ends.
pub fn clear_shots() {
    let _ = std::fs::remove_dir_all(shots());
}

fn prune_shots(dir: &std::path::Path, max_age: Duration) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let old = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > max_age);
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// A copied picture as a file, so that it can be dragged into another app. The history keeps its pictures locked; this
/// one is written plain only when the user takes hold of it, and those older than an hour go with the next.
pub fn image_file(id: &str) -> Option<String> {
    let h = HIST.get()?;
    let from = h.img(id);
    let bytes = crate::vault::read(&from)?;
    let dir = shots();
    std::fs::create_dir_all(&dir).ok()?;
    prune_shots(&dir, Duration::from_secs(3600));
    let to = dir.join(from.file_name()?);
    std::fs::write(&to, bytes).ok()?;
    Some(to.to_string_lossy().into_owned())
}

pub fn image_url(id: &str) -> Option<String> {
    let h = HIST.get()?;
    crate::vault::read(&h.img(id)).map(|p| crate::icons::data_url(&p))
}

/// Writes the history and its pictures again, sealed or plain as the setting now says.
pub fn resave() {
    let Some(h) = HIST.get() else { return };
    h.save();
    let pictures: Vec<String> = h.items.guard().iter().filter(|c| c.kind == "image").map(|c| c.id.clone()).collect();
    for id in pictures {
        let f = h.img(&id);
        if let Some(p) = crate::vault::read(&f) {
            let _ = crate::vault::write(&f, &p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The clipboard itself is not touched: only the turns the threads take at it.
    #[test]
    fn one_thread_at_a_time_has_the_clipboard() {
        let mine = turn(Duration::from_secs(5)).unwrap();
        assert!(std::thread::spawn(|| turn(Duration::from_millis(30)).is_none()).join().unwrap());
        let waits = std::thread::spawn(|| turn(Duration::from_secs(5)).is_some());
        std::thread::sleep(Duration::from_millis(20));
        drop(mine);
        assert!(waits.join().unwrap());
        // a thread that panicked with it does not keep it for good
        let _ = std::thread::spawn(|| {
            let _g = turn(Duration::from_secs(5));
            panic!("on purpose");
        })
        .join();
        assert!(turn(Duration::from_secs(5)).is_some());
    }

    #[test]
    fn a_copied_picture_becomes_a_png_the_right_way_up() {
        // 2×2, 32-bit, rows stored bottom first as Windows does; blue-green-red-alpha per pixel
        let mut dib = Vec::new();
        for v in [40i32, 2, 2] {
            dib.extend_from_slice(&v.to_le_bytes());
        }
        dib.extend_from_slice(&1u16.to_le_bytes());
        dib.extend_from_slice(&32u16.to_le_bytes());
        dib.extend_from_slice(&[0u8; 24]);
        let (red, green, blue, white) = ([0, 0, 255, 255], [0, 255, 0, 255], [255, 0, 0, 255], [255, 255, 255, 255]);
        for p in [blue, white, red, green] {
            dib.extend_from_slice(&p);
        }
        let (png, w, h) = dib_png(&dib).expect("a picture");
        assert_eq!((w, h), (2, 2));
        let mut r = png::Decoder::new(std::io::Cursor::new(png)).read_info().unwrap();
        let mut px = vec![0; r.output_buffer_size().unwrap()];
        r.next_frame(&mut px).unwrap();
        // top row red, green; bottom row blue, white
        assert_eq!(&px[..16], &[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255]);
        // a header that promises more than is there is no picture
        assert!(dib_png(&dib[..50]).is_none());
    }

    #[test]
    fn what_was_copied_is_kept_whole_except_handles_that_cannot_be() {
        // text, a picture as a DIB, files from Explorer, a drawing, formats apps register (HTML, PNG)
        for f in [13, 1, 8, 17, 15, 16, 14, 0xC0F1] {
            assert!(keepable(f), "{f}");
        }
        // a bitmap or palette handle, an old metafile, owner-drawn and private formats
        for f in [2, 3, 9, 0x80, 0x82, 0x8E, 0x200, 0x2FF, 0x300, 0x3FF] {
            assert!(!keepable(f), "{f}");
        }
    }

    #[test]
    fn two_copies_in_the_same_moment_get_their_own_ids() {
        let ids: Vec<String> = (0..500).map(|_| new_id()).collect();
        let set: std::collections::HashSet<&String> = ids.iter().collect();
        assert_eq!(set.len(), ids.len());
        assert!(ids.iter().all(|i| i.starts_with('c') && i[1..].chars().all(|c| c.is_ascii_digit())));
    }

    #[test]
    fn keeps_password_managers_and_chosen_apps_out() {
        assert!(skipped("KeePassXC", &[]));
        assert!(skipped("chrome", &["Chrome.exe".into()]));
        assert!(skipped("notepad", &[" notepad ".into()]));
        assert!(!skipped("notepad", &["chrome".into()]));
        assert!(!skipped("", &["".into()]));
    }
}

/// Tek pano geçmişi: the family asks the clipboard history over this pipe (foolmoon_core::pipe: this user's programs only, on
/// this PC) for what was copied lately of a kind: MoonTerm offers the code, MoonBrowser the links. `recent <kind> [n]` is
/// answered with a JSON list of `{text, app, time}`, the latest first. The history itself stays sealed on disk; nothing of it
/// is written anywhere else.
pub const CLIPS_PIPE: &str = r"\\.\pipe\FoolMoon.Launcher.Clips";

#[derive(serde::Serialize)]
struct Recent<'a> {
    text: &'a str,
    app: &'a str,
    time: u64,
}

/// The answer to one line asked on the pipe. Pure but for the history given.
pub(crate) fn answer(items: &[Clip], line: &str) -> String {
    let mut w = line.split_whitespace();
    let (Some("recent"), Some(kind)) = (w.next(), w.next()) else { return "[]".into() };
    if !matches!(kind, "code" | "link" | "text" | "color") {
        return "[]".into();
    }
    let n = w.next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(5).clamp(1, 20);
    let mut seen = std::collections::HashSet::new();
    let list: Vec<Recent> = items
        .iter()
        .filter(|c| c.kind == kind || (kind == "code" && c.kind == "text" && is_code(&c.text)))
        .filter(|c| seen.insert(c.text.trim()))
        .take(n)
        .map(|c| Recent { text: &c.text, app: &c.app, time: c.time })
        .collect();
    serde_json::to_string(&list).unwrap_or_else(|_| "[]".into())
}

static CLIPS_SERVER: std::sync::Mutex<Option<foolmoon_core::pipe::Server>> = std::sync::Mutex::new(None);

/// Starts answering the pipe (one thread that sleeps in Windows until somebody asks).
pub fn serve() {
    match foolmoon_core::pipe::serve(CLIPS_PIPE, 1, |line| HIST.get().map(|h| answer(&h.items.guard(), line)).unwrap_or_else(|| "[]".into())) {
        Ok(s) => *CLIPS_SERVER.guard() = Some(s),
        Err(e) => crate::logs::write("foolmoon", &format!("the clipboard history is not offered to the family: {e}")),
    }
}

#[cfg(test)]
mod family_tests {
    use super::*;

    fn clip(kind: &str, text: &str, time: u64) -> Clip {
        Clip { id: time.to_string(), kind: kind.into(), text: text.into(), files: vec![], w: 0, h: 0, app: "code".into(), time, pinned: false, copies: 1, sum: 0, size: 0 }
    }

    #[test]
    fn code_is_told_from_words() {
        assert!(is_code("git push origin main"));
        assert!(is_code("$ cargo build --release"));
        assert!(is_code("Get-ChildItem -Recurse"));
        assert!(is_code("fn main() {\n    println!(\"hi\");\n}"));
        assert!(is_code("const a = () => b(1);"));
        assert!(!is_code("Yarın sabah toplantı var; unutma (saat 10)."));
        assert!(!is_code("lsd is a word"), "ls only as itself");
        assert!(!is_code("codex of old"));
        assert!(!is_code("Hello world"));
        assert_eq!(kind_of("cd D:\\work"), "code");
        assert_eq!(kind_of("https://rust-lang.org"), "link");
    }

    #[test]
    fn the_family_gets_the_latest_of_a_kind_once_each() {
        let items = vec![clip("text", "npm test", 5), clip("link", "https://a.test", 4), clip("text", "Merhaba", 3), clip("code", "npm test", 2), clip("code", "git status", 1)];
        let got: Vec<serde_json::Value> = serde_json::from_str(&answer(&items, "recent code 5")).unwrap();
        assert_eq!(got.iter().map(|v| v["text"].as_str().unwrap()).collect::<Vec<_>>(), ["npm test", "git status"]);
        let links: Vec<serde_json::Value> = serde_json::from_str(&answer(&items, "recent link")).unwrap();
        assert_eq!(links.len(), 1);
        assert_eq!(answer(&items, "recent image"), "[]", "no pictures or files over the pipe");
        assert_eq!(answer(&items, "all"), "[]");
    }
}

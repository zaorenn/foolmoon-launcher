//! File search. With Everything (voidtools) running, a search covers every drive and comes back
//! in milliseconds (everything.rs). Without it, a background walk indexes the user's folders
//! (Desktop, Documents, Downloads, Pictures, Music, Videos, OneDrive, any extra roots), the other
//! fixed drives and the folders made at the top of the system drive, skipping build and system
//! folders; searches then run on that list in a few milliseconds. The index refreshes every 10
//! minutes. Both rank the same way: the name's match first, then how recent, then how shallow.

use crate::text::Fold;
use crate::Lock;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SKIP: &[&str] = &["node_modules", ".git", ".svn", ".hg", "target", "appdata", "$recycle.bin", ".cache", ".npm", ".cargo", ".rustup", "__pycache__", ".venv", "venv", ".gradle", ".idea", ".vs", ".next", "incremental", "site-packages", "dist-packages"];
/// What a build leaves, where there is something to build; anywhere else a folder of that name is the user's.
const BUILT: &[&str] = &["bin", "obj", "dist", "build", "out"];
fn is_project(name: &str) -> bool {
    matches!(name, "package.json" | "cargo.toml" | "pom.xml" | "build.gradle" | "build.gradle.kts" | "cmakelists.txt" | "makefile" | "setup.py" | "pyproject.toml" | "go.mod" | "meson.build") || [".csproj", ".vbproj", ".fsproj", ".vcxproj", ".sln", ".slnx"].iter().any(|e| name.ends_with(e))
}
/// Windows' own folders at the top of the system drive; the rest of it (C:\Projects) is searched.
const SYSTEM_TOP: &[&str] = &["windows", "boot", "program files", "program files (x86)", "programdata", "users", "recovery", "perflogs", "msocache", "intel", "amd", "nvidia", "drivers", "inetpub", "onedrivetemp", "$windows.~bt", "$windows.~ws", "$winreagent", "windows.old", "esd", "config.msi"];
const CAP: usize = 400_000;
/// One drive or top folder may not take more than this, so the user's own folders always fit.
const PER_ROOT: usize = 150_000;
/// Left out of Everything's answers: Windows itself, program caches and build output.
const NOISE: &str = r"!C:\Windows\ !\AppData\Local\ !\$Recycle.Bin\ !\node_modules\ !\.git\ !\target\debug\ !\target\release\";
/// And what Windows links to everything that was opened, and the tools' stores. Asked from the second letter on: at one letter, which most
/// of the PC matches, these make the answer come later (measured: 115 -> 163 ms).
const MORE_NOISE: &str = r"!\Windows\Recent\ !\.cargo\ !\.rustup\ !\.npm\ !\.cache\ !\__pycache__\ !\site-packages\";

/// Compact index entry pointing into `Index::text`, avoiding two heap allocations per file.
struct Entry {
    mtime: u64,
    path_off: u32,
    path_len: u32,
    low_off: u32,
    low_len: u16,
    depth: u16,
    flags: u8,
}

const FLAG_DIR: u8 = 1;
const FLAG_TUCKED: u8 = 2;

#[derive(Default)]
struct Index {
    text: String,
    items: Vec<Entry>,
}

impl Index {
    fn with_capacity(items: usize) -> Index {
        Index { text: String::with_capacity(items.saturating_mul(64)), items: Vec::with_capacity(items) }
    }
    fn push(&mut self, path: &str, lower: &str, dir: bool, mtime: u64) {
        let Ok(path_off) = u32::try_from(self.text.len()) else { return };
        let Ok(path_len) = u32::try_from(path.len()) else { return };
        let place = Place::of(path);
        self.text.push_str(path);
        let Ok(low_off) = u32::try_from(self.text.len()) else { return };
        let low_slice = if lower.len() <= u16::MAX as usize {
            lower
        } else {
            let mut n = u16::MAX as usize;
            while !lower.is_char_boundary(n) {
                n -= 1;
            }
            &lower[..n]
        };
        self.text.push_str(low_slice);
        let flags = u8::from(dir) | if place.tucked { FLAG_TUCKED } else { 0 };
        self.items.push(Entry { mtime, path_off, path_len, low_off, low_len: low_slice.len() as u16, depth: place.depth, flags });
    }
    fn len(&self) -> usize {
        self.items.len()
    }
    #[cfg(test)]
    fn clear(&mut self) {
        self.text.clear();
        self.items.clear();
    }
    fn path_of<'a>(&'a self, e: &Entry) -> &'a str {
        let a = e.path_off as usize;
        &self.text[a..a + e.path_len as usize]
    }
    fn lower_of<'a>(&'a self, e: &Entry) -> &'a str {
        let a = e.low_off as usize;
        &self.text[a..a + e.low_len as usize]
    }
    fn place_of(e: &Entry) -> Place {
        Place { depth: e.depth, tucked: e.flags & FLAG_TUCKED != 0 }
    }
    fn is_dir(e: &Entry) -> bool {
        e.flags & FLAG_DIR != 0
    }
}

/// Where a file sits, as far as ranking cares: how deep, and whether it is tucked away in program
/// or app data folders. Worked out once when the index is built, not again on every keystroke.
#[derive(Clone, Copy)]
struct Place {
    depth: u16,
    tucked: bool,
}

fn contains_ascii_ci(hay: &[u8], needle: &[u8]) -> bool {
    hay.len() >= needle.len() && hay.windows(needle.len()).any(|w| w.eq_ignore_ascii_case(needle))
}

impl Place {
    fn of(path: &str) -> Place {
        let bytes = path.as_bytes();
        let tucked = contains_ascii_ci(bytes, b"\\program files")
            || contains_ascii_ci(bytes, b"\\programdata\\")
            || contains_ascii_ci(bytes, b"\\appdata\\");
        let depth = bytes.iter().filter(|&&b| b == b'\\').count().min(u16::MAX as usize) as u16;
        Place { depth, tucked }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Hit {
    pub path: String,
    pub name: String,
    pub dir: bool,
    pub mtime: u64,
    pub size: u64,
}

static INDEX: RwLock<Index> = RwLock::new(Index { text: String::new(), items: Vec::new() });
pub static EXTRA: Mutex<Vec<String>> = Mutex::new(Vec::new());
static STARTED: OnceLock<()> = OnceLock::new();
pub static READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The user's folders first, then the other drives, so a full index still has the user's files.
fn roots() -> Vec<PathBuf> {
    let home = std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default();
    let mut v: Vec<PathBuf> = ["Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos"].iter().map(|d| home.join(d)).collect();
    for var in ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"] {
        if let Some(p) = std::env::var_os(var) {
            v.push(PathBuf::from(p));
        }
    }
    v.extend(EXTRA.guard().iter().map(PathBuf::from));
    v.extend(drive_roots());
    let mut seen = std::collections::HashSet::new();
    v.into_iter().filter(|p| p.is_dir() && seen.insert(p.to_string_lossy().fold())).collect()
}

/// The fixed drives other than the system one, and the folders a person made at the top of the
/// system drive. Removable and network drives are left alone: walking them is slow and they come
/// and go.
fn drive_roots() -> Vec<PathBuf> {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    const FIXED: u32 = 3;
    let sys = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()).to_ascii_uppercase();
    let mask = unsafe { GetLogicalDrives() };
    let mut out = Vec::new();
    for i in 0..26u8 {
        if mask & (1 << i) == 0 {
            continue;
        }
        let drive = format!("{}:\\", (b'A' + i) as char);
        let wide: Vec<u16> = drive.encode_utf16().chain([0]).collect();
        if unsafe { GetDriveTypeW(PCWSTR(wide.as_ptr())) } != FIXED {
            continue;
        }
        if !drive.starts_with(&sys) {
            out.push(PathBuf::from(drive));
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&drive) else { continue };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().fold();
            if e.file_type().is_ok_and(|t| t.is_dir()) && !hidden_system(&e) && !SYSTEM_TOP.contains(&name.as_str()) && !name.starts_with('$') {
                out.push(e.path());
            }
        }
    }
    out
}

/// Hidden system folders (System Volume Information, a drive's recycle bin) are Windows' own.
fn hidden_system(e: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    const HIDDEN_SYSTEM: u32 = 0x2 | 0x4;
    e.metadata().is_ok_and(|m| m.file_attributes() & HIDDEN_SYSTEM == HIDDEN_SYSTEM)
}

#[cfg(not(windows))]
fn secs(t: std::io::Result<SystemTime>) -> u64 {
    t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

#[cfg(windows)]
fn filetime_secs(low: u32, high: u32) -> u64 {
    let ft = ((high as u64) << 32) | (low as u64);
    ft.saturating_sub(116_444_736_000_000_000) / 10_000_000
}

#[cfg(windows)]
fn walk(dir: &Path, depth: u32, out: &mut Index, until: usize) {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows::Win32::Storage::FileSystem::{FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW, FIND_FIRST_EX_LARGE_FETCH, WIN32_FIND_DATAW};
    const FILE_ATTRIBUTE_HIDDEN_SYSTEM: u32 = 0x2 | 0x4;
    const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x10;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;

    if depth > 14 || out.len() >= until {
        return;
    }
    let dir_s = dir.to_string_lossy();
    let sep = if dir_s.ends_with('\\') { "" } else { "\\" };
    let pattern: Vec<u16> = format!("{dir_s}{sep}*").encode_utf16().chain([0]).collect();
    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let handle = match unsafe { FindFirstFileExW(PCWSTR(pattern.as_ptr()), FindExInfoBasic, (&mut data as *mut WIN32_FIND_DATAW).cast(), FindExSearchNameMatch, None, FIND_FIRST_EX_LARGE_FETCH) } {
        Ok(h) if h != INVALID_HANDLE_VALUE => h,
        _ => return,
    };
    let mut entries: Vec<(String, u32, u64)> = Vec::new();
    let mut project = false;
    loop {
        let len = data.cFileName.iter().position(|&c| c == 0).unwrap_or(data.cFileName.len());
        let name = String::from_utf16_lossy(&data.cFileName[..len]);
        if name != "." && name != ".." {
            if is_project(&name.to_lowercase()) {
                project = true;
            }
            if !(name.starts_with('.') && name != ".config") {
                let attrs = data.dwFileAttributes;
                if attrs & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
                    let mtime = filetime_secs(data.ftLastWriteTime.dwLowDateTime, data.ftLastWriteTime.dwHighDateTime);
                    entries.push((name, attrs, mtime));
                }
            }
        }
        if unsafe { FindNextFileW(handle, &mut data) }.is_err() {
            break;
        }
    }
    unsafe {
        let _ = FindClose(handle);
    }
    let mut subdirs: Vec<PathBuf> = Vec::new();
    for (name, attrs, mtime) in entries {
        let lower = crate::text::loose(&name);
        let is_dir = attrs & FILE_ATTRIBUTE_DIRECTORY != 0;
        if is_dir && (SKIP.contains(&lower.as_str()) || (project && BUILT.contains(&lower.as_str())) || attrs & FILE_ATTRIBUTE_HIDDEN_SYSTEM == FILE_ATTRIBUTE_HIDDEN_SYSTEM) {
            continue;
        }
        let path_s = format!("{dir_s}{sep}{name}");
        out.push(&path_s, &lower, is_dir, mtime);
        if is_dir {
            subdirs.push(PathBuf::from(path_s));
        }
        if out.len() >= until {
            return;
        }
    }
    for sub in subdirs {
        walk(&sub, depth + 1, out, until);
        if out.len() >= until {
            return;
        }
    }
}

#[cfg(not(windows))]
fn walk(dir: &Path, depth: u32, out: &mut Index, until: usize) {
    if depth > 14 || out.len() >= until {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let all: Vec<_> = rd.flatten().collect();
    let project = all.iter().any(|e| is_project(&e.file_name().to_string_lossy().to_lowercase()));
    for e in all {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') && name != ".config" {
            continue;
        }
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_symlink() {
            continue;
        }
        let lower = crate::text::loose(&name);
        let path = e.path();
        let mtime = e.metadata().map(|m| secs(m.modified())).unwrap_or(0);
        if ft.is_dir() {
            if SKIP.contains(&lower.as_str()) || (project && BUILT.contains(&lower.as_str())) || hidden_system(&e) {
                continue;
            }
            let path_s = path.to_string_lossy().into_owned();
            out.push(&path_s, &lower, true, mtime);
            walk(&path, depth + 1, out, until);
        } else {
            let path_s = path.to_string_lossy().into_owned();
            out.push(&path_s, &lower, false, mtime);
        }
        if out.len() >= until {
            return;
        }
    }
}

pub fn rebuild() {
    let mut v = Index::with_capacity(50_000);
    for r in roots() {
        let until = CAP.min(v.len() + PER_ROOT);
        walk(&r, 0, &mut v, until);
    }
    *INDEX.write().unwrap_or_else(|e| e.into_inner()) = v;
    READY.store(true, std::sync::atomic::Ordering::Relaxed);
}

pub fn start() {
    if STARTED.set(()).is_err() {
        return;
    }
    std::thread::Builder::new()
        .name("foolmoon-files".into())
        .spawn(|| {
            // let the windows come up first; the walk then runs at background priority
            crate::background_thread();
            std::thread::sleep(Duration::from_secs(3));
            loop {
                // Everything answers for the whole PC: no need to walk the disks behind it
                if !crate::everything::ready() {
                    rebuild();
                }
                std::thread::sleep(Duration::from_secs(600));
            }
        })
        .ok();
}

pub fn count() -> usize {
    INDEX.read().unwrap_or_else(|e| e.into_inner()).len()
}

/// Where searches come from now: Everything for the whole PC, or FoolMoon's own index.
#[derive(Serialize)]
pub struct Status {
    pub ready: bool,
    pub count: usize,
    pub everything: bool,
    /// Everything is on this PC, answering or not yet (starting, loading its index).
    pub installed: bool,
}

pub fn status() -> Status {
    let everything = crate::everything::ready();
    let installed = everything || crate::everything::installed().is_some();
    if installed && !everything {
        crate::everything::wake();
    }
    Status { ready: everything || READY.load(std::sync::atomic::Ordering::Relaxed), count: count(), everything, installed }
}

/// How well a name answers a search: all of it, its start, a word's start, somewhere in it, or
/// only in the folder it is in; then a newer file and a shallower one first.
fn score(q: &str, words: &[&str], lower: &str, path: &str, mtime: u64, now: u64) -> f64 {
    rank(q, words, lower, mtime, now, Place::of(path))
}

fn rank(q: &str, words: &[&str], lower: &str, mtime: u64, now: u64, place: Place) -> f64 {
    let first = words.first().copied().unwrap_or(q);
    let s = if lower == q || lower.rsplit_once('.').is_some_and(|(stem, _)| stem == q) {
        6.0
    } else if lower.starts_with(q) {
        4.0
    } else if lower.split(|c: char| !c.is_alphanumeric()).any(|p| p.starts_with(first)) {
        3.0
    } else if words.iter().all(|w| lower.contains(w)) {
        1.5
    } else {
        0.6
    };
    let age_days = now.saturating_sub(mtime) as f64 / 86400.0;
    let fresh = 1.0 / (1.0 + age_days / 30.0);
    s + fresh * 1.5 - place.depth as f64 * 0.03 - if place.tucked { 1.6 } else { 0.0 }
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn search(q: &str, limit: usize) -> Vec<Hit> {
    let raw = q.trim();
    // "butce" finds "Bütçe 2026.xlsx", as Everything does unless told to match the marks
    let q = crate::text::loose(raw);
    if q.is_empty() {
        return Vec::new();
    }
    if let Some(hits) = moonfiles_search(raw, limit) {
        return hits;
    }
    if crate::everything::ready() {
        if let Some(hits) = whole_pc(raw, &q, limit) {
            return hits;
        }
    }
    from_index(&q, limit)
}

/// Queries MoonFiles' multi-drive Rust index over its local Named Pipe when MoonFiles is running.
/// Returns `None` immediately (<1 ms) when MoonFiles is not running so Everything / local index takes over.
fn moonfiles_search(query: &str, limit: usize) -> Option<Vec<Hit>> {
    const PIPE: &str = r"\\.\pipe\FoolMoon.Files.Search";
    let ask = format!("{}\t{}", limit.clamp(1, 60), query.replace(['\t', '\r', '\n'], " "));
    let line = foolmoon_core::pipe::ask(PIPE, &ask, Duration::from_millis(400)).ok()?;
    let hits: Vec<Hit> = serde_json::from_str(line.trim()).ok()?;
    (!hits.is_empty()).then_some(hits)
}

/// FoolMoon's own index, for a search already made loose (text::loose).
fn from_index(q: &str, limit: usize) -> Vec<Hit> {
    from_entries(&INDEX.read().unwrap_or_else(|e| e.into_inner()), q, limit)
}

fn from_entries(idx: &Index, q: &str, limit: usize) -> Vec<Hit> {
    let words: Vec<&str> = q.split_whitespace().collect();
    let now = now();
    let scored: Vec<(f64, &Entry)> = idx
        .items
        .iter()
        .filter(|e| {
            let lower = idx.lower_of(e);
            words.iter().all(|w| lower.contains(w))
        })
        .map(|e| (rank(q, &words, idx.lower_of(e), e.mtime, now, Index::place_of(e)), e))
        .collect();
    best(scored, limit)
        .into_iter()
        .map(|(_, e)| {
            let path = idx.path_of(e);
            let dir = Index::is_dir(e);
            Hit {
                name: Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                size: if dir { 0 } else { std::fs::metadata(path).map(|m| m.len()).unwrap_or(0) },
                path: path.to_string(),
                dir,
                mtime: e.mtime,
            }
        })
        .collect()
}

/// The files of some kinds (`kind` is asked of the extension) changed in a span of time (seconds), the newest first; none of a
/// program's own.
pub fn between(from: u64, to: u64, kind: &dyn Fn(&str) -> bool, limit: usize) -> Vec<(String, u64)> {
    if crate::everything::ready() {
        // (it is asked for whole days; the hours are looked at here)
        let day = |s: u64| {
            let (y, m, d) = crate::intent::civil_from_days(crate::intent::local_in(None, s as i64 * 1000).div_euclid(86_400_000));
            format!("{y}-{m:02}-{d:02}")
        };
        let ask = format!("file: dm:{}..{} {NOISE} {MORE_NOISE} !\\AppData\\", day(from), day(to));
        let all = crate::everything::search(&ask, 4000, crate::everything::SORT_MODIFIED_NEWEST).unwrap_or_default();
        return all.into_iter().filter(|i| !i.dir && i.mtime >= from && i.mtime < to && i.name.rsplit_once('.').is_some_and(|x| kind(&x.1.to_lowercase()))).take(limit).map(|i| (i.path(), i.mtime)).collect();
    }
    let idx = INDEX.read().unwrap_or_else(|e| e.into_inner());
    let l = idx.items.iter().filter(|e| e.flags == 0 && e.mtime >= from && e.mtime < to && idx.lower_of(e).rsplit_once('.').is_some_and(|x| kind(x.1))).map(|e| (e.mtime as f64, e)).collect();
    best(l, limit).into_iter().map(|(_, e)| (idx.path_of(e).to_string(), e.mtime)).collect()
}

/// The `limit` best by score, best first. One letter can match most of the index, so only the
/// ones shown are put in order.
fn best<T>(mut scored: Vec<(f64, T)>, limit: usize) -> Vec<(f64, T)> {
    let best_first = |a: &(f64, T), b: &(f64, T)| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal);
    if scored.len() > limit {
        scored.select_nth_unstable_by(limit, best_first);
        scored.truncate(limit);
    }
    scored.sort_by(best_first);
    scored
}

/// The search as Everything is asked it: the newest matches, and names that start with the first
/// word sorted by name, so an old "rapor.docx" is not lost among a thousand newer "raporlar".
/// Not for a single letter: every name starting with it, in order, is only "a", "a (1)"..., and
/// Everything answers one query after the other, so it would hold the useful answer back.
/// Everything's own operators (ext:pdf, size:>1mb) pass through to it.
fn everything_queries(raw: &str) -> Vec<(String, u32, u32)> {
    let noise = if raw.chars().count() > 1 { format!("{NOISE} {MORE_NOISE}") } else { NOISE.into() };
    let mut v = vec![(format!("{raw} {noise}"), 200, crate::everything::SORT_MODIFIED_NEWEST)];
    let word = |w: &&str| w.chars().count() > 1 && w.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c));
    if let Some(first) = raw.split_whitespace().next().filter(word) {
        v.push((format!("startwith:{first} {raw} {noise}"), 120, crate::everything::SORT_NAME));
    }
    v
}

/// Everything's results ranked the way the index's are; None when it did not answer.
fn whole_pc(raw: &str, q: &str, limit: usize) -> Option<Vec<Hit>> {
    let mut found: Vec<crate::everything::Item> = Vec::new();
    let mut answered = false;
    for (search, max, sort) in everything_queries(raw) {
        if let Some(items) = crate::everything::search(&search, max, sort) {
            answered = true;
            found.extend(items);
        }
    }
    answered.then(|| rank_found(q, found, limit, now()))
}

fn rank_found(q: &str, found: Vec<crate::everything::Item>, limit: usize, now: u64) -> Vec<Hit> {
    let words: Vec<&str> = q.split_whitespace().filter(|w| !w.contains(':')).collect();
    let q = words.join(" ");
    let mut seen = std::collections::HashSet::new();
    let scored: Vec<(f64, Hit)> = found
        .into_iter()
        .filter_map(|it| {
            let path = it.path();
            seen.insert(path.fold()).then(|| {
                let s = score(&q, &words, &crate::text::loose(&it.name), &path, it.mtime, now);
                (s, Hit { path, name: it.name, dir: it.dir, mtime: it.mtime, size: if it.dir { 0 } else { it.size } })
            })
        })
        .collect();
    best(scored, limit).into_iter().map(|(_, h)| h).collect()
}

/// Opens a file in Peek, which comes with MoonFiles. "missing" when that is not on this PC; the page
/// says so in its own words.
pub fn open_peek(path: &str) -> Result<(), String> {
    let app = foolmoon_core::apps::find("moonfiles");
    let own = app.iter().flat_map(|a| [a.more.get("peekExe").and_then(|p| p.as_str()).unwrap_or("").into(), Path::new(&a.exe).with_file_name("peek.exe")]);
    let usual = std::env::var_os("LOCALAPPDATA").map(|l| PathBuf::from(l).join(r"FoolMoon\MoonFiles\peek.exe"));
    let exe = own.chain(usual).find(|p| p.is_file()).ok_or("missing")?;
    std::process::Command::new(exe).arg(path).spawn().map(drop).map_err(|e| e.to_string())
}

/// Moves a file to the Recycle Bin (undoable), without a confirmation dialog. A drive with no
/// Recycle Bin (a network share, some USB sticks) would delete it for good, so there Windows asks
/// first, and saying no leaves the file and counts as not moved.
pub fn trash(path: &str) -> Result<(), String> {
    use windows::Win32::UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FOF_WANTNUKEWARNING, FO_DELETE, SHFILEOPSTRUCTW};
    let from: Vec<u16> = path.encode_utf16().chain([0, 0]).collect();
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: windows::core::PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_SILENT | FOF_NOERRORUI).0 as u16,
        ..Default::default()
    };
    let r = unsafe { SHFileOperationW(&mut op) };
    if r != 0 {
        return Err(format!("trash failed ({r})"));
    }
    if op.fAnyOperationsAborted.as_bool() {
        return Err("cancelled".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::everything::Item;

    fn item(name: &str, folder: &str, dir: bool, days_old: u64, now: u64) -> Item {
        Item { name: name.into(), folder: folder.into(), dir, size: 10, mtime: now - days_old * 86_400 }
    }

    #[test]
    fn everythings_results_rank_by_the_name_then_how_recent() {
        let now = 1_800_000_000;
        let found = vec![
            item("raporlar arşivi.zip", r"D:\Yedek", false, 1, now),
            item("rapor.docx", r"C:\Users\a\Documents", false, 900, now),
            item("eski rapor notları.txt", r"C:\Users\a\Desktop", false, 2, now),
            item("rapor.docx", r"C:\Program Files\Office\Templates", false, 1, now),
            item("rapor.docx", r"C:\Users\a\Documents", false, 900, now), // asked twice, shown once
            item("Rapor", r"E:\", true, 30, now),
        ];
        let got = rank_found("rapor", found, 10, now);
        let paths: Vec<&str> = got.iter().map(|h| h.path.as_str()).collect();
        assert_eq!(paths.len(), 5);
        assert_eq!(paths[0], r"E:\Rapor");
        assert_eq!(paths[1], r"C:\Users\a\Documents\rapor.docx");
        // the same name tucked in Program Files comes after the user's own
        assert!(paths.iter().position(|p| p.starts_with(r"C:\Program Files")) > paths.iter().position(|p| p.ends_with(r"Documents\rapor.docx")));
        assert_eq!(got[0].size, 0, "a folder has no size");
        // Everything's operators narrow the search but do not count against a name
        let got = rank_found("ext:docx rapor", vec![item("rapor.docx", r"C:\x", false, 5, now)], 10, now);
        assert_eq!(got.len(), 1);
    }

    #[test]
    fn everything_is_asked_for_the_newest_and_for_names_that_start_with_the_word() {
        let q = everything_queries("rapor 2026");
        assert_eq!(q.len(), 2);
        assert!(q[0].0.starts_with(r"rapor 2026 !C:\Windows\"));
        assert_eq!(q[0].2, crate::everything::SORT_MODIFIED_NEWEST);
        assert!(q[1].0.starts_with("startwith:rapor rapor 2026 "));
        assert_eq!(q[1].2, crate::everything::SORT_NAME);
        // a search in Everything's own syntax is passed on as it is
        assert_eq!(everything_queries("ext:pdf fatura").len(), 1);
        assert_eq!(everything_queries("\"tam ad\"").len(), 1);
        // one letter: only the newest
        assert_eq!(everything_queries("e").len(), 1);
        assert!(q.iter().all(|q| q.0.contains(r"!\Windows\Recent\")) && !everything_queries("e")[0].0.contains("Recent"));
        assert_eq!(everything_queries("ş").len(), 1);
        assert_eq!(everything_queries("ev").len(), 2);
    }

    #[test]
    fn the_best_few_come_out_as_a_full_sort_would_put_them() {
        // scores in a scrambled order, some equal
        let scored: Vec<(f64, usize)> = (0..500).map(|i| (((i * 7919) % 211) as f64 / 3.0, i)).collect();
        let mut all = scored.clone();
        all.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
        for limit in [0, 1, 10, 40, 499, 500, 900] {
            let got: Vec<f64> = best(scored.clone(), limit).iter().map(|s| s.0).collect();
            let want: Vec<f64> = all.iter().take(limit).map(|s| s.0).collect();
            assert_eq!(got, want, "limit {limit}");
        }
    }

    /// A full index of made-up names, searched the way typing does: one letter, then more.
    /// By hand: `cargo test --release a_full_index -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn a_full_index_answers_every_keystroke_quickly() {
        let words = ["rapor", "fatura", "photo", "IMG", "setup", "notes", "budget", "taslak", "readme", "music", "video", "proje", "invoice", "backup", "draft"];
        let exts = ["docx", "pdf", "jpg", "png", "txt", "xlsx", "mp3", "mp4", "zip", "rs"];
        let mut v = Index::with_capacity(CAP);
        for i in 0..CAP {
            let name = format!("{} {} {}.{}", words[i % words.len()], i, words[(i / 7) % words.len()], exts[i % exts.len()]);
            let path = format!(r"C:\Users\someone\Documents\folder {}\sub {}\{name}", i % 500, i % 37);
            v.push(&path, &crate::text::loose(&name), false, 1_700_000_000 + i as u64);
        }
        *INDEX.write().unwrap() = v;
        for q in ["a", "re", "rap", "rapor", "rapor 12", "zzz"] {
            let t = std::time::Instant::now();
            let n = search(q, 40).len();
            println!("{q:>9}: {n} hits in {:?}", t.elapsed());
        }
        INDEX.write().unwrap().clear();
    }

    /// Alt+Space with the real Everything, so only run by hand on a PC where it runs:
    /// `cargo test real_everything_keystrokes -- --ignored --nocapture`. Every letter typed is
    /// answered well inside a keystroke, and a file asked for by its whole name comes first (here
    /// Everything's own, which is where it is installed, outside the folders left out as noise).
    #[test]
    #[ignore]
    fn the_real_everything_keystrokes_answer_at_once() {
        assert!(crate::everything::ready(), "Everything is not running here, or its index is not loaded yet");
        let mut slowest = std::time::Duration::ZERO;
        for q in ["e", "ev", "eve", "ever", "every", "everyt", "everyth", "everythi", "everythin", "everything"] {
            let t = std::time::Instant::now();
            let n = search(q, 40).len();
            let took = t.elapsed();
            println!("{q:>10}: {n} hits in {took:?}");
            assert!(n > 0, "{q}");
            slowest = slowest.max(took);
        }
        assert!(slowest < std::time::Duration::from_millis(150), "slowest {slowest:?}");
        let hits = search("Everything.exe", 10);
        assert!(hits.first().is_some_and(|h| h.name.eq_ignore_ascii_case("Everything.exe") && !h.dir), "{hits:?}");
    }

    /// This PC's own index, by hand: `cargo test --release live_index -- --ignored --nocapture`.
    /// Only counts and times are printed, never a name.
    #[test]
    #[ignore]
    fn live_index_covers_the_drives_in_reasonable_time() {
        println!("{} folders to index", roots().len());
        let t = std::time::Instant::now();
        rebuild();
        println!("{} entries in {:?}", count(), t.elapsed());
        assert!(count() > 0);
        for q in ["r", "re", "rea", "read", "readm", "readme"] {
            let t = std::time::Instant::now();
            let n = from_index(q, 40).len();
            println!("{q:>7}: {n} hits in {:?}", t.elapsed());
        }
    }

    #[test]
    fn a_real_folder_is_searched_with_or_without_turkish_letters() {
        let root = std::env::temp_dir().join(format!("foolmoon-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let made = [
            (r"Belgeler", "Bütçe 2026.xlsx"),
            (r"Belgeler", "Şubat raporu.docx"),
            (r"Belgeler\Tez", "tez taslak.docx"),
            (r"Belgeler\Tez", "eski tez.pdf"),
            (r"Müzik", "café del mar.mp3"),
            // build output and a repository's insides are left out
            (r"proje\node_modules\lib", "bütçe.js"),
            (r"proje\.git", "bütçe"),
        ];
        for (dir, file) in made {
            std::fs::create_dir_all(root.join(dir)).unwrap();
            std::fs::write(root.join(dir).join(file), b"x").unwrap();
        }
        let mut idx = Index::default();
        walk(&root, 0, &mut idx, usize::MAX);
        let find = |q: &str| from_entries(&idx, &crate::text::loose(q), 10).into_iter().map(|h| h.name).collect::<Vec<_>>();
        for q in ["butce", "bütçe", "BÜTÇE"] {
            assert_eq!(find(q), ["Bütçe 2026.xlsx"], "{q}");
        }
        assert_eq!(find("subat"), ["Şubat raporu.docx"]);
        assert_eq!(find("cafe"), ["café del mar.mp3"]);
        assert_eq!(find("muzik"), ["Müzik"]);
        // every word, in any order; the whole name first, then a name starting with it
        assert_eq!(find("taslak tez"), ["tez taslak.docx"]);
        assert_eq!(find("tez"), ["Tez", "tez taslak.docx", "eski tez.pdf"]);
        assert!(find("zzz").is_empty());
        let hit = from_entries(&idx, "butce", 1).remove(0);
        assert_eq!((hit.size, hit.dir), (1, false));
        assert!(hit.path.ends_with(r"Belgeler\Bütçe 2026.xlsx"), "{}", hit.path);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_index_score_puts_a_whole_name_first() {
        let now = 1_800_000_000;
        let whole = score("butce", &["butce"], "butce.xlsx", r"C:\Users\a\Documents\butce.xlsx", now - 86_400 * 400, now);
        let start = score("butce", &["butce"], "butce 2026 taslak.xlsx", r"C:\Users\a\Documents\butce 2026 taslak.xlsx", now, now);
        let inside = score("butce", &["butce"], "aylik-butce.xlsx", r"C:\Users\a\Documents\aylik-butce.xlsx", now, now);
        assert!(whole > start && start > inside, "{whole} {start} {inside}");
    }
}

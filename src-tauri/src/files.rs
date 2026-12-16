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

const SKIP: &[&str] = &["node_modules", ".git", ".svn", ".hg", "target", "appdata", "$recycle.bin", ".cache", ".npm", ".cargo", ".rustup", "__pycache__", ".venv", "venv", ".gradle", ".idea", ".vs", "bin", "obj", "dist", "build", ".next", "incremental", "site-packages", "dist-packages"];
/// Windows' own folders at the top of the system drive; the rest of it (C:\Projects) is searched.
const SYSTEM_TOP: &[&str] = &["windows", "boot", "program files", "program files (x86)", "programdata", "users", "recovery", "perflogs", "msocache", "intel", "amd", "nvidia", "drivers", "inetpub", "onedrivetemp", "$windows.~bt", "$windows.~ws", "$winreagent", "windows.old", "esd", "config.msi"];
const CAP: usize = 400_000;
/// One drive or top folder may not take more than this, so the user's own folders always fit.
const PER_ROOT: usize = 150_000;
/// Left out of Everything's answers: Windows itself, program caches and build output.
const NOISE: &str = r"!C:\Windows\ !\AppData\Local\ !\$Recycle.Bin\ !\node_modules\ !\.git\ !\target\debug\ !\target\release\";

struct Entry {
    path: String,
    lower: String, // file name, lower-case
    dir: bool,
    mtime: u64,
    place: Place,
}

/// Where a file sits, as far as ranking cares: how deep, and whether it is tucked away in program
/// or app data folders. Worked out once when the index is built, not again on every keystroke.
#[derive(Clone, Copy)]
struct Place {
    depth: u16,
    tucked: bool,
}

impl Place {
    fn of(path: &str) -> Place {
        let low = path.fold();
        let tucked = low.contains("\\program files") || low.contains("\\programdata\\") || low.contains("\\appdata\\");
        Place { depth: path.matches('\\').count().min(u16::MAX as usize) as u16, tucked }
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

static INDEX: RwLock<Vec<Entry>> = RwLock::new(Vec::new());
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

fn secs(t: std::io::Result<SystemTime>) -> u64 {
    t.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0)
}

fn walk(dir: &Path, depth: u32, out: &mut Vec<Entry>, until: usize) {
    if depth > 14 || out.len() >= until {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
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
            if SKIP.contains(&lower.as_str()) || hidden_system(&e) {
                continue;
            }
            let path_s = path.to_string_lossy().into_owned();
            out.push(Entry { place: Place::of(&path_s), path: path_s, lower, dir: true, mtime });
            walk(&path, depth + 1, out, until);
        } else {
            let path = path.to_string_lossy().into_owned();
            out.push(Entry { place: Place::of(&path), path, lower, dir: false, mtime });
        }
        if out.len() >= until {
            return;
        }
    }
}

pub fn rebuild() {
    let mut v = Vec::with_capacity(50_000);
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
    use std::io::{BufRead, BufReader, Write};
    use std::fs::OpenOptions;
    const PIPE: &str = r"\\.\pipe\FoolMoon.Files.Search";
    let mut pipe = OpenOptions::new().read(true).write(true).open(PIPE).ok()?;
    writeln!(pipe, "{}\t{}", limit.clamp(1, 60), query.replace(['\t', '\r', '\n'], " ")).ok()?;
    let _ = pipe.flush();
    let mut line = String::new();
    BufReader::new(pipe).read_line(&mut line).ok()?;
    let hits: Vec<Hit> = serde_json::from_str(line.trim()).ok()?;
    (!hits.is_empty()).then_some(hits)
}

/// FoolMoon's own index, for a search already made loose (text::loose).
fn from_index(q: &str, limit: usize) -> Vec<Hit> {
    from_entries(&INDEX.read().unwrap_or_else(|e| e.into_inner()), q, limit)
}

fn from_entries(idx: &[Entry], q: &str, limit: usize) -> Vec<Hit> {
    let words: Vec<&str> = q.split_whitespace().collect();
    let now = now();
    let scored: Vec<(f64, &Entry)> = idx.iter().filter(|e| words.iter().all(|w| e.lower.contains(w))).map(|e| (rank(q, &words, &e.lower, e.mtime, now, e.place), e)).collect();
    best(scored, limit)
        .into_iter()
        .map(|(_, e)| Hit {
            name: Path::new(&e.path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            size: if e.dir { 0 } else { std::fs::metadata(&e.path).map(|m| m.len()).unwrap_or(0) },
            path: e.path.clone(),
            dir: e.dir,
            mtime: e.mtime,
        })
        .collect()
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
    let mut v = vec![(format!("{raw} {NOISE}"), 200, crate::everything::SORT_MODIFIED_NEWEST)];
    let word = |w: &&str| w.chars().count() > 1 && w.chars().all(|c| c.is_alphanumeric() || "-_.".contains(c));
    if let Some(first) = raw.split_whitespace().next().filter(word) {
        v.push((format!("startwith:{first} {raw} {NOISE}"), 120, crate::everything::SORT_NAME));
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

const TEXT: &[&str] = &["txt", "md", "json", "js", "ts", "tsx", "jsx", "rs", "py", "css", "html", "xml", "yml", "yaml", "toml", "ini", "log", "csv", "java", "c", "cpp", "h", "cs", "go", "sh", "ps1", "bat", "sql"];

fn fmt_bytes(n: u64) -> String {
    if n < 1024 {
        format!("{n} B")
    } else if n < 1 << 20 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else if n < 1 << 30 {
        format!("{:.1} MB", n as f64 / 1_048_576.0)
    } else {
        format!("{:.2} GB", n as f64 / 1_073_741_824.0)
    }
}

fn looks_like_text(buf: &[u8]) -> bool {
    if buf.is_empty() || buf.windows(2).any(|w| w == [0, 0]) {
        return false;
    }
    if buf.starts_with(&[0xFF, 0xFE]) || buf.starts_with(&[0xFE, 0xFF]) {
        return true;
    }
    let ctrl = buf
        .iter()
        .filter(|&&b| b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r' | 0x0C | 0x1B))
        .count();
    ctrl * 20 <= buf.len()
}

fn preview_zip_entries(path: &str) -> Option<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = Vec::new();
    let _ = f.by_ref().take(512 * 1024).read_to_end(&mut buf);
    let mut i = 0usize;
    let mut names = Vec::new();
    while i + 30 <= buf.len() && names.len() < 20 {
        if &buf[i..i + 4] == b"PK\x03\x04" {
            let nlen = u16::from_le_bytes([buf[i + 26], buf[i + 27]]) as usize;
            let elen = u16::from_le_bytes([buf[i + 28], buf[i + 29]]) as usize;
            let csize = u32::from_le_bytes([buf[i + 18], buf[i + 19], buf[i + 20], buf[i + 21]]) as usize;
            if i + 30 + nlen <= buf.len() {
                if let Ok(name) = std::str::from_utf8(&buf[i + 30..i + 30 + nlen]) {
                    names.push(format!("• {name}"));
                }
            }
            let step = 30usize.saturating_add(nlen).saturating_add(elen).saturating_add(csize);
            if step == 0 || (csize == 0 && buf[i + 6] & 0x08 != 0) {
                i += 4;
                continue;
            }
            i = i.saturating_add(step);
        } else {
            i += 1;
        }
    }
    if names.is_empty() {
        None
    } else {
        Some(format!("Arşiv içeriği ({} öğe)\n{}", names.len(), names.join("\n")))
    }
}

/// Renders a crisp 320×220 shaded PNG preview for 3D models (OBJ, STL, PLY, OFF) right inside Alt+Space.
fn render_3d_preview_png(path: &str, ext: &str) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() > 24 << 20 {
        return None;
    }
    let mut verts: Vec<[f32; 3]> = Vec::new();
    let mut tris: Vec<[usize; 3]> = Vec::new();
    const MAX_T: usize = 35_000;

    match ext {
        "obj" => {
            for line in String::from_utf8_lossy(&bytes).lines() {
                let l = line.trim();
                if let Some(r) = l.strip_prefix("v ") {
                    let mut it = r.split_whitespace().filter_map(|s| s.parse::<f32>().ok());
                    if let (Some(x), Some(y), Some(z)) = (it.next(), it.next(), it.next()) {
                        verts.push([x, y, z]);
                    }
                } else if let Some(r) = l.strip_prefix("f ") {
                    let idx: Vec<usize> = r
                        .split_whitespace()
                        .filter_map(|t| t.split('/').next()?.parse::<isize>().ok())
                        .filter_map(|i| {
                            let v = if i < 0 { verts.len() as isize + i } else { i - 1 };
                            (v >= 0 && (v as usize) < verts.len()).then_some(v as usize)
                        })
                        .collect();
                    for k in 1..idx.len().saturating_sub(1) {
                        if tris.len() < MAX_T {
                            tris.push([idx[0], idx[k], idx[k + 1]]);
                        }
                    }
                }
            }
        }
        "stl" => {
            if bytes.len() >= 84 {
                let cnt = u32::from_le_bytes([bytes[80], bytes[81], bytes[82], bytes[83]]) as usize;
                if cnt > 0 && 84 + cnt.saturating_mul(50) == bytes.len() {
                    for i in 0..cnt.min(MAX_T) {
                        let o = 84 + i * 50 + 12;
                        let f = |k: usize| f32::from_le_bytes([bytes[k], bytes[k + 1], bytes[k + 2], bytes[k + 3]]);
                        let b = verts.len();
                        verts.push([f(o), f(o + 4), f(o + 8)]);
                        verts.push([f(o + 12), f(o + 16), f(o + 20)]);
                        verts.push([f(o + 24), f(o + 28), f(o + 32)]);
                        tris.push([b, b + 1, b + 2]);
                    }
                }
            }
            if tris.is_empty() {
                for line in String::from_utf8_lossy(&bytes).lines() {
                    if let Some(r) = line.trim().strip_prefix("vertex ") {
                        let mut it = r.split_whitespace().filter_map(|s| s.parse::<f32>().ok());
                        if let (Some(x), Some(y), Some(z)) = (it.next(), it.next(), it.next()) {
                            verts.push([x, y, z]);
                            if verts.len().is_multiple_of(3) && tris.len() < MAX_T {
                                let n = verts.len();
                                tris.push([n - 3, n - 2, n - 1]);
                            }
                        }
                    }
                }
            }
        }
        _ => return None,
    }
    if verts.is_empty() || tris.is_empty() {
        return None;
    }

    let (mut mn, mut mx) = (verts[0], verts[0]);
    for v in &verts {
        for a in 0..3 {
            mn[a] = mn[a].min(v[a]);
            mx[a] = mx[a].max(v[a]);
        }
    }
    let scale = 1.8 / (mx[0] - mn[0]).max(mx[1] - mn[1]).max(mx[2] - mn[2]).max(1e-6);
    let ctr = [(mn[0] + mx[0]) * 0.5, (mn[1] + mx[1]) * 0.5, (mn[2] + mx[2]) * 0.5];
    let (w, h) = (320usize, 220usize);
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        let t = y as f32 / h as f32;
        for x in 0..w {
            let i = (y * w + x) * 4;
            rgba[i] = (24.0 - t * 10.0) as u8;
            rgba[i + 1] = (20.0 - t * 8.0) as u8;
            rgba[i + 2] = (23.0 - t * 9.0) as u8;
            rgba[i + 3] = 255;
        }
    }
    let mut zbuf = vec![f32::NEG_INFINITY; w * h];
    let (cy, sy, cp, sp) = (0.65f32.cos(), 0.65f32.sin(), 0.38f32.cos(), 0.38f32.sin());
    let xf = |v: [f32; 3]| -> [f32; 3] {
        let x = (v[0] - ctr[0]) * scale;
        let y = (v[1] - ctr[1]) * scale;
        let z = (v[2] - ctr[2]) * scale;
        let x1 = x * cy + z * sy;
        let z1 = -x * sy + z * cy;
        [x1, y * cp - z1 * sp, y * sp + z1 * cp]
    };
    let pj = |v: [f32; 3]| -> (f32, f32, f32) {
        let s = (h as f32 * 1.25) / (4.1 - v[2]).max(0.3);
        (w as f32 * 0.5 + v[0] * s, h as f32 * 0.5 - v[1] * s, v[2])
    };
    let lk = [0.55f32, 0.72, 0.42];
    for t in &tris {
        let (a, b, c) = (xf(verts[t[0]]), xf(verts[t[1]]), xf(verts[t[2]]));
        let (ab, ac) = ([b[0] - a[0], b[1] - a[1], b[2] - a[2]], [c[0] - a[0], c[1] - a[1], c[2] - a[2]]);
        let nx = ab[1] * ac[2] - ab[2] * ac[1];
        let ny = ab[2] * ac[0] - ab[0] * ac[2];
        let nz = ab[0] * ac[1] - ab[1] * ac[0];
        let nl = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-6);
        let ndl = ((nx * lk[0] + ny * lk[1] + nz * lk[2]) / nl).abs();
        let shade = (0.24 + 0.72 * ndl).clamp(0.0, 1.0);
        let (pa, pb, pc) = (pj(a), pj(b), pj(c));
        let area = (pb.0 - pa.0) * (pc.1 - pa.1) - (pb.1 - pa.1) * (pc.0 - pa.0);
        if area.abs() < 1e-4 {
            continue;
        }
        let x0 = pa.0.min(pb.0).min(pc.0).floor().max(0.0) as usize;
        let x1 = pa.0.max(pb.0).max(pc.0).ceil().min((w - 1) as f32) as usize;
        let y0 = pa.1.min(pb.1).min(pc.1).floor().max(0.0) as usize;
        let y1 = pa.1.max(pb.1).max(pc.1).ceil().min((h - 1) as f32) as usize;
        for y in y0..=y1 {
            let py = y as f32 + 0.5;
            for x in x0..=x1 {
                let px = x as f32 + 0.5;
                let w0 = ((pb.0 - px) * (pc.1 - py) - (pb.1 - py) * (pc.0 - px)) / area;
                let w1 = ((pc.0 - px) * (pa.1 - py) - (pc.1 - py) * (pa.0 - px)) / area;
                if w0 >= 0.0 && w1 >= 0.0 && (w0 + w1) <= 1.0 {
                    let z = w0 * pa.2 + w1 * pb.2 + (1.0 - w0 - w1) * pc.2;
                    let idx = y * w + x;
                    if z > zbuf[idx] {
                        zbuf[idx] = z;
                        let i = idx * 4;
                        rgba[i] = (62.0 + 180.0 * shade) as u8;
                        rgba[i + 1] = (56.0 + 170.0 * shade) as u8;
                        rgba[i + 2] = (60.0 + 174.0 * shade) as u8;
                        rgba[i + 3] = 255;
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, w as u32, h as u32);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().ok()?;
    writer.write_image_data(&rgba).ok()?;
    drop(writer);
    Some(out)
}

/// Launches MoonFiles' `peek.exe` previewer for `path` if installed.
pub fn open_peek(path: &str) -> Result<(), String> {
    let apps = crate::store::shared_dir().join("apps.json");
    let mut candidates = Vec::new();
    if let Ok(bytes) = std::fs::read(&apps) {
        let s = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
        if let Ok(v) = serde_json::from_slice::<serde_json::Value>(s) {
            if let Some(p) = v["moonfiles"]["peekExe"].as_str().filter(|x| !x.is_empty()) {
                candidates.push(std::path::PathBuf::from(p));
            }
            if let Some(m) = v["moonfiles"]["exe"].as_str().filter(|x| !x.is_empty()) {
                candidates.push(std::path::PathBuf::from(m).with_file_name("peek.exe"));
            }
        }
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        let l = std::path::PathBuf::from(local);
        candidates.push(l.join("FoolMoon").join("MoonFiles").join("peek.exe"));
    }
    if let Some(exe) = candidates.into_iter().find(|p| p.is_file()) {
        std::process::Command::new(exe)
            .arg(path)
            .spawn()
            .map_err(|e| format!("Peek başlatılamadı: {e}"))?;
        Ok(())
    } else {
        Err("Peek (MoonFiles) kurulu değil — MoonHub üzerinden tek tıkla kurabilirsiniz.".into())
    }
}

/// Universal text/metadata/folder/archive preview for the Alt+Space preview pane.
pub fn preview_text(path: &str) -> Option<String> {
    use std::io::Read;
    use std::os::windows::fs::MetadataExt;
    let p = Path::new(path);
    let meta = std::fs::metadata(p).ok()?;
    if meta.is_dir() {
        let mut dirs = Vec::new();
        let mut files_list = Vec::new();
        for entry in std::fs::read_dir(p).ok()?.flatten().take(200) {
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Ok(m) = entry.metadata() {
                if m.is_dir() {
                    dirs.push(format!("[DIR] {name}"));
                } else {
                    files_list.push(format!("      {name}  ({})", fmt_bytes(m.len())));
                }
            }
        }
        dirs.sort();
        files_list.sort();
        let total = dirs.len() + files_list.len();
        let mut lines: Vec<String> = dirs.into_iter().chain(files_list).take(16).collect();
        if total > 16 {
            lines.push(format!("… +{total} toplam öğe"));
        }
        return Some(if lines.is_empty() { "Boş klasör".into() } else { lines.join("\n") });
    }
    // a cloud-only OneDrive file would start downloading just to be previewed
    if meta.file_attributes() & (0x0040_0000 | 0x1000) != 0 {
        return None;
    }
    let ext = p.extension().map(|e| e.to_string_lossy().fold()).unwrap_or_default();
    if matches!(ext.as_str(), "zip" | "jar" | "apk" | "moonpack" | "docx" | "xlsx" | "pptx" | "epub" | "3mf") {
        if let Some(listing) = preview_zip_entries(path) {
            return Some(listing);
        }
    }
    // Skip raw text preview for 3D models & images so `preview_image` renders them visually.
    if matches!(ext.as_str(), "obj" | "stl" | "png" | "jpg" | "jpeg" | "jfif" | "gif" | "webp" | "bmp" | "svg" | "avif" | "ico" | "tif" | "tiff") {
        return None;
    }
    let mut f = std::fs::File::open(p).ok()?;
    let mut buf = vec![0u8; 6000];
    let n = f.read(&mut buf).ok()?;
    buf.truncate(n);
    if TEXT.contains(&ext.as_str()) || looks_like_text(&buf) {
        return Some(crate::text::decode(&buf, None));
    }
    match ext.as_str() {
        "glb" | "gltf" | "ply" | "off" | "fbx" | "dae" => Some(format!("3B Model ({})\nBoyut: {}\n\nTam etkileşimli görüntüleme için Peek (Ctrl+P) açın.", ext.to_uppercase(), fmt_bytes(meta.len()))),
        "pdf" => Some(format!("PDF Belgesi\nBoyut: {}\n\nSayfaları incelemek için Peek (Ctrl+P) açın.", fmt_bytes(meta.len()))),
        "mp4" | "mkv" | "webm" | "mov" | "avi" => Some(format!("Video ({})\nBoyut: {}\n\nOynatmak için Peek (Ctrl+P) açın.", ext.to_uppercase(), fmt_bytes(meta.len()))),
        "mp3" | "wav" | "flac" | "ogg" | "m4a" => Some(format!("Ses ({})\nBoyut: {}\n\nDinlemek için Peek (Ctrl+P) açın.", ext.to_uppercase(), fmt_bytes(meta.len()))),
        "ttf" | "otf" | "woff" | "woff2" => Some(format!("Yazı Tipi ({})\nBoyut: {}", ext.to_uppercase(), fmt_bytes(meta.len()))),
        _ => None,
    }
}

/// The image itself (up to 12 MB) as a data URL, for the preview pane. Cloud-only OneDrive files
/// are left alone so a preview never starts a download; the shell thumbnail is used for those.
pub fn preview_image(path: &str) -> Option<String> {
    use std::os::windows::fs::MetadataExt;
    let ext = Path::new(path).extension()?.to_string_lossy().fold();
    if matches!(ext.as_str(), "obj" | "stl") {
        let png = render_3d_preview_png(path, &ext)?;
        return Some(crate::icons::data_url(&png));
    }
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" | "jfif" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        _ => return None,
    };
    let m = std::fs::metadata(path).ok()?;
    const RECALL_ON_DATA_ACCESS: u32 = 0x0040_0000;
    const OFFLINE: u32 = 0x1000;
    if m.len() > 12 << 20 || m.file_attributes() & (RECALL_ON_DATA_ACCESS | OFFLINE) != 0 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let b64 = crate::icons::data_url(&bytes);
    Some(b64.replacen("image/png", mime, 1))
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
        let mut v = Vec::with_capacity(CAP);
        for i in 0..CAP {
            let name = format!("{} {} {}.{}", words[i % words.len()], i, words[(i / 7) % words.len()], exts[i % exts.len()]);
            let path = format!(r"C:\Users\someone\Documents\folder {}\sub {}\{name}", i % 500, i % 37);
            v.push(Entry { lower: crate::text::loose(&name), place: Place::of(&path), path, dir: false, mtime: 1_700_000_000 + i as u64 });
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
        let mut idx = Vec::new();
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

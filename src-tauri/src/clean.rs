//! Tek tıkla temizlik: what can go, in one card of the notch's System tab, freed with one press. Only what is surely waste:
//!
//! * the user's temporary folder: files nobody touched for a day (one in use is left where it is);
//! * MoonGet's leftovers: the `.hdpart` pieces and their notes of downloads that failed or were removed (never a paused one);
//! * the Recycle Bin: emptied by Windows itself, which asks first, as it always does.
//!
//! A program keeping the processor busy (MoonTask's hog.json) is shown in the same card, with the notch's own way to close it.
//! The scan runs only when the card is shown, on a worker thread; nothing watches the disk.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// Files in the temporary folder younger than this stay: a program may still want them.
pub const STALE: Duration = Duration::from_secs(24 * 3600);
const MOST_FILES: usize = 200_000;
const PART_EXT: &str = "hdpart";

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub bytes: u64,
    pub count: u64,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Scan {
    pub temp: Part,
    pub leftovers: Part,
    pub bin: Part,
}

/// The files of `dir` (and under it) not changed for `stale`, at most [`MOST_FILES`].
fn stale_files(dir: &Path, stale: Duration, now: SystemTime) -> Vec<(PathBuf, u64)> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            // a link or junction is never followed out of the folder
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                todo.push(e.path());
                continue;
            }
            let Ok(md) = e.metadata() else { continue };
            let touched = md.modified().ok().max(md.created().ok()).unwrap_or(now);
            if now.duration_since(touched).unwrap_or_default() >= stale {
                out.push((e.path(), md.len()));
                if out.len() >= MOST_FILES {
                    return out;
                }
            }
        }
    }
    out
}

#[derive(Deserialize)]
struct Listed {
    #[serde(default)]
    target: Option<PathBuf>,
    status: String,
}

/// The pieces MoonGet left of downloads that will not go on (failed or removed), from its list (`jobs.json`). Pure but for the
/// look at which files are there.
fn leftovers_in(jobs: &[u8]) -> Vec<(PathBuf, u64)> {
    let list: Vec<Listed> = serde_json::from_slice(jobs).unwrap_or_default();
    let mut out = Vec::new();
    for j in list.iter().filter(|j| j.status == "error" || j.status == "removed") {
        let Some(t) = &j.target else { continue };
        let mut part = t.as_os_str().to_owned();
        part.push(".");
        part.push(PART_EXT);
        let mut note = part.clone();
        note.push(".json");
        for p in [PathBuf::from(part), PathBuf::from(note)] {
            // a paused download of the same name keeps its pieces
            let wanted = list.iter().any(|o| o.status == "paused" && o.target.as_deref() == Some(t.as_path()));
            if !wanted {
                if let Ok(md) = std::fs::metadata(&p) {
                    out.push((p, md.len()));
                }
            }
        }
    }
    out
}

fn moonget_jobs() -> Vec<u8> {
    let dir = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("MoonGet");
    std::fs::read(dir.join("jobs.json")).unwrap_or_default()
}

fn sum(files: &[(PathBuf, u64)]) -> Part {
    Part { bytes: files.iter().map(|f| f.1).sum(), count: files.len() as u64 }
}

#[cfg(windows)]
fn bin() -> Part {
    use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    let mut info = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    match unsafe { SHQueryRecycleBinW(None, &mut info) } {
        Ok(()) => Part { bytes: info.i64Size.max(0) as u64, count: info.i64NumItems.max(0) as u64 },
        Err(_) => Part::default(),
    }
}
#[cfg(not(windows))]
fn bin() -> Part {
    Part::default()
}

fn removed(files: &[(PathBuf, u64)]) -> u64 {
    files.iter().filter(|(p, _)| std::fs::remove_file(p).is_ok()).map(|f| f.1).sum()
}

#[tauri::command]
pub async fn clean_scan() -> Scan {
    tauri::async_runtime::spawn_blocking(|| Scan {
        temp: sum(&stale_files(&std::env::temp_dir(), STALE, SystemTime::now())),
        leftovers: sum(&leftovers_in(&moonget_jobs())),
        bin: bin(),
    })
    .await
    .unwrap_or_default()
}

/// Frees what was chosen (`temp`, `leftovers`, `bin`); the bytes freed (the Recycle Bin's are counted only if Windows emptied it).
#[tauri::command]
pub async fn clean_run(what: Vec<String>) -> u64 {
    tauri::async_runtime::spawn_blocking(move || {
        let mut freed = 0;
        if what.iter().any(|w| w == "temp") {
            freed += removed(&stale_files(&std::env::temp_dir(), STALE, SystemTime::now()));
        }
        if what.iter().any(|w| w == "leftovers") {
            freed += removed(&leftovers_in(&moonget_jobs()));
        }
        #[cfg(windows)]
        if what.iter().any(|w| w == "bin") {
            use windows::Win32::UI::Shell::SHEmptyRecycleBinW;
            let before = bin().bytes;
            // no flags: Windows asks the user first, with its own dialog
            if unsafe { SHEmptyRecycleBinW(None, None, 0) }.is_ok() {
                freed += before.saturating_sub(bin().bytes);
            }
        }
        freed
    })
    .await
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fm-clean-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn only_files_left_alone_for_a_day_are_offered() {
        let d = scratch("temp");
        std::fs::create_dir_all(d.join("sub")).unwrap();
        std::fs::write(d.join("a.tmp"), [0u8; 10]).unwrap();
        std::fs::write(d.join("sub").join("b.log"), [0u8; 5]).unwrap();
        // as now: nothing is a day old
        assert!(stale_files(&d, STALE, SystemTime::now()).is_empty());
        // as a day and a minute later: both
        let later = SystemTime::now() + STALE + Duration::from_secs(60);
        let got = sum(&stale_files(&d, STALE, later));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(got, Part { bytes: 15, count: 2 });
    }

    #[test]
    fn moonget_pieces_go_only_for_downloads_that_will_not_go_on() {
        let d = scratch("parts");
        let t = |n: &str| d.join(n);
        for f in ["failed.iso.hdpart", "failed.iso.hdpart.json", "paused.zip.hdpart", "gone.bin.hdpart"] {
            std::fs::write(t(f), [0u8; 4]).unwrap();
        }
        let jobs = serde_json::json!([
            { "target": t("failed.iso"), "status": "error" },
            { "target": t("paused.zip"), "status": "paused" },
            { "target": t("paused.zip"), "status": "removed" },
            { "target": t("gone.bin"), "status": "removed" },
            { "target": t("done.mp4"), "status": "complete" },
        ]);
        let mut got: Vec<String> = leftovers_in(jobs.to_string().as_bytes()).into_iter().map(|(p, _)| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        got.sort();
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(got, ["failed.iso.hdpart", "failed.iso.hdpart.json", "gone.bin.hdpart"]);
    }
}

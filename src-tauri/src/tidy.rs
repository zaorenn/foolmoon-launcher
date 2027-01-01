//! The Downloads folder put in order with one press: pictures to a folder of pictures, documents to one of documents. What goes
//! where is shown first, nothing leaves the folder or is written over, and it is undone like anything MoonAgent does ("geri al").

use crate::tools::t;
use crate::undo::{self, Op};
use serde::Serialize;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A file written to this lately may still be coming, or be in use.
const FRESH: Duration = Duration::from_secs(120);
const KINDS: &[(&str, &str, &str, &[&str])] = &[
    ("pictures", "Resimler", "Pictures", &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg", "heic", "heif", "avif", "tif", "tiff", "ico", "psd", "raw", "cr2", "nef", "dng", "jfif"]),
    ("documents", "Belgeler", "Documents", &["pdf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "rtf", "txt", "md", "csv", "epub", "mobi", "pages", "numbers", "key", "udf"]),
    ("videos", "Videolar", "Videos", &["mp4", "mkv", "mov", "avi", "webm", "wmv", "m4v", "flv", "srt"]),
    ("music", "Müzik", "Music", &["mp3", "wav", "flac", "m4a", "ogg", "opus", "aac", "wma", "aiff", "mid"]),
    ("archives", "Arşivler", "Archives", &["zip", "rar", "7z", "tar", "gz", "tgz", "xz", "bz2", "zst", "iso", "img"]),
    ("programs", "Programlar", "Programs", &["exe", "msi", "msix", "msixbundle", "appx", "appxbundle", "apk", "jar", "bat", "ps1"]),
];
const HALF: &[&str] = &["crdownload", "part", "partial", "tmp", "download", "opdownload", "aria2", "!qb", "fdmdownload"];

#[derive(Serialize, Debug, PartialEq)]
pub struct Group {
    id: &'static str,
    /// The folder it goes to.
    name: String,
    files: Vec<String>,
    size: u64,
}

fn ext(name: &str) -> String {
    Path::new(name).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// What lies loose in `dir` and would go where. Folders, unknown kinds, hidden files and what is still coming stay.
fn plan(dir: &Path, now: SystemTime) -> Vec<Group> {
    let all: Vec<(String, std::fs::Metadata)> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|e| Some((e.file_name().into_string().ok()?, e.metadata().ok()?))).filter(|(_, m)| m.is_file()).collect();
    let coming: Vec<&str> = all.iter().filter(|(n, _)| HALF.contains(&ext(n).as_str())).filter_map(|(n, _)| n.rsplit_once('.').map(|x| x.0)).collect();
    let mut out = Vec::new();
    for (id, tr, en, ends) in KINDS {
        let mut l: Vec<_> = all
            .iter()
            // (2 hidden, 4 the system's; an empty file is a place kept for a download)
            .filter(|(n, m)| ends.contains(&ext(n).as_str()) && m.len() > 0 && m.file_attributes() & 6 == 0 && !coming.contains(&n.as_str()))
            .filter(|(_, m)| m.modified().into_iter().chain(m.created()).all(|at| now.duration_since(at).is_ok_and(|d| d > FRESH)))
            .collect();
        l.sort_by_key(|(n, _)| n.to_lowercase());
        if !l.is_empty() {
            out.push(Group { id, name: t(tr, en), size: l.iter().map(|x| x.1.len()).sum(), files: l.into_iter().map(|x| x.0.clone()).collect() });
        }
    }
    out
}

/// "rapor.pdf", or "rapor (2).pdf" where there is one already.
fn free(dir: &Path, name: &str) -> PathBuf {
    let (stem, end) = name.rsplit_once('.').map_or((name, String::new()), |(a, b)| (a, format!(".{b}")));
    std::iter::once(dir.join(name)).chain((2..).map(|n| dir.join(format!("{stem} ({n}){end}")))).find(|p| !p.exists()).unwrap_or_default()
}

/// How many files found their place, and how many could not be moved (open in a program).
fn put(dir: &Path, groups: Vec<Group>) -> (usize, usize) {
    let (mut moved, mut left) = (0, 0);
    for g in groups {
        let to = dir.join(&g.name);
        if std::fs::create_dir_all(&to).is_err() {
            left += g.files.len();
            continue;
        }
        let mut ops = Vec::new();
        for f in g.files {
            let (from, to) = (dir.join(&f), free(&to, &f));
            match std::fs::rename(&from, &to) {
                Ok(()) => ops.push((f, Op::Moved { from, to })),
                Err(_) => left += 1,
            }
        }
        moved += ops.len();
        undo::record_all(ops);
    }
    (moved, left)
}

#[tauri::command]
pub async fn tidy_look() -> Vec<Group> {
    tauri::async_runtime::spawn_blocking(|| plan(&crate::tools::downloads(), SystemTime::now())).await.unwrap_or_default()
}

/// `only`: the groups that were left ticked. Looked at anew: what was shown may be gone by now.
#[tauri::command]
pub async fn tidy_do(only: Vec<String>) -> Result<(usize, usize, u64), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let dir = crate::tools::downloads();
        let groups = plan(&dir, SystemTime::now()).into_iter().filter(|g| only.iter().any(|o| o == g.id)).collect();
        undo::begin(&t("İndirilenler düzenlendi", "Downloads put in order"));
        let task = undo::task();
        let (moved, left) = put(&dir, groups);
        (moved, left, task)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Everything back where it was, as long as nothing else was done since.
#[tauri::command]
pub async fn tidy_back(task: u64) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if undo::task() != task {
            return Err(t("Bu arada başka bir iş yapıldı; “geri al” artık onu geri alır.", "Something else was done since; “undo” is about that now."));
        }
        let r = undo::undo_last(false).map(|_| t("Hepsi eski yerinde.", "Everything is back where it was."));
        // folders that are empty again go as well (one with anything in it is not removed)
        for (_, tr, en, _) in KINDS {
            let _ = std::fs::remove_dir(crate::tools::downloads().join(t(tr, en)));
        }
        r
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_find_their_folder_and_nothing_is_written_over() {
        let d = std::env::temp_dir().join(format!("foolmoon-tidy-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        for n in ["a.PNG", "fatura.pdf", "film.mkv", "film.mkv.part", "oyun", "x.bilinmez", "taze.zip"] {
            std::fs::write(d.join(n), n).unwrap();
        }
        std::fs::write(d.join("bos.zip"), "").unwrap();
        assert!(plan(&d, SystemTime::now()).is_empty(), "all of them have just come");
        let later = SystemTime::now() + Duration::from_secs(300);
        let p = plan(&d, later);
        assert_eq!(p.iter().map(|g| (g.id, g.files.join(","))).collect::<Vec<_>>(), [("pictures", "a.PNG".into()), ("documents", "fatura.pdf".into()), ("archives", "taze.zip".to_string())]);
        // one of that name is there already
        let docs = d.join(&p[1].name);
        std::fs::create_dir_all(&docs).unwrap();
        std::fs::write(docs.join("fatura.pdf"), "eski").unwrap();
        assert_eq!(put(&d, p), (3, 0));
        assert_eq!(std::fs::read_to_string(docs.join("fatura.pdf")).unwrap(), "eski");
        assert_eq!(std::fs::read_to_string(docs.join("fatura (2).pdf")).unwrap(), "fatura.pdf");
        assert!(d.join("film.mkv").exists() && d.join("x.bilinmez").exists() && plan(&d, later).is_empty());
        let _ = std::fs::remove_dir_all(&d);
    }
}

//! The call's sound board: short sounds of the user's own, copied into MoonCall's folder. The window asks for them by number and
//! never by path; it plays them into the call itself (src/call/board.tsx).

use serde::Serialize;
use std::path::{Path, PathBuf};

const KINDS: [&str; 7] = ["mp3", "wav", "ogg", "opus", "m4a", "flac", "webm"];
/// A sound for a laugh, not a song.
const LARGEST: u64 = 3 * 1024 * 1024;
const MOST: usize = 40;

#[derive(Debug, Serialize, PartialEq)]
pub struct Own {
    /// Its file's name in the folder, which is also what it is called.
    id: String,
    name: String,
}

fn dir() -> PathBuf {
    crate::store::dir().join("board")
}

fn kind(p: &Path) -> Option<String> {
    let k = p.extension()?.to_str()?.to_ascii_lowercase();
    KINDS.contains(&k.as_str()).then_some(k)
}

fn list(dir: &Path) -> Vec<Own> {
    let mut l: Vec<Own> = std::fs::read_dir(dir)
        .map(|d| d.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file()) && kind(&e.path()).is_some()))
        .into_iter()
        .flatten()
        .filter_map(|e| Some(Own { id: e.file_name().to_str()?.to_string(), name: e.path().file_stem()?.to_str()?.to_string() }))
        .collect();
    l.sort_by_key(|o| o.name.to_lowercase());
    l.truncate(MOST);
    l
}

/// Copies what can be one, and says the names of those that cannot.
fn add(dir: &Path, paths: &[String]) -> Result<Vec<String>, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut not = vec![];
    for p in paths.iter().map(Path::new) {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("?").to_string();
        let fits = kind(p).is_some() && p.metadata().is_ok_and(|m| m.is_file() && (1..=LARGEST).contains(&m.len())) && list(dir).len() < MOST;
        // (one with the same name is the same sound, brought again)
        if !fits || std::fs::copy(p, dir.join(&name)).is_err() {
            not.push(name);
        }
    }
    Ok(not)
}

/// One of the list, and nothing else in or outside the folder.
fn one(dir: &Path, id: &str) -> Option<PathBuf> {
    list(dir).into_iter().find(|o| o.id == id).map(|o| dir.join(o.id))
}

#[tauri::command]
pub fn board_list() -> Vec<Own> {
    list(&dir())
}

/// Lets the user choose sounds. Answers with the names of those that could not be taken.
#[tauri::command]
pub async fn board_add(window: tauri::WebviewWindow) -> Result<Vec<String>, String> {
    let owner = window.hwnd().ok().map(|h| h.0 as isize).unwrap_or(0);
    let title = crate::tools::t("Ses tahtasına eklenecek sesler", "Sounds for the sound board");
    tauri::async_runtime::spawn_blocking(move || add(&dir(), &crate::dialog::pick_files(owner, &title))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn board_sound(id: String) -> Result<tauri::ipc::Response, String> {
    let p = one(&dir(), &id).ok_or("missing")?;
    std::fs::read(p).map(tauri::ipc::Response::new).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn board_remove(id: String) -> Result<(), String> {
    std::fs::remove_file(one(&dir(), &id).ok_or("missing")?).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_short_sounds_come_in_and_only_they_go_out() {
        let d = std::env::temp_dir().join(format!("fm-board-{}", std::process::id()));
        let from = d.join("from");
        std::fs::create_dir_all(&from).unwrap();
        let put = |n: &str, size: usize| {
            std::fs::write(from.join(n), vec![1u8; size]).unwrap();
            from.join(n).display().to_string()
        };
        let all = [put("Korna.MP3", 10), put("film.mkv", 10), put("boş.wav", 0), put("uzun.wav", LARGEST as usize + 1), put("zil.ogg", 5)];
        let to = d.join("board");
        assert_eq!(add(&to, &all).unwrap(), ["film.mkv", "boş.wav", "uzun.wav"]);
        assert_eq!(list(&to).iter().map(|o| o.name.as_str()).collect::<Vec<_>>(), ["Korna", "zil"]);
        std::fs::write(to.join("notes.txt"), "x").unwrap();
        assert!(one(&to, "zil.ogg").is_some());
        for bad in ["notes.txt", "..\\from\\film.mkv", "../from/Korna.MP3", "", "C:\\Windows\\win.ini"] {
            assert!(one(&to, bad).is_none(), "{bad}");
        }
        let many: Vec<String> = (0..MOST + 3).map(|i| put(&format!("s{i}.wav"), 3)).collect();
        assert_eq!(add(&to, &many).unwrap().len(), 5);
        let _ = std::fs::remove_dir_all(&d);
    }
}

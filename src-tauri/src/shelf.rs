//! The shelf: files dropped on the notch wait there to be dragged into another app, opened or
//! copied. Only their paths are kept, in %APPDATA%\app.foolmoon\shelf.json; the files themselves
//! stay where they are.

use crate::Lock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// Older entries fall off the end past this many.
const MAX: usize = 30;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Saved {
    path: String,
    added: u64,
}

#[derive(Serialize, Clone, Debug)]
pub struct Item {
    pub path: String,
    pub name: String,
    pub dir: bool,
    pub size: u64,
    /// The file is still there (it may have been moved or deleted since).
    pub exists: bool,
    pub added: u64,
    /// A real thumbnail for pictures, videos and documents, otherwise the file's icon.
    pub thumb: Option<String>,
}

static ITEMS: Mutex<Option<Vec<Saved>>> = Mutex::new(None);
/// Thumbnails by path and modification time, so reopening the shelf doesn't render them again.
type Thumbs = HashMap<(String, u64), Option<String>>;
static THUMBS: Mutex<Option<Thumbs>> = Mutex::new(None);

fn file() -> PathBuf {
    crate::store::dir().join("shelf.json")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn with<R>(f: impl FnOnce(&mut Vec<Saved>) -> R) -> R {
    let mut g = ITEMS.guard();
    let v = g.get_or_insert_with(|| crate::store::read(&file()).unwrap_or_default());
    let before = v.clone();
    let r = f(v);
    if *v != before {
        let p = file();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = crate::store::write(&p, serde_json::to_string(&*v).unwrap_or_default().as_bytes());
    }
    r
}

/// Puts `paths` at the front, newest first, without duplicates (a path that is already there
/// moves to the front) and at most `MAX` long.
fn merge(list: &mut Vec<Saved>, paths: &[String], at: u64) {
    for p in paths.iter().rev() {
        let p = p.trim();
        if p.is_empty() {
            continue;
        }
        list.retain(|s| !s.path.eq_ignore_ascii_case(p));
        list.insert(0, Saved { path: p.to_string(), added: at });
    }
    list.truncate(MAX);
}

fn thumb(path: &str, modified: u64) -> Option<String> {
    let key = (path.to_string(), modified);
    if let Some(t) = THUMBS.guard().get_or_insert_with(HashMap::new).get(&key) {
        return t.clone();
    }
    let t = crate::icons::render_name(path, 96, false).map(|png| crate::icons::data_url(&png));
    let mut g = THUMBS.guard();
    let m = g.get_or_insert_with(HashMap::new);
    // only what the shelf can hold, not every file it ever held (each is a base64 picture)
    if m.len() >= MAX * 2 {
        m.clear();
    }
    m.insert(key, t.clone());
    t
}

fn item(s: &Saved) -> Item {
    let p = Path::new(&s.path);
    let meta = std::fs::metadata(p).ok();
    let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| s.path.clone());
    let modified = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    Item {
        path: s.path.clone(),
        name,
        dir: meta.as_ref().is_some_and(|m| m.is_dir()),
        size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
        exists: meta.is_some(),
        added: s.added,
        thumb: if meta.is_some() { thumb(&s.path, modified) } else { None },
    }
}

pub fn list() -> Vec<Item> {
    with(|v| v.clone()).iter().map(item).collect()
}

pub fn add(paths: &[String]) -> Vec<Item> {
    let t = now();
    with(|v| merge(v, paths, t));
    list()
}

pub fn remove(paths: &[String]) -> Vec<Item> {
    with(|v| v.retain(|s| !paths.iter().any(|p| p.eq_ignore_ascii_case(&s.path))));
    list()
}

pub fn clear() -> Vec<Item> {
    with(|v| v.clear());
    list()
}

/// Starts dragging `paths` out of the notch, as Explorer would: dropped on a folder they are
/// copied there, dropped on a mail or a chat they are attached. Must run on the UI thread while
/// the mouse button is still down; it returns when the drag ends.
pub fn drag(hwnd: Option<windows::Win32::Foundation::HWND>, paths: &[String]) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Com::IDataObject;
    use windows::Win32::System::Ole::{DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE};
    use windows::Win32::UI::Shell::Common::ITEMIDLIST;
    use windows::Win32::UI::Shell::{ILFree, SHCreateShellItemArrayFromIDLists, SHDoDragDrop, SHParseDisplayName, BHID_DataObject};

    let mut ids: Vec<*mut ITEMIDLIST> = Vec::new();
    for p in paths.iter().filter(|p| Path::new(p).exists()) {
        let mut id = std::ptr::null_mut();
        if unsafe { SHParseDisplayName(&HSTRING::from(p.as_str()), None, &mut id, 0, None) }.is_ok() && !id.is_null() {
            ids.push(id);
        }
    }
    if ids.is_empty() {
        return Err("nothing to drag".into());
    }
    let res = unsafe {
        let refs: Vec<*const ITEMIDLIST> = ids.iter().map(|p| *p as *const _).collect();
        SHCreateShellItemArrayFromIDLists(&refs)
            .and_then(|arr| arr.BindToHandler::<_, IDataObject>(None, &BHID_DataObject))
            .and_then(|data| SHDoDragDrop(hwnd, &data, None, DROPEFFECT_COPY | DROPEFFECT_LINK | DROPEFFECT_MOVE))
    };
    for id in ids {
        unsafe { ILFree(Some(id)) };
    }
    res.map(|_| ()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(v: &[Saved]) -> Vec<&str> {
        v.iter().map(|s| s.path.as_str()).collect()
    }

    #[test]
    fn newest_first_without_duplicates() {
        let mut v = Vec::new();
        merge(&mut v, &["C:\\a.txt".into(), "C:\\b.txt".into()], 1);
        assert_eq!(paths(&v), ["C:\\a.txt", "C:\\b.txt"]);
        // dropping one again moves it to the front instead of adding it twice
        merge(&mut v, &["c:\\B.TXT".into(), " ".into()], 2);
        assert_eq!(paths(&v), ["c:\\B.TXT", "C:\\a.txt"]);
        assert_eq!(v[0].added, 2);
    }

    #[test]
    fn keeps_at_most_max() {
        let mut v = Vec::new();
        let many: Vec<String> = (0..MAX + 5).map(|i| format!("C:\\f{i}")).collect();
        merge(&mut v, &many, 1);
        assert_eq!(v.len(), MAX);
        assert_eq!(v[0].path, "C:\\f0");
    }
}

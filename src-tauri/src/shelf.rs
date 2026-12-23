//! The shelf in the notch: files dropped on it, and text and links put there by the other apps, wait to be dragged into another
//! app, opened or copied. It is the family's one shelf (Evrensel Raf, foolmoon_core::shelf, `shelf.json` in the shared folder):
//! MoonFiles' shelf pane shows the same files, MoonBrowser puts links and text on it (`foolmoon.exe --shelf`). Only paths are
//! kept; the files themselves stay where they are.

use crate::Lock;
use foolmoon_core::shelf as family;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

#[derive(Serialize, Clone, Debug)]
pub struct Item {
    /// "file", "text" or "link".
    pub kind: String,
    /// A file's path; the text or the address otherwise (and its key: what remove is given).
    pub path: String,
    pub name: String,
    pub dir: bool,
    pub size: u64,
    /// The file is still there (it may have been moved or deleted since); text and links always are.
    pub exists: bool,
    pub added: u64,
    /// The app it came from (its id), when it said.
    pub from: String,
    /// A real thumbnail for pictures, videos and documents, otherwise the file's icon.
    pub thumb: Option<String>,
}

/// Thumbnails by path and modification time, so reopening the shelf doesn't render them again.
type Thumbs = HashMap<(String, u64), Option<String>>;
static THUMBS: Mutex<Option<Thumbs>> = Mutex::new(None);

fn thumb(path: &str, modified: u64) -> Option<String> {
    let key = (path.to_string(), modified);
    if let Some(t) = THUMBS.guard().get_or_insert_with(HashMap::new).get(&key) {
        return t.clone();
    }
    let t = crate::icons::render_name(path, 96, false).map(|png| crate::icons::data_url(&png));
    let mut g = THUMBS.guard();
    let m = g.get_or_insert_with(HashMap::new);
    // only what the shelf can hold, not every file it ever held (each is a base64 picture)
    if m.len() >= family::MOST * 2 {
        m.clear();
    }
    m.insert(key, t.clone());
    t
}

fn item(s: &family::Item) -> Item {
    if s.kind != "file" {
        return Item { kind: s.kind.clone(), path: s.value.clone(), name: s.label(), dir: false, size: s.value.len() as u64, exists: true, added: s.at, from: s.from.clone(), thumb: None };
    }
    let p = Path::new(&s.value);
    let meta = std::fs::metadata(p).ok();
    let modified = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs()).unwrap_or(0);
    Item {
        kind: s.kind.clone(),
        path: s.value.clone(),
        name: s.label(),
        dir: meta.as_ref().is_some_and(|m| m.is_dir()),
        size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
        exists: meta.is_some(),
        added: s.at,
        from: s.from.clone(),
        thumb: if meta.is_some() { thumb(&s.value, modified) } else { None },
    }
}

pub fn list() -> Vec<Item> {
    family::all().iter().map(item).collect()
}

/// Files dropped on the notch (or a picture from Lens).
pub fn add(paths: &[String]) -> Vec<Item> {
    let items: Vec<_> = paths.iter().filter_map(|p| family::Item::new("file", p, "foolmoon")).collect();
    if let Err(e) = family::add(items) {
        crate::logs::write("foolmoon", &format!("shelf: {e}"));
    }
    list()
}

/// Words let go on the notch: an address is kept as a link.
pub fn note(text: &str) -> Vec<Item> {
    if let Some(i) = family::Item::new("link", text, "foolmoon").or_else(|| family::Item::new("text", text, "foolmoon")) {
        if let Err(e) = family::add(vec![i]) {
            crate::logs::write("foolmoon", &format!("shelf: {e}"));
        }
    }
    list()
}

/// Takes off what `keys` name (a file's path, a text, an address).
pub fn remove(keys: &[String]) -> Vec<Item> {
    let ats: Vec<u64> = family::all().into_iter().filter(|i| keys.iter().any(|k| if i.kind == "file" { k.eq_ignore_ascii_case(&i.value) } else { *k == i.value })).map(|i| i.at).collect();
    for at in ats {
        let _ = family::remove(at);
    }
    list()
}

pub fn clear() -> Vec<Item> {
    let _ = family::clear(None);
    list()
}

/// The notch's own shelf of before (%APPDATA%\app.foolmoon\shelf.json, files only) put on the family's, once.
#[derive(Deserialize, Serialize)]
struct Old {
    path: String,
    #[serde(default)]
    added: u64,
}

pub fn move_old() {
    let old = crate::store::dir().join("shelf.json");
    let Some(items) = crate::store::read::<Vec<Old>>(&old) else { return };
    let mut new: Vec<family::Item> = items.iter().filter_map(|o| family::Item::new("file", &o.path, "foolmoon").map(|i| family::Item { at: o.added.max(1), ..i })).collect();
    new.sort_by_key(|i| std::cmp::Reverse(i.at));
    let now: Vec<family::Item> = family::all();
    // what is there now stays first; the old ones under it, in their order
    let mut all = now.clone();
    for n in new {
        if !all.iter().any(|i| i.kind == "file" && i.value.eq_ignore_ascii_case(&n.value)) {
            all.push(n);
        }
    }
    all.truncate(family::MOST);
    if all != now {
        let keep: Vec<family::Item> = all.into_iter().rev().collect();
        let _ = family::clear(None);
        for k in keep {
            let at = k.at;
            let _ = family::add(vec![family::Item { at, ..k }]);
        }
    }
    let _ = std::fs::rename(&old, old.with_extension("json.moved"));
}

/// Tells every window when the family's shelf changed (the notch reads it again).
pub fn watch(app: tauri::AppHandle) {
    use tauri::Emitter;
    match foolmoon_core::shared::watch(&["shelf.json"], move |_| {
        let _ = app.emit("shelf-changed", ());
    }) {
        Ok(w) => std::mem::forget(w), // for as long as FoolMoon runs
        Err(e) => crate::logs::write("foolmoon", &format!("the shelf is not watched: {e}")),
    }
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


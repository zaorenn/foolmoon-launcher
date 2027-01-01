//! File search and previews, folders, and the notch’s file shelf.

use crate::*;
use tauri::{AppHandle, Manager};

/// The folder picker, over the Settings window.
#[tauri::command]
pub async fn folder_pick(app: AppHandle, start: Option<String>) -> Option<String> {
    let owner = app.get_webview_window("settings").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    let title = if tools::tr() { "Klasör seç" } else { "Choose a folder" };
    tauri::async_runtime::spawn_blocking(move || dialog::pick_folder(owner, title, start.as_deref().map(std::path::Path::new)).map(|p| p.display().to_string())).await.ok().flatten()
}

/// Off the main thread: asking Everything means a hidden window waiting for its answer.
#[tauri::command]
pub async fn files_search(query: String) -> Vec<files::Hit> {
    files::start();
    tauri::async_runtime::spawn_blocking(move || {
        // an installed Everything that is not running is started; its answers follow shortly
        if !everything::ready() {
            everything::wake();
        }
        files::search(&query, 60)
    })
    .await
    .unwrap_or_default()
}

/// Files whose text says the words (MoonFind); none when it does not run.
#[tauri::command]
pub async fn files_inside(query: String) -> Vec<find::Inside> {
    tauri::async_runtime::spawn_blocking(move || find::search(&query, 30)).await.unwrap_or_default()
}

#[tauri::command]
pub async fn files_status() -> files::Status {
    files::start();
    tauri::async_runtime::spawn_blocking(files::status).await.unwrap_or(files::Status { ready: false, count: 0, everything: false, installed: false })
}

/// Installs Everything for searching the whole PC (Windows asks for permission first).
#[tauri::command]
pub async fn everything_install() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(everything::install).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn files_reindex() {
    std::thread::spawn(files::rebuild);
}

#[tauri::command]
pub async fn file_preview(path: String) -> preview::Preview {
    tauri::async_runtime::spawn_blocking(move || {
        let _com = com::Com::sta();
        preview::of(&path)
    })
    .await
    .unwrap_or_default()
}

/// A model seen from one side, as bare pixels: while it is turned a picture is asked for every
/// frame, and packing and unpacking a PNG each time would take longer than drawing it.
#[tauri::command]
pub async fn file_model(path: String, yaw: f32, pitch: f32, zoom: f32, w: u32, h: u32, color: String) -> tauri::ipc::Response {
    let px = tauri::async_runtime::spawn_blocking(move || preview::turn(&path, yaw, pitch, zoom, w, h, &color)).await.ok().flatten();
    tauri::ipc::Response::new(px.unwrap_or_default())
}

#[tauri::command]
pub async fn file_icons(paths: Vec<String>) -> std::collections::HashMap<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _com = com::Com::sta();
        paths.into_iter().filter_map(|p| icons::render_name(&p, 32, true).map(|i| (p, icons::data_url(&i)))).collect()
    })
        .await
        .unwrap_or_default()
}

#[tauri::command(async)]
pub fn file_reveal(path: String) -> Result<(), String> {
    crate::shell::reveal(std::path::Path::new(&path))
}

/// Opens a file in Peek (MoonFiles' instant universal previewer) if installed.
#[tauri::command]
pub fn file_peek(path: String) -> Result<(), String> {
    files::open_peek(&path)
}

/// Off the main thread: a large folder takes a while to go to the Recycle Bin, and every window
/// froze meanwhile.
#[tauri::command]
pub async fn file_trash(path: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _com = com::Com::sta();
        files::trash(&path)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Copies files themselves (not their paths), so they can be pasted in Explorer.
#[tauri::command]
pub fn file_copy(paths: Vec<String>) -> bool {
    let c = clipboard::Clip { id: String::new(), kind: "files".into(), text: String::new(), files: paths, w: 0, h: 0, app: String::new(), time: 0, pinned: false, copies: 0, sum: 0, size: 0 };
    clipboard::set(&c)
}

#[tauri::command]
pub async fn shelf_list() -> Vec<shelf::Item> {
    tauri::async_runtime::spawn_blocking(shelf::list).await.unwrap_or_default()
}

/// Files dropped on the notch.
#[tauri::command]
pub async fn shelf_add(paths: Vec<String>) -> Vec<shelf::Item> {
    tauri::async_runtime::spawn_blocking(move || shelf::add(&paths)).await.unwrap_or_default()
}

/// Words or an address let go on the notch.
#[tauri::command]
pub async fn shelf_note(text: String) -> Vec<shelf::Item> {
    tauri::async_runtime::spawn_blocking(move || shelf::note(&text)).await.unwrap_or_default()
}

#[tauri::command]
pub async fn shelf_remove(paths: Vec<String>) -> Vec<shelf::Item> {
    tauri::async_runtime::spawn_blocking(move || shelf::remove(&paths)).await.unwrap_or_default()
}

#[tauri::command]
pub async fn shelf_clear() -> Vec<shelf::Item> {
    tauri::async_runtime::spawn_blocking(shelf::clear).await.unwrap_or_default()
}

/// Puts the files on the clipboard, ready to paste into a folder, a chat or a mail.
#[tauri::command]
pub fn shelf_copy(paths: Vec<String>) -> Result<(), String> {
    let c = clipboard::Clip { id: String::new(), kind: "files".into(), text: String::new(), files: paths, w: 0, h: 0, app: String::new(), time: 0, pinned: false, copies: 0, sum: 0, size: 0 };
    clipboard::set(&c).then_some(()).ok_or_else(|| "clipboard busy".into())
}

/// Drags files from the shelf into another app. The drag runs on the UI thread, which owns the
/// mouse while the button is down.
#[tauri::command(async)]
pub fn shelf_drag(app: AppHandle, paths: Vec<String>) -> Result<(), String> {
    let hwnd = app.get_webview_window("notch").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    app.run_on_main_thread(move || {
        let h = (hwnd != 0).then_some(windows::Win32::Foundation::HWND(hwnd as *mut _));
        if let Err(e) = shelf::drag(h, &paths) {
            crate::logs::write("foolmoon", &format!("shelf drag: {e}"));
        }
    })
    .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn path_is_dir(path: String) -> bool {
    std::path::Path::new(&path).is_dir()
}

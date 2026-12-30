//! The notch and the Moon Pet, and pet packs.

use crate::*;
use serde_json::Value;
use tauri::{AppHandle, Manager};

/// Theme and pet packs kept in Settings.
/// Off the main thread: each pack is read and checked whole, pictures and all (up to 16 MB), and
/// every window stalled while Settings listed them or the pet put its pack on.
#[tauri::command]
pub async fn packs_list() -> Vec<packs::Info> {
    tauri::async_runtime::spawn_blocking(packs::list).await.unwrap_or_default()
}

#[tauri::command]
pub async fn pack_get(id: String) -> Option<packs::Pack> {
    tauri::async_runtime::spawn_blocking(move || packs::get(&id)).await.ok().flatten()
}

/// Imports a .moonpack file: the one given (dropped on Settings), or one picked over Settings.
/// None when the picker was cancelled.
#[tauri::command]
pub async fn pack_import(app: AppHandle, path: Option<String>) -> Result<Option<packs::Info>, String> {
    let owner = app.get_webview_window("settings").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let path = match path {
            Some(p) => std::path::PathBuf::from(p),
            None => match dialog::pick_file(owner, if tr { "Tema ya da pet paketi aç" } else { "Open a theme or pet pack" }, if tr { "FoolMoon paketi" } else { "FoolMoon pack" }, packs::EXT) {
                Some(p) => p,
                None => return Ok(None),
            },
        };
        let i = packs::import(&path)?;
        moon::emit("packs-changed", Value::Null);
        Ok(Some(i))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Forgets a kept pack; a pet that came from it goes back to the Moon Pet.
#[tauri::command]
pub fn pack_remove(id: String) {
    packs::remove(&id);
    moon::emit("packs-changed", Value::Null);
    let mut s = settings::get();
    if s.pet_pack == id {
        s.pet_pack.clear();
        settings::set(s);
    }
}

/// Saves a pack put together in Settings where the user picks. Returns where, or None when the
/// picker was cancelled.
#[tauri::command]
pub async fn pack_export(app: AppHandle, pack: packs::Pack) -> Result<Option<String>, String> {
    let owner = app.get_webview_window("settings").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let name = format!("{}.{}", packs::id_of(&pack.name), packs::EXT);
        let Some(path) = dialog::save_file(owner, if tr { "Paketi kaydet" } else { "Save the pack" }, if tr { "FoolMoon paketi" } else { "FoolMoon pack" }, packs::EXT, &name) else {
            return Ok(None);
        };
        packs::export(&path, pack)?;
        Ok(Some(path.display().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Saves a Studio-created pack directly into the user's packs list.
#[tauri::command]
pub async fn pack_save_local(pack: packs::Pack) -> Result<packs::Info, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let i = packs::save_pack(pack)?;
        moon::emit("packs-changed", Value::Null);
        Ok(i)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Encodes a pack's theme & Notch settings into a compact `foolmoon://pack/...` 1-click share link.
#[tauri::command]
pub fn pack_share_encode(pack: packs::Pack) -> Result<String, String> {
    packs::encode_share(pack)
}

/// Imports a `foolmoon://pack/...` 1-click share link into the user's packs list.
#[tauri::command]
pub async fn pack_share_import(code: String) -> Result<packs::Info, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let i = packs::import_share(&code)?;
        moon::emit("packs-changed", Value::Null);
        Ok(i)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Writes the active theme & Notch palette to `%APPDATA%\FoolMoon\shared\theme.json` for all ecosystem apps.
#[tauri::command]
pub fn theme_sync_write(theme: Value, picture: Option<String>) -> Result<(), String> {
    theme_sync::write(theme, picture.as_deref())
}

/// One app's own look (`theme` null: back to the shared one).
#[tauri::command]
pub fn theme_app_write(app: String, theme: Option<Value>) -> Result<(), String> {
    theme_sync::write_for(&app, theme)
}

#[tauri::command]
pub fn theme_app_list() -> Vec<Value> {
    theme_sync::own_looks()
}

#[tauri::command]
pub fn pet_hit(x: f64, y: f64, w: f64, h: f64) {
    pet::set_hit(x, y, w, h);
}

#[tauri::command]
pub fn pet_walk(app: AppHandle, x: f64, speed: f64) {
    pet::walk(&app, x, speed);
}

#[tauri::command]
pub fn pet_stop() {
    pet::stop();
}

#[tauri::command]
pub fn pet_spot(app: AppHandle) -> f64 {
    pet::spot(&app)
}

/// Shows or hides the pet and remembers the choice.
#[tauri::command]
pub async fn pet_show(app: AppHandle, on: bool) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let mut s = settings::stored();
        s.pet_off = !on;
        settings::set(s);
        let a = app.clone();
        let _ = app.run_on_main_thread(move || if on { pet::open(&a) } else { pet::close(&a) });
    })
    .await;
}

/// What the other FoolMoon apps show of the pet: its name and a picture for each mood, in the folder they share. None: no pet.
#[tauri::command]
pub async fn pet_share(name: String, moods: std::collections::BTreeMap<String, String>) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let moods: std::collections::BTreeMap<String, String> = moods.into_iter().filter_map(|(k, v)| packs::clean_frame(&v).map(|v| (k, v))).collect();
        let at = crate::store::shared_dir().join("pet.json");
        if moods.is_empty() {
            let _ = std::fs::remove_file(at);
            return;
        }
        let name: String = name.chars().filter(|c| !c.is_control()).take(24).collect();
        let bytes = serde_json::to_vec(&serde_json::json!({ "name": name, "moods": moods })).unwrap_or_default();
        if std::fs::read(&at).ok().as_deref() != Some(&bytes) {
            let _ = crate::store::write(&at, &bytes);
        }
    })
    .await;
}

/// Moves the pet between the taskbar and the notch ("notch" docks it there).
#[tauri::command]
pub async fn pet_home(app: AppHandle, home: String) {
    let _ = tauri::async_runtime::spawn_blocking(move || pet::set_home(&app, home == "notch")).await;
}

/// The pet is pulled out of the notch: back to the taskbar, hanging from the cursor until let go.
#[tauri::command]
pub async fn pet_undock(app: AppHandle) {
    let _ = tauri::async_runtime::spawn_blocking(move || pet::undock(&app)).await;
}

/// Where the notch sits ("island", "top", "bottom" or "taskbar"), from Settings ▸ Appearance. Says whether the main screen keeps room
/// for a taskbar at its lower edge: in it the notch covers nothing.
#[tauri::command]
pub fn notch_place(app: AppHandle, place: String) -> bool {
    let Some(w) = app.get_webview_window("notch") else { return false };
    notch::set_place(&w, &place);
    notch::band(&w)
}

/// Double-clicking the pet opens the launcher.
#[tauri::command]
pub fn pet_action(app: AppHandle, action: String) {
    if action == "launcher" {
        toggle_launcher(&app);
    }
}

#[tauri::command]
pub fn notch_hit(x: f64, y: f64, w: f64, h: f64) {
    *notch::HIT.guard() = (x, y, w, h);
}

/// Where the taskbar's islands are: they take clicks, but resting on them does not open the notch.
#[tauri::command]
pub fn notch_isles(rects: Vec<(f64, f64, f64, f64)>) {
    *notch::ISLES.guard() = rects;
}

/// Where the call's own small island is; without a width there is none.
#[tauri::command]
pub fn notch_beside(x: f64, y: f64, w: f64, h: f64) {
    *notch::BESIDE.guard() = (x, y, w, h);
}

/// The glass the notch lies on, and where (page pixels: x, y, w, h, radius): the notch, and with a taskbar around it every island.
/// Without a width nothing of it shows.
#[tauri::command]
pub fn notch_glass(window: tauri::WebviewWindow, glass: Option<foolmoon_core::theme::Glass>, rects: Vec<[f64; 5]>) -> bool {
    match glass {
        Some(g) if window.label() == "notch" => crate::liquid::put_under(&window, &g, true, &rects),
        _ => {
            crate::liquid::take(&window);
            false
        }
    }
}

/// The notch is on its way to another size and is drawn here now: its glass goes along.
#[tauri::command]
pub fn notch_glass_at(window: tauri::WebviewWindow, rects: Vec<[f64; 5]>) {
    if window.label() == "notch" {
        crate::liquid::move_to(&window, &rects);
    }
}

/// The notch has drawn itself open for the pointer that came to it.
#[tauri::command]
pub fn notch_opened() {
    notch::opened();
}

#[tauri::command]
pub fn notch_focus(app: AppHandle) {
    fg::remember(0);
    if let Some(w) = app.get_webview_window("notch") {
        let _ = w.set_focus();
    }
}

/// The notch is done with the keyboard: the window that had it before gets it back.
#[tauri::command]
pub fn notch_leave() {
    fg::restore();
}

//! The Apps page: the other FoolMoon apps.

use crate::family;
use tauri::{AppHandle, Emitter};

async fn aside<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

/// Opens the page in the launcher, from Settings.
#[tauri::command]
pub fn family_show(app: AppHandle) {
    crate::run_command(&app, "apps");
}

#[tauri::command]
pub async fn family_page() -> Result<family::Page, String> {
    aside(|| Ok(family::page())).await
}

#[tauri::command]
pub async fn family_check(app: AppHandle) -> Result<(), String> {
    aside(move || {
        family::check(&app);
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn family_install(app: AppHandle, id: String) -> Result<(), String> {
    family::install(app, &id)
}

#[tauri::command]
pub async fn family_open(id: String) -> Result<(), String> {
    aside(move || family::open(&id)).await
}

/// `hard`: the app was asked once already and is still open.
#[tauri::command]
pub async fn family_close(app: AppHandle, id: String, hard: bool) -> Result<(), String> {
    aside(move || {
        let r = family::close(&id, hard);
        let _ = app.emit("family", ());
        r
    })
    .await
}

#[tauri::command]
pub async fn family_remove(app: AppHandle, id: String) -> Result<(), String> {
    aside(move || family::remove(&app, &id)).await
}

/// The GitHub key for private repositories; it goes to Windows' Credential Manager and never back to a page.
#[tauri::command]
pub async fn family_key(app: AppHandle, key: String) -> Result<(), String> {
    aside(move || family::set_key(&app, &key)).await
}

#[tauri::command]
pub async fn family_task_key(on: bool) -> Result<(), String> {
    aside(move || family::set_task_key(on)).await
}

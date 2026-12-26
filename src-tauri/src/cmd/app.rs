//! Settings, the first run, updates, backups and the keyboard hook.

use crate::*;
use serde_json::Value;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};

/// Saves a backup of the setup (no keys or passwords) where the user picks. Returns where, or
/// None when the picker was cancelled.
#[tauri::command]
pub async fn backup_export(app: AppHandle, prefs: serde_json::Map<String, Value>) -> Result<Option<String>, String> {
    let owner = app.get_webview_window("settings").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let name = if tr { "FoolMoon yedeği.json" } else { "FoolMoon backup.json" };
        let Some(path) = dialog::save_file(owner, if tr { "Yedeği kaydet" } else { "Save the backup" }, if tr { "FoolMoon yedeği" } else { "FoolMoon backup" }, "json", name) else {
            return Ok(None);
        };
        let bytes = serde_json::to_vec_pretty(&backup::make(&prefs)).map_err(|e| e.to_string())?;
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
        Ok(Some(path.display().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Opens a backup and puts it back. Returns the windows' choices to restore and how many snippets
/// and links came with it, or None when the picker was cancelled.
#[tauri::command]
pub async fn backup_import(app: AppHandle) -> Result<Option<Value>, String> {
    let owner = app.get_webview_window("settings").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = dialog::pick_file(owner, if tr { "Yedeği aç" } else { "Open a backup" }, if tr { "FoolMoon yedeği" } else { "FoolMoon backup" }, "json") else {
            return Ok(None);
        };
        let bytes = std::fs::read(&path).map_err(|e| if tr { format!("Dosya açılamadı: {e}") } else { format!("Could not open the file: {e}") })?;
        let v: Value = serde_json::from_slice(&bytes).map_err(|_| if tr { "Dosya okunamadı; bozuk ya da bir FoolMoon yedeği değil.".to_string() } else { "Could not read the file; it is damaged or not a FoolMoon backup.".to_string() })?;
        let (prefs, n) = backup::restore(&v, tr)?;
        moon::emit("settings-changed", Value::Null);
        Ok(Some(serde_json::json!({"prefs": prefs, "items": n})))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Settings ▸ About and the notch: this version, the latest one and how an update is going.
#[tauri::command]
pub fn update_status() -> updater::Status {
    updater::status()
}

/// Asks GitHub now instead of waiting for the next check.
#[tauri::command]
pub async fn update_check(app: AppHandle) -> updater::Status {
    tauri::async_runtime::spawn_blocking(move || updater::check(&app, true)).await.unwrap_or_else(|_| updater::status())
}

/// Downloads the newer version and hands over to its installer, which restarts FoolMoon.
#[tauri::command]
pub fn update_install(app: AppHandle) -> Result<(), String> {
    updater::install(app)
}

/// How the keyboard hook is doing: on or off and why, and how often Windows dropped it.
#[tauri::command]
pub fn keyboard_health() -> serde_json::Value {
    winkey::health()
}

/// The keyboard hook's kill switch.
#[tauri::command]
pub fn keyboard_off(off: bool) {
    std::thread::spawn(move || winkey::kill_switch(off));
}

#[tauri::command]
pub fn winkey_enable(on: bool) {
    winkey::ENABLED.store(on, Ordering::Relaxed);
}

/// The setup's page about the Windows key is in front (or no longer is): its presses are shown there and open nothing.
#[tauri::command]
pub fn winkey_lesson(on: bool) {
    winkey::lesson(on);
}

/// Settings ▸ Shortcuts: where each shortcut stands; with `press`, each one is really pressed.
#[tauri::command]
pub async fn hotkeys_check(press: bool) -> Vec<settings::KeyCheck> {
    tauri::async_runtime::spawn_blocking(move || settings::check(press)).await.unwrap_or_default()
}

/// Runs a shortcut's command once, as its key would. Commands that end the session or cannot be
/// undone are not tried from here.
#[tauri::command]
pub fn hotkey_try(app: AppHandle, cmd: String) -> Result<(), String> {
    if ["sys:sleep", "sys:restart", "sys:shutdown", "sys:sign-out", "sys:empty-trash", "sys:lock"].contains(&cmd.as_str()) {
        return Err("risky".into());
    }
    run_command(&app, &cmd);
    Ok(())
}

#[tauri::command]
pub fn settings_get() -> settings::Settings {
    settings::get()
}

#[tauri::command]
pub async fn settings_set(value: settings::Settings) -> Vec<String> {
    let out = tauri::async_runtime::spawn_blocking(move || settings::set(value)).await.unwrap_or_default();
    system::refresh_focus();
    out
}

/// Opens Settings, on `page` when given (a tab id such as "voice").
#[tauri::command]
pub async fn settings_open(app: AppHandle, page: Option<String>) -> Result<(), String> {
    open_settings(&app, page)
}

#[tauri::command]
pub async fn onboarding_done(app: AppHandle) {
    let _ = tauri::async_runtime::spawn_blocking(settings::mark_onboarded).await;
    if let Some(w) = app.get_webview_window("onboarding") {
        let _ = w.close();
    }
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if !settings::stored().pet_off {
            pet::open(&a);
        }
        // shown, not toggled: finished twice it would open and close again
        if !a.get_webview_window("launcher").is_some_and(|w| w.is_visible().unwrap_or(false)) {
            toggle_launcher(&a);
        }
    });
}

/// Async on purpose: a synchronous command that builds a window deadlocks on Windows (the
/// window waits for the main thread, which is busy running the command).
#[tauri::command]
pub async fn onboarding_open(app: AppHandle) {
    open_onboarding(&app);
}

/// A failure in one of the windows that nothing there handled, into ui.log.
#[tauri::command]
pub fn ui_log(window: tauri::Window, line: String) {
    crate::logs::write("ui", &format!("{}: {line}", window.label()));
}

#[tauri::command]
pub fn data_dir() -> String {
    crate::store::dir().to_string_lossy().into_owned()
}

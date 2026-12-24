//! The settings of the other FoolMoon apps, in Settings here (`foolmoon_core::prefs`). Each app puts up a sheet of what it has; a
//! change made here is a wish written beside it, which the app carries out itself, at once when it runs and at its next start when it
//! does not. So one place changes everything, and every settings file still has a single writer.

use crate::tools::t;
use foolmoon_core::prefs::{self, Sheet};
use serde::Serialize;
use serde_json::{Map, Value};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// The apps that have settings, in the order they stand on the left.
pub const APPS: [&str; 6] = ["moonfiles", "moonbrowser", "moonterm", "moontask", "moonnotes", "moonget"];

#[derive(Serialize)]
pub struct AppSet {
    id: &'static str,
    name: &'static str,
    running: bool,
    /// The app has put its settings up; false for a version that does not know of it, or one that never ran.
    ready: bool,
    sheet: Sheet,
    /// Asked for, and not carried out yet.
    wishes: Map<String, Value>,
}

fn known(app: &str) -> Result<&'static str, String> {
    APPS.iter().find(|a| **a == app).copied().ok_or_else(|| "?".to_string())
}

fn read(id: &'static str) -> AppSet {
    let sheet = prefs::sheet(id);
    AppSet {
        id,
        name: crate::family::name_of(id),
        running: crate::family::runs(id),
        ready: sheet.is_some(),
        sheet: sheet.unwrap_or_default(),
        wishes: prefs::wishes(id),
    }
}

/// Tells the Settings window which app's settings were put up anew.
pub fn start(app: AppHandle) {
    let names: Vec<String> = APPS.iter().flat_map(|a| [prefs::sheet_name(a), prefs::wish_name(a)]).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let watched = foolmoon_core::shared::watch(&names, move |file| {
        // settings.<app>.json, settings.<app>.wish.json
        if let Some(id) = file.split('.').nth(1).and_then(|a| known(a).ok()) {
            let _ = app.emit_to("settings", "app-settings", id);
        }
    });
    match watched {
        Ok(w) => std::mem::forget(w), // for as long as FoolMoon runs
        Err(e) => log::warn!("the apps' settings are not watched: {e}"),
    }
}

/// The settings of every app on this PC.
#[tauri::command]
pub async fn appsets() -> Vec<AppSet> {
    let all = || APPS.into_iter().filter(|a| crate::family::has_app(a)).map(read).collect();
    tauri::async_runtime::spawn_blocking(all).await.unwrap_or_default()
}

#[tauri::command]
pub async fn appset(app: String) -> Result<AppSet, String> {
    let id = known(&app)?;
    tauri::async_runtime::spawn_blocking(move || read(id)).await.map_err(|e| e.to_string())
}

/// Asks an app for a change; null for the setting as it came.
#[tauri::command]
pub async fn appset_wish(app: String, key: String, value: Value) -> Result<(), String> {
    let id = known(&app)?;
    tauri::async_runtime::spawn_blocking(move || prefs::wish(id, &key, value).map_err(|e| e.to_string())).await.map_err(|e| e.to_string())?
}

/// Opens a page of the app's own settings; `page` is one of its sheet's.
#[tauri::command]
pub async fn appset_open(app: String, page: String) -> Result<(), String> {
    let id = known(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let open = prefs::sheet(id).and_then(|s| s.pages.into_iter().find(|p| p.id == page)).map(|p| p.open).unwrap_or_default();
        if open.is_empty() {
            return crate::family::open(id);
        }
        if id == "moonbrowser" {
            return browser(&open);
        }
        let exe = crate::family::program_of(id).ok_or_else(|| t("Uygulama bulunamadı.", "The app was not found."))?;
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(windows::Win32::UI::WindowsAndMessaging::ASFW_ANY) };
        std::process::Command::new(exe).args(open.split(' ')).spawn().map(|_| ()).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// MoonBrowser hears it over its pipe, once it runs.
fn browser(page: &str) -> Result<(), String> {
    let line = format!("settings\t{page}");
    let ask = || crate::shell::browser_ask(&line, Duration::from_millis(1500)).is_ok_and(|a| a.trim() == "true");
    if ask() {
        return Ok(());
    }
    crate::family::open("moonbrowser")?;
    for _ in 0..20 {
        std::thread::sleep(Duration::from_millis(500));
        if ask() {
            break;
        }
    }
    Ok(())
}

//! Local models, the components that download on demand, and the memory the engines hold.

use crate::*;
use serde_json::Value;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub async fn models_advice() -> Value {
    tauri::async_runtime::spawn_blocking(models::advice).await.unwrap_or(Value::Null)
}

#[tauri::command]
pub async fn model_pull(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || models::pull(&id)).await.map_err(|e| e.to_string())?
}

/// Downloads the engine alone, for the models LM Studio has on this PC.
#[tauri::command]
pub async fn engine_get() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(engine::pull_engine).await.map_err(|e| e.to_string())?
}

/// Turns fast writing on or off for FoolMoon's engine; turned on, the file of the model that can do it is downloaded if it is not here.
#[tauri::command]
pub async fn engine_fast(id: String, on: bool) -> Result<(), String> {
    let mut s = crate::settings::get();
    s.engine_fast = on;
    crate::settings::set(s);
    if on && engine::fast_state(&id) == "get" {
        return tauri::async_runtime::spawn_blocking(move || engine::pull(&id)).await.map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Cancels one model's download, or all of them.
#[tauri::command]
pub fn model_cancel(id: Option<String>) {
    engine::cancel(id.as_deref());
}

#[tauri::command]
pub async fn model_remove(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || engine::remove(&id)).await.map_err(|e| e.to_string())?
}

/// Lets the user pick another folder for the models and moves the downloaded ones there.
/// Returns the new folder, or None when the picker was cancelled.
#[tauri::command]
pub async fn models_move(app: AppHandle) -> Result<Option<String>, String> {
    let owner = app.get_webview_window("settings").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    let title = if tools::tr() { "Modeller nerede dursun?" } else { "Where should the models be kept?" };
    tauri::async_runtime::spawn_blocking(move || {
        let Some(to) = dialog::pick_folder(owner, title, Some(&engine::models_dir())) else {
            return Ok(None);
        };
        engine::move_to(&to)?;
        Ok(Some(to.display().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Uses a downloaded model for MoonAgent ("agent") or for looking at the screen ("vision").
#[tauri::command]
pub fn model_use(id: String, role: String) {
    let mut s = settings::get();
    if role == "vision" {
        s.vision_model = id;
    } else {
        s.moon_provider = models::source(&id).into();
        s.moon_model = id;
    }
    settings::set(s);
}

/// Off the main thread: the first look at the hardware runs nvidia-smi, a moment the windows
/// stalled for when the Components page first opened.
#[tauri::command]
pub async fn components_list() -> Vec<components::Component> {
    tauri::async_runtime::spawn_blocking(components::list).await.unwrap_or_default()
}

/// Downloads a component (only ever called from the Install button in Settings).
#[tauri::command]
pub async fn component_install(app: AppHandle, id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || components::install(&app, &id)).await.map_err(|e| e.to_string())?
}

/// Cancels one install, or all of them.
#[tauri::command]
pub fn component_cancel(id: Option<String>) {
    components::cancel(id.as_deref());
}

/// Off the main thread: a voice engine takes its Python with it, thousands of files, and every
/// window (the notch, the launcher, the pet) froze while they were deleted.
#[tauri::command]
pub async fn component_remove(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || components::remove(&id)).await.map_err(|e| e.to_string())?
}

/// Bytes held by downloads stopped part way (Settings ▸ Components).
#[tauri::command]
pub async fn components_leftovers() -> u64 {
    tauri::async_runtime::spawn_blocking(components::leftovers).await.unwrap_or(0)
}

#[tauri::command]
pub async fn components_clear() -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(components::clear_leftovers).await.map_err(|e| e.to_string())?
}

/// What FoolMoon uses of this PC right now (Settings ▸ About).
#[tauri::command]
pub async fn resources() -> Option<res::Usage> {
    tauri::async_runtime::spawn_blocking(res::usage).await.ok()
}

/// Stops idle background engines (voice GPU worker, idle Whisper) without interrupting active use.
#[tauri::command]
pub async fn engines_unload_idle() -> u32 {
    tauri::async_runtime::spawn_blocking(res::unload_idle).await.unwrap_or(0)
}

/// Stops the model server, Whisper or the neural voice now ("model", "dictation", "voice").
#[tauri::command]
pub async fn engine_unload(kind: String) -> bool {
    tauri::async_runtime::spawn_blocking(move || res::unload(&kind)).await.unwrap_or(false)
}

/// The notch's system panel: processor, memory, graphics card and the loaded model.
#[tauri::command]
pub async fn sys_stats() -> stats::Stats {
    tauri::async_runtime::spawn_blocking(stats::read).await.unwrap_or_default()
}

/// Lets go of the model FoolMoon's engine holds, freeing the graphics card's memory; the next
/// question loads it again.
#[tauri::command]
pub async fn model_unload() {
    let _ = tauri::async_runtime::spawn_blocking(engine::stop).await;
}

//! The clipboard history.

use crate::*;
use super::launcher::{back_to_app, launcher_hide};
use tauri::AppHandle;

fn hist() -> Result<&'static clipboard::History, String> {
    clipboard::HIST.get().ok_or_else(|| "clipboard not ready".into())
}

#[tauri::command]
pub fn clip_list() -> Vec<clipboard::Clip> {
    // what was kept as text before code was told apart shows as code too
    let mut v = clipboard::HIST.get().map(|h| h.items.guard().clone()).unwrap_or_default();
    for c in v.iter_mut().filter(|c| c.kind == "text" && clipboard::is_code(&c.text)) {
        c.kind = "code".into();
    }
    v
}

#[tauri::command]
pub async fn clip_image(id: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || clipboard::image_url(&id)).await.ok().flatten()
}

fn clip_get(id: &str) -> Result<clipboard::Clip, String> {
    hist()?.items.guard().iter().find(|c| c.id == id).cloned().ok_or_else(|| "no-clip".into())
}

#[tauri::command]
pub fn clip_copy(id: String) -> Result<(), String> {
    let c = clip_get(&id)?;
    clipboard::set(&c).then_some(()).ok_or_else(|| "clipboard busy".into())
}

/// Reads the text in a clipboard image with Windows' OCR and puts it on the clipboard as text.
#[tauri::command]
pub async fn clip_ocr(id: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _com = com::Com::mta();
        let shot = clipboard::image_shot(&id).ok_or_else(|| "no-clip".to_string())?;
        let text = computer::ocr(&shot)?
            .iter()
            .map(|l| l.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "))
            .collect::<Vec<_>>()
            .join("\n");
        if !text.trim().is_empty() && !snippets::set_clipboard(&text) {
            return Err("clipboard busy".into());
        }
        Ok(text)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Puts the entry on the clipboard and pastes it into the app that was in front.
#[tauri::command]
pub async fn clip_paste(app: AppHandle, id: String) -> Result<(), String> {
    let c = clip_get(&id)?;
    launcher_hide(app);
    if !clipboard::set(&c) {
        return Err("clipboard busy".into());
    }
    back_to_app().await;
    // waits for held keys (Alt from Alt+1…9) to be let go: not on an async worker
    let _ = tauri::async_runtime::spawn_blocking(fg::send_paste).await;
    Ok(())
}

/// Saving the history seals all of it again, which takes a moment once it holds thousands of
/// entries: done off the main thread, so pinning or deleting one does not stall every window.
async fn off_main(f: impl FnOnce() -> Result<(), String> + Send + 'static) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn clip_delete(id: String) -> Result<(), String> {
    off_main(move || {
        let h = hist()?;
        h.items.guard().retain(|c| c.id != id);
        let _ = std::fs::remove_file(h.img(&id));
        h.save();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn clip_pin(id: String) -> Result<(), String> {
    off_main(move || {
        let h = hist()?;
        if let Some(c) = h.items.guard().iter_mut().find(|c| c.id == id) {
            c.pinned = !c.pinned;
        }
        h.save();
        Ok(())
    })
    .await
}

/// Stops keeping copies for a while (0 resumes); until when, in Unix ms.
#[tauri::command]
pub fn clip_pause(minutes: u32) -> u64 {
    clipboard::pause(minutes)
}

#[tauri::command]
pub fn clip_paused() -> u64 {
    clipboard::paused_until()
}

#[tauri::command]
pub async fn clip_clear() -> Result<(), String> {
    off_main(|| {
        let h = hist()?;
        let mut items = h.items.guard();
        for c in items.iter().filter(|c| !c.pinned) {
            let _ = std::fs::remove_file(h.img(&c.id));
        }
        items.retain(|c| c.pinned);
        drop(items);
        h.save();
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn clip_set(text: String) -> bool {
    snippets::set_clipboard(&text)
}

/// A copied picture written out as a file, for dragging it off the notch.
#[tauri::command]
pub async fn clip_file(id: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || crate::clipboard::image_file(&id)).await.ok().flatten()
}

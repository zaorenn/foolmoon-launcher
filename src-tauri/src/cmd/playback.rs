//! What is playing on the PC, its lyrics, and the background music player.

use crate::*;
use serde_json::Value;
use tauri::AppHandle;

/// The track playing now and its cover, for a notch that just opened.
#[tauri::command]
pub fn media_now() -> Value {
    media::snapshot()
}

/// Synced lyrics of the track playing now (looked up on LRCLIB once per song).
#[tauri::command]
pub async fn media_lyrics() -> Value {
    tauri::async_runtime::spawn_blocking(media::lyrics).await.unwrap_or(Value::Null)
}

/// Play/pause, next, previous or seek to `ms` on the player that is playing.
#[tauri::command]
pub async fn media_control(app: tauri::AppHandle, action: String, ms: Option<u64>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        // FoolMoon's own player is told directly, so a pause holds instead of being undone by
        // its keep-playing loop.
        let ours = media::now().is_some_and(|m| player::shows(&m.app, &m.title));
        let done = ours && if action == "seek" { player::seek(&app, ms.unwrap_or(0)) } else { player::control(&app, &action) };
        if done {
            media::poke_soon();
            return Ok(());
        }
        media::control(&action, ms)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Shows FoolMoon's own background player window.
#[tauri::command]
pub fn player_show(app: AppHandle) -> bool {
    player::show(&app)
}

/// Turns the video's subtitles on or off in FoolMoon's own player (lyrics when none were found).
#[tauri::command]
pub fn player_captions(app: AppHandle, on: bool) -> bool {
    player::captions(&app, on)
}

/// Opens FoolMoon's own player on YouTube's sign-in page.
#[tauri::command]
pub fn player_sign_in(app: AppHandle) -> Result<(), String> {
    player::sign_in(&app)
}

/// Closes FoolMoon's own background player: the music stops and its memory is given back.
#[tauri::command]
pub fn player_close(app: AppHandle) {
    player::stop(&app);
    media::poke_soon();
}

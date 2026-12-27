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

/// Opens FoolMoon's own player on YouTube's sign-in page. Async: it may build the window (see `lyricbox_show`).
#[tauri::command(async)]
pub fn player_sign_in(app: AppHandle) -> Result<(), String> {
    player::sign_in(&app)
}

/// Closes FoolMoon's own background player: the music stops and its memory is given back.
#[tauri::command]
pub fn player_close(app: AppHandle) {
    player::stop(&app);
    media::poke_soon();
}

/// Searches YouTube for live video/song suggestions shown inside Alt+Space.
#[tauri::command]
pub async fn youtube_search(query: String, limit: Option<usize>) -> Result<Vec<tools::YtVideo>, String> {
    let lim = limit.unwrap_or(6);
    tauri::async_runtime::spawn_blocking(move || tools::youtube_search_list(&query, lim))
        .await
        .map_err(|e| e.to_string())?
}

/// Returns a cached base64 JPEG data URL for a YouTube video's thumbnail.
#[tauri::command]
pub async fn youtube_thumb(id: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || tools::youtube_thumb_data(&id))
        .await
        .ok()
        .flatten()
}

/// Plays a chosen YouTube video immediately: either in FoolMoon's background Notch player
/// (with similar-song radio mix when `music` is true) or directly in MoonBrowser.
#[tauri::command]
pub async fn youtube_play_now(app: AppHandle, id: String, music: bool, bg: Option<bool>) -> Result<String, String> {
    if !tools::valid_yt_id(&id) {
        return Err("invalid-video-id".into());
    }
    let use_bg = bg.unwrap_or_else(|| music || settings::stored().music_player);
    let url = if music {
        format!("https://www.youtube.com/watch?v={id}&list=RD{id}")
    } else {
        format!("https://www.youtube.com/watch?v={id}")
    };
    if use_bg {
        let app2 = app.clone();
        let id2 = id.clone();
        tauri::async_runtime::spawn_blocking(move || player::start_id(&app2, &id2, music))
            .await
            .map_err(|e| e.to_string())??;
        media::poke_soon();
        Ok("player".into())
    } else {
        tauri::async_runtime::spawn_blocking(move || shell::open_web(&url))
            .await
            .map_err(|e| e.to_string())??;
        Ok("browser".into())
    }
}

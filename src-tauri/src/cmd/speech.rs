//! Voices, the wake word, talking to MoonAgent and dictation.

use crate::*;
use tauri::AppHandle;

#[tauri::command]
pub async fn tts_speak(app: AppHandle, text: String, lang: String, voice: Option<String>) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || tts::say(&app, &text, &lang, None, voice.as_deref(), false)).await.map_err(|e| e.to_string())?
}

/// Speaks a sample with a given engine and voice (the previews in Settings).
#[tauri::command]
pub async fn tts_test(app: AppHandle, text: String, lang: String, engine: String, voice: String) -> Result<u64, String> {
    tauri::async_runtime::spawn_blocking(move || tts::say(&app, &text, &lang, Some(&engine), Some(&voice), true)).await.map_err(|e| e.to_string())?
}

/// Starts making the next sentence while the current one plays.
#[tauri::command]
pub fn tts_prepare(app: AppHandle, text: String, lang: String) {
    tts::prepare(&app, &text, &lang);
}

/// Whether the wake word is listening, with what, and for which names.
#[tauri::command]
pub fn wake_status() -> wake::Status {
    wake::status()
}

/// The wake word on or off, from the notch or the pet. Returns whether it now listens.
#[tauri::command]
pub async fn wake_toggle() -> bool {
    tauri::async_runtime::spawn_blocking(wake::toggle).await.unwrap_or(false)
}

/// What can be said with no model, for Settings ▸ Voice commands.
#[tauri::command]
pub fn voice_catalog() -> serde_json::Value {
    intent::catalog()
}

/// What saying `text` does with no model, without doing it (Settings ▸ Voice commands).
#[tauri::command]
pub async fn voice_explain(text: String) -> serde_json::Value {
    // looking for an app or a game by its name reads the disk
    tauri::async_runtime::spawn_blocking(move || intent::explain(&text)).await.unwrap_or_default()
}

/// Conversation mode: listens for the next thing the user says, after an answer.
#[tauri::command]
pub fn talk_listen() {
    dictation::send(dictation::Ev::Follow);
}

/// The notch reads out a reply to something said: listen for the user cutting in. `talk`: the
/// reply is part of a conversation, so anything said cuts in, not just a "stop" or the name.
#[tauri::command]
pub fn barge_watch(on: bool, talk: Option<bool>) {
    barge::watch(on, talk.unwrap_or(false));
}

/// Ends conversation mode: stops listening for the next thing said.
#[tauri::command]
pub fn talk_stop() {
    dictation::send(dictation::Ev::Cancel);
}

/// Settings tests the wake word: what is heard comes back as "wake-heard" events.
#[tauri::command]
pub fn wake_test(on: bool) {
    wake::test(on);
}

/// Makes a short sentence with each engine (or the one given) without playing it, to show in
/// Settings whether it really works on this PC.
#[tauri::command]
pub async fn tts_check(engine: String, lang: String) -> tts::Check {
    let e = engine.clone();
    tauri::async_runtime::spawn_blocking(move || tts::check(&engine, &lang)).await.unwrap_or(tts::Check { engine: e, ok: false, ms: 0, took_ms: 0, error: "crashed".into() })
}

#[tauri::command]
pub async fn voices_list(engine: String) -> Result<Vec<voice::VoiceInfo>, String> {
    tauri::async_runtime::spawn_blocking(move || voice::voices(&engine)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn voice_clips() -> Vec<voice::Clip> {
    voice::clips()
}

#[tauri::command]
pub fn voice_clip_add(path: String, name: String) -> Result<voice::Clip, String> {
    voice::add_clip(&path, &name)
}

#[tauri::command]
pub fn voice_clip_remove(id: String) -> Result<(), String> {
    voice::remove_clip(&id)
}

/// Adds the Piper voices among dropped files; the ids they got.
#[tauri::command]
pub async fn voice_piper_add(paths: Vec<String>) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || voice::piper_add(&paths)).await.map_err(|e| e.to_string())?.map_err(piper_own::words)
}

#[tauri::command]
pub fn voice_piper_remove(id: String) -> Result<(), String> {
    voice::piper_remove(&id)
}

#[tauri::command]
pub async fn voice_hardware() -> voice::Hardware {
    tauri::async_runtime::spawn_blocking(voice::hardware).await.unwrap_or(voice::Hardware { gpu: String::new(), vram_mb: 0, ram_mb: 0, cores: 2, suggest: "piper" })
}

#[tauri::command]
pub fn tts_stop() {
    tts::stop();
}

#[tauri::command]
pub async fn tts_voices() -> Vec<tts::Voice> {
    tauri::async_runtime::spawn_blocking(tts::voices).await.unwrap_or_default()
}

/// What dictation can use on this PC (Settings ▸ Dictation shows it).
#[tauri::command]
pub async fn dictation_status() -> Option<dictation::Status> {
    tauri::async_runtime::spawn_blocking(dictation::status).await.ok()
}

/// Listens to a microphone for a few seconds and streams its level, for the picker in Settings.
#[tauri::command]
pub fn mic_test(app: AppHandle, id: String) -> Result<(), String> {
    dictation::test_mic(app, id)
}

/// What was dictated lately, newest first (Settings ▸ Dictation ▸ History).
#[tauri::command]
pub fn dictated() -> Vec<crate::dictpolish::Said> {
    crate::dictpolish::history()
}

/// Forgets one dictated text (by its time and text), or all of them when none is given.
#[tauri::command]
pub fn dictated_forget(at: Option<u64>, text: Option<String>) {
    crate::dictpolish::forget(at, text.as_deref());
}

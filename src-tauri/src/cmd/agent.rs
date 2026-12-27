//! MoonAgent: its tools and jobs, model servers, linked services and skills, other agents, chats
//! and messages, and what it keeps (memory, notes, to-dos).

use crate::*;
use serde_json::Value;
use std::sync::Arc;
use tauri::{AppHandle, Manager};

/// MoonAgent's permission groups and the tools in each, for Settings ▸ MoonAgent ▸ Permissions.
#[tauri::command]
pub fn agent_tool_groups() -> Vec<(&'static str, &'static [&'static str])> {
    perms::GROUPS.to_vec()
}

/// Downloads, installs and the update running now, for the list in Settings.
#[tauri::command]
pub fn jobs_list() -> Vec<jobs::Info> {
    jobs::list()
}

/// Cancels one running job by its id ("update", "model:x", "component:y").
#[tauri::command]
pub fn job_cancel(id: String) -> bool {
    jobs::cancel(Some(&id)) > 0
}

/// Moon Live's seeing, from the notch: on, every message to MoonAgent goes with the screen.
#[tauri::command]
pub fn live_set(on: bool) {
    live::set(on);
}

#[tauri::command]
pub fn live_get() -> bool {
    live::sees()
}

/// Moon Live from the launcher: MoonAgent sees the screen and listens for what is said.
#[tauri::command]
pub fn live_start(app: AppHandle) {
    live::start(&app);
}

/// The conversations window's microphone, clicked again while it listens: done speaking, send it
/// now instead of waiting for the pause.
#[tauri::command]
pub fn talk_send() {
    dictation::send(dictation::Ev::Stop { agent: true });
}

/// The notch's Undo: puts back what MoonAgent's last task changed.
#[tauri::command]
pub async fn moon_undo() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| undo::undo_last(false)).await.map_err(|e| e.to_string())?
}

/// Settings ▸ Connections: the MCP servers and their state.
#[tauri::command]
pub fn mcp_list() -> Vec<mcp::Info> {
    mcp::list()
}

#[tauri::command]
pub fn mcp_save(name: String, config: mcp::Config) -> Result<(), String> {
    mcp::save(&name, config)
}

#[tauri::command]
pub fn mcp_remove(name: String) -> Result<(), String> {
    mcp::remove(&name)
}

#[tauri::command]
pub fn mcp_toggle(name: String, on: bool) -> Result<(), String> {
    mcp::set_enabled(&name, on)
}

#[tauri::command]
pub fn skills_list() -> Vec<skills::Skill> {
    skills::list()
}

#[tauri::command]
pub async fn skills_import(path: String) -> Result<skills::Skill, String> {
    tauri::async_runtime::spawn_blocking(move || skills::import(&path)).await.map_err(|e| e.to_string())?
}

/// Opens the skills folder (made first, so there is something to open).
#[tauri::command]
pub fn skills_folder() -> Result<(), String> {
    let d = skills::dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    shell::open(&d.to_string_lossy(), "open")
}

/// MoonAgent's conversation so far, for the notch's chat view.
#[tauri::command]
pub fn moon_history() -> Vec<serde_json::Value> {
    moon::transcript()
}

/// MoonAgent first (the default Tab agent), then the ACP agents found on PATH.
/// Installs an agent that is not on this PC yet.
#[tauri::command]
pub async fn agent_install(id: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || acp::install(&id)).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn agents_list() -> Vec<acp::AgentInfo> {
    tauri::async_runtime::spawn_blocking(|| {
        // MoonAgent (local models) is always the default; without LM Studio or Ollama it says
        // how to get one instead of silently handing the question to an ACP agent.
        let moon = acp::AgentInfo { id: moon::ID.into(), name: "MoonAgent".into(), installed: true };
        // (ChatGPT needs no program of its own once its account is connected)
        let talks = crate::chatgpt::connected();
        std::iter::once(moon).chain(acp::available().into_iter().map(|a| acp::AgentInfo { installed: a.installed || talks && a.id == acp::CHAT, ..a })).collect()
    })
    .await
    .unwrap_or_default()
}

/// The agent the user picked in the launcher, the notch or Settings. The wake word, a request
/// spoken with the held key and the conversation mode go to it, like Tab in the launcher, so
/// choosing Hermes or OpenCode is not undone by speaking.
static CHOSEN: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

#[tauri::command]
pub fn agent_choose(id: String) {
    *CHOSEN.lock().unwrap_or_else(|e| e.into_inner()) = id.trim().to_string();
}

/// The chosen agent; MoonAgent until a window says otherwise.
pub fn chosen() -> String {
    let id = CHOSEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
    if id.is_empty() {
        moon::ID.to_string()
    } else {
        id
    }
}

/// A picture from the web for a card, as a data: URL: the windows load nothing from the web
/// themselves (cards.rs).
#[tauri::command]
pub async fn media_thumb(url: String, px: Option<u32>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || crate::cards::thumb(&url, px.unwrap_or(320))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn agent_prompt(acp: tauri::State<'_, Arc<acp::Acp>>, agent: String, text: String, files: Option<Vec<String>>) -> Result<String, String> {
    if agent == moon::ID {
        return tauri::async_runtime::spawn_blocking(move || moon::prompt(&text)).await.map_err(|e| e.to_string())?;
    }
    if agent == acp::CHAT && crate::chatgpt::connected() {
        let files = files.unwrap_or_default();
        return tauri::async_runtime::spawn_blocking(move || moon::outside::prompt_by(&agent, &text, |t| crate::chatgpt::ask(t, &files))).await.map_err(|e| e.to_string())?;
    }
    let acp = acp.inner().clone();
    let rt = tokio::runtime::Handle::current();
    tauri::async_runtime::spawn_blocking(move || moon::outside::prompt_by(&agent, &text, |t| rt.block_on(acp.prompt(&agent, t)))).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn agent_cancel(acp: tauri::State<'_, Arc<acp::Acp>>, agent: String) -> Result<(), String> {
    if agent == moon::ID {
        moon::cancel();
    } else {
        // (one of FoolMoon's own tools may be what it waits for)
        moon::cancel();
        acp.cancel(&agent).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn agent_permission(acp: tauri::State<'_, Arc<acp::Acp>>, agent: String, id: Value, option: Option<String>) -> Result<(), String> {
    if agent == moon::ID {
        moon::permission(&id, option);
    } else {
        acp.permission(&agent, id, option).await;
    }
    Ok(())
}

/// Local model servers and their models. `start` launches an installed one that is not running.
#[tauri::command]
pub async fn moon_detect(start: Option<bool>, kind: Option<String>) -> Vec<moon::Provider> {
    // Start was pressed: that server (or, unnamed, every installed one); otherwise only a look
    tauri::async_runtime::spawn_blocking(move || if start.unwrap_or(false) { moon::start(&kind.unwrap_or_default()) } else { moon::detect() }).await.unwrap_or_default()
}

#[derive(serde::Serialize)]
pub(crate) struct ServerView {
    #[serde(flatten)]
    server: servers::Server,
    has_key: bool,
    problem: String,
}

/// The model servers added by address, with whether a key is saved and what is wrong, if anything.
#[tauri::command]
pub async fn servers_list() -> Vec<ServerView> {
    tauri::async_runtime::spawn_blocking(|| servers::all().into_iter().map(|s| ServerView { has_key: servers::key(&s.id).is_some(), problem: servers::problem(&s.id), server: s }).collect()).await.unwrap_or_default()
}

#[tauri::command]
pub fn server_save(server: servers::Server, key: Option<String>) -> Result<servers::Server, String> {
    servers::save(server, key)
}

#[tauri::command]
pub fn server_remove(id: String) {
    servers::remove(&id);
}

/// Tries an address before it is saved: the key typed, or else the one saved for `id`.
#[tauri::command]
pub async fn server_probe(base: String, key: Option<String>, id: Option<String>) -> servers::Probe {
    tauri::async_runtime::spawn_blocking(move || {
        let key = key.filter(|k| !k.is_empty()).or_else(|| id.and_then(|i| servers::key(&i)));
        servers::probe(&base, key.as_deref())
    })
    .await
    .unwrap_or_default()
}

/// A sample reply with the current personality (Settings ▸ MoonAgent ▸ Try it).
#[tauri::command]
pub async fn moon_preview(text: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || moon::preview(&text)).await.map_err(|e| e.to_string())?
}

/// Forgets the conversation so the next question starts fresh.
#[tauri::command]
pub fn moon_reset() {
    moon::reset();
}

/// The user started speaking or typing to MoonAgent: its model gets ready meanwhile.
#[tauri::command]
pub fn moon_warm() {
    moon::warm();
    voice_warm();
}

/// The same for whoever else answers: a neural voice stopped while unused starts loading, so a spoken reply does not wait.
#[tauri::command]
pub fn voice_warm() {
    let engine = settings::stored().speech().0;
    if !voice::worker_running() {
        voice::warm(&engine);
    }
}

/// MoonAgent's conversations, newest first.
#[tauri::command]
pub fn chats_list() -> Vec<Value> {
    moon::chats()
}

/// The conversations in which it was said, each with the words around it.
#[tauri::command]
pub async fn chats_find(q: String) -> Vec<Value> {
    tauri::async_runtime::spawn_blocking(move || moon::find_chats(&q)).await.unwrap_or_default()
}

/// Files for MoonAgent, chosen by the user in the conversations window.
#[tauri::command]
pub async fn chat_pick(window: tauri::WebviewWindow) -> Vec<String> {
    let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    let title = crate::tools::t("Sohbete eklenecek dosyalar", "Files to add to the conversation");
    tauri::async_runtime::spawn_blocking(move || crate::dialog::pick_files(owner, &title)).await.unwrap_or_default()
}

/// Ctrl+V in the conversations window when no words were copied.
#[tauri::command]
pub async fn chat_paste() -> Vec<String> {
    crate::call::pasted("MoonAgent").await
}

/// Carries on an earlier conversation.
#[tauri::command]
pub fn chat_open(id: String) -> Result<(), String> {
    moon::open_chat(&id)
}

#[tauri::command]
pub fn chat_new() {
    moon::reset();
}

#[tauri::command]
pub fn chat_delete(id: String) {
    moon::delete_chat(&id);
}

#[tauri::command]
pub fn chat_pin(id: String, on: bool) {
    moon::pin_chat(&id, on);
}

#[tauri::command]
pub fn chat_rename(id: String, title: String) {
    moon::rename_chat(&id, &title);
}

/// Takes the last question back (and its answer): to ask it again, or to change it first.
#[tauri::command]
pub fn chat_take_back() -> Result<String, String> {
    moon::take_back()
}

/// Saves a conversation as a Markdown file where the user picks. Returns where, or None when the
/// picker was cancelled.
#[tauri::command]
pub async fn chat_export(app: AppHandle, id: String) -> Result<Option<String>, String> {
    let owner = app.get_webview_window("chat").and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize).unwrap_or(0);
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let (title, md) = moon::chat_markdown(&id);
        // a name Windows accepts: no \ / : * ? " < > |, and not too long
        let mut name: String = title.chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { ' ' } else { c }).collect::<String>().trim().chars().take(60).collect();
        if name.is_empty() {
            name = "FoolMoon".into();
        }
        let Some(path) = dialog::save_file(owner, if tr { "Sohbeti kaydet" } else { "Save the conversation" }, "Markdown", "md", &format!("{name}.md")) else {
            return Ok(None);
        };
        std::fs::write(&path, md).map_err(|e| e.to_string())?;
        Ok(Some(path.display().to_string()))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// A conversation's messages, to read it without opening it.
#[tauri::command]
pub fn chat_view(id: String) -> Vec<Value> {
    moon::transcript_of(&id)
}

/// Opens MoonAgent's conversations in a window of their own, big enough to read them. Async: a
/// window built inside a command that runs on the main thread deadlocks on Windows (the new
/// window waits for the main thread, which is busy running the command), freezing all of FoolMoon.
#[tauri::command]
pub async fn chat_window(app: AppHandle) -> Result<(), String> {
    open_chat_window(&app)
}

/// Sends a reply the user typed themselves in the notch's message card.
#[tauri::command]
pub async fn message_send(app: String, chat: String, text: String, conv: Option<String>) -> Result<String, String> {
    if let Some(c) = conv {
        return tauri::async_runtime::spawn_blocking(move || crate::call::reply(&c, &text)).await.map_err(|e| e.to_string())?;
    }
    tauri::async_runtime::spawn_blocking(move || messages::send(&app, &chat, &text, tools::tr())).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn messages_list() -> Vec<messages::Message> {
    messages::recent(None)
}

#[tauri::command]
pub fn memory_list() -> Vec<memory::Fact> {
    memory::list()
}

#[tauri::command]
pub fn memory_delete(text: String, said: Option<String>) {
    memory::delete(&text, said.as_deref().unwrap_or(""));
}

#[tauri::command]
pub fn memory_clear() {
    memory::clear();
}

/// MoonAgent gets to know the user again (Settings ▸ MoonAgent): it asks its questions in the notch.
#[tauri::command]
pub fn moon_intro() -> Result<(), String> {
    let mut s = settings::get();
    s.intro_done = false;
    settings::set(s);
    moon::intro().then_some(()).ok_or_else(|| "MoonAgent is busy".into())
}

#[tauri::command]
pub fn notes_list() -> Vec<notes::Note> {
    notes::notes()
}

#[tauri::command]
pub fn note_save(note: notes::Note) -> Option<notes::Note> {
    notes::save_note(note)
}

#[tauri::command]
pub fn note_delete(id: String) {
    notes::delete_note(&id)
}

#[tauri::command]
pub fn todos_list() -> Vec<notes::Todo> {
    notes::todos()
}

#[tauri::command]
pub fn todo_save(todo: notes::Todo) -> Option<notes::Todo> {
    notes::save_todo(todo)
}

#[tauri::command]
pub fn todo_delete(id: String) {
    notes::delete_todo(&id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_spoken_goes_to_the_picked_agent_and_moon_until_one_is() {
        assert_eq!(chosen(), moon::ID);
        agent_choose(" hermes ".into());
        assert_eq!(chosen(), "hermes");
        agent_choose(String::new());
        assert_eq!(chosen(), moon::ID);
    }
}

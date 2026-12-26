//! The conversation: chats, what was said, taking a message back, and the transcript.

use super::*;

pub(super) fn current_chat() -> String {
    let mut g = CHAT.guard();
    if g.is_empty() {
        *g = crate::chats::new_id();
    }
    g.clone()
}

/// Marks the conversation open now as the one a turn is asked in, until the mark is dropped.
pub(super) struct TurnChat;

impl TurnChat {
    pub(super) fn begin() -> TurnChat {
        *TURN_CHAT.guard() = Some(current_chat());
        TurnChat
    }
}

impl Drop for TurnChat {
    fn drop(&mut self) {
        *TURN_CHAT.guard() = None;
    }
}

pub(super) fn chats_changed() {
    emit("chats-changed", json!({}));
}

/// The conversations for the notch and the chat window, newest first.
pub fn chats() -> Vec<Value> {
    crate::chats::list(&current_chat())
}

/// Goes back to an earlier conversation: the next message carries on from it.
pub fn open_chat(id: &str) -> Result<(), String> {
    if BUSY.load(Ordering::SeqCst) {
        return Err(if crate::tools::tr() { "Moon hâlâ cevap veriyor; bitince sohbeti değiştirebilirsin.".into() } else { "Moon is still answering; switch once it is done.".into() });
    }
    let msgs = crate::chats::messages(id).ok_or_else(|| if crate::tools::tr() { "Bu sohbet artık yok.".to_string() } else { "That conversation is gone.".to_string() })?;
    *HISTORY.guard() = tail(msgs);
    *CHAT.guard() = id.to_string();
    crate::chats::set_current(id);
    chats_changed();
    Ok(())
}

pub fn delete_chat(id: &str) {
    crate::chats::remove(id);
    // a turn running in it saves nothing when it ends, so the conversation does not come back
    if let Some(t) = TURN_CHAT.guard().as_mut().filter(|t| *t == id) {
        t.clear();
    }
    if *CHAT.guard() == id {
        reset();
    } else {
        chats_changed();
    }
}

pub fn pin_chat(id: &str, on: bool) {
    crate::chats::pin(id, on);
    chats_changed();
}

pub fn rename_chat(id: &str, title: &str) {
    crate::chats::rename(id, title);
    chats_changed();
}

/// The conversation so far as the model sees it: only what was said, the last 16 messages of it.
/// The steps of earlier turns (tool calls and their results) are left out: a small model given
/// a day of them recounts them in every answer ("today we played…, opened…, then…") and has less
/// room for the task at hand. The current turn's own steps are all there.
pub(super) fn earlier(h: &[Value]) -> Vec<Value> {
    let said: Vec<Value> = h
        .iter()
        .filter(|m| match m["role"].as_str() {
            Some("user") => m["content"].is_string(),
            Some("assistant") => m["tool_calls"].is_null() && m["content"].as_str().is_some_and(|t| !t.trim().is_empty()),
            _ => false,
        })
        .cloned()
        .collect();
    let mut start = said.len().saturating_sub(16);
    while start < said.len() && said[start]["role"] != "user" {
        start += 1;
    }
    said[start..].to_vec()
}

/// What the model is given of a conversation: its last 40 messages, starting at a question.
pub(super) fn tail(mut msgs: Vec<Value>) -> Vec<Value> {
    let n = msgs.len();
    if n > 40 {
        msgs.drain(..n - 40);
    }
    while msgs.first().is_some_and(|m| m["role"] != "user") {
        msgs.remove(0);
    }
    msgs
}

/// Takes the last question and its answer back, to ask it again or change it first. Returns the
/// question as the user wrote it.
pub fn take_back() -> Result<String, String> {
    let tr = crate::tools::tr();
    if BUSY.load(Ordering::SeqCst) {
        return Err(if tr { "Moon hâlâ cevap veriyor.".into() } else { "Moon is still answering.".into() });
    }
    let text = crate::chats::drop_last_turn(&current_chat()).ok_or_else(|| if tr { "Geri alınacak bir soru yok.".to_string() } else { "There is no question to take back.".to_string() })?;
    {
        let mut h = HISTORY.guard();
        if let Some(at) = h.iter().rposition(crate::chats::is_question) {
            h.truncate(at);
        }
    }
    chats_changed();
    let text = text.trim();
    // the note FoolMoon puts before a question ("[...]\n") is not part of what was asked
    let asked = if text.starts_with('[') { text.split_once("]\n").map_or(text, |(_, t)| t) } else { text };
    Ok(asked.trim().to_string())
}

/// Conversation `id` (the current one when empty) as Markdown.
pub fn chat_markdown(id: &str) -> (String, String) {
    let id = if id.is_empty() { current_chat() } else { id.to_string() };
    let tr = crate::tools::tr();
    let name = crate::settings::get().agent_name;
    let moon = if name.trim().is_empty() { "Moon".to_string() } else { name.trim().to_string() };
    let md = crate::chats::markdown(&id, &transcript_of(&id), if tr { "Sen" } else { "You" }, &moon);
    let title = md.lines().next().unwrap_or("").trim_start_matches("# ").to_string();
    (title, md)
}

/// The current conversation as the user saw it, all of it (the model gets only its end).
pub fn transcript() -> Vec<Value> {
    let all = crate::chats::messages(&current_chat()).unwrap_or_else(|| HISTORY.guard().clone());
    said(&all)
}

/// The conversations something was said in: their ids, each with the words around it.
pub fn find_chats(q: &str) -> Vec<Value> {
    crate::chats::find(q, said)
}

/// Conversation `id` as the user saw it, without opening it.
pub fn transcript_of(id: &str) -> Vec<Value> {
    said(&crate::chats::messages(id).unwrap_or_default())
}

/// What the user said (without FoolMoon's note in brackets) and what MoonAgent answered, tool
/// calls left out.
pub(super) fn said(msgs: &[Value]) -> Vec<Value> {
    msgs.iter()
        .filter_map(|m| {
            let role = m["role"].as_str()?;
            let text = m["content"].as_str()?.trim();
            let text = match role {
                "user" if text.starts_with("(FoolMoon:") => return None,
                "user" if text.starts_with('[') => text.split_once("]\n").map_or(text, |(_, t)| t),
                "user" | "assistant" => text,
                _ => return None,
            };
            if text.trim().is_empty() {
                return None;
            }
            let mut said = json!({"role": role, "text": text.trim()});
            if let Some(b) = m.get("blocks").filter(|b| b.as_array().is_some_and(|a| !a.is_empty())) {
                said["blocks"] = b.clone();
            }
            if role == "assistant" {
                for k in ["by", "model"] {
                    if let Some(w) = m[k].as_str().filter(|w| !w.is_empty()) {
                        said[k] = json!(w);
                    }
                }
            }
            Some(said)
        })
        .collect()
}

pub fn cancelled() -> bool {
    CANCEL.load(Ordering::Relaxed)
}

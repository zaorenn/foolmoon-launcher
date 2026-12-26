//! MoonAgent's conversations, kept on this PC so they survive a restart and the user can go back
//! to an older one, start a new one or delete one, from the notch or the chat window.
//!
//! One long conversation about everything confuses a small model: yesterday's music request is
//! still in front of it when today's question comes. So a conversation left alone for half an
//! hour is put away and the next message starts a fresh one (the old one stays in the list).
//!
//! Screenshots are not kept (a placeholder stands in for them) and long tool results are cut, so
//! the file stays small. It is sealed for this Windows account (vault.rs).

use crate::Lock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

/// How many conversations are kept, and how large they may grow together; the oldest go first, those kept at the top never.
const KEEP: usize = 1000;
const ROOM: usize = 24 << 20;
/// A conversation untouched this long (ms) is put away before the next message.
pub const FRESH_AFTER: u64 = 30 * 60 * 1000;
/// Messages kept per conversation (tool calls and results count too).
const PER_CHAT: usize = 400;
/// Longest tool result kept on disk, in characters.
const TOOL_TEXT: usize = 4000;

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
struct Chat {
    id: String,
    title: String,
    /// Unix ms of the last message.
    updated: u64,
    /// Kept at the top, and never cleared away by itself.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pinned: bool,
    messages: Vec<Value>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Store {
    current: String,
    chats: Vec<Chat>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn file() -> PathBuf {
    crate::store::dir().join("chats.json")
}

fn with<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut g = STORE.guard();
    let st = g.get_or_insert_with(|| if cfg!(test) { Store::default() } else { crate::store::parse(&file(), crate::vault::read(&file())).unwrap_or_default() });
    f(st)
}

/// Lets the oldest go that are not kept at the top, until `most` are left.
fn thin(st: &mut Store, most: usize) {
    let mut over = st.chats.len().saturating_sub(most);
    let now = st.current.clone();
    for i in (0..st.chats.len()).rev() {
        if over == 0 {
            break;
        }
        if !st.chats[i].pinned && st.chats[i].id != now {
            st.chats.remove(i);
            over -= 1;
        }
    }
}

fn save(st: &mut Store) {
    if cfg!(test) {
        return;
    }
    let Ok(mut b) = serde_json::to_vec(st) else { return };
    if b.len() > ROOM {
        let n = st.chats.len();
        thin(st, n - n / 10);
        match serde_json::to_vec(st) {
            Ok(x) => b = x,
            Err(_) => return,
        }
    }
    let _ = crate::vault::write(&file(), &b);
}

/// Writes the chats again, sealed or plain as the setting now says.
pub fn resave() {
    if file().exists() {
        with(save);
    }
}

pub fn new_id() -> String {
    // two started in the same millisecond (a conversation deleted and a new one begun) still differ
    static LAST: Mutex<u64> = Mutex::new(0);
    let mut last = LAST.guard();
    *last = now_ms().max(*last + 1);
    format!("c{}", *last)
}

/// A message as it is kept: no screenshots, long tool results cut.
fn keepable(m: &Value) -> Value {
    let mut m = m.clone();
    if let Some(parts) = m["content"].as_array_mut() {
        for p in parts.iter_mut() {
            if p["type"] == "image_url" {
                *p = json!({"type": "text", "text": "[screenshot]"});
            }
        }
    }
    if m["role"] == "tool" {
        if let Some(t) = m["content"].as_str().filter(|t| t.chars().count() > TOOL_TEXT) {
            m["content"] = json!(format!("{}…", t.chars().take(TOOL_TEXT).collect::<String>()));
        }
    }
    m
}

/// A message's text: the string itself, or the text parts of a message that also carries a
/// screenshot ([{type:"text",...},{type:"image_url",...}]).
fn text_of(content: &Value) -> Option<String> {
    if let Some(s) = content.as_str() {
        return Some(s.to_string());
    }
    let parts: Vec<&str> = content.as_array()?.iter().filter(|p| p["type"] == "text").filter_map(|p| p["text"].as_str()).collect();
    (!parts.is_empty()).then(|| parts.join("\n"))
}

/// The first thing the user asked, as the conversation's name.
fn title_of(messages: &[Value]) -> String {
    // FoolMoon's own instructions to the model, such as the one that starts the introduction,
    // are not what the user said
    let first = messages.iter().filter(|m| m["role"] == "user").filter_map(|m| text_of(&m["content"])).find(|t| !t.starts_with("(FoolMoon:")).unwrap_or_default();
    let line = first.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let mut t: String = line.chars().take(60).collect();
    if line.chars().count() > 60 {
        t = format!("{}…", t.trim_end());
    }
    t
}

/// The conversation to carry on at start-up: the last one, when it is recent. Returns its id and
/// messages; an empty list with a new id otherwise.
pub fn resume() -> (String, Vec<Value>) {
    with(|st| {
        let recent = st.chats.iter().find(|c| c.id == st.current && now_ms().saturating_sub(c.updated) < FRESH_AFTER);
        match recent {
            Some(c) => (c.id.clone(), c.messages.clone()),
            None => (new_id(), Vec::new()),
        }
    })
}

/// Adds a turn's messages to conversation `id` (made when it has none yet), and marks it as the
/// current one if `current`.
pub fn append(id: &str, turn: &[Value], current: bool) {
    with(|st| {
        if current {
            st.current = id.to_string();
        }
        let at = match st.chats.iter().position(|c| c.id == id) {
            Some(i) => i,
            None => {
                st.chats.push(Chat { id: id.to_string(), ..Default::default() });
                st.chats.len() - 1
            }
        };
        let c = &mut st.chats[at];
        c.messages.extend(turn.iter().map(keepable));
        let n = c.messages.len();
        if n > PER_CHAT {
            c.messages.drain(..n - PER_CHAT);
            while c.messages.first().is_some_and(|m| m["role"] != "user") {
                c.messages.remove(0);
            }
        }
        if c.title.is_empty() {
            c.title = title_of(&c.messages);
        }
        c.updated = now_ms();
        st.chats.sort_by_key(|c| std::cmp::Reverse(c.updated));
        thin(st, KEEP);
        save(st);
    })
}

/// Something the user asked, not one of FoolMoon's own notes to the model.
pub fn is_question(m: &Value) -> bool {
    m["role"] == "user" && !text_of(&m["content"]).is_some_and(|t| t.starts_with("(FoolMoon:"))
}

/// Takes the last question and everything after it off conversation `id`, so it can be asked
/// again, or changed first. Returns the question as it was stored.
pub fn drop_last_turn(id: &str) -> Option<String> {
    with(|st| {
        let c = st.chats.iter_mut().find(|c| c.id == id)?;
        let at = c.messages.iter().rposition(is_question)?;
        let text = text_of(&c.messages[at]["content"])?;
        c.messages.truncate(at);
        c.updated = now_ms();
        save(st);
        Some(text)
    })
}

/// Marks `id` as the current conversation without changing it.
pub fn set_current(id: &str) {
    with(|st| {
        st.current = id.to_string();
        save(st);
    })
}

pub fn messages(id: &str) -> Option<Vec<Value>> {
    with(|st| st.chats.iter().find(|c| c.id == id).map(|c| c.messages.clone()))
}

/// When conversation `id` last had a message (Unix ms), if it has any.
pub fn updated(id: &str) -> Option<u64> {
    with(|st| st.chats.iter().find(|c| c.id == id).map(|c| c.updated))
}

pub fn remove(id: &str) {
    with(|st| {
        st.chats.retain(|c| c.id != id);
        save(st);
    })
}

/// Keeps a conversation at the top, or no longer.
pub fn pin(id: &str, on: bool) {
    with(|st| {
        if let Some(c) = st.chats.iter_mut().find(|c| c.id == id) {
            c.pinned = on;
            save(st);
        }
    })
}

pub fn rename(id: &str, title: &str) {
    with(|st| {
        if let Some(c) = st.chats.iter_mut().find(|c| c.id == id) {
            c.title = title.trim().chars().take(80).collect();
            save(st);
        }
    })
}

/// Conversation `id` as a Markdown page: its name, then each question and answer under who said it.
pub fn markdown(id: &str, said: &[Value], me: &str, moon: &str) -> String {
    let title = with(|st| st.chats.iter().find(|c| c.id == id).map(|c| if c.title.is_empty() { title_of(&c.messages) } else { c.title.clone() })).unwrap_or_default();
    let mut out = format!("# {}\n", if title.is_empty() { moon } else { title.as_str() });
    for m in said {
        let who = if m["role"] == "user" { me } else { moon };
        out.push_str(&format!("\n### {who}\n\n{}\n", m["text"].as_str().unwrap_or("").trim()));
    }
    out
}

/// Who gave the last answer: another agent's id, or "moon".
fn last_by(messages: &[Value]) -> &str {
    messages.iter().rev().find(|m| m["role"] == "assistant" && m["content"].is_string()).and_then(|m| m["by"].as_str()).unwrap_or("moon")
}

/// Every conversation in which all the words of `q` were said in one message, newest first, with the words around the first of them.
/// `said` gives what the user saw of a conversation.
pub fn find(q: &str, said: impl Fn(&[Value]) -> Vec<Value>) -> Vec<Value> {
    let q = crate::text::fold(q);
    let words: Vec<&str> = q.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }
    with(|st| {
        st.chats
            .iter()
            .filter_map(|c| {
                let hit = said(&c.messages).into_iter().rev().find_map(|m| around(m["text"].as_str()?, &words))?;
                Some(json!({"id": c.id, "text": hit}))
            })
            .collect()
    })
}

/// About ninety characters of `text` with the first of `words` in them; None when one is missing.
fn around(text: &str, words: &[&str]) -> Option<String> {
    let f = crate::text::fold(text);
    if !words.iter().all(|w| f.contains(w)) {
        return None;
    }
    // (folding may change how many letters there are, so the place is a share of the length, looked for again nearby)
    let at = f[..f.find(words[0])?].chars().count();
    let all: Vec<char> = text.chars().map(|c| if c.is_whitespace() { ' ' } else { c }).collect();
    let mut from = at.min(all.len()).saturating_sub(24);
    while from > 0 && from < all.len() && all[from - 1] != ' ' {
        from -= 1;
    }
    let cut: String = all.iter().skip(from).take(90).collect();
    Some(format!("{}{}{}", if from > 0 { "…" } else { "" }, cut.trim(), if from + 90 < all.len() { "…" } else { "" }))
}

/// The conversations for the list, those kept at the top before the others, newest first: name, when, how many questions and the last
/// answer's first words.
pub fn list(current: &str) -> Vec<Value> {
    with(|st| {
        let (top, rest): (Vec<&Chat>, Vec<&Chat>) = st.chats.iter().partition(|c| c.pinned);
        top.into_iter()
            .chain(rest)
            .map(|c| {
                let asked = c.messages.iter().filter(|m| m["role"] == "user" && !m["content"].as_str().is_some_and(|t| t.starts_with("(FoolMoon:"))).count();
                // a title made from the introduction's instruction before that was left out
                let title = if c.title.is_empty() || c.title.starts_with("(FoolMoon:") { title_of(&c.messages) } else { c.title.clone() };
                let last = c.messages.iter().rev().find(|m| m["role"] == "assistant" && m["content"].as_str().is_some_and(|t| !t.trim().is_empty())).and_then(|m| m["content"].as_str()).unwrap_or("");
                json!({"id": c.id, "title": title, "updated": c.updated, "asked": asked, "last": last.chars().take(90).collect::<String>(), "current": c.id == current, "pinned": c.pinned, "by": last_by(&c.messages)})
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_at_the_top_is_never_cleared_away() {
        let mut st = Store { current: "3".into(), chats: (0..5).map(|i| Chat { id: i.to_string(), pinned: i == 4, ..Default::default() }).collect() };
        thin(&mut st, 3);
        assert_eq!(st.chats.iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["0", "3", "4"]);
        thin(&mut st, 0);
        assert_eq!(st.chats.len(), 2);
    }

    #[test]
    fn a_conversation_is_found_by_what_was_said_in_it() {
        assert_eq!(around("Yarın İzmir'de hava güneşli olacak", &["izmir", "hava"]).as_deref(), Some("Yarın İzmir'de hava güneşli olacak"));
        assert!(around("Yarın İzmir'de", &["izmir", "kar"]).is_none());
        let long = format!("{}anahtar {}", "kelime ".repeat(40), "son ".repeat(60));
        let got = around(&long, &["anahtar"]).unwrap();
        assert!(got.starts_with('…') && got.ends_with('…') && got.contains("anahtar") && got.chars().count() < 95, "{got}");
        assert_eq!(last_by(&[json!({"role":"assistant","content":"a","by":"hermes"}), json!({"role":"assistant","content":"b"})]), "moon");
        assert_eq!(last_by(&[json!({"role":"assistant","content":"b"}), json!({"role":"assistant","content":"a","by":"chatgpt"})]), "chatgpt");
    }

    #[test]
    fn conversations_begun_at_once_get_their_own_ids() {
        let ids: std::collections::HashSet<String> = (0..50).map(|_| new_id()).collect();
        assert_eq!(ids.len(), 50);
    }

    #[test]
    fn writes_a_conversation_as_markdown() {
        let said = vec![json!({"role": "user", "text": "Selam"}), json!({"role": "assistant", "text": "Merhaba!\n\n- bir\n- iki"})];
        let md = markdown("yok", &said, "Sen", "Moon");
        assert_eq!(md, "# Moon\n\n### Sen\n\nSelam\n\n### Moon\n\nMerhaba!\n\n- bir\n- iki\n");
    }

    #[test]
    fn names_a_chat_that_began_with_a_screenshot() {
        let m = vec![json!({"role": "user", "content": [{"type": "image_url", "image_url": {"url": "data:"}}, {"type": "text", "text": "Bu hata ne?"}]})];
        assert_eq!(title_of(&m), "Bu hata ne?");
    }

    #[test]
    fn keeps_no_screenshots_and_short_tool_results() {
        let m = json!({"role": "user", "content": [{"type": "text", "text": "bak"}, {"type": "image_url", "image_url": {"url": "data:image/jpeg;base64,AAAA"}}]});
        assert_eq!(keepable(&m)["content"][1]["text"], "[screenshot]");
        let t = json!({"role": "tool", "tool_call_id": "a", "content": "x".repeat(9000)});
        assert_eq!(keepable(&t)["content"].as_str().unwrap().chars().count(), TOOL_TEXT + 1);
    }

    #[test]
    fn names_a_conversation_after_its_first_question() {
        let msgs = [json!({"role": "user", "content": "\n  Yarın hava nasıl olacak?\nikinci satır"}), json!({"role": "assistant", "content": "Güneşli."})];
        assert_eq!(title_of(&msgs), "Yarın hava nasıl olacak?");
        let long = [json!({"role": "user", "content": "a ".repeat(50)})];
        assert!(title_of(&long).ends_with('…'));
        let intro = vec![json!({"role":"user","content":"(FoolMoon: this is your first conversation with the user.)"}), json!({"role":"assistant","content":"Hello!"})];
        assert_eq!(title_of(&intro), "", "the introduction's instruction is not a title");
        let answered = [intro, vec![json!({"role":"user","content":"Call me Sam"})]].concat();
        assert_eq!(title_of(&answered), "Call me Sam");
    }
}

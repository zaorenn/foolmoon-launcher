//! Notes and to-dos, shared by the launcher's Notes view and MoonAgent.
//!
//! Both live in one small JSON file, %APPDATA%\app.foolmoon\notes.json, sealed for this Windows
//! account (vault.rs). Every change is written straight away and announced with a `notes-changed`
//! event so an open Notes view refreshes when the agent adds something by voice. The older notes.md
//! (one note per line) is imported once.

use crate::Lock;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Note {
    #[serde(default)]
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub updated: u64,
}

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
pub struct Todo {
    #[serde(default)]
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub done: bool,
    /// Optional due time, unix milliseconds.
    #[serde(default)]
    pub due: Option<u64>,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub done_at: Option<u64>,
}

#[derive(Serialize, Deserialize, Default)]
struct Data {
    #[serde(default)]
    notes: Vec<Note>,
    #[serde(default)]
    todos: Vec<Todo>,
}

static DATA: Mutex<Option<Data>> = Mutex::new(None);
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);
static SEQ: AtomicU64 = AtomicU64::new(0);

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn new_id() -> String {
    format!("{:x}{:x}", now(), SEQ.fetch_add(1, Ordering::Relaxed) & 0xfff)
}

fn dir() -> PathBuf {
    if let Some(d) = DIR.guard().clone() {
        return d;
    }
    crate::store::dir()
}

/// Points the store somewhere else (tests).
#[cfg(test)]
fn use_dir(d: PathBuf) {
    *DIR.guard() = Some(d);
    *DATA.guard() = None;
}

fn load() -> Data {
    let d = dir();
    let f = d.join("notes.json");
    if let Some(data) = crate::store::parse::<Data>(&f, crate::vault::read(&f)) {
        return data;
    }
    // First run after notes.md: "- 5 Dec 14:02 — text" per line.
    let mut data = Data::default();
    if let Ok(md) = std::fs::read_to_string(d.join("notes.md")) {
        // Older than anything written from now on, in their original order.
        let t = now().saturating_sub(86_400_000);
        for (i, line) in md.lines().enumerate() {
            let l = line.trim().trim_start_matches("- ");
            let text = l.split_once(" — ").map(|(_, x)| x).unwrap_or(l).trim();
            if !text.is_empty() {
                data.notes.push(Note { id: new_id(), text: text.into(), pinned: false, created: t + i as u64, updated: t + i as u64 });
            }
        }
    }
    data
}

fn with<R>(write: bool, f: impl FnOnce(&mut Data) -> R) -> R {
    let mut g = DATA.guard();
    let data = g.get_or_insert_with(load);
    let r = f(data);
    if write {
        let _ = crate::vault::write(&dir().join("notes.json"), &serde_json::to_vec_pretty(&*data).unwrap_or_default());
        drop(g);
        crate::moon::emit("notes-changed", serde_json::Value::Null);
    }
    r
}

/// Writes the notes and to-dos again, sealed or plain as the setting now says.
pub fn resave() {
    if dir().join("notes.json").exists() {
        with(true, |_| ());
    }
}

pub fn notes() -> Vec<Note> {
    let mut v = with(false, |d| d.notes.clone());
    v.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.updated.cmp(&a.updated)));
    v
}

/// Saves a note; a new one gets an id. Emptying a note deletes it; a new note may start empty, to be written in.
pub fn save_note(mut n: Note) -> Option<Note> {
    if n.text.trim().is_empty() && !n.id.is_empty() {
        delete_note(&n.id);
        return None;
    }
    let t = now();
    n.updated = t;
    with(true, |d| {
        if let Some(old) = d.notes.iter_mut().find(|x| !n.id.is_empty() && x.id == n.id) {
            n.created = old.created;
            *old = n.clone();
        } else {
            n.id = new_id();
            n.created = t;
            d.notes.push(n.clone());
        }
    });
    Some(n)
}

pub fn delete_note(id: &str) {
    with(true, |d| d.notes.retain(|x| x.id != id));
}

pub fn add_note(text: &str) -> Option<Note> {
    if text.trim().is_empty() {
        return None;
    }
    let n = save_note(Note { text: text.trim().into(), ..Default::default() });
    if n.is_some() {
        crate::day::noted();
    }
    n
}

pub fn todos() -> Vec<Todo> {
    let mut v = with(false, |d| d.todos.clone());
    // Open items first (soonest due, then newest), finished ones after, latest finished first.
    v.sort_by(|a, b| {
        a.done.cmp(&b.done).then_with(|| {
            if a.done {
                b.done_at.cmp(&a.done_at)
            } else {
                a.due.unwrap_or(u64::MAX).cmp(&b.due.unwrap_or(u64::MAX)).then(b.created.cmp(&a.created))
            }
        })
    });
    v
}

pub fn save_todo(mut t: Todo) -> Option<Todo> {
    if t.text.trim().is_empty() {
        delete_todo(&t.id);
        return None;
    }
    t.done_at = if t.done { t.done_at.or(Some(now())) } else { None };
    with(true, |d| {
        if let Some(old) = d.todos.iter_mut().find(|x| !t.id.is_empty() && x.id == t.id) {
            t.created = old.created;
            *old = t.clone();
        } else {
            t.id = new_id();
            t.created = now();
            d.todos.push(t.clone());
        }
    });
    Some(t)
}

pub fn delete_todo(id: &str) {
    with(true, |d| d.todos.retain(|x| x.id != id));
}

pub fn add_todo(text: &str, due: Option<u64>) -> Option<Todo> {
    save_todo(Todo { text: text.trim().into(), due, ..Default::default() })
}

fn norm(s: &str) -> String {
    crate::text::fold(s)
}

fn same_stem(a: &str, b: &str) -> bool {
    let common = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    common >= 4 || (common >= 3 && common == a.chars().count().min(b.chars().count()))
}

/// Ticks off the open to-do that best matches what the user said ("the milk one").
pub fn complete(query: &str) -> Option<Todo> {
    let q = norm(query.trim());
    if q.is_empty() {
        return None;
    }
    let open: Vec<Todo> = todos().into_iter().filter(|t| !t.done).collect();
    let hit = open
        .iter()
        .find(|t| t.id == query.trim())
        .or_else(|| open.iter().find(|t| norm(&t.text) == q))
        .or_else(|| open.iter().find(|t| norm(&t.text).contains(&q)))
        .or_else(|| {
            // Most shared word stems wins, so Turkish suffixes still match ("dentisti" ~ "dentist").
            let words: Vec<&str> = q.split_whitespace().filter(|w| w.chars().count() > 2).collect();
            open.iter()
                .map(|t| {
                    let text = norm(&t.text);
                    (words.iter().filter(|w| text.split_whitespace().any(|x| same_stem(w, x))).count(), t)
                })
                .filter(|(n, _)| *n > 0)
                .max_by_key(|(n, _)| *n)
                .map(|(_, t)| t)
        })?
        .clone();
    save_todo(Todo { done: true, ..hit })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_and_todos_round_trip() {
        let _l = crate::undo::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let d = std::env::temp_dir().join(format!("fm-notes-{}", now()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("notes.md"), "- 1 Dec 10:00 — old note\n").unwrap();
        use_dir(d.clone());

        assert_eq!(notes()[0].text, "old note");
        let n = add_note("buy a new charger").unwrap();
        assert_eq!(notes()[0].id, n.id);
        assert!(save_note(Note { text: "  ".into(), ..n.clone() }).is_none());
        assert_eq!(notes().len(), 1);

        add_todo("call the dentist", None).unwrap();
        add_todo("pick up the milk", Some(now() + 3_600_000)).unwrap();
        assert_eq!(todos()[0].text, "pick up the milk", "due items come first");
        let done = complete("milk").unwrap();
        assert!(done.done && done.done_at.is_some());
        assert_eq!(todos().iter().filter(|t| !t.done).count(), 1);
        assert_eq!(complete("dentisti ara").map(|t| t.text), Some("call the dentist".into()));
        assert!(complete("nothing like this").is_none());

        // Written to disk and read back.
        *DATA.guard() = None;
        assert_eq!(todos().len(), 2);
        assert_eq!(notes().len(), 1);
        let _ = std::fs::remove_dir_all(d);
    }
}

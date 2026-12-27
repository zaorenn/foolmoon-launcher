//! What MoonAgent remembers from one conversation to the next: short facts the user told it ("my
//! sister is called Elif", "I like my coffee without sugar") and lessons it learned on this PC
//! when something failed and the user explained how to do it ("the report is D:\Work\report.docx",
//! "start that game through Steam"). They live in %APPDATA%\app.foolmoon\memory.json, sealed for
//! this Windows account (vault.rs), are listed and can be removed in Settings ▸ MoonAgent, and go
//! to the model with every request.

use crate::text::Fold;
use crate::Lock;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

/// Enough for a person's important details without crowding a small model's context.
const MAX_FACTS: usize = 60;
const MAX_LESSONS: usize = 40;
/// The kind of a lesson; facts about the user have no kind.
pub const LESSON: &str = "lesson";
const MAX_LEN: usize = 300;
/// The kind of something said and what was meant by it (meant.rs).
pub const MEANT: &str = "meant";
const MAX_MEANT: usize = 200;
/// A name that failed and the one that worked, and the tool that did what a sentence asked (fixes.rs).
pub const FIX: &str = "fix";
pub const WAY: &str = "way";
const MAX_FIXES: usize = 120;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Fact {
    pub text: String,
    /// When it was saved, ms since the epoch.
    pub at: u64,
    /// "" for a fact about the user, LESSON for how to do something on this PC.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// Of what was understood wrongly: the words the user said; `text` is what they meant.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub said: String,
    /// Of a name that failed: what kind of thing it names. Of a sentence: the tool that did it; `text` is that tool in words.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub of: String,
}

static FACTS: Mutex<Option<Vec<Fact>>> = Mutex::new(None);
/// Tests that change what MoonAgent's instructions include (the facts and lessons here, the music
/// played most) and tests that compare those instructions take turns.
#[cfg(test)]
pub(crate) static PROMPT_LOCK: Mutex<()> = Mutex::new(());
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

fn file() -> PathBuf {
    let d = DIR.guard().clone().unwrap_or_else(crate::store::dir);
    d.join("memory.json")
}

fn with<R>(write: bool, f: impl FnOnce(&mut Vec<Fact>) -> R) -> R {
    let mut g = FACTS.guard();
    let facts = g.get_or_insert_with(|| crate::store::parse(&file(), crate::vault::read(&file())).unwrap_or_default());
    let r = f(facts);
    if write {
        let _ = crate::vault::write(&file(), &serde_json::to_vec_pretty(&*facts).unwrap_or_default());
        drop(g);
        crate::moon::emit("memory-changed", serde_json::Value::Null);
    }
    r
}

fn norm(s: &str) -> String {
    s.trim().trim_end_matches(['.', '!', '。']).fold()
}

/// Writes the memory again, sealed or plain as the setting now says.
pub fn resave() {
    if file().exists() {
        with(true, |_| ());
    }
}

pub fn list() -> Vec<Fact> {
    with(false, |f| f.clone())
}

/// Saves a fact. A fact that says the same thing as one already kept replaces it, so "my sister is
/// Elif" told twice is kept once, with the newer wording.
pub fn add(text: &str) -> Result<(), String> {
    add_as(text, "")
}

/// Saves a lesson learned on this PC, the same way.
pub fn learn(text: &str) -> Result<(), String> {
    add_as(text, LESSON)
}

/// Keeps what the user meant by `said`; what was kept for the same words before goes.
pub fn learn_meant(said: &str, text: &str) {
    let (said, text) = (stored_form(said), stored_form(text));
    if said.is_empty() || text.is_empty() {
        return;
    }
    with(true, |facts| {
        facts.retain(|f| f.kind != MEANT || norm(&f.said) != norm(&said));
        facts.push(Fact { text, at: crate::notes::now(), kind: MEANT.into(), said, of: String::new() });
        let mut over = facts.iter().filter(|f| f.kind == MEANT).count().saturating_sub(MAX_MEANT);
        facts.retain(|f| {
            let drop = over > 0 && f.kind == MEANT;
            over -= drop as usize;
            !drop
        });
    });
}

fn learn_pair(kind: &str, of: &str, said: &str, text: &str) {
    let (said, text) = (stored_form(said), stored_form(text));
    if said.is_empty() || text.is_empty() {
        return;
    }
    with(true, |facts| {
        // a way is one for a sentence; a name may be that of an app and of a place
        facts.retain(|f| f.kind != kind || norm(&f.said) != norm(&said) || (kind == FIX && f.of != of));
        facts.push(Fact { text, at: crate::notes::now(), kind: kind.into(), said, of: of.into() });
        let mut over = facts.iter().filter(|f| f.kind == kind).count().saturating_sub(MAX_FIXES);
        facts.retain(|f| {
            let drop = over > 0 && f.kind == kind;
            over -= drop as usize;
            !drop
        });
    });
}

/// `wrong` failed as the name of an `of` ("app", "place"…) and `right` worked.
pub fn learn_fix(of: &str, wrong: &str, right: &str) {
    learn_pair(FIX, of, wrong, right);
}

/// What worked in place of `name`.
pub fn fixed(of: &str, name: &str) -> Option<String> {
    let n = norm(name);
    with(false, |facts| facts.iter().rev().find(|f| f.kind == FIX && f.of == of && norm(&f.said) == n && norm(&f.text) != n).map(|f| f.text.clone()))
}

/// `tool` did what was said in these words; `title` is that tool in words, for the list in Settings.
pub fn learn_way(said: &str, tool: &str, title: &str) {
    learn_pair(WAY, tool, said, title);
}

/// Every sentence with the tool that did it, the newest first.
pub fn ways() -> Vec<(String, String)> {
    with(false, |facts| facts.iter().rev().filter(|f| f.kind == WAY).map(|f| (f.said.clone(), f.of.clone())).collect())
}

/// The user says that what was done for these words was wrong.
pub fn drop_way(said: &str) {
    let n = norm(&stored_form(said));
    if with(false, |facts| facts.iter().any(|f| f.kind == WAY && norm(&f.said) == n)) {
        with(true, |facts| facts.retain(|f| f.kind != WAY || norm(&f.said) != n));
    }
}

/// Every sentence that was understood wrongly, with what was meant, the newest first.
pub fn meant() -> Vec<(String, String)> {
    with(false, |facts| facts.iter().rev().filter(|f| f.kind == MEANT).map(|f| (f.said.clone(), f.text.clone())).collect())
}

/// Tests: a memory of its own until dropped.
#[cfg(test)]
pub(crate) fn try_out(name: &str) -> impl Drop {
    struct Back(Option<PathBuf>, Option<Vec<Fact>>);
    impl Drop for Back {
        fn drop(&mut self) {
            *DIR.guard() = self.0.take();
            *FACTS.guard() = self.1.take();
        }
    }
    let d = std::env::temp_dir().join(format!("fm-memory-{name}-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&d);
    let _ = std::fs::remove_file(d.join("memory.json"));
    Back(DIR.guard().replace(d), FACTS.guard().replace(Vec::new()))
}

/// A fact as it is kept: one line, spaces tidied, cut to the length limit.
pub fn stored_form(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(MAX_LEN).collect()
}

fn add_as(text: &str, kind: &str) -> Result<(), String> {
    let text = stored_form(text);
    if text.is_empty() {
        return Err("empty".into());
    }
    let key = norm(&text);
    with(true, |facts| {
        facts.retain(|f| {
            let k = norm(&f.text);
            // said again, or said again with more after it; one that only has the same words inside stays
            f.kind != kind || !key.strip_prefix(k.as_str()).is_some_and(|more| more.is_empty() || more.starts_with(' '))
        });
        facts.push(Fact { text, at: crate::notes::now(), kind: kind.to_string(), said: String::new(), of: String::new() });
        // the oldest of this kind go first
        let max = if kind == LESSON { MAX_LESSONS } else { MAX_FACTS };
        let mut over = facts.iter().filter(|f| f.kind == kind).count().saturating_sub(max);
        facts.retain(|f| {
            let drop = over > 0 && f.kind == kind;
            over -= drop as usize;
            !drop
        });
    });
    Ok(())
}

/// Forgets every fact that contains all the given words; "all" (or "hepsi") forgets everything.
/// Returns the forgotten facts, so the task can be undone.
pub fn forget(query: &str) -> Vec<Fact> {
    let q = query.trim().fold();
    if q.is_empty() {
        return Vec::new();
    }
    let everything = matches!(q.as_str(), "all" | "everything" | "hepsi" | "hepsini" | "her şey" | "her şeyi");
    let words: Vec<&str> = q.split_whitespace().collect();
    with(true, |facts| {
        let mut gone = Vec::new();
        facts.retain(|f| {
            let t = format!("{} {}", f.said, f.text).fold();
            let hit = everything || words.iter().all(|w| t.contains(w));
            if hit {
                gone.push(f.clone());
            }
            !hit
        });
        gone
    })
}

/// Brings forgotten facts back, in the order they were first saved (undo of a forget).
pub fn put_back(back: &[Fact]) {
    with(true, |facts| {
        for f in back {
            if !facts.iter().any(|x| x.text == f.text && x.kind == f.kind) {
                facts.push(f.clone());
            }
        }
        facts.sort_by_key(|f| f.at);
    });
}

/// Removes one fact exactly as listed (Settings); of what was understood wrongly, the one said in the words `said`.
pub fn delete(text: &str, said: &str) {
    with(true, |facts| facts.retain(|f| f.text != text || f.said != said));
}

/// Forgets every fact about the user (Settings ▸ MoonAgent ▸ Memory, "Forget them all"). The lessons
/// are listed apart under Learned, each with its own button, and stay.
pub fn clear() {
    with(true, |facts| facts.retain(|f| !f.kind.is_empty()));
}

/// The facts about the user as lines for the system prompt, oldest first; empty when none.
pub fn prompt_text() -> String {
    lines("")
}

/// The lessons as lines for the system prompt, oldest first; empty when none.
pub fn lessons_text() -> String {
    lines(LESSON)
}

fn lines(kind: &str) -> String {
    with(false, |facts| facts.iter().filter(|f| f.kind == kind).map(|f| format!("- {}", f.text)).collect::<Vec<_>>().join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_forgets_and_replaces_facts() {
        let _l = PROMPT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let d = std::env::temp_dir().join(format!("foolmoon-memory-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        *DIR.guard() = Some(d.clone());
        *FACTS.guard() = None;

        add("My sister is called Elif").unwrap();
        add("I drink coffee without sugar.").unwrap();
        // the same fact again, and a fuller version of it, are kept once
        add("my sister is called elif").unwrap();
        add("My sister is called Elif and she lives in Izmir").unwrap();
        let texts: Vec<String> = list().into_iter().map(|f| f.text).collect();
        assert_eq!(texts, vec!["I drink coffee without sugar.", "My sister is called Elif and she lives in Izmir"]);
        assert!(prompt_text().starts_with("- I drink coffee"));

        // it survives a restart
        *FACTS.guard() = None;
        assert_eq!(list().len(), 2);

        // on disk it is sealed for this Windows account, not readable text
        let file = d.join("memory.json");
        let raw = std::fs::read(&file).unwrap();
        assert!(crate::vault::is_sealed(&raw) && !String::from_utf8_lossy(&raw).contains("Elif"));
        // a plain file from an older version is read, and sealed by the next change
        std::fs::write(&file, serde_json::to_vec(&list()).unwrap()).unwrap();
        *FACTS.guard() = None;
        assert_eq!(list().len(), 2);

        let gone = forget("coffee sugar");
        assert_eq!(gone.iter().map(|f| f.text.as_str()).collect::<Vec<_>>(), ["I drink coffee without sugar."]);
        // undone, it comes back where it was, and only once
        put_back(&gone);
        put_back(&gone);
        assert_eq!(list().iter().map(|f| f.text.as_str()).collect::<Vec<_>>(), ["I drink coffee without sugar.", "My sister is called Elif and she lives in Izmir"]);
        assert_eq!(forget("coffee sugar").len(), 1);
        assert!(crate::vault::is_sealed(&std::fs::read(&file).unwrap()));
        assert!(forget("nothing like this").is_empty());
        assert_eq!(list().len(), 1);
        assert_eq!(forget("hepsi").len(), 1);
        assert!(list().is_empty());
        assert!(add("   ").is_err());

        // lessons are kept apart from facts and go to the prompt on their own
        add("The user works at a bakery").unwrap();
        learn("The report is D:\\Work\\report.docx; open that when asked for the report.").unwrap();
        learn("the report is d:\\work\\report.docx; open that when asked for the report").unwrap();
        assert_eq!(list().iter().filter(|f| f.kind == LESSON).count(), 1);
        assert_eq!(prompt_text(), "- The user works at a bakery");
        assert!(lessons_text().starts_with("- the report is"));
        for i in 0..MAX_LESSONS + 3 {
            learn(&format!("lesson number {i}")).unwrap();
        }
        assert_eq!(list().iter().filter(|f| f.kind == LESSON).count(), MAX_LESSONS);
        assert_eq!(prompt_text(), "- The user works at a bakery");
        // forgetting them all from Settings leaves the lessons, which are listed apart
        add("I live in Izmir").unwrap();
        clear();
        assert!(prompt_text().is_empty());
        assert_eq!(list().len(), MAX_LESSONS);
        let _ = std::fs::remove_dir_all(&d);
    }
}

//! MoonNotes, the family's notes app, when it is installed: notes taken in the launcher ("not …", MoonAgent's note tool, a
//! voice command) go to its "Gelen kutusu" (Inbox) document, the launcher's search finds what its documents say, and a result
//! opens there at the very line. The launcher keeps its own notes file only on a PC without MoonNotes, so a note is never in two
//! places; the to-do list stays the launcher's.
//!
//! Everything goes through MoonNotes' own command line (`moonnotes-app.exe --cli …`, the same program, no window), which writes
//! the way the app does (its history, its sync) and answers in JSON. A search takes about 170 ms, so the launcher asks only once
//! three letters are typed and the typing pauses.

use serde::Serialize;
use std::path::PathBuf;
use std::process::Command;

/// The program, from the shared list of the family's apps, when it is still there.
fn exe() -> Option<PathBuf> {
    let app = foolmoon_core::apps::find("moonnotes")?;
    let p = PathBuf::from(app.exe);
    p.is_file().then_some(p)
}

/// Whether MoonNotes is installed (and so the place of the notes).
pub fn here() -> bool {
    exe().is_some()
}

/// The document quick notes land in.
fn inbox() -> &'static str {
    if crate::tools::tr() { "Gelen kutusu" } else { "Inbox" }
}

/// One run of the command line; its JSON answer, or nothing when it failed.
fn cli(args: &[&str]) -> Option<serde_json::Value> {
    let mut c = Command::new(exe()?);
    c.arg("--cli").args(args).arg("--json");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let out = c.output().ok()?;
    if !out.status.success() {
        crate::logs::write("moonnotes", &format!("{:?}: {}", args.first(), String::from_utf8_lossy(&out.stderr).trim()));
        return None;
    }
    serde_json::from_slice(&out.stdout).ok()
}

/// A note as a Markdown list item: its first line the item, the others the item's own lines under it.
fn as_item(text: &str) -> String {
    let mut lines = text.trim().lines();
    let first = lines.next().unwrap_or_default().trim();
    let mut md = format!("- {first}");
    for l in lines {
        md.push_str("\n  ");
        md.push_str(l.trim_end());
    }
    md
}

/// Adds a note at the end of the Inbox, which is made the first time. False when MoonNotes is not here or did not take it.
pub fn capture(text: &str) -> bool {
    if text.trim().is_empty() || !here() {
        return false;
    }
    let md = as_item(text);
    let ok = cli(&["insert", inbox(), "--end", "--md", &md]).is_some() || cli(&["new", inbox(), "--md", &md]).is_some();
    if ok {
        crate::day::noted();
    }
    ok
}

/// A line of a MoonNotes document that says the words.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Hit {
    /// The document, as the command line names it (its top folder and path).
    pub doc: String,
    pub title: String,
    /// The block that says it (`#…`), to open the document there.
    pub at: String,
    pub text: String,
}

/// What the `find` answer holds: the first line of each document that says the words.
fn hits_of(v: &serde_json::Value, limit: usize) -> Vec<Hit> {
    let s = |v: &serde_json::Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    v.get("results")
        .and_then(|r| r.as_array())
        .map(|docs| {
            docs.iter()
                .filter_map(|d| {
                    let first = d.get("hits").and_then(|h| h.as_array()).and_then(|h| h.first());
                    let doc = s(d, "path");
                    (!doc.is_empty()).then(|| Hit {
                        title: s(d, "title"),
                        at: first.map(|f| s(f, "ref")).unwrap_or_default(),
                        text: first.map(|f| s(f, "text")).unwrap_or_default(),
                        doc,
                    })
                })
                .take(limit)
                .collect()
        })
        .unwrap_or_default()
}

/// The documents that say `query`. None for a query the command line would read as an option.
pub fn search(query: &str, limit: usize) -> Vec<Hit> {
    let q = query.trim();
    if q.chars().count() < 3 || q.starts_with('-') || !here() {
        return Vec::new();
    }
    cli(&["find", q, "--limit", &limit.to_string()]).map(|v| hits_of(&v, limit)).unwrap_or_default()
}

/// Shows a document in MoonNotes, at a block when one is given.
pub fn open(doc: &str, at: &str) -> bool {
    let target = if doc.is_empty() { inbox().to_string() } else { format!("{doc}{at}") };
    cli(&["open", &target]).is_some()
}

/// The text of the Inbox, for MoonAgent's "what are my notes".
pub fn inbox_text() -> Option<String> {
    let v = cli(&["read", inbox(), "--as", "text"])?;
    v.get("text").and_then(|t| t.as_str()).map(str::to_string).or_else(|| v.as_str().map(str::to_string))
}

/// The notes the launcher kept before MoonNotes came, moved into its Inbox, oldest first; each one is removed here only once
/// MoonNotes has it. How many moved.
pub fn move_all() -> usize {
    let mut list = crate::notes::notes();
    list.sort_by_key(|n| n.created);
    let mut moved = 0;
    for n in list {
        if !capture(&n.text) {
            break;
        }
        crate::notes::delete_note(&n.id);
        moved += 1;
    }
    moved
}

#[tauri::command]
pub async fn moonnotes_here() -> bool {
    tauri::async_runtime::spawn_blocking(here).await.unwrap_or(false)
}

#[tauri::command]
pub async fn moonnotes_capture(text: String) -> bool {
    tauri::async_runtime::spawn_blocking(move || capture(&text)).await.unwrap_or(false)
}

#[tauri::command]
pub async fn moonnotes_find(query: String) -> Vec<Hit> {
    tauri::async_runtime::spawn_blocking(move || search(&query, 4)).await.unwrap_or_default()
}

#[tauri::command]
pub async fn moonnotes_open(doc: String, at: String) -> bool {
    tauri::async_runtime::spawn_blocking(move || open(&doc, &at)).await.unwrap_or(false)
}

#[tauri::command]
pub async fn moonnotes_move_all(app: tauri::AppHandle) -> usize {
    use tauri::Emitter;
    let n = tauri::async_runtime::spawn_blocking(move_all).await.unwrap_or(0);
    let _ = app.emit("notes-changed", ());
    n
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_note_is_one_list_item_with_its_other_lines_under_it() {
        assert_eq!(as_item("  buy milk  "), "- buy milk");
        assert_eq!(as_item("trip\nbook the train\ncall Ada"), "- trip\n  book the train\n  call Ada");
    }

    #[test]
    fn the_find_answer_gives_each_documents_first_line() {
        let v: serde_json::Value = serde_json::from_str(
            r##"{"total":2,"results":[{"path":"lib/Gelen kutusu.xml","title":"Gelen kutusu","hits":[{"ref":"#2~sy8m","kind":"bullet","text":"ikinci not"},{"ref":"#3","text":"x"}]},{"path":"lib/Plan.xml","title":"Plan","hits":[]}]}"##,
        )
        .unwrap();
        let h = hits_of(&v, 4);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0], Hit { doc: "lib/Gelen kutusu.xml".into(), title: "Gelen kutusu".into(), at: "#2~sy8m".into(), text: "ikinci not".into() });
        assert_eq!(h[1].at, "");
        assert_eq!(hits_of(&v, 1).len(), 1);
        assert!(hits_of(&serde_json::json!({}), 4).is_empty());
    }
}

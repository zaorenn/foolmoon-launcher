//! Ekosistem araması and the day's line: what the family's apps noted they did (foolmoon_core::recent: the pages MoonBrowser
//! showed, MoonTerm's commands, the folders opened in MoonFiles, the notes in MoonNotes, MoonGet's finished files), found by the
//! launcher's search and laid on the notch's timeline. Opening one starts its app on it, with the same checks Ay Akışı makes
//! (`flow::safe`): an app is only ever given what it would have told itself.

use foolmoon_core::recent::{self, Item};
use serde::Serialize;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Hit {
    pub app: String,
    pub kind: String,
    pub title: String,
    pub sub: String,
    pub at: u64,
    /// Whether it can be opened again (its app and what it is started with are still there).
    pub opens: bool,
}

fn hit(app: String, i: Item) -> Hit {
    let opens = match i.kind.as_str() {
        "download" => i.args.first().is_some_and(|p| std::path::Path::new(p).exists()),
        _ => !i.args.is_empty() && crate::flow::safe(&app, &i.args),
    };
    Hit { app, kind: i.kind, title: i.title, sub: i.sub, at: i.at, opens }
}

/// The newest that say the words (two letters at least).
#[tauri::command]
pub fn seen_find(query: String) -> Vec<Hit> {
    if query.trim().chars().count() < 2 {
        return vec![];
    }
    recent::find(&query, 8).into_iter().map(|(a, i)| hit(a, i)).collect()
}

/// Everything since `since` (ms), newest first: the notch's line of the day.
#[tauri::command]
pub fn seen_since(since: u64) -> Vec<Hit> {
    recent::all(since).into_iter().take(400).map(|(a, i)| hit(a, i)).collect()
}

/// Opens one again: its app on it, or a finished download with what Windows opens it with.
#[tauri::command(async)]
pub fn seen_open(app: String, at: u64) -> Result<(), String> {
    let (_, item) = recent::all(at).into_iter().find(|(a, i)| *a == app && i.at == at).ok_or("gone")?;
    if item.kind == "download" {
        let p = item.args.first().ok_or("gone")?;
        if !std::path::Path::new(p).exists() {
            return Err("gone".into());
        }
        return crate::shell::open(p, "open");
    }
    if !crate::flow::safe(&app, &item.args) {
        return Err("refused".into());
    }
    if (app == "moonfiles" || app == "moonterm") && !std::path::Path::new(&item.args[0]).is_dir() {
        return Err("gone".into());
    }
    let exe = foolmoon_core::apps::find(&app).map(|a| a.exe).filter(|e| std::path::Path::new(e).is_file()).ok_or("missing")?;
    std::process::Command::new(exe).args(&item.args).spawn().map(drop).map_err(|e| e.to_string())
}

/// Whether the family keeps its list (a setting); off empties it.
#[tauri::command]
pub fn seen_keep(on: Option<bool>) -> Result<bool, String> {
    if let Some(on) = on {
        recent::set_on(on).map_err(|e| e.to_string())?;
    }
    Ok(recent::on())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_its_app_would_open_is_offered() {
        let page = Item { kind: "page".into(), title: "Rust".into(), sub: "https://rust-lang.org/".into(), args: vec!["https://rust-lang.org/".into()], at: 1 };
        assert!(hit("moonbrowser".into(), page.clone()).opens);
        let bad = Item { args: vec!["--remote-debugging-port=9".into()], ..page.clone() };
        assert!(!hit("moonbrowser".into(), bad).opens);
        let cmd = Item { kind: "command".into(), title: "cargo build".into(), sub: String::new(), args: vec![], at: 2 };
        assert!(!hit("moonterm".into(), cmd).opens, "a command with no folder is only copied");
        let gone = Item { kind: "download".into(), title: "x.zip".into(), sub: "C:\\nowhere\\x.zip".into(), args: vec!["C:\\nowhere\\x.zip".into()], at: 3 };
        assert!(!hit("moonget".into(), gone).opens);
    }
}

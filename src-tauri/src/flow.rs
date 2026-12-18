//! Ay Akışı (handoff): what the family's apps were last doing (foolmoon_core::handoff: the page in MoonBrowser, the folder in
//! MoonFiles, the terminal's folder, the page in MoonNotes), offered in the notch as "go on with it". The files are watched, so
//! the notch hears of a change without asking; nothing runs while nothing changes.

use serde::Serialize;
use tauri::{AppHandle, Emitter};

/// The apps that tell, and what each is started with.
const APPS: [&str; 4] = ["moonbrowser", "moonfiles", "moonterm", "moonnotes"];
/// Older than this is not "what you were just doing".
const FRESH_MS: u64 = 12 * 60 * 60 * 1000;

#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Flow {
    pub app: String,
    pub name: String,
    pub title: String,
    pub sub: String,
    pub at: u64,
}

/// Whether `args` are what `app` itself would have told: the file is in a folder every program of the user's may write, so the
/// launcher starts nothing it would not have started itself (no option, no other program's link). Pure.
pub fn safe(app: &str, args: &[String]) -> bool {
    let [a] = args else { return false };
    match app {
        "moonbrowser" => {
            let l = a.to_ascii_lowercase();
            (l.starts_with("https://") || l.starts_with("http://")) && !a.chars().any(|c| c.is_whitespace() || c == '"')
        }
        "moonfiles" | "moonterm" => {
            let b = a.as_bytes();
            b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/') && !a.contains('"')
        }
        "moonnotes" => a.starts_with("moonnotes://") && !a.chars().any(|c| c.is_whitespace() || c == '"'),
        _ => false,
    }
}

/// What to offer, the latest first: apps on this PC only, at most `limit`.
pub fn list(limit: usize) -> Vec<Flow> {
    foolmoon_core::handoff::all(FRESH_MS)
        .into_iter()
        .filter(|(app, item)| APPS.contains(&app.as_str()) && safe(app, &item.args))
        .filter_map(|(app, item)| {
            let a = foolmoon_core::apps::find(&app)?;
            Some(Flow { name: if a.name.is_empty() { app.clone() } else { a.name }, app, title: item.title, sub: item.sub, at: item.at })
        })
        .take(limit)
        .collect()
}

#[tauri::command]
pub fn flow_list() -> Vec<Flow> {
    list(3)
}

/// Goes on with what `app` was doing: starts it (or hands it to the one running) with what it told.
#[tauri::command]
pub fn flow_open(app: String) -> Result<(), String> {
    if !APPS.contains(&app.as_str()) {
        return Err("unknown".into());
    }
    let item: foolmoon_core::handoff::Item = foolmoon_core::shared::read(&foolmoon_core::handoff::file(&app)).ok_or("gone")?;
    if !safe(&app, &item.args) {
        return Err("refused".into());
    }
    if app == "moonfiles" || app == "moonterm" {
        if !std::path::Path::new(&item.args[0]).is_dir() {
            return Err("gone".into());
        }
    }
    let exe = foolmoon_core::apps::find(&app).map(|a| a.exe).filter(|e| std::path::Path::new(e).is_file()).ok_or("missing")?;
    std::process::Command::new(exe).args(&item.args).spawn().map(drop).map_err(|e| e.to_string())
}

/// Tells the notch whenever an app tells something new.
pub fn watch(app: AppHandle) {
    let names: Vec<String> = APPS.iter().map(|a| format!("handoff.{a}.json")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    match foolmoon_core::shared::watch(&names, move |_| {
        let _ = app.emit_to("notch", "flow", list(3));
    }) {
        Ok(w) => std::mem::forget(w), // for as long as FoolMoon runs
        Err(e) => crate::logs::write("foolmoon", &format!("Ay Akışı is not watched: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::safe;

    fn v(s: &str) -> Vec<String> {
        vec![s.to_string()]
    }

    #[test]
    fn only_what_the_app_itself_would_tell_is_started() {
        assert!(safe("moonbrowser", &v("https://rust-lang.org/learn")));
        assert!(!safe("moonbrowser", &v("--profile C:\\x")), "no option");
        assert!(!safe("moonbrowser", &v("file:///C:/Windows/System32/calc.exe")));
        assert!(!safe("moonbrowser", &["https://a.test".into(), "-new-instance".into()]), "one thing only");
        assert!(safe("moonfiles", &v("C:\\Users\\ada\\Music")));
        assert!(!safe("moonfiles", &v("--shell-restart")));
        assert!(safe("moonterm", &v("D:/work")));
        assert!(safe("moonnotes", &v("moonnotes://open?top=a&doc=b")));
        assert!(!safe("moonnotes", &v("https://a.test")));
        assert!(!safe("moontask", &v("C:\\")), "an app that does not tell");
    }
}

//! Installed apps: everything the Start menu knows (Win32 shortcuts and Store apps), launched
//! through shell:AppsFolder so both kinds start the same way. Launch counts drive ranking.

use crate::text::Fold;
use crate::Lock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct App {
    pub name: String,
    pub id: String,
    pub uses: u32,
}

#[derive(Deserialize)]
struct StartApp {
    #[serde(rename = "Name")]
    name: String,
    #[serde(rename = "AppID")]
    app_id: String,
}

pub struct Apps {
    list: Mutex<Vec<App>>,
    uses: Mutex<HashMap<String, u32>>,
    store: PathBuf,
}

fn ps(script: &str) -> std::io::Result<String> {
    let out = Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

impl Apps {
    pub fn new(data_dir: PathBuf) -> Self {
        let store = data_dir.join("app-uses.json");
        let uses = crate::store::read(&store).unwrap_or_default();
        Apps { list: Mutex::new(Vec::new()), uses: Mutex::new(uses), store }
    }

    /// Reads the Start menu app list. Takes about a second, so it runs off the UI thread.
    pub fn refresh(&self) {
        let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-StartApps | Select-Object Name,AppID | ConvertTo-Json -Compress";
        let Ok(json) = ps(script) else { return };
        let raw: Vec<StartApp> = match serde_json::from_str::<serde_json::Value>(json.trim()) {
            Ok(v @ serde_json::Value::Array(_)) => serde_json::from_value(v).unwrap_or_default(),
            Ok(v @ serde_json::Value::Object(_)) => serde_json::from_value(v).map(|a| vec![a]).unwrap_or_default(),
            _ => Vec::new(),
        };
        let uses = self.uses.guard();
        let mut seen = std::collections::HashSet::new();
        let mut list: Vec<App> = raw
            .into_iter()
            .filter(|a| {
                let n = a.name.fold();
                !n.contains("uninstall") && !n.contains("kaldir") && !a.name.trim().is_empty() && seen.insert(a.app_id.clone())
            })
            .map(|a| App { uses: *uses.get(&a.app_id).unwrap_or(&0), name: a.name, id: a.app_id })
            .collect();
        list.sort_by(|a, b| b.uses.cmp(&a.uses).then(a.name.fold().cmp(&b.name.fold())));
        let ids: Vec<String> = list.iter().map(|a| a.id.clone()).collect();
        *self.list.guard() = list;
        // Warm the icon cache in the background so the first launcher open already has icons.
        let dir = self.icon_dir();
        std::thread::spawn(move || {
            crate::background_thread();
            let _com = crate::com::Com::sta();
            for id in ids {
                let _ = crate::icons::get(&dir, &id);
            }
        });
    }

    pub fn icon_dir(&self) -> PathBuf {
        self.store.parent().map(|p| p.join("icons")).unwrap_or_else(|| std::env::temp_dir().join("foolmoon-icons"))
    }

    pub fn list(&self) -> Vec<App> {
        self.list.guard().clone()
    }

    pub fn launch(&self, id: &str, admin: bool) -> Result<(), String> {
        crate::shell::app(id, admin)?;
        let mut uses = self.uses.guard();
        *uses.entry(id.to_string()).or_insert(0) += 1;
        if let Some(app) = self.list.guard().iter_mut().find(|a| a.id == id) {
            app.uses += 1;
        }
        if let Some(dir) = self.store.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let _ = crate::store::write(&self.store, &serde_json::to_vec(&*uses).unwrap_or_default());
        Ok(())
    }

    /// Finds an app by a loose name ("spotify", "vs code") for the agent and voice commands.
    pub fn find(&self, query: &str) -> Option<App> {
        pick(&self.list.guard(), query).cloned()
    }

    /// The app named `query` exactly, in either language or by its English or file name, for
    /// the quick path, which must not open the wrong one.
    pub fn named(&self, query: &str) -> Option<App> {
        exact(&self.list.guard(), query).cloned()
    }
}

/// The app `query` names exactly: its name shown, the same app's name in the other language, or
/// its whole English or file name ("notepad", "taskmgr"; "internet" is not Internet Explorer).
fn exact<'a>(list: &'a [App], query: &str) -> Option<&'a App> {
    let q = ascii(query.trim());
    if q.chars().count() < 2 {
        return None;
    }
    let other = SAME.iter().find_map(|(tr, en)| if q == *tr { Some(*en) } else if q == *en { Some(*tr) } else { None });
    list.iter()
        .find(|a| ascii(&a.name) == q)
        .or_else(|| other.and_then(|o| list.iter().find(|a| ascii(&a.name) == o)))
        .or_else(|| (q.chars().count() >= 4).then(|| list.iter().find(|a| alias(&a.id).join(" ") == q)).flatten())
}

/// Windows' own apps by their Turkish and English names: "hesap makinesi" finds Calculator on an
/// English Windows, and "calculator" Hesap Makinesi on a Turkish one.
const SAME: &[(&str, &str)] = &[
    ("hesap makinesi", "calculator"),
    ("not defteri", "notepad"),
    ("ayarlar", "settings"),
    ("gorev yoneticisi", "task manager"),
    ("dosya gezgini", "file explorer"),
    ("komut istemi", "command prompt"),
    ("denetim masasi", "control panel"),
    ("ekran alintisi araci", "snipping tool"),
    ("kayit defteri duzenleyicisi", "registry editor"),
    ("ses kaydedici", "sound recorder"),
    ("fotograflar", "photos"),
    ("takvim", "calendar"),
    ("kamera", "camera"),
    ("haritalar", "maps"),
    ("hava durumu", "weather"),
    ("saat", "clock"),
];

/// Folded, with Turkish letters as their plain Latin ones: for matching names only.
fn ascii(s: &str) -> String {
    s.fold().chars().map(|c| match c { 'ç' => 'c', 'ğ' => 'g', 'ö' => 'o', 'ş' => 's', 'ü' => 'u', c => c }).collect()
}

/// An app's name in English or on disk, from its Start menu id (the twin of appAlias in the
/// launcher): "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App" gives "calculator",
/// "{1AC14E77-…}\taskmgr.exe" gives "taskmgr".
fn alias(id: &str) -> Vec<String> {
    const NOISE: &[&str] = &["app", "apps", "exe", "lnk", "url", "com", "microsoft", "windows", "squirrel", "www"];
    // a Store app's publisher hash
    let id = match id.split_once('!') {
        Some((pkg, rest)) => format!("{}!{rest}", pkg.rsplit_once('_').filter(|(_, h)| h.len() == 13).map_or(pkg, |(p, _)| p)),
        None => id.to_string(),
    };
    let mut out: Vec<String> = Vec::new();
    for part in id.split(|c: char| "\\/!._- ".contains(c)) {
        // WindowsCalculator, and MSEdge after its capitals
        let cs: Vec<char> = part.chars().collect();
        let mut word = String::new();
        for (i, &c) in cs.iter().enumerate() {
            let next_lower = cs.get(i + 1).is_some_and(|n| n.is_lowercase());
            if i > 0 && c.is_uppercase() && (cs[i - 1].is_lowercase() || (cs[i - 1].is_uppercase() && next_lower)) {
                out.push(std::mem::take(&mut word));
            }
            word.push(c);
        }
        out.push(word);
    }
    let mut seen = Vec::new();
    for w in out.into_iter().map(|w| w.to_lowercase()) {
        let guid_or_number = w.contains(['{', '}']) || (w.chars().any(|c| c.is_ascii_digit()) && w.chars().all(|c| c.is_ascii_hexdigit()));
        if w.chars().count() > 1 && !guid_or_number && !NOISE.contains(&w.as_str()) && !seen.contains(&w) {
            seen.push(w);
        }
    }
    seen
}

/// The app a loose name means: by the name shown, then by the same app's name in the other
/// language, then by its English or file name.
fn pick<'a>(list: &'a [App], query: &str) -> Option<&'a App> {
    let q = query.trim().fold();
    if q.is_empty() {
        return None;
    }
    let by_name = |q: &str| {
        list.iter()
            .find(|a| a.name.fold() == q)
            .or_else(|| list.iter().find(|a| a.name.fold().starts_with(q)))
            .or_else(|| list.iter().find(|a| a.name.fold().contains(q)))
    };
    if let Some(a) = by_name(&q) {
        return Some(a);
    }
    let qa = ascii(&q);
    for (tr, en) in SAME {
        let other = if qa.starts_with(tr) { en } else if qa.starts_with(en) { tr } else { continue };
        if let Some(a) = list.iter().find(|a| ascii(&a.name) == *other).or_else(|| list.iter().find(|a| ascii(&a.name).starts_with(other))) {
            return Some(a);
        }
    }
    let words: Vec<&str> = q.split_whitespace().collect();
    list.iter().find(|a| {
        let al = alias(&a.id);
        q.chars().count() >= 3 && words.iter().all(|w| al.iter().any(|x| x.starts_with(w)))
    })
}

/// Keeps the list fresh: an app installed or removed while FoolMoon runs shows up, or goes, the
/// next time the launcher opens. It used to take a restart or Refresh Apps. Start menu shortcuts
/// (the user's and everyone's) and Store packages are watched, and the list is read again once
/// they have been quiet for a few seconds, since an installer writes many files. Windows wakes the
/// watcher; nothing is polled.
pub fn watch(apps: std::sync::Arc<Apps>) {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let menu = r"Microsoft\Windows\Start Menu\Programs";
    let mut dirs = Vec::new();
    if let Some(a) = env("APPDATA") {
        dirs.push((a.join(menu), true));
    }
    if let Some(p) = env("ProgramData") {
        dirs.push((p.join(menu), true));
    }
    if let Some(l) = env("LOCALAPPDATA") {
        dirs.push((l.join("Packages"), false));
    }
    std::thread::spawn(move || {
        crate::background_thread();
        on_changes(&dirs, std::time::Duration::from_secs(4), || apps.refresh());
    });
}

/// Calls `f` each time something is added, removed or renamed in `dirs` (each with its subfolders
/// or without) and then nothing more for `quiet`. Returns only when no folder can be watched.
fn on_changes(dirs: &[(PathBuf, bool)], quiet: std::time::Duration, mut f: impl FnMut()) {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
    use windows::Win32::Storage::FileSystem::{FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME};
    use windows::Win32::System::Threading::{WaitForMultipleObjects, INFINITE};
    let handles: Vec<HANDLE> = dirs
        .iter()
        .filter_map(|(d, sub)| unsafe { FindFirstChangeNotificationW(&HSTRING::from(d.as_os_str()), *sub, FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_DIR_NAME) }.ok())
        .collect();
    let mut pending = false;
    while !handles.is_empty() {
        let wait = if pending { quiet.as_millis().min(u32::MAX as u128 - 1) as u32 } else { INFINITE };
        let r = unsafe { WaitForMultipleObjects(&handles, false, wait) };
        if r == WAIT_TIMEOUT {
            pending = false;
            f();
            continue;
        }
        let i = r.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
        // a failed wait, or a watched folder that went away
        if i >= handles.len() || unsafe { FindNextChangeNotification(handles[i]) }.is_err() {
            break;
        }
        pending = true;
    }
    for h in handles {
        let _ = unsafe { FindCloseChangeNotification(h) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn an_app_is_found_by_its_name_in_either_language_or_on_disk() {
        let app = |name: &str, id: &str| App { name: name.into(), id: id.into(), uses: 0 };
        let tr = [
            app("Hesap Makinesi", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
            app("Not Defteri", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"),
            app("Görev Yöneticisi", r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\taskmgr.exe"),
            app("Microsoft Edge", "MSEdge"),
            app("Spotify", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify"),
        ];
        let name = |q: &str| pick(&tr, q).map(|a| a.name.as_str());
        assert_eq!(name("hesap"), Some("Hesap Makinesi"));
        assert_eq!(name("Calculator"), Some("Hesap Makinesi"));
        assert_eq!(name("calc"), Some("Hesap Makinesi"));
        assert_eq!(name("notepad"), Some("Not Defteri"));
        assert_eq!(name("Task Manager"), Some("Görev Yöneticisi"));
        assert_eq!(name("taskmgr"), Some("Görev Yöneticisi"));
        assert_eq!(name("edge"), Some("Microsoft Edge"));
        assert_eq!(name("spotify"), Some("Spotify"));
        assert_eq!(name("ulator"), None);
        assert_eq!(name("zz"), None);
        let en = [app("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), app("Notepad", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App")];
        assert_eq!(pick(&en, "hesap makinesi").map(|a| a.name.as_str()), Some("Calculator"));
        assert_eq!(pick(&en, "Hesap Makinesini").map(|a| a.name.as_str()), Some("Calculator"));
        assert_eq!(pick(&en, "not defteri").map(|a| a.name.as_str()), Some("Notepad"));
        assert_eq!(alias("Microsoft.ScreenSketch_8wekyb3d8bbwe!App"), ["screen", "sketch"]);
        assert_eq!(alias("MSEdge"), ["ms", "edge"]);
        // exactly, for the quick path: no prefixes, no letter runs
        let ex = |q: &str| exact(&tr, q).map(|a| a.name.as_str());
        assert_eq!(ex("hesap makinesi"), Some("Hesap Makinesi"));
        assert_eq!(ex("calculator"), Some("Hesap Makinesi"));
        assert_eq!(ex("notepad"), Some("Not Defteri"));
        assert_eq!(ex("görev yöneticisi"), Some("Görev Yöneticisi"));
        assert_eq!(ex("gorev yoneticisi"), Some("Görev Yöneticisi"));
        assert_eq!(ex("spotify"), Some("Spotify"));
        assert_eq!(ex("hesap"), None);
        assert_eq!(ex("calc"), None);
        assert_eq!(ex("dosya"), None);
        let ie = [app("Internet Explorer", "Microsoft.InternetExplorer.Default")];
        assert_eq!(exact(&ie, "internet").map(|a| a.name.as_str()), None);
        assert_eq!(ex("hesap makinesin"), None);
        assert_eq!(exact(&en, "not defteri").map(|a| a.name.as_str()), Some("Notepad"));
    }

    #[test]
    fn a_burst_of_changes_is_answered_once_after_it_settles() {
        let dir = std::env::temp_dir().join(format!("fm-apps-watch-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("Sub")).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let watched = vec![(dir.clone(), true)];
        // the quiet spell is well past the gaps in the burst below, which a busy test run stretches
        std::thread::spawn(move || on_changes(&watched, Duration::from_millis(900), || tx.send(()).unwrap()));
        std::thread::sleep(Duration::from_millis(100));
        assert!(rx.recv_timeout(Duration::from_millis(500)).is_err(), "nothing changed yet");
        // an installer writing a few shortcuts, one in a subfolder
        for n in ["a.lnk", "b.lnk", r"Sub\c.lnk"] {
            std::fs::write(dir.join(n), b"x").unwrap();
            std::thread::sleep(Duration::from_millis(50));
        }
        rx.recv_timeout(Duration::from_secs(5)).expect("told once it settled");
        assert!(rx.recv_timeout(Duration::from_millis(1500)).is_err(), "told only once");
        // and again for a later change, an app removed
        std::fs::remove_file(dir.join("a.lnk")).unwrap();
        rx.recv_timeout(Duration::from_secs(5)).expect("told of the removal");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

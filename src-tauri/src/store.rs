//! Writing FoolMoon's own files so that a crash, a power cut or the installer closing FoolMoon in
//! the middle never leaves one half written. The new content goes to a file next to it first and
//! takes the old one's place in a single step.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use crate::Lock;

static SEQ: AtomicU64 = AtomicU64::new(0);
/// Files that are there but could not be read since FoolMoon started: nothing may take their place.
static HELD: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// The content of one of FoolMoon's files. `None`: there is none. A file that is there but cannot be read (an antivirus or a backup holds it) is
/// asked for again for about a second; still held, it reads as none too, but is not written over until FoolMoon starts again (see `write`).
pub fn bytes(path: &Path) -> Option<Vec<u8>> {
    match foolmoon_core::shared::slurp(path) {
        Ok(b) => b,
        Err(e) => {
            hold(path, &e.to_string());
            None
        }
    }
}

/// What is in `path` is not known to us: it is kept from being replaced.
pub fn hold(path: &Path, why: &str) {
    let mut h = HELD.guard();
    if !h.iter().any(|p| p == path) {
        h.push(path.to_path_buf());
        log(&format!("{} is there but could not be read ({why}); it is not written over until FoolMoon starts again", name(path)));
    }
}
pub fn is_held(path: &Path) -> bool {
    HELD.guard().iter().any(|p| p == path)
}

/// FoolMoon's folder in %APPDATA%: settings, notes, chats, the logs and the rest. A test run gets a
/// folder of its own in %TEMP%, so tests never read the user's settings or write into their files.
pub fn dir() -> PathBuf {
    if cfg!(test) {
        return std::env::temp_dir().join("foolmoon-tests");
    }
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("app.foolmoon")
}

/// Shared ecosystem folder (%APPDATA%\FoolMoon\shared): common theme, adaptive habits, and app
/// registry shared across FoolMoon Launcher, Files, Monitor, Browser and Hub.
pub fn shared_dir() -> PathBuf {
    foolmoon_core::shared::dir()
}

/// Writes `bytes` to `path` all at once: readers see the old file or the new one, never a part.
/// A write that fails goes into foolmoon.log by the file's name, since most callers carry on
/// without it and a full disk or a locked folder would otherwise leave no trace.
/// A file that was there and could not be read stays as it is; what was to be written goes beside it, as `<name>.unsaved`.
pub fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if is_held(path) {
        let _ = put(&path.with_file_name(format!("{}.unsaved", name(path))), bytes);
        return Err(std::io::Error::other("the file could not be read before, so it is not replaced"));
    }
    let r = put(path, bytes);
    if let Err(e) = &r {
        log(&format!("could not save {}: {e}", name(path)));
    }
    r
}

/// Reads one of FoolMoon's saved files. None when there is none or it does not read; see `parse`.
pub fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    parse(path, bytes(path))
}

/// The content of a saved file, already read from `path`. Content that is there but does not read
/// (cut short by a failing disk, a mistake made editing it by hand) is moved aside as
/// `<name>.broken-<time>` and noted in foolmoon.log, then reads as none: the next save would
/// otherwise put an empty list in its place and what was in it would be gone for good.
pub fn parse<T: serde::de::DeserializeOwned>(path: &Path, bytes: Option<Vec<u8>>) -> Option<T> {
    match serde_json::from_slice(&bytes?) {
        Ok(v) => Some(v),
        // a test only ever moves its own files, never the ones of the FoolMoon installed here
        Err(_) if cfg!(test) && !path.starts_with(std::env::temp_dir()) => None,
        Err(e) => {
            let to = path.with_file_name(format!("{}.broken-{}", name(path), crate::chats::now_ms()));
            let kept = std::fs::rename(path, &to).is_ok();
            log(&format!("{} did not read ({e}); {}", name(path), if kept { format!("kept as {}", name(&to)) } else { "could not move it aside".into() }));
            None
        }
    }
}

/// Like `read`, for a file of named values such as the settings: when the whole does not read but
/// it is still a JSON object, every value that reads is kept and only the others are left out,
/// where before one value mistyped by hand reset all of them. The file as it was is set aside as
/// `<name>.broken-<time>`, and what could be kept is saved in its place.
pub fn read_values<T: serde::de::DeserializeOwned + serde::Serialize + Default>(path: &Path) -> Option<T> {
    let bytes = bytes(path)?;
    if let Ok(v) = serde_json::from_slice::<T>(&bytes) {
        return Some(v);
    }
    let Some(obj) = serde_json::from_slice::<serde_json::Value>(&bytes).ok().and_then(|v| v.as_object().cloned()) else {
        return parse(path, Some(bytes));
    };
    let mut keep = serde_json::to_value(T::default()).ok()?;
    let mut dropped = Vec::new();
    for (k, v) in obj {
        let mut one = keep.clone();
        if let Some(m) = one.as_object_mut() {
            m.insert(k.clone(), v);
        }
        if serde_json::from_value::<T>(one.clone()).is_ok() {
            keep = one;
        } else {
            dropped.push(k);
        }
    }
    let out: T = serde_json::from_value(keep).ok()?;
    // a test only ever moves its own files, never the ones of the FoolMoon installed here
    if !cfg!(test) || path.starts_with(std::env::temp_dir()) {
        let to = path.with_file_name(format!("{}.broken-{}", name(path), crate::chats::now_ms()));
        if std::fs::rename(path, &to).is_ok() {
            let _ = write(path, &serde_json::to_vec_pretty(&out).unwrap_or_default());
        }
        log(&format!("{} had values that did not read ({}); the rest were kept, the file as it was is {}", name(path), dropped.join(", "), name(&to)));
    }
    Some(out)
}

fn name(path: &Path) -> String {
    path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Into foolmoon.log; tests leave the real log alone.
fn log(line: &str) {
    if !cfg!(test) {
        crate::logs::write("foolmoon", line);
    }
}

fn put(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = path.with_file_name(format!(".{name}.{}-{}.tmp", std::process::id(), SEQ.fetch_add(1, Ordering::Relaxed)));
    let r = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        // another program (an antivirus, a backup) can hold the old file for a moment
        let mut last = Ok(());
        for i in 0..6 {
            last = std::fs::rename(&tmp, path);
            if last.is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(15 << i));
        }
        last
    })();
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

#[cfg(test)]
mod tests {
    /// Tests keep to a folder of their own: they once wrote MoonAgent's steps into the user's
    /// agent.log and read the user's settings, so a test's result hung on how the PC was set up.
    #[test]
    fn tests_never_use_the_users_folder() {
        let d = super::dir();
        assert!(d.starts_with(std::env::temp_dir()), "{}", d.display());
        assert!(!d.to_string_lossy().contains("app.foolmoon"));
        assert!(crate::logs::dir().starts_with(&d));
    }

    #[test]
    fn replaces_a_file_whole() {
        let d = std::env::temp_dir().join(format!("foolmoon-store-{}", std::process::id()));
        let f = d.join("sub").join("a.json");
        super::write(&f, b"one").unwrap();
        super::write(&f, b"two").unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"two");
        assert_eq!(std::fs::read_dir(f.parent().unwrap()).unwrap().count(), 1, "no temporary file is left behind");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// An antivirus that held the notes for a moment made them read as empty, and the next save put the empty list in their place.
    #[test]
    #[cfg(windows)]
    fn a_file_somebody_holds_is_never_replaced() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = std::env::temp_dir().join(format!("foolmoon-store-held-{}", std::process::id()));
        let (f, g) = (d.join("notes.json"), d.join("later.json"));
        super::write(&f, b"[1]").unwrap();
        super::write(&g, b"[2]").unwrap();
        let alone = |p: &std::path::Path| std::fs::OpenOptions::new().read(true).share_mode(0).open(p).unwrap();
        // let go after a moment: read as if nothing had been
        let h = alone(&g);
        let t = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(150));
            drop(h);
        });
        assert_eq!(super::read::<Vec<u32>>(&g), Some(vec![2]));
        t.join().unwrap();
        // held on: not read, and not written over either, now or later
        let h = alone(&f);
        assert_eq!(super::read::<Vec<u32>>(&f), None);
        drop(h);
        assert!(super::write(&f, b"[]").is_err());
        assert_eq!(std::fs::read(&f).unwrap(), b"[1]");
        assert_eq!(std::fs::read(d.join("notes.json.unsaved")).unwrap(), b"[]");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_file_that_does_not_read_is_kept_aside() {
        let d = std::env::temp_dir().join(format!("foolmoon-store-broken-{}", std::process::id()));
        let f = d.join("notes.json");
        super::write(&f, br#"{"notes": [1, 2"#).unwrap();
        assert_eq!(super::read::<serde_json::Value>(&f), None);
        assert!(!f.exists(), "the next save cannot replace it");
        let kept: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert!(kept.len() == 1 && kept[0].starts_with("notes.json.broken-"), "{kept:?}");
        assert_eq!(super::read::<serde_json::Value>(&f), None, "no file reads as none, quietly");
        super::write(&f, br#"{"notes": []}"#).unwrap();
        assert_eq!(super::read::<serde_json::Value>(&f), Some(serde_json::json!({"notes": []})));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[derive(serde::Serialize, serde::Deserialize, Default, Debug, PartialEq)]
    #[serde(default)]
    struct Prefs {
        gap: u32,
        lang: String,
    }

    #[test]
    fn one_value_that_does_not_read_costs_only_itself() {
        let d = std::env::temp_dir().join(format!("foolmoon-store-values-{}", std::process::id()));
        let f = d.join("settings.json");
        super::write(&f, br#"{"gap": "ten", "lang": "tr"}"#).unwrap();
        assert_eq!(super::read_values::<Prefs>(&f), Some(Prefs { gap: 0, lang: "tr".into() }));
        assert_eq!(super::read::<Prefs>(&f), Some(Prefs { gap: 0, lang: "tr".into() }), "what was kept is saved in its place");
        let names: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert!(names.iter().any(|n| n.starts_with("settings.json.broken-")), "the file as it was is kept: {names:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
}

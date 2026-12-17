//! Search inside files, through MoonFind (crates/moonfind): a small program of its own, started with FoolMoon and gone with it, that keeps
//! an index of what the user's documents say. FoolMoon only asks it, over `\\.\pipe\FoolMoon.Find`; without it (not installed, still
//! starting) the answer is simply none, and the search by name is unchanged.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::Duration;

const PIPE: &str = r"\\.\pipe\FoolMoon.Find";

/// A file that says the words, with the passage that says them.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq)]
pub struct Inside {
    pub path: String,
    pub name: String,
    pub mtime: u64,
    pub size: u64,
    pub before: String,
    #[serde(rename = "match")]
    pub matched: String,
    pub after: String,
}

/// Where moonfind.exe is: beside FoolMoon in `find\` (the installer puts it there), or where MOONFIND_EXE says.
fn exe() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("MOONFIND_EXE").map(PathBuf::from) {
        return p.is_file().then_some(p);
    }
    let p = std::env::current_exe().ok()?.parent()?.join("find").join("moonfind.exe");
    p.is_file().then_some(p)
}

/// Starts MoonFind once, if it is there; it ends by itself when FoolMoon does. A copy already running keeps the pipe and the new one goes.
pub fn start() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        let Some(exe) = exe() else { return };
        let mut c = std::process::Command::new(exe);
        c.args(["--with", &std::process::id().to_string()]);
        for root in crate::files::EXTRA.lock().map(|x| x.clone()).unwrap_or_default() {
            c.args(["--root", &root]);
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
            c.creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS);
        }
        if let Err(e) = c.spawn() {
            eprintln!("moonfind: {e}");
        }
    });
}

/// The files whose text says `q`, best first; none when MoonFind does not answer quickly.
pub fn search(q: &str, limit: usize) -> Vec<Inside> {
    let q = q.trim();
    if q.chars().count() < 3 {
        return Vec::new();
    }
    let ask = format!("{}\t{}", limit.clamp(1, 60), q.replace(['\t', '\r', '\n'], " "));
    foolmoon_core::pipe::ask(PIPE, &ask, Duration::from_millis(350)).ok().and_then(|l| serde_json::from_str(l.trim()).ok()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_short_search_or_no_moonfind_is_no_answer() {
        assert!(search("ab", 5).is_empty());
        // (no MoonFind runs under the tests' name; the pipe is simply not there)
        assert!(search("bütçe raporu", 5).is_empty() || std::env::var_os("MOONFIND_RUNNING").is_some());
    }

    #[test]
    fn reads_moonfinds_answer() {
        let a = r#"[{"path":"C:\\a\\b.docx","name":"b.docx","mtime":1,"size":2,"before":"x ","match":"Bütçe","after":" y"}]"#;
        let v: Vec<Inside> = serde_json::from_str(a).unwrap();
        assert_eq!(v[0].matched, "Bütçe");
        assert_eq!(serde_json::to_value(&v[0]).unwrap()["match"], "Bütçe");
    }
}

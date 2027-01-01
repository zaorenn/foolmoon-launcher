//! What Windows' own Run box and Explorer's address bar understand, in the launcher's search: `%appdata%`, `~\Downloads`, a path that
//! is still being typed, `\\server\share`, `shell:startup`, `ms-settings:display`, `regedit`, `services.msc`, `ping example.com`.
//! Reading never opens anything; a network share is not even looked at before Enter is pressed.

use serde::Serialize;
use std::path::{Path, PathBuf};
use windows::core::{HSTRING, PCWSTR};

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: String,
    pub dir: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Ran {
    /// "folder", "file", "place" (shell:, ms-settings:), "share", "program", or "part" (a path not finished yet, only `inside` counts).
    pub kind: &'static str,
    pub target: String,
    pub args: String,
    /// Nothing else can be meant, so it stands first.
    pub sure: bool,
    /// What is in the folder, or what in it begins with the last word.
    pub inside: Vec<Entry>,
}

/// Programs everybody types into the Run box; any other name on the PATH stands below the apps.
const KNOWN: [&str; 24] = [
    "cmd", "powershell", "pwsh", "wt", "regedit", "control", "taskmgr", "msconfig", "dxdiag", "winver", "mstsc", "explorer", "notepad", "calc", "mspaint", "osk", "magnify", "charmap",
    "msinfo32", "resmon", "perfmon", "cleanmgr", "eventvwr", "optionalfeatures",
];

/// `%NAME%` filled in; None when one of them is not set, for then it is no place.
fn filled(text: &str, var: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some(a) = rest.find('%') {
        let Some(n) = rest[a + 1..].find('%') else { break };
        out.push_str(&rest[..a]);
        out.push_str(&var(&rest[a + 1..a + 1 + n])?);
        rest = &rest[a + n + 2..];
    }
    Some(out + rest)
}

/// The first word (or what is in quotes) and the rest.
fn split(line: &str) -> (&str, &str) {
    if let Some((word, rest)) = line.strip_prefix('"').and_then(|r| r.split_once('"')) {
        return (word, rest.trim());
    }
    let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
    (word, rest.trim())
}

fn hidden(e: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    e.metadata().is_ok_and(|m| m.file_attributes() & 2 != 0)
}

/// Up to eight things in the folder whose names begin so, folders first.
fn inside(dir: &Path, begins: &str) -> Vec<Entry> {
    let begins = begins.to_lowercase();
    let mut all: Vec<Entry> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().to_lowercase().starts_with(&begins) && (!begins.is_empty() || !hidden(e)))
        .map(|e| Entry { name: e.file_name().to_string_lossy().into_owned(), path: e.path().display().to_string(), dir: e.path().is_dir() })
        .collect();
    all.sort_by_key(|e| (!e.dir, e.name.to_lowercase()));
    all.truncate(8);
    all
}

fn is_drive(t: &str) -> bool {
    let b = t.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b.len() == 2 || matches!(b[2], b'\\' | b'/'))
}

/// A program by its name: as App Paths has it, or in a folder of the PATH.
fn program(name: &str) -> Option<PathBuf> {
    if name.is_empty() || name.len() > 64 || !name.chars().all(|c| c.is_alphanumeric() || "._-+".contains(c)) || name.starts_with('.') {
        return None;
    }
    let low = name.to_lowercase();
    let names: Vec<String> = if [".exe", ".msc", ".cpl", ".cmd", ".bat", ".com"].iter().any(|x| low.ends_with(x)) {
        vec![low]
    } else {
        ["exe", "msc", "cpl", "cmd", "bat", "com"].iter().map(|x| format!("{low}.{x}")).collect()
    };
    if let Some(p) = app_path(&names[0]) {
        return Some(p);
    }
    let path = std::env::var_os("PATH")?;
    // (the store's aliases are links `is_file` cannot follow)
    std::env::split_paths(&path).filter(|d| d.is_absolute()).find_map(|d| names.iter().map(|n| d.join(n)).find(|p| p.symlink_metadata().is_ok_and(|m| !m.is_dir())))
}

fn app_path(exe: &str) -> Option<PathBuf> {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let key = HSTRING::from(format!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths\{exe}"));
    [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().find_map(|root| {
        let mut buf = [0u16; 520];
        let mut n = std::mem::size_of_val(&buf) as u32;
        unsafe { RegGetValueW(root, &key, PCWSTR::null(), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut n)) }.ok().ok()?;
        let p = PathBuf::from(String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0)?]).trim_matches('"'));
        p.is_file().then_some(p)
    })
}

/// Windows knows this shell: folder.
fn shell_place(t: &str) -> bool {
    use windows::Win32::System::Com::CoTaskMemFree;
    let mut id = std::ptr::null_mut();
    let ok = unsafe { windows::Win32::UI::Shell::SHParseDisplayName(&HSTRING::from(t), None, &mut id, 0, None) }.is_ok();
    if !id.is_null() {
        unsafe { CoTaskMemFree(Some(id as *const _)) };
    }
    ok
}

pub fn read(text: &str) -> Option<Ran> {
    let t = text.trim();
    if t.is_empty() || t.len() > 1000 || t.contains(char::is_control) {
        return None;
    }
    let ran = |kind, target: String, args: &str, sure| Some(Ran { kind, target, args: args.into(), sure, inside: Vec::new() });
    let low = t.to_ascii_lowercase();
    if low.starts_with("shell:") {
        // (an app of the store is no place, and has a row of its own)
        return if !low.starts_with("shell:appsfolder\\") && shell_place(t) { ran("place", t.into(), "", true) } else { None };
    }
    if low.starts_with("ms-settings:") && !t.contains(char::is_whitespace) {
        return ran("place", t.into(), "", true);
    }
    let whole = match t.strip_prefix('~') {
        Some(r) if r.is_empty() || r.starts_with(['\\', '/']) => std::env::var("USERPROFILE").ok()? + r,
        _ => filled(t, &|n| std::env::var(n).ok())?,
    };
    let bare = whole.trim_matches('"');
    if let Some(rest) = bare.strip_prefix(r"\\") {
        // (\\?\ and \\.\ are devices and no servers)
        let server = rest.split('\\').next().unwrap_or_default();
        return if server.is_empty() || matches!(server, "?" | ".") || server.contains(char::is_whitespace) { None } else { ran("share", bare.into(), "", true) };
    }
    if is_drive(bare) {
        let full = if bare.len() == 2 { format!("{bare}\\") } else { bare.replace('/', "\\") };
        let p = Path::new(&full);
        if p.is_dir() {
            return Some(Ran { kind: "folder", target: full.clone(), args: String::new(), sure: true, inside: inside(p, "") });
        }
        if p.exists() {
            return ran("file", full, "", true);
        }
        // a program with something after it
        let (word, rest) = split(&whole);
        if !rest.is_empty() && is_drive(word) && Path::new(word).is_file() {
            return ran("program", word.into(), rest, true);
        }
        let (dir, begins) = full.rsplit_once('\\')?;
        let inside = inside(Path::new(&format!("{dir}\\")), begins);
        return (!inside.is_empty()).then(|| Ran { kind: "part", target: full.clone(), args: String::new(), sure: true, inside });
    }
    let (word, rest) = split(&whole);
    let p = program(word)?;
    let low = word.to_lowercase();
    let console = p.extension().is_some_and(|x| x == "msc" || x == "cpl");
    let sure = rest.is_empty() && (console || low.ends_with(".exe") || KNOWN.contains(&low.as_str()));
    ran("program", p.display().to_string(), rest, sure)
}

/// Opens what the words say. They are read again here, so a page can only ask for what would be shown for them.
pub fn run(text: &str, admin: bool) -> Result<(), String> {
    let r = read(text).filter(|r| r.kind != "part").ok_or("nothing to open")?;
    if r.kind == "share" {
        crate::veil::shut()?;
    }
    crate::shell::open_with(&r.target, &r.args, if admin && matches!(r.kind, "file" | "program") { "runas" } else { "open" })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_run_box_understands_is_understood() {
        let d = std::env::temp_dir().join(format!("fm-run-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Alpha one")).unwrap();
        std::fs::write(d.join("alpine.txt"), "x").unwrap();
        std::fs::write(d.join("tool.exe"), "x").unwrap();
        let root = d.display().to_string();
        let kind = |t: &str| read(t).map(|r| r.kind);

        let app = read("%appdata%").unwrap();
        assert_eq!((app.kind, app.target.to_lowercase(), app.sure), ("folder", std::env::var("APPDATA").unwrap().to_lowercase(), true));
        assert_eq!(kind("%TEMP%"), Some("folder"));
        assert_eq!(read("~").unwrap().target, std::env::var("USERPROFILE").unwrap());
        assert_eq!(kind("c:"), Some("folder"));
        assert_eq!(kind("%no_such_thing_fm%"), None);
        assert_eq!(kind("50% of 200%"), None);

        // a path in quotes, one half typed, and a program with words after it
        assert_eq!(kind(&format!("\"{root}\\Alpha one\"")), Some("folder"));
        let part = read(&format!("{root}\\al")).unwrap();
        assert_eq!((part.kind, part.inside.iter().map(|e| e.name.as_str()).collect::<Vec<_>>()), ("part", vec!["Alpha one", "alpine.txt"]));
        assert_eq!(kind(&format!("{root}\\nothing")), None);
        let tool = read(&format!("\"{root}\\tool.exe\" /a \"b c\"")).unwrap();
        assert_eq!((tool.kind, tool.args.as_str()), ("program", "/a \"b c\""));

        assert_eq!(kind("shell:startup"), Some("place"));
        assert_eq!(kind("shell:no such place"), None);
        assert_eq!(kind("ms-settings:display"), Some("place"));
        assert_eq!(kind(r"\\server\share"), Some("share"));
        for no in [r"\\", r"\\?\C:\x", r"\\.\pipe\x", "ms-msdt:/id", "search-ms:query=x", "file://server/x", "javascript:x"] {
            assert_eq!(kind(no), None, "{no}");
        }

        for sure in ["cmd", "regedit", "services.msc", "ncpa.cpl", "winver"] {
            assert!(read(sure).is_some_and(|r| r.kind == "program" && r.sure), "{sure}");
        }
        let ping = read("ping example.com").unwrap();
        assert_eq!((ping.args.as_str(), ping.sure), ("example.com", false));
        assert!(!read("where").unwrap().sure, "an everyday word does not stand first");
        for no in ["hello there", "merhaba nasılsın", "..\\cmd", "cmd/evil"] {
            assert_eq!(kind(no), None, "{no}");
        }
        assert!(run(&format!("{root}\\al"), false).is_err(), "half a path opens nothing");
        std::fs::remove_dir_all(d).unwrap();
    }
}

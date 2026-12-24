//! Moving in from Rainmeter: which of its skins are on the desktop, what each shows and where it stands, so the widgets page can
//! put one of ours in the same place. Only its own settings file and the skins it names are read; nothing of them is changed,
//! copied or run.

use serde::Serialize;
use std::path::{Path, PathBuf};

/// Skins are small text files; anything larger is not one.
const LARGEST: u64 = 2 << 20;
const MOST: usize = 40;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Skin {
    /// As it is called there: "illustro\Clock".
    pub name: String,
    /// "clock", "date", "weather", "pc", "battery", "music", "note", or "" for what we have nothing like.
    pub kind: &'static str,
    /// Its corner in physical pixels of the desktop.
    pub x: i32,
    pub y: i32,
}

/// Text in the encodings such files come in.
fn read(p: &Path) -> Option<String> {
    if std::fs::metadata(p).ok()?.len() > LARGEST {
        return None;
    }
    let b = std::fs::read(p).ok()?;
    let wide = |b: &[u8], f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&b.as_chunks::<2>().0.iter().map(|c| f(*c)).collect::<Vec<_>>());
    Some(match b.as_slice() {
        [0xFF, 0xFE, r @ ..] => wide(r, u16::from_le_bytes),
        [0xFE, 0xFF, r @ ..] => wide(r, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, r @ ..] => String::from_utf8_lossy(r).into_owned(),
        r => String::from_utf8_lossy(r).into_owned(),
    })
}

/// The sections of an ini file in their order, each with its keys in lower case.
fn sections(text: &str) -> Vec<(String, Vec<(String, String)>)> {
    let mut out: Vec<(String, Vec<(String, String)>)> = vec![];
    for l in text.lines().map(str::trim).filter(|l| !l.starts_with(';')) {
        if let Some(n) = l.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            out.push((n.to_string(), vec![]));
        } else if let (Some((k, v)), Some(s)) = (l.split_once('='), out.last_mut()) {
            s.1.push((k.trim().to_lowercase(), v.trim().trim_matches('"').to_string()));
        }
    }
    out
}

fn get<'a>(l: &'a [(String, String)], k: &str) -> Option<&'a str> {
    l.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

/// "120", "-8", "50%" and "10R" (counted from the right or the bottom).
fn place(v: Option<&str>, whole: i32) -> i32 {
    let v = v.unwrap_or("0").trim().to_lowercase();
    // (which monitor it is meant for comes after an @)
    let v = v.split('@').next().unwrap_or_default();
    let far = v.ends_with('r');
    let v = v.trim_end_matches('r');
    let n = match v.strip_suffix('%') {
        Some(p) => p.parse::<f64>().unwrap_or(0.0) / 100.0 * whole as f64,
        None => v.parse::<f64>().unwrap_or(0.0),
    };
    let n = if far { whole as f64 - n } else { n };
    n.clamp(-32000.0, 32000.0) as i32
}

/// What a skin is for: by what it measures first, then by its name.
fn kind(name: &str, text: &str) -> &'static str {
    let all = sections(text);
    let has = |kinds: &[&str]| {
        all.iter().any(|(_, l)| {
            let v = |k| get(l, k).unwrap_or_default().to_lowercase();
            let (m, p) = (v("measure"), v("plugin"));
            let p = p.rsplit(['\\', '/']).next().unwrap_or_default().trim_end_matches(".dll").to_string();
            kinds.contains(&m.as_str()) || kinds.contains(&p.as_str())
        })
    };
    let n = name.to_lowercase();
    let named = |w: &[&str]| w.iter().any(|w| n.contains(w));
    if has(&["nowplaying", "webnowplaying", "spotifyplugin", "medialib"]) || named(&["player", "music", "spotify"]) {
        "music"
    } else if named(&["weather", "forecast"]) || text.to_lowercase().contains("api.weather") {
        "weather"
    } else if has(&["battery", "power", "powerplugin"]) || named(&["battery"]) {
        "battery"
    } else if has(&["cpu", "physicalmemory", "memory", "swapmemory", "usagemonitor", "perfmon", "perfmonpdh", "coretemp", "advancedcpu"]) || named(&["system", "cpu", "ram"]) {
        "pc"
    } else if has(&["quote", "quoteplugin"]) || named(&["note", "todo"]) {
        "note"
    } else if named(&["calendar", "date"]) {
        "date"
    } else if named(&["clock", "time"]) || has(&["time"]) {
        "clock"
    } else {
        ""
    }
}

/// The skins that are on the desktop. `screen` is what places in percent are of.
fn active(ini: &str, skins: &Path, screen: (i32, i32)) -> Vec<Skin> {
    let mut out = vec![];
    for (name, l) in sections(ini) {
        let nth = get(&l, "active").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        if nth == 0 || name.eq_ignore_ascii_case("Rainmeter") || name.contains("..") || name.contains(':') || name.starts_with(['\\', '/']) {
            continue;
        }
        let dir = skins.join(&name);
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini"))).collect();
        files.sort_by_key(|p| p.to_string_lossy().to_lowercase());
        // "Active" counts the folder's files
        let text = files.get(nth - 1).or(files.first()).and_then(|p| read(p)).unwrap_or_default();
        out.push(Skin { kind: kind(&name, &text), x: place(get(&l, "windowx"), screen.0), y: place(get(&l, "windowy"), screen.1), name });
        if out.len() == MOST {
            break;
        }
    }
    out
}

fn found() -> Vec<Skin> {
    let near = |v: &str, rest: &str| std::env::var_os(v).map(|d| Path::new(&d).join(rest));
    // (the portable copy keeps its settings beside the program)
    let files = [near("APPDATA", r"Rainmeter\Rainmeter.ini"), near("ProgramFiles", r"Rainmeter\Rainmeter.ini")];
    let Some((ini, at)) = files.into_iter().flatten().find_map(|p| Some((read(&p)?, p))) else { return vec![] };
    let own = sections(&ini).into_iter().find(|(n, _)| n.eq_ignore_ascii_case("Rainmeter")).and_then(|(_, l)| get(&l, "skinpath").map(PathBuf::from));
    let docs = crate::tools::documents().join(r"Rainmeter\Skins");
    let skins = own.filter(|p| p.is_dir()).unwrap_or_else(|| if docs.is_dir() { docs } else { at.with_file_name("Skins") });
    use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN};
    active(&ini, &skins, unsafe { (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN)) })
}

#[tauri::command]
pub async fn movein_widgets() -> Vec<Skin> {
    tauri::async_runtime::spawn_blocking(found).await.unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skins_on_the_desktop_are_found_with_what_they_show() {
        let d = std::env::temp_dir().join(format!("fm-movein-{}", std::process::id()));
        let put = |p: &str, t: &str| {
            let f = d.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            // half of them as Rainmeter itself writes them
            let b: Vec<u8> = if p.contains("Clock") { [0xFF, 0xFE].into_iter().chain(t.encode_utf16().flat_map(u16::to_le_bytes)).collect() } else { t.as_bytes().to_vec() };
            std::fs::write(f, b).unwrap();
        };
        put(r"illustro\Clock\Clock.ini", "[MeasureTime]\nMeasure=Time\nFormat=%H:%M");
        put(r"illustro\System\System.ini", "[m]\nMeasure=CPU\n[r]\nMeasure=PhysicalMemory");
        put(r"Mond\Player\Player.ini", "[p]\nMeasure=Plugin\nPlugin=NowPlaying");
        put(r"Two\A.ini", "[m]\nMeasure=Time");
        put(r"Two\B.ini", "[m]\nMeasure=Plugin\nPlugin=Plugins\\PowerPlugin.dll");
        put(r"Odd\Visualizer.ini", "[a]\nMeasure=Plugin\nPlugin=AudioLevel");
        let ini = "[Rainmeter]\nActive=1\n[illustro\\Clock]\nActive=1\nWindowX=100R\nWindowY=20\n[illustro\\System]\nActive=1\nWindowX=50%\nWindowY=-5\n[Mond\\Player]\nActive=1\nWindowX=8@2\n[Two]\nActive=2\n[Odd]\nActive=1\n[Off]\nActive=0\n[..\\..\\secret]\nActive=1\n[Gone]\nActive=1";
        let l = active(ini, &d, (2000, 1000));
        let brief: Vec<_> = l.iter().map(|s| (s.name.as_str(), s.kind, s.x, s.y)).collect();
        assert_eq!(brief, [(r"illustro\Clock", "clock", 1900, 20), (r"illustro\System", "pc", 1000, -5), (r"Mond\Player", "music", 8, 0), ("Two", "battery", 0, 0), ("Odd", "", 0, 0), ("Gone", "", 0, 0)]);
        assert_eq!(kind("Enigma\\Weather", ""), "weather");
        let _ = std::fs::remove_dir_all(&d);
    }
}

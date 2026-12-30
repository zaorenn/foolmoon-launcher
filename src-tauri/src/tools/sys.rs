//! Folders, programs on the PATH, environment variables, the registry, and running a program or an
//! app.

use super::*;

pub(super) fn known(id: &windows::core::GUID) -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{SHGetKnownFolderPath, KNOWN_FOLDER_FLAG};
    unsafe {
        let p = SHGetKnownFolderPath(id, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let s = p.to_string().ok();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        s.map(PathBuf::from)
    }
}

/// The user's main folders, following OneDrive redirection.
pub(super) fn folders() -> Vec<(&'static str, &'static str, PathBuf)> {
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, FOLDERID_Documents, FOLDERID_Downloads, FOLDERID_Music, FOLDERID_Pictures, FOLDERID_Videos};
    [
        ("desktop", "masaüstü", &FOLDERID_Desktop),
        ("documents", "belgeler", &FOLDERID_Documents),
        ("downloads", "indirilenler", &FOLDERID_Downloads),
        ("pictures", "resimler", &FOLDERID_Pictures),
        ("music", "müzik", &FOLDERID_Music),
        ("videos", "videolar", &FOLDERID_Videos),
    ]
    .into_iter()
    .filter_map(|(en, tr, id)| known(id).map(|p| (en, tr, p)))
    .collect()
}

pub fn folders_text() -> String {
    folders().iter().map(|(en, _, p)| format!("{en}={}", p.display())).collect::<Vec<_>>().join(", ")
}

pub(super) fn home() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\"))
}

/// The user's Documents folder.
pub fn documents() -> PathBuf {
    folders().into_iter().find(|f| f.0 == "documents").map(|f| f.2).unwrap_or_else(|| home().join("Documents"))
}

/// The user's Pictures folder, following OneDrive redirection.
pub fn pictures() -> PathBuf {
    folders().into_iter().find(|f| f.0 == "pictures").map(|f| f.2).unwrap_or_else(|| home().join("Pictures"))
}

/// The user's Videos folder.
pub fn videos() -> PathBuf {
    folders().into_iter().find(|f| f.0 == "videos").map(|f| f.2).unwrap_or_else(|| home().join("Videos"))
}

pub fn downloads() -> PathBuf {
    folders().into_iter().find(|f| f.0 == "downloads").map(|f| f.2).unwrap_or_else(|| home().join("Downloads"))
}

/// The file downloaded last, for "son indirdiğim dosyayı aç".
pub fn last_download() -> Option<PathBuf> {
    newest_file(&downloads())
}

/// The file in a folder written to last, leaving out downloads still running (a browser writes
/// to "x.crdownload" or "x.part" and renames it when done) and the folder's own desktop.ini.
fn newest_file(dir: &Path) -> Option<PathBuf> {
    const UNFINISHED: &[&str] = &[".crdownload", ".part", ".partial", ".tmp", ".download"];
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .filter(|e| {
            let n = e.file_name().to_string_lossy().to_lowercase();
            n != "desktop.ini" && !UNFINISHED.iter().any(|x| n.ends_with(x))
        })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(at, _)| *at)
        .map(|(_, p)| p)
}

/// Finds a program on PATH ("ollama" -> C:\...\ollama.exe).
pub fn which(bin: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        for ext in ["", ".exe", ".cmd", ".bat"] {
            let p = dir.join(format!("{bin}{ext}"));
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

/// Finds yt-dlp / ffmpeg / whisper-cli: PATH, FoolMoon's own bin folder, winget's links, and
/// other apps' folders under %APPDATA% (yt-dlp GUIs usually ship both).
pub fn find_bin(name: &str) -> Option<PathBuf> {
    static CACHE: Mutex<Option<HashMap<String, PathBuf>>> = Mutex::new(None);
    if let Some(p) = CACHE.lock().ok()?.as_ref().and_then(|m| m.get(name)).filter(|p| p.is_file()) {
        return Some(p.clone());
    }
    let exe = format!("{name}.exe");
    let mut found = which(name).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")));
    if found.is_none() {
        let mut cands = vec![bin_dir().join(&exe)];
        if let Some(l) = std::env::var_os("LOCALAPPDATA") {
            cands.push(PathBuf::from(l).join("Microsoft").join("WinGet").join("Links").join(&exe));
        }
        found = cands.into_iter().find(|p| p.is_file());
    }
    if found.is_none() {
        if let Some(appdata) = std::env::var_os("APPDATA") {
            'outer: for d in std::fs::read_dir(appdata).into_iter().flatten().flatten() {
                let d = d.path();
                if !d.is_dir() {
                    continue;
                }
                for p in [d.join(&exe), d.join(name).join(&exe), d.join("bin").join(&exe)] {
                    if p.is_file() {
                        found = Some(p);
                        break 'outer;
                    }
                }
                for sub in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                    let s = sub.path();
                    for p in [s.join(&exe), s.join("bin").join(&exe)] {
                        if p.is_file() {
                            found = Some(p);
                            break 'outer;
                        }
                    }
                }
            }
        }
    }
    if let (Some(p), Ok(mut c)) = (&found, CACHE.lock()) {
        c.get_or_insert_with(HashMap::new).insert(name.to_string(), p.clone());
    }
    found
}

/// %APPDATA%\app.foolmoon\bin: where downloaded components (Whisper) live.
pub fn bin_dir() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("app.foolmoon").join("bin")
}

/// %NAME% replaced by the variable's value in one pass, left to right. A %...% that names no
/// variable stays as written ("50%_to_100%.txt"), and a value with % in it is not expanded again.
pub(super) fn expand_env(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        let named = after.find('%').map(|b| &after[..b]).filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_alphanumeric() || "_()".contains(c)));
        match named.and_then(|n| std::env::var(n).ok().map(|v| (n, v))) {
            Some((n, v)) => {
                out.push_str(&v);
                rest = &after[n.len() + 1..];
            }
            None => {
                out.push('%');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Resolves what the model wrote: "~\x", "%USERPROFILE%\x", "Downloads\x" / "İndirilenler\x",
/// or a path relative to the user's home folder.
pub(crate) fn path(raw: &str) -> Result<PathBuf, String> {
    let raw = raw.trim().trim_matches('"');
    if raw.is_empty() {
        return Err(t("Yol boş.", "Empty path."));
    }
    let p = expand_env(&raw.replace('/', "\\"));
    if let Some(rest) = p.strip_prefix('~') {
        return Ok(home().join(rest.trim_start_matches('\\')));
    }
    let pb = PathBuf::from(&p);
    if pb.is_absolute() {
        return Ok(pb);
    }
    let first = p.split('\\').next().unwrap_or("").fold();
    let rest = p.split_once('\\').map(|x| x.1).unwrap_or("");
    for (en, trn, dir) in folders() {
        if first == en || first == trn || first == dir.file_name().map(|f| f.to_string_lossy().fold()).unwrap_or_default() {
            return Ok(if rest.is_empty() { dir } else { dir.join(rest) });
        }
    }
    Ok(home().join(pb))
}

/// "a.png" -> "a (1).png" while the name is taken.
pub fn unique(p: PathBuf) -> PathBuf {
    if !p.exists() {
        return p;
    }
    let stem = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let dir = p.parent().map(Path::to_path_buf).unwrap_or_default();
    (1..1000).map(|i| dir.join(format!("{stem} ({i}){ext}"))).find(|c| !c.exists()).unwrap_or(p)
}

pub(super) fn size_text(n: u64) -> String {
    match n {
        0..=1023 => format!("{n} B"),
        1024..=1_048_575 => format!("{:.0} KB", n as f64 / 1024.0),
        1_048_576..=1_073_741_823 => format!("{:.1} MB", n as f64 / 1_048_576.0),
        _ => format!("{:.2} GB", n as f64 / 1_073_741_824.0),
    }
}

/// Runs a program, hands every output line to `on_line`, and kills it when the user cancels
/// the turn or `timeout` passes. Returns (succeeded, stderr tail).
pub(super) fn run_streaming(mut cmd: Command, timeout: Option<Duration>, mut on_line: impl FnMut(&str)) -> Result<(bool, String), String> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(NO_WINDOW);
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    crate::engine::tie_to_app(&child);
    let pid = child.id();
    let out = child.stdout.take();
    let err = child.stderr.take();
    let err_text = Arc::new(Mutex::new(String::new()));
    let et = err_text.clone();
    let err_thread = std::thread::spawn(move || {
        let Some(e) = err else { return };
        let mut r = BufReader::new(e);
        let mut buf = Vec::new();
        while r.read_until(b'\n', &mut buf).map(|n| n > 0).unwrap_or(false) {
            if let Ok(mut s) = et.lock() {
                s.push_str(&String::from_utf8_lossy(&buf));
                if s.len() > 8000 {
                    let cut = s.len() - 4000;
                    let cut = (cut..s.len()).find(|&i| s.is_char_boundary(i)).unwrap_or(0);
                    s.drain(..cut);
                }
            }
            buf.clear();
        }
    });
    let child = Arc::new(Mutex::new(child));
    let done = Arc::new(AtomicBool::new(false));
    let (c2, d2) = (child.clone(), done.clone());
    let start = Instant::now();
    let watcher = std::thread::spawn(move || {
        while !d2.load(Ordering::Relaxed) {
            let expired = timeout.is_some_and(|t| start.elapsed() > t);
            if crate::moon::cancelled() || expired {
                // the whole tree: a script's own programs would keep running otherwise
                crate::engine::kill_tree(pid);
                if let Ok(mut c) = c2.lock() {
                    let _ = c.kill();
                }
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    });
    if let Some(o) = out {
        let mut r = BufReader::new(o);
        let mut buf = Vec::new();
        while r.read_until(b'\n', &mut buf).map(|n| n > 0).unwrap_or(false) {
            let line = String::from_utf8_lossy(&buf);
            on_line(line.trim_end_matches(['\r', '\n']));
            buf.clear();
        }
    }
    let ok = child.lock().map_err(|_| "process lock".to_string())?.wait().map(|s| s.success()).unwrap_or(false);
    done.store(true, Ordering::Relaxed);
    let _ = watcher.join();
    let _ = err_thread.join();
    let e = err_text.lock().map(|s| s.trim().to_string()).unwrap_or_default();
    Ok((ok, e))
}

pub(crate) fn reg_str(root: HKEY, key: &str, value: Option<&str>) -> Option<String> {
    let k = HSTRING::from(key);
    let v = value.map(HSTRING::from);
    let vp = v.as_ref().map(|h| PCWSTR(h.as_ptr())).unwrap_or(PCWSTR::null());
    let mut size = 0u32;
    unsafe {
        RegGetValueW(root, &k, vp, RRF_RT_REG_SZ, None, None, Some(&mut size)).ok().ok()?;
        let mut buf = vec![0u16; size as usize / 2 + 1];
        RegGetValueW(root, &k, vp, RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as _), Some(&mut size)).ok().ok()?;
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }
}

pub(crate) fn reg_subkeys(root: HKEY, key: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut hk = HKEY::default();
    unsafe {
        if RegOpenKeyExW(root, &HSTRING::from(key), None, KEY_READ, &mut hk).is_err() {
            return out;
        }
        for i in 0.. {
            let mut buf = [0u16; 256];
            let mut len = buf.len() as u32;
            if RegEnumKeyExW(hk, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None).is_err() {
                break;
            }
            out.push(String::from_utf16_lossy(&buf[..len as usize]));
        }
        let _ = RegCloseKey(hk);
    }
    out
}

/// The Start menu's name for the running program `exe`, which calls itself `name`; None for what is not in the menu.
pub(crate) fn app_in_start(name: &str, exe: &str) -> Option<String> {
    let app = crate::moon::app()?;
    let apps = app.try_state::<Arc<crate::apps::Apps>>()?;
    let stem = std::path::Path::new(exe).file_stem()?.to_string_lossy().into_owned();
    apps.named(name).or_else(|| apps.named(&stem)).map(|a| a.name).filter(|n| !n.to_lowercase().starts_with("foolmoon"))
}

pub(crate) fn open_app_named(name: &str) -> Result<String, String> {
    open_app(name)
}

pub(super) fn open_app(name: &str) -> Result<String, String> {
    if name.is_empty() {
        return Err(t("Hangi uygulama?", "Which app?"));
    }
    if let Some(apps) = crate::moon::app().and_then(|app| app.try_state::<Arc<crate::apps::Apps>>()) {
        if let Some(a) = apps.find(name) {
            apps.launch(&a.id, false)?;
            return Ok(t(&format!("{} açıldı.", a.name), &format!("Opened {}.", a.name)));
        }
    }
    // a program that signs out or changes Windows as soon as it starts is not an app to open
    const NOT_APPS: [&str; 9] = ["logoff", "tsdiscon", "shutdown", "systemreset", "sysprep", "wininit", "winlogon", "rundll32", "reset"];
    if let Some(p) = which(name).filter(|p| !p.file_stem().is_some_and(|s| NOT_APPS.contains(&s.to_string_lossy().to_lowercase().as_str()))) {
        crate::shell::open(&p.to_string_lossy(), "open")?;
        return Ok(t(&format!("{name} açıldı."), &format!("Opened {name}.")));
    }
    // a game from Epic, Steam or GOG that the Start menu doesn't list
    if crate::games::pick(&crate::games::installed(), name).is_some() {
        return crate::games::start("", name, false, 0);
    }
    let all: Vec<String> = crate::moon::app().and_then(|app| app.try_state::<Arc<crate::apps::Apps>>()).map(|a| a.list().into_iter().map(|x| x.name).collect()).unwrap_or_default();
    let games = crate::games::installed().into_iter().map(|g| g.name);
    let near = crate::fixes::nearest(name, all.into_iter().chain(games), 5);
    Err(with_list(t(&format!("\"{name}\" adında bir uygulama bulunamadı."), &format!("No app named \"{name}\" was found.")), t("Adı benzeyenler", "Installed with a name like it"), &near))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_download_is_the_newest_finished_file() {
        let dir = std::env::temp_dir().join(format!("foolmoon-downloads-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let at = |name: &str, secs: u64| {
            let p = dir.join(name);
            let f = std::fs::File::create(&p).unwrap();
            f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(1_800_000_000 + secs)).unwrap();
        };
        at("old.pdf", 0);
        at("new.zip", 100);
        at("still-coming.zip.crdownload", 200);
        at("desktop.ini", 300);
        assert_eq!(newest_file(&dir).and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).as_deref(), Some("new.zip"));
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(newest_file(&dir), None);
    }
}

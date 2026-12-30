//! The browsers on this PC, the default one, and opening a page in one (privately if asked).

use super::*;

#[derive(Clone, Debug)]
pub(super) struct Browser {
    pub(super) name: String,
    pub(super) exe: PathBuf,
}

/// `"C:\x\chrome.exe" --flag "%1"` -> C:\x\chrome.exe
pub(super) fn exe_of(cmd: &str) -> Option<PathBuf> {
    let c = cmd.trim();
    let p = if let Some(rest) = c.strip_prefix('"') {
        rest.split('"').next()?
    } else {
        match c.to_ascii_lowercase().find(".exe") {
            Some(i) => &c[..i + 4],
            None => c.split_whitespace().next()?,
        }
    };
    let p = PathBuf::from(p.trim());
    p.is_file().then_some(p)
}

pub(super) fn browsers() -> Vec<Browser> {
    static LIST: OnceLock<Vec<Browser>> = OnceLock::new();
    LIST.get_or_init(|| {
        let mut out: Vec<Browser> = Vec::new();
        for (root, base) in [
            (HKEY_CURRENT_USER, r"SOFTWARE\Clients\StartMenuInternet"),
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\Clients\StartMenuInternet"),
            (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Clients\StartMenuInternet"),
        ] {
            for k in reg_subkeys(root, base) {
                let key = format!(r"{base}\{k}");
                let Some(exe) = reg_str(root, &format!(r"{key}\shell\open\command"), None).and_then(|c| exe_of(&c)) else { continue };
                let name = reg_str(root, &key, None).filter(|n| !n.is_empty()).unwrap_or(k);
                if !out.iter().any(|b| b.exe.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy())) {
                    out.push(Browser { name, exe });
                }
            }
        }
        // MoonBrowser and Zen do not always register under StartMenuInternet; check their usual folders too.
        if !out.iter().any(|b| b.name.fold().contains("moonbrowser")) {
            if let Some(exe) = crate::shell::moonbrowser_exe() {
                out.push(Browser { name: "MoonBrowser".into(), exe });
            }
        }
        if !out.iter().any(|b| b.name.fold().contains("zen")) {
            let pf = std::env::var_os("ProgramFiles").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Program Files"));
            let la = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default();
            if let Some(exe) = [pf.join("Zen Browser").join("zen.exe"), la.join("Zen Browser").join("zen.exe")].into_iter().find(|p| p.is_file()) {
                out.push(Browser { name: "Zen Browser".into(), exe });
            }
        }
        out
    })
    .clone()
}

/// Whether a program (by its path) is a web browser: one Windows lists as installed, or one of
/// the common ones by name.
pub(crate) fn is_browser(exe: &str) -> bool {
    const KNOWN: &[&str] = &["moonbrowser", "chrome", "msedge", "firefox", "opera", "brave", "vivaldi", "zen", "librewolf", "waterfox", "floorp", "arc", "browser", "iexplore", "thorium", "chromium"];
    let stem = std::path::Path::new(exe).file_stem().map(|s| s.to_string_lossy().fold()).unwrap_or_default();
    !stem.is_empty() && (KNOWN.contains(&stem.as_str()) || browsers().iter().any(|b| b.exe.to_string_lossy().eq_ignore_ascii_case(exe)))
}

/// Whether an app name the model gave (open_app, focus_app) is a web browser.
pub(super) fn names_browser(name: &str) -> bool {
    let n = name.fold();
    let n = n.trim().trim_end_matches(".exe");
    if n.is_empty() {
        return false;
    }
    ["moonbrowser", "moon browser", "chrome", "google chrome", "edge", "microsoft edge", "msedge", "firefox", "opera", "opera gx", "brave", "vivaldi", "zen", "zen browser", "arc", "browser", "tarayıcı", "tarayici", "web browser"].contains(&n)
        || browsers().iter().any(|b| b.name.fold() == n)
}

/// The browser links open in, by the name it goes by on the taskbar.
pub(crate) fn browser_name() -> String {
    default_browser().map(|b| b.name).unwrap_or_default()
}

pub(super) fn default_browser() -> Option<Browser> {
    let prog = reg_str(HKEY_CURRENT_USER, r"Software\Microsoft\Windows\Shell\Associations\UrlAssociations\https\UserChoice", Some("ProgId"))?;
    let exe = exe_of(&reg_str(HKEY_CLASSES_ROOT, &format!(r"{prog}\shell\open\command"), None)?)?;
    let stem = exe.file_stem()?.to_string_lossy().fold();
    Some(browsers().into_iter().find(|b| b.exe == exe).unwrap_or(Browser { name: stem, exe }))
}

pub(super) fn find_browser(want: &str) -> Option<Browser> {
    let w = want.fold().replace("google ", "").replace("microsoft ", "").replace("mozilla ", "");
    let w = w.trim();
    let alias = match w {
        "edge" => "msedge",
        "chrome" => "chrome",
        _ => w,
    };
    browsers().into_iter().find(|b| {
        let stem = b.exe.file_stem().map(|s| s.to_string_lossy().fold()).unwrap_or_default();
        stem == alias || stem.contains(alias) || b.name.fold().contains(w)
    })
}

pub(super) fn private_flag(exe: &Path) -> &'static str {
    let stem = exe.file_stem().map(|s| s.to_string_lossy().fold()).unwrap_or_default();
    if ["moonbrowser", "firefox", "zen", "librewolf", "waterfox", "floorp", "mullvad"].iter().any(|f| stem.contains(f)) {
        "-private-window"
    } else if stem.contains("msedge") {
        "-inprivate"
    } else if stem.contains("opera") {
        "--private"
    } else {
        "--incognito"
    }
}

pub(super) fn open_in(url: &str, browser: &str, private: bool) -> Result<String, String> {
    crate::veil::shut()?;
    if browser.is_empty() && !private {
        crate::shell::open_web(url)?;
        return Ok(t(&format!("Açıldı: {url}"), &format!("Opened {url}")));
    }
    let b = if browser.is_empty() { default_browser() } else { find_browser(browser) }.ok_or_else(|| {
        let names: Vec<String> = browsers().into_iter().map(|b| b.name).collect();
        t(&format!("Tarayıcı bulunamadı: {browser}. Kurulu olanlar: {}", names.join(", ")), &format!("Browser not found: {browser}. Installed: {}", names.join(", ")))
    })?;
    let mut c = Command::new(&b.exe);
    if private {
        c.arg(private_flag(&b.exe));
    }
    c.arg(url).spawn().map_err(|e| e.to_string())?;
    let how = if private { t(" (gizli pencere)", " (private window)") } else { String::new() };
    Ok(t(&format!("{} ile açıldı{how}: {url}", b.name), &format!("Opened in {}{how}: {url}", b.name)))
}

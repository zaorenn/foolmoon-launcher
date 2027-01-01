//! The page that is open in the browser, so it can go on on another device. The address is read from the browser's own address
//! field, through what Windows offers to screen readers, at the moment the user asks for it, and while a note of theirs hangs on a
//! page or a site (sticky.rs).

use std::time::Duration;
use windows::core::BSTR;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;

/// The first six are made from Firefox.
const BROWSERS: [&str; 14] = ["moonbrowser", "firefox", "zen", "librewolf", "waterfox", "floorp", "chrome", "msedge", "brave", "opera", "vivaldi", "thorium", "chromium", "arc"];

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Page {
    pub url: String,
    pub title: String,
}

impl Page {
    /// The name of its site, without what comes after it (an address can hold things that are nobody's business).
    pub fn site(&self) -> String {
        let s = self.url.split_once("://").map_or(self.url.as_str(), |x| x.1);
        s.split(['/', '?', '#']).next().unwrap_or_default().trim_start_matches("www.").to_string()
    }
}

/// What a sentence is about when the page in the browser helps to understand it. Pure.
pub fn asked_about(text: &str) -> bool {
    const ABOUT: [&str; 12] = ["sekme", "sayfa", "sitede", "siteyi", "video", "tarayici", "indir", "tab", "page", "website", "browser", "download"];
    crate::intent::norm(text).split(|c: char| !c.is_alphanumeric()).any(|w| ABOUT.iter().any(|a| if *a == "tab" { w == "tab" || w == "tabs" } else { w.starts_with(a) }))
}

/// The page in the browser window that was used last.
pub fn open_now() -> Option<Page> {
    let own = std::process::id();
    // (the windows come from the front to the back)
    let w = crate::procs::windows().into_iter().find(|w| w.pid != own && is_one(&w.exe))?;
    of(w.hwnd, &w.exe, &w.title)
}

/// Made from Firefox.
pub fn fox(exe: &str) -> bool {
    browser(exe).is_some_and(|k| (1..6).contains(&k))
}

pub fn is_one(exe: &str) -> bool {
    browser(exe).is_some()
}

/// The page a browser's window shows; None for any other window.
pub fn of(hwnd: isize, exe: &str, window: &str) -> Option<Page> {
    let kind = browser(exe)?;
    let (say, hear) = std::sync::mpsc::channel();
    // a browser that hangs does not hold us up
    std::thread::spawn(move || say.send(field(hwnd, kind < 6)));
    let typed = hear.recv_timeout(Duration::from_millis(3000)).ok()??;
    Some(Page { url: address(&typed)?, title: title(window) })
}

/// The window the user was in last is a browser's.
pub fn at_browser() -> bool {
    let Some(h) = crate::fg::prev() else { return false };
    crate::procs::windows().iter().any(|w| w.hwnd == h.0 as isize && browser(&w.exe).is_some())
}

/// The browser used last, and whether it is MoonBrowser. `front`: only if it is what the user is in.
pub fn last_browser(front: bool) -> Option<(isize, bool)> {
    let at = if crate::fg::ours_in_front() { crate::fg::prev()? } else { crate::fg::front_now() }.0 as isize;
    crate::procs::windows().into_iter().filter(|w| !front || w.hwnd == at).find_map(|w| browser(&w.exe).map(|k| (w.hwnd, k == 0)))
}

/// Which of them it is.
fn browser(exe: &str) -> Option<usize> {
    let s = std::path::Path::new(exe).file_stem()?.to_string_lossy().to_lowercase();
    BROWSERS.iter().position(|b| *b == s)
}

/// What stands in the browser's address field.
fn field(hwnd: isize, fox: bool) -> Option<String> {
    let _com = crate::com::Com::mta();
    unsafe {
        let ua: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let root = ua.ElementFromHandle(HWND(hwnd as _)).ok()?;
        // Firefox names it; in the others it is the first field there is, before the page itself
        let c = if fox { ua.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from("urlbar-input"))) } else { ua.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_EditControlTypeId.0)) };
        let el = root.FindFirst(TreeScope_Descendants, &c.ok()?).ok()?;
        let v: IUIAutomationValuePattern = el.GetCurrentPatternAs(UIA_ValuePatternId).ok()?;
        v.CurrentValue().ok().map(|s| s.to_string())
    }
}

/// The address a browser shows as a whole one: they leave out "https://". Nothing for what is no page on the web (a new tab, a
/// setting, words being typed). Pure.
pub fn address(shown: &str) -> Option<String> {
    let s = shown.trim();
    if s.is_empty() || s.len() > 4096 || s.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return None;
    }
    let low = s.to_lowercase();
    if low.starts_with("https://") || low.starts_with("http://") {
        return Some(s.into());
    }
    let host = s.split(['/', '?', '#']).next()?;
    let (name, port) = host.rsplit_once(':').filter(|(_, p)| p.parse::<u16>().is_ok()).map_or((host, false), |(n, _)| (n, true));
    // ("about:config", "chrome://settings", "mailto:x@y.z", "file:///C:/…")
    if name.contains([':', '@', '\\']) {
        return None;
    }
    let local = name == "localhost" || name.parse::<std::net::Ipv4Addr>().is_ok();
    let last = name.rsplit('.').next().unwrap_or_default();
    let web = name.contains('.') && !name.split('.').any(str::is_empty) && last.chars().count() >= 2 && last.chars().any(char::is_alphabetic);
    (local || web || (port && !name.is_empty())).then(|| format!("{}://{s}", if web { "https" } else { "http" }))
}

/// A window's title without the browser's name at its end. Pure.
pub fn title(window: &str) -> String {
    const NAMES: [&str; 11] = ["Google Chrome", "Microsoft Edge", "Microsoft\u{200b} Edge", "Mozilla Firefox", "MoonBrowser", "Brave", "Opera", "Vivaldi", "Zen Browser", "LibreWolf", "Chromium"];
    let mut t = window.trim();
    if let Some(n) = NAMES.iter().find(|n| t.ends_with(*n)) {
        t = t[..t.len() - n.len()].trim_end_matches([' ', '-', '–', '—']);
        // Edge: "Rust and 3 more pages - Personal - Microsoft Edge"
        if n.contains("Edge") {
            t = t.rsplit_once(" - ").map_or(t, |(a, _)| a);
        }
    }
    t.to_string()
}

/// Opens it on the paired device `peer`; gives what it was. Without a browser window, a link that was copied goes instead.
pub fn send(peer: &str) -> Result<Page, String> {
    let copied = || crate::clipboard::newest_text().and_then(|t| Some(Page { url: address(&t).filter(|_| t.trim().contains("://"))?, title: String::new() }));
    let p = open_now().or_else(copied).ok_or_else(|| crate::tools::t("Tarayıcıda açık bir sayfa bulamadım.", "I found no page open in a browser."))?;
    crate::phone::ask(peer, serde_json::json!({ "msg": { "type": "open", "url": p.url } })).map(|_| p)
}

#[tauri::command]
pub async fn page_send(peer: String) -> Result<Page, String> {
    tauri::async_runtime::spawn_blocking(move || send(&peer)).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_is_told_of_by_its_site_and_only_when_it_is_meant() {
        let site = |u: &str| Page { url: u.into(), title: String::new() }.site();
        assert_eq!(site("https://www.youtube.com/watch?v=abc"), "youtube.com");
        assert_eq!(site("https://a.example?token=secret"), "a.example");
        for s in ["Bu sekmede ne var?", "şu videoyu indir", "What is this page about?", "which tab is it"] {
            assert!(asked_about(s), "{s}");
        }
        for s in ["Tabak al", "yarın hava nasıl", "set the table"] {
            assert!(!asked_about(s), "{s}");
        }
    }

    #[test]
    fn an_address_is_made_whole_and_what_is_no_page_is_left_out() {
        let a = |s: &str| address(s);
        assert_eq!(a("rust-lang.org/learn").as_deref(), Some("https://rust-lang.org/learn"));
        assert_eq!(a(" https://a.test/x?y=1#z ").as_deref(), Some("https://a.test/x?y=1#z"));
        assert_eq!(a("http://192.168.1.1/").as_deref(), Some("http://192.168.1.1/"));
        assert_eq!(a("192.168.1.1").as_deref(), Some("http://192.168.1.1"));
        assert_eq!(a("localhost:1420/settings.html").as_deref(), Some("http://localhost:1420/settings.html"));
        assert_eq!(a("example.com:8443/a").as_deref(), Some("https://example.com:8443/a"));
        assert_eq!(a("çilek.com.tr").as_deref(), Some("https://çilek.com.tr"));
        for s in ["", "hava durumu", "rust", "about:config", "chrome://settings", "edge://newtab/", "file:///C:/a.pdf", "mailto:a@b.co", "a@b.co", "3.14", "..", "C:\\a.txt", "javascript:alert(1)"] {
            assert_eq!(a(s), None, "{s}");
        }
    }

    #[test]
    fn the_browsers_name_is_not_part_of_the_title() {
        assert_eq!(title("Learn Rust - Rust Programming Language - Google Chrome"), "Learn Rust - Rust Programming Language");
        assert_eq!(title("Learn Rust — Mozilla Firefox"), "Learn Rust");
        assert_eq!(title("Learn Rust and 2 more pages - Personal - Microsoft\u{200b} Edge"), "Learn Rust and 2 more pages");
        assert_eq!(title("Learn Rust"), "Learn Rust");
        assert!(browser("C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe").is_some_and(|k| k >= 6) && browser("C:\\X\\MoonBrowser.exe") == Some(0) && browser("C:\\Windows\\explorer.exe").is_none());
    }

    /// With a browser open: cargo test the_page_in_front -- --ignored --nocapture
    #[test]
    #[ignore]
    fn the_page_in_front() {
        let t0 = std::time::Instant::now();
        println!("{:?} in {} ms", open_now(), t0.elapsed().as_millis());
    }
}

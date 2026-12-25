//! Snippets (text expansion anywhere in Windows) and quicklinks (URLs with a {query} slot,
//! which also cover search engines). Both are plain JSON files in the app data folder.

use crate::Lock;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{EmptyClipboard, GetClipboardData, SetClipboardData};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, KEYEVENTF_UNICODE, VIRTUAL_KEY, VK_BACK,
    VK_LEFT, VK_RETURN, VK_TAB,
};

const CF_UNICODETEXT: u32 = 13;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Snippet {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub keyword: String,
    pub text: String,
    #[serde(default)]
    pub uses: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Quicklink {
    pub id: String,
    pub name: String,
    /// Text to type before a query, e.g. "g" in "g kedi".
    #[serde(default)]
    pub keyword: String,
    /// URL, file path or app; "{query}" is replaced with the URL-encoded query.
    pub url: String,
    #[serde(default)]
    pub uses: u32,
}

pub struct Store {
    dir: PathBuf,
    pub snippets: Mutex<Vec<Snippet>>,
    pub links: Mutex<Vec<Quicklink>>,
}

pub static STORE: OnceLock<Store> = OnceLock::new();

fn default_links() -> Vec<Quicklink> {
    let l = |id: &str, name: &str, kw: &str, url: &str| Quicklink { id: id.into(), name: name.into(), keyword: kw.into(), url: url.into(), uses: 0 };
    vec![
        l("google", "Google", "g", "https://www.google.com/search?q={query}"),
        l("youtube", "YouTube", "yt", "https://www.youtube.com/results?search_query={query}"),
        l("wikipedia", "Wikipedia", "w", "https://www.wikipedia.org/w/index.php?search={query}"),
        l("github", "GitHub", "gh", "https://github.com/search?q={query}"),
        l("maps", "Google Maps", "map", "https://www.google.com/maps/search/{query}"),
        l("translate", "Google Translate", "tr", "https://translate.google.com/?sl=auto&text={query}"),
        l("ddg", "DuckDuckGo", "d", "https://duckduckgo.com/?q={query}"),
        l("images", "Google Images", "img", "https://www.google.com/search?tbm=isch&q={query}"),
        l("npm", "npm", "npm", "https://www.npmjs.com/search?q={query}"),
        l("chatgpt-free", "Perplexity", "p", "https://www.perplexity.ai/search?q={query}"),
    ]
}

impl Store {
    pub fn init(dir: PathBuf) {
        let _ = std::fs::create_dir_all(&dir);
        let snippets = crate::store::read(&dir.join("snippets.json")).unwrap_or_default();
        let links = crate::store::read(&dir.join("quicklinks.json")).unwrap_or_else(default_links);
        let _ = STORE.set(Store { dir, snippets: Mutex::new(snippets), links: Mutex::new(links) });
    }
    /// The webviews can call in before Tauri's setup hook runs, so the store opens itself on first use.
    pub fn get() -> &'static Store {
        if STORE.get().is_none() {
            Store::init(crate::store::dir());
        }
        STORE.get().expect("store")
    }
    pub fn save(&self) {
        let _ = crate::store::write(&self.dir.join("snippets.json"), &serde_json::to_vec_pretty(&*self.snippets.guard()).unwrap_or_default());
        let _ = crate::store::write(&self.dir.join("quicklinks.json"), &serde_json::to_vec_pretty(&*self.links.guard()).unwrap_or_default());
    }
}

/* ---------- typed-keyword watcher (fed by the keyboard hook) ---------- */

static TYPED: Mutex<String> = Mutex::new(String::new());
/// Counts every key the watcher sees, so an expansion can tell the user typed on meanwhile.
static SEEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn seen() -> u64 {
    SEEN.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1
}

/// Called from the hook thread for each printable character. Returns quickly; expansion runs on
/// its own thread so the hook never stalls input.
pub fn on_char(c: char) {
    let at = seen();
    let mut t = TYPED.guard();
    t.push(c);
    if t.chars().count() > 48 {
        let cut = t.char_indices().nth(t.chars().count() - 48).map(|(i, _)| i).unwrap_or(0);
        t.drain(..cut);
    }
    let store = Store::get();
    let hit = store.snippets.guard().iter().find(|s| !s.keyword.is_empty() && t.ends_with(&s.keyword)).cloned();
    if let Some(s) = hit {
        t.clear();
        drop(t);
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(30));
            // Shift still down from a keyword's last capital turned the caret steps of {cursor}
            // into a selection and each line break into Shift+Enter
            crate::fg::wait_while(crate::fg::modifiers_held, std::time::Duration::from_millis(600));
            // typed on, or the caret moved, meanwhile: the keyword is no longer just before the
            // caret, and erasing its length would take other letters
            if SEEN.load(std::sync::atomic::Ordering::SeqCst) != at {
                return;
            }
            backspace(s.keyword.chars().count());
            insert(&s.text);
            bump(&s.id);
        });
    }
}

pub fn on_backspace() {
    seen();
    TYPED.guard().pop();
}

/// Arrows, Enter, Tab, Esc, shortcuts and typing into another window break a keyword in progress.
pub fn reset() {
    seen();
    TYPED.guard().clear();
}

fn bump(id: &str) {
    if let Some(store) = STORE.get() {
        if let Some(s) = store.snippets.guard().iter_mut().find(|s| s.id == id) {
            s.uses += 1;
        }
        store.save();
    }
}

/* ---------- placeholders ---------- */

pub fn clipboard_text() -> Option<String> {
    let _held = crate::clipboard::open()?;
    unsafe {
        let h = GetClipboardData(CF_UNICODETEXT).ok()?;
        let g = HGLOBAL(h.0);
        let p = GlobalLock(g) as *const u16;
        if p.is_null() {
            return None;
        }
        // Text another app put there without its closing zero must not be read past its end.
        let max = GlobalSize(g) / 2;
        let mut n = 0;
        while n < max && *p.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        let _ = GlobalUnlock(g);
        Some(s)
    }
}

pub fn set_clipboard(text: &str) -> bool {
    put_text(text, false)
}

/// Puts text on the clipboard only to paste it: clipboard histories leave it out.
pub fn set_clipboard_passing(text: &str) -> bool {
    put_text(text, true)
}

fn put_text(text: &str, passing: bool) -> bool {
    let Some(_held) = crate::clipboard::open() else { return false };
    unsafe {
        let _ = EmptyClipboard();
        let w: Vec<u16> = text.encode_utf16().chain(Some(0)).collect();
        let ok = (|| {
            let g = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2).ok()?;
            let p = GlobalLock(g) as *mut u16;
            if p.is_null() {
                let _ = windows::Win32::Foundation::GlobalFree(Some(g));
                return None;
            }
            std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len());
            let _ = GlobalUnlock(g);
            // the clipboard owns the memory only once it took it
            let set = SetClipboardData(CF_UNICODETEXT, Some(HANDLE(g.0))).ok();
            if set.is_none() {
                let _ = windows::Win32::Foundation::GlobalFree(Some(g));
            }
            set
        })()
        .is_some();
        if ok && passing {
            crate::clipboard::mark_passing();
        }
        ok
    }
}

/// Expands {clipboard}, {date}, {time}, {datetime}, {day}; returns the text and how many
/// characters after {cursor} the caret should step back. The date, time and day are written the
/// way this PC's region setting writes them ("10.12.2026", "14:05", "Çarşamba" in Turkey;
/// "12/10/2026", "2:05 PM", "Wednesday" in the US): the day was always in Turkish before.
pub fn expand(text: &str) -> (String, usize) {
    let t = unsafe { GetLocalTime() };
    let date = local(&t, true, "").unwrap_or_else(|| format!("{:02}.{:02}.{}", t.wDay, t.wMonth, t.wYear));
    let time = local(&t, false, "").unwrap_or_else(|| format!("{:02}:{:02}", t.wHour, t.wMinute));
    let day = local(&t, true, "dddd").unwrap_or_else(|| {
        let days = if crate::tools::tr() { ["Pazar", "Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi"] } else { ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"] };
        days[t.wDayOfWeek as usize % 7].to_string()
    });
    fill(text, &date, &time, &day, || clipboard_text().unwrap_or_default())
}

/// A time as the user's region setting writes it: the short date or time, or a Windows picture
/// such as "dddd" (the day's name). None if Windows could not write it.
fn local(t: &windows::Win32::Foundation::SYSTEMTIME, date: bool, picture: &str) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::Globalization::{GetDateFormatEx, GetTimeFormatEx, DATE_SHORTDATE, ENUM_DATE_FORMATS_FLAGS, TIME_NOSECONDS};
    let pic: Vec<u16> = picture.encode_utf16().chain([0]).collect();
    let pic = if picture.is_empty() { PCWSTR::null() } else { PCWSTR(pic.as_ptr()) };
    let mut buf = [0u16; 128];
    // a null locale name is the user's own; a picture and a flag cannot go together
    let n = unsafe {
        if date {
            GetDateFormatEx(PCWSTR::null(), if picture.is_empty() { DATE_SHORTDATE } else { ENUM_DATE_FORMATS_FLAGS(0) }, Some(t), pic, Some(&mut buf), PCWSTR::null())
        } else {
            GetTimeFormatEx(PCWSTR::null(), TIME_NOSECONDS, Some(t), pic, Some(&mut buf))
        }
    };
    (n > 1).then(|| String::from_utf16_lossy(&buf[..n as usize - 1]))
}

/// The placeholders filled in with what is given; the clipboard is read only when asked for.
fn fill(text: &str, date: &str, time: &str, day: &str, clip: impl FnOnce() -> String) -> (String, usize) {
    let mut s = text.replace("{datetime}", &format!("{date} {time}")).replace("{date}", date).replace("{time}", time).replace("{day}", day);
    if s.contains("{clipboard}") {
        s = s.replace("{clipboard}", &clip());
    }
    match s.find("{cursor}") {
        Some(i) => {
            let back = s[i + 8..].chars().filter(|c| *c != '\r').count();
            (s.replacen("{cursor}", "", 1), back)
        }
        None => (s, 0),
    }
}

/* ---------- typing into the focused app ---------- */

fn vk(k: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 } },
    }
}
fn uni(c: u16, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0), wScan: c, dwFlags: if up { KEYEVENTF_UNICODE | KEYEVENTF_KEYUP } else { KEYEVENTF_UNICODE }, time: 0, dwExtraInfo: 0 },
        },
    }
}
fn send(v: &[INPUT]) {
    for chunk in v.chunks(64) {
        unsafe { SendInput(chunk, std::mem::size_of::<INPUT>() as i32) };
    }
}

fn backspace(n: usize) {
    let v: Vec<INPUT> = (0..n).flat_map(|_| [vk(VK_BACK, false), vk(VK_BACK, true)]).collect();
    send(&v);
}

/// Puts text into whatever app has focus. A short line is typed, each character as a Unicode key
/// event, so Turkish letters and emoji arrive intact whatever the keyboard layout is. Several
/// lines or a long text are pasted instead: typed, an editor's auto-indent and bracket closing
/// changed them line by line (VS Code indented every line twice), and a long one came slowly.
pub fn insert(raw: &str) {
    let (text, back) = expand(raw);
    if pastes(&text) && paste(&text) {
        type_keys("", back);
    } else {
        type_keys(&text, back);
    }
}

fn pastes(text: &str) -> bool {
    text.contains('\n') || text.chars().count() > 200
}

/// Pastes text into the app in front and puts the clipboard back as it was. Kept out of the
/// clipboard history and Win+V. False when the clipboard could not be had.
pub fn paste(text: &str) -> bool {
    let before = crate::clipboard::Saved::take();
    crate::clipboard::quiet(1500);
    // the line breaks Windows apps expect on the clipboard; a bare \n ran lines together in some
    let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
    if !set_clipboard_passing(&text) {
        if let Some(b) = before {
            b.put_back();
        }
        return false;
    }
    crate::fg::send_paste();
    // the app reads the clipboard when the keys arrive; give it that moment before putting it back
    std::thread::sleep(std::time::Duration::from_millis(400));
    // a program that is busy has not come to the keys yet: put back too soon, it would paste what was there before
    let t0 = std::time::Instant::now();
    unsafe {
        use windows::Win32::Foundation::{LPARAM, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, SMTO_NORMAL, WM_NULL};
        SendMessageTimeoutW(crate::fg::front_now(), WM_NULL, WPARAM(0), LPARAM(0), SMTO_NORMAL, 4000, None);
    }
    if t0.elapsed().as_millis() > 40 {
        std::thread::sleep(std::time::Duration::from_millis(400));
    }
    if let Some(b) = before {
        b.put_back();
    }
    true
}

/// Types text exactly as given (no placeholders), for dictation and the agent.
pub fn type_plain(text: &str) {
    // MoonAgent writing several lines into an editor: pasted, for the same reason as a snippet
    if !(pastes(text) && paste(text)) {
        type_keys(text, 0);
    }
}

fn type_keys(text: &str, back: usize) {
    let mut v = Vec::new();
    for c in text.chars() {
        match c {
            '\r' => {}
            '\n' => v.extend([vk(VK_RETURN, false), vk(VK_RETURN, true)]),
            '\t' => v.extend([vk(VK_TAB, false), vk(VK_TAB, true)]),
            _ => {
                let mut b = [0u16; 2];
                for u in c.encode_utf16(&mut b).iter() {
                    v.push(uni(*u, false));
                    v.push(uni(*u, true));
                }
            }
        }
    }
    for _ in 0..back {
        v.extend([vk(VK_LEFT, false), vk(VK_LEFT, true)]);
    }
    send(&v);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn several_lines_or_a_long_text_are_pasted_a_short_line_typed() {
        assert!(!pastes("Best regards, Ada"));
        assert!(!pastes(&"a".repeat(200)));
        assert!(pastes("Hi,\n\nthanks!"));
        assert!(pastes(&"ç".repeat(201)));
    }

    #[test]
    fn placeholders_are_filled_and_the_caret_goes_where_cursor_was() {
        let (s, back) = fill("{day}, {date} {time}\nDear {cursor}!", "10.12.2026", "14:05", "Çarşamba", || unreachable!());
        assert_eq!((s.as_str(), back), ("Çarşamba, 10.12.2026 14:05\nDear !", 1));
        assert_eq!(fill("At {datetime}: {clipboard}", "12/10/2026", "2:05 PM", "Wednesday", || "copied".into()).0, "At 12/10/2026 2:05 PM: copied");
    }

    /// The region setting writes the pieces; none comes back empty.
    #[test]
    fn the_date_time_and_day_are_written_by_windows() {
        let t = unsafe { GetLocalTime() };
        for (date, pic) in [(true, ""), (false, ""), (true, "dddd")] {
            assert!(local(&t, date, pic).is_some_and(|s| !s.trim().is_empty()), "{date} {pic}");
        }
    }
}

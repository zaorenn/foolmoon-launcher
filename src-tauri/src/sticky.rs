//! Yapışık not: a note left on a page, a whole site, a file or a program. It shows itself as a small paper when that comes to the
//! front and goes when it leaves. Kept sealed on this PC.
//!
//! One thread looks at the window in front twice a second, and only while there is a note at all; the browser's address is read only
//! while a note hangs on a page or a site.

use crate::page::Page;
use crate::snap::paper::{self, At, Cut, Say, Told};
use crate::tools::t;
use crate::Lock;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// One page, by its address without what follows a #.
    Page,
    Site,
    /// A file or folder, by its whole path; seen by its name on a title bar.
    File,
    /// A program, by the name of its file.
    App,
}

/// What a note is stuck to.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Spot {
    pub kind: Kind,
    pub key: String,
    /// As it is called to the user.
    pub name: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Sticky {
    #[serde(default)]
    pub id: String,
    pub on: Spot,
    pub text: String,
    #[serde(default)]
    pub made: u64,
}

static ALL: Mutex<Option<Vec<Sticky>>> = Mutex::new(None);
static RUNS: AtomicBool = AtomicBool::new(false);

fn file() -> PathBuf {
    crate::store::dir().join("sticky.json")
}
fn with<R>(f: impl FnOnce(&mut Vec<Sticky>) -> R) -> R {
    let mut g = ALL.guard();
    f(g.get_or_insert_with(|| crate::store::parse(&file(), crate::vault::read(&file())).unwrap_or_default()))
}
fn keep() {
    let bytes = with(|l| serde_json::to_vec(l).unwrap_or_default());
    if let Err(e) = crate::vault::write(&file(), &bytes) {
        crate::logs::write("foolmoon", &format!("sticky.json: {e}"));
    }
    crate::moon::emit("sticky", serde_json::Value::Null);
}
pub fn resave() {
    if file().exists() {
        keep();
    }
}

/* ---------- where one is ---------- */

/// An address as a note is found by: no "www.", no #part, no slash at the end. Pure.
fn page_key(url: &str) -> String {
    let u = url.split('#').next().unwrap_or_default();
    let u = u.split_once("://").map_or(u, |x| x.1);
    u.trim_start_matches("www.").trim_end_matches('/').to_string()
}

/// The window in front.
#[derive(Clone, Debug, Default)]
struct Here {
    exe: String,
    title: String,
    page: Option<Page>,
}

fn base(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or_default().to_string()
}

/// Whether `name` stands in `title` as words of its own ("rapor.docx" in "rapor.docx - Word", not in "eski-rapor.docx"). Pure.
pub(crate) fn says(title: &str, name: &str) -> bool {
    let (t, n) = (crate::text::fold(title), crate::text::fold(name));
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    !n.is_empty()
        && t.match_indices(&n).any(|(i, _)| {
            let (before, after) = (&t[..i], &t[i + n.len()..]);
            // "eski-rapor.docx" and "rapor.docx.bak" are others; "rapor.docx - Word" and "*rapor.docx" are it
            let glued = before.ends_with(['-', '.']) || part(before.chars().next_back());
            let goes_on = part(after.chars().next()) || after.strip_prefix(['.', '-']).is_some_and(|a| part(a.chars().next()));
            !glued && !goes_on
        })
}

fn fits(on: &Spot, h: &Here) -> bool {
    match on.kind {
        Kind::App => base(&h.exe).eq_ignore_ascii_case(&on.key),
        Kind::Site => h.page.as_ref().is_some_and(|p| p.site() == on.key),
        Kind::Page => h.page.as_ref().is_some_and(|p| page_key(&p.url) == on.key),
        Kind::File => {
            let name = base(&on.key);
            // Windows may hide the ending of a name; a short name without it says too little
            let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            says(&h.title, &name) || (stem != name && stem.chars().count() > 3 && !crate::page::is_one(&h.exe) && says(&h.title, &stem))
        }
    }
}

fn title_of(h: HWND) -> String {
    let mut b = [0u16; 400];
    let n = unsafe { GetWindowTextW(h, &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}

fn look(h: HWND, page: bool) -> Here {
    let exe = crate::procs::exe_of_window(h).unwrap_or_default();
    let title = title_of(h);
    let page = if page { crate::page::of(h.0 as isize, &exe, &title) } else { None };
    Here { exe, title, page }
}

/// What a note can be stuck to, at the window the user came from.
fn spots(h: &Here) -> Vec<Spot> {
    let mut out = Vec::new();
    if let Some(p) = &h.page {
        let site = p.site();
        out.push(Spot { kind: Kind::Page, key: page_key(&p.url), name: if p.title.is_empty() { site.clone() } else { p.title.clone() } });
        out.push(Spot { kind: Kind::Site, key: site.clone(), name: site });
    }
    if !h.exe.is_empty() {
        out.push(Spot { kind: Kind::App, key: base(&h.exe).to_lowercase(), name: crate::procs::app_name(&h.exe) });
    }
    out
}

/* ---------- the papers ---------- */

/// Begins to watch, when there is something to watch for and nobody does yet.
pub fn start() {
    if with(|l| l.is_empty()) || RUNS.swap(true, SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        watch();
        RUNS.store(false, SeqCst);
        // (one that was written while the last look was taken)
        start();
    });
}

fn watch() {
    let mut up: HashMap<String, (Sticky, Arc<Told>)> = HashMap::new();
    // put away by hand: it comes again the next time one is there
    let shut: Arc<Mutex<HashSet<String>>> = Arc::default();
    let (mut last, mut read) = ((0isize, String::new()), Instant::now());
    loop {
        let all = with(|l| l.clone());
        if !crate::fg::ours_in_front() {
            let h = crate::fg::front_now();
            let now = (h.0 as isize, title_of(h));
            let paged = all.iter().any(|s| matches!(s.on.kind, Kind::Page | Kind::Site));
            let changed = now != last;
            // (a page may change its address and keep its title)
            let again = paged && read.elapsed() > Duration::from_secs(3);
            if changed || again || all.iter().any(|s| up.get(&s.id).is_none_or(|u| u.0 != *s)) {
                (last, read) = (now, Instant::now());
                let here = look(h, paged);
                let fit: Vec<&Sticky> = all.iter().filter(|s| fits(&s.on, &here)).collect();
                shut.guard().retain(|id| fit.iter().any(|s| s.id == *id));
                up.retain(|id, (was, told)| {
                    let stays = fit.iter().any(|s| s.id == *id && *s == was);
                    if !stays {
                        told.away();
                    }
                    stays
                });
                for s in fit {
                    if !up.contains_key(&s.id) && !shut.guard().contains(&s.id) {
                        up.insert(s.id.clone(), (s.clone(), stick(s, h, up.len() as i32, shut.clone())));
                    }
                }
            }
        }
        if all.is_empty() {
            up.values().for_each(|u| u.1.away());
            return;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
}

/// Puts one up at the right edge of a window, the next ones a little lower.
fn stick(s: &Sticky, h: HWND, n: i32, shut: Arc<Mutex<HashSet<String>>>) -> Arc<Told> {
    let told = Told::new(Say { head: s.on.name.clone(), text: s.text.clone(), ..Default::default() });
    let (r, id, mine) = (crate::wm::frame(h), s.id.clone(), told.clone());
    std::thread::spawn(move || {
        let cut = Cut { wide: 250., rows: 0, size: 14., buttons: &[paper::TRASH, paper::CLOSE], beat: 250 };
        let mut gone = false;
        paper::show(mine, cut, At::Right(r.right - 24, r.top + 110 + n * 120), |b| {
            gone = b == 0;
            true
        });
        shut.guard().insert(id.clone());
        if gone {
            drop_one(&id);
        }
    });
    told
}

fn drop_one(id: &str) {
    with(|l| l.retain(|s| s.id != id));
    keep();
}

/* ---------- for the launcher ---------- */

async fn off<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Result<R, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

/// Where the user came from, and what is stuck already.
#[tauri::command]
pub async fn sticky_look() -> Result<(Vec<Spot>, Vec<Sticky>), String> {
    off(|| {
        let here = crate::fg::prev().map(|h| look(h, true)).unwrap_or_default();
        (spots(&here), with(|l| l.iter().rev().cloned().collect()))
    })
    .await
}

/// A file as a place for a note; without a path the user picks one.
#[tauri::command]
pub async fn sticky_file(window: tauri::WebviewWindow, path: Option<String>) -> Result<Option<Spot>, String> {
    let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    off(move || {
        let p = path.or_else(|| crate::dialog::pick_files(owner, &t("Notun yapışacağı dosya", "The file the note is for")).into_iter().next())?;
        Some(Spot { kind: Kind::File, name: base(&p), key: p })
    })
    .await
}

/// A new one without an id, or the one it has written again; an empty text takes it off.
#[tauri::command]
pub fn sticky_save(mut note: Sticky) -> Result<(), String> {
    note.text = note.text.trim().chars().take(1200).collect();
    if note.on.key.is_empty() {
        return Err(t("Not için bir yer seç.", "Choose a place for the note."));
    }
    with(|l| {
        let was = l.iter().position(|s| !note.id.is_empty() && s.id == note.id);
        match was {
            Some(i) if note.text.is_empty() => drop(l.remove(i)),
            Some(i) => l[i].text = note.text,
            None if !note.text.is_empty() => {
                let now = crate::notes::now();
                l.push(Sticky { id: format!("{now:x}"), made: now, ..note });
            }
            None => {}
        }
    });
    keep();
    start();
    Ok(())
}

pub fn init(app: AppHandle) {
    std::thread::spawn(move || {
        start();
        let _ = app.emit("sticky", ());
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(kind: Kind, key: &str) -> Spot {
        Spot { kind, key: key.into(), name: key.into() }
    }
    fn at(exe: &str, title: &str, url: &str) -> Here {
        Here { exe: format!("C:\\Apps\\{exe}"), title: title.into(), page: (!url.is_empty()).then(|| Page { url: url.into(), title: title.into() }) }
    }

    #[test]
    fn a_note_shows_where_it_was_stuck_and_nowhere_else() {
        let yt = at("chrome.exe", "Bir video - Google Chrome", "https://www.youtube.com/watch?v=abc#t=5");
        assert!(fits(&on(Kind::Page, "youtube.com/watch?v=abc"), &yt) && fits(&on(Kind::Site, "youtube.com"), &yt));
        assert!(!fits(&on(Kind::Page, "youtube.com/watch?v=abd"), &yt) && !fits(&on(Kind::Site, "tube.com"), &yt));
        let s = spots(&yt);
        assert!(s.iter().all(|s| fits(s, &yt)) && s.len() == 3, "{s:?}");
        let word = at("WINWORD.EXE", "Ödev.docx - Word", "");
        assert!(fits(&on(Kind::File, "D:\\Okul\\ödev.docx"), &word) && fits(&on(Kind::App, "winword.exe"), &word));
        assert!(fits(&on(Kind::File, "D:\\Okul\\ödev.docx"), &at("WINWORD.EXE", "Ödev  -  Compatibility Mode", "")));
        for other in ["eski-Ödev.docx - Word", "Ödevim.docx - Word", "Ödev.docx.bak - Not Defteri", ""] {
            assert!(!fits(&on(Kind::File, "D:\\Okul\\ödev.docx"), &at("x.exe", other, "")), "{other}");
        }
        // a page that is called like the file is not the file
        assert!(!fits(&on(Kind::File, "D:\\notlar.txt"), &at("chrome.exe", "Notlar - Google Chrome", "https://a.test/")));
    }

    #[test]
    fn one_page_has_one_address() {
        for a in ["https://www.a.test/x/", "http://a.test/x#y", "a.test/x"] {
            assert_eq!(page_key(a), "a.test/x");
        }
    }
}

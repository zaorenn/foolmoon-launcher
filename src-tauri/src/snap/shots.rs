//! The screenshots on this PC, whoever took them: the folder Windows keeps them in, with the words
//! on each picture next to it, so a screenshot can be found by what it says.
//!
//! The words are read here, with Windows' own recognition, and only while the list is open; they
//! are kept sealed for this Windows account like the clipboard history (vault.rs). Deleted
//! pictures go to the Recycle Bin.

use super::{read, t};
use crate::Lock;
use foolmoon_core::paint::{Pic, Rect};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;
use tauri::{AppHandle, Emitter};

/// What is known of one picture, as long as the file is still the same.
#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Note {
    time: u64,
    size: u64,
    w: u32,
    h: u32,
    app: String,
    /// The words on it; `None` while nobody has read them.
    text: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Shot {
    pub path: String,
    pub name: String,
    pub time: u64,
    pub size: u64,
    pub w: u32,
    pub h: u32,
    pub app: String,
    pub text: String,
    /// Its words have been read (there may be none).
    pub read: bool,
}

static NOTES: Mutex<Option<HashMap<String, Note>>> = Mutex::new(None);
static OPEN: AtomicBool = AtomicBool::new(false);
static WORKING: AtomicBool = AtomicBool::new(false);
/// A picture larger than this is left unread: it is a photo or a whole page, not a screen.
const LARGEST: u64 = 40_000_000;

/// Where Windows keeps screenshots, wherever the user has moved it.
pub fn folder() -> PathBuf {
    if cfg!(test) {
        return crate::store::dir().join("shots");
    }
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Screenshots, SHGetKnownFolderPath, KF_FLAG_CREATE};
    unsafe {
        if let Ok(p) = SHGetKnownFolderPath(&FOLDERID_Screenshots, KF_FLAG_CREATE, None) {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            if !s.is_empty() {
                return s.into();
            }
        }
    }
    crate::tools::pictures().join("Screenshots")
}
fn folders() -> [PathBuf; 2] {
    // what Lens put on the shelf is in the second
    [folder(), crate::tools::pictures().join("FoolMoon")]
}
fn file() -> PathBuf {
    crate::store::dir().join("shots.json")
}
fn with<R>(f: impl FnOnce(&mut HashMap<String, Note>) -> R) -> R {
    let mut g = NOTES.guard();
    f(g.get_or_insert_with(|| crate::store::parse(&file(), crate::vault::read(&file())).unwrap_or_default()))
}
fn save() {
    let bytes = with(|n| serde_json::to_vec(n)).unwrap_or_default();
    let _ = crate::vault::write(&file(), &bytes);
}
fn key(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}

/// Only pictures in the two folders: a path from the window cannot reach any other file.
pub fn ours(path: &str) -> Result<PathBuf, String> {
    let gone = || t("Bu resim artık yok.", "That picture is gone.");
    let p = std::fs::canonicalize(path).map_err(|_| gone())?;
    let fine = folders().iter().filter_map(|d| std::fs::canonicalize(d).ok()).any(|d| p.parent() == Some(&d)) && picture(&p);
    // back without the \\?\ that other programs do not understand
    fine.then(|| PathBuf::from(p.to_string_lossy().trim_start_matches(r"\\?\").to_string())).ok_or_else(gone)
}
fn picture(p: &Path) -> bool {
    p.extension().is_some_and(|e| matches!(e.to_string_lossy().to_lowercase().as_str(), "png" | "jpg" | "jpeg" | "webp" | "bmp"))
}

/// Every screenshot, newest first.
pub fn list() -> Vec<Shot> {
    let mut out = Vec::new();
    for d in folders() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            let Some(m) = e.metadata().ok().filter(|m| m.is_file() && picture(&p)) else { continue };
            let time = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
            let known = with(|n| n.get(&key(&p)).filter(|n| n.time == time && n.size == m.len()).cloned());
            let n = known.unwrap_or_else(|| {
                let (w, h) = image::image_dimensions(&p).unwrap_or_default();
                let n = Note { time, size: m.len(), w, h, ..Default::default() };
                with(|all| all.insert(key(&p), n.clone()));
                n
            });
            out.push(Shot { name: p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), path: p.to_string_lossy().into_owned(), time, size: m.len(), w: n.w, h: n.h, app: n.app, read: n.text.is_some(), text: n.text.unwrap_or_default() });
        }
    }
    out.sort_by_key(|s| std::cmp::Reverse(s.time));
    // what is not there any more need not be remembered
    let here: std::collections::HashSet<String> = out.iter().map(|s| s.path.to_lowercase()).collect();
    with(|n| n.retain(|k, _| here.contains(k)));
    out
}

/// A picture from the disk as the painter and the recognition take it.
pub fn load(p: &Path) -> Option<Pic> {
    let img = image::ImageReader::open(p).ok()?.with_guessed_format().ok()?.decode().ok()?.into_rgba8();
    let px = img.pixels().map(|c| 0xFF00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32).collect();
    Some(Pic { w: img.width() as i32, h: img.height() as i32, px })
}

/// The words on a picture, in the order they are read.
pub fn words(pic: &Pic) -> Result<String, String> {
    let mut all = Vec::new();
    for (a, b) in bands(pic) {
        let part = pic.crop(&Rect::new(0., a as f32, pic.w as f32, (b - a) as f32)).ok_or("empty")?;
        all.push(whole(&read::read(&part, || true, |_| {})?));
    }
    Ok(all.join("\n"))
}
/// A picture longer than Windows reads at once, in parts that end where nothing is written.
fn bands(pic: &Pic) -> Vec<(usize, usize)> {
    const PART: usize = 2000;
    let (w, h) = (pic.w as usize, pic.h as usize);
    let (mut out, mut a) = (Vec::new(), 0);
    while h - a > PART + 400 {
        let clear = |y: &usize| { let r = &pic.px[y * w..(y + 1) * w]; r.iter().all(|c| *c == r[0]) };
        let b = (a + PART - 300..a + PART).rev().find(clear).unwrap_or(a + PART);
        out.push((a, b));
        a = b;
    }
    out.push((a, h));
    out
}
fn whole(page: &read::Page) -> String {
    page.text(&(0..page.words.len()).collect::<Vec<_>>(), false)
}

/// Remembers a picture just taken, with the words on it.
pub fn note(p: &Path, pic: &Pic, app: &str) {
    let Ok(m) = std::fs::metadata(p) else { return };
    let time = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
    let text = words(pic).ok();
    with(|n| n.insert(key(p), Note { time, size: m.len(), w: pic.w as u32, h: pic.h as u32, app: app.into(), text }));
    save();
}

/// Reads the pictures nobody has read yet, newest first, at the lowest priority and only while the
/// list is open.
pub fn watch(app: &AppHandle, open: bool) {
    OPEN.store(open, Ordering::Release);
    if !open {
        return;
    }
    let Some(taken) = crate::Taken::take(&WORKING) else { return };
    let app = app.clone();
    let _ = std::thread::Builder::new().name("foolmoon-shots".into()).spawn(move || {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
        }
        let _com = crate::com::Com::mta();
        let mut done = 0;
        for s in list().into_iter().filter(|s| !s.read && s.w as u64 * (s.h as u64) < LARGEST) {
            if !OPEN.load(Ordering::Acquire) {
                break;
            }
            let p = PathBuf::from(&s.path);
            // a picture that cannot be read is not tried again and again
            let text = load(&p).and_then(|pic| read::read_lightly(&pic).ok()).map(|p| whole(&p)).unwrap_or_default();
            with(|n| {
                if let Some(n) = n.get_mut(&key(&p)) {
                    n.text = Some(text);
                }
            });
            done += 1;
            if done % 8 == 0 {
                let _ = app.emit("shots-changed", ());
            }
        }
        if done > 0 {
            save();
            let _ = app.emit("shots-changed", ());
        }
        drop(taken);
    });
}

/// To the Recycle Bin, and out of the list.
pub fn forget(app: &AppHandle, p: &Path) -> Result<(), String> {
    let r = crate::files::trash(&p.to_string_lossy());
    match &r {
        Ok(()) => {
            with(|n| n.remove(&key(p)));
            save();
        }
        Err(e) => crate::logs::write("capture", &format!("delete: {e}")),
    }
    let _ = app.emit("shots-changed", ());
    r.map_err(|e| crate::tools::t(&format!("Silinemedi: {e}"), &format!("Couldn't delete it: {e}")))
}

/// As a PNG, packed for speed rather than for the last kilobyte.
pub fn encode(pic: &Pic) -> Option<Vec<u8>> {
    let rgb: Vec<u8> = pic.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8]).collect();
    let mut out = Vec::with_capacity(rgb.len() / 4);
    let mut e = png::Encoder::new(&mut out, pic.w as u32, pic.h as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.set_compression(png::Compression::Fast);
    let mut w = e.write_header().ok()?;
    w.write_image_data(&rgb).ok()?;
    w.finish().ok()?;
    Some(out)
}

/// A name that says what it is of and when: "Chrome 2026-12-17 02.14.33.png".
pub fn name(app: &str) -> String {
    let n = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let app: String = app.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c) && !c.is_control()).take(40).collect();
    let app = app.trim().trim_end_matches('.');
    let what = if app.is_empty() { t("Ekran", "Screen") } else { app.to_string() };
    format!("{what} {:04}-{:02}-{:02} {:02}.{:02}.{:02}.png", n.wYear, n.wMonth, n.wDay, n.wHour, n.wMinute, n.wSecond)
}

/// `dir\name`, or with a number behind it when that is taken.
pub fn free(dir: &Path, name: &str) -> PathBuf {
    let p = dir.join(name);
    let (stem, ext) = name.rsplit_once('.').unwrap_or((name, "png"));
    if !p.exists() {
        return p;
    }
    (2..1000).map(|i| dir.join(format!("{stem} ({i}).{ext}"))).find(|p| !p.exists()).unwrap_or(p)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_kept_listed_and_only_found_in_its_own_folder() {
        let dir = folder();
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut pic = Pic::new(64, 40);
        pic.px.iter_mut().enumerate().for_each(|(i, p)| *p = 0xFF00_0000 | (i as u32 * 97));
        let bytes = encode(&pic).unwrap();
        let p = free(&dir, "Chrome 1.png");
        std::fs::write(&p, &bytes).unwrap();
        assert_eq!(free(&dir, "Chrome 1.png"), dir.join("Chrome 1 (2).png"));
        assert_eq!(load(&p).unwrap(), pic, "what was saved comes back pixel for pixel");
        std::fs::write(dir.join("notes.txt"), "no picture").unwrap();
        let l = list();
        let s = l.iter().find(|s| s.name == "Chrome 1").unwrap();
        assert_eq!((s.w, s.h, s.read), (64, 40, false));
        assert!(!l.iter().any(|s| s.name == "notes"));
        // the folder may be known by its short name (RUNNER~1)
        assert_eq!(std::fs::canonicalize(ours(&s.path).unwrap()).unwrap(), std::fs::canonicalize(&p).unwrap());
        assert!(ours(&dir.join("notes.txt").to_string_lossy()).is_err());
        assert!(ours(&dir.join(r"..\..\x.png").to_string_lossy()).is_err());
        assert!(ours(r"C:\Windows\win.ini").is_err());
    }

    #[test]
    fn names_say_what_and_when_and_can_be_written() {
        let n = name("a/b: \"c\"?.");
        assert!(n.starts_with("ab c ") && n.ends_with(".png") && n.len() == "ab c 2026-12-17 02.14.33.png".len(), "{n}");
        assert!(name("").starts_with(&t("Ekran", "Screen")));
    }

    #[test]
    fn a_long_picture_is_read_in_parts_that_cut_no_line() {
        // lines of 30 rows with 10 empty ones between them
        let pic = Pic { w: 50, h: 7000, px: (0..50 * 7000).map(|i| if i / 50 % 40 < 30 && i % 3 == 0 { 0xFF00_0000 } else { 0xFFFF_FFFF }).collect() };
        let all = bands(&pic);
        assert!(all.len() > 2 && all[0].0 == 0 && all.last().unwrap().1 == 7000);
        assert!(all.windows(2).all(|p| p[0].1 == p[1].0 && p[0].1 % 40 >= 30), "{all:?}");
        assert_eq!(bands(&Pic { w: 50, h: 1080, px: vec![0; 50 * 1080] }), [(0, 1080)]);
    }
}

//! Taking things from the screen: a part of it, a window, words that cannot be selected, a colour.
//! What Windows does with Win+Shift+S, but there at once, without a page or another program, and
//! without any model: Windows' own text recognition reads the words, on this PC.
//!
//! | file | what |
//! |---|---|
//! | `over.rs` | the window over every screen, and the copy of the screens on it |
//! | `scene.rs` | what the pointer and the keys do there, and how it is painted |
//! | `read.rs` | words in the order they are read, and picking them |
//! | `hush.rs` | what on a picture had better not be shared |
//! | `card.rs` | what stays afterwards: the card, a pinned picture, a word that it was copied |
//! | `shots.rs` | the screenshots on this PC, found by what is written on them |

mod card;
mod hush;
mod letters;
mod over;
pub mod read;
mod scene;
pub mod shots;
mod signs;

use crate::Lock;
use foolmoon_core::paint::Pic;
use foolmoon_core::Color;
pub use over::key;
use scene::Mode;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub(crate) fn t(tr: &str, en: &str) -> String {
    if crate::tools::tr() { tr.into() } else { en.into() }
}

/// "snap", "snap:text", "snap:color" or "snap:full", from a key, a command or a voice command.
pub fn start(app: &AppHandle, cmd: &str) {
    let app = app.clone();
    let cmd = cmd.to_string();
    let _ = std::thread::Builder::new().name("foolmoon-capture".into()).spawn(move || run(&app, &cmd));
}

/// From the launcher's own list: the launcher goes first, so it is not in the picture.
#[tauri::command]
pub async fn snap_start(app: AppHandle, cmd: String) {
    if let Some(l) = app.get_webview_window("launcher").filter(|w| w.is_visible().unwrap_or(false)) {
        let _ = app.run_on_main_thread(move || crate::hide_launcher(&l));
        // its fade has to be over before the picture is taken
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    start(&app, &cmd);
}

fn run(app: &AppHandle, cmd: &str) {
    let mode = match cmd {
        "snap:full" => {
            let mut p = windows::Win32::Foundation::POINT::default();
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
            }
            let all = over::monitors();
            let m = all.iter().map(|m| m.0).find(|r| p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom).or(all.first().map(|m| m.0));
            if let Some(pic) = m.and_then(|r| over::grab(r.left, r.top, r.right - r.left, r.bottom - r.top)) {
                taken(app, pic, "", (p.x, p.y));
            }
            return;
        }
        "snap:text" => Mode::Text,
        "snap:color" => Mode::Color,
        _ => Mode::Area,
    };
    match over::run(mode) {
        over::Got::Nothing => {}
        over::Got::Picture { pic, app: from, at } => {
            let mid = (at.0 + pic.w / 2, at.1 + pic.h / 2);
            taken(app, pic, &from, mid);
        }
        over::Got::Text(s, c) => {
            if crate::snippets::set_clipboard(&s) {
                said(if c.is_some() { s } else { t("Yazı kopyalandı", "The words are copied") }, c);
            } else {
                said(busy(), None);
            }
        }
        over::Got::Search(q) => {
            let _ = crate::shell::open(&crate::tools::search_url("", &q), "open");
        }
        over::Got::Open(l) => {
            let _ = crate::shell::open(&l, "open");
        }
    }
}

fn busy() -> String {
    t("Pano şu an kullanılamıyor", "The clipboard is busy right now")
}

/// A word next to the pointer, gone in a moment.
fn said(s: String, swatch: Option<Color>) {
    let mut p = windows::Win32::Foundation::POINT::default();
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
    }
    let theme = foolmoon_core::Theme::load().unwrap_or_default();
    let (_, k) = card::around((p.x, p.y));
    let face = card::Word::new(&s, swatch, theme.choice.resolve(), k);
    card::live(Box::new(face), card::Place::Near((p.x, p.y)), k, theme.motion != "full", |_, _| false);
}

/// The picture goes to the clipboard first, then the card comes up, and only then it is packed,
/// kept as a file, put into the clipboard history and read.
fn taken(app: &AppHandle, pic: Pic, from: &str, at: (i32, i32)) {
    let s = crate::settings::stored();
    let pic = Arc::new(pic);
    if !crate::clipboard::set_pic(&pic) {
        crate::logs::write("capture", "the clipboard was busy");
    }
    let file = Arc::new(OnceLock::new());
    if !s.snap_no_card {
        let (a, p, f, keep) = (app.clone(), pic.clone(), file.clone(), !s.snap_no_file);
        let _ = std::thread::Builder::new().name("foolmoon-card".into()).spawn(move || card::card(a, p, keep, f, at));
    }
    let Some(png) = shots::encode(&pic) else { return };
    let dir = if s.snap_no_file { passing() } else { shots::folder() };
    let _ = std::fs::create_dir_all(&dir);
    let path = shots::free(&dir, &shots::name(from));
    if let Err(e) = std::fs::write(&path, &png) {
        crate::logs::write("capture", &format!("{}: {e}", path.display()));
    } else {
        let _ = file.set(path.clone());
    }
    crate::clipboard::add_picture(png, pic.w as u32, pic.h as u32, from);
    if !s.snap_no_file {
        let _ = app.emit("shots-changed", ());
        let _com = crate::com::Com::mta();
        shots::note(&path, &pic, from);
        let _ = app.emit("shots-changed", ());
    }
}

/// Pictures that are not kept still have to be a file to be dragged; they go after a day.
fn passing() -> PathBuf {
    let d = std::env::temp_dir().join("FoolMoon").join("shots");
    for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
        let old = e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t > Duration::from_secs(86_400)));
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
    d
}

/// Reads the words on a picture and copies them.
fn words_of(pic: &Pic, _at: (i32, i32)) {
    let _com = crate::com::Com::mta();
    match shots::words(pic) {
        Ok(s) if s.trim().is_empty() => said(t("Resimde yazı yok", "There are no words on it"), None),
        Ok(s) if crate::snippets::set_clipboard(&s) => said(t("Resimdeki yazı kopyalandı", "Its words are copied"), None),
        Ok(_) => said(busy(), None),
        Err(e) => said(e, None),
    }
}

/// Keeps a picture on top of everything until it is put away. `at`: its middle on the desktop.
fn pin(pic: Arc<Pic>, at: Option<(i32, i32)>) {
    let _ = std::thread::Builder::new().name("foolmoon-pin".into()).spawn(move || {
        let at = at.unwrap_or_else(|| {
            let mut p = windows::Win32::Foundation::POINT::default();
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
            }
            (p.x, p.y)
        });
        let theme = foolmoon_core::Theme::load().unwrap_or_default();
        let (room, k) = card::around(at);
        let face = card::Pin::new(pic.clone(), theme.choice.resolve(), k, (room.w, room.h));
        let (w, h) = card::Face::size(&face);
        let r = foolmoon_core::paint::Rect::new(at.0 as f32 - w / 2., at.1 as f32 - h / 2., w, h).within(&room);
        card::live(Box::new(face), card::Place::At((r.x as i32, r.y as i32)), k, theme.motion != "full", |a, _| {
            if *a == card::Act::Copy {
                crate::clipboard::set_pic(&pic);
            }
            false
        });
    });
}

/* ---------- the list in the launcher ---------- */

/// The picture the list is opened for, and the one that is being drawn on.
static WISH: Mutex<Option<String>> = Mutex::new(None);
static MARK: Mutex<Option<String>> = Mutex::new(None);

/// Opens the list with this picture first.
fn show(app: &AppHandle, path: &str) {
    *WISH.guard() = Some(path.into());
    crate::run_command(app, "shots");
    let _ = app.emit("shots-wish", ());
}

/// Opens the window for drawing on a picture: as large as the picture, as far as the screen allows.
fn draw_on(app: &AppHandle, path: &std::path::Path) -> Result<(), String> {
    *MARK.guard() = Some(path.to_string_lossy().into_owned());
    if let Some(w) = app.get_webview_window("mark") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.emit("mark-open", ());
        return Ok(());
    }
    let (w, h) = image::image_dimensions(path).map_err(|e| e.to_string())?;
    let mut p = windows::Win32::Foundation::POINT::default();
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
    }
    let (room, k) = card::around((p.x, p.y));
    let (rw, rh) = ((room.w / k) as f64, (room.h / k) as f64);
    let size = ((w as f32 / k) as f64 + 84.).clamp(760., (rw * 0.9).max(760.));
    let tall = ((h as f32 / k) as f64 + 132.).clamp(460., (rh * 0.9).max(460.));
    let at = ((room.x / k) as f64 + (rw - size) / 2., (room.y / k) as f64 + (rh - tall) / 2.);
    use tauri::utils::config::WindowEffectsConfig;
    tauri::WebviewWindowBuilder::new(app, "mark", tauri::WebviewUrl::App("mark.html".into()))
        .title("FoolMoon")
        .inner_size(size, tall)
        .min_inner_size(700., 420.)
        .position(at.0, at.1.max((room.y / k) as f64))
        .theme(Some(tauri::Theme::Dark))
        .transparent(true)
        .effects(WindowEffectsConfig { effects: vec![crate::backdrop()], ..Default::default() })
        .build()
        .map(|w| {
            crate::style_frame(&w, 0x0024_1d2a, 0x001a_1618);
            let _ = w.set_focus();
        })
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn shot_mark(app: AppHandle, path: String) -> Result<(), String> {
    let p = shots::ours(&path)?;
    draw_on(&app, &p)
}
#[tauri::command]
pub fn mark_path() -> Option<String> {
    MARK.guard().clone()
}
#[tauri::command]
pub async fn mark_close(app: AppHandle) {
    if let Some(w) = app.get_webview_window("mark") {
        let _ = w.close();
    }
}

async fn off<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn shots_wish() -> Option<String> {
    WISH.guard().take()
}
#[tauri::command]
pub async fn shots_list() -> Result<Vec<shots::Shot>, String> {
    off(|| Ok(shots::list())).await
}
/// The list is open (its unread pictures are read), or closed again.
#[tauri::command]
pub async fn shots_watch(app: AppHandle, open: bool) {
    shots::watch(&app, open);
}
#[tauri::command]
pub async fn shot_thumb(path: String) -> Result<Option<String>, String> {
    off(move || {
        let p = shots::ours(&path)?;
        Ok(crate::icons::render_name(&p.to_string_lossy(), 256, false).map(|png| crate::icons::data_url(&png)))
    })
    .await
}
/// The picture as it is on the disk, to look at closely or to draw on.
#[tauri::command]
pub async fn shot_image(path: String) -> Result<tauri::ipc::Response, String> {
    off(move || std::fs::read(shots::ours(&path)?).map(tauri::ipc::Response::new).map_err(|e| e.to_string())).await
}
fn pic_at(path: &str) -> Result<Pic, String> {
    shots::load(&shots::ours(path)?).ok_or_else(|| t("Bu resim açılamadı.", "That picture couldn't be opened."))
}
#[tauri::command]
pub async fn shot_copy(path: String) -> Result<(), String> {
    off(move || crate::clipboard::set_pic(&pic_at(&path)?).then_some(()).ok_or_else(busy)).await
}
/// Into the app that was in front before the launcher.
#[tauri::command]
pub async fn shot_paste(app: AppHandle, path: String) -> Result<(), String> {
    off(move || crate::clipboard::set_pic(&pic_at(&path)?).then_some(()).ok_or_else(busy)).await?;
    crate::cmd::launcher::launcher_hide(app);
    crate::cmd::launcher::back_to_app().await;
    let _ = tauri::async_runtime::spawn_blocking(crate::fg::send_paste).await;
    Ok(())
}
/// Copies the words on it; how many lines there were.
#[tauri::command]
pub async fn shot_words(path: String) -> Result<usize, String> {
    off(move || {
        let _com = crate::com::Com::mta();
        let s = shots::words(&pic_at(&path)?)?;
        if s.trim().is_empty() {
            return Ok(0);
        }
        crate::snippets::set_clipboard(&s).then(|| s.lines().filter(|l| !l.trim().is_empty()).count()).ok_or_else(busy)
    })
    .await
}
/// Where something private is written on it: [x, y, w, h] in its own pixels.
#[tauri::command]
pub async fn shot_private(path: String) -> Result<Vec<[f32; 4]>, String> {
    off(move || {
        let _com = crate::com::Com::mta();
        let page = read::read(&pic_at(&path)?, || true, |_| ())?;
        Ok(hush::find(&page).iter().map(|r| [r.x, r.y, r.w, r.h]).collect())
    })
    .await
}
#[tauri::command]
pub async fn shot_pin(path: String) -> Result<(), String> {
    off(move || {
        pin(Arc::new(pic_at(&path)?), None);
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn shot_delete(app: AppHandle, path: String) -> Result<(), String> {
    off(move || {
        shots::forget(&app, &shots::ours(&path)?);
        Ok(())
    })
    .await
}
/// A picture that was drawn on: kept next to the one it was made from, and copied. The body is the
/// PNG, the header the name of the first one.
#[tauri::command]
pub async fn shot_save(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<String, String> {
    let from = request.headers().get("x-from").and_then(|h| h.to_str().ok()).map(percent).unwrap_or_default();
    let tauri::ipc::InvokeBody::Raw(png) = request.body().clone() else { return Err("no picture".into()) };
    off(move || {
        let img = image::load_from_memory_with_format(&png, image::ImageFormat::Png).map_err(|e| e.to_string())?.into_rgba8();
        let px = img.pixels().map(|c| 0xFF00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32).collect();
        let pic = Pic { w: img.width() as i32, h: img.height() as i32, px };
        crate::clipboard::set_pic(&pic);
        let old = shots::ours(&from)?;
        let stem = old.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let mark = t("çizimli", "marked");
        let name = if stem.contains(&format!(" - {mark}")) { format!("{stem}.png") } else { format!("{stem} - {mark}.png") };
        let path = shots::free(old.parent().unwrap_or(&shots::folder()), &name);
        std::fs::write(&path, shots::encode(&pic).ok_or("no picture")?).map_err(|e| e.to_string())?;
        let _com = crate::com::Com::mta();
        shots::note(&path, &pic, "");
        let _ = app.emit("shots-changed", ());
        Ok(path.to_string_lossy().into_owned())
    })
    .await
}
/// A header only holds plain letters: the rest comes as %C3%BC.
fn percent(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_name_comes_back_whole_from_a_header() {
        assert_eq!(super::percent("C:%5CEkran%20g%C3%B6r%C3%BCnt%C3%BCs%C3%BC%205%.png"), "C:\\Ekran görüntüsü 5%.png");
    }
}

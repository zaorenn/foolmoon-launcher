//! Lens: searching what is on the screen. The screen is frozen in a window laid over it; a part
//! drawn around is read with Windows' OCR, translated, searched for on the web, copied, put on the
//! notch's shelf as a picture, or handed to MoonAgent with a question.

use crate::computer::Shot;
use crate::Lock;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// The screen as it was when Lens opened, in screen pixels.
static SHOT: Mutex<Option<Shot>> = Mutex::new(None);

/// A part of the frozen screen, in its pixels.
#[derive(Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// The frozen screen for the Lens window to show.
#[derive(Serialize)]
pub struct Frozen {
    pub url: String,
    pub w: u32,
    pub h: u32,
}

fn t(tr: &str, en: &str) -> String {
    if crate::tools::tr() { tr.into() } else { en.into() }
}

/// Freezes the screen and lays Lens over it. The launcher goes first, so it is not in the picture.
pub fn open(app: &AppHandle) {
    if app.get_webview_window("lens").is_some_and(|w| w.is_visible().unwrap_or(false)) {
        return;
    }
    let a = app.clone();
    std::thread::spawn(move || {
        if let Some(l) = a.get_webview_window("launcher").filter(|w| w.is_visible().unwrap_or(false)) {
            let _ = a.run_on_main_thread(move || crate::hide_launcher(&l));
            // the window's fade has to finish before the picture is taken
            std::thread::sleep(Duration::from_millis(200));
        }
        // the screen the pointer is on, so Lens comes up where the user is looking
        let (x, y, sw, sh) = crate::computer::pointer_screen();
        let shot = match crate::computer::capture_rect(x, y, sw, sh) {
            Ok(s) => s,
            Err(e) => {
                crate::logs::write("foolmoon", &format!("lens: {e}"));
                return;
            }
        };
        let (w, h) = (shot.w, shot.h);
        *SHOT.guard() = Some(shot);
        let b = a.clone();
        let _ = a.run_on_main_thread(move || lay(&b, x, y, w, h));
    });
}

/// The Lens window over the whole screen at `x`,`y`, hidden until its page shows the picture
/// (lens_ready).
fn lay(app: &AppHandle, x: i32, y: i32, w: u32, h: u32) {
    let place = |win: &tauri::WebviewWindow| {
        // moved there first, so a screen with another scale is the one the size is set on
        let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
        let _ = win.set_size(tauri::PhysicalSize::new(w, h));
    };
    if let Some(win) = app.get_webview_window("lens") {
        place(&win);
        let _ = win.emit("lens-new", ());
        return;
    }
    let built = tauri::WebviewWindowBuilder::new(app, "lens", tauri::WebviewUrl::App("lens.html".into()))
        .title("FoolMoon Lens")
        .decorations(false)
        .resizable(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .shadow(false)
        .visible(false)
        .build();
    match built {
        Ok(win) => {
            crate::glass::no_window_to_switch_to(&win);
            place(&win)
        }
        Err(e) => crate::logs::write("foolmoon", &format!("lens window: {e}")),
    }
}

/// A JPEG of the whole frozen screen, sharp enough to read, for the window to show.
fn jpeg(s: &Shot) -> Result<String, String> {
    let mut rgb = image::RgbImage::new(s.w, s.h);
    for (i, p) in rgb.pixels_mut().enumerate() {
        let o = i * 4;
        *p = image::Rgb([s.bgra[o + 2], s.bgra[o + 1], s.bgra[o]]);
    }
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 90).encode_image(&rgb).map_err(|e| e.to_string())?;
    Ok(crate::icons::data_url_as("image/jpeg", &out))
}

fn png(s: &Shot) -> Result<Vec<u8>, String> {
    let mut rgba = image::RgbaImage::new(s.w, s.h);
    for (i, p) in rgba.pixels_mut().enumerate() {
        let o = i * 4;
        *p = image::Rgba([s.bgra[o + 2], s.bgra[o + 1], s.bgra[o], 255]);
    }
    let mut out = std::io::Cursor::new(Vec::new());
    rgba.write_to(&mut out, image::ImageFormat::Png).map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

/// The part of `s` inside `r`, kept inside the picture; None when it is too small to hold anything.
pub fn crop(s: &Shot, r: Rect) -> Option<Shot> {
    let x0 = r.x.max(0.0).floor() as u32;
    let y0 = r.y.max(0.0).floor() as u32;
    let x1 = ((r.x + r.w).min(s.w as f64).ceil() as u32).min(s.w);
    let y1 = ((r.y + r.h).min(s.h as f64).ceil() as u32).min(s.h);
    if x1 < x0 + 4 || y1 < y0 + 4 {
        return None;
    }
    let (w, h) = (x1 - x0, y1 - y0);
    let mut bgra = Vec::with_capacity((w * h * 4) as usize);
    for y in y0..y1 {
        let o = ((y * s.w + x0) * 4) as usize;
        bgra.extend_from_slice(&s.bgra[o..o + (w * 4) as usize]);
    }
    Some(Shot { w, h, bgra })
}

/// The text in a part of the screen, line by line. A small part is read at twice its size:
/// Windows' OCR misses small print otherwise.
pub(crate) fn read(s: &Shot) -> Result<String, String> {
    let grown;
    let s = if s.w.max(s.h) < 1200 {
        // the channels' order does not matter for resizing
        let img = image::RgbaImage::from_raw(s.w, s.h, s.bgra.clone()).ok_or("bad picture")?;
        let big = image::imageops::resize(&img, s.w * 2, s.h * 2, image::imageops::FilterType::CatmullRom);
        grown = Shot { w: big.width(), h: big.height(), bgra: big.into_raw() };
        &grown
    } else {
        s
    };
    let lines = crate::computer::ocr(s)?;
    Ok(lines.iter().map(|l| l.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("\n"))
}

fn no_text() -> String {
    t("Burada okunacak bir yazı bulamadım. MoonAgent’a sormayı dene.", "No text found here. Try asking MoonAgent about it.")
}

/// Where a picture put on the shelf is kept: Pictures\FoolMoon, named by when it was taken.
fn shelf_file() -> std::path::PathBuf {
    let dir = crate::tools::pictures().join("FoolMoon");
    let _ = std::fs::create_dir_all(&dir);
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    dir.join(format!("Lens {secs}.png"))
}

/// Translation into the app's language; text already in it goes into the other one.
fn translate_prompt() -> &'static str {
    if crate::tools::tr() {
        "Translate it into natural Turkish. If it is already Turkish, translate it into natural English. Give only the translation."
    } else {
        "Translate it into natural English. If it is already English, translate it into natural Turkish. Give only the translation."
    }
}

/// Puts Lens away and lets the frozen picture go. `back`: the app that was in front gets the
/// keyboard again (not after a search or a question, where the browser or the notch takes it).
fn close(app: &AppHandle, back: bool) {
    *SHOT.guard() = None;
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = a.get_webview_window("lens") {
            let _ = w.hide();
            crate::spare_memory(&w, true);
        }
        if back {
            crate::fg::restore();
        }
    });
}

/* ---------- commands ---------- */

#[tauri::command]
pub async fn lens_open(app: AppHandle) {
    open(&app);
}

/// The frozen screen, for the Lens window.
#[tauri::command]
pub async fn lens_shot() -> Result<Frozen, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let g = SHOT.guard();
        let s = g.as_ref().ok_or_else(|| t("Ekran görüntüsü yok.", "There is no picture of the screen."))?;
        Ok(Frozen { url: jpeg(s)?, w: s.w, h: s.h })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The page shows the picture: the window comes up over the screen.
#[tauri::command]
pub fn lens_ready(app: AppHandle) {
    if let Some(w) = app.get_webview_window("lens") {
        if let Ok(h) = w.hwnd() {
            crate::fg::remember(h.0 as isize);
        }
        crate::spare_memory(&w, false);
        let _ = w.show();
        // Windows lets a window in the background take the keyboard only this way; Esc and the
        // question box need it
        crate::force_foreground(&w);
    }
}

#[tauri::command]
pub fn lens_close(app: AppHandle) {
    close(&app, true);
}

/// Does `action` with the part `rect` of the frozen screen: "text" (copied), "translate",
/// "search", "copy" (the picture), "shelf" or "ask" (MoonAgent, with `ask` as the question).
/// Returns what to show: the text, the translation, or a short word on what was done.
#[tauri::command]
pub async fn lens_act(app: AppHandle, action: String, rect: Rect, ask: Option<String>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let part = {
            let g = SHOT.guard();
            g.as_ref().and_then(|s| crop(s, rect))
        };
        let part = part.ok_or_else(|| t("Önce bir yerin etrafını çiz.", "Draw around something first."))?;
        match action.as_str() {
            "text" => {
                let text = read(&part)?;
                if text.trim().is_empty() {
                    return Err(no_text());
                }
                crate::snippets::set_clipboard(&text);
                Ok(text)
            }
            "translate" => {
                let text = read(&part)?;
                if text.trim().is_empty() {
                    return Err(no_text());
                }
                crate::moon::rewrite("custom", &text, Some(translate_prompt()))
            }
            "search" => {
                let text = read(&part)?;
                let q = text.split_whitespace().collect::<Vec<_>>().join(" ");
                if q.is_empty() {
                    return Err(no_text());
                }
                let q: String = q.chars().take(300).collect();
                crate::shell::open(&crate::tools::search_url("", &q), "open")?;
                close(&app, false);
                Ok(String::new())
            }
            "copy" => {
                if !crate::clipboard::set_png(&png(&part)?) {
                    return Err(t("Pano şu an kullanılamıyor.", "The clipboard is busy right now."));
                }
                Ok(t("Resim panoya kopyalandı.", "The picture is on the clipboard."))
            }
            "shelf" => {
                let file = shelf_file();
                std::fs::write(&file, png(&part)?).map_err(|e| e.to_string())?;
                let path = file.to_string_lossy().to_string();
                crate::shelf::add(std::slice::from_ref(&path));
                let _ = app.emit("shelf-changed", ());
                Ok(path)
            }
            "ask" => {
                let url = crate::computer::jpeg_url(&part, 1280)?;
                let read = read(&part).unwrap_or_default();
                crate::moon::attach(url, read);
                let q = ask.map(|q| q.trim().to_string()).filter(|q| !q.is_empty()).unwrap_or_else(|| t("Bu ne? Kısaca anlat.", "What is this? Tell me briefly."));
                close(&app, false);
                let _ = app.emit("agent-ask", json!({"agent": crate::moon::ID, "text": q}));
                Ok(String::new())
            }
            _ => Err("unknown action".into()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(w: u32, h: u32) -> Shot {
        // each pixel holds its own x and y, so a crop shows where it came from
        let mut bgra = Vec::new();
        for y in 0..h {
            for x in 0..w {
                bgra.extend_from_slice(&[x as u8, y as u8, 0, 255]);
            }
        }
        Shot { w, h, bgra }
    }

    #[test]
    fn a_part_is_cut_from_where_it_was_drawn_and_kept_inside_the_screen() {
        let s = shot(40, 30);
        let c = crop(&s, Rect { x: 10.4, y: 5.0, w: 8.0, h: 6.0 }).unwrap();
        assert_eq!((c.w, c.h), (9, 6));
        assert_eq!(&c.bgra[..2], &[10, 5]);
        let last = c.bgra.len() - 4;
        assert_eq!(&c.bgra[last..last + 2], &[18, 10]);
        // drawn past the edges: only what is on the screen
        let c = crop(&s, Rect { x: -20.0, y: 25.0, w: 100.0, h: 100.0 }).unwrap();
        assert_eq!((c.w, c.h), (40, 5));
        assert_eq!(&c.bgra[..2], &[0, 25]);
        // a click, or a part off the screen, holds nothing
        assert!(crop(&s, Rect { x: 5.0, y: 5.0, w: 2.0, h: 2.0 }).is_none());
        assert!(crop(&s, Rect { x: 50.0, y: 5.0, w: 20.0, h: 20.0 }).is_none());
    }

    #[test]
    fn a_part_becomes_a_png_of_its_own_size() {
        let p = png(&crop(&shot(40, 30), Rect { x: 0.0, y: 0.0, w: 12.0, h: 7.0 }).unwrap()).unwrap();
        let img = image::load_from_memory(&p).unwrap();
        assert_eq!((img.width(), img.height()), (12, 7));
    }
}

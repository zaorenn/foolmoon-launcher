//! A look or a widget as a picture that carries itself: the card Settings draws, with the share code in the file and again
//! as a QR code on it. The file's own note is lost when a chat makes a smaller copy of the picture; the QR code is not.
//!
//! What comes out of a picture is a share code like one pasted by hand, and is checked like one (packs.rs, spec.ts).

use crate::packs::{b64_decode, b64url_decode, b64url_encode};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

const PACK: &str = "foolmoon://pack/";
const WIDGET: &str = "foolmoon://widget/";
/// What a phone's camera makes of the QR code: FoolMoon's page, which leaves alone what is behind the #.
const LINK: &str = "https://github.com/zaorenn/foolmoon-launcher#fm=";
/// The name of the note in the picture's file.
const NOTE: &[u8] = b"FoolMoon";
const MAX_JSON: u64 = 32 << 10;
const MAX_FILE: u64 = 40 << 20;
/// Small enough to be read from a picture a chat made worse.
const MAX_QR: usize = 121;

/// A share code in fewer letters: which kind it is, then its JSON packed. Pure.
fn squeeze(code: &str) -> Option<String> {
    let (kind, body) = if let Some(b) = code.strip_prefix(PACK) { ('l', b) } else { ('w', code.strip_prefix(WIDGET)?) };
    let json = b64url_decode(body.trim())?;
    let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(&json).ok()?;
    Some(format!("{kind}{}", b64url_encode(&z.finish().ok()?)))
}

/// The share code again. Pure.
fn unsqueeze(s: &str) -> Option<String> {
    let head = match s.chars().next()? {
        'l' => PACK,
        'w' => WIDGET,
        _ => return None,
    };
    let packed = b64url_decode(s.get(1..)?)?;
    let mut json = Vec::new();
    // (a few bytes can say "a million zeros")
    flate2::read::DeflateDecoder::new(&packed[..]).take(MAX_JSON + 1).read_to_end(&mut json).ok()?;
    (json.len() as u64 <= MAX_JSON && !json.is_empty()).then(|| format!("{head}{}", b64url_encode(&json)))
}

/// What a QR code or a note in the file says, as a share code. Pure.
fn meant(text: &str) -> Option<String> {
    let t = text.trim();
    if t.starts_with(PACK) || t.starts_with(WIDGET) {
        return Some(t.to_string());
    }
    unsqueeze(&t[t.find("#fm=")? + 4..])
}

fn rows(code: &str) -> Option<Vec<String>> {
    squares(&format!("{LINK}{}", squeeze(code)?))
}

/// A text as the rows of a QR code, 0s and 1s with the quiet zone; `None` when it is too much for one that is still read easily. Pure.
fn squares(text: &str) -> Option<Vec<String>> {
    use qrcode::{Color, EcLevel, QrCode};
    let q = QrCode::with_error_correction_level(text, EcLevel::L).ok()?;
    let w = q.width();
    if w > MAX_QR {
        return None;
    }
    let c = q.to_colors();
    let full = w + 8;
    Some((0..full).map(|y| (0..full).map(|x| if (4..w + 4).contains(&x) && (4..w + 4).contains(&y) && c[(y - 4) * w + x - 4] == Color::Dark { '1' } else { '0' }).collect()).collect())
}

/// The PNG with the code as a note of its own, right after its header. Pure.
fn with_note(png: &[u8], code: &str) -> Option<Vec<u8>> {
    // signature 8, then IHDR: length 4, name 4, data 13, checksum 4
    if png.len() < 33 || !png.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let mut body = b"tEXt".to_vec();
    body.extend_from_slice(NOTE);
    body.push(0);
    body.extend_from_slice(code.as_bytes());
    let mut out = Vec::with_capacity(png.len() + body.len() + 8);
    out.extend_from_slice(&png[..33]);
    out.extend_from_slice(&((body.len() - 4) as u32).to_be_bytes());
    out.extend_from_slice(&body);
    let mut crc = flate2::Crc::new();
    crc.update(&body);
    out.extend_from_slice(&crc.sum().to_be_bytes());
    out.extend_from_slice(&png[33..]);
    Some(out)
}

fn note_in(png: &[u8]) -> Option<String> {
    let mut at = 8;
    while png.starts_with(b"\x89PNG\r\n\x1a\n") && at + 12 <= png.len() {
        let len = u32::from_be_bytes(png[at..at + 4].try_into().ok()?) as usize;
        let data = png.get(at + 8..(at + 8).checked_add(len)?)?;
        if let Some(t) = data.strip_prefix(NOTE).and_then(|d| d.strip_prefix(&[0])).filter(|_| &png[at + 4..at + 8] == b"tEXt") {
            return meant(std::str::from_utf8(t).ok()?);
        }
        at += len + 12;
    }
    None
}

/// Every QR code in the picture that can be read.
pub fn codes(gray: &image::GrayImage) -> Vec<String> {
    let (w, h) = (gray.width() as usize, gray.height() as usize);
    let mut p = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| gray.as_raw()[y * w + x]);
    p.detect_grids().iter().filter_map(|g| g.decode().ok().map(|d| d.1)).collect()
}

/// The share code a picture carries.
fn code_in(bytes: &[u8]) -> Option<String> {
    if let Some(c) = note_in(bytes) {
        return Some(c);
    }
    let mut r = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut most = image::Limits::default();
    (most.max_image_width, most.max_image_height, most.max_alloc) = (Some(12_000), Some(12_000), Some(400 << 20));
    r.limits(most);
    let pic = r.decode().ok()?;
    let gray = pic.to_luma8();
    let (w, h) = gray.dimensions();
    let found = |g: &image::GrayImage| codes(g).iter().find_map(|t| meant(t));
    // a small copy: its squares are looked at larger, and at another size when they fall badly on the grid of points at the first
    let larger = |half: u32| image::imageops::resize(&gray, w * half / 2, h * half / 2, image::imageops::FilterType::CatmullRom);
    found(&gray).or_else(|| [4, 3, 6, 5].into_iter().filter(|half| w.max(h) * half <= 8800).find_map(|half| found(&larger(half))))
}

fn t(tr: &str, en: &str) -> String {
    if crate::tools::tr() { tr.into() } else { en.into() }
}

/// Pictures ▸ FoolMoon, wherever the user has moved Pictures.
fn folder() -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Pictures, KF_FLAG_CREATE, SHGetKnownFolderPath};
    let p = unsafe { SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_CREATE, None) }.ok()?;
    let s = unsafe { p.to_string() }.unwrap_or_default();
    unsafe { CoTaskMemFree(Some(p.0 as _)) };
    (!s.is_empty()).then(|| PathBuf::from(s).join("FoolMoon"))
}

/// A name for the file, without what Windows does not take, that is not there yet. Pure but for looking whether it is there.
fn free(dir: &Path, name: &str) -> PathBuf {
    let n: String = name.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).collect();
    let n = n.trim().trim_end_matches('.').chars().take(60).collect::<String>();
    let n = if n.is_empty() { "FoolMoon".into() } else { n };
    (1..).map(|i| dir.join(if i == 1 { format!("{n}.png") } else { format!("{n} {i}.png") })).find(|p| !p.exists()).unwrap_or_default()
}

/// A part of the page as a PNG, drawn anew at `scale`, so it is sharp however small the window is.
async fn drawn(w: &tauri::WebviewWindow, at: [f64; 4], scale: f64) -> Result<Vec<u8>, String> {
    use webview2_com::CallDevToolsProtocolMethodCompletedHandler;
    use windows_core::HSTRING;
    let (tx, rx) = tokio::sync::oneshot::channel::<Option<String>>();
    let ask = serde_json::json!({ "format": "png", "captureBeyondViewport": true, "clip": { "x": at[0], "y": at[1], "width": at[2], "height": at[3], "scale": scale } }).to_string();
    let _ = w.with_webview(move |page| unsafe {
        let Ok(v) = page.controller().CoreWebView2() else { return };
        let done = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |r, json| {
            let _ = tx.send(r.is_ok().then_some(json));
            Ok(())
        }));
        let _ = v.CallDevToolsProtocolMethod(&HSTRING::from("Page.captureScreenshot"), &HSTRING::from(ask), &done);
    });
    let no = || t("Kart çizilemedi.", "The card couldn't be drawn.");
    let json = tokio::time::timeout(std::time::Duration::from_secs(10), rx).await.ok().and_then(Result::ok).flatten().ok_or_else(no)?;
    let v: serde_json::Value = serde_json::from_str(&json).map_err(|_| no())?;
    b64_decode(v["data"].as_str().unwrap_or_default()).filter(|b| b.len() > 100).ok_or_else(no)
}

#[tauri::command]
pub fn postcard_qr(code: String) -> Option<Vec<String>> {
    rows(&code)
}

/// What was typed after "qr" in the launcher, to be read off the screen with a phone.
#[tauri::command]
pub fn qr_rows(text: String) -> Option<Vec<String>> {
    squares(&text)
}

/// The same as a picture on the clipboard, twelve pixels to a square.
#[tauri::command]
pub fn qr_copy(text: String) -> bool {
    squares(&text).is_some_and(|r| crate::clipboard::set_pic(&drawn_big(&r, 12)))
}

fn drawn_big(rows: &[String], px: usize) -> foolmoon_core::paint::Pic {
    let w = rows.len() * px;
    let mut p = foolmoon_core::paint::Pic::new(w as i32, w as i32);
    for (i, c) in p.px.iter_mut().enumerate() {
        *c = if rows[i / w / px].as_bytes()[i % w / px] == b'1' { 0xff00_0000 } else { 0xffff_ffff };
    }
    p
}

/// Draws the card at `at` (x, y, width, height on the page) and copies it, or keeps it in Pictures ▸ FoolMoon; gives the file.
#[tauri::command]
pub async fn postcard_make(window: tauri::WebviewWindow, at: [f64; 4], scale: f64, code: String, name: String, keep: bool) -> Result<String, String> {
    if at.iter().any(|v| !v.is_finite()) || at[2] < 50. || at[3] < 50. || at[2] > 4000. || at[3] > 4000. {
        return Err(t("Kart çizilemedi.", "The card couldn't be drawn."));
    }
    let png = drawn(&window, at, scale.clamp(0.5, 4.)).await?;
    // (a card without a code, a month's, is only a picture)
    let out = if code.is_empty() { Some(png) } else { with_note(&png, &code) }.ok_or_else(|| t("Kart çizilemedi.", "The card couldn't be drawn."))?;
    tauri::async_runtime::spawn_blocking(move || {
        let dir = if keep { folder() } else { None }.unwrap_or_else(|| std::env::temp_dir().join("FoolMoon"));
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let file = if keep { free(&dir, &name) } else { dir.join("kart.png") };
        std::fs::write(&file, &out).map_err(|e| e.to_string())?;
        // (without a QR code only the file itself carries it: the file goes on the clipboard then)
        if !keep && !code.is_empty() && rows(&code).is_none() {
            return crate::clipboard::set_files(&[file.to_string_lossy().into_owned()]).then(|| file.to_string_lossy().into_owned()).ok_or_else(|| t("Pano şu an meşgul.", "The clipboard is busy right now."));
        }
        if !keep {
            let pic = crate::snap::shots::load(&file).ok_or_else(|| t("Kart kopyalanamadı.", "The card couldn't be copied."))?;
            if !crate::clipboard::set_pic(&pic) {
                return Err(t("Pano şu an meşgul.", "The clipboard is busy right now."));
            }
        }
        Ok(file.to_string_lossy().into_owned())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The share code in a picture: a file that was dropped, or the bytes of one that was pasted (base64).
#[tauri::command]
pub async fn postcard_read(path: Option<String>, data: Option<String>) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = match (path, data) {
            (Some(p), _) => std::fs::metadata(&p).ok().filter(|m| m.is_file() && m.len() <= MAX_FILE).and_then(|_| std::fs::read(&p).ok()),
            (_, Some(d)) if (d.len() as u64) <= MAX_FILE * 4 / 3 => b64_decode(&d),
            _ => None,
        };
        bytes.and_then(|b| code_in(&b)).ok_or_else(|| t("Bu resimde bir FoolMoon kartı bulunamadı.", "There is no FoolMoon card in this picture."))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packs;

    fn look() -> String {
        // (everything a look can say, as Settings writes it)
        let look = serde_json::json!({
            "material": "glass", "stone": "#8a5cff", "finish": { "depth": 0.6, "soft": 0.4, "gloss": 0.35, "grain": 0.2, "clear": 0.3, "blur": 38, "radius": 16, "angle": 140 },
            "notch": "glass", "notchColor": "#1b1030", "notchRadius": 22, "notchScale": 1.1, "tabsPlace": "top", "place": "top", "idleShow": "date", "hoverOpen": true, "wheel": true,
            "music": true, "lyrics": true, "musicTint": true, "shelf": true, "weather": true, "sys": false, "compact": false, "width": 780, "font": 1.05, "notchEdge": "none", "notchGlow": 0.4, "notchPattern": "stars", "notchSpring": "soft", "notchFace": "moon", "notchWidth": 220, "anim": "full" });
        let p = serde_json::json!({ "moonpack": 2, "name": "Gece Yarısı Denizi", "author": "Ada", "theme": { "base": "blood", "look": look,
                "colors": { "bg": "#120a1e", "ink": "#f4effc", "ink2": "#c9bfe0", "acc": "#8a5cff", "acc2": "#a988ff", "sel": "rgba(138,92,255,.22)", "tint": "#8a5cff", "glass": "rgba(28,18,42,.78)", "notch": "#1b1030" } },
            "dock": { "tint": "#1b1030", "position": "bottom", "size": "medium", "autohide": false, "backdropAlways": true, "maximizedBackdrop": "blur", "cornerRadius": 18, "opaque": false, "opacity": 60, "adaptiveTone": true,
                "magnify": "subtle", "hyperisland": true, "labels": false, "windowTitles": false, "appsLeft": false, "search": "icon", "trayCompact": true, "iconShadow": true, "runningDivider": false } });
        packs::encode_share(serde_json::from_value(p).unwrap()).unwrap()
    }

    #[test]
    fn a_look_gets_through_as_a_link_and_only_as_much_of_it_as_is_sane() {
        let code = look();
        let s = squeeze(&code).unwrap();
        println!("{} letters became {}", code.len(), s.len());
        assert!(s.len() * 3 < code.len() * 2);
        assert_eq!(meant(&format!("{LINK}{s}")).as_deref(), Some(code.as_str()));
        assert_eq!(meant(&code).as_deref(), Some(code.as_str()));
        assert_eq!(packs::decode_share(&meant(&format!("{LINK}{s}")).unwrap()).unwrap().name, "Gece Yarısı Denizi");
        for bad in ["", "https://example.com", "https://example.com#fm=", "#fm=x123", "#fm=l***", "#fm=ı"] {
            assert_eq!(meant(bad), None, "{bad}");
        }
        // a few bytes that would unfold into megabytes
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::best());
        z.write_all(&vec![b' '; 5 << 20]).unwrap();
        assert_eq!(meant(&format!("#fm=l{}", b64url_encode(&z.finish().unwrap()))), None);
    }

    /// A card as Settings draws it, near enough: something else around it, and the QR code with `px` pixels to a square.
    fn card(code: &str, px: u32) -> image::RgbImage {
        let q = rows(code).unwrap();
        println!("the QR code is {} squares wide", q.len());
        let side = q.len() as u32 * px;
        let mut img = image::RgbImage::from_fn(side + 420, side + 90, |x, y| image::Rgb([(x / 5 % 60) as u8, 24, (y / 4 % 90) as u8 + 20]));
        for (y, r) in q.iter().enumerate() {
            for (x, c) in r.bytes().enumerate() {
                for i in 0..px * px {
                    img.put_pixel(400 + x as u32 * px + i % px, 40 + y as u32 * px + i / px, image::Rgb(if c == b'1' { [12, 10, 16] } else { [255, 255, 255] }));
                }
            }
        }
        img
    }

    #[test]
    fn the_card_is_read_from_its_file_and_from_a_worse_copy_of_it() {
        let code = look();
        let img = card(&code, 6);
        let mut png = Vec::new();
        img.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let noted = with_note(&png, &code).unwrap();
        assert_eq!(note_in(&noted).as_deref(), Some(code.as_str()));
        assert_eq!(note_in(&png), None);
        assert!(image::load_from_memory(&noted).is_ok(), "it is still a picture");
        assert_eq!(code_in(&png).as_deref(), Some(code.as_str()), "the QR code alone");
        // as a chat sends it on: half the size, and a JPEG of middling quality
        let small = image::imageops::resize(&img, img.width() / 2, img.height() / 2, image::imageops::FilterType::Triangle);
        let mut jpg = Vec::new();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpg, 70).encode_image(&small).unwrap();
        assert_eq!(code_in(&jpg).as_deref(), Some(code.as_str()), "a small JPEG");
        // a picture that is none, and a note that is cut off
        assert_eq!(code_in(b"not a picture"), None);
        assert_eq!(note_in(&noted[..60]), None);
    }

    #[test]
    fn what_was_typed_is_read_back_off_its_picture() {
        for s in ["https://google.com", "WIFI:T:WPA;S:Ev ağı;P:çok gizli 12;;", "ışıl ışıl 🌙"] {
            let p = drawn_big(&squares(s).unwrap(), 12);
            let gray = image::GrayImage::from_fn(p.w as u32, p.h as u32, |x, y| image::Luma([p.px[(y * p.w as u32 + x) as usize] as u8]));
            assert_eq!(codes(&gray), [s]);
        }
        assert!(squares(&"a".repeat(5000)).is_none());
    }

    #[test]
    fn a_cards_file_gets_a_name_windows_takes() {
        let d = std::env::temp_dir().join(format!("fm-card-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(free(&d, "Mavi: gece?/…"), d.join("Mavi  gece  ….png"));
        std::fs::write(d.join("FoolMoon.png"), b"x").unwrap();
        assert_eq!(free(&d, " .. "), d.join("FoolMoon 2.png"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}

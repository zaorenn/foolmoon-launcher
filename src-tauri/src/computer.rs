//! Computer use: MoonAgent looks at the screen and works the mouse and keyboard.
//!
//! The screen is read three ways, cheapest first: UI Automation lists the controls of the window
//! in front, Windows' built-in OCR reads every word on screen with its position, and a screenshot
//! goes to the model when it can see images (or to a separate vision model that describes it).
//! Positions are always given as thousandths of the screen the task works on (0–1000 on each
//! axis), the same relative grid Qwen-VL style models answer in, so the model never has to know the
//! resolution, the display scaling or where that screen sits among several. That screen is the one
//! the app in front is on, chosen when the task first looks or acts and kept until the turn ends.
//!
//! Safety: the first action in a task asks the user once; moving the mouse into the top-left
//! corner, or pressing stop in the notch, ends the task at the next step.

use crate::text::Fold;
use crate::Lock;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, VkKeyScanW, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC, MOUSEEVENTF_HWHEEL,
    MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_WHEEL, MOUSEINPUT, MOUSE_EVENT_FLAGS, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, GetSystemMetrics, SetCursorPos, SM_CXSCREEN, SM_CYSCREEN};

/// The user allowed control of the mouse and keyboard for the current task.
static ALLOWED: AtomicBool = AtomicBool::new(false);
/// The user let a model on the internet see the screen, for the current task.
static SHOWN: AtomicBool = AtomicBool::new(false);
/// The latest screenshot, waiting to be shown to a model that can see.
static PENDING: Mutex<Option<String>> = Mutex::new(None);
/// The screen the current task works on, as x, y, width and height on the desktop. Chosen when it
/// first looks or acts and kept for the turn, so a position the model read stays where it was.
static AREA: Mutex<Option<(i32, i32, i32, i32)>> = Mutex::new(None);

fn tr() -> bool {
    crate::tools::tr()
}
fn t(a: &str, b: &str) -> String {
    if tr() { a.into() } else { b.into() }
}

/// Called at the start of every MoonAgent turn.
pub fn new_turn() {
    ALLOWED.store(false, Ordering::Relaxed);
    SHOWN.store(false, Ordering::Relaxed);
    PENDING.guard().take();
    AREA.guard().take();
}

/// The screenshot taken during the last tool call, if any (taken once).
pub fn take_image() -> Option<String> {
    PENDING.guard().take()
}

pub fn screen() -> (i32, i32) {
    unsafe { (GetSystemMetrics(SM_CXSCREEN).max(1), GetSystemMetrics(SM_CYSCREEN).max(1)) }
}

/// The screen the task works on: where it starts on the desktop and its size, in pixels.
pub fn area() -> (i32, i32, i32, i32) {
    *AREA.guard().get_or_insert_with(work_screen)
}

/// 0–1000 grid on the task's screen -> desktop pixels.
pub fn to_px(x: f64, y: f64) -> (i32, i32) {
    px_in(area(), x, y)
}
/// Desktop pixels -> 0–1000 grid on the task's screen.
pub fn to_grid(x: f64, y: f64) -> (i32, i32) {
    grid_in(area(), x, y)
}

fn px_in((l, t, w, h): (i32, i32, i32, i32), x: f64, y: f64) -> (i32, i32) {
    let along = |v: f64, n: i32| ((v.clamp(0.0, 1000.0) / 1000.0) * (n.max(1) - 1) as f64).round() as i32;
    (l + along(x, w), t + along(y, h))
}

/// The inverse of `px_in`: the last pixel of a row is 1000, so a position read comes back to the
/// same pixel.
fn grid_in((l, t, w, h): (i32, i32, i32, i32), x: f64, y: f64) -> (i32, i32) {
    let along = |v: f64, n: i32| (v * 1000.0 / (n - 1).max(1) as f64).round() as i32;
    (along(x - l as f64, w), along(y - t as f64, h))
}

fn inside((l, t, w, h): (i32, i32, i32, i32), x: f64, y: f64) -> bool {
    x >= l as f64 && x < (l + w) as f64 && y >= t as f64 && y < (t + h) as f64
}

/* ---------- screenshot ---------- */

pub struct Shot {
    pub w: u32,
    pub h: u32,
    /// Top-down BGRA.
    pub bgra: Vec<u8>,
}

/// The screen the task works on.
pub fn capture_task() -> Result<Shot, String> {
    let (x, y, w, h) = area();
    capture_rect(x, y, w, h)
}

/// The words on a picture of the task's screen, placed where they are on the desktop.
pub fn ocr_task(s: &Shot) -> Result<Vec<Vec<Word>>, String> {
    let (x, y, _, _) = area();
    let mut lines = ocr(s)?;
    for w in lines.iter_mut().flatten() {
        w.x += x as f64;
        w.y += y as f64;
    }
    Ok(lines)
}

/// The window the user works in: the one in front, or, while a FoolMoon window has the keyboard
/// (the notch after a question was typed or a permission answered there), the app that had it
/// before; failing that, the topmost window of another app.
pub fn front() -> Option<HWND> {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    unsafe {
        let fg = GetForegroundWindow();
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if !fg.is_invalid() && pid != std::process::id() {
            return Some(fg);
        }
    }
    crate::fg::prev().or_else(|| crate::procs::windows().first().map(|w| HWND(w.hwnd as _)))
}

/// Keys go to the window in front. While that is FoolMoon's own (the notch keeps the keyboard when
/// a permission is answered there with the mouse), the app the user works in gets it back first.
fn keys_to_app() {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)) };
    if pid != std::process::id() {
        return;
    }
    if let Some(h) = front() {
        crate::fg::activate(h);
        std::thread::sleep(Duration::from_millis(150));
    }
}

/// The screen the mouse pointer is on: where it starts on the desktop and its size, in pixels.
/// A screen left of or above the main one starts at negative x or y.
pub fn pointer_screen() -> (i32, i32, i32, i32) {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
            let r = mi.rcMonitor;
            if r.right > r.left && r.bottom > r.top {
                return (r.left, r.top, r.right - r.left, r.bottom - r.top);
            }
        }
    }
    let (w, h) = screen();
    (0, 0, w, h)
}

/// The screen the user is working on: the one the app in front is on, or, while a FoolMoon window
/// is in front (a question typed in the notch), the app that was in front before it; failing
/// both, the one the pointer is on.
pub fn work_screen() -> (i32, i32, i32, i32) {
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONULL};
    unsafe {
        if let Some(h) = front() {
            let mon = MonitorFromWindow(h, MONITOR_DEFAULTTONULL);
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !mon.is_invalid() && GetMonitorInfoW(mon, &mut mi).as_bool() {
                let r = mi.rcMonitor;
                if r.right > r.left && r.bottom > r.top {
                    return (r.left, r.top, r.right - r.left, r.bottom - r.top);
                }
            }
        }
    }
    pointer_screen()
}

/// A part of the desktop, `x`,`y` from the main screen's top-left corner.
pub fn capture_rect(x: i32, y: i32, w: i32, h: i32) -> Result<Shot, String> {
    use windows::Win32::Graphics::Gdi::*;
    let (w, h) = (w.max(1), h.max(1));
    unsafe {
        let screen_dc = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen_dc));
        let bmp = CreateCompatibleBitmap(screen_dc, w, h);
        let old = SelectObject(mem, bmp.into());
        let ok = BitBlt(mem, 0, 0, w, h, Some(screen_dc), x, y, SRCCOPY | CAPTUREBLT).is_ok();
        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut buf = vec![0u8; (w * h * 4) as usize];
        let lines = if ok { GetDIBits(mem, bmp, 0, h as u32, Some(buf.as_mut_ptr().cast()), &mut info, DIB_RGB_COLORS) } else { 0 };
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen_dc);
        if lines == 0 {
            return Err(t("Ekran görüntüsü alınamadı.", "Could not capture the screen."));
        }
        for i in (3..buf.len()).step_by(4) {
            buf[i] = 255;
        }
        Ok(Shot { w: w as u32, h: h as u32, bgra: buf })
    }
}

/// A JPEG of the screen, at most `max_w` wide, as a data URL for a vision model.
pub fn jpeg_url(s: &Shot, max_w: u32) -> Result<String, String> {
    let mut rgb = image::RgbImage::new(s.w, s.h);
    for (i, p) in rgb.pixels_mut().enumerate() {
        let o = i * 4;
        *p = image::Rgb([s.bgra[o + 2], s.bgra[o + 1], s.bgra[o]]);
    }
    let img = if s.w > max_w {
        image::imageops::resize(&rgb, max_w, (s.h as u64 * max_w as u64 / s.w as u64) as u32, image::imageops::FilterType::Triangle)
    } else {
        rgb
    };
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 72).encode_image(&img).map_err(|e| e.to_string())?;
    Ok(crate::icons::data_url_as("image/jpeg", &out))
}

/* ---------- reading the screen ---------- */

#[derive(Clone, Debug)]
pub struct Word {
    pub text: String,
    /// Centre, width and height in screen pixels.
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// Every line of text on screen, read with Windows' OCR, each with its words.
pub fn ocr(s: &Shot) -> Result<Vec<Vec<Word>>, String> {
    use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::Streams::DataWriter;
    let e = |x: windows::core::Error| x.message().to_string();
    // The engine refuses images larger than its limit (2600 px); halve big screens.
    let max = OcrEngine::MaxImageDimension().unwrap_or(2600);
    let (bgra, w, h, k) = if s.w.max(s.h) > max {
        let f = s.w.max(s.h).div_ceil(max);
        let (w, h) = (s.w / f, s.h / f);
        let mut v = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                let o = (((y * f) * s.w + x * f) * 4) as usize;
                v.extend_from_slice(&s.bgra[o..o + 4]);
            }
        }
        (v, w, h, f as f64)
    } else {
        (s.bgra.clone(), s.w, s.h, 1.0)
    };
    let dw = DataWriter::new().map_err(e)?;
    dw.WriteBytes(&bgra).map_err(e)?;
    let buf = dw.DetachBuffer().map_err(e)?;
    let bmp = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(&buf, BitmapPixelFormat::Bgra8, w as i32, h as i32, BitmapAlphaMode::Premultiplied).map_err(e)?;
    recognize(&bmp, k)
}

/// The longest side the engine takes.
pub fn ocr_limit() -> u32 {
    windows::Media::Ocr::OcrEngine::MaxImageDimension().unwrap_or(2600)
}

/// The same for a picture in shades of grey, each row of which `row` writes straight into the
/// engine's own memory: a large screen enlarged for recognition is held once, at a byte a pixel.
/// When `row` says no, nobody wants it any more.
pub fn ocr_grey(w: u32, h: u32, mut row: impl FnMut(usize, &mut [u8]) -> bool) -> Result<Vec<Vec<Word>>, String> {
    use windows::core::Interface;
    use windows::Graphics::Imaging::{BitmapBufferAccessMode, BitmapPixelFormat, SoftwareBitmap};
    use windows::Win32::System::WinRT::IMemoryBufferByteAccess;
    let e = |x: windows::core::Error| x.message().to_string();
    let bmp = SoftwareBitmap::Create(BitmapPixelFormat::Gray8, w as i32, h as i32).map_err(e)?;
    {
        let lock = bmp.LockBuffer(BitmapBufferAccessMode::Write).map_err(e)?;
        let plane = lock.GetPlaneDescription(0).map_err(e)?;
        let all = lock.CreateReference().map_err(e)?;
        let bytes: IMemoryBufferByteAccess = all.cast().map_err(e)?;
        let (mut at, mut len) = (std::ptr::null_mut(), 0u32);
        unsafe { bytes.GetBuffer(&mut at, &mut len) }.map_err(e)?;
        let (from, step) = (plane.StartIndex as usize, plane.Stride as usize);
        if at.is_null() || step < w as usize || from + step * (h as usize - 1) + w as usize > len as usize {
            return Err("bitmap".into());
        }
        for y in 0..h as usize {
            if !row(y, unsafe { std::slice::from_raw_parts_mut(at.add(from + y * step), w as usize) }) {
                return Err(String::new());
            }
        }
        let _ = all.Close();
        let _ = lock.Close();
    }
    let words = recognize(&bmp, 1.);
    let _ = bmp.Close();
    words
}

fn recognize(bmp: &windows::Graphics::Imaging::SoftwareBitmap, k: f64) -> Result<Vec<Vec<Word>>, String> {
    use windows::Media::Ocr::OcrEngine;
    let e = |x: windows::core::Error| x.message().to_string();
    let engine = OcrEngine::TryCreateFromUserProfileLanguages().map_err(|_| t("Windows OCR kullanılamıyor (dil paketi eksik olabilir).", "Windows OCR is not available (a language pack may be missing)."))?;
    let res = engine.RecognizeAsync(bmp).map_err(e)?.get().map_err(e)?;
    let mut out = Vec::new();
    for line in res.Lines().map_err(e)? {
        let mut words = Vec::new();
        for wd in line.Words().map_err(e)? {
            let r = wd.BoundingRect().map_err(e)?;
            let text = wd.Text().map_err(e)?.to_string();
            words.push(Word { text, x: (r.X + r.Width / 2.0) as f64 * k, y: (r.Y + r.Height / 2.0) as f64 * k, w: r.Width as f64 * k, h: r.Height as f64 * k });
        }
        if !words.is_empty() {
            out.push(words);
        }
    }
    Ok(out)
}

fn line_text(l: &[Word]) -> String {
    l.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ")
}

/// The OCR lines as "text @ (x, y)" in grid units, top to bottom.
pub fn ocr_text(lines: &[Vec<Word>], limit: usize) -> String {
    let mut v: Vec<(i32, i32, String)> = lines
        .iter()
        .map(|l| {
            let x0 = l.first().map(|w| w.x - w.w / 2.0).unwrap_or(0.0);
            let x1 = l.last().map(|w| w.x + w.w / 2.0).unwrap_or(0.0);
            let y = l.iter().map(|w| w.y).sum::<f64>() / l.len() as f64;
            let (gx, gy) = to_grid((x0 + x1) / 2.0, y);
            (gy, gx, line_text(l))
        })
        .collect();
    v.sort();
    v.iter().take(limit).map(|(y, x, s)| format!("{s} @({x},{y})")).collect::<Vec<_>>().join("\n")
}

/// Finds text on screen; returns its centre in pixels. Matches whole lines first, then runs of
/// words, ignoring case. `nth` picks among several matches, top to bottom.
pub fn find_text(lines: &[Vec<Word>], query: &str, nth: usize) -> Option<(f64, f64)> {
    let q = query.trim().fold();
    if q.is_empty() {
        return None;
    }
    let qn = q.split_whitespace().count().max(1);
    let mut hits: Vec<(f64, f64)> = Vec::new();
    for l in lines {
        for i in 0..l.len() {
            for n in (1..=qn.min(l.len() - i)).rev() {
                let run = &l[i..i + n];
                let txt = line_text(run).fold();
                if txt == q || (n == qn && txt.contains(&q)) || (qn == 1 && n == 1 && txt.trim_matches(|c: char| !c.is_alphanumeric()) == q) {
                    let x0 = run[0].x - run[0].w / 2.0;
                    let x1 = run[n - 1].x + run[n - 1].w / 2.0;
                    hits.push(((x0 + x1) / 2.0, run.iter().map(|w| w.y).sum::<f64>() / n as f64));
                    break;
                }
            }
        }
    }
    if hits.is_empty() {
        // Fall back to a line that merely contains the words.
        for l in lines {
            let txt = line_text(l).fold();
            if txt.contains(&q) {
                let x0 = l[0].x - l[0].w / 2.0;
                let x1 = l[l.len() - 1].x + l[l.len() - 1].w / 2.0;
                hits.push(((x0 + x1) / 2.0, l.iter().map(|w| w.y).sum::<f64>() / l.len() as f64));
            }
        }
    }
    hits.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.total_cmp(&b.0)));
    hits.get(nth.saturating_sub(1)).copied()
}

#[derive(Clone, Debug)]
pub struct Element {
    pub name: String,
    pub role: String,
    pub x: f64,
    pub y: f64,
}

/// The named, visible controls of the window in front (buttons, fields, menu items, links...).
pub fn elements(limit: usize) -> Result<(String, Vec<Element>), String> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants};
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let e = |x: windows::core::Error| x.message().to_string();
    let _com = crate::com::Com::mta();
    unsafe {
        let ua: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(e)?;
        let root = ua.ElementFromHandle(front().unwrap_or_else(|| GetForegroundWindow())).map_err(e)?;
        let title = root.CurrentName().map(|s| s.to_string()).unwrap_or_default();
        let all = root.FindAll(TreeScope_Descendants, &ua.CreateTrueCondition().map_err(e)?).map_err(e)?;
        let mut out = Vec::new();
        for i in 0..all.Length().map_err(e)? {
            if out.len() >= limit {
                break;
            }
            let Ok(el) = all.GetElement(i) else { continue };
            if el.CurrentIsOffscreen().map(|b| b.as_bool()).unwrap_or(true) {
                continue;
            }
            let role = role_name(el.CurrentControlType().map(|c| c.0).unwrap_or(0));
            if role.is_empty() {
                continue;
            }
            let name = el.CurrentName().map(|s| s.to_string()).unwrap_or_default();
            let name = name.trim();
            if name.is_empty() || name.chars().count() > 80 {
                continue;
            }
            let Ok(r) = el.CurrentBoundingRectangle() else { continue };
            if r.right <= r.left || r.bottom <= r.top {
                continue;
            }
            out.push(Element { name: name.to_string(), role: role.into(), x: (r.left + r.right) as f64 / 2.0, y: (r.top + r.bottom) as f64 / 2.0 });
        }
        Ok((title, out))
    }
}

/// UI Automation control type ids for the controls worth acting on.
fn role_name(id: i32) -> &'static str {
    match id {
        50000 => "button",
        50002 => "checkbox",
        50003 => "combobox",
        50004 => "edit",
        50005 => "link",
        50007 => "listitem",
        50011 => "menuitem",
        50013 => "radio",
        50019 => "tab",
        50024 => "treeitem",
        50031 => "splitbutton",
        _ => "",
    }
}

pub fn elements_text(els: &[Element]) -> String {
    els.iter()
        .map(|el| {
            let (x, y) = to_grid(el.x, el.y);
            format!("{} \"{}\" @({x},{y})", el.role, el.name)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/* ---------- acting ---------- */

/// Stops when the user pushed the mouse into the top-left corner or pressed stop.
pub(crate) fn check() -> Result<(), String> {
    // a question waits for the user: nobody else presses its buttons (a card that was just answered needs a moment to go)
    let t0 = std::time::Instant::now();
    while crate::yesno::asking() {
        if t0.elapsed() > Duration::from_secs(3) {
            return Err(t("Kullanıcı bir soruya cevap verecek; o sırada fare ve klavye kullanılmaz.", "A question waits for the user; the mouse and keyboard are not used meanwhile."));
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    // The top-left corner of the screen the pointer is on: with a screen to the left of or above
    // the main one, 0,0 is in the middle of the desktop and the top edge of the left screen has
    // negative x, which used to read as the corner.
    let (cx, cy, _, _) = pointer_screen();
    let corner = POINT { x: cx, y: cy };
    if p.x <= corner.x + 1 && p.y <= corner.y + 1 {
        crate::moon::cancel();
        return Err(t("Kullanıcı fareyi köşeye götürerek durdurdu.", "Stopped: the user moved the mouse to the corner."));
    }
    if crate::moon::cancelled() {
        return Err(t("Durduruldu.", "Stopped."));
    }
    Ok(())
}

/// Anti-cheat services. While one runs, made-up clicks and keys could be taken for cheating, so
/// FoolMoon only reads the screen then, unless Settings allow input in such games.
const ANTI_CHEAT: [&str; 11] = [
    "easyanticheat", "easyanticheat_eos", "eaanticheat.gameservice", "beservice", "beservice_x64", "vgc", "faceit", "faceitservice",
    "gamemon", "gamemon64", "xigncode",
];
static AC_SEEN: Mutex<Option<(std::time::Instant, Option<String>)>> = Mutex::new(None);

/// The anti-cheat that runs now, if any. Looked up at most every five seconds.
pub fn anti_cheat() -> Option<String> {
    let mut g = AC_SEEN.guard();
    if let Some((_, v)) = g.as_ref().filter(|(at, _)| at.elapsed() < Duration::from_secs(5)) {
        return v.clone();
    }
    let v = crate::procs::processes().into_iter().find_map(|p| {
        let e = p.exe.to_lowercase();
        let s = e.strip_suffix(".exe").unwrap_or(&e).to_string();
        ANTI_CHEAT.contains(&s.as_str()).then_some(s)
    });
    *g = Some((std::time::Instant::now(), v.clone()));
    v
}

/// Why clicks and keys may not go out now: an anti-cheat runs (and Settings don't allow input in
/// such games), or the window in front runs as administrator, which Windows keeps FoolMoon's
/// input away from. None when they may.
pub fn input_blocked() -> Option<String> {
    if !crate::settings::stored().game_input {
        if let Some(ac) = anti_cheat() {
            return Some(t(
                &format!("Hile koruması çalışıyor ({ac}): oyun açıkken fareyi ve klavyeyi kullanmıyorum, sahte girdi hile sanılabilir. Ekranı okuyabilirim. Ayarlar ▸ MoonAgent ▸ “Hile korumalı oyunlarda da” ile izin verilebilir."),
                &format!("An anti-cheat is running ({ac}): I don't use the mouse and keyboard while that game is open, as made-up input could be taken for cheating. I can still read the screen. Settings ▸ MoonAgent ▸ “In games with anti-cheat too” allows it."),
            ));
        }
    }
    if front_elevated() {
        return Some(t(
            "Öndeki pencere yönetici olarak çalışıyor; Windows ona tıklamama ve yazmama izin vermiyor. O pencereyi normal açın ya da işi siz yapın.",
            "The window in front runs as administrator, and Windows doesn't let me click or type into it. Open it normally, or do this step yourself.",
        ));
    }
    None
}

/// The window in front belongs to a program that runs as administrator while FoolMoon doesn't.
fn front_elevated() -> bool {
    front().is_some_and(admin_window)
}

/// A window belongs to a program that runs as administrator while FoolMoon doesn't: Windows
/// keeps its input from FoolMoon's keyboard hook and its windows from FoolMoon's clicks.
pub(crate) fn admin_window(h: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;
    static OWN: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    // a program that runs as administrator usually won't even show its token to one that doesn't
    pid != 0 && pid != std::process::id() && !*OWN.get_or_init(|| elevated(std::process::id()).unwrap_or(false)) && elevated(pid).unwrap_or(true)
}

/// Whether a process runs elevated; None when its token can't be read.
fn elevated(pid: u32) -> Option<bool> {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
    use windows::Win32::System::Threading::{OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut tok = HANDLE::default();
        let opened = OpenProcessToken(p, TOKEN_QUERY, &mut tok).is_ok();
        let _ = CloseHandle(p);
        if !opened {
            return None;
        }
        let mut e = TOKEN_ELEVATION::default();
        let mut len = 0u32;
        let ok = GetTokenInformation(tok, TokenElevation, Some(std::ptr::from_mut(&mut e).cast()), std::mem::size_of::<TOKEN_ELEVATION>() as u32, &mut len).is_ok();
        let _ = CloseHandle(tok);
        ok.then_some(e.TokenIsElevated != 0)
    }
}

/// A question is answered behind the scenes, never by working in the user's browser: when the task
/// only looks something up (guard::only_looking_up) and the window in front is a browser, the mouse
/// and keyboard stay off it.
pub fn browser_free() -> Result<(), String> {
    if !crate::guard::only_looking_up() {
        return Ok(());
    }
    let Some(exe) = front().and_then(crate::procs::exe_of_window) else { return Ok(()) };
    if crate::tools::is_browser(&exe) {
        return Err(t(
            "Bir şeyi öğrenmek için kullanıcının tarayıcısında fare ve klavye kullanılmaz: search_web ve read_page ile arka planda bak.",
            "Finding something out never uses the mouse and keyboard in the user's browser: look it up behind the scenes with search_web and read_page.",
        ));
    }
    Ok(())
}

/// Asks once per task before the first mouse or keyboard action.
pub fn allow(call_id: &str) -> Result<(), String> {
    if crate::settings::stored().computer_off {
        return Err(t("Bilgisayar kontrolü Ayarlar’da kapalı.", "Computer control is turned off in Settings."));
    }
    if let Some(why) = input_blocked() {
        return Err(why);
    }
    browser_free()?;
    if ALLOWED.load(Ordering::Relaxed) {
        keys_to_app();
        return check();
    }
    let title = t("Fare ve klavyeyi kullanayım mı? (Durdurmak için imleci sol üst köşeye at)", "Use the mouse and keyboard? (Fling the cursor to the top-left corner to stop)");
    if crate::moon::ask_permission(call_id, &title, "execute", &json!({})) {
        ALLOWED.store(true, Ordering::Relaxed);
        keys_to_app();
        check()
    } else {
        Err(t("Kullanıcı izin vermedi.", "The user denied permission."))
    }
}

/// Programs that carry out what is typed into them.
const SHELLS: [&str; 16] = ["cmd", "powershell", "pwsh", "powershell_ise", "windowsterminal", "conhost", "openconsole", "wsl", "mintty", "bash", "alacritty", "wezterm-gui", "moonterm", "regedit", "mmc", "taskmgr"];

/// Whether what is typed now would be run as a command: a command line is in front, or the Run box.
fn runs_what_is_typed() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    let h = unsafe { GetForegroundWindow() };
    let exe = crate::procs::exe_of_window(h).unwrap_or_default();
    let name = std::path::Path::new(&exe).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    SHELLS.contains(&name.as_str()) || (name == "explorer" && {
        let mut cls = [0u16; 32];
        let n = unsafe { windows::Win32::UI::WindowsAndMessaging::GetClassNameW(h, &mut cls) }.max(0) as usize;
        String::from_utf16_lossy(&cls[..n]) == "#32770"
    })
}
/// Whether these keys open such a place: Win+R, Win+X, and Win alone or Win+S, where a command can be typed too.
fn opens_shell(combo: &str) -> bool {
    let keys: Vec<Option<u16>> = combo.split('+').filter(|p| !p.trim().is_empty()).map(|p| vk_of(p).map(|k| k.0)).collect();
    keys.contains(&Some(0x5B)) && (keys.len() == 1 || b"RXSQ".iter().any(|k| keys.contains(&Some(u16::from(*k)))))
}
/// The yes for mouse and keyboard is given once for a task; a command typed with them is asked about each time, as one run directly is.
fn may_command(call_id: &str, what: &str) -> Result<(), String> {
    let shown: String = what.chars().take(300).collect();
    let title = t(&format!("Bu, komut olarak çalışabilir. Yazılsın mı? {shown}"), &format!("This may run as a command. Type it? {shown}"));
    if crate::moon::ask_for("run_powershell", call_id, &title, "execute", &json!({"command": what})) {
        keys_to_app();
        check()
    } else {
        Err(t("Kullanıcı izin vermedi.", "The user denied permission."))
    }
}

/// Before the screen is looked at: the switch in Settings holds for eyes as for hands, and a model on the internet is shown it only
/// after a yes, once for each task.
fn may_look(call_id: &str) -> Result<(), String> {
    if crate::settings::stored().computer_off {
        return Err(t("Bilgisayar kontrolü Ayarlar’da kapalı; ekrana da bakılmaz.", "Computer control is turned off in Settings, looking at the screen too."));
    }
    if SHOWN.load(Ordering::Relaxed) || !crate::moon::screen_leaves() {
        return Ok(());
    }
    let title = t("Ekranının resmi internetteki modele gönderilsin mi? (Bu iş için bir kez sorulur)", "Send a picture of your screen to the model on the internet? (Asked once for this task)");
    if crate::moon::ask_permission(call_id, &title, "read", &json!({})) {
        SHOWN.store(true, Ordering::Relaxed);
        Ok(())
    } else {
        Err(t("Kullanıcı ekranını göstermedi.", "The user did not want to show the screen."))
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, data: i32) -> INPUT {
    INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dx: 0, dy: 0, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}
fn send(v: &[INPUT]) {
    unsafe { SendInput(v, std::mem::size_of::<INPUT>() as i32) };
}

pub fn move_to(x: i32, y: i32) {
    unsafe {
        let _ = SetCursorPos(x, y);
    }
}

pub fn click(x: i32, y: i32, button: &str, double: bool) {
    let (down, up) = match button {
        "right" => (MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        "middle" => (MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP),
        _ => (MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP),
    };
    move_to(x, y);
    std::thread::sleep(Duration::from_millis(40));
    for _ in 0..if double { 2 } else { 1 } {
        send(&[mouse(down, 0), mouse(up, 0)]);
        std::thread::sleep(Duration::from_millis(60));
    }
}

pub fn drag(from: (i32, i32), to: (i32, i32)) {
    move_to(from.0, from.1);
    std::thread::sleep(Duration::from_millis(60));
    send(&[mouse(MOUSEEVENTF_LEFTDOWN, 0)]);
    for i in 1..=20 {
        let k = i as f64 / 20.0;
        move_to(from.0 + ((to.0 - from.0) as f64 * k) as i32, from.1 + ((to.1 - from.1) as f64 * k) as i32);
        std::thread::sleep(Duration::from_millis(12));
    }
    send(&[mouse(MOUSEEVENTF_LEFTUP, 0)]);
}

/// Scrolls by notches: positive `down` scrolls down, positive `right` scrolls right.
pub fn scroll(down: i32, right: i32) {
    if down != 0 {
        send(&[mouse(MOUSEEVENTF_WHEEL, -down * 120)]);
    }
    if right != 0 {
        send(&[mouse(MOUSEEVENTF_HWHEEL, right * 120)]);
    }
}

pub(crate) fn vk_of(name: &str) -> Option<(u16, bool)> {
    let n = name.trim().fold();
    let k = match n.as_str() {
        "ctrl" | "control" | "strg" => 0x11,
        "shift" => 0x10,
        "alt" | "option" => 0x12,
        "altgr" => 0xA5,
        "win" | "windows" | "super" | "cmd" | "meta" => 0x5B,
        "enter" | "return" => 0x0D,
        "esc" | "escape" => 0x1B,
        "tab" => 0x09,
        "space" | "spacebar" => 0x20,
        "backspace" => 0x08,
        "delete" | "del" => 0x2E,
        "insert" | "ins" => 0x2D,
        "home" => 0x24,
        "end" => 0x23,
        "pageup" | "pgup" => 0x21,
        "pagedown" | "pgdn" => 0x22,
        "up" | "arrowup" => 0x26,
        "down" | "arrowdown" => 0x28,
        "left" | "arrowleft" => 0x25,
        "right" | "arrowright" => 0x27,
        "plus" => 0xBB,
        "minus" => 0xBD,
        "pause" | "break" => 0x13,
        "numlock" => 0x90,
        "scrolllock" => 0x91,
        "nexttrack" | "medianext" => 0xB0,
        "prevtrack" | "previoustrack" | "mediaprev" => 0xB1,
        "stopmedia" | "mediastop" => 0xB2,
        "capslock" => 0x14,
        "printscreen" | "prtsc" => 0x2C,
        "menu" | "apps" => 0x5D,
        "volumeup" => 0xAF,
        "volumedown" => 0xAE,
        "mute" => 0xAD,
        "playpause" => 0xB3,
        _ => {
            if let Some(f) = n.strip_prefix('f').and_then(|d| d.parse::<u16>().ok()).filter(|d| (1..=24).contains(d)) {
                0x6F + f
            } else if n.chars().count() == 1 {
                let c = n.chars().next()?;
                if c.is_ascii_alphanumeric() {
                    c.to_ascii_uppercase() as u16
                } else {
                    let r = unsafe { VkKeyScanW(c as u16) };
                    if r == -1 {
                        return None;
                    }
                    (r as u16) & 0xff
                }
            } else {
                return None;
            }
        }
    };
    let ext = matches!(k, 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0x5D | 0x90 | 0xA5);
    Some((k, ext))
}

fn kb(vk: u16, ext: bool, up: bool) -> INPUT {
    let scan = unsafe { MapVirtualKeyW(vk as u32, MAPVK_VK_TO_VSC) } as u16;
    let mut flags = KEYBD_EVENT_FLAGS(0);
    if ext {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    if up {
        flags |= KEYEVENTF_KEYUP;
    }
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

/// Presses a key combination such as "ctrl+shift+s", "alt+tab" or "enter".
pub fn hotkey(combo: &str) -> Result<(), String> {
    let mut keys = Vec::new();
    let parts: Vec<&str> = combo.split('+').map(str::trim).filter(|p| !p.is_empty()).collect();
    // a sign alone ("?") is the keys this keyboard types it with
    if let [one] = parts[..] {
        let mut c = one.chars();
        if let (Some(c), None) = (c.next(), c.next()) {
            let r = if c.is_ascii_alphanumeric() { 0 } else { unsafe { VkKeyScanW(c as u16) } };
            for (bit, vk) in [(1, 0x10), (2, 0x11), (4, 0x12)] {
                if r != -1 && (r >> 8) & bit != 0 {
                    keys.push((vk, false));
                }
            }
        }
    }
    for part in parts {
        keys.push(vk_of(part).ok_or_else(|| format!("{} {part}", t("Bilinmeyen tuş:", "Unknown key:")))?);
    }
    if keys.is_empty() {
        return Err(t("Tuş verilmedi.", "No key given."));
    }
    let mut v: Vec<INPUT> = keys.iter().map(|(k, e)| kb(*k, *e, false)).collect();
    v.extend(keys.iter().rev().map(|(k, e)| kb(*k, *e, true)));
    send(&v);
    Ok(())
}

/* ---------- the tools ---------- */

/// The key combos in what the model wrote: separated by commas or spaces, with or without spaces
/// around the plus ("ctrl + c, alt+tab").
fn combos(keys: &str) -> Vec<String> {
    let joined = keys.split('+').map(str::trim).collect::<Vec<_>>().join("+");
    joined.split([',', ' ']).filter(|c| !c.is_empty()).map(str::to_string).collect()
}

/// Wheel notches asked for: five when not said, at most fifty.
fn notches(a: &Value) -> i32 {
    num(a, "amount").map_or(5.0, f64::abs).round().clamp(1.0, 50.0) as i32
}

fn num(a: &Value, k: &str) -> Option<f64> {
    // "NaN" and "inf" parse as numbers too; a point made of them would land in a corner
    a[k].as_f64().or_else(|| a[k].as_str().and_then(|s| s.trim().parse().ok())).filter(|v: &f64| v.is_finite())
}

fn point(a: &Value, kx: &str, ky: &str) -> Result<(i32, i32), String> {
    match (num(a, kx), num(a, ky)) {
        (Some(x), Some(y)) => Ok(to_px(x, y)),
        _ => Err(t("x ve y gerekli (0–1000).", "x and y are required (0–1000).")),
    }
}

/// Lets the screen settle, then keeps a fresh screenshot for a model that can see.
fn after_action() {
    std::thread::sleep(Duration::from_millis(550));
    if crate::moon::sees() {
        if let Ok(url) = capture_task().and_then(|s| jpeg_url(&s, 1280)) {
            *PENDING.guard() = Some(url);
        }
    }
}

/// What the screen shows now, as text: the window in front, its controls and every line of text.
pub fn look(question: &str) -> Result<String, String> {
    let shot = capture_task()?;
    let screen = area();
    let (title, mut els) = elements(120).unwrap_or_default();
    // controls of a window reaching onto another screen are off the grid
    els.retain(|e| inside(screen, e.x, e.y));
    els.truncate(60);
    let lines = ocr_task(&shot).unwrap_or_default();
    let (_, _, w, h) = screen;
    let mut out = format!("{} {w}x{h}. {}: {title}\n", t("Ekran", "Screen"), t("Öndeki pencere", "Window in front"));
    let url = jpeg_url(&shot, 1280)?;
    // A dedicated vision model, when one is chosen, finds controls more precisely.
    if let Some(desc) = crate::moon::describe_screen(&url, question) {
        out.push_str(&format!("{}:\n{desc}\n", t("Görme modelinin açıklaması", "Vision model's description")));
    }
    if crate::moon::sees() {
        *PENDING.guard() = Some(url);
        out.push_str(&t("Ekran görüntüsü aşağıda ekli.\n", "The screenshot is attached below.\n"));
    }
    if !els.is_empty() {
        out.push_str(&format!("\n{}:\n{}\n", t("Kontroller", "Controls"), elements_text(&els)));
    }
    out.push_str(&format!("\n{}:\n{}", t("Ekrandaki yazılar", "Text on screen"), ocr_text(&lines, 120)));
    out.push_str(&t("\n\nKonumlar ekranın binde biri cinsinden (x,y; 0–1000).", "\n\nPositions are in thousandths of the screen (x,y; 0–1000)."));
    Ok(out)
}

pub fn run(call_id: &str, name: &str, a: &Value) -> Result<String, String> {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    match name {
        "look_at_screen" => {
            may_look(call_id)?;
            look(&s("question"))
        }
        "click" => {
            allow(call_id)?;
            let (x, y) = point(a, "x", "y")?;
            let button = s("button");
            click(x, y, &button, a["double"].as_bool().unwrap_or(false));
            after_action();
            Ok(t("Tıklandı.", "Clicked."))
        }
        "click_text" => {
            allow(call_id)?;
            let shot = capture_task()?;
            let lines = ocr_task(&shot)?;
            let nth = a["nth"].as_u64().unwrap_or(1) as usize;
            let Some((x, y)) = find_text(&lines, &s("text"), nth) else {
                return Err(format!("{} “{}”. {}", t("Ekranda bulunamadı:", "Not found on screen:"), s("text"), t("look_at_screen ile ekrana bak.", "Use look_at_screen to check the screen.")));
            };
            click(x as i32, y as i32, &s("button"), a["double"].as_bool().unwrap_or(false));
            after_action();
            let (gx, gy) = to_grid(x, y);
            Ok(format!("{} @({gx},{gy})", t("Tıklandı", "Clicked")))
        }
        "click_element" => {
            allow(call_id)?;
            let want = s("name").fold();
            let role = s("role").fold();
            let (_, els) = elements(400)?;
            let hit = els
                .iter()
                .find(|e| e.name.fold() == want && (role.is_empty() || e.role == role))
                .or_else(|| els.iter().find(|e| e.name.fold().contains(&want) && (role.is_empty() || e.role == role)))
                .ok_or_else(|| format!("{} “{}”", t("Öndeki pencerede böyle bir kontrol yok:", "No such control in the window in front:"), s("name")))?;
            click(hit.x as i32, hit.y as i32, "left", false);
            after_action();
            Ok(format!("{} {} “{}”", t("Tıklandı:", "Clicked"), hit.role, hit.name))
        }
        "move_mouse" => {
            allow(call_id)?;
            let (x, y) = point(a, "x", "y")?;
            move_to(x, y);
            Ok(t("Fare taşındı.", "Mouse moved."))
        }
        "drag" => {
            allow(call_id)?;
            let from = point(a, "from_x", "from_y")?;
            let to = point(a, "to_x", "to_y")?;
            drag(from, to);
            after_action();
            Ok(t("Sürüklendi.", "Dragged."))
        }
        "scroll" => {
            allow(call_id)?;
            if let (Some(x), Some(y)) = (num(a, "x"), num(a, "y")) {
                let (px, py) = to_px(x, y);
                move_to(px, py);
            }
            let amount = notches(a);
            match s("direction").as_str() {
                "up" => scroll(-amount, 0),
                "left" => scroll(0, -amount),
                "right" => scroll(0, amount),
                _ => scroll(amount, 0),
            }
            after_action();
            Ok(t("Kaydırıldı.", "Scrolled."))
        }
        "press_keys" => {
            allow(call_id)?;
            let list = combos(&s("keys"));
            if list.iter().any(|c| opens_shell(c)) || runs_what_is_typed() {
                may_command(call_id, &s("keys"))?;
            }
            for combo in list {
                hotkey(&combo)?;
                std::thread::sleep(Duration::from_millis(80));
            }
            after_action();
            Ok(t("Tuşlara basıldı.", "Keys pressed."))
        }
        "type_here" => {
            allow(call_id)?;
            if runs_what_is_typed() {
                may_command(call_id, &s("text"))?;
            }
            crate::snippets::type_plain(&s("text"));
            if a["enter"].as_bool().unwrap_or(false) {
                std::thread::sleep(Duration::from_millis(60));
                hotkey("enter")?;
            }
            after_action();
            Ok(t("Yazıldı.", "Typed."))
        }
        "selected_text" => {
            allow(call_id)?;
            // an app with nothing selected copies nothing, and what was on the clipboard before is
            // not the selection
            crate::fg::selection().map(|g| g.chars().take(8000).collect()).ok_or_else(|| t("Seçili metin yok.", "Nothing is selected."))
        }
        "wait" => {
            let secs = num(a, "seconds").unwrap_or(1.0).clamp(0.2, 30.0);
            let end = std::time::Instant::now() + Duration::from_secs_f64(secs);
            while std::time::Instant::now() < end {
                if crate::moon::cancelled() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            after_action();
            Ok(t("Beklendi.", "Waited."))
        }
        _ => Err(format!("unknown tool {name}")),
    }
}

pub fn schema() -> Vec<Value> {
    let f = |name: &str, desc: &str, props: Value, req: &[&str]| json!({"type":"function","function":{"name":name,"description":desc,"parameters":{"type":"object","properties":props,"required":req}}});
    let x = json!({"type":"number","description":"Horizontal position in thousandths of the screen width, 0 (left) to 1000 (right)"});
    let y = json!({"type":"number","description":"Vertical position in thousandths of the screen height, 0 (top) to 1000 (bottom)"});
    let button = json!({"type":"string","enum":["left","right","middle"]});
    vec![
        f("look_at_screen", "See the screen: the window in front, its buttons and fields, and every line of text, each with its position (0–1000 grid). Only for work that really needs the screen (clicking in an app no other tool reaches, a game's menus, or the user asks what is on screen); never for music, opening or closing apps, files, settings or questions a tool or PowerShell can answer.", json!({"question": {"type":"string","description":"Optional: what you are looking for"}}), &[]),
        f("click", "Click at a position on screen (0–1000 grid).", json!({"x": x, "y": y, "button": button, "double": {"type":"boolean"}}), &["x", "y"]),
        f("click_text", "Click the text shown on screen (found with OCR), e.g. a button or link label.", json!({"text": {"type":"string"}, "nth": {"type":"integer","description":"Which match, top to bottom (default 1)"}, "button": button, "double": {"type":"boolean"}}), &["text"]),
        f("click_element", "Click a control of the window in front by its accessible name (as listed by look_at_screen).", json!({"name": {"type":"string"}, "role": {"type":"string","description":"Optional: button, edit, link, menuitem, tab, listitem, checkbox..."}}), &["name"]),
        f("move_mouse", "Move the mouse pointer (hover).", json!({"x": x, "y": y}), &["x", "y"]),
        f("drag", "Drag with the left button from one point to another.", json!({"from_x": x, "from_y": y, "to_x": x, "to_y": y}), &["from_x", "from_y", "to_x", "to_y"]),
        f("scroll", "Scroll the mouse wheel, optionally over a given point.", json!({"direction": {"type":"string","enum":["down","up","left","right"]}, "amount": {"type":"integer","description":"Wheel notches (default 5)"}, "x": x, "y": y}), &["direction"]),
        f("press_keys", "Press keys or shortcuts, e.g. \"ctrl+l\", \"alt+tab\", \"enter\", \"ctrl+shift+esc\". Several combos can be separated by commas.", json!({"keys": {"type":"string"}}), &["keys"]),
        f("type_here", "Type text at the keyboard focus (click the field first).", json!({"text": {"type":"string"}, "enter": {"type":"boolean","description":"Press Enter afterwards"}}), &["text"]),
        f("selected_text", "Read the text currently selected in the app in front.", json!({}), &[]),
        f("wait", "Wait for something to load.", json!({"seconds": {"type":"number"}}), &["seconds"]),
    ]
}

pub fn describe(name: &str, a: &Value) -> Option<(String, String, &'static str)> {
    let s = |k: &str| a[k].as_str().unwrap_or("").to_string();
    let n = |k: &str| a[k].as_f64().map(|v| format!("{v:.0}")).unwrap_or_default();
    Some(match name {
        "look_at_screen" => ("Ekrana bakılıyor".into(), "Looking at the screen".into(), "read"),
        "click" => (format!("Tıklanıyor ({}, {})", n("x"), n("y")), format!("Clicking ({}, {})", n("x"), n("y")), "execute"),
        "click_text" => (format!("“{}” tıklanıyor", s("text")), format!("Clicking “{}”", s("text")), "execute"),
        "click_element" => (format!("“{}” tıklanıyor", s("name")), format!("Clicking “{}”", s("name")), "execute"),
        "move_mouse" => ("Fare taşınıyor".into(), "Moving the mouse".into(), "execute"),
        "drag" => ("Sürükleniyor".into(), "Dragging".into(), "execute"),
        "scroll" => (format!("Kaydırılıyor: {}", s("direction")), format!("Scrolling {}", s("direction")), "execute"),
        "press_keys" => (format!("Tuşlar: {}", s("keys")), format!("Keys: {}", s("keys")), "execute"),
        "type_here" => ("Yazılıyor".into(), "Typing".into(), "edit"),
        "selected_text" => ("Seçili metin okunuyor".into(), "Reading the selection".into(), "read"),
        "wait" => (format!("{} sn bekleniyor", n("seconds")), format!("Waiting {} s", n("seconds")), "other"),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Reads this PC's own screens, so only run by hand: every screen, also one left of or above
    /// the main one (negative x or y), comes out whole and is a real picture, not black.
    #[test]
    #[ignore]
    fn every_screen_is_captured_where_it_is() {
        use windows::Win32::Foundation::{LPARAM, RECT};
        use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO};
        unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> windows::core::BOOL {
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(m, &mut mi).as_bool() {
                (*(l.0 as *mut Vec<RECT>)).push(mi.rcMonitor);
            }
            windows::core::BOOL(1)
        }
        let mut screens: Vec<RECT> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut screens as *mut _ as isize));
        }
        assert!(!screens.is_empty());
        for r in screens {
            let (w, h) = (r.right - r.left, r.bottom - r.top);
            let s = capture_rect(r.left, r.top, w, h).unwrap();
            assert_eq!((s.w, s.h), (w as u32, h as u32));
            let lit = s.bgra.chunks(4).step_by(97).filter(|p| p[0] > 8 || p[1] > 8 || p[2] > 8).count();
            eprintln!("screen at {},{} {w}x{h}: {lit} lit samples", r.left, r.top);
            assert!(lit > 0, "the screen at {},{} came out black", r.left, r.top);
        }
    }

    #[test]
    fn reads_its_own_elevation_and_looks_for_anti_cheat() {
        assert!(elevated(std::process::id()).is_some());
        // a second look within five seconds is the remembered one
        assert_eq!(anti_cheat(), anti_cheat());
    }

    fn w(text: &str, x: f64, y: f64) -> Word {
        Word { text: text.into(), x, y, w: 10.0 * text.len() as f64, h: 16.0 }
    }

    /// A screen left of the main one starts at negative x: the grid still runs 0–1000 across it,
    /// and a position read off it comes back to the same pixel.
    #[test]
    fn the_grid_lies_over_the_screen_the_task_works_on() {
        let left = (-1920, 0, 1920, 1080);
        assert_eq!(px_in(left, 0.0, 0.0), (-1920, 0));
        assert_eq!(px_in(left, 1000.0, 1000.0), (-1, 1079));
        assert_eq!(grid_in(left, -960.0, 540.0), (500, 500));
        assert_eq!(grid_in(left, -1.0, 1079.0), (1000, 1000));
        for g in [0.0, 1.0, 333.0, 999.0, 1000.0] {
            let (x, y) = px_in((0, 0, 1366, 768), g, g);
            let back = grid_in((0, 0, 1366, 768), x as f64, y as f64);
            assert!((back.0 - g as i32).abs() <= 1 && (back.1 - g as i32).abs() <= 1, "{g} came back as {back:?}");
        }
        let above = (0, -1440, 2560, 1440);
        let (x, y) = px_in(above, 250.0, 750.0);
        assert_eq!(grid_in(above, x as f64, y as f64), (250, 750));
        assert!(inside(left, -1.0, 0.0) && !inside(left, 0.0, 0.0));
        // a grid position past the edge stays on that screen
        assert_eq!(px_in(left, 1200.0, -50.0), (-1, 0));
    }

    #[test]
    fn keys_are_read_as_models_write_them() {
        assert_eq!(combos("ctrl + c, alt+tab"), ["ctrl+c", "alt+tab"]);
        assert_eq!(combos("ctrl+shift+s"), ["ctrl+shift+s"]);
        assert_eq!(combos("enter enter"), ["enter", "enter"]);
        assert_eq!(vk_of("ArrowDown"), Some((0x28, true)));
        assert_eq!(vk_of("plus"), Some((0xBB, false)));
        assert_eq!(notches(&json!({})), 5);
        assert_eq!(notches(&json!({"amount": 1e12})), 50);
        assert_eq!(notches(&json!({"amount": -3})), 3);
        assert_eq!(notches(&json!({"amount": "0"})), 1);
    }

    #[test]
    fn finds_text_and_keys() {
        let lines = vec![vec![w("File", 20.0, 10.0), w("Edit", 60.0, 10.0)], vec![w("Save", 30.0, 300.0), w("as", 60.0, 300.0)], vec![w("Save", 500.0, 600.0)]];
        assert_eq!(find_text(&lines, "edit", 1).map(|p| p.0 as i32), Some(60));
        let (_, y) = find_text(&lines, "save", 2).unwrap();
        assert_eq!(y as i32, 600, "second match from the top");
        assert!(find_text(&lines, "save as", 1).is_some_and(|p| p.1 as i32 == 300));
        assert!(find_text(&lines, "open", 1).is_none());
        assert_eq!(vk_of("ctrl"), Some((0x11, false)));
        assert_eq!(vk_of("F5"), Some((0x74, false)));
        assert_eq!(vk_of("a"), Some((0x41, false)));
        assert_eq!(vk_of("left"), Some((0x25, true)));
        assert!(vk_of("nope").is_none());
        assert!(hotkey("ctrl+nope").is_err());
    }

    /// Real screen on the Windows runner: capture it, read it with OCR and list controls.
    #[test]
    fn reads_the_real_screen() {
        if !crate::procs::desktop_tests() {
            return;
        }
        let _ui = crate::procs::UI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = std::process::Command::new("notepad").spawn();
        // Notepad can take a while to show on a fresh runner, and the typing has to go to it, not
        // to the runner's console in front
        use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};
        let notepad = (0..40).find_map(|_| {
            std::thread::sleep(Duration::from_millis(250));
            let w = crate::procs::windows().into_iter().find(|w| w.exe.fold().contains("notepad"))?;
            let h = windows::Win32::Foundation::HWND(w.hwnd as _);
            let _ = unsafe { SetForegroundWindow(h) };
            std::thread::sleep(Duration::from_millis(150));
            (unsafe { GetForegroundWindow() } == h).then_some(h)
        });
        let ahead = || notepad.is_some_and(|h| unsafe { GetForegroundWindow() } == h);
        let mut shot = None;
        // a window just opened can miss what is typed into it, and a slow runner draws it late
        for _ in 0..5 {
            if ahead() {
                crate::snippets::type_plain("FoolMoon screen reading test 12345\n");
            }
            std::thread::sleep(Duration::from_millis(600));
            let s = shot.insert(capture_task().expect("capture"));
            if !ahead() || ocr(s).map_or(true, |l| find_text(&l, "12345", 1).is_some()) {
                break;
            }
        }
        let shot = shot.unwrap();
        // A runner's own windows sometimes come up over Notepad meanwhile, and the picture then
        // shows them: the words are read back only when Notepad was still in front for it.
        let front = ahead();
        assert!(shot.w > 100 && shot.h > 100);
        let url = jpeg_url(&shot, 1280).unwrap();
        assert!(url.starts_with("data:image/jpeg;base64,") && url.len() > 2000);
        match ocr(&shot) {
            Ok(lines) => {
                let text = ocr_text(&lines, 200);
                println!("--- OCR ---\n{text}");
                if front {
                    assert!(text.fold().contains("12345") || text.fold().contains("foolmoon"), "typed text read back");
                    assert!(find_text(&lines, "12345", 1).is_some());
                    let lines = ocr_task(&shot).unwrap();
                    let (x, y) = find_text(&lines, "12345", 1).unwrap();
                    assert!(inside(area(), x, y), "a word is placed on the task's screen");
                } else {
                    println!("Notepad was not in front when the picture was taken on this runner, so nothing is read back");
                }
            }
            Err(e) => println!("OCR not available on this runner: {e}"),
        }
        let (title, els) = elements(80).unwrap_or_default();
        println!("--- front window: {title} ---\n{}", elements_text(&els));
        let _ = std::process::Command::new("taskkill").args(["/IM", "notepad.exe", "/F"]).output();
    }
}

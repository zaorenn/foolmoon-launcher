//! The notch window is wider and taller than the visible pill so the pill can grow without the
//! window resizing. Clicks outside the pill must reach the apps underneath, so a small poll loop
//! turns click-through on whenever the cursor is outside the pill's rectangle.

use crate::Lock;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindowVisible, IsZoomed, GWL_STYLE, WS_CAPTION};

/// Pill rectangle in CSS pixels relative to the notch window: x, y, w, h.
pub static HIT: Mutex<(f64, f64, f64, f64)> = Mutex::new((0.0, 0.0, 0.0, 0.0));

/// Wide enough for the open notch plus the side pager beside it, even at 120% scale ((600/2 + 8 + ~168) * 1.2 ≈ 1143 px).
pub const W: f64 = 1160.0;
/// Tall enough for the assistant's whole conversation, even at 120% scale; everything outside the pill lets clicks through.
pub const H: f64 = 660.0;

/// Where the notch sits: "island" (floating at the top), "top" (flush with the top edge) or
/// "bottom" (just above the taskbar, opening upwards).
static PLACE: Mutex<String> = Mutex::new(String::new());

pub fn set_place(win: &WebviewWindow, place: &str) {
    *PLACE.guard() = place.to_string();
    self::place(win);
}

pub fn place(win: &WebviewWindow) {
    let Some((x, y)) = spot(win) else { return };
    let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
    // sized after the move, once the window has the main screen's scale
    let _ = win.set_size(tauri::LogicalSize::new(W, H));
}

/// Where the notch belongs now: the middle of the main screen's top (or bottom), in its pixels.
fn spot(win: &WebviewWindow) -> Option<(i32, i32)> {
    let m = win.primary_monitor().ok()??;
    let s = m.scale_factor();
    let (size, pos) = (m.size(), m.position());
    // In the main screen's own pixels: a logical position would be turned into pixels with the
    // scale of the screen the window is on now, which is off when the two screens differ.
    let x = pos.x as f64 + (size.width as f64 - W * s) / 2.0;
    let y = if PLACE.guard().as_str() == "bottom" {
        let wa = m.work_area();
        wa.position.y as f64 + wa.size.height as f64 - H * s
    } else {
        pos.y as f64
    };
    Some((x.round() as i32, y.round() as i32))
}

/// The pill's rectangle on the screen in physical pixels (left, top, right, bottom), while it shows.
pub fn pill_on_screen(app: &AppHandle) -> Option<(f64, f64, f64, f64)> {
    let win = app.get_webview_window("notch")?;
    if !win.is_visible().ok()? {
        return None;
    }
    let (pos, s) = (win.outer_position().ok()?, win.scale_factor().ok()?);
    let (x, y, w, h) = *HIT.guard();
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (left, top) = (pos.x as f64 + x * s, pos.y as f64 + y * s);
    Some((left, top, left + w * s, top + h * s))
}

/// A game or a video covers the whole primary screen (where the notch lives). The desktop and the
/// shell count as nothing, and so do FoolMoon's own windows. A maximised window with a title bar is
/// not fullscreen, even when an auto-hidden taskbar lets it cover the screen.
pub(crate) fn fullscreen_in_front() -> bool {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() {
            return false;
        }
        let titled = GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION.0 == WS_CAPTION.0;
        if titled && IsZoomed(h).as_bool() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(h, &mut cls);
        let cls = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
        if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
            return false;
        }
        let mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() || mi.dwFlags & 1 == 0 {
            return false; // not the primary monitor (MONITORINFOF_PRIMARY)
        }
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_err() {
            return false;
        }
        let m = mi.rcMonitor;
        r.left <= m.left && r.top <= m.top && r.right >= m.right && r.bottom >= m.bottom
    }
}

/// What is in front: "fs" (a game or a video filling the screen), "app" (any other window) or
/// "desk" (the desktop, the taskbar, Start). None for FoolMoon's own windows, which change nothing.
pub(crate) fn front_kind() -> Option<&'static str> {
    unsafe {
        let h = GetForegroundWindow();
        if h.is_invalid() {
            return Some("desk");
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == std::process::id() {
            return None;
        }
        let mut cls = [0u16; 64];
        let n = GetClassNameW(h, &mut cls);
        let cls = String::from_utf16_lossy(&cls[..n.max(0) as usize]);
        if matches!(cls.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "ForegroundStaging" | "MultitaskingViewFrame" | "TaskListThumbnailWnd") {
            return Some("desk");
        }
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
            return Some("desk");
        }
    }
    Some(if fullscreen_in_front() { "fs" } else { "app" })
}

/// MoonGet's downloads as it last wrote them (the shared `downloads.json`), for the notch's ring.
fn downloads() -> Option<serde_json::Value> {
    foolmoon_core::shared::read(&foolmoon_core::shared::path("downloads.json"))
}

/// The notch asks once its page is up; after that each change of the file comes to it as `downloads`. Nothing runs in between:
/// Windows says when the file changes.
#[tauri::command]
pub fn notch_downloads() -> Option<serde_json::Value> {
    downloads()
}

/// MoonTask's quiet watch (the shared `hog.json`): a program keeping the processor busy for a long while.
fn hog() -> Option<serde_json::Value> {
    foolmoon_core::shared::read(&foolmoon_core::shared::path("hog.json"))
}

#[tauri::command]
pub fn notch_hog() -> Option<serde_json::Value> {
    hog()
}

/// "closed", "still" or "gone" (src-tauri/src/procs.rs `close_busy`).
#[tauri::command]
pub async fn hog_close(pid: u32, name: String, force: bool) -> String {
    tauri::async_runtime::spawn_blocking(move || crate::procs::close_busy(pid, &name, force)).await.unwrap_or("still").to_string()
}

/// "Leave it alone": MoonTask tells about this program no more (the shared `system.json` list `hogQuiet`).
#[tauri::command]
pub fn hog_quiet(name: String) {
    let name = name.to_ascii_lowercase();
    let _ = foolmoon_core::shared::update(&foolmoon_core::shared::path("system.json"), |m| {
        let list = m.entry("hogQuiet").or_insert_with(|| serde_json::json!([]));
        let Some(l) = list.as_array_mut() else { return false };
        if l.iter().any(|x| x.as_str() == Some(name.as_str())) {
            return false;
        }
        l.push(serde_json::json!(name));
        true
    });
}

/// Programs currently ignored by MoonTask's busy-program watch (`system.json` `hogQuiet`).
#[tauri::command]
pub fn hog_quiet_list() -> Vec<String> {
    foolmoon_core::shared::read::<serde_json::Map<String, serde_json::Value>>(&foolmoon_core::shared::path("system.json"))
        .and_then(|m| m.get("hogQuiet")?.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()))
        .unwrap_or_default()
}

/// Re-enables MoonTask's busy-program warnings for `name` (removes it from `hogQuiet`).
#[tauri::command]
pub fn hog_quiet_remove(name: String) -> Vec<String> {
    let key = name.to_ascii_lowercase();
    let _ = foolmoon_core::shared::update(&foolmoon_core::shared::path("system.json"), |m| {
        let Some(l) = m.get_mut("hogQuiet").and_then(|v| v.as_array_mut()) else { return false };
        let before = l.len();
        l.retain(|x| x.as_str().is_none_or(|s| !s.eq_ignore_ascii_case(&key)));
        l.len() != before
    });
    hog_quiet_list()
}

/// The Sounds switch of FoolMoon's Settings, told to the family (the shared `system.json`, flag `sounds`): MoonFiles' sound for a
/// long copy keeps quiet when it is off. Called by Settings when it changes and once at start.
#[tauri::command]
pub fn set_sounds(on: bool) -> Result<(), String> {
    foolmoon_core::shared::set_flag("sounds", on).map_err(|e| e.to_string())
}

/// What the day's record keeps of the news (src-tauri/src/day.rs): a finished download, a busy program.
fn note_the_day(event: &str, v: &serde_json::Value) {
    if event == "downloads" {
        if let Some(f) = v.get("finished").filter(|f| !f.is_null()) {
            let (name, at) = (f.get("name").and_then(|x| x.as_str()).unwrap_or(""), f.get("at").and_then(|x| x.as_u64()).unwrap_or(0));
            // (a finish from before FoolMoon started is MoonGet's old news)
            if !name.is_empty() && at + 60_000 > crate::notes::now() {
                crate::day::downloaded(name, at);
            }
        }
    } else if let Some(h) = v.get("hog").filter(|h| !h.is_null()) {
        crate::day::busy(h.get("name").and_then(|x| x.as_str()).unwrap_or(""), h.get("pid").and_then(|x| x.as_u64()).unwrap_or(0));
    }
}

fn active_space() -> Option<serde_json::Value> {
    let sp: serde_json::Value = foolmoon_core::shared::read(&foolmoon_core::shared::dir().join("spaces.json"))?;
    let active = sp["active"].as_str()?;
    let item = sp["list"].as_array()?.iter().find(|s| s["id"].as_str() == Some(active))?;
    Some(serde_json::json!({
        "id": active,
        "name": item["name"].as_str().unwrap_or(""),
        "stone": item["stone"].as_str().unwrap_or(""),
    }))
}

#[tauri::command]
pub fn active_space_now() -> Option<serde_json::Value> {
    active_space()
}

pub fn watch_spaces(app: AppHandle) {
    if let Some(v) = active_space() {
        let _ = app.emit_to("notch", "space-changed", v);
    }
    match foolmoon_core::shared::watch(&["spaces.json"], move |_| {
        if let Some(v) = active_space() {
            let _ = app.emit_to("notch", "space-changed", v);
        }
    }) {
        Ok(w) => std::mem::forget(w),
        Err(e) => crate::logs::write("foolmoon", &format!("spaces.json is not watched: {e}")),
    }
}

pub fn watch_downloads(app: AppHandle) {
    match foolmoon_core::shared::watch(&["downloads.json", "hog.json"], move |file| {
        let (event, v) = if file == "hog.json" { ("hog", hog()) } else { ("downloads", downloads()) };
        if let Some(v) = &v {
            note_the_day(event, v);
        }
        if let Some(v) = v {
            let _ = app.emit_to("notch", event, v);
        }
    }) {
        Ok(w) => std::mem::forget(w), // for as long as FoolMoon runs
        Err(e) => crate::logs::write("foolmoon", &format!("MoonGet's downloads are not watched: {e}")),
    }
}

/// Tells the other FoolMoon apps whether the notch is up (the shared `system.json`, flag `launcherNotch`): MoonFiles' dock island
/// then leaves the music to it. Written only when it changes.
fn tell_shown(on: bool) {
    static LAST: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    let code = if on { 2 } else { 1 };
    if LAST.swap(code, std::sync::atomic::Ordering::Relaxed) == code {
        return;
    }
    let _ = foolmoon_core::shared::set_flag("launcherNotch", on);
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut through: Option<bool> = None;
        let mut last_check = std::time::Instant::now();
        let mut full: Option<bool> = None;
        let mut front: &str = "";
        let mut at_edge = false;
        // since when the cursor rests at the middle of the edge; the grip of a notch thrown away comes out for it (fling.tsx)
        let mut resting: Option<std::time::Instant> = None;
        let mut gripped = false;
        let mut checks: u32 = 0;
        // looks in a row that found the cursor outside while the notch still took it
        let mut out_for: u32 = 0;
        // A quick look while the cursor is near the pill, a slow one while it is elsewhere: the
        // margin is wide enough that the cursor cannot cross it between two slow looks.
        let mut wait = 33;
        loop {
            std::thread::sleep(Duration::from_millis(wait));
            let Some(win) = app.get_webview_window("notch") else { continue };
            if checks.is_multiple_of(60) {
                tell_shown(win.is_visible().unwrap_or(false));
            }
            // Show Desktop (Win+D) and fullscreen apps can minimize the notch; bring it back.
            if last_check.elapsed() > Duration::from_millis(500) {
                last_check = std::time::Instant::now();
                if win.is_minimized().unwrap_or(false) {
                    let _ = win.unminimize();
                    place(&win);
                    let _ = win.set_always_on_top(true);
                    through = None;
                }
                // The notch decides from its settings whether to step aside for a fullscreen app,
                // and whether to while any app is in front. Said again every few seconds too: a
                // notch page that was still loading (at start, or reloaded) missed the first word.
                checks = checks.wrapping_add(1);
                let again = checks.is_multiple_of(8);
                // A laptop docked or undocked, another main screen, a new resolution or scale: the
                // notch goes back to the middle of the main screen. It stayed where it was, off
                // centre or on a screen no longer there.
                if checks.is_multiple_of(4) {
                    if let (Some(t), Ok(p)) = (spot(&win), win.outer_position()) {
                        if (p.x, p.y) != t {
                            place(&win);
                        }
                    }
                }
                let fs = fullscreen_in_front();
                if checks.is_multiple_of(3) {
                    crate::away::look(&app, fs);
                }
                if full != Some(fs) || again {
                    full = Some(fs);
                    let _ = app.emit_to("notch", "notch-fs", fs);
                }
                if let Some(k) = front_kind() {
                    if k != front || again {
                        front = k;
                        let _ = app.emit_to("notch", "notch-front", k);
                    }
                }
            }
            let (Ok(pos), Ok(scale)) = (win.outer_position(), win.scale_factor()) else { continue };
            let mut p = POINT::default();
            if unsafe { GetCursorPos(&mut p) }.is_err() {
                continue;
            }
            let (x, y, w, h) = *HIT.guard();
            let cx = (p.x - pos.x) as f64 / scale;
            let cy = (p.y - pos.y) as f64 / scale;
            let away = x < -500.0;
            let is_fs = full == Some(true);
            // Two edges, not one: the cursor comes in at the pill's own edge and goes out only a little way past it, after two
            // looks in a row. With one edge a cursor resting on the pill's border (or the pill drawing itself a pixel smaller
            // while it springs) went in and out many times a second, and each time click-through flipped: the cursor flickered,
            // and the notch's hover state with it.
            let took = through == Some(false);
            let m = if took { 14.0 } else { 3.0 };
            let top_flush = PLACE.guard().as_str() == "top";
            let y_min = if top_flush { 0.0 } else { y - m };
            let within = !away && w > 0.0 && h > 0.0 && cx >= x - m && cx <= x + w + m && cy >= y_min && cy <= y + h + m + 2.0;
            out_for = if within { 0 } else { out_for + 1 };
            let inside = within || (took && !away && out_for < 2);
            let near = !away && cx >= x - 160.0 && cx <= x + w + 160.0 && cy >= y - 160.0 && cy <= y + h + 160.0;
            // While the notch has stepped aside for an ordinary app, the pointer at the screen's
            // edge brings it back. Never peek during a fullscreen game or video, so moving the
            // mouse to the top of the screen never opens the notch or steals clicks in-game.
            let low = PLACE.guard().as_str() == "bottom";
            let edge = !is_fs && away && (0.0..=W).contains(&cx) && if low { cy >= H - 3.0 } else { cy <= 2.0 };
            if edge != at_edge {
                at_edge = edge;
                if edge {
                    let _ = app.emit_to("notch", "notch-peek", ());
                }
            }
            // Only a rest there, not a click on a tab of a window that fills the screen.
            if edge && (cx - W / 2.0).abs() <= 110.0 {
                let since = *resting.get_or_insert_with(std::time::Instant::now);
                if !gripped && since.elapsed() >= Duration::from_millis(260) {
                    gripped = true;
                    let _ = app.emit_to("notch", "notch-grip", ());
                }
            } else {
                resting = None;
                gripped = false;
            }
            let near = near || (!is_fs && away && (0.0..=W).contains(&cx) && if low { cy >= H - 60.0 } else { cy <= 60.0 });
            wait = if near { 33 } else { 110 };
            if through != Some(!inside) {
                through = Some(!inside);
                let _ = win.set_ignore_cursor_events(!inside);
                let _ = app.emit_to("notch", "notch-hover", inside);
            }
        }
    });
}

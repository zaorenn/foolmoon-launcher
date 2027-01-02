//! The notch window is wider and taller than the visible pill so the pill can grow without the
//! window resizing. Clicks outside the pill must reach the apps underneath, so a small poll loop
//! turns click-through on whenever the cursor is outside the pill's rectangle.

use crate::Lock;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetCursorPos, GetForegroundWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed, SetWindowPos, GWL_STYLE, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, WS_CAPTION};

/// Pill rectangle in CSS pixels relative to the notch window: x, y, w, h.
pub static HIT: Mutex<(f64, f64, f64, f64)> = Mutex::new((0.0, 0.0, 0.0, 0.0));

/// The taskbar's islands, like `BESIDE`.
pub static ISLES: Mutex<Vec<(f64, f64, f64, f64)>> = Mutex::new(Vec::new());
/// The small island of the call that goes on, beside the notch. Its buttons take clicks, but a pointer on it does not open the notch.
pub static BESIDE: Mutex<(f64, f64, f64, f64)> = Mutex::new((0.0, 0.0, 0.0, 0.0));

/// Whether a point lies on a rectangle, or no more than `m` past its edge.
fn lies_on((x, y, w, h): (f64, f64, f64, f64), cx: f64, cy: f64, m: f64) -> bool {
    w > 0.0 && h > 0.0 && cx >= x - m && cx <= x + w + m && cy >= y - m && cy <= y + h + m
}

/// Wide enough for the open notch plus the side pager beside it, even at 120% scale ((600/2 + 8 + ~168) * 1.2 ≈ 1143 px).
pub const W: f64 = 1160.0;
/// Tall enough for the assistant's whole conversation, even at 120% scale; everything outside the pill lets clicks through.
pub const H: f64 = 660.0;

/// With the taskbar's islands beside the open notch.
const WIDE: f64 = 1500.0;
static WITH_ISLES: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The window's width for a screen this wide (both in page pixels).
fn width(screen: f64) -> f64 {
    if WITH_ISLES.load(std::sync::atomic::Ordering::Relaxed) { WIDE.min(screen).max(W) } else { W }
}

pub fn set_isles(win: &WebviewWindow, on: bool) {
    if WITH_ISLES.swap(on, std::sync::atomic::Ordering::Relaxed) != on {
        place(win);
    }
}

/// Where the notch sits: "island" (floating at the top), "top" (flush with the top edge) or
/// "bottom" (just above the taskbar, opening upwards).
static PLACE: Mutex<String> = Mutex::new(String::new());

pub fn set_place(win: &WebviewWindow, place: &str) {
    *PLACE.guard() = place.to_string();
    self::place(win);
}

/// Windows leave room for a taskbar at the lower edge of the main screen.
pub fn band(win: &WebviewWindow) -> bool {
    let Ok(Some(m)) = win.primary_monitor() else { return false };
    let wa = m.work_area();
    (m.position().y + m.size().height as i32) - (wa.position.y + wa.size.height as i32) >= 24
}

pub fn place(win: &WebviewWindow) {
    let Some((x, y)) = spot(win) else { return };
    let _ = win.set_position(tauri::PhysicalPosition::new(x, y));
    // sized after the move, once the window has the main screen's scale
    let s = win.primary_monitor().ok().flatten().map_or(W, |m| m.size().width as f64 / m.scale_factor());
    let _ = win.set_size(tauri::LogicalSize::new(width(s), H));
}

/// Where the notch belongs now: the middle of the main screen's top (or bottom), in its pixels.
fn spot(win: &WebviewWindow) -> Option<(i32, i32)> {
    let m = win.primary_monitor().ok()??;
    let s = m.scale_factor();
    let (size, pos) = (m.size(), m.position());
    // In the main screen's own pixels: a logical position would be turned into pixels with the
    // scale of the screen the window is on now, which is off when the two screens differ.
    let x = pos.x as f64 + (size.width as f64 - width(size.width as f64 / s) * s) / 2.0;
    let at = PLACE.guard().clone();
    let y = if at == "taskbar" {
        // over the Windows taskbar, at the screen's very edge
        pos.y as f64 + size.height as f64 - H * s
    } else if at == "bottom" {
        let wa = m.work_area();
        wa.position.y as f64 + wa.size.height as f64 - H * s
    } else {
        pos.y as f64
    };
    Some((x.round() as i32, y.round() as i32))
}

/// The pill's rectangle on the screen in physical pixels (left, top, right, bottom), while it shows.
pub fn pill_on_screen(app: &AppHandle) -> Option<(f64, f64, f64, f64)> {
    let Some(win) = app.get_webview_window("notch") else {
        let ((at, k), (x, y, w, h)) = (crate::doze::lay().filter(|_| crate::face::seen())?, *HIT.guard());
        return Some((at.left as f64 + x * k, at.top as f64 + y * k, at.left as f64 + (x + w) * k, at.top as f64 + (y + h) * k));
    };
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

/// A game or a video covers the whole primary screen (where the notch lives).
pub(crate) fn fullscreen_in_front() -> bool {
    fills_a_screen(true)
}

/// A game or a video covers a whole screen, `primary`: the main one. The desktop and the shell count as nothing, and so do
/// FoolMoon's own windows. A maximised window with a title bar is not fullscreen, even when an auto-hidden taskbar lets it
/// cover the screen.
pub(crate) fn fills_a_screen(primary: bool) -> bool {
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
        covers_its_screen(h, primary)
    }
}

/// A window lies over the whole of its screen, `primary`: and that is the main one.
fn covers_its_screen(h: HWND, primary: bool) -> bool {
    unsafe {
        let mon = MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() || (primary && mi.dwFlags & 1 == 0) {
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

/// A game or a film fills a screen, in front or behind what one went to for a moment: it still draws, and needs the graphics card.
pub(crate) fn game_open() -> bool {
    use std::sync::atomic::{AtomicIsize, Ordering};
    static LAST: AtomicIsize = AtomicIsize::new(0);
    if fills_a_screen(false) {
        LAST.store(unsafe { GetForegroundWindow() }.0 as isize, Ordering::Relaxed);
        return true;
    }
    let h = HWND(LAST.load(Ordering::Relaxed) as *mut _);
    let there = unsafe { !h.is_invalid() && IsWindowVisible(h).as_bool() && !IsIconic(h).as_bool() } && covers_its_screen(h, false);
    if !there {
        LAST.store(0, Ordering::Relaxed);
    }
    there
}

/// `front_kind`, or "site" where a MoonBrowser that fills the main screen lies under the notch.
pub(crate) fn front_seen(notch: HWND, lay: Option<(RECT, f64)>) -> Option<&'static str> {
    let k = front_kind()?;
    let mut r = RECT::default();
    let at = lay.or_else(|| unsafe { GetWindowRect(notch, &mut r).is_ok().then(|| (r, GetDpiForWindow(notch).max(96) as f64 / 96.0)) });
    Some(if k != "fs" && at.is_some_and(|(r, s)| crate::site::under(r, s)) { "site" } else { k })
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
    let now = crate::notes::now();
    together(foolmoon_core::shared::read(&foolmoon_core::shared::path("downloads.json")), &crate::loads::web(now), now)
}
/// MoonGet's and what the browser saves by itself, as one ring.
fn together(get: Option<serde_json::Value>, web: &[serde_json::Value], now: u64) -> Option<serde_json::Value> {
    if web.is_empty() {
        return get;
    }
    let mut v = get.unwrap_or_else(|| serde_json::json!({"at": 0, "active": 0, "done": 0, "total": 0, "speed": 0, "finished": null}));
    let runs: Vec<_> = web.iter().filter(|l| l["state"] == "active").collect();
    if !runs.is_empty() {
        // (a MoonGet that is gone counts no more)
        let gone = v["at"].as_u64().unwrap_or(0) + 15_000 < now;
        for k in ["active", "done", "total", "speed"] {
            let sum: u64 = runs.iter().map(|l| if k == "active" { 1 } else { l[k].as_u64().unwrap_or(0) }).sum();
            v[k] = (sum + if gone { 0 } else { v[k].as_u64().unwrap_or(0) }).into();
        }
        v["at"] = now.into();
    }
    if let Some(l) = web.iter().filter(|l| l["state"] == "complete").max_by_key(|l| l["at"].as_u64()).filter(|l| l["at"].as_u64() > v["finished"]["at"].as_u64()) {
        v["finished"] = serde_json::json!({"name": l["name"], "at": l["at"], "path": l["path"]});
    }
    Some(v)
}

#[cfg(test)]
#[test]
fn the_ring_counts_moonget_and_the_browser_together() {
    use serde_json::json;
    let get = |at: u64| json!({"at": at, "active": 1, "done": 10, "total": 100, "speed": 5, "finished": {"name": "old", "at": 50}});
    let web = [json!({"state": "active", "done": 20, "total": 40, "speed": 1, "at": 0}), json!({"state": "complete", "name": "new", "path": "C:\\new", "at": 60})];
    let n = |v: &serde_json::Value| ["active", "done", "total", "speed"].map(|k| v[k].as_u64().unwrap());
    assert_eq!(together(Some(get(100_000)), &[], 100_000), Some(get(100_000)));
    let both = together(Some(get(100_000)), &web, 100_000).unwrap();
    assert_eq!((n(&both), both["finished"]["name"].as_str()), ([2, 30, 140, 6], Some("new")));
    // a MoonGet that is gone, or none at all
    for g in [Some(get(1)), None] {
        assert_eq!(n(&together(g, &web, 100_000).unwrap()), [1, 20, 40, 1]);
    }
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

/// Something long is over in one of our apps while nobody looked at it (foolmoon_core::done).
fn over(app: &AppHandle) {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let Some(d) = foolmoon_core::done::last() else { return };
    // (a file may be seen changing twice, and what was over long ago is no news)
    if d.at + 60_000 < crate::notes::now() || LAST.swap(d.at, std::sync::atomic::Ordering::Relaxed) == d.at || !crate::family::has_app(&d.app) {
        return;
    }
    let mut m = crate::messages::Message { id: crate::messages::next_id(), app: "MoonTerm".into(), from: over_said(&d), text: d.title.clone(), time: d.at, open: true, ..Default::default() };
    crate::notices::mark(&mut m);
    crate::inbox::add(app, m, crate::inbox::Way::Family(d.app), true);
}

/// "Bitti · 2 dk 5 sn".
fn over_said(d: &foolmoon_core::done::Done) -> String {
    let t = crate::tools::t;
    let (h, m, s) = (d.secs / 3600, d.secs / 60 % 60, d.secs % 60);
    let long = match (h, m) {
        (0, 0) => t(&format!("{s} sn"), &format!("{s} s")),
        (0, _) => t(&format!("{m} dk {s} sn"), &format!("{m} min {s} s")),
        _ => t(&format!("{h} sa {m} dk"), &format!("{h} h {m} min")),
    };
    format!("{} · {long}", if d.ok { t("Komut bitti", "Command finished") } else { t("Komut hata verdi", "Command failed") })
}

pub fn watch_downloads(app: AppHandle) {
    match foolmoon_core::shared::watch(&["downloads.json", "loads.moonbrowser.json", "hog.json", crate::site::FILE, foolmoon_core::done::FILE], move |file| {
        if file == foolmoon_core::done::FILE {
            return over(&app);
        }
        if file == crate::site::FILE {
            let _ = app.emit_to("notch", "site", crate::site::read());
            return;
        }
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

/// When the pointer came to the notch, until the notch says it has drawn itself open.
static CAME: Mutex<Option<Instant>> = Mutex::new(None);

/// The notch is open on the screen. One that took its time is written down: it says how long, and that it was seen.
pub fn opened() {
    let Some(t) = CAME.guard().take() else { return };
    let ms = t.elapsed().as_millis();
    if ms > 150 {
        crate::logs::write("foolmoon", &format!("the notch opened {ms} ms after the pointer came to it"));
    }
}

/// How long until the next look at the pointer. While it moves, at every frame of the screen: a quick hand is at the notch long
/// before a tenth of a second is over. Lying still it can go nowhere, and a look now and then is enough. Pure.
fn next_look(still: Duration, near: bool) -> Duration {
    Duration::from_millis(if still < Duration::from_millis(400) {
        12
    } else if near {
        45
    } else if still < Duration::from_secs(60) {
        100
    } else {
        // nobody at the mouse for a minute: half as often
        200
    })
}

fn button_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON, VK_RBUTTON};
    [VK_LBUTTON, VK_RBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0)
}

/// Something is carried across the screen: while it is, Windows draws its picture at the pointer in a window of its own, whatever
/// program it comes from. A window that is moved or words being selected have none.
fn carrying() -> bool {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::FindWindowExW;
    let mut at = None;
    // (a program may keep an old one, hidden: any that is shown counts, and there are never many)
    for _ in 0..32 {
        let Ok(h) = (unsafe { FindWindowExW(None, at, w!("SysDragImage"), None) }) else { return false };
        if unsafe { IsWindowVisible(h) }.as_bool() {
            return true;
        }
        at = Some(h);
    }
    false
}

/// What the notch hears of a thing carried anywhere on the screen: that it was picked up, and that it was let go.
#[derive(Default)]
struct Carry {
    /// The button went down on the notch itself: what is taken out of it does not open it.
    own: bool,
    down: bool,
    on: bool,
}

impl Carry {
    /// One look: is the button down, is the pointer on the notch, and is something carried (asked for only when it matters).
    /// Answers what to say, if anything. Pure but for the question.
    fn look(&mut self, down: bool, inside: bool, carried: impl FnOnce() -> bool) -> Option<bool> {
        if down && !self.down {
            self.own = inside;
        }
        self.down = down;
        let on = down && !self.own && (self.on || carried());
        (on != self.on).then(|| {
            self.on = on;
            on
        })
    }
}

/// Lets the mouse through the window, or not, at once.
pub(crate) fn pass(h: HWND, on: bool) {
    use windows::Win32::UI::WindowsAndMessaging::{SetWindowLongPtrW, GetWindowLongPtrW, GWL_EXSTYLE, WS_EX_LAYERED, WS_EX_TRANSPARENT};
    unsafe {
        let was = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let bits = (WS_EX_TRANSPARENT | WS_EX_LAYERED).0 as isize;
        let now = if on { was | bits } else { was & !(WS_EX_TRANSPARENT.0 as isize) };
        if now != was {
            SetWindowLongPtrW(h, GWL_EXSTYLE, now);
        }
    }
}

/// Whether the cursor over the notch has come to it: it slows down there, or it stays. One that shoots across on its way to a tab of
/// the browser does not open it. `step`: how far it went since the last look. Pure.
fn comes(step: f64, over: Duration) -> bool {
    step < 6.0 || over >= Duration::from_millis(45)
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        // asked for once: every question to the window itself waits until the main thread has time for it
        let mut hwnd = HWND::default();
        let mut was_at = POINT::default();
        let mut moved = Instant::now();
        let mut through: Option<bool> = None;
        // (the call's island beside it takes clicks as well)
        let mut clicks: Option<bool> = None;
        let mut last_check = Instant::now();
        let mut raised = Instant::now();
        let mut full: Option<bool> = None;
        let mut front: &str = "";
        let mut at_edge = false;
        // since when the cursor rests at the middle of the edge; the grip of a notch thrown away comes out for it (fling.tsx)
        let mut resting: Option<Instant> = None;
        let mut gripped = false;
        let mut checks: u32 = 0;
        // since when the cursor is over the notch, and since when it is not
        let mut over: Option<Instant> = None;
        let mut out: Option<Instant> = None;
        let mut corners = crate::corners::Watch::default();
        let mut held = false;
        let mut carry = Carry::default();
        let mut wait = Duration::from_millis(33);
        loop {
            std::thread::sleep(wait);
            // (its page may rest, doze.rs: then only what brings it back is looked for, where its window was)
            let win = app.get_webview_window("notch");
            let lay = if win.is_none() { crate::doze::lay() } else { None };
            if win.is_none() {
                hwnd = HWND::default();
                (through, clicks) = (None, None);
                if lay.is_none() {
                    crate::site::mine(false);
                    wait = Duration::from_millis(100);
                    continue;
                }
            }
            if let Some(win) = win.as_ref().filter(|_| !unsafe { IsWindow(Some(hwnd)) }.as_bool()) {
                let Ok(h) = win.hwnd() else { continue };
                hwnd = HWND(h.0);
            }
            // Show Desktop (Win+D) and fullscreen apps can minimize the notch; bring it back.
            if last_check.elapsed() > Duration::from_millis(500) {
                last_check = Instant::now();
                if let Some(win) = &win {
                    if checks.is_multiple_of(4) {
                        tell_shown(unsafe { IsWindowVisible(hwnd) }.as_bool());
                    }
                    if unsafe { IsIconic(hwnd) }.as_bool() {
                        let _ = win.unminimize();
                        place(win);
                        let _ = win.set_always_on_top(true);
                        through = None;
                    }
                }
                // The notch decides from its settings whether to step aside for a fullscreen app,
                // and whether to while any app is in front. Said again every few seconds too: a
                // notch page that was still loading (at start, or reloaded) missed the first word.
                checks = checks.wrapping_add(1);
                let again = checks.is_multiple_of(8);
                // A laptop docked or undocked, another main screen, a new resolution or scale: the
                // notch goes back to the middle of the main screen. It stayed where it was, off
                // centre or on a screen no longer there.
                if let Some(win) = win.as_ref().filter(|_| checks.is_multiple_of(4)) {
                    if let (Some(t), Ok(p)) = (spot(win), win.outer_position()) {
                        if (p.x, p.y) != t {
                            place(win);
                        }
                    }
                }
                let fs = fullscreen_in_front();
                if checks.is_multiple_of(3) {
                    crate::away::look(&app, fs);
                }
                if full != Some(fs) {
                    let _ = app.emit("game", fs);
                }
                if full != Some(fs) || again {
                    full = Some(fs);
                    let _ = app.emit_to("notch", "notch-fs", fs);
                }
                if let Some(k) = front_seen(hwnd, lay) {
                    if lay.is_some() {
                        crate::doze::front(&app, k, k == front);
                    }
                    if k != front || again {
                        front = k;
                        let _ = app.emit_to("notch", "notch-front", k);
                    }
                }
            }
            let (mut p, mut pos) = (POINT::default(), RECT::default());
            if unsafe { GetCursorPos(&mut p) }.is_err() {
                continue;
            }
            let scale = if let Some((was, scale)) = lay {
                pos = was;
                scale
            } else {
                if unsafe { GetWindowRect(hwnd, &mut pos) }.is_err() {
                    continue;
                }
                unsafe { GetDpiForWindow(hwnd) }.max(96) as f64 / 96.0
            };
            let step = (p.x - was_at.x).abs().max((p.y - was_at.y).abs()) as f64 / scale;
            if p != was_at {
                (was_at, moved) = (p, Instant::now());
            }
            corners.look(&app, p, full == Some(true));
            // (a picture of it that has stepped aside is not there for the pointer)
            let (x, y, w, h) = if lay.is_some() && !crate::face::seen() { (-999.0, 0.0, 0.0, 0.0) } else { *HIT.guard() };
            let cx = (p.x - pos.left) as f64 / scale;
            let cy = (p.y - pos.top) as f64 / scale;
            let wide = (pos.right - pos.left) as f64 / scale;
            let away = x < -500.0;
            let is_fs = full == Some(true);
            // Two edges, not one: the cursor comes in at the pill's own edge and goes out only a little way past it, after
            // a moment there. With one edge a cursor resting on the pill's border (or the pill drawing itself a pixel smaller
            // while it springs) went in and out many times a second, and each time click-through flipped: the cursor flickered,
            // and the notch's hover state with it.
            let took = through == Some(false);
            let m = if took { 14.0 } else { 3.0 };
            let top_flush = PLACE.guard().as_str() == "top";
            let y_min = if top_flush { 0.0 } else { y - m };
            let within = !away && w > 0.0 && h > 0.0 && cx >= x - m && cx <= x + w + m && cy >= y_min && cy <= y + h + m + 2.0;
            over = if within { over.or_else(|| Some(Instant::now())) } else { None };
            out = if within { None } else { out.or_else(|| Some(Instant::now())) };
            let inside = if took { within || (!away && out.is_some_and(|t| t.elapsed() < Duration::from_millis(60))) } else { over.is_some_and(|t| comes(step, t.elapsed())) };
            let near = !away && cx >= x - 160.0 && cx <= x + w + 160.0 && cy >= y - 160.0 && cy <= y + h + 160.0;
            // While the notch has stepped aside for an ordinary app, the pointer at the screen's
            // edge brings it back. Never peek during a fullscreen game or video, so moving the
            // mouse to the top of the screen never opens the notch or steals clicks in-game.
            let low = matches!(PLACE.guard().as_str(), "bottom" | "taskbar");
            let edge = !is_fs && away && (0.0..=wide).contains(&cx) && if low { cy >= H - 3.0 } else { cy <= 2.0 };
            if edge != at_edge {
                at_edge = edge;
                if edge {
                    let _ = app.emit_to("notch", "notch-peek", ());
                }
            }
            // Only a rest there, not a click on a tab of a window that fills the screen.
            if edge && (cx - wide / 2.0).abs() <= 110.0 {
                let since = *resting.get_or_insert_with(Instant::now);
                if !gripped && since.elapsed() >= Duration::from_millis(260) {
                    gripped = true;
                    let _ = app.emit_to("notch", "notch-grip", ());
                }
            } else {
                resting = None;
                gripped = false;
            }
            let near = near || (!away && ISLES.guard().iter().any(|r| lies_on(*r, cx, cy, 80.0)));
            let near = near || (!is_fs && away && (0.0..=wide).contains(&cx) && if low { cy >= H - 60.0 } else { cy <= 60.0 });
            wait = next_look(moved.elapsed(), near);
            // (on its way in or out, or in a corner of the screen: the next look decides)
            if within != inside || corners.counting() {
                wait = Duration::from_millis(12);
            }
            let slack = if clicks == Some(true) { 4.0 } else { 1.0 };
            let beside = !away && !inside && (lies_on(*BESIDE.guard(), cx, cy, slack) || ISLES.guard().iter().any(|r| lies_on(*r, cx, cy, slack)));
            // the Windows taskbar is topmost too and comes above when clicked: the notch in it goes back on top
            if raised.elapsed() >= Duration::from_millis(400) && PLACE.guard().as_str() == "taskbar" {
                raised = Instant::now();
                if full != Some(true) {
                    let _ = unsafe { SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
                }
            }
            if beside {
                wait = Duration::from_millis(12);
            }
            // a file picked up anywhere: the notch opens its shelf for it before it is on its way
            if let Some(on) = carry.look(!is_fs && button_down(), inside, carrying) {
                if on {
                    crate::drops::arm(&app);
                }
                let _ = app.emit_to("notch", "notch-carry", on);
            }
            // something may be on its way here with the button held down: the windows that take it are looked at first
            let press = near && button_down();
            if press && !held {
                crate::drops::arm(&app);
            }
            held = press;
            let Some(win) = win else {
                // its picture stands there: the page is on its way before the pointer has come
                if !away {
                    crate::face::takes(inside);
                    if !is_fs && moved.elapsed() < Duration::from_millis(100) && cx >= x - 50.0 && cx <= x + w + 50.0 && cy >= y - 24.0 && cy <= y + h + 24.0 {
                        crate::doze::come(&app);
                    }
                }
                continue;
            };
            if clicks != Some(inside || beside) {
                clicks = Some(inside || beside);
                // while something is dragged out of the notch its window's thread is busy with that and hears of this only
                // afterwards: until then the large, empty window kept taking what was meant for the one under it
                if button_down() {
                    pass(hwnd, !(inside || beside));
                }
                let _ = win.set_ignore_cursor_events(!(inside || beside));
            }
            if through != Some(!inside) {
                through = Some(!inside);
                *CAME.guard() = inside.then(Instant::now);
                let _ = app.emit_to("notch", "notch-hover", inside);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (a window that is never shown)
    #[test]
    fn a_game_covers_its_whole_screen_and_a_window_does_not() {
        use windows::core::w;
        use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, GetSystemMetrics, SM_CXSCREEN, SM_CYSCREEN, WINDOW_EX_STYLE, WS_POPUP};
        unsafe {
            let (x, y) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let h = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WS_POPUP, 0, 0, x, y, None, None, None, None).unwrap();
            assert!(covers_its_screen(h, true));
            SetWindowPos(h, None, 0, 0, x - 200, y - 200, SWP_NOACTIVATE | SWP_NOMOVE).unwrap();
            assert!(!covers_its_screen(h, true));
            DestroyWindow(h).unwrap();
        }
    }

    #[test]
    fn what_is_picked_up_anywhere_is_told_once_and_so_is_letting_go() {
        let mut c = Carry::default();
        assert_eq!(c.look(false, false, || panic!("not asked while no button is down")), None);
        assert_eq!(c.look(true, false, || false), None); // only pressed
        assert_eq!(c.look(true, false, || true), Some(true));
        assert_eq!(c.look(true, true, || false), None); // over the notch the picture may be gone: it is still carried
        assert_eq!(c.look(false, true, || true), Some(false));
        assert_eq!(c.look(false, false, || true), None);
    }

    #[test]
    fn what_is_taken_out_of_the_notch_does_not_open_it() {
        let mut c = Carry::default();
        assert_eq!(c.look(true, true, || true), None);
        assert_eq!(c.look(true, false, || true), None);
        assert_eq!(c.look(false, false, || true), None);
        assert_eq!(c.look(true, false, || true), Some(true)); // the next one is somebody else's
    }

    #[test]
    fn a_moving_pointer_is_looked_at_on_every_frame_and_a_still_one_now_and_then() {
        let ms = Duration::from_millis;
        assert!(next_look(ms(0), false) <= ms(16) && next_look(ms(300), true) <= ms(16));
        assert!(next_look(ms(2000), false) >= ms(90) && next_look(ms(2000), true) >= ms(40));
        assert!(next_look(ms(90_000), false) >= ms(200) && next_look(ms(90_000), true) <= ms(45));
    }

    #[test]
    fn the_calls_island_is_only_there_where_it_is_drawn() {
        let at = (300.0, 6.0, 170.0, 32.0);
        assert!(lies_on(at, 301.0, 10.0, 0.0) && lies_on(at, 298.0, 10.0, 4.0));
        assert!(!lies_on(at, 298.0, 10.0, 0.0) && !lies_on(at, 400.0, 60.0, 4.0));
        assert!(!lies_on((0.0, 0.0, 0.0, 0.0), 0.0, 0.0, 4.0), "there is none");
    }

    #[test]
    fn a_pointer_on_its_way_past_does_not_open_the_notch() {
        let ms = Duration::from_millis;
        assert!(comes(0.0, ms(0)) && comes(4.0, ms(0))); // it stops there
        assert!(!comes(60.0, ms(0)) && !comes(40.0, ms(24))); // straight across
        assert!(comes(40.0, ms(50))); // moving about on it
    }
}

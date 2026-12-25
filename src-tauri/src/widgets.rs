//! MoonWidgets' window: one, under every other, as large as the desktop.
//!
//! It is cut to the outlines of the widgets (a window region), so between them the desktop itself gets
//! the clicks and nothing has to follow the mouse. The page draws; this side places the window, keeps it
//! at the bottom, brings it back when "Show desktop" hides everything, and tells the page to wait while
//! another window covers the desktop.

use crate::Lock;
use serde::Deserialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::SystemTime;
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, WebviewWindow};
use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, MonitorFromPoint, MonitorFromWindow, SetWindowRgn, HRGN, MONITORINFO, MONITOR_DEFAULTTONEAREST, MONITOR_DEFAULTTOPRIMARY, RGN_OR};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, GetClassNameW, GetForegroundWindow, GetMessageW, GetWindow, GetWindowRect, PostThreadMessageW, EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART,
    EVENT_SYSTEM_MOVESIZEEND, GW_HWNDPREV, MSG, WINEVENT_OUTOFCONTEXT, WM_QUIT,
};

pub const LABEL: &str = "widgets";

#[derive(Deserialize)]
pub struct Rect {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    r: f64,
}

static APP: Mutex<Option<AppHandle>> = Mutex::new(None);
/// The thread whose hooks watch the desktop; 0 while no widgets are shown.
static WATCHER: AtomicU32 = AtomicU32::new(0);
static COVERED: AtomicBool = AtomicBool::new(false);
static RAISED: AtomicBool = AtomicBool::new(false);
static WALL: Mutex<Option<SystemTime>> = Mutex::new(None);

/// The main screen without its taskbar, in physical pixels.
fn work_area() -> RECT {
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = GetMonitorInfoW(MonitorFromPoint(Default::default(), MONITOR_DEFAULTTOPRIMARY), &mut mi);
    }
    mi.rcWork
}

fn fit(w: &WebviewWindow) {
    let r = work_area();
    let (pos, size) = (PhysicalPosition::new(r.left, r.top), PhysicalSize::new((r.right - r.left).max(1) as u32, (r.bottom - r.top).max(1) as u32));
    if w.outer_position().ok() != Some(pos) {
        let _ = w.set_position(pos);
    }
    if w.outer_size().ok() != Some(size) {
        let _ = w.set_size(size);
    }
}

pub fn open(app: &AppHandle) {
    if app.get_webview_window(LABEL).is_some() {
        return;
    }
    let built = tauri::WebviewWindowBuilder::new(app, LABEL, tauri::WebviewUrl::App("widgets.html".into()))
        .title("MoonWidgets")
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_bottom(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .visible(false)
        .build();
    if let Ok(w) = built {
        crate::glass::no_window_to_switch_to(&w);
        // it is as large as the desktop: an edge or round corners from Windows would be a line around the whole screen
        crate::frame_as(&w, 0xFFFF_FFFE, 0x0018_1416, false);
        fit(&w);
        *APP.guard() = Some(app.clone());
        watch();
    }
}

pub fn close(app: &AppHandle) {
    let t = WATCHER.swap(0, Ordering::SeqCst);
    if t != 0 {
        unsafe {
            let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
    RAISED.store(false, Ordering::Relaxed);
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.close();
    }
}

/// Shows or hides the widgets and remembers the choice.
#[tauri::command]
pub async fn widgets_show(app: AppHandle, on: bool) {
    let _ = tauri::async_runtime::spawn_blocking(move || {
        let mut s = crate::settings::stored();
        s.widgets = on;
        crate::settings::set(s);
        let a = app.clone();
        let _ = app.run_on_main_thread(move || if on { open(&a) } else { close(&a) });
    })
    .await;
}

/// A widget's outline in physical pixels, a little large so its smooth edge is not cut.
fn outline(r: &Rect, scale: f64) -> [i32; 5] {
    let p = |v: f64| (v * scale) as i32;
    [p(r.x) - 1, p(r.y) - 1, p(r.x + r.w) + 2, p(r.y + r.h) + 2, (p(r.r) - 2).max(0) * 2]
}

/// Cuts the window to the widgets; none given leaves it whole, while one is being carried.
#[tauri::command]
pub fn widgets_shape(window: WebviewWindow, rects: Vec<Rect>, whole: Option<bool>) {
    if window.label() != LABEL {
        return;
    }
    let (Ok(hwnd), Ok(scale)) = (window.hwnd(), window.scale_factor()) else { return };
    let h = HWND(hwnd.0 as _);
    unsafe {
        if whole == Some(true) {
            let _ = SetWindowRgn(h, None, true);
            return;
        }
        let all = CreateRectRgn(0, 0, 0, 0);
        for r in rects.iter().take(96) {
            let [l, t, right, b, round] = outline(r, scale);
            let one: HRGN = if round > 0 { CreateRoundRectRgn(l, t, right, b, round, round) } else { CreateRectRgn(l, t, right, b) };
            let _ = CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
            let _ = DeleteObject(one.into());
        }
        // the window owns the region from here on
        if SetWindowRgn(h, Some(all), true) == 0 {
            let _ = DeleteObject(all.into());
        }
    }
    if !window.is_visible().unwrap_or(true) {
        let _ = window.show();
        let _ = window.set_always_on_bottom(true);
        // it is looked at more than used: caches and spare pictures are not worth keeping
        crate::spare_memory(&window, true);
    }
}

/// The widgets that are of liquid glass get it from the PC, live: what is really behind them, a moving wallpaper too. The page hears by
/// the event `liquid` whether it is there, and draws its own over the desktop's picture where it is not.
#[tauri::command]
pub fn widgets_glass(window: WebviewWindow, panes: Vec<Rect>, glass: foolmoon_core::theme::Glass, dark: bool) {
    if window.label() != LABEL {
        return;
    }
    let panes: Vec<_> = panes.iter().take(96).map(|r| [r.x, r.y, r.w, r.h, r.r]).collect();
    if !crate::liquid::put_panes(&window, &glass, dark, &panes) {
        let _ = window.emit_to(LABEL, "liquid", false);
    }
}

fn class_of(h: HWND) -> String {
    let mut cls = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut cls) };
    String::from_utf16_lossy(&cls[..n.max(0) as usize])
}
fn is_desktop(class: &str) -> bool {
    class == "Progman" || class == "WorkerW"
}

/// The window in front fills the main screen, so nothing of the desktop is seen.
fn covered() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() || is_desktop(&class_of(fg)) || class_of(fg) == "Shell_TrayWnd" {
            return false;
        }
        if MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST) != MonitorFromPoint(Default::default(), MONITOR_DEFAULTTOPRIMARY) {
            return false;
        }
        let mut r = RECT::default();
        GetWindowRect(fg, &mut r).is_ok() && fills(&r, &work_area())
    }
}
fn fills(r: &RECT, area: &RECT) -> bool {
    r.left <= area.left && r.top <= area.top && r.right >= area.right && r.bottom >= area.bottom
}

#[tauri::command]
pub fn widgets_covered() -> bool {
    covered()
}

/// Windows' own copy of the wallpaper: written again whenever the picture changes.
fn wallpaper_time() -> Option<SystemTime> {
    let p = PathBuf::from(std::env::var_os("APPDATA")?).join("Microsoft\\Windows\\Themes\\TranscodedWallpaper");
    std::fs::metadata(p).ok()?.modified().ok()
}

/// "Show desktop" lifts the desktop over every window, this one too: it goes on top for as long as
/// the desktop is, and back under everything after that.
fn restack(window: &WebviewWindow, h: HWND) {
    unsafe {
        let fg = GetForegroundWindow();
        let mut above = false;
        if is_desktop(&class_of(fg)) {
            let mut w = GetWindow(h, GW_HWNDPREV).ok();
            // a window list that changes while it is walked could go round for ever
            for _ in 0..2000 {
                let Some(x) = w.filter(|x| !x.is_invalid()) else { break };
                if is_desktop(&class_of(x)) && windows::Win32::UI::WindowsAndMessaging::IsWindowVisible(x).as_bool() {
                    above = true;
                    break;
                }
                w = GetWindow(x, GW_HWNDPREV).ok();
            }
            if above {
                RAISED.store(true, Ordering::Relaxed);
                // (told to the window itself: as long as it is to stay at the bottom it refuses any other place)
                let _ = window.set_always_on_bottom(false);
                let _ = window.set_always_on_top(true);
            }
        } else if RAISED.swap(false, Ordering::Relaxed) {
            let _ = window.set_always_on_top(false);
            let _ = window.set_always_on_bottom(true);
        }
    }
}

unsafe extern "system" fn changed(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    let Some(app) = APP.guard().clone() else { return };
    let Some(w) = app.get_webview_window(LABEL) else { return };
    if let Ok(h) = w.hwnd() {
        restack(&w, HWND(h.0 as _));
    }
    let now = covered();
    if COVERED.swap(now, Ordering::Relaxed) != now {
        let _ = app.emit_to(LABEL, "widgets-rest", now);
    }
    crate::liquid::again(&w);
    if !now {
        fit(&w);
        let t = wallpaper_time();
        let was = std::mem::replace(&mut *WALL.guard(), t);
        if was.is_some() && was != t {
            let _ = app.emit_to(LABEL, "wallpaper-changed", ());
        }
    }
}

/// Listens for windows coming to the front, being minimized or resized. Windows calls only then;
/// between those the thread sleeps.
fn watch() {
    std::thread::spawn(|| unsafe {
        let me = GetCurrentThreadId();
        let old = WATCHER.swap(me, Ordering::SeqCst);
        if old != 0 {
            let _ = PostThreadMessageW(old, WM_QUIT, WPARAM(0), LPARAM(0));
        }
        *WALL.guard() = wallpaper_time();
        COVERED.store(covered(), Ordering::Relaxed);
        let hooks: Vec<_> = [(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND), (EVENT_SYSTEM_MOVESIZEEND, EVENT_SYSTEM_MOVESIZEEND), (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND)]
            .into_iter()
            .map(|(a, b)| SetWinEventHook(a, b, None, Some(changed), 0, 0, WINEVENT_OUTOFCONTEXT))
            .collect();
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
        for h in hooks {
            let _ = UnhookWinEvent(h);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_widget_keeps_its_smooth_edge_at_any_scale() {
        let r = Rect { x: 24.0, y: 24.0, w: 160.0, h: 160.0, r: 24.0 };
        assert_eq!(outline(&r, 1.0), [23, 23, 186, 186, 44]);
        assert_eq!(outline(&r, 1.5), [35, 35, 278, 278, 68]);
        assert_eq!(outline(&Rect { r: 0.0, ..r }, 1.0)[4], 0);
    }

    #[test]
    fn the_glass_reaches_around_all_its_panes() {
        assert_eq!(crate::liquid::around(&[]), None);
        assert_eq!(crate::liquid::around(&[[20., 30., 100., 50., 9.], [200., 10., 40., 40., 20.]]), Some([20., 10., 220., 70.]));
    }

    #[test]
    fn only_a_window_over_the_whole_desktop_covers_it() {
        let area = RECT { left: 0, top: 0, right: 1920, bottom: 1032 };
        assert!(fills(&RECT { left: -8, top: -8, right: 1928, bottom: 1040 }, &area), "a maximised window hangs over its edges");
        assert!(!fills(&RECT { left: 0, top: 0, right: 960, bottom: 1032 }, &area));
    }
}

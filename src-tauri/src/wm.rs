//! Window management for the window that was in front before the launcher (or a hotkey) ran:
//! halves, thirds, quarters, centre, almost-maximise, larger/smaller, move to the next display,
//! and restore. Sizes are the visible frame (Windows 11's invisible resize borders are
//! compensated), inside the monitor's work area (taskbar excluded), with an optional gap.

use crate::Lock;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Mutex;
use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, MonitorFromWindow, HDC, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, IsIconic, IsZoomed, SetWindowPos, ShowWindow, SWP_NOACTIVATE, SWP_NOZORDER, SW_MAXIMIZE, SW_MINIMIZE, SW_RESTORE};

pub static GAP: AtomicI32 = AtomicI32::new(0);
static BEFORE: Mutex<Option<HashMap<isize, RECT>>> = Mutex::new(None);

fn work_area(m: HMONITOR) -> RECT {
    let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe {
        let _ = GetMonitorInfoW(m, &mut mi);
    }
    mi.rcWork
}

/// The screens' work areas, from left to right.
pub(crate) fn screens() -> Vec<RECT> {
    monitors().into_iter().map(work_area).collect()
}

fn monitors() -> Vec<HMONITOR> {
    unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
        (*(l.0 as *mut Vec<HMONITOR>)).push(m);
        BOOL(1)
    }
    let mut v: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut v as *mut _ as isize));
    }
    v.sort_by_key(|m| {
        let r = work_area(*m);
        (r.left, r.top)
    });
    v
}

/// Visible frame vs. GetWindowRect: the difference is the invisible border on each side.
fn borders(h: HWND) -> (i32, i32, i32, i32) {
    let mut wr = RECT::default();
    let mut fr = RECT::default();
    unsafe {
        let _ = GetWindowRect(h, &mut wr);
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut fr as *mut _ as _, std::mem::size_of::<RECT>() as u32).is_err() {
            return (0, 0, 0, 0);
        }
    }
    (fr.left - wr.left, fr.top - wr.top, wr.right - fr.right, wr.bottom - fr.bottom)
}

pub(crate) fn frame(h: HWND) -> RECT {
    let mut fr = RECT::default();
    unsafe {
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut fr as *mut _ as _, std::mem::size_of::<RECT>() as u32).is_err() {
            let _ = GetWindowRect(h, &mut fr);
        }
    }
    fr
}

/// Places the visible frame at (x, y, w, h).
pub(crate) fn place(h: HWND, x: i32, y: i32, w: i32, hh: i32) -> Result<(), String> {
    let set = || {
        let (l, t, r, b) = borders(h);
        unsafe { SetWindowPos(h, None, x - l, y - t, w + l + r, hh + t + b, SWP_NOZORDER | SWP_NOACTIVATE) }.map_err(|e| refused(&e))
    };
    let was_on = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
    set()?;
    // Arrived on a screen with another scale, the app resized itself for it and its invisible
    // borders changed with the scale: placed once more there, it gets the size asked for. It was
    // left larger or smaller than the layout by the ratio of the two scales.
    if unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) } != was_on {
        set()?;
    }
    Ok(())
}

/// Why Windows would not move a window, in words.
fn refused(e: &windows::core::Error) -> String {
    if e.code() == windows::Win32::Foundation::E_ACCESSDENIED {
        if crate::tools::tr() {
            "Bu pencere yönetici olarak çalışıyor; Windows onu FoolMoon'un taşımasına izin vermiyor.".into()
        } else {
            "That window runs as administrator, so Windows does not let FoolMoon move it.".into()
        }
    } else {
        e.message()
    }
}

/// Every layout run() knows, as the launcher and Settings name them (src/i18n/launcher/wmcmds.ts).
pub const IDS: &[&str] = &[
    "left-half", "right-half", "top-half", "bottom-half", "first-third", "center-third", "last-third", "first-two-thirds", "last-two-thirds", "top-left", "top-right",
    "bottom-left", "bottom-right", "center", "reasonable-size", "almost-maximize", "maximize", "maximize-height", "make-larger", "make-smaller", "next-display",
    "previous-display", "restore", "minimize", "on-top",
];

/// A layout's name as the launcher shows it ("Sol yarı", "Left Half"), read from its own list.
pub fn label(id: &str, tr: bool) -> String {
    const TS: &str = include_str!("../../src/i18n/launcher/wmcmds.ts");
    let block = TS.split(if tr { "tr: {" } else { "en: {" }).nth(1).and_then(|b| b.split("},").next()).unwrap_or("");
    block
        .lines()
        .filter_map(|l| l.trim().split_once(':'))
        .find(|(k, _)| k.trim().trim_matches('\'') == id)
        .map(|(_, v)| v.trim().trim_end_matches(',').trim_matches('\'').to_string())
        .unwrap_or_else(|| id.to_string())
}

pub fn run(cmd: &str) -> Result<(), String> {
    let h = crate::fg::prev().ok_or_else(|| crate::tools::t("Önde bir pencere yok.", "There is no window in front."))?;
    unsafe {
        if cmd == "minimize" {
            let _ = ShowWindow(h, SW_MINIMIZE);
            return Ok(());
        }
        if cmd == "on-top" {
            return on_top(h).map(|_| ());
        }
        if cmd == "maximize" {
            remember(h);
            let _ = ShowWindow(h, SW_MAXIMIZE);
            return Ok(());
        }
    }
    let maximized = unsafe { IsZoomed(h) }.as_bool();
    unsafe {
        if IsIconic(h).as_bool() || maximized {
            let _ = ShowWindow(h, SW_RESTORE);
        }
    }
    if cmd == "restore" {
        let r = BEFORE.guard().as_ref().and_then(|m| m.get(&(h.0 as isize)).copied()).ok_or_else(|| crate::tools::t("Bu pencerenin dönülecek eski bir yeri yok.", "This window has no earlier place to go back to."))?;
        return place(h, r.left, r.top, r.right - r.left, r.bottom - r.top);
    }
    let cur = frame(h);
    let mon = unsafe { MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST) };
    let wa = work_area(mon);
    let g = GAP.load(Ordering::Relaxed);
    let (ax, ay, aw, ah) = (wa.left + g, wa.top + g, wa.right - wa.left - 2 * g, wa.bottom - wa.top - 2 * g);
    let (cw, ch) = (cur.right - cur.left, cur.bottom - cur.top);
    let half = |n: i32, d: i32| n * (aw + g) / d;
    let vhalf = |n: i32, d: i32| n * (ah + g) / d;
    let r = match cmd {
        "left-half" => (ax, ay, half(1, 2) - g, ah),
        "right-half" => (ax + half(1, 2), ay, aw - half(1, 2), ah),
        "top-half" => (ax, ay, aw, vhalf(1, 2) - g),
        "bottom-half" => (ax, ay + vhalf(1, 2), aw, ah - vhalf(1, 2)),
        "first-third" => (ax, ay, half(1, 3) - g, ah),
        "center-third" => (ax + half(1, 3), ay, half(1, 3) - g, ah),
        "last-third" => (ax + half(2, 3), ay, aw - half(2, 3), ah),
        "first-two-thirds" => (ax, ay, half(2, 3) - g, ah),
        "last-two-thirds" => (ax + half(1, 3), ay, aw - half(1, 3), ah),
        "top-left" => (ax, ay, half(1, 2) - g, vhalf(1, 2) - g),
        "top-right" => (ax + half(1, 2), ay, aw - half(1, 2), vhalf(1, 2) - g),
        "bottom-left" => (ax, ay + vhalf(1, 2), half(1, 2) - g, ah - vhalf(1, 2)),
        "bottom-right" => (ax + half(1, 2), ay + vhalf(1, 2), aw - half(1, 2), ah - vhalf(1, 2)),
        "center" => (ax + (aw - cw.min(aw)) / 2, ay + (ah - ch.min(ah)) / 2, cw.min(aw), ch.min(ah)),
        "reasonable-size" => { let (w, hh) = (aw * 6 / 10, ah * 7 / 10); (ax + (aw - w) / 2, ay + (ah - hh) / 2, w, hh) }
        "almost-maximize" => { let (w, hh) = (aw * 9 / 10, ah * 9 / 10); (ax + (aw - w) / 2, ay + (ah - hh) / 2, w, hh) }
        "maximize-height" => (cur.left, ay, cw, ah),
        "make-larger" | "make-smaller" => {
            let k = if cmd == "make-larger" { 1 } else { -1 };
            let (dw, dh) = (aw / 20 * k, ah / 20 * k);
            let (w, hh) = ((cw + 2 * dw).clamp(200.min(aw), aw), (ch + 2 * dh).clamp(150.min(ah), ah));
            ((cur.left - (w - cw) / 2).clamp(ax, ax + aw - w), (cur.top - (hh - ch) / 2).clamp(ay, ay + ah - hh), w, hh)
        }
        "next-display" | "previous-display" => {
            let ms = monitors();
            if ms.len() < 2 {
                return Err(crate::tools::t("Tek bir ekran var.", "There is only one display."));
            }
            let i = ms.iter().position(|m| m.0 == mon.0).unwrap_or(0);
            let j = if cmd == "next-display" { (i + 1) % ms.len() } else { (i + ms.len() - 1) % ms.len() };
            let to = work_area(ms[j]);
            let (tw, th) = (to.right - to.left, to.bottom - to.top);
            let sw = (wa.right - wa.left).max(1);
            let sh = (wa.bottom - wa.top).max(1);
            let x = to.left + (cur.left - wa.left) * tw / sw;
            let y = to.top + (cur.top - wa.top) * th / sh;
            (x, y, (cw * tw / sw).min(tw), (ch * th / sh).min(th))
        }
        _ => return Err(format!("unknown command {cmd}")),
    };
    remember(h);
    place(h, r.0, r.1, r.2, r.3)?;
    // Sent to another screen maximized, it arrives maximized, as with Win+Shift+arrow. It was
    // brought down to its ordinary size on the way.
    if maximized && matches!(cmd, "next-display" | "previous-display") {
        unsafe {
            let _ = ShowWindow(h, SW_MAXIMIZE);
        }
    }
    Ok(())
}

/// Keeps a window above the others, or lets it go; true when it stays on top now. While it does, its edge has the look's colour.
pub fn on_top(h: HWND) -> Result<bool, String> {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_BORDER_COLOR};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongW, GWL_EXSTYLE, HWND_NOTOPMOST, HWND_TOPMOST, SWP_NOMOVE, SWP_NOSIZE, WS_EX_TOPMOST};
    let on = unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 == 0;
    unsafe { SetWindowPos(h, Some(if on { HWND_TOPMOST } else { HWND_NOTOPMOST }), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) }.map_err(|e| refused(&e))?;
    let edge: u32 = if on { accent() } else { 0xFFFF_FFFF };
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &edge as *const u32 as *const _, 4);
    }
    Ok(on)
}

/// The window the user is in, kept above the others or not; nothing when it is so already.
pub fn keep_on_top(want: bool) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowLongW, GWL_EXSTYLE, WS_EX_TOPMOST};
    let h = crate::fg::prev().ok_or_else(|| crate::tools::t("Önde bir pencere yok.", "There is no window in front."))?;
    let is = unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0 != 0;
    if is == want { Ok(()) } else { on_top(h).map(|_| ()) }
}

/// The look's colour as Windows takes one: blue, green, red.
fn accent() -> u32 {
    foolmoon_core::theme::Theme::load().unwrap_or_default().choice.resolve().tokens.accent.colorref()
}

fn remember(h: HWND) {
    let mut b = BEFORE.guard();
    let m = b.get_or_insert_with(HashMap::new);
    // windows that have closed since: their handle may be given to a new window, which must not
    // be "restored" to a stranger's place
    m.retain(|&k, _| unsafe { windows::Win32::UI::WindowsAndMessaging::IsWindow(Some(HWND(k as *mut _))) }.as_bool());
    m.insert(h.0 as isize, frame(h));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_windows_will_not_let_us_move_is_said_in_words() {
        let admin = refused(&windows::core::Error::from(windows::Win32::Foundation::E_ACCESSDENIED));
        assert!(admin.contains("FoolMoon"), "{admin}");
        let other = refused(&windows::core::Error::from(windows::Win32::Foundation::E_INVALIDARG));
        assert!(!other.contains("FoolMoon"), "{other}");
    }

    #[test]
    fn a_layout_is_named_as_the_launcher_names_it() {
        assert_eq!(label("left-half", true), "Sol yarı");
        assert_eq!(label("left-half", false), "Left Half");
        assert_eq!(label("maximize", true), "Tam ekran yap");
        assert_eq!(label("maximize", false), "Maximize");
        assert_eq!(label("no-such-layout", true), "no-such-layout");
    }

    #[test]
    fn every_layout_the_launcher_names_is_one_this_knows() {
        let ts = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../src/i18n/launcher/wmcmds.ts")).unwrap();
        let tr = ts.split("tr: {").nth(1).and_then(|b| b.split("},").next()).unwrap();
        let named: Vec<String> = tr.lines().filter_map(|l| l.trim().split_once(':')).map(|(k, _)| k.trim().trim_matches('\'').to_string()).collect();
        assert_eq!(named.len(), IDS.len(), "{named:?}");
        for n in &named {
            assert!(IDS.contains(&n.as_str()), "{n}");
        }
    }
}

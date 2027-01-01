//! A window, or a part of one, kept small and alive over everything else: a game's queue, a film, a render, a chat. Windows itself
//! draws it (a thumbnail of its compositor), so it costs no processor time here and nothing is copied.
//! It is dragged like a window; the wheel sizes it, a double click goes to the real one, a right click puts it away.

use super::spot::under;
use std::cell::Cell;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::{GetStockObject, BLACK_BRUSH, HBRUSH};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

thread_local! {
    /// The window shown, its thumbnail and the shape of it. Each little window has a thread of its own.
    static OF: Cell<(isize, isize, f32)> = const { Cell::new((0, 0, 1.)) };
}

/// The size a part `w` by `h` is shown at, in a room `rw` by `rh`.
fn first(w: i32, h: i32, rw: f32, rh: f32) -> (i32, i32) {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let f = (rw * 0.24 / w).min(rh * 0.34 / h).min(1.);
    ((w * f).round().max(80.) as i32, (h * f * (80. / (w * f)).max(1.)).round() as i32)
}

/// One step of the wheel: larger or smaller, never lost and never over the whole screen.
fn sized(w: i32, shape: f32, up: bool, most: i32) -> (i32, i32) {
    let w = (w as f32 * if up { 1.1 } else { 1. / 1.1 }).round().clamp(80., most.max(81) as f32);
    (w as i32, (w * shape).round().max(24.) as i32)
}

/// Shows what lies under `at`; false when that is the desktop. Returns when it is put away.
pub fn run(at: RECT) -> bool {
    let Some((src, part)) = under(at) else { return false };
    unsafe {
        let Ok(module) = GetModuleHandleW(None) else { return false };
        let class = WNDCLASSW { style: CS_DBLCLKS, lpfnWndProc: Some(proc), hInstance: module.into(), hCursor: LoadCursorW(None, IDC_SIZEALL).unwrap_or_default(), hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0), lpszClassName: w!("FoolMoonMini"), ..Default::default() };
        RegisterClassW(&class);
        let (room, k) = super::card::around(((at.left + at.right) / 2, (at.top + at.bottom) / 2));
        let (w, h) = first(part[2], part[3], room.w, room.h);
        let gap = (20. * k) as i32;
        let Ok(me) = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("FoolMoonMini"), w!("FoolMoon"), WS_POPUP, (room.x + room.w) as i32 - w - gap, (room.y + room.h) as i32 - h - gap, w, h, None, None, Some(module.into()), None) else { return false };
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(me, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), 4);
        let Ok(thumb) = DwmRegisterThumbnail(me, src) else {
            let _ = DestroyWindow(me);
            return false;
        };
        OF.set((src.0 as isize, thumb, h as f32 / w as f32));
        // the thumbnail begins at the frame one sees, the window's own rectangle a few unseen pixels before it
        let (mut outer, mut seen) = (RECT::default(), RECT::default());
        let _ = GetWindowRect(src, &mut outer);
        let framed = DwmGetWindowAttribute(src, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut seen).cast(), std::mem::size_of::<RECT>() as u32).is_ok();
        let full = DwmQueryThumbnailSourceSize(thumb).unwrap_or_default();
        let off = if framed && full.cx < outer.right - outer.left { (seen.left - outer.left, seen.top - outer.top) } else { (0, 0) };
        let (x, y) = (part[0] - off.0, part[1] - off.1);
        let props = DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTSOURCE | DWM_TNP_VISIBLE | DWM_TNP_RECTDESTINATION | DWM_TNP_OPACITY, rcSource: RECT { left: x, top: y, right: x + part[2], bottom: y + part[3] }, rcDestination: RECT { left: 0, top: 0, right: w, bottom: h }, opacity: 255, fVisible: true.into(), ..Default::default() };
        let _ = DwmUpdateThumbnailProperties(thumb, &props);
        let _ = ShowWindow(me, SW_SHOWNOACTIVATE);
        SetTimer(Some(me), 1, 1000, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
        let _ = DwmUnregisterThumbnail(thumb);
    }
    true
}

unsafe extern "system" fn proc(me: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let (src, thumb, shape) = OF.get();
    let src = HWND(src as _);
    match msg {
        // all of it is a title bar: Windows drags it
        WM_NCHITTEST => LRESULT(HTCAPTION as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEWHEEL => {
            let mut r = RECT::default();
            let _ = GetWindowRect(me, &mut r);
            let (room, _) = super::card::around((r.left, r.top));
            let (w, h) = sized(r.right - r.left, shape, (wp.0 >> 16) as i16 > 0, ((room.w * 0.9).min(room.h * 0.9 / shape)) as i32);
            // it grows out of its middle
            let _ = SetWindowPos(me, None, (r.left + r.right - w) / 2, (r.top + r.bottom - h) / 2, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
            LRESULT(0)
        }
        WM_SIZE => {
            let to = RECT { left: 0, top: 0, right: (lp.0 & 0xFFFF) as i32, bottom: (lp.0 >> 16 & 0xFFFF) as i32 };
            let _ = DwmUpdateThumbnailProperties(thumb, &DWM_THUMBNAIL_PROPERTIES { dwFlags: DWM_TNP_RECTDESTINATION, rcDestination: to, ..Default::default() });
            LRESULT(0)
        }
        WM_NCLBUTTONDBLCLK => {
            if IsIconic(src).as_bool() {
                let _ = ShowWindow(src, SW_RESTORE);
            }
            crate::fg::activate(src);
            LRESULT(0)
        }
        WM_NCRBUTTONUP => {
            let _ = DestroyWindow(me);
            LRESULT(0)
        }
        WM_TIMER => {
            if !IsWindow(Some(src)).as_bool() {
                let _ = DestroyWindow(me);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(me, msg, wp, lp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "shows a small window on this PC for a moment"]
    fn this_pc() {
        use windows::Win32::Foundation::POINT;
        let (win, _) = super::super::spot::tests::window("FoolMoon 48");
        let mut at = RECT::default();
        let of = HWND(win as _);
        unsafe { GetWindowRect(of, &mut at).unwrap() };
        let t = std::thread::spawn(move || run(at));
        std::thread::sleep(std::time::Duration::from_millis(900));
        unsafe {
            let me = FindWindowW(w!("FoolMoonMini"), None).expect("the little window is up");
            let mut r = RECT::default();
            GetWindowRect(me, &mut r).unwrap();
            let seen = super::super::over::grab(r.left, r.top, r.right - r.left, r.bottom - r.top).unwrap();
            let light = seen.px.iter().filter(|p| (**p >> 8 & 255) > 200).count() * 100 / seen.px.len();
            assert!(light > 40, "the white window is seen in it: {light}%");
            SendMessageW(me, WM_MOUSEWHEEL, Some(WPARAM(120 << 16)), Some(LPARAM(0)));
            let mut big = RECT::default();
            GetWindowRect(me, &mut big).unwrap();
            assert!(big.right - big.left > r.right - r.left);
            assert_eq!(WindowFromPoint(POINT { x: (big.left + big.right) / 2, y: (big.top + big.bottom) / 2 }), me);
            // the window it shows is closed: it goes by itself
            PostMessageW(Some(of), WM_CLOSE, WPARAM(0), LPARAM(0)).unwrap();
        }
        assert!(t.join().unwrap());
    }

    #[test]
    fn it_keeps_its_shape_and_stays_on_the_screen() {
        assert_eq!(first(1920, 1080, 1920., 1040.), (461, 259));
        assert_eq!(first(200, 100, 1920., 1040.), (200, 100));
        // a sliver is still wide enough to be taken hold of
        assert_eq!(first(40, 20, 1920., 1040.), (80, 40));
        let (w, h) = sized(400, 0.5, true, 1000);
        assert_eq!((w, h), (440, 220));
        assert_eq!(sized(990, 0.5, true, 1000), (1000, 500));
        assert_eq!(sized(82, 0.5, false, 1000), (80, 40));
    }
}

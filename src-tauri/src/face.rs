//! What stands where the notch stood while its page rests (doze.rs): the page's own picture of itself, in a small window without a
//! browser behind it. Only the clock on it moves, and its digits are pictures the page made too, so every look of the notch stays as
//! it is. Before the page goes, the picture put together here is held against the one taken of the page: where the two differ, the
//! page stays.

use crate::snap::over::Back;
use crate::Lock;
use foolmoon_core::paint::{Pic, Rect};
use serde::Deserialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::WebviewWindow;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmSetWindowAttribute, DWMWA_CLOAK};
use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

/// A place of the clock with a digit in it, and where the page drew the ten digits for it (window pixels).
#[derive(Deserialize, Clone, Debug)]
pub struct Slot {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    cells: [(i32, i32); 10],
}

/// What the clock shows from `from` (minutes since 1970) on, minute by minute, its digits only.
#[derive(Deserialize, Clone, Debug, Default)]
pub struct Clock {
    from: u64,
    minutes: Vec<String>,
    /// What the page itself says at the moment (it looks at the time every few seconds only).
    shown: String,
}

struct Digit {
    x: i32,
    y: i32,
    ten: Vec<Pic>,
}

#[derive(Default)]
struct Face {
    hwnd: isize,
    glass: isize,
    /// The corner of `base` on the screen.
    at: (i32, i32),
    base: Option<Pic>,
    digits: Vec<Digit>,
    clock: Clock,
    /// How much of it shows now, and whether it is to.
    alpha: u8,
    shows: bool,
}
static UP: Mutex<Option<Face>> = Mutex::new(None);
/// The two pictures differed once: the page stays from now on.
static UNLIKE: AtomicBool = AtomicBool::new(false);
/// The page that comes back lies on glass under the picture (`hide_behind`).
pub static BEHIND: AtomicBool = AtomicBool::new(false);

const MINUTE: usize = 1;
const FADE: usize = 2;
/// The window's thread is told that `shows` changed, or that there is something else to draw.
const LOOK: u32 = WM_APP + 1;

fn minute() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() / 60
}

pub fn can() -> bool {
    !UNLIKE.load(Ordering::Relaxed)
}
#[cfg(debug_assertions)]
pub fn again() {
    UNLIKE.store(false, Ordering::Relaxed);
}
/// There is one, shown or not.
pub fn there() -> bool {
    UP.guard().is_some()
}
/// It can be seen now.
pub fn seen() -> bool {
    UP.guard().as_ref().is_some_and(|f| f.shows)
}

/// It steps aside, or comes back.
pub fn show(on: bool) {
    let mut g = UP.guard();
    let Some(f) = g.as_mut().filter(|f| f.shows != on) else { return };
    f.shows = on;
    post(f.hwnd, LOOK);
}
/// Takes clicks, or lets them through.
pub fn takes(on: bool) {
    if let Some(h) = UP.guard().as_ref().map(|f| f.hwnd) {
        crate::notch::pass(HWND(h as _), !on);
    }
}
/// The page is there again.
pub fn gone() {
    if let Some(f) = UP.guard().take() {
        post(f.hwnd, WM_CLOSE);
    }
}
fn post(h: isize, m: u32) {
    let _ = unsafe { PostMessageW(Some(HWND(h as _)), m, WPARAM(0), LPARAM(0)) };
}

/// The page as it is drawn now, in the window's pixels.
fn shot(win: &WebviewWindow) -> Option<Pic> {
    use webview2_com::{CapturePreviewCompletedHandler, Microsoft::Web::WebView2::Win32::COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG};
    use windows62::Win32::System::Com::{StructuredStorage::CreateStreamOnHGlobal, STREAM_SEEK_SET};
    let (tx, rx) = std::sync::mpsc::channel();
    win.with_webview(move |page| unsafe {
        let Ok(s) = CreateStreamOnHGlobal(Default::default(), true) else { return };
        let read = s.clone();
        let done = CapturePreviewCompletedHandler::create(Box::new(move |ok| {
            let mut all = Vec::new();
            if ok.is_ok() && read.Seek(0, STREAM_SEEK_SET, None).is_ok() {
                let mut part = vec![0u8; 64 * 1024];
                loop {
                    let mut n = 0;
                    if read.Read(part.as_mut_ptr().cast(), part.len() as u32, Some(&mut n)).is_err() || n == 0 {
                        break;
                    }
                    all.extend_from_slice(&part[..n as usize]);
                }
            }
            let _ = tx.send(all);
            Ok(())
        }));
        if let Ok(v) = page.controller().CoreWebView2() {
            let _ = v.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &s, &done);
        }
    })
    .ok()?;
    let png = rx.recv_timeout(Duration::from_secs(2)).ok()?;
    let img = image::load_from_memory_with_format(&png, image::ImageFormat::Png).ok()?.into_rgba8();
    // (the colours of a see-through pixel count as much as it covers: so a layered window takes them)
    let px = img
        .pixels()
        .map(|c| {
            let a = c[3] as u32;
            let m = |v: u8| (v as u32 * a + 127) / 255;
            a << 24 | m(c[0]) << 16 | m(c[1]) << 8 | m(c[2])
        })
        .collect();
    Some(Pic { w: img.width() as i32, h: img.height() as i32, px })
}

/// For a trial (FM_FACE: a folder): the picture as a file.
#[cfg(debug_assertions)]
fn save(name: &str, p: &Pic) {
    let Some(dir) = std::env::var_os("FM_FACE") else { return };
    let bytes = |c: &u32| {
        let a = c >> 24;
        let m = |v: u32| ((v & 255) * 255).checked_div(a).unwrap_or(0).min(255) as u8;
        [m(c >> 16), m(c >> 8), m(*c), a as u8]
    };
    let px: Vec<u8> = p.px.iter().flat_map(bytes).collect();
    let file = std::path::Path::new(&dir).join(format!("{name}{}.png", std::env::var("FM_FACE_N").unwrap_or_default()));
    let _ = image::save_buffer(file, &px, p.w as u32, p.h as u32, image::ColorType::Rgba8);
}

/// The smallest rectangle with everything drawn in it.
fn drawn(p: &Pic) -> Option<Rect> {
    let (mut l, mut t, mut r, mut b) = (p.w, p.h, -1, -1);
    for (i, _) in p.px.iter().enumerate().filter(|(_, c)| **c >> 24 != 0) {
        let (x, y) = (i as i32 % p.w, i as i32 / p.w);
        (l, t, r, b) = (l.min(x), t.min(y), r.max(x), b.max(y));
    }
    (r >= 0).then(|| Rect::new(l as f32, t as f32, (r - l + 1) as f32, (b - t + 1) as f32))
}

/// Lays `p` over `on`, both with their colours already counted by how much they cover.
fn over(on: &mut Pic, p: &Pic, x: i32, y: i32) {
    for py in 0..p.h {
        for px in 0..p.w {
            let (tx, ty) = (x + px, y + py);
            if !(0..on.w).contains(&tx) || !(0..on.h).contains(&ty) {
                continue;
            }
            let (s, d) = (p.px[(py * p.w + px) as usize], &mut on.px[(ty * on.w + tx) as usize]);
            let rest = 255 - (s >> 24);
            let part = |sh: u32| ((s >> sh & 255) + ((*d >> sh & 255) * rest + 127) / 255).min(255) << sh;
            *d = part(24) | part(16) | part(8) | part(0);
        }
    }
}

/// How unlike two pictures of one size are where they are most so: the largest step of any colour, and how many pixels are off by much.
fn unlike(a: &Pic, b: &Pic) -> (u32, usize) {
    let off = |x: u32, y: u32| (0..4).map(|i| (x >> (8 * i) & 255).abs_diff(y >> (8 * i) & 255)).max().unwrap_or(0);
    a.px.iter().zip(&b.px).map(|(x, y)| off(*x, *y)).fold((0, 0), |(m, n), o| (m.max(o), n + usize::from(o > 24)))
}

impl Face {
    fn now(&self) -> Option<Pic> {
        let at = minute().saturating_sub(self.clock.from) as usize;
        self.saying(self.clock.minutes.get(at).or(self.clock.minutes.last()).map_or("", |s| s))
    }
    fn saying(&self, say: &str) -> Option<Pic> {
        let mut p = self.base.clone()?;
        for (d, c) in self.digits.iter().zip(say.bytes()) {
            if let Some(n) = d.ten.get((c as usize).wrapping_sub(48)) {
                over(&mut p, n, d.x, d.y);
            }
        }
        Some(p)
    }
}

/// First half: the page is photographed and its picture laid exactly over it; then the page can change unseen. False: it stays.
pub fn cover(win: &WebviewWindow, clock: Clock) -> bool {
    let Ok(h) = win.hwnd() else { return false };
    let Ok(pos) = win.inner_position() else { return false };
    let Some(all) = shot(win) else { return false };
    let Some(r) = drawn(&all) else { return false };
    let Some(base) = all.crop(&r) else { return false };
    let face = Face { at: (pos.x + r.x as i32, pos.y + r.y as i32), base: Some(base), clock, alpha: 255, shows: true, ..Default::default() };
    let (size, page) = (win.inner_size().unwrap_or_default(), h.0 as isize);
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().name("foolmoon-face".into()).spawn(move || unsafe { run(face, page, (pos.x, pos.y, size.width as i32, size.height as i32), tx) });
    if rx.recv_timeout(Duration::from_secs(2)) != Ok(true) {
        return false;
    }
    let glass = UP.guard().as_ref().map_or(0, |f| f.glass);
    if !crate::liquid::lend(win, glass) {
        gone();
        return false;
    }
    cloak(page, true);
    true
}

/// It did not work out: the page shows itself again.
pub fn uncover(win: &WebviewWindow) {
    let Ok(h) = win.hwnd() else { return gone() };
    cloak(h.0 as isize, false);
    gone();
    if BEHIND.swap(false, Ordering::Relaxed) {
        crate::liquid::fit(win, None);
    }
}
/// While the picture stands there the page that takes its place is made behind it, until it has settled.
pub fn hide_behind(win: &WebviewWindow) {
    let Some((h, glass)) = win.hwnd().ok().zip(UP.guard().as_ref().filter(|f| f.shows).map(|f| f.glass)) else { return };
    let h = h.0 as isize;
    if glass == 0 {
        cloak(h, true);
    } else {
        BEHIND.store(true, Ordering::Relaxed);
        let _ = unsafe { SetWindowPos(HWND(h as _), Some(HWND(glass as _)), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE) };
    }
}
fn cloak(h: isize, on: bool) {
    let v = i32::from(on);
    unsafe {
        let _ = DwmSetWindowAttribute(HWND(h as _), DWMWA_CLOAK, &v as *const i32 as *const _, 4);
        let _ = DwmFlush();
    }
}

/// Second half: the page has hidden its digits and drawn all ten for each place beside itself. False: the page stays.
pub fn learn(win: &WebviewWindow, slots: &[Slot]) -> bool {
    let Some(all) = shot(win) else { return false };
    let mut g = UP.guard();
    let Some(f) = g.as_mut() else { return false };
    let (Ok(pos), Some(was)) = (win.inner_position(), f.base.take()) else { return false };
    let r = Rect::new((f.at.0 - pos.x) as f32, (f.at.1 - pos.y) as f32, was.w as f32, was.h as f32);
    f.base = all.crop(&r);
    let cut = |x: i32, y: i32, s: &Slot| all.crop(&Rect::new(x as f32, y as f32, s.w as f32, s.h as f32));
    f.digits = slots.iter().map(|s| Digit { x: s.x - r.x as i32, y: s.y - r.y as i32, ten: s.cells.iter().filter_map(|c| cut(c.0, c.1, s)).collect() }).collect();
    let same = f.saying(&f.clock.shown).filter(|p| (p.w, p.h) == (was.w, was.h)).map(|p| unlike(&p, &was));
    #[cfg(debug_assertions)]
    if let Some(now) = f.saying(&f.clock.shown) {
        for (n, p) in [("page", &was), ("face", &now), ("all", &all)] {
            save(n, p);
        }
    }
    match same {
        Some((_, 0..=6)) => {
            post(f.hwnd, LOOK);
            true
        }
        s => {
            UNLIKE.store(true, Ordering::Relaxed);
            crate::logs::write("foolmoon", &format!("notch: its picture is not like it ({s:?} of {}): its page stays", was.px.len()));
            false
        }
    }
}

unsafe fn paint(h: HWND) {
    let (pic, at, alpha) = {
        let g = UP.guard();
        let Some(f) = g.as_ref().filter(|f| f.hwnd == h.0 as isize) else { return };
        let Some(p) = f.now() else { return };
        (p, f.at, f.alpha)
    };
    lay(h, &pic, at, alpha);
}
unsafe fn lay(h: HWND, pic: &Pic, at: (i32, i32), alpha: u8) {
    let Some(mut b) = Back::new(pic.w, pic.h) else { return };
    b.canvas().put(pic);
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: alpha, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
    let _ = UpdateLayeredWindow(h, None, Some(&POINT { x: at.0, y: at.1 }), Some(&SIZE { cx: b.w, cy: b.h }), Some(b.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        LOOK | WM_TIMER if wp.0 != MINUTE => {
            // a step towards showing or not
            let (done, out, glass) = {
                let mut g = UP.guard();
                let Some(f) = g.as_mut().filter(|f| f.hwnd == h.0 as isize) else { return LRESULT(0) };
                f.alpha = if f.shows { f.alpha.saturating_add(51) } else { f.alpha.saturating_sub(51) };
                (f.alpha == if f.shows { 255 } else { 0 }, f.alpha == 0, f.glass)
            };
            if glass != 0 {
                let _ = ShowWindow(HWND(glass as _), if out { SW_HIDE } else { SW_SHOWNOACTIVATE });
            }
            paint(h);
            if done {
                let _ = KillTimer(Some(h), FADE);
            } else {
                SetTimer(Some(h), FADE, 16, None);
            }
        }
        WM_TIMER => {
            paint(h);
            next(h);
        }
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_LBUTTONUP => crate::doze::pressed(),
        WM_DISPLAYCHANGE | WM_DPICHANGED => crate::doze::moved(),
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, wp, l),
    }
    LRESULT(0)
}
/// Again when the minute is over.
unsafe fn next(h: HWND) {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() % 60_000;
    SetTimer(Some(h), MINUTE, 60_020 - ms as u32, None);
}

unsafe fn run(mut face: Face, page: isize, room: (i32, i32, i32, i32), up: std::sync::mpsc::Sender<bool>) -> Option<()> {
    // (the page measured itself in real pixels)
    let _ = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let (inst, page) = (GetModuleHandleW(None).ok()?, HWND(page as _));
    let class = w!("FoolMoonFace");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, hCursor: LoadCursorW(None, IDC_HAND).unwrap_or_default(), ..Default::default() });
    let make = |more, (x, y, w, h)| CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT | more, class, w!("FoolMoon"), WS_POPUP, x, y, w, h, None, None, Some(inst.into()), None).ok();
    // the glass lies in a window of its own right under it: one window cannot have both a picture with an alpha and glass behind it
    let glass = if crate::liquid::under("notch") { make(WS_EX_NOREDIRECTIONBITMAP, room)? } else { HWND::default() };
    let h = make(WINDOW_EX_STYLE(0), (face.at.0, face.at.1, 1, 1))?;
    (face.hwnd, face.glass) = (h.0 as isize, glass.0 as isize);
    // (under the page until it goes: what is being made never lies on what is seen. Behind a curtain glass does not begin at all)
    for w in [glass, h].into_iter().filter(|w| !w.is_invalid()) {
        let _ = SetWindowPos(w, Some(page), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
    rf_glass::exclude_from_capture(face.hwnd, true);
    *UP.guard() = Some(face);
    paint(h);
    if !glass.is_invalid() {
        let _ = ShowWindow(glass, SW_SHOWNOACTIVATE);
    }
    let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
    next(h);
    let _ = up.send(true);
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
        DispatchMessageW(&msg);
    }
    rf_glass::exclude_from_capture(h.0 as isize, false);
    if !glass.is_invalid() {
        rf_glass::detach(glass.0 as isize);
        let _ = DestroyWindow(glass);
    }
    Some(())
}

/// The launcher's picture, while its page is made again (nap.rs). `solid`: how much room is round its body and how round that is
/// (window pixels); where the page is see-through there the look's own ground stands for what is behind.
pub struct Still {
    pic: Pic,
    pub scale: f64,
    /// The look it was taken in.
    look: Option<foolmoon_core::Theme>,
}
impl Still {
    pub fn old(&self) -> bool {
        self.look != foolmoon_core::Theme::load()
    }
}
static STILL: Mutex<Option<isize>> = Mutex::new(None);
pub fn still_of(win: &WebviewWindow, room: f64, round: f64) -> Option<Still> {
    let scale = win.scale_factor().ok()?;
    let mut pic = shot(win)?;
    let body = pic.rect().grow((-room * scale) as f32);
    let (x, y) = body.mid();
    // nothing in the middle: it was not drawn
    match pic.at(x as i32, y as i32) >> 24 {
        0..=8 => return None,
        250.. => {}
        _ => {
            let look = foolmoon_core::Theme::load().unwrap_or_default().choice.resolve();
            let mut under = Pic::new(pic.w, pic.h);
            under.canvas().fill(&body, (round * scale) as f32, look.tokens.float.with_alpha(1.));
            over(&mut under, &pic, 0, 0);
            pic = under;
        }
    }
    #[cfg(debug_assertions)]
    save("still", &pic);
    Some(Still { pic, scale, look: foolmoon_core::Theme::load() })
}
unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}
/// Puts it on the screen at once; a click or a key goes to what is under it, as before.
pub fn still(s: &Still, at: (i32, i32)) {
    still_gone();
    let pic = s.pic.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    let _ = std::thread::Builder::new().name("foolmoon-still".into()).spawn(move || unsafe {
        let _ = windows::Win32::UI::HiDpi::SetThreadDpiAwarenessContext(windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let Ok(inst) = GetModuleHandleW(None) else { return };
        let class = w!("FoolMoonStill");
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
        let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT;
        let Ok(h) = CreateWindowExW(ex, class, w!("FoolMoon"), WS_POPUP, at.0, at.1, 1, 1, None, None, Some(inst.into()), None) else { return };
        lay(h, &pic, at, 255);
        drop(pic);
        let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        *STILL.guard() = Some(h.0 as isize);
        let _ = tx.send(());
        let t = Instant::now();
        // (whatever becomes of the page, it does not stay)
        while IsWindow(Some(h)).as_bool() && t.elapsed() < Duration::from_secs(4) {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&msg);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        let _ = DestroyWindow(h);
    });
    let _ = rx.recv_timeout(Duration::from_millis(300));
}
pub fn still_up() -> bool {
    STILL.guard().is_some()
}
pub fn still_gone() {
    if let Some(h) = STILL.guard().take() {
        post(h, WM_CLOSE);
    }
}

/// Waits until the page has drawn itself, at most this long, and then goes.
pub fn leave_after(win: WebviewWindow, d: Duration) {
    let t = Instant::now();
    std::thread::spawn(move || {
        while there() && t.elapsed() < d {
            std::thread::sleep(Duration::from_millis(20));
        }
        uncover(&win);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(w: i32, h: i32, c: u32) -> Pic {
        Pic { w, h, px: vec![c; (w * h) as usize] }
    }

    #[test]
    fn the_clock_goes_on_with_the_pictures_of_its_digits() {
        let ten: Vec<Pic> = (0..10).map(|n| flat(1, 1, 0xFF00_0000 | n)).collect();
        let d = |x| Digit { x, y: 0, ten: ten.clone() };
        let mut f = Face { base: Some(flat(6, 1, 0xFF11_1111)), digits: vec![d(1), d(2), d(4), d(5)], clock: Clock { from: minute(), minutes: vec!["0959".into(), "1000".into()], ..Default::default() }, ..Default::default() };
        let read = |f: &Face| f.now().unwrap().px.iter().map(|c| c & 0xFF_FFFF).collect::<Vec<_>>();
        assert_eq!(read(&f), [0x111111, 0, 9, 0x111111, 5, 9]);
        f.clock.from -= 1;
        assert_eq!(read(&f), [0x111111, 1, 0, 0x111111, 0, 0]);
        // later than it knows: the last it knows, never a hole
        f.clock.from -= 50;
        assert_eq!(read(&f), [0x111111, 1, 0, 0x111111, 0, 0]);
    }

    #[test]
    fn what_covers_half_lets_half_through_and_a_difference_is_seen() {
        let mut a = flat(2, 1, 0xFFFF_FFFF);
        over(&mut a, &flat(1, 1, 0x8000_0000), 1, 0);
        assert_eq!(a.px, [0xFFFF_FFFF, 0xFF7F_7F7F]);
        assert_eq!(unlike(&a, &flat(2, 1, 0xFFFF_FFFF)), (128, 1));
        assert_eq!(drawn(&Pic { w: 3, h: 2, px: vec![0, 0, 0, 0, 0xFF00_0000, 0] }), Some(Rect::new(1., 1., 1., 1.)));
        assert!(drawn(&flat(2, 2, 0)).is_none());
    }
}

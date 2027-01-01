//! The window that lies over every screen while something is being taken from it.
//!
//! It is there the moment the keys are pressed: the screens are copied, one plain window shows the
//! copy, and everything on it is painted by us. Nothing of it exists before or after. The program in
//! front stays in front, so its menus stay open and can be taken too; the keys come from the
//! keyboard hook instead, which keeps them from that program meanwhile.

use super::read;
use super::scene::{Do, Mode, Pointer, Scene, Screen, Win};
use foolmoon_core::paint::{Canvas, Pic, Rect};
use foolmoon_core::Color;
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use windows::core::{w, BOOL};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmFlush, DwmGetWindowAttribute, DwmSetWindowAttribute, DWMWA_CLOAK, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DWMWA_TRANSITIONS_FORCEDISABLED};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetDoubleClickTime, ReleaseCapture, SetCapture, VK_CONTROL, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;

const WM_KEY: u32 = WM_APP + 1;
const WM_WORDS: u32 = WM_APP + 2;
const WM_MODE: u32 = WM_APP + 3;
const WM_DIM: u32 = WM_APP + 4;

/// The window while it is up, for the keyboard hook.
static UP: AtomicIsize = AtomicIsize::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}
struct State {
    scene: Scene,
    back: Back,
    /// When and where the button last went down, to tell a second click.
    last: (Instant, i32, i32, u32),
    done: bool,
    touched: Instant,
}

/// What came of it.
pub enum Got {
    Nothing,
    Picture { pic: Pic, app: String, at: (i32, i32) },
    /// This part of the desktop is to be filmed.
    Film(RECT),
    /// This one is to be watched, or kept in sight.
    Place(RECT),
    Text(String, Option<Color>),
    Search(String),
    Open(String),
}

/// A bitmap Windows can copy from and we can paint into.
pub struct Back {
    pub dc: HDC,
    bmp: HBITMAP,
    old: HGDIOBJ,
    bits: *mut u32,
    pub w: i32,
    pub h: i32,
}
impl Back {
    pub fn new(w: i32, h: i32) -> Option<Back> {
        let (w, h) = (w.max(1), h.max(1));
        unsafe {
            let dc = CreateCompatibleDC(None);
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
                ..Default::default()
            };
            let mut bits = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0) else {
                let _ = DeleteDC(dc);
                return None;
            };
            let old = SelectObject(dc, bmp.into());
            Some(Back { dc, bmp, old, bits: bits.cast(), w, h })
        }
    }
    pub fn canvas(&mut self) -> Canvas<'_> {
        unsafe {
            let _ = GdiFlush();
            Canvas::new(self.w, self.h, std::slice::from_raw_parts_mut(self.bits, self.w as usize * self.h as usize))
        }
    }
}
impl Drop for Back {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            let _ = DeleteObject(self.bmp.into());
            let _ = DeleteDC(self.dc);
        }
    }
}

/// A part of the desktop as it is now.
pub fn grab(x: i32, y: i32, w: i32, h: i32) -> Option<Pic> {
    let mut back = Back::new(w, h)?;
    unsafe {
        let screen = GetDC(None);
        // layered windows are on it without CAPTUREBLT too, ever since Windows composes the desktop;
        // asked for, it makes the pointer blink
        let ok = BitBlt(back.dc, 0, 0, w, h, Some(screen), x, y, SRCCOPY).is_ok();
        ReleaseDC(None, screen);
        if !ok {
            return None;
        }
    }
    // Windows leaves the fourth byte empty
    let px = back.canvas().px.iter().map(|p| p | 0xFF00_0000).collect();
    Some(Pic { w, h, px })
}

fn local(r: &RECT, o: (i32, i32)) -> Rect {
    Rect::new((r.left - o.0) as f32, (r.top - o.1) as f32, (r.right - r.left) as f32, (r.bottom - r.top) as f32)
}

/// Every monitor, where it is and how much larger than usual things are on it.
pub fn monitors() -> Vec<(RECT, RECT, f32)> {
    unsafe extern "system" fn one(m: HMONITOR, _: HDC, _: *mut RECT, lp: LPARAM) -> BOOL {
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut mi).as_bool() {
            let (mut x, mut y) = (96, 96);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y);
            (*(lp.0 as *mut Vec<(RECT, RECT, f32)>)).push((mi.rcMonitor, mi.rcWork, x as f32 / 96.));
        }
        true.into()
    }
    let mut v = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(one), LPARAM(&mut v as *mut _ as isize));
    }
    v
}

/// The windows a click can take, front first: everything that can be seen, menus and the taskbar too.
fn windows(o: (i32, i32)) -> Vec<Win> {
    unsafe extern "system" fn one(h: HWND, lp: LPARAM) -> BOOL {
        let out = &mut *(lp.0 as *mut Vec<(HWND, RECT)>);
        if !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() || GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0 {
            return true.into();
        }
        let mut hidden = 0u32;
        let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut hidden as *mut _ as *mut _, 4);
        let mut r = RECT::default();
        if hidden != 0 || DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, 16).is_err() || r.right - r.left < 24 || r.bottom - r.top < 16 {
            return true.into();
        }
        out.push((h, r));
        true.into()
    }
    let mut v: Vec<(HWND, RECT)> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(one), LPARAM(&mut v as *mut _ as isize));
    }
    let me = std::process::id();
    v.into_iter()
        .filter_map(|(h, r)| {
            let mut name = [0u16; 64];
            let n = unsafe { GetClassNameW(h, &mut name) }.max(0) as usize;
            let class = String::from_utf16_lossy(&name[..n]);
            let mut pid = 0;
            unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
            let ex = unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32;
            let titled = unsafe { GetWindowTextLengthW(h) } > 0;
            // the desktop itself, and panes laid over everything that show nothing of their own
            if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_InputSwitchTopLevelWindow") || (!titled && ex & WS_EX_LAYERED.0 != 0 && ex & WS_EX_TOPMOST.0 != 0) {
                return None;
            }
            // of our own only those with a title bar of their own sense: the notch and the pet are glass
            if pid == me && (ex & WS_EX_TOOLWINDOW.0 != 0 || ex & WS_EX_NOACTIVATE.0 != 0) {
                return None;
            }
            let app = crate::procs::exe_path(pid).map(|e| crate::procs::app_name(&e)).unwrap_or_default();
            Some(Win { at: local(&r, o), app })
        })
        .collect()
}

/// Whether a key the hook saw belongs to the window that is up: it does, unless it is a modifier, a
/// volume or media key, or part of a Win combination. Called on the hook's thread; only posts.
pub fn key(vk: u16, win: bool) -> bool {
    let h = UP.load(Ordering::Acquire);
    if h == 0 || win || matches!(vk, 0x10..=0x12 | 0x14 | 0x5B | 0x5C | 0x90 | 0x91 | 0xA0..=0xB7) {
        return false;
    }
    unsafe {
        let held = |k: i32| GetAsyncKeyState(k) as u16 & 0x8000 != 0;
        let mods = isize::from(held(VK_CONTROL.0 as i32)) | isize::from(held(VK_SHIFT.0 as i32)) << 1;
        let _ = PostMessageW(Some(HWND(h as _)), WM_KEY, WPARAM(vk as usize), LPARAM(mods));
    }
    true
}

/// Freezes the screens and lets something be taken from them; comes back when that is over. A
/// second call while it is up changes what is being taken, or puts it away when it is the same.
pub fn run(mode: Mode) -> Got {
    let up = UP.load(Ordering::Acquire);
    if up != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(up as _)), WM_MODE, WPARAM(mode as usize), LPARAM(0));
        }
        return Got::Nothing;
    }
    let Some(_taken) = crate::Taken::take(&BUSY) else { return Got::Nothing };
    struct Down;
    impl Drop for Down {
        fn drop(&mut self) {
            UP.store(0, Ordering::Release);
        }
    }
    let _down = Down;
    unsafe { show(mode) }.unwrap_or(Got::Nothing)
}

unsafe fn show(mode: Mode) -> Option<Got> {
    let t0 = Instant::now();
    let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
    let (w, h) = (GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
    let o = (x, y);
    // a desktop nobody sees cannot be copied: its test gets an empty one
    let pic = grab(x, y, w, h).or(cfg!(test).then(|| Pic { w, h, px: vec![0xFF40_5060; w as usize * h as usize] }))?;
    let wins = windows(o);
    let screens: Vec<Screen> = monitors().into_iter().map(|(r, _, k)| Screen { at: local(&r, o), k }).collect();
    if screens.is_empty() {
        return None;
    }
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    let theme = foolmoon_core::Theme::load().unwrap_or_default();
    let mut scene = Scene::new(pic, screens, wins, theme.choice.resolve(), mode, theme.motion != "full", ((p.x - x) as f32, (p.y - y) as f32));
    let mut back = Back::new(w, h)?;

    let inst = GetModuleHandleW(None).ok()?;
    let class = w!("FoolMoonCapture");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
    let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, class, w!("FoolMoon"), WS_POPUP, x, y, w, h, None, None, Some(inst.into()), None).ok()?;
    // it comes up whole: hidden from view until its first picture is on it
    let on = BOOL(1);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED, &on as *const _ as *const _, 4);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &on as *const _ as *const _, 4);
    scene.tick(0.);
    scene.dirty();
    scene.paint(&mut back.canvas(), 0.);
    STATE.set(Some(State { scene, back, last: (Instant::now() - Duration::from_secs(9), 0, 0, 0), done: false, touched: Instant::now() }));
    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), x, y, w, h, SWP_NOACTIVATE);
    blit(hwnd, None);
    let off = BOOL(0);
    let _ = DwmSetWindowAttribute(hwnd, DWMWA_CLOAK, &off as *const _ as *const _, 4);
    UP.store(hwnd.0 as isize, Ordering::Release);
    crate::logs::write("capture", &format!("up in {} ms ({w}x{h})", t0.elapsed().as_millis()));
    // a screen Windows darkens is as dark on the copy, and would be darkened once more here
    let to = hwnd.0 as isize;
    std::thread::spawn(move || {
        let all: Vec<RECT> = monitors().iter().map(|m| m.0).collect();
        let dim: Dim = all.iter().zip(super::dim::left_on(&all)).filter_map(|(r, l)| Some(([r.left - x, r.top - y, r.right - r.left, r.bottom - r.top], l?))).collect();
        if !dim.is_empty() {
            let b = Box::into_raw(Box::new(dim));
            if UP.load(Ordering::Acquire) != to || PostMessageW(Some(HWND(to as _)), WM_DIM, WPARAM(0), LPARAM(b as isize)).is_err() {
                drop(Box::from_raw(b));
            }
        }
    });
    // with the hook switched off the keys have to come the ordinary way
    if crate::winkey::health()["on"] != true {
        crate::fg::activate(hwnd);
    }
    let got = turn(hwnd, o, t0);
    UP.store(0, Ordering::Release);
    let _ = ReleaseCapture();
    let _ = DestroyWindow(hwnd);
    STATE.set(None);
    // what the window still had waiting (words read too late) must not be lost in memory
    let mut m = MSG::default();
    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
        match m.message {
            WM_WORDS => drop(Box::from_raw(m.lParam.0 as *mut Words)),
            WM_DIM => drop(Box::from_raw(m.lParam.0 as *mut Dim)),
            _ => {}
        }
    }
    Some(got)
}

/// A part of the picture as it lies on the desktop.
fn whole(at: &Rect, o: (i32, i32)) -> RECT {
    let (l, t) = (o.0 + at.x.round() as i32, o.1 + at.y.round() as i32);
    RECT { left: l, top: t, right: l + at.w.round() as i32, bottom: t + at.h.round() as i32 }
}

type Words = (usize, Result<read::Page, String>);
type Dim = Vec<([i32; 4], super::dim::Left)>;

unsafe fn turn(hwnd: HWND, o: (i32, i32), t0: Instant) -> Got {
    let front = GetForegroundWindow();
    let mut last = Instant::now();
    loop {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            if m.message == WM_QUIT {
                return Got::Nothing;
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let now = Instant::now();
        let dt = (now - last).as_secs_f32();
        last = now;
        let mut todo = Vec::new();
        let (moving, dirty, done, idle) = STATE.with_borrow_mut(|s| {
            let Some(s) = s.as_mut() else { return (false, None, true, Duration::ZERO) };
            while let Some(d) = s.scene.next() {
                todo.push(d);
            }
            let moving = s.scene.tick(dt);
            let dirty = s.scene.dirty();
            if let Some(r) = &dirty {
                let State { scene, back, .. } = s;
                let mut c = back.canvas();
                c.clip(r);
                scene.paint(&mut c, (now - t0).as_secs_f32());
            }
            (moving, dirty, s.done, s.touched.elapsed())
        });
        if let Some(r) = dirty {
            blit(hwnd, Some(&r));
        }
        for d in todo {
            match d {
                Do::Close => return Got::Nothing,
                Do::Take { at, app } => {
                    let pic = STATE.with_borrow(|s| s.as_ref().and_then(|s| s.scene.pic.crop(&at)));
                    return pic.map_or(Got::Nothing, |pic| Got::Picture { pic, app, at: (o.0 + at.x as i32, o.1 + at.y as i32) });
                }
                Do::Film(at) => return Got::Film(whole(&at, o)),
                Do::Place(at) => return Got::Place(whole(&at, o)),
                Do::Copy(s) => {
                    crate::snippets::set_clipboard(&s);
                }
                Do::Last(s, c) => return Got::Text(s, c),
                Do::Search(q) => return Got::Search(q),
                Do::Open(l) => return Got::Open(l),
                Do::Read(i) => {
                    let part = STATE.with_borrow(|s| s.as_ref().and_then(|s| Some((s.scene.screen_rect(i), s.scene.pic.crop(&s.scene.screen_rect(i))?))));
                    if let Some((at, pic)) = part {
                        let to = hwnd.0 as isize;
                        std::thread::spawn(move || {
                            let tell = |page: Result<read::Page, String>| {
                                let page = page.map(|mut p| {
                                    p.words.iter_mut().for_each(|w| w.at = w.at.moved(at.x, at.y));
                                    p
                                });
                                let b = Box::into_raw(Box::new((i, page) as Words));
                                if PostMessageW(Some(HWND(to as _)), WM_WORDS, WPARAM(0), LPARAM(b as isize)).is_err() {
                                    drop(Box::from_raw(b));
                                }
                            };
                            // nobody is waiting any more once the window is gone
                            let page = read::read(&pic, || UP.load(Ordering::Acquire) == to, |p| tell(Ok(p)));
                            tell(page);
                        });
                    }
                }
                Do::Nudge(dx, dy) => {
                    let mut p = POINT::default();
                    let _ = GetCursorPos(&mut p);
                    let _ = SetCursorPos(p.x + dx, p.y + dy);
                }
            }
        }
        // someone else came to the front (Alt+Tab, a call), or nobody wants it any more
        let fg = GetForegroundWindow();
        if done || idle > Duration::from_secs(180) || (fg != front && fg != hwnd && !fg.is_invalid()) {
            return Got::Nothing;
        }
        if moving {
            let _ = DwmFlush();
        } else {
            MsgWaitForMultipleObjectsEx(None, 200, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
}

unsafe fn blit(hwnd: HWND, r: Option<&Rect>) {
    STATE.with_borrow(|s| {
        let Some(s) = s.as_ref() else { return };
        let r = r.copied().unwrap_or(Rect::new(0., 0., s.back.w as f32, s.back.h as f32));
        let (x, y) = (r.x.floor() as i32, r.y.floor() as i32);
        let (w, h) = (r.right().ceil() as i32 - x, r.bottom().ceil() as i32 - y);
        let dc = GetDC(Some(hwnd));
        let _ = BitBlt(dc, x, y, w, h, Some(s.back.dc), x, y, SRCCOPY);
        ReleaseDC(Some(hwnd), dc);
    });
}

unsafe fn point(p: Pointer) {
    let c = match p {
        Pointer::None => None,
        Pointer::Arrow => LoadCursorW(None, IDC_ARROW).ok(),
        Pointer::Cross => LoadCursorW(None, IDC_CROSS).ok(),
        Pointer::Beam => LoadCursorW(None, IDC_IBEAM).ok(),
    };
    SetCursor(c);
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = || ((lp.0 & 0xFFFF) as i16 as i32, (lp.0 >> 16 & 0xFFFF) as i16 as i32);
    // Windows may call back in the middle of one of our own calls: that one is left to it
    let with = |f: &mut dyn FnMut(&mut State)| {
        STATE.with(|s| {
            if let Ok(mut s) = s.try_borrow_mut() {
                if let Some(s) = s.as_mut() {
                    s.touched = Instant::now();
                    f(s);
                }
            }
        })
    };
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_ERASEBKGND => return LRESULT(1),
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(h, &mut ps);
            blit(h, None);
            let _ = EndPaint(h, &ps);
            return LRESULT(0);
        }
        WM_SETCURSOR => {
            with(&mut |s| point(s.scene.pointer()));
            return LRESULT(1);
        }
        WM_MOUSEMOVE => {
            let (x, y) = at();
            with(&mut |s| {
                s.scene.moved(x as f32, y as f32);
                point(s.scene.pointer());
            });
        }
        WM_LBUTTONDOWN => {
            let (x, y) = at();
            SetCapture(h);
            with(&mut |s| {
                let near = s.last.0.elapsed() < Duration::from_millis(GetDoubleClickTime() as u64) && (s.last.1 - x).abs() < 6 && (s.last.2 - y).abs() < 6;
                let n = if near { s.last.3 + 1 } else { 1 };
                s.last = (Instant::now(), x, y, n);
                s.scene.moved(x as f32, y as f32);
                s.scene.pressed(n);
            });
        }
        WM_LBUTTONUP => {
            let (x, y) = at();
            with(&mut |s| {
                s.scene.moved(x as f32, y as f32);
                s.scene.released();
                point(s.scene.pointer());
            });
            let _ = ReleaseCapture();
        }
        WM_RBUTTONDOWN => with(&mut |s| s.scene.key(0x1B, false, false)),
        WM_MOUSEWHEEL => with(&mut |s| s.scene.wheel((wp.0 >> 16 & 0xFFFF) as i16 > 0)),
        WM_KEY => with(&mut |s| s.scene.key(wp.0 as u16, lp.0 & 1 != 0, lp.0 & 2 != 0)),
        WM_KEYDOWN => {
            let held = |k: i32| GetAsyncKeyState(k) as u16 & 0x8000 != 0;
            with(&mut |s| s.scene.key(wp.0 as u16, held(VK_CONTROL.0 as i32), held(VK_SHIFT.0 as i32)));
        }
        WM_WORDS => {
            let b = *Box::from_raw(lp.0 as *mut Words);
            let mut b = Some(b);
            with(&mut |s| {
                if let Some((i, p)) = b.take() {
                    s.scene.words(i, p);
                    point(s.scene.pointer());
                }
            });
        }
        WM_DIM => {
            let mut b = Some(*Box::from_raw(lp.0 as *mut Dim));
            with(&mut |s| b.take().into_iter().flatten().for_each(|(at, l)| s.scene.lift(at, l)));
        }
        WM_MODE => with(&mut |s| {
            let m = [Mode::Area, Mode::Text, Mode::Color, Mode::Film, Mode::Place][wp.0.min(4)];
            if s.scene.mode() == m {
                s.done = true;
            } else {
                s.scene.set_mode(m);
            }
        }),
        // another monitor came or went: what is frozen is no longer the screen
        WM_DISPLAYCHANGE | WM_CLOSE => with(&mut |s| s.done = true),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, SetThreadDesktop, DESKTOP_CONTROL_FLAGS, HDESK};

    /// How long the user waits after the keys: the copy of the screens, the windows on them, and the
    /// first picture. What is copied is thrown away unseen.
    /// cargo test --release capture_speed -- --ignored --nocapture
    #[test]
    #[ignore]
    fn capture_speed() {
        for rop in [SRCCOPY, SRCCOPY | CAPTUREBLT, SRCCOPY, SRCCOPY | CAPTUREBLT] {
            unsafe {
                let (x, y, w, h) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN));
                let t = Instant::now();
                let back = Back::new(w, h).unwrap();
                let s = GetDC(None);
                let a = t.elapsed().as_secs_f64() * 1000.;
                let _ = BitBlt(back.dc, 0, 0, w, h, Some(s), x, y, rop);
                println!("{:x}: bitmap {a:.1}, copy {:.1} ms", rop.0, t.elapsed().as_secs_f64() * 1000. - a);
                ReleaseDC(None, s);
            }
        }
        for _ in 0..4 {
            let t = Instant::now();
            let (x, y, w, h) = unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) };
            let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.;
            let pic = grab(x, y, w, h).unwrap();
            let a = ms(t);
            let n = windows((x, y)).len();
            let b = ms(t);
            let screens: Vec<Screen> = monitors().into_iter().map(|(r, _, k)| Screen { at: local(&r, (x, y)), k }).collect();
            let mut s = Scene::new(pic, screens, vec![], foolmoon_core::Choice::default().resolve(), Mode::Area, false, (500., 500.));
            let c = ms(t);
            let mut back = Back::new(w, h).unwrap();
            s.tick(0.);
            s.paint(&mut back.canvas(), 0.);
            let d = ms(t);
            s.tick(0.016);
            s.dirty();
            let e = Instant::now();
            s.paint(&mut back.canvas(), 0.);
            println!("{w}x{h}: copied {a:.1}, {n} windows {b:.1}, scene {c:.1}, first picture {d:.1} ms; a whole picture after that {:.1} ms", ms(e));
        }
    }

    fn private_mb() -> usize {
        use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
        let mut c = PROCESS_MEMORY_COUNTERS { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32, ..Default::default() };
        unsafe {
            let _ = K32GetProcessMemoryInfo(windows::Win32::System::Threading::GetCurrentProcess(), &mut c, c.cb);
        }
        c.PagefileUsage >> 20
    }

    struct Hidden(HDESK);
    unsafe impl Send for Hidden {}
    unsafe impl Sync for Hidden {}

    /// The window itself, on a desktop nobody sees: it comes up, takes keys, changes what it takes,
    /// and goes away, time after time.
    #[test]
    #[ignore]
    fn the_window_comes_and_goes() {
        let all = windows::Win32::Foundation::GENERIC_ALL.0;
        let desk = Hidden(unsafe { CreateDesktopW(w!("foolmoon-test"), None, None, DESKTOP_CONTROL_FLAGS(0), all, None) }.unwrap());
        let drive = |mode: Mode, keys: &[u16]| -> Got {
            let desk = &desk;
            std::thread::scope(|s| {
                let it = s.spawn(move || {
                    unsafe { SetThreadDesktop(desk.0) }.unwrap();
                    run(mode)
                });
                s.spawn(move || {
                    unsafe { SetThreadDesktop(desk.0) }.unwrap();
                    let t = Instant::now();
                    while UP.load(Ordering::Acquire) == 0 && t.elapsed() < Duration::from_secs(5) {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    println!("up after {} ms", t.elapsed().as_millis());
                    for &k in keys {
                        std::thread::sleep(Duration::from_millis(120));
                        // 0 stands for the same shortcut again
                        if k == 0 { drop(run(mode)) } else { assert!(key(k, false)) }
                    }
                });
                it.join().unwrap()
            })
        };
        assert!(matches!(drive(Mode::Area, &[0x1B]), Got::Nothing));
        assert!(matches!(drive(Mode::Color, &[0x0D]), Got::Text(s, Some(_)) if s.starts_with('#')));
        // the same shortcut puts it away again
        assert!(matches!(drive(Mode::Area, &[0]), Got::Nothing));
        // C while taking a part: a colour instead
        assert!(matches!(drive(Mode::Area, &[b'C' as u16, 0x0D]), Got::Text(_, Some(_))));
        assert!(matches!(drive(Mode::Area, &[0x0D]), Got::Picture { pic, .. } if pic.w > 100));
        assert!(matches!(drive(Mode::Place, &[0x0D]), Got::Place(r) if r.right - r.left > 100));
        assert!(matches!(drive(Mode::Film, &[0x0D]), Got::Film(r) if r.right - r.left > 100));
        // a word that something was copied goes by itself, and a pinned picture when it is told to
        std::thread::scope(|s| {
            let desk = &desk;
            s.spawn(move || {
                use super::super::card;
                unsafe { SetThreadDesktop(desk.0) }.unwrap();
                let look = foolmoon_core::Choice::default().resolve();
                let t = Instant::now();
                card::live(Box::new(card::Word::new("Kopyalandı", None, look.clone(), 1.)), card::Place::Near((300, 300)), 1., false, |_, _| false);
                assert!((1200..2600).contains(&t.elapsed().as_millis()), "{:?}", t.elapsed());
                let close = std::thread::spawn(|| std::thread::sleep(Duration::from_millis(300)));
                let pin = card::Pin::new(std::sync::Arc::new(Pic { w: 300, h: 200, px: vec![0xFF80_4020; 60_000] }), look, 1., (1920., 1040.));
                let mut acts = Vec::new();
                // a click on its first button, as the window would get it
                unsafe extern "system" fn click(h: HWND, _: LPARAM) -> BOOL {
                    let at = LPARAM(((44 + 20) << 16 | (44 + 300 - 14)) as isize);
                    let _ = PostMessageW(Some(h), WM_LBUTTONDOWN, WPARAM(1), at);
                    let _ = PostMessageW(Some(h), WM_LBUTTONUP, WPARAM(0), at);
                    true.into()
                }
                s.spawn(move || {
                    unsafe { SetThreadDesktop(desk.0) }.unwrap();
                    close.join().unwrap();
                    unsafe {
                        let _ = windows::Win32::System::StationsAndDesktops::EnumDesktopWindows(Some(desk.0), Some(click), LPARAM(0));
                    }
                });
                card::live(Box::new(pin), card::Place::At((100, 100)), 1., false, |a, _| {
                    acts.push(a.clone());
                    false
                });
                println!("the pin was closed after {:?}", t.elapsed());
            });
        });
        let before = private_mb();
        for _ in 0..12 {
            assert!(matches!(drive(Mode::Text, &[0x1B]), Got::Nothing));
        }
        // readings nobody waits for any more end by themselves
        let t = Instant::now();
        while private_mb() > before + 60 && t.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(50));
        }
        let after = private_mb();
        println!("settled after {} ms", t.elapsed().as_millis());
        println!("memory before {before} MB, after twelve times {after} MB");
        assert!(after < before + 60, "{before} -> {after}");
        assert!(!key(0x41, false), "nobody takes keys once it is gone");
    }
}

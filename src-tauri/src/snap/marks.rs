//! What friends point at on the screen this PC shares in a call: a press is a ring that opens like a ripple, a line drawn
//! glows for a moment and goes. It lies over everything, lets every click through, and is on no picture and no film of the
//! screen, so nobody sees a mark twice.

use super::letters::Letters;
use super::over::{monitors, Back};
use crate::Lock;
use foolmoon_core::paint::{Canvas, Mask, Rect};
use foolmoon_core::Color;
use serde::Deserialize;
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows::Win32::Graphics::Gdi::{EnumDisplayDevicesW, EnumDisplaySettingsW, AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION, DEVMODEW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ACTIVE, ENUM_CURRENT_SETTINGS};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

/// How long a mark stays after it was made, and how long it takes to go.
const STAYS: f32 = 2.2;
const GOES: f32 = 0.7;
/// A line whose end never came: the one who drew it is gone.
const LOST: f32 = 8.;
const MOST: usize = 40;
const MOST_POINTS: usize = 1600;

/// What the page knows of what is shared: the track's name ("screen:0:0", "window:67890:0") and its size.
#[derive(Deserialize, Debug, Clone, Default)]
pub struct Shown {
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub w: i32,
    #[serde(default)]
    pub h: i32,
}

/// A piece of a mark: points in shares of the picture, 0 to 1.
#[derive(Deserialize, Debug, Clone, Default)]
pub struct Put {
    pub i: u64,
    #[serde(default)]
    pub p: Vec<[f32; 2]>,
    #[serde(default)]
    pub ping: bool,
    #[serde(default)]
    pub end: bool,
}

/// A line's cover, grown as the line does: how much of each pixel it takes, with its glow.
#[derive(Default)]
pub(super) struct Cover {
    x: i32,
    y: i32,
    m: Mask,
}
impl Cover {
    pub fn bounds(&self) -> Rect {
        Rect::new(self.x as f32, self.y as f32, self.m.w as f32, self.m.h as f32)
    }
    pub fn paint(&self, c: &mut Canvas, ink: Color) {
        c.mask(&self.m, self.x as f32, self.y as f32, ink);
    }
    /// Whether anything of it is within `d` pixels of here.
    pub fn near(&self, p: (f32, f32), d: i32) -> bool {
        let (x, y) = (p.0 as i32 - self.x, p.1 as i32 - self.y);
        ((y - d).max(0)..(y + d + 1).min(self.m.h)).any(|y| ((x - d).max(0)..(x + d + 1).min(self.m.w)).any(|x| self.m.a[(y * self.m.w + x) as usize] > 90))
    }
    /// Room for all of it at once, where it is known beforehand.
    pub fn room(&mut self, r: &Rect) {
        let (x, y) = (r.x.floor() as i32, r.y.floor() as i32);
        let (w, h) = ((r.right().ceil() as i32 - x).max(1), (r.bottom().ceil() as i32 - y).max(1));
        (self.x, self.y, self.m) = (x, y, Mask { w, h, a: vec![0; (w * h) as usize] });
    }
    /// One more piece of the line. `half` is half its width, `glow` how far its light reaches.
    pub fn add(&mut self, a: (f32, f32), b: (f32, f32), half: f32, glow: f32) {
        let r = Rect::span(a, b).grow(half + glow + 1.);
        let need = [r.x.floor() as i32, r.y.floor() as i32, r.right().ceil() as i32, r.bottom().ceil() as i32];
        let have = [self.x, self.y, self.x + self.m.w, self.y + self.m.h];
        if self.m.w == 0 || need[0] < have[0] || need[1] < have[1] || need[2] > have[2] || need[3] > have[3] {
            // grown with room to spare, so that a long line is not copied at every point
            let all = if self.m.w == 0 { need } else { [need[0].min(have[0]), need[1].min(have[1]), need[2].max(have[2]), need[3].max(have[3])] };
            let room = if self.m.w == 0 { 0 } else { 160 };
            let grown = [all[0] - if need[0] < have[0] { room } else { 0 }, all[1] - if need[1] < have[1] { room } else { 0 }, all[2] + if need[2] > have[2] { room } else { 0 }, all[3] + if need[3] > have[3] { room } else { 0 }];
            let (w, h) = (grown[2] - grown[0], grown[3] - grown[1]);
            let mut a = vec![0u8; (w * h) as usize];
            for y in 0..self.m.h {
                let to = ((y + self.y - grown[1]) * w + self.x - grown[0]) as usize;
                let from = (y * self.m.w) as usize;
                a[to..to + self.m.w as usize].copy_from_slice(&self.m.a[from..from + self.m.w as usize]);
            }
            (self.x, self.y, self.m) = (grown[0], grown[1], Mask { w, h, a });
        }
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = (dx * dx + dy * dy).max(1e-6);
        for y in need[1]..need[3] {
            for x in need[0]..need[2] {
                let (px, py) = (x as f32 + 0.5 - a.0, y as f32 + 0.5 - a.1);
                let t = ((px * dx + py * dy) / long).clamp(0., 1.);
                let d = ((px - t * dx).powi(2) + (py - t * dy).powi(2)).sqrt() - half;
                let v = if d < 0.5 {
                    (0.5 - d).clamp(if glow > 0. { 0.3 } else { 0. }, 1.)
                } else if d < glow {
                    0.3 * (1. - d / glow).powi(2)
                } else {
                    continue;
                };
                let p = &mut self.m.a[((y - self.y) * self.m.w + x - self.x) as usize];
                *p = (*p).max((v * 255.) as u8);
            }
        }
    }
}

struct Mark {
    who: String,
    i: u64,
    name: String,
    color: Color,
    ping: bool,
    /// How much larger than usual things are on its screen.
    k: f32,
    last: (f32, f32),
    points: usize,
    line: Cover,
    core: Cover,
    born: Instant,
    at: Instant,
    ended: bool,
    fresh: bool,
}
impl Mark {
    /// 1 while it is there, less while it goes, None once it is gone.
    fn strength(&self, now: Instant) -> Option<f32> {
        strength(now.duration_since(self.at).as_secs_f32(), self.ended || self.ping)
    }
    fn bounds(&self) -> Rect {
        let l = self.last;
        let r = Rect::new(l.0, l.1, 0., 0.).grow(52. * self.k).join(&Rect::new(l.0, l.1, 240. * self.k, 44. * self.k));
        if self.line.m.w > 0 { r.join(&Rect::new(self.line.x as f32, self.line.y as f32, self.line.m.w as f32, self.line.m.h as f32)) } else { r }
    }
}
fn strength(age: f32, ended: bool) -> Option<f32> {
    let stays = if ended { STAYS } else { LOST };
    let left = 1. - (age - stays).max(0.) / GOES;
    (left > 0.001).then_some(left)
}

static ALL: Mutex<Vec<Mark>> = Mutex::new(Vec::new());
static RUNS: AtomicBool = AtomicBool::new(false);

/// A friend's colour, the one their moon has: bright enough to be seen on anything.
fn colour(hue: u16) -> Color {
    let (h, s, l) = ((hue % 360) as f32 / 60., 0.86f32, 0.58f32);
    let c = (1. - (2. * l - 1.).abs()) * s;
    let x = c * (1. - (h % 2. - 1.).abs());
    let (r, g, b) = match h as u8 {
        0 => (c, x, 0.),
        1 => (x, c, 0.),
        2 => (0., c, x),
        3 => (0., x, c),
        4 => (x, 0., c),
        _ => (c, 0., x),
    };
    let v = |f: f32| ((f + l - c / 2.).clamp(0., 1.) * 255.).round() as u32;
    Color(v(r) << 24 | v(g) << 16 | v(b) << 8 | 255)
}
fn paler(c: Color, by: f32) -> Color {
    let p = |s: u32| { let v = (c.0 >> s & 255) as f32; ((v + (255. - v) * by) as u32) << s };
    Color(p(24) | p(16) | p(8) | c.0 & 255)
}

/// Where on the desktop the shared picture is.
pub(super) fn place(s: &Shown) -> Option<RECT> {
    let mut p = s.label.split(':');
    let (kind, id) = (p.next().unwrap_or_default(), p.next().and_then(|n| n.parse::<i64>().ok()));
    if kind == "window" {
        let h = HWND(id? as _);
        let mut r = RECT::default();
        unsafe {
            if !IsWindow(Some(h)).as_bool() || !IsWindowVisible(h).as_bool() || IsIconic(h).as_bool() {
                return None;
            }
            DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as *mut _, std::mem::size_of::<RECT>() as u32).ok()?;
        }
        return Some(r);
    }
    let all: Vec<RECT> = monitors().into_iter().map(|m| m.0).collect();
    let named = id.filter(|_| kind == "screen").and_then(|n| display(n as u32));
    choose(&all, named, (s.w, s.h))
}
/// The monitor that was meant: the one it is named after while its shape fits, else the only one of that size, else the only one.
fn choose(all: &[RECT], named: Option<RECT>, size: (i32, i32)) -> Option<RECT> {
    let shape = |r: &RECT| (r.right - r.left) as f32 / (r.bottom - r.top).max(1) as f32;
    if let Some(n) = named.filter(|n| all.contains(n) && (size.1 <= 0 || (shape(n) - size.0 as f32 / size.1 as f32).abs() < 0.03)) {
        return Some(n);
    }
    let same: Vec<&RECT> = all.iter().filter(|r| (r.right - r.left, r.bottom - r.top) == size).collect();
    match (&same[..], all) {
        ([one], _) => Some(**one),
        ([], [one]) => Some(*one),
        _ => None,
    }
}
/// The place of the n-th display as Windows counts them, which is how the browser names a screen.
fn display(n: u32) -> Option<RECT> {
    unsafe {
        let mut d = DISPLAY_DEVICEW { cb: std::mem::size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !EnumDisplayDevicesW(None, n, &mut d, 0).as_bool() || !d.StateFlags.contains(DISPLAY_DEVICE_ACTIVE) {
            return None;
        }
        let mut m = DEVMODEW { dmSize: std::mem::size_of::<DEVMODEW>() as u16, ..Default::default() };
        if !EnumDisplaySettingsW(PCWSTR(d.DeviceName.as_ptr()), ENUM_CURRENT_SETTINGS, &mut m).as_bool() {
            return None;
        }
        let p = m.Anonymous1.Anonymous2.dmPosition;
        Some(RECT { left: p.x, top: p.y, right: p.x + m.dmPelsWidth as i32, bottom: p.y + m.dmPelsHeight as i32 })
    }
}

/// A friend's mark, or the next piece of one. False when it is not known where the picture is.
pub fn put(on: &Shown, who: &str, name: &str, hue: u16, m: Put) -> bool {
    let Some(r) = place(on) else { return false };
    let k = monitors().iter().find(|(m, ..)| r.left >= m.left && r.left < m.right && r.top >= m.top && r.top < m.bottom).map_or(1., |m| m.2);
    add(&mut ALL.guard(), r, k, who, name, hue, m);
    if let Some(taken) = crate::Taken::take(&RUNS) {
        let _ = std::thread::Builder::new().name("foolmoon-marks".into()).spawn(move || {
            unsafe { run() };
            drop(taken);
        });
    }
    true
}

fn add(all: &mut Vec<Mark>, r: RECT, k: f32, who: &str, name: &str, hue: u16, m: Put) {
    let now = Instant::now();
    let pts: Vec<(f32, f32)> = m.p.iter().filter(|p| p.iter().all(|v| v.is_finite())).take(64).map(|p| (r.left as f32 + p[0].clamp(0., 1.) * (r.right - r.left) as f32, r.top as f32 + p[1].clamp(0., 1.) * (r.bottom - r.top) as f32)).collect();
    let at = all.iter().position(|x| x.who == who && x.i == m.i && !x.ended);
    let n = match (at, pts.first()) {
        (Some(n), _) => n,
        (None, Some(&first)) => {
            if all.len() >= MOST {
                all.remove(0);
            }
            all.push(Mark { who: who.into(), i: m.i, name: name.chars().take(24).collect(), color: colour(hue), ping: m.ping, k, last: first, points: 0, line: Cover::default(), core: Cover::default(), born: now, at: now, ended: false, fresh: true });
            all.len() - 1
        }
        _ => return,
    };
    let x = &mut all[n];
    for p in pts {
        if !x.ping && x.points < MOST_POINTS {
            x.line.add(x.last, p, 2.6 * k, 9. * k);
            x.core.add(x.last, p, 1. * k, 1.5 * k);
            x.points += 1;
        }
        x.last = p;
    }
    (x.at, x.fresh, x.ended) = (now, true, x.ended || m.end);
}

/// Paints one mark; `o` is where the canvas' corner stands on the desktop.
fn paint(c: &mut Canvas, l: &mut Letters, m: &Mark, o: (f32, f32), now: Instant) {
    let Some(a) = m.strength(now) else { return };
    let (k, x, y) = (m.k, m.last.0 - o.0, m.last.1 - o.1);
    let ink = |c: Color, a: f32| c.with_alpha(a.into());
    if m.ping {
        // three rings, one after the other, opening
        let t = now.duration_since(m.born).as_secs_f32();
        for n in 0..3 {
            let p = (t - n as f32 * 0.22) / 0.95;
            if (0. ..1.).contains(&p) {
                let e = 1. - (1. - p).powi(3);
                let r = (7. + 38. * e) * k;
                c.ring(&Rect::new(x - r, y - r, r * 2., r * 2.), 999., (3.4 - 2. * p) * k, ink(m.color, (1. - p) * a));
            }
        }
        let pop = 1. + 0.7 * (1. - (t / 0.18).min(1.));
        let (d, w) = (7. * k * pop, 9.5 * k * pop);
        c.fill(&Rect::new(x - w, y - w, w * 2., w * 2.), 999., ink(Color::WHITE, 0.95 * a));
        c.fill(&Rect::new(x - d, y - d, d * 2., d * 2.), 999., ink(m.color, a));
    } else {
        c.mask(&m.line.m, m.line.x as f32 - o.0, m.line.y as f32 - o.1, ink(m.color, a));
        c.mask(&m.core.m, m.core.x as f32 - o.0, m.core.y as f32 - o.1, ink(paler(m.color, 0.72), a));
        if !m.ended {
            let d = 5.5 * k;
            c.fill(&Rect::new(x - d, y - d, d * 2., d * 2.), 999., ink(Color::WHITE, a));
        }
    }
    let t = l.get(&m.name, 12. * k, 600);
    if t.w > 2 {
        let r = Rect::new(x + 13. * k, y + 12. * k, t.w as f32 + 14. * k, 21. * k);
        let light = (m.color.0 >> 24 & 255) * 3 + (m.color.0 >> 16 & 255) * 6 + (m.color.0 >> 8 & 255) > 1500;
        c.fill(&r.grow(1.5 * k), 999., ink(Color::BLACK, 0.22 * a));
        c.fill(&r, 999., ink(m.color, a));
        c.mask(&t, r.x + 7. * k, r.mid().1 - t.h as f32 / 2., ink(if light { Color::BLACK } else { Color::WHITE }, a));
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    DefWindowProcW(h, m, w, l)
}

unsafe fn run() -> Option<()> {
    let inst = GetModuleHandleW(None).ok()?;
    let class = w!("FoolMoonMarks");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
    let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED | WS_EX_TRANSPARENT, class, w!("FoolMoon"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None).ok()?;
    let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
    let mut letters = Letters::new();
    let mut back: Option<Back> = None;
    let mut shown = false;
    loop {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&msg);
        }
        let now = Instant::now();
        {
            let mut all = ALL.guard();
            all.retain(|m| m.strength(now).is_some());
            if all.is_empty() {
                break;
            }
            // still while nothing moves: a finished line that has not begun to go yet
            let moves = all.iter_mut().any(|m| std::mem::take(&mut m.fresh) | (m.ping && now.duration_since(m.born).as_secs_f32() < 1.5) | m.strength(now).is_some_and(|s| s < 1.));
            if moves || !shown {
                let r = all.iter().map(|m| m.bounds()).reduce(|a, b| a.join(&b)).unwrap_or_default();
                // in steps, so that a growing line does not make a new picture every time
                let step = |v: f32, up: bool| (if up { (v / 64.).ceil() } else { (v / 64.).floor() } * 64.) as i32;
                let (x, y) = (step(r.x, false), step(r.y, false));
                let (w, h) = (step(r.right(), true) - x, step(r.bottom(), true) - y);
                if back.as_ref().is_none_or(|b| (b.w, b.h) != (w, h)) {
                    back = Back::new(w, h);
                }
                let b = back.as_mut()?;
                let mut c = b.canvas();
                c.clear();
                for m in all.iter() {
                    paint(&mut c, &mut letters, m, (x as f32, y as f32), now);
                }
                drop(all);
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
                let _ = UpdateLayeredWindow(hwnd, None, Some(&POINT { x, y }), Some(&SIZE { cx: b.w, cy: b.h }), Some(b.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
                if !shown {
                    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                    shown = true;
                }
            }
        }
        std::thread::sleep(Duration::from_millis(16));
    }
    let _ = DestroyWindow(hwnd);
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: RECT = RECT { left: 100, top: 0, right: 1100, bottom: 500 };

    #[test]
    fn a_mark_stays_goes_and_one_without_an_end_waits_a_little() {
        assert_eq!(strength(0., true), Some(1.));
        assert_eq!(strength(STAYS, true), Some(1.));
        assert!(strength(STAYS + GOES / 2., true).is_some_and(|s| (s - 0.5).abs() < 0.01));
        assert_eq!(strength(STAYS + GOES, true), None);
        assert_eq!(strength(STAYS + GOES, false), Some(1.));
        assert_eq!(strength(LOST + GOES, false), None);
    }

    #[test]
    fn points_land_on_the_shared_picture_and_a_line_goes_on() {
        let mut all = Vec::new();
        let p = |i, p: &[[f32; 2]], end| Put { i, p: p.to_vec(), end, ping: false };
        add(&mut all, SCREEN, 1., "a", "Ada", 200, p(1, &[[0.1, 0.5], [0.2, 0.5]], false));
        add(&mut all, SCREEN, 1., "a", "Ada", 200, p(1, &[[0.3, 0.5], [f32::NAN, 0.]], false));
        assert_eq!((all.len(), all[0].points, all[0].last), (1, 3, (400., 250.)));
        // on the line it is whole, beside it only its light, far from it nothing
        let l = &all[0].line;
        let at = |x: i32, y: i32| l.m.a[((y - l.y) * l.m.w + x - l.x) as usize];
        assert!(at(250, 250) > 240 && (1..80).contains(&at(250, 257)) && at(350, 250) > 240, "{} {}", at(250, 250), at(250, 257));
        add(&mut all, SCREEN, 1., "a", "Ada", 200, p(1, &[], true));
        // another of the same person, and somebody else's of the same number, are marks of their own
        add(&mut all, SCREEN, 1., "a", "Ada", 200, p(2, &[[5., -1.]], false));
        add(&mut all, SCREEN, 1., "b", "Can", 20, p(2, &[[0., 0.]], false));
        add(&mut all, SCREEN, 1., "b", "Can", 20, p(3, &[], true));
        assert_eq!((all.len(), all[1].last), (3, (1100., 0.)));
        for i in 0..100 {
            add(&mut all, SCREEN, 1., "c", "", 20, p(i, &[[0.5, 0.5]], true));
        }
        assert_eq!(all.len(), MOST);
    }

    #[test]
    fn the_screen_that_was_meant_is_found() {
        let (a, b) = (RECT { left: 0, top: 0, right: 2560, bottom: 1440 }, RECT { left: 2560, top: 0, right: 4480, bottom: 1200 });
        assert_eq!(choose(&[a, b], Some(b), (1920, 1200)), Some(b));
        // a picture made smaller on its way is still that screen
        assert_eq!(choose(&[a, b], Some(a), (1920, 1080)), Some(a));
        // its name says one thing, its shape another
        assert_eq!(choose(&[a, b], Some(a), (1920, 1200)), Some(b));
        assert_eq!(choose(&[a, b], None, (800, 600)), None);
        assert_eq!(choose(&[a], None, (800, 600)), Some(a));
    }

    #[test]
    fn colours_are_the_moons_own() {
        assert_eq!(colour(0).0 >> 24, colour(360).0 >> 24);
        assert!(colour(120).0 >> 16 & 255 > colour(120).0 >> 24);
        assert_eq!(paler(Color(0x1020_30FF), 1.).0, 0xFFFF_FFFF);
    }

    /// Every kind of mark on a picture, to be looked at: FOOLMOON_OUT=<folder>.
    #[test]
    #[ignore]
    fn marks_look() {
        let Ok(out) = std::env::var("FOOLMOON_OUT") else { return };
        let r = RECT { left: 0, top: 0, right: 900, bottom: 420 };
        let mut all = Vec::new();
        let wave: Vec<[f32; 2]> = (0..60).map(|i| { let t = i as f32 / 59.; [0.06 + t * 0.4, 0.3 + 0.16 * (t * 9.).sin()] }).collect();
        add(&mut all, r, 1.5, "a", "Elif", 350, Put { i: 1, p: wave, end: true, ..Default::default() });
        let ring: Vec<[f32; 2]> = (0..50).map(|i| { let t = i as f32 / 47. * std::f32::consts::TAU; [0.72 + 0.11 * t.cos(), 0.36 + 0.24 * t.sin()] }).collect();
        add(&mut all, r, 1.5, "b", "Can", 150, Put { i: 1, p: ring, ..Default::default() });
        for (n, x) in [0.12, 0.34, 0.56].into_iter().enumerate() {
            add(&mut all, r, 1.5, "c", "Deniz", 220, Put { i: n as u64, p: vec![[x, 0.78]], ping: true, end: true });
        }
        let mut pic = foolmoon_core::paint::Pic::new(900, 420);
        pic.px.iter_mut().enumerate().for_each(|(i, p)| *p = if (i % 900) < 450 { 0xFFF4_F2EE } else { 0xFF1B_1A1F });
        let (now, mut l) = (Instant::now(), Letters::new());
        let mut c = pic.canvas();
        for (n, m) in all.iter_mut().enumerate() {
            m.born = now - Duration::from_millis([0, 0, 60, 420, 1500][n]);
            paint(&mut c, &mut l, m, (0., 0.), now);
        }
        std::fs::write(format!("{out}/marks.png"), super::super::shots::encode(&pic).unwrap()).unwrap();
    }

    /// The real window, for three seconds, and how much of a processor it takes.
    #[test]
    #[ignore]
    fn marks_live() {
        let m = monitors()[0].0;
        let on = Shown { label: String::new(), w: m.right - m.left, h: m.bottom - m.top };
        println!("{:?} {:?}", place(&Shown { label: "screen:0:0".into(), ..on.clone() }), place(&on));
        let t0 = Instant::now();
        for i in 0..60 {
            let t = i as f32 / 60.;
            assert!(put(&on, "a", "Elif", 350, Put { i: 1, p: vec![[0.3 + 0.4 * t, 0.5 + 0.1 * (t * 12.).sin()]], end: i == 59, ..Default::default() }));
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(unsafe { FindWindowW(w!("FoolMoonMarks"), None) }.is_ok());
        while RUNS.load(std::sync::atomic::Ordering::SeqCst) && t0.elapsed().as_secs() < 9 {
            std::thread::sleep(Duration::from_millis(50));
        }
        assert!(!RUNS.load(std::sync::atomic::Ordering::SeqCst) && unsafe { FindWindowW(w!("FoolMoonMarks"), None) }.is_err());
    }
}

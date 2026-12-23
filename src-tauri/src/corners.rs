//! The corners of the screen do something (Settings ▸ Windows): the pointer pushed into one and left there for a moment shows the
//! desktop, locks the PC, opens the launcher, or does whatever a shortcut can do.
//!
//! The pointer is looked at already, for the notch (notch.rs): this only looks along. A corner counts where the pointer really
//! stops: not between two screens, not while a button is held (something is carried), and not over a game or a film.

use crate::settings::Settings;
use crate::Lock;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONULL};
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

pub const NAMES: [&str; 4] = ["tl", "tr", "bl", "br"];
static ANY: AtomicBool = AtomicBool::new(false);
static WAIT: AtomicU32 = AtomicU32::new(250);
static DO: Mutex<[String; 4]> = Mutex::new([String::new(), String::new(), String::new(), String::new()]);
/// So near the corner counts as in it.
const IN: i32 = 2;
/// So far away it is ready again.
const OUT: i32 = 60;

pub fn apply(s: &Settings) {
    let new = NAMES.map(|n| s.corners.get(n).cloned().unwrap_or_default());
    ANY.store(new.iter().any(|c| !c.is_empty()), Ordering::Release);
    WAIT.store(if s.corner_ms == 0 { 250 } else { s.corner_ms.clamp(60, 1500) }, Ordering::Release);
    *DO.guard() = new;
}

/// Which corner of the rectangle a point is in, and how far it is from it.
fn corner(p: (i32, i32), r: (i32, i32, i32, i32)) -> (usize, i32) {
    let (left, right) = (p.0 - r.0, r.2 - 1 - p.0);
    let (top, bottom) = (p.1 - r.1, r.3 - 1 - p.1);
    let (x, y) = (usize::from(right < left), usize::from(bottom < top));
    (y * 2 + x, left.min(right).max(top.min(bottom)))
}

type Rect = (i32, i32, i32, i32);

/// What the notch's loop keeps for it.
#[derive(Default)]
pub struct Watch {
    /// In this corner, since then; done once it was.
    at: Option<(usize, Rect, Instant, bool)>,
}

impl Watch {
    /// The corner the pointer has now stayed in for long enough, told once.
    fn step(&mut self, p: (i32, i32), screen: Option<Rect>, blocked: bool, wait: Duration, now: Instant) -> Option<usize> {
        if let Some((c, r, since, done)) = &mut self.at {
            let (k, far) = corner(p, *r);
            let here = k == *c && (r.0..r.2).contains(&p.0) && (r.1..r.3).contains(&p.1);
            if !here || far > if *done { OUT } else { IN } {
                self.at = None;
            } else if blocked {
                // carried here with a button down, or a film began: it counts from when that is over
                *since = now;
                return None;
            } else if !*done && now.duration_since(*since) >= wait {
                *done = true;
                return Some(*c);
            } else {
                return None;
            }
        }
        let r = screen?;
        let (c, far) = corner(p, r);
        if far <= IN {
            self.at = Some((c, r, now, false));
        }
        None
    }

    pub fn look(&mut self, app: &AppHandle, p: POINT, full: bool) {
        if !ANY.load(Ordering::Acquire) {
            self.at = None;
            return;
        }
        let screen = if self.at.is_none() { stops_at(p) } else { stops_at(p).or(self.at.map(|a| a.1)) };
        let held = |k: i32| unsafe { GetAsyncKeyState(k) } as u16 & 0x8000 != 0;
        let blocked = full || held(1) || held(2) || held(4);
        let Some(c) = self.step((p.x, p.y), screen, blocked, Duration::from_millis(WAIT.load(Ordering::Acquire) as u64), Instant::now()) else { return };
        let cmd = DO.guard()[c].clone();
        if cmd.is_empty() {
            return;
        }
        let _ = app.emit("corner-hit", NAMES[c]);
        let app = app.clone();
        std::thread::spawn(move || crate::run_command(&app, &cmd));
    }

    /// In a corner: looked at often until it is settled.
    pub fn counting(&self) -> bool {
        self.at.is_some_and(|a| !a.3)
    }
}

/// The screen under the pointer, when it is near a corner beyond which there is no other screen.
fn stops_at(p: POINT) -> Option<(i32, i32, i32, i32)> {
    let on = |x: i32, y: i32| {
        let m = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONULL) };
        (!m.is_invalid()).then_some(m)
    };
    let m = on(p.x, p.y)?;
    let mut i = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    unsafe { GetMonitorInfoW(m, &mut i) }.as_bool().then_some(())?;
    let RECT { left, top, right, bottom } = i.rcMonitor;
    let r = (left, top, right, bottom);
    let (c, far) = corner((p.x, p.y), r);
    if far > IN {
        return None;
    }
    let (x, dx) = if c % 2 == 0 { (left, -1) } else { (right - 1, 1) };
    let (y, dy) = if c < 2 { (top, -1) } else { (bottom - 1, 1) };
    (on(x + dx, y).is_none() && on(x, y + dy).is_none()).then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    const R: (i32, i32, i32, i32) = (0, 0, 2560, 1440);

    #[test]
    fn each_corner_by_its_name() {
        for (p, n) in [((0, 0), "tl"), ((2559, 1), "tr"), ((1, 1439), "bl"), ((2559, 1439), "br")] {
            let (c, far) = corner(p, R);
            assert!(NAMES[c] == n && far <= 1, "{p:?}");
        }
        assert!(corner((1280, 0), R).1 > 1000 && corner((0, 700), R).1 > 600, "an edge is no corner");
        // a screen to the left of the main one
        assert_eq!(corner((-1920, 0), (-1920, 0, 0, 1080)), (0, 0));
    }

    #[test]
    fn a_rest_in_the_corner_does_it_once_until_the_pointer_has_been_away() {
        let (mut w, t, ms) = (Watch::default(), Instant::now(), Duration::from_millis);
        let at = |w: &mut Watch, p, blocked, n| w.step(p, Some(R), blocked, ms(250), t + ms(n));
        assert_eq!(at(&mut w, (0, 0), false, 0), None);
        assert_eq!(at(&mut w, (1, 0), false, 200), None);
        assert_eq!(at(&mut w, (0, 1), false, 260), Some(0));
        assert_eq!(at(&mut w, (0, 0), false, 900), None);
        assert_eq!(at(&mut w, (20, 20), false, 950), None);
        assert_eq!(at(&mut w, (0, 0), false, 1000), None);
        assert_eq!(at(&mut w, (0, 0), false, 2000), None, "it only trembled");
        assert_eq!(at(&mut w, (300, 0), false, 2100), None);
        assert_eq!(at(&mut w, (0, 0), false, 2200), None);
        assert_eq!(at(&mut w, (0, 0), false, 2500), Some(0));
    }

    #[test]
    fn passing_by_or_carrying_something_does_nothing() {
        let (mut w, t, ms) = (Watch::default(), Instant::now(), Duration::from_millis);
        let at = |w: &mut Watch, p, blocked, n| w.step(p, Some(R), blocked, ms(250), t + ms(n));
        assert_eq!(at(&mut w, (2559, 0), false, 0), None);
        assert_eq!(at(&mut w, (2400, 0), false, 100), None);
        assert_eq!(at(&mut w, (2559, 0), false, 300), None, "it begins anew");
        assert_eq!(at(&mut w, (2559, 0), true, 700), None, "a window is dragged there");
        assert_eq!(at(&mut w, (2559, 0), false, 800), None);
        assert_eq!(at(&mut w, (2559, 0), false, 960), Some(1));
    }
}

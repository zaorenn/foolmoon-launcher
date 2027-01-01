//! Liquid glass behind the launcher's own windows. The page is see-through and draws the words; crates/rf-glass draws the pane under
//! it: what is really on the screen behind the window, blurred, tinted and bent at the edge, live. The numbers come from the look
//! (`Glass` in src/ui/material.ts), so a window, the taskbar and the other apps are cut from one glass.
//!
//! Where it cannot be had (Windows' transparency effects are off, the battery is being saved, a remote session, a graphics driver that
//! refuses) nothing is attached and the page keeps the plain pane it draws by itself; it is told with the event `liquid`.

use crate::Lock;
use foolmoon_core::theme::Glass;
use rf_glass::{GlassOptions, GlassState, Material, Shadow};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{Emitter, WebviewWindow};

/// What is on each window: its handle, and how the glass lies in it.
struct On {
    hwnd: isize,
    dark: bool,
    lie: Lie,
    mat: Material,
}
/// Where the glass is in its window.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Lie {
    /// The whole window, whose corners Windows cuts; how round the look is (page pixels), for what shines inside them.
    Whole(f64),
    /// All but a clear room around it, with corners of its own (page pixels: room, radius).
    Inside(f64, f64),
    /// This rectangle (page pixels: x, y, w, h, radius).
    Rect([f64; 5]),
    /// Several panes with nothing between them (`put_panes`), all inside this rectangle (page pixels: x, y, w, h).
    Panes([f64; 4]),
}
static WINDOWS: Mutex<BTreeMap<String, On>> = Mutex::new(BTreeMap::new());

/// Whether this PC shows glass now.
pub(crate) fn can() -> bool {
    rf_glass::allowed() && !foolmoon_core::system::battery_saver()
}

fn made_of(g: &Glass, lie: Lie) -> Material {
    let round = match lie {
        Lie::Whole(r) | Lie::Inside(_, r) => r,
        // (the notch changes its corners while it moves: what bends at its edge keeps one curve)
        Lie::Rect(_) | Lie::Panes(_) => 12.,
    };
    let c = |shift: u32| ((g.tint.0 >> shift) & 255) as f32 / 255.;
    Material { sigma: g.sigma as f32, saturate: g.saturate as f32, gain: g.gain as f32, lift: g.lift as f32, tint: [c(24), c(16), c(8)], density: g.density as f32, refract: g.refract as f32, fringe: g.fringe as f32, reflect: g.reflect as f32, angle: g.angle as f32, round: round as f32 }
}

fn options(w: &WebviewWindow, dark: bool, lie: Lie) -> GlassOptions {
    let s = w.scale_factor().unwrap_or(1.);
    let (shape, radius) = match lie {
        Lie::Whole(_) => return GlassOptions::window(dark),
        Lie::Inside(room, r) => {
            let size = w.inner_size().unwrap_or_default();
            let (room, w, h) = ((room * s).round(), size.width as f64, size.height as f64);
            ([room, room, (w - 2. * room).max(0.), (h - 2. * room).max(0.)], r * s)
        }
        // (nothing to show: a speck outside the window, so that the glass is there at once when it is wanted again)
        Lie::Rect([_, _, w, h, _]) if w < 1. || h < 1. => ([-400., -400., 1., 1.], 0.),
        Lie::Rect([x, y, w, h, r]) => ([x * s, y * s, w * s, h * s], r * s),
        Lie::Panes([x, y, w, h]) => ([x * s, y * s, w * s, h * s], 0.),
    };
    // a glass that moves throws its own shadow: one drawn by the page would be a frame ahead of it
    // (one that waits under its own picture throws none yet: there would be two)
    let waits = w.label() == "notch" && crate::face::BEHIND.load(std::sync::atomic::Ordering::Relaxed);
    let shadow = (matches!(lie, Lie::Rect(_)) && !waits).then_some(Shadow { opacity: 0.3, dy: 6., blur: 26. });
    GlassOptions { dark, radius_px: Some(radius as f32), cut_corners: true, shape: Some(shape.map(|v| v as f32)), shadow }
}

/// Puts glass under the window, or changes the glass it has. False when there is none to be had.
pub(crate) fn put(w: &WebviewWindow, glass: &Glass, dark: bool, lie: Lie) -> bool {
    if !can() {
        take(w);
        return false;
    }
    let Ok(h) = w.hwnd() else { return false };
    let hwnd = h.0 as isize;
    let mat = made_of(glass, lie);
    rf_glass::set_material(Some(hwnd), Some(mat));
    let opts = options(w, dark, lie);
    let new = WINDOWS.guard().insert(w.label().to_string(), On { hwnd, dark, lie, mat }).is_none_or(|o| o.hwnd != hwnd);
    if new || !matches!(rf_glass::state(hwnd), GlassState::Running | GlassState::Starting) {
        if !rf_glass::attach_with(hwnd, opts) {
            take(w);
            return false;
        }
    } else {
        rf_glass::set_options(hwnd, opts);
    }
    tell(w, hwnd);
    true
}

/// Puts glass under several places of one window, each a rectangle with its corner radius (page pixels). False when there is none to
/// be had, or no place for it.
pub(crate) fn put_panes(w: &WebviewWindow, glass: &Glass, dark: bool, panes: &[[f64; 5]]) -> bool {
    let (Some(all), Ok(h)) = (around(panes), w.hwnd()) else {
        take(w);
        return false;
    };
    let s = w.scale_factor().unwrap_or(1.);
    let lie = Lie::Panes(all);
    rf_glass::set_panes(h.0 as isize, panes.iter().map(|p| p.map(|v| (v * s) as f32)).collect());
    if !put(w, glass, dark, lie) {
        return false;
    }
    fit(w, Some(lie));
    true
}
/// One place gets one glass with a shadow of its own, several get panes of one glass.
pub(crate) fn put_under(w: &WebviewWindow, glass: &Glass, dark: bool, places: &[[f64; 5]]) -> bool {
    if let [_, _, ..] = places {
        return put_panes(w, glass, dark, places);
    }
    whole(w);
    put(w, glass, dark, Lie::Rect(places.first().copied().unwrap_or_default()))
}
/// The same glass, in other places of its window.
pub(crate) fn move_to(w: &WebviewWindow, places: &[[f64; 5]]) {
    if let ([_, _, ..], Some(all)) = (places, around(places)) {
        let Some(hwnd) = WINDOWS.guard().get(w.label()).map(|o| o.hwnd) else { return };
        let s = w.scale_factor().unwrap_or(1.);
        rf_glass::set_panes(hwnd, places.iter().map(|p| p.map(|v| (v * s) as f32)).collect());
        fit(w, Some(Lie::Panes(all)));
    } else {
        whole(w);
        fit(w, Some(Lie::Rect(places.first().copied().unwrap_or_default())));
    }
}
/// No panes any more: the glass is one piece again.
fn whole(w: &WebviewWindow) {
    let hwnd = WINDOWS.guard().get(w.label()).filter(|o| matches!(o.lie, Lie::Panes(_))).map(|o| o.hwnd);
    if let Some(h) = hwnd {
        rf_glass::set_panes(h, Vec::new());
    }
}

/// The rectangle that holds them all.
pub(crate) fn around(panes: &[[f64; 5]]) -> Option<[f64; 4]> {
    let edge = |f: fn(&[f64; 5]) -> f64, pick: fn(f64, f64) -> f64| panes.iter().map(f).reduce(pick);
    let (l, t) = (edge(|p| p[0], f64::min)?, edge(|p| p[1], f64::min)?);
    Some([l, t, edge(|p| p[0] + p[2], f64::max)? - l, edge(|p| p[1] + p[3], f64::max)? - t])
}

/// How round the glass of this window is, when it lies inside a clear room (page pixels).
pub(crate) fn round(label: &str) -> Option<f64> {
    WINDOWS.guard().get(label).and_then(|o| if let Lie::Inside(_, r) = o.lie { Some(r) } else { None })
}
/// Whether the window of this name has glass now.
pub(crate) fn under(label: &str) -> bool {
    WINDOWS.guard().contains_key(label)
}
/// The same glass in the same place of another window of the same size (face.rs). True when it is there, or there is none to lend.
pub(crate) fn lend(w: &WebviewWindow, to: isize) -> bool {
    let Some((dark, lie, mat)) = WINDOWS.guard().get(w.label()).map(|o| (o.dark, o.lie, o.mat)) else { return to == 0 };
    if to == 0 {
        return false;
    }
    rf_glass::set_material(Some(to), Some(mat));
    if !rf_glass::attach_with(to, options(w, dark, lie)) {
        return false;
    }
    for _ in 0..100 {
        match rf_glass::state(to) {
            GlassState::Running => return true,
            GlassState::Starting => std::thread::sleep(Duration::from_millis(20)),
            _ => return false,
        }
    }
    false
}

/// Takes the glass off the window again.
pub(crate) fn take(w: &WebviewWindow) {
    if let Some(on) = WINDOWS.guard().remove(w.label()) {
        rf_glass::detach(on.hwnd);
    }
}

/// The window has another size, or its glass another place in it.
pub(crate) fn fit(w: &WebviewWindow, to: Option<Lie>) {
    let mut all = WINDOWS.guard();
    let Some(on) = all.get_mut(w.label()) else { return };
    if let Some(l) = to {
        if on.lie == l {
            return;
        }
        on.lie = l;
    }
    if !matches!(on.lie, Lie::Whole(_)) {
        rf_glass::set_options(on.hwnd, options(w, on.dark, on.lie));
    }
}

/// The window was shown: the glass draws at once, and the page hears whether it did.
pub(crate) fn shown(w: &WebviewWindow) {
    let hwnd = WINDOWS.guard().get(w.label()).map(|o| o.hwnd);
    if let Some(h) = hwnd {
        rf_glass::shown(h);
        tell(w, h);
    }
}

/// Tells the page when the first picture is there (only then does it let go of its own pane), or that there will be none. A window
/// nobody sees has no picture yet: it is asked again when it is shown.
fn tell(w: &WebviewWindow, hwnd: isize) {
    if rf_glass::state(hwnd) == GlassState::Running {
        let _ = w.emit_to(w.label(), "liquid", true);
        return;
    }
    // one that waits is enough
    if !WAITING.guard().insert(hwnd) {
        return;
    }
    let w = w.clone();
    std::thread::spawn(move || {
        let went = wait(&w, hwnd);
        WAITING.guard().remove(&hwnd);
        // taken away and put back just now: who put it back found this one still waiting
        if went && rf_glass::state(hwnd) != GlassState::Off {
            tell(&w, hwnd);
        }
    });
}
static WAITING: Mutex<BTreeSet<isize>> = Mutex::new(BTreeSet::new());

/// Glass that nobody could see has no first picture yet: something moved on the screen, and it may be seen now.
pub(crate) fn again(w: &WebviewWindow) {
    let hwnd = WINDOWS.guard().get(w.label()).map(|o| o.hwnd);
    if let Some(h) = hwnd.filter(|h| rf_glass::state(*h) == GlassState::Starting) {
        tell(w, h);
    }
}

/// True when the glass was taken away meanwhile.
fn wait(w: &WebviewWindow, hwnd: isize) -> bool {
    for _ in 0..600 {
        match rf_glass::state(hwnd) {
            GlassState::Running => {
                let _ = w.emit_to(w.label(), "liquid", true);
                return false;
            }
            GlassState::Failed(why) => {
                crate::logs::write("foolmoon", &format!("glass on {}: {why}", w.label()));
                take(w);
                let _ = w.emit_to(w.label(), "liquid", false);
                return false;
            }
            GlassState::Off => return true,
            GlassState::Starting => std::thread::sleep(Duration::from_millis(25)),
        }
    }
    false
}

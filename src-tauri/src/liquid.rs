//! Liquid glass behind the launcher's own windows. The page is see-through and draws the words; crates/rf-glass draws the pane under
//! it: what is really on the screen behind the window, blurred, tinted and bent at the edge, live. The numbers come from the look
//! (`Glass` in src/ui/material.ts), so a window, the taskbar and the other apps are cut from one glass.
//!
//! Where it cannot be had (Windows' transparency effects are off, the battery is being saved, a remote session, a graphics driver that
//! refuses) nothing is attached and the page keeps the plain pane it draws by itself; it is told with the event `liquid`.

use crate::Lock;
use foolmoon_core::theme::Glass;
use rf_glass::{GlassOptions, GlassState, Material, Shadow};
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{Emitter, WebviewWindow};

/// What is on each window: its handle, and how the glass lies in it.
struct On {
    hwnd: isize,
    dark: bool,
    lie: Lie,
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
        Lie::Rect(_) => 12.,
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
    };
    // a glass that moves throws its own shadow: one drawn by the page would be a frame ahead of it
    let shadow = matches!(lie, Lie::Rect(_)).then_some(Shadow { opacity: 0.3, dy: 6., blur: 26. });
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
    rf_glass::set_material(Some(hwnd), Some(made_of(glass, lie)));
    let opts = options(w, dark, lie);
    let new = WINDOWS.guard().insert(w.label().to_string(), On { hwnd, dark, lie }).is_none_or(|o| o.hwnd != hwnd);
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
    let w = w.clone();
    std::thread::spawn(move || {
        for _ in 0..600 {
            match rf_glass::state(hwnd) {
                GlassState::Running => {
                    let _ = w.emit_to(w.label(), "liquid", true);
                    return;
                }
                GlassState::Failed(why) => {
                    crate::logs::write("foolmoon", &format!("glass on {}: {why}", w.label()));
                    take(&w);
                    let _ = w.emit_to(w.label(), "liquid", false);
                    return;
                }
                GlassState::Off => return,
                GlassState::Starting => std::thread::sleep(Duration::from_millis(25)),
            }
        }
    });
}

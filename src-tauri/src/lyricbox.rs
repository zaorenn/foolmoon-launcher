//! The lyrics taken out of the notch: a window of their own that is put anywhere, made any size and
//! pinned there. It is over the other windows or on the desktop under them, and can let the mouse
//! through, so that a game or a document under it is used as if it were not there.
//!
//! Its page (src/lyrics) is a whole web view, so it is only there while something plays: without a
//! song the window hides at once and is closed a minute later, and it comes back with the next song.
//! Where it stood, its size and how it was pinned are kept in `lyricbox.json`.

use crate::Lock;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewWindow, WindowEvent};
use windows::Win32::Foundation::POINT;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

pub const LABEL: &str = "lyrics";
const SMALLEST: (f64, f64) = (220.0, 64.0);
const LARGEST: (f64, f64) = (2400.0, 1600.0);
/// Without a song for this long, the window and the memory of its page are given back.
const KEEP: Duration = Duration::from_secs(60);
/// Pulled out of the notch it hangs from the cursor by its upper edge, this far down (page pixels).
const HELD_AT: f64 = 22.0;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Place {
    /// Taken out of the notch.
    pub on: bool,
    /// The window's corner in screen pixels; none before it was first put somewhere.
    pub at: Option<(i32, i32)>,
    pub w: f64,
    pub h: f64,
    /// Pinned: it is neither moved nor made larger by accident.
    pub still: bool,
    /// The mouse goes through it to whatever is under it.
    pub through: bool,
    /// On the desktop, under the other windows.
    pub under: bool,
}

impl Default for Place {
    fn default() -> Self {
        Place { on: false, at: None, w: 380.0, h: 420.0, still: false, through: false, under: false }
    }
}

impl Place {
    /// A size that can be used, whatever the file says.
    fn sound(mut self) -> Self {
        let fit = |v: f64, (lo, hi): (f64, f64), usual: f64| if v.is_finite() { v.clamp(lo, hi) } else { usual };
        self.w = fit(self.w, (SMALLEST.0, LARGEST.0), 380.0);
        self.h = fit(self.h, (SMALLEST.1, LARGEST.1), 420.0);
        self
    }
}

static PLACE: Mutex<Option<Place>> = Mutex::new(None);
/// Since when nothing plays, while the window is still there.
static QUIET: Mutex<Option<Instant>> = Mutex::new(None);
/// A save is already on its way: moving a window says so many times a second.
static SAVING: AtomicBool = AtomicBool::new(false);
static HELD: AtomicBool = AtomicBool::new(false);

fn file() -> PathBuf {
    crate::store::dir().join("lyricbox.json")
}

fn with<R>(f: impl FnOnce(&mut Place) -> R) -> R {
    let mut g = PLACE.guard();
    f(g.get_or_insert_with(|| crate::store::read::<Place>(&file()).unwrap_or_default().sound()))
}

fn save_soon() {
    if SAVING.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_millis(600));
        // cleared first: what changes from here on asks for a save of its own
        SAVING.store(false, Ordering::Release);
        let p = with(|p| p.clone());
        let _ = crate::store::write(&file(), &serde_json::to_vec_pretty(&p).unwrap_or_default());
    });
}

/// What the window should do about the song: `there` the window exists, `quiet` how long nothing has played.
#[derive(Debug, PartialEq)]
enum Step {
    Open,
    Show,
    Hide,
    Close,
    Nothing,
}

fn step(on: bool, song: bool, there: bool, quiet: Option<Duration>) -> Step {
    match (on, song, there) {
        (false, _, true) => Step::Close,
        (false, _, false) | (true, false, false) => Step::Nothing,
        (true, true, false) => Step::Open,
        (true, true, true) => if quiet.is_some() { Step::Show } else { Step::Nothing },
        (true, false, true) => match quiet {
            None => Step::Hide,
            Some(q) if q >= KEEP => Step::Close,
            Some(_) => Step::Nothing,
        },
    }
}

/// The media watcher's word on whether there is a song, each time it has looked.
pub fn song(app: &AppHandle, is: bool) {
    let mut since = QUIET.guard();
    let s = step(with(|p| p.on), is, app.get_webview_window(LABEL).is_some(), since.map(|t| t.elapsed()));
    match s {
        Step::Hide => *since = Some(Instant::now()),
        Step::Nothing => return,
        _ => *since = None,
    }
    drop(since);
    let a = app.clone();
    let _ = app.run_on_main_thread(move || match s {
        Step::Open => open(&a),
        Step::Close => close(&a),
        Step::Show | Step::Hide => {
            if let Some(w) = a.get_webview_window(LABEL) {
                crate::glass::seen(&w, s == Step::Show);
            }
        }
        Step::Nothing => {}
    });
}

fn open(app: &AppHandle) {
    if app.get_webview_window(LABEL).is_some() {
        return;
    }
    let p = with(|p| p.clone());
    let built = tauri::WebviewWindowBuilder::new(app, LABEL, tauri::WebviewUrl::App("lyrics.html".into()))
        .title("FoolMoon Lyrics")
        .inner_size(p.w, p.h)
        .min_inner_size(SMALLEST.0, SMALLEST.1)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .position(crate::glass::OFF_SCREEN, crate::glass::OFF_SCREEN)
        .build();
    let w = match built {
        Ok(w) => w,
        Err(e) => return crate::logs::write("foolmoon", &format!("lyrics window: {e}")),
    };
    crate::glass::no_window_to_switch_to(&w);
    crate::frame_as(&w, 0xFFFF_FFFE, 0x0018_1416, false);
    let scale = w.scale_factor().unwrap_or(1.0);
    let (pw, ph) = (p.w * scale, p.h * scale);
    match p.at.filter(|a| !crate::pet::on_no_screen(a.0 as f64, a.1 as f64, pw, ph)) {
        Some((x, y)) => {
            let _ = w.set_position(PhysicalPosition::new(x, y));
            // moved to a screen with another scale, it has that screen's size now
            let _ = w.set_size(LogicalSize::new(p.w, p.h));
        }
        // the first time: at the right of the main screen, where it covers the least
        None => {
            if let Some(m) = w.primary_monitor().ok().flatten() {
                let (mp, ms) = (m.position(), m.size());
                let x = mp.x as f64 + ms.width as f64 - pw - 32.0 * scale;
                let _ = w.set_position(PhysicalPosition::new(x as i32, mp.y + (ms.height as f64 * 0.14) as i32));
            }
        }
    }
    apply(&w, &p);
    // out of sight until its page has drawn itself (lyricbox_ready)
    crate::glass::seen(&w, false);
    let own = w.clone();
    w.on_window_event(move |e| {
        if !matches!(e, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
            return;
        }
        let (Ok(at), Ok(size), Ok(scale)) = (own.outer_position(), own.inner_size(), own.scale_factor()) else { return };
        if size.width == 0 || crate::pet::on_no_screen(at.x as f64, at.y as f64, size.width as f64, size.height as f64) {
            return;
        }
        with(|p| {
            p.at = Some((at.x, at.y));
            (p.w, p.h) = (size.width as f64 / scale, size.height as f64 / scale);
        });
        save_soon();
    });
}

/// Pinned, clicked through, over or under the others: what of the place is the window's own.
fn apply(w: &WebviewWindow, p: &Place) {
    let _ = w.set_resizable(!p.still);
    let _ = w.set_ignore_cursor_events(p.through);
    if p.under {
        let _ = w.set_always_on_top(false);
        let _ = w.set_always_on_bottom(true);
    } else {
        let _ = w.set_always_on_bottom(false);
        let _ = w.set_always_on_top(true);
    }
}

fn close(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.close();
    }
}

/// Hangs the window from the cursor until the button is let go.
fn carry(app: AppHandle) {
    if HELD.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        let t0 = Instant::now();
        while unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000 != 0 {
            // (its page takes a moment to start; let go before that, it stands where the cursor was)
            if let Some(w) = app.get_webview_window(LABEL) {
                let (mut c, scale) = (POINT::default(), w.scale_factor().unwrap_or(1.0));
                if unsafe { GetCursorPos(&mut c) }.is_ok() {
                    let wide = w.outer_size().map(|s| s.width).unwrap_or(0) as i32;
                    let _ = w.set_position(PhysicalPosition::new(c.x - wide / 2, c.y - (HELD_AT * scale) as i32));
                }
            }
            if t0.elapsed() > Duration::from_secs(60) {
                break;
            }
            std::thread::sleep(Duration::from_millis(8));
        }
        HELD.store(false, Ordering::Release);
    });
}

fn tell(app: &AppHandle) {
    let _ = app.emit("lyricbox", with(|p| p.clone()));
}

#[tauri::command]
pub fn lyricbox_state() -> Place {
    with(|p| p.clone())
}

/// Takes the lyrics out of the notch or puts them back. `held`: they were dragged out, and hang from the cursor until let go.
// (async: opened, changed or closed inside the call of a page, WebView2 waits for that call to end and it for WebView2, and all of FoolMoon stood still)
#[tauri::command(async)]
pub fn lyricbox_show(app: AppHandle, on: bool, held: bool) {
    with(|p| {
        p.on = on;
        // taken out anew it can be put somewhere, whatever it was before
        if on {
            (p.still, p.through) = (false, false);
        }
    });
    save_soon();
    *QUIET.guard() = None;
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        if !on {
            return close(&a);
        }
        open(&a);
        if held {
            carry(a);
        }
    });
    tell(&app);
}

/// Pins it, lets the mouse through, or puts it on the desktop; what is not named stays.
// (async: opened, changed or closed inside the call of a page, WebView2 waits for that call to end and it for WebView2, and all of FoolMoon stood still)
#[tauri::command(async)]
pub fn lyricbox_set(app: AppHandle, still: Option<bool>, through: Option<bool>, under: Option<bool>) {
    let p = with(|p| {
        p.still = still.unwrap_or(p.still);
        p.through = through.unwrap_or(p.through);
        p.under = under.unwrap_or(p.under);
        p.clone()
    });
    save_soon();
    if let Some(w) = app.get_webview_window(LABEL) {
        apply(&w, &p);
        // what is changed about a hidden window shows it again
        if QUIET.guard().is_some() {
            crate::glass::seen(&w, false);
        }
    }
    tell(&app);
}

/// The page has drawn itself: now there is something to see.
// (async: opened, changed or closed inside the call of a page, WebView2 waits for that call to end and it for WebView2, and all of FoolMoon stood still)
#[tauri::command(async)]
pub fn lyricbox_ready(window: WebviewWindow) {
    if window.label() == LABEL && QUIET.guard().is_none() {
        crate::glass::seen(&window, true);
        crate::spare_memory(&window, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_there_only_while_something_plays() {
        let s = Duration::from_secs;
        assert_eq!(step(false, true, false, None), Step::Nothing, "not taken out: a song opens nothing");
        assert_eq!(step(true, true, false, None), Step::Open);
        assert_eq!(step(true, true, true, None), Step::Nothing);
        assert_eq!(step(true, false, true, None), Step::Hide, "the song ended: out of the way at once");
        assert_eq!(step(true, false, true, Some(s(5))), Step::Nothing, "kept for the next song");
        assert_eq!(step(true, true, true, Some(s(5))), Step::Show);
        assert_eq!(step(true, false, true, Some(s(60))), Step::Close, "its memory is given back");
        assert_eq!(step(true, false, false, None), Step::Nothing);
        assert_eq!(step(false, true, true, None), Step::Close);
    }

    #[test]
    fn a_place_from_a_file_can_always_be_used() {
        let p: Place = serde_json::from_str(r#"{"on":true,"w":1,"h":99999,"later":3}"#).unwrap();
        let p = p.sound();
        assert_eq!((p.w, p.h), (SMALLEST.0, LARGEST.1));
        assert!(p.on && !p.through && p.at.is_none());
        assert_eq!(Place { w: f64::NAN, ..Default::default() }.sound().w, 380.0);
    }
}

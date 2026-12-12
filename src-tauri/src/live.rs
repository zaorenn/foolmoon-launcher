//! Moon Live: a spoken conversation in which MoonAgent sees the screen. While seeing is on, each
//! message to MoonAgent goes with the screen the user works on, as it is at that moment, and the
//! notch shows that it sees, with a click to stop. Nothing is kept: the picture goes with that one
//! message and is gone. Seeing left unused for 20 minutes stops by itself.

use crate::computer::Shot;
use crate::Lock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

static SEES: AtomicBool = AtomicBool::new(false);
/// When seeing was turned on or last used.
static LAST: Mutex<Option<Instant>> = Mutex::new(None);
const IDLE: Duration = Duration::from_secs(20 * 60);

/// Seeing on or off; the notch hears of every change ("live-state").
pub fn set(on: bool) {
    let was = SEES.swap(on, Ordering::SeqCst);
    *LAST.guard() = on.then(Instant::now);
    if was != on {
        if let Some(app) = crate::moon::app() {
            let _ = app.emit("live-state", on);
        }
    }
}

/// Whether MoonAgent sees the screen now.
pub fn sees() -> bool {
    if !SEES.load(Ordering::SeqCst) {
        return false;
    }
    if LAST.guard().is_none_or(|t| t.elapsed() > IDLE) {
        set(false);
        return false;
    }
    true
}

/// The screen for the message being sent, while seeing is on. Tests never read the PC's screen.
pub fn screen() -> Option<Shot> {
    if cfg!(test) || !sees() {
        return None;
    }
    *LAST.guard() = Some(Instant::now());
    let (x, y, w, h) = crate::computer::work_screen();
    crate::computer::capture_rect(x, y, w, h).map_err(|e| crate::logs::write("foolmoon", &format!("live: {e}"))).ok()
}

/// Who hears what is said: MoonAgent while it sees the screen (no other agent gets the picture),
/// otherwise the agent picked in the notch or the launcher.
pub fn agent() -> String {
    if sees() {
        crate::moon::ID.to_string()
    } else {
        crate::cmd::agent::chosen()
    }
}

/// "Moon Live": seeing on and a conversation started, listening for the first thing said.
pub fn start(app: &AppHandle) {
    set(true);
    let _ = app.emit("talk-start", ());
    std::thread::spawn(|| {
        crate::wake::pause();
        crate::dictation::send(crate::dictation::Ev::Follow);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seeing_stops_after_twenty_minutes_unused() {
        set(true);
        assert!(sees());
        *LAST.guard() = Some(Instant::now() - IDLE - Duration::from_secs(1));
        assert!(!sees());
        assert!(!SEES.load(Ordering::SeqCst), "it is off, not only reported off");
        set(true);
        assert_eq!(agent(), crate::moon::ID, "while it sees, what is said goes to MoonAgent");
        set(false);
        assert!(!sees());
        // tests never take a picture of the screen, seeing or not
        set(true);
        assert!(screen().is_none());
        set(false);
    }
}

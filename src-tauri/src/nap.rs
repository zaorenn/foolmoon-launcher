//! The launcher's page is a browser page, and one that nobody looks at still costs about 46 MB. So it sleeps after a while unused: it
//! stays made, runs nothing and gives its memory back, and is there again at once. (It was let go and made anew before: a fifth of a
//! second on a PC with nothing to do, and close to a whole one on a busy one, each time its key was pressed after a while.)
//! What is typed before it listens is held back by the keyboard hook (winkey.rs) and handed to the search box, so no letter is lost.

use crate::Lock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

/// The page listens (it says so itself: `launcher_ready`).
static READY: AtomicBool = AtomicBool::new(false);
/// Its key was pressed before the page listened: it shows as soon as it does.
static WANTED: AtomicBool = AtomicBool::new(false);
/// The view it is to open with ("clip", "notes"…), when it was asked for one.
static VIEW: Mutex<Option<String>> = Mutex::new(None);
/// Since when nobody has used it.
static AWAY: Mutex<Option<Instant>> = Mutex::new(None);
/// A page that has not said anything by then is shown as it is.
const PATIENCE: Duration = Duration::from_millis(2500);

/// The launcher's window; made when it is not there.
fn window(app: &AppHandle) -> Option<WebviewWindow> {
    if let Some(w) = app.get_webview_window("launcher") {
        return Some(w);
    }
    let made = app.config().app.windows.iter().find(|w| w.label == "launcher").ok_or("no launcher in the configuration".to_string()).and_then(|c| tauri::WebviewWindowBuilder::from_config(app, c).and_then(|b| b.build()).map_err(|e| e.to_string()));
    match made {
        Ok(w) => {
            crate::dress_launcher(&w);
            Some(w)
        }
        Err(e) => {
            crate::logs::write("foolmoon", &format!("the launcher's window could not be made: {e}"));
            None
        }
    }
}

/// The window, when it can show now. Otherwise it is on its way and shows by itself.
pub fn wake(app: &AppHandle) -> Option<WebviewWindow> {
    let w = window(app)?;
    if READY.load(Ordering::Acquire) {
        return Some(w);
    }
    if !WANTED.swap(true, Ordering::AcqRel) {
        let a = app.clone();
        std::thread::spawn(move || {
            std::thread::sleep(PATIENCE);
            let b = a.clone();
            let _ = a.run_on_main_thread(move || show_wanted(&b));
        });
    }
    None
}

/// It was asked for and is not there yet; a second press takes that back.
pub fn take_back() -> bool {
    VIEW.guard().take();
    WANTED.swap(false, Ordering::AcqRel)
}

/// It is on its way.
pub fn coming() -> bool {
    WANTED.load(Ordering::Acquire)
}

fn show_wanted(app: &AppHandle) {
    if !WANTED.swap(false, Ordering::AcqRel) {
        return;
    }
    if let Some(w) = app.get_webview_window("launcher") {
        crate::show_launcher(app, &w);
        if let Some(v) = VIEW.guard().take() {
            let _ = app.emit_to("launcher", "launcher-open", v);
        }
    }
}

/// Opens one of its views, now or as soon as the page is there.
pub fn view(app: &AppHandle, v: String) {
    if READY.load(Ordering::Acquire) {
        let _ = app.emit_to("launcher", "launcher-open", v);
    } else {
        *VIEW.guard() = Some(v);
    }
}

#[tauri::command]
pub fn launcher_ready(app: AppHandle) {
    READY.store(true, Ordering::Release);
    AWAY.guard().get_or_insert_with(Instant::now);
    let a = app.clone();
    let _ = app.run_on_main_thread(move || show_wanted(&a));
}

/// Puts its page to sleep, or has it run again. (Shown, a page that sleeps wakes by itself.)
fn sleep(w: &WebviewWindow, yes: bool) {
    use webview2_com::{Microsoft::Web::WebView2::Win32::ICoreWebView2_3, TrySuspendCompletedHandler};
    use windows_core::Interface;
    let _ = w.with_webview(move |page| unsafe {
        let c = page.controller();
        let _ = c.SetIsVisible(!yes);
        if yes {
            if let Ok(v) = c.CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_3>()) {
                let _ = v.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))));
            }
        }
    });
}

/// It shows now: whatever it was, it is awake.
pub fn up(w: &WebviewWindow) {
    used(true);
    sleep(w, false);
}

/// It was opened (true) or put away.
pub fn used(open: bool) {
    *AWAY.guard() = (!open).then(Instant::now);
}

fn due(away: Option<Instant>, after: Duration) -> bool {
    away.is_some_and(|t| t.elapsed() >= after)
}

/// The page sleeps when nobody has opened it for `after`.
pub fn rest(app: &AppHandle, after: Duration) {
    if !due(*AWAY.guard(), after) {
        return;
    }
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        // (its key may have been pressed since)
        if !due(*AWAY.guard(), after) || WANTED.load(Ordering::Acquire) {
            return;
        }
        let Some(w) = a.get_webview_window("launcher").filter(|w| !w.is_visible().unwrap_or(true)) else { return };
        sleep(&w, true);
        *AWAY.guard() = None;
    });
}

/// `FOOLMOON_STAGE=nap`: puts the page to sleep and wakes it a few times, unseen, and logs how long it takes to answer; then sleeps longer and opens.
#[cfg(debug_assertions)]
pub fn time_it(app: &AppHandle) {
    let a = app.clone();
    std::thread::spawn(move || {
        for _ in 0..5 {
            std::thread::sleep(Duration::from_secs(4));
            *AWAY.guard() = Some(Instant::now());
            rest(&a, Duration::ZERO);
            std::thread::sleep(Duration::from_secs(3));
            READY.store(false, Ordering::Release);
            let (b, t) = (a.clone(), Instant::now());
            let _ = a.run_on_main_thread(move || {
                if let Some(w) = window(&b) {
                    sleep(&w, false);
                    let _ = w.eval("window.__TAURI_INTERNALS__.invoke('launcher_ready')");
                }
            });
            while !READY.load(Ordering::Acquire) && t.elapsed() < PATIENCE {
                std::thread::sleep(Duration::from_millis(1));
            }
            crate::logs::write("foolmoon", &format!("nap: there after {} ms", t.elapsed().as_millis()));
        }
        // and once out of a longer sleep as its key opens it, to be looked at
        *AWAY.guard() = Some(Instant::now());
        rest(&a, Duration::ZERO);
        std::thread::sleep(Duration::from_secs(25));
        let b = a.clone();
        let _ = a.run_on_main_thread(move || crate::toggle_launcher(&b));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_only_after_its_time_and_never_while_it_is_open() {
        let long = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
        assert!(due(Some(long), Duration::from_secs(5)));
        assert!(!due(Some(long), Duration::from_secs(60)));
        assert!(!due(None, Duration::ZERO));
    }

    #[test]
    fn a_second_press_takes_the_first_back() {
        WANTED.store(true, Ordering::Release);
        *VIEW.guard() = Some("clip".into());
        assert!(take_back());
        assert!(!take_back() && VIEW.guard().is_none());
    }
}

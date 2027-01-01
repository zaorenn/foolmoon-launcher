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
/// Since when it sleeps, until it is let go altogether; and what it looked like then.
static SLEPT: Mutex<Option<Instant>> = Mutex::new(None);
static STILL: Mutex<Option<crate::face::Still>> = Mutex::new(None);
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
    // its picture is there at once, and its page a third of a second later (making that keeps this thread busy)
    if !READY.load(Ordering::Acquire) && !WANTED.load(Ordering::Acquire) {
        if let Some(s) = STILL.guard().as_ref().filter(|s| !s.old()) {
            if let Some(at) = crate::launcher_spot(app, None, Some(s.scale)) {
                crate::face::still(s, at);
            }
        }
    }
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
    crate::face::still_gone();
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

/// What it looks like may change now (the settings open): its picture is not shown again.
pub fn forget_still() {
    STILL.guard().take();
}

/// Lets the page go that has slept for `after` and is the last one: with it goes the whole browser behind it.
pub fn leave(app: &AppHandle, after: Duration) {
    let alone = |a: &AppHandle| a.webview_windows().keys().all(|k| k == "launcher") && crate::doze::lay().is_some();
    if !due(*SLEPT.guard(), after) || !alone(app) {
        return;
    }
    let Some(w) = app.get_webview_window("launcher") else { return };
    // it is photographed first: woken, but not shown
    let clear = crate::launcher_room() == 0.;
    sleep(&w, false);
    std::thread::sleep(Duration::from_millis(250));
    let still = crate::face::still_of(&w, crate::launcher_room(), crate::liquid::round("launcher").unwrap_or(if clear { 8. } else { 18. }));
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(w) = a.get_webview_window("launcher").filter(|w| !w.is_visible().unwrap_or(true)) else { return };
        if SLEPT.guard().is_none() || WANTED.load(Ordering::Acquire) {
            return;
        }
        if still.is_none() || !alone(&a) {
            crate::logs::write("foolmoon", "launcher: no picture of its page, it stays");
            sleep(&w, true);
            *SLEPT.guard() = Some(Instant::now());
            return;
        }
        *STILL.guard() = still;
        *SLEPT.guard() = None;
        READY.store(false, Ordering::Release);
        crate::liquid::take(&w);
        let _ = w.destroy();
        crate::logs::write("foolmoon", "launcher: its page is let go");
    });
}

/// It was opened (true) or put away.
pub fn used(open: bool) {
    *SLEPT.guard() = None;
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
        *SLEPT.guard() = Some(Instant::now());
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

/// `FOOLMOON_STAGE=cold`: lets both pages go, so that nothing of the browser is left, then opens the launcher and logs how long it took.
#[cfg(debug_assertions)]
pub fn time_cold(app: &AppHandle) {
    let a = app.clone();
    std::thread::spawn(move || {
        for _ in 0..4 {
            std::thread::sleep(Duration::from_secs(6));
            *AWAY.guard() = Some(Instant::now());
            rest(&a, Duration::ZERO);
            crate::doze::rest(&a, Duration::ZERO);
            std::thread::sleep(Duration::from_secs(4));
            leave(&a, Duration::ZERO);
            std::thread::sleep(Duration::from_secs(8));
            let (b, t) = (a.clone(), Instant::now());
            let _ = a.run_on_main_thread(move || crate::toggle_launcher(&b));
            let (mut seen, mut there) = (None, None);
            while there.is_none() && t.elapsed() < Duration::from_secs(5) {
                seen = seen.or_else(|| crate::face::still_up().then(|| t.elapsed().as_millis()));
                there = a.get_webview_window("launcher").is_some_and(|w| w.is_visible().unwrap_or(false)).then(|| t.elapsed().as_millis());
                std::thread::sleep(Duration::from_millis(1));
            }
            crate::logs::write("foolmoon", &format!("cold: its picture after {seen:?} ms, its page after {there:?} ms"));
            std::thread::sleep(Duration::from_secs(1));
            let b = a.clone();
            let _ = a.run_on_main_thread(move || {
                if b.get_webview_window("launcher").is_some_and(|w| w.is_visible().unwrap_or(false)) {
                    crate::toggle_launcher(&b);
                }
            });
        }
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

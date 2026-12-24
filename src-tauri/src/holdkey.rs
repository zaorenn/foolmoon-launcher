//! MoonCall's push to talk: whether one chosen key is held down, whatever app is in front.
//!
//! Only asked for while a call goes on and only about that one key, about eighty times a second. It is not a hook: no key passes
//! through FoolMoon, nothing is kept from the game in front, and which other keys are pressed is not known here.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// The key asked about now (0: none) in the lower half, and how often that changed in the upper one: a watcher stops when it is not its turn any more.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// The mouse's two main buttons and Escape have work of their own; the rest are keys, or the mouse's others. Pure.
fn can_be_held(vk: u32) -> bool {
    matches!(vk, 0x04..=0xFE) && vk != 0x1B
}

/// Asks for `key` from here on, 0 for none. What this asking is called, or None when nothing has to be watched.
fn ask(key: u32) -> Option<u64> {
    let key = if can_be_held(key) { key } else { 0 };
    let was = ASKED.try_update(Ordering::SeqCst, Ordering::SeqCst, |o| Some(((o >> 32) + 1) << 32 | key as u64)).unwrap_or(0);
    (key != 0).then(|| ((was >> 32) + 1) << 32 | key as u64)
}

/// Tells `f` each time the key goes down or up, until another is asked for or `there` says the listener is gone.
fn watch(turn: u64, down: impl Fn(i32) -> bool, there: impl Fn() -> bool, f: impl Fn(bool)) {
    let key = (turn & 0xffff_ffff) as i32;
    let (mut was, mut n) = (false, 0u32);
    while ASKED.load(Ordering::SeqCst) == turn {
        let now = down(key);
        if now != was {
            was = now;
            f(now);
        }
        n = n.wrapping_add(1);
        if n.is_multiple_of(80) && !there() {
            break;
        }
        std::thread::sleep(Duration::from_millis(12));
    }
    if was {
        f(false);
    }
}

/// The call's page asks for its key when a call begins, and for none (0) when it is over.
#[tauri::command]
pub fn call_hold(app: AppHandle, key: u32) {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    let Some(turn) = ask(key) else { return };
    std::thread::spawn(move || {
        watch(
            turn,
            |k| unsafe { GetAsyncKeyState(k) } < 0,
            || app.get_webview_window(crate::call::LABEL).is_some(),
            |on| {
                let _ = app.emit_to(crate::call::LABEL, "call-held", on);
            },
        )
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicUsize};
    use std::sync::{Arc, Mutex};

    #[test]
    fn a_held_key_is_told_once_and_let_go_when_the_call_is_over() {
        assert!(can_be_held(0x56) && can_be_held(0x05) && !can_be_held(0x01) && !can_be_held(0x1B) && !can_be_held(0) && !can_be_held(0x200));
        assert_eq!(ask(0x01), None, "a mouse click never opens the microphone");
        let turn = ask(0x56).unwrap();
        let (held, asked, told) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicUsize::new(0)), Arc::new(Mutex::new(vec![])));
        let (h, a, t) = (held.clone(), asked.clone(), told.clone());
        let w = std::thread::spawn(move || {
            watch(turn, |k| { a.store(k as usize, Ordering::SeqCst); h.load(Ordering::SeqCst) }, || true, |on| t.lock().unwrap().push(on))
        });
        let wait = |n: usize| {
            for _ in 0..200 {
                if told.lock().unwrap().len() >= n { break; }
                std::thread::sleep(Duration::from_millis(10));
            }
        };
        held.store(true, Ordering::SeqCst);
        wait(1);
        held.store(false, Ordering::SeqCst);
        wait(2);
        held.store(true, Ordering::SeqCst);
        wait(3);
        // the call ends with the key still down: the microphone must not stay open
        assert_eq!(ask(0), None);
        w.join().unwrap();
        assert_eq!(asked.load(Ordering::SeqCst), 0x56);
        assert_eq!(*told.lock().unwrap(), [true, false, true, false]);
        // a page that is gone is not told for ever
        let turn = ask(0x56).unwrap();
        watch(turn, |_| false, || false, |_| {});
        ask(0);
    }
}

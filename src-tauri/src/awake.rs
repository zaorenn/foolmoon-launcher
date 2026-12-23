//! Keeps the PC and its screens awake for as long as was asked: a long download, a film, a talk. Windows is asked through a power
//! request, which `powercfg /requests` shows with its reason and which ends with FoolMoon.

use crate::Lock;
use serde::Serialize;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Power::{PowerClearRequest, PowerCreateRequest, PowerRequestDisplayRequired, PowerRequestSystemRequired, PowerSetRequest};
use windows::Win32::System::Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0};

/// A battery this low ends it: better asleep than empty.
const LOW: u8 = 15;

#[derive(Serialize, Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub on: bool,
    /// When it ends, in unix milliseconds; 0 for until it is switched off.
    pub until: u64,
}

struct Held(isize);

impl Drop for Held {
    fn drop(&mut self) {
        let h = HANDLE(self.0 as _);
        unsafe {
            let _ = PowerClearRequest(h, PowerRequestSystemRequired);
            let _ = PowerClearRequest(h, PowerRequestDisplayRequired);
            let _ = CloseHandle(h);
        }
    }
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static ON: Mutex<Option<(Held, State)>> = Mutex::new(None);

pub fn init(app: AppHandle) {
    let _ = APP.set(app);
}

pub fn state() -> State {
    ON.guard().as_ref().map(|o| o.1).unwrap_or_default()
}

fn hold() -> Result<Held, String> {
    let mut why: Vec<u16> = crate::tools::t("FoolMoon: uyanık tutuluyor", "FoolMoon: kept awake").encode_utf16().chain([0]).collect();
    unsafe {
        let cx = REASON_CONTEXT { Version: 0, Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING, Reason: REASON_CONTEXT_0 { SimpleReasonString: PWSTR(why.as_mut_ptr()) } };
        let h = Held(PowerCreateRequest(&cx).map_err(|e| e.message())?.0 as isize);
        PowerSetRequest(HANDLE(h.0 as _), PowerRequestSystemRequired).map_err(|e| e.message())?;
        PowerSetRequest(HANDLE(h.0 as _), PowerRequestDisplayRequired).map_err(|e| e.message())?;
        Ok(h)
    }
}

/// Awake for so many minutes, or (0) until it is switched off.
pub fn on(minutes: u64) -> Result<State, String> {
    let st = State { on: true, until: if minutes == 0 { 0 } else { crate::notes::now() + minutes.min(24 * 60) * 60_000 } };
    let had = {
        let mut g = ON.guard();
        let had = g.is_some();
        match g.as_mut() {
            Some(o) => o.1 = st,
            None => *g = Some((hold()?, st)),
        }
        had
    };
    if !had {
        std::thread::spawn(watch);
    }
    told(st);
    Ok(st)
}

pub fn off() -> State {
    let was = ON.guard().take();
    if was.is_some() {
        told(State::default());
    }
    State::default()
}

fn told(st: State) {
    if let Some(a) = APP.get() {
        let _ = a.emit("awake", st);
    }
}

/// Whether it is over: its time came, or the battery is nearly empty. Pure.
fn over(st: State, now: u64, power: Option<(u8, bool)>) -> bool {
    (st.until != 0 && now >= st.until) || matches!(power, Some((p, false)) if p <= LOW)
}

fn watch() {
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let st = state();
        if !st.on {
            return;
        }
        if over(st, crate::notes::now(), crate::procs::power().map(|(p, plugged, _)| (p, plugged))) {
            off();
            return;
        }
    }
}

/// What was done, in words; `minutes` None is off.
pub fn said(minutes: Option<u64>) -> Result<String, String> {
    let tr = crate::tools::tr();
    match minutes {
        None => {
            let had = state().on;
            off();
            Ok(match (tr, had) {
                (true, true) => "Bilgisayar artık kendi zamanında uyuyabilir.".into(),
                (true, false) => "Zaten uyanık tutulmuyordu.".into(),
                (false, true) => "The PC may sleep at its own time again.".into(),
                (false, false) => "It was not being kept awake.".into(),
            })
        }
        Some(m) => {
            let st = on(m)?;
            Ok(match (tr, st.until) {
                (true, 0) => "Sen kapatana kadar uyumayacak, ekran da açık kalacak.".into(),
                (true, u) => format!("Saat {} olana kadar uyumayacak, ekran da açık kalacak.", crate::intent::local_text(u)),
                (false, 0) => "It stays awake with its screen on until you switch this off.".into(),
                (false, u) => format!("It stays awake with its screen on until {}.", crate::intent::local_text(u)),
            })
        }
    }
}

#[tauri::command]
pub fn awake_state() -> State {
    state()
}

/// `minutes` None is off, 0 until it is switched off.
#[tauri::command]
pub fn awake_set(minutes: Option<u64>) -> Result<State, String> {
    match minutes {
        Some(m) => on(m),
        None => Ok(off()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_ends_at_its_time_or_when_the_battery_is_nearly_empty() {
        let st = |until| State { on: true, until };
        assert!(!over(st(0), 1, None) && !over(st(100), 99, Some((80, false))));
        assert!(over(st(100), 100, None));
        assert!(over(st(0), 1, Some((15, false))));
        assert!(!over(st(0), 1, Some((5, true))), "plugged in");
    }

    #[test]
    fn it_is_held_and_let_go() {
        assert!(on(30).unwrap().until > crate::notes::now());
        assert!(state().on);
        assert_eq!(on(0).unwrap(), State { on: true, until: 0 });
        assert_eq!(off(), State::default());
        assert!(!state().on);
    }
}

//! The open apps on the notch (Settings, Notch, "Taskbar in the notch"). Windows says when a window opens, closes,
//! comes to the front or changes its name; between those the thread sleeps, and with the setting off there is none.

use crate::Lock;
use std::collections::HashMap;
use std::sync::atomic::{AtomicIsize, AtomicU32, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, PartialEq, serde::Serialize)]
pub struct Task {
    pub hwnd: isize,
    pub app: String,
    pub title: String,
    pub icon: Option<String>,
    pub active: bool,
}

/// The thread that listens, 0 when there is none.
static WATCHER: AtomicU32 = AtomicU32::new(0);
/// The app window last in front. The notch takes the front when clicked, which must not count.
static FRONT: AtomicIsize = AtomicIsize::new(0);
static LAST: Mutex<Vec<Task>> = Mutex::new(Vec::new());
static ICONS: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);

fn icon(exe: &str) -> Option<String> {
    if let Some(i) = ICONS.guard().get_or_insert_with(HashMap::new).get(exe) {
        return i.clone();
    }
    let i = crate::icons::render_name(exe, 32, true).map(|p| crate::icons::data_url(&p));
    ICONS.guard().get_or_insert_with(HashMap::new).insert(exe.to_string(), i.clone());
    i
}

fn note_front() {
    let h = unsafe { GetForegroundWindow() };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    if !h.is_invalid() && pid != std::process::id() {
        FRONT.store(h.0 as isize, Ordering::Relaxed);
    }
}

/// In the order the windows were first seen, so an icon does not move when its window comes to the front.
fn in_order(old: &[isize], mut now: Vec<Task>) -> Vec<Task> {
    // the new ones come front first from Windows; the sort keeps those in the order given
    now.sort_by_key(|t| old.iter().position(|h| *h == t.hwnd).unwrap_or(usize::MAX));
    now
}

fn read() -> Vec<Task> {
    let front = FRONT.load(Ordering::Relaxed);
    let now = crate::procs::windows()
        .into_iter()
        .map(|w| Task {
            active: w.hwnd == front && !unsafe { IsIconic(HWND(w.hwnd as _)) }.as_bool(),
            app: crate::procs::app_name(&w.exe),
            icon: icon(&w.exe),
            title: w.title,
            hwnd: w.hwnd,
        })
        .collect();
    let old: Vec<isize> = LAST.guard().iter().map(|t| t.hwnd).collect();
    in_order(&old, now)
}

fn refresh(app: &AppHandle) {
    let now = read();
    let mut last = LAST.guard();
    if *last != now {
        *last = now.clone();
        let _ = app.emit_to("notch", "tasks", now);
    }
}

unsafe extern "system" fn changed(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
    // only whole windows: the same events come for every menu item and text caret
    if object != OBJID_WINDOW.0 || child != 0 || h.is_invalid() {
        return;
    }
    if event == EVENT_SYSTEM_FOREGROUND {
        note_front();
    } else {
        // tooltips, menus and hidden helper windows come and go all the time: only a window on the list matters
        // when it leaves or renames itself, and only a visible one of its own when it arrives
        let listed = LAST.guard().iter().any(|t| t.hwnd == h.0 as isize);
        if !listed && !(IsWindowVisible(h).as_bool() && GetAncestor(h, GA_ROOT) == h) {
            return;
        }
        // a title that spins (a terminal, a page loading) is read at most once a second
        if listed && event == EVENT_OBJECT_NAMECHANGE {
            let _ = PostThreadMessageW(GetCurrentThreadId(), WM_APP, WPARAM(1000), LPARAM(0));
            return;
        }
    }
    let _ = PostThreadMessageW(GetCurrentThreadId(), WM_APP, WPARAM(150), LPARAM(0));
}

fn stop() {
    let old = WATCHER.swap(0, Ordering::SeqCst);
    if old != 0 {
        let _ = unsafe { PostThreadMessageW(old, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
    LAST.guard().clear();
}

fn start(app: AppHandle) {
    stop();
    std::thread::spawn(move || unsafe {
        WATCHER.store(GetCurrentThreadId(), Ordering::SeqCst);
        let hooks: Vec<_> = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ]
        .into_iter()
        .map(|(a, b)| SetWinEventHook(a, b, None, Some(changed), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS))
        .collect();
        note_front();
        refresh(&app);
        // a burst of events becomes one look, a moment after the first
        let (mut due, mut wait) = (0usize, 0);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            if m.message == WM_APP {
                // the sooner of the two waits holds
                let ms = m.wParam.0 as u32;
                if due == 0 || ms < wait {
                    if due != 0 {
                        let _ = KillTimer(None, due);
                    }
                    (due, wait) = (SetTimer(None, 0, ms, None), ms);
                }
            } else if m.message == WM_TIMER && due != 0 {
                let _ = KillTimer(None, due);
                due = 0;
                refresh(&app);
            } else {
                DispatchMessageW(&m);
            }
        }
        for h in hooks {
            let _ = UnhookWinEvent(h);
        }
    });
}

/// Turns the listening on or off and gives the windows open now.
#[tauri::command]
pub async fn taskbar_set(app: AppHandle, on: bool) -> Vec<Task> {
    if !on {
        stop();
        return Vec::new();
    }
    note_front();
    let now = tauri::async_runtime::spawn_blocking(read).await.unwrap_or_default();
    start(app);
    now
}

/// A click on an app's icon, with that app's windows. None in front: the first comes up. One in front: the next of
/// the app's windows, or with only one it is put away.
#[tauri::command]
pub fn taskbar_click(windows: Vec<isize>) {
    let open: Vec<isize> = LAST.guard().iter().map(|t| t.hwnd).collect();
    let ws: Vec<isize> = windows.into_iter().filter(|w| open.contains(w)).collect();
    let front = FRONT.load(Ordering::Relaxed);
    let Some(&first) = ws.first() else { return };
    match ws.iter().position(|w| *w == front) {
        Some(i) if ws.len() > 1 => {
            crate::procs::bring_front(ws[(i + 1) % ws.len()]);
        }
        Some(_) if !unsafe { IsIconic(HWND(front as _)) }.as_bool() => {
            let _ = unsafe { ShowWindow(HWND(front as _), SW_MINIMIZE) };
        }
        _ => {
            crate::procs::bring_front(first);
        }
    }
}

#[tauri::command]
pub fn taskbar_start() {
    crate::winshell::open_start();
}

#[derive(serde::Serialize)]
pub struct Tray {
    volume: u32,
    muted: bool,
    battery: Option<u8>,
    charging: bool,
}

/// What the island by the clock shows.
#[tauri::command]
pub async fn taskbar_tray() -> Option<Tray> {
    tauri::async_runtime::spawn_blocking(|| {
        let (volume, muted) = crate::system::volume().ok()?;
        let power = crate::procs::power();
        Some(Tray { volume, muted, battery: power.map(|p| p.0), charging: power.is_some_and(|p| p.1) })
    })
    .await
    .ok()
    .flatten()
}

/// Windows' own quick settings (Win+A) or notifications with the calendar (Win+N).
#[tauri::command]
pub fn taskbar_panel(which: String) {
    let key = if which == "notices" { b'N' } else { b'A' };
    crate::winkey::press_combo(windows::Win32::UI::Input::KeyboardAndMouse::MOD_WIN.0, key.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_keep_their_places_and_new_ones_go_to_the_end() {
        let t = |hwnd| Task { hwnd, app: String::new(), title: String::new(), icon: None, active: false };
        let got: Vec<isize> = in_order(&[1, 2, 3], vec![t(9), t(3), t(1)]).iter().map(|t| t.hwnd).collect();
        assert_eq!(got, [1, 3, 9]);
    }
}

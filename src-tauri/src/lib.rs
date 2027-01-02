// (the list of MoonAgent's tools is one long json!)
#![recursion_limit = "256"]

mod acp;
mod cards;
mod cmd;
mod apps;
mod appsets;
mod barge;
mod moonnotes;
mod afar;
mod away;
mod awake;
mod day;
mod describe;
mod dues;
mod desks;
mod deskopen;
mod outputs;
mod flow;
mod chats;
mod clipboard;
mod cloud;
mod cloud_way;
mod chatgpt;
mod router;
mod backup;
mod board;
mod com;
mod focus;
mod call;
mod callapp;
mod gifs;
mod cues;
mod code;
mod logs;
mod stats;
mod ports;
mod components;
mod dialog;
mod computer;
mod controls;
mod inside;
mod point;
mod convert;
mod corners;
mod dictation;
mod dictpolish;
mod whisper;
mod engine;
mod errors;
mod fg;
mod games;
mod files;
mod fixes;
mod find;
mod everything;
mod family;
mod glass;
mod combos;
mod keeper;
mod lmfiles;
mod keeps;
mod lens;
mod liquid;
mod remake;
mod slow;
mod site;
mod snap;
mod live;
mod winrun;
mod wm;
mod shell;
mod winshell;
mod market;
mod quiet;
mod widgets;
mod tweaks;
mod icons;
mod intent;
mod meaning;
mod mind;
mod holdkey;
mod leftover;
mod meant;
mod style;
mod media;
mod memory;
mod meet;
mod doze;
mod early;
mod face;
mod decide;
mod nap;
mod inbox;
mod notices;
mod messages;
mod models;
mod moon;
mod notch;
mod notes;
mod packs;
mod panes;
mod page;
mod pet;
mod petmind;
mod procs;
mod pulse;
mod luna;
mod servers;
mod settings;
mod shelf;
mod tidy;
mod snippets;
mod store;
mod clean;
mod phone;
mod phrase;
mod seen;
mod sent;
mod system;
mod text;
mod toast;
mod trophies;
mod theme_sync;
mod tools;
mod updater;
mod tts;
mod vcrt;
mod undo;
mod uses;
mod vault;
mod veil;
mod res;
mod routine;
mod grab;
mod guard;
mod hear;
mod drops;
mod giving;
mod loads;
mod lyricbox;
mod pals;
mod habits;
mod jobs;
mod keymap;
mod perms;
mod evals;
mod movein;
mod music;
mod myvoice;
mod play;
mod player;
mod postcard;
mod preview;
mod mcp;
mod skills;
mod sticky;
mod subs;
mod teach;
mod taskbar;
mod tray;
mod voice;
mod piper_own;
mod pocket;
mod serce;
mod tr_words;
mod waits;
mod wake;
mod winkey;
mod yesno;
mod wpn;

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};

/// Locks a mutex even if a thread panicked while holding it; the data is still usable here.
pub(crate) trait Lock<T> {
    fn guard(&self) -> MutexGuard<'_, T>;
}
impl<T> Lock<T> for Mutex<T> {
    fn guard(&self) -> MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Taken by one at a time, and given back whatever happens to who took it: a panic ends its thread, not what it was busy with.
pub(crate) struct Taken(&'static AtomicBool);
impl Taken {
    pub(crate) fn take(by: &'static AtomicBool) -> Option<Taken> {
        (!by.swap(true, Ordering::SeqCst)).then_some(Taken(by))
    }
}
impl Drop for Taken {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// Runs what is to go on until it ends by itself: an error inside it is written down, and it begins anew a moment later.
pub(crate) fn steady(name: &str, mut f: impl FnMut()) {
    while std::panic::catch_unwind(std::panic::AssertUnwindSafe(&mut f)).is_err() {
        logs::write(name, "stopped by an error inside FoolMoon, begins anew");
        std::thread::sleep(std::time::Duration::from_secs(if cfg!(test) { 0 } else { 5 }));
    }
}
#[cfg(test)]
#[test]
fn what_is_to_go_on_begins_anew_after_an_error() {
    let mut n = 0;
    steady("test", || {
        n += 1;
        assert!(n > 2, "on purpose");
    });
    assert_eq!(n, 3);
}

/// Launcher width in logical pixels (Settings ▸ Appearance).
static LAUNCHER_W: AtomicU32 = AtomicU32::new(750);
/// The launcher shows its results (false: only the search bar, while nothing is typed).
static LAUNCHER_OPEN: AtomicBool = AtomicBool::new(true);
/// The search bar alone: what the launcher is until something is typed.
const LAUNCHER_BAR_H: f64 = 72.0;
/// Clear room on every side of it, inside its window, for the shadow it casts and its own corners
/// (0 while it is made of clear stone: Windows then blurs the whole window and rounds it itself).
static LAUNCHER_ROOM: AtomicU32 = AtomicU32::new(0);
pub(crate) const LAUNCHER_SHADOW: u32 = 30;

/// The launcher's height now: the bar alone, or the bar with its results.
fn launcher_h() -> f64 {
    if LAUNCHER_OPEN.load(Ordering::Relaxed) { LAUNCHER_H } else { LAUNCHER_BAR_H }
}
/// The launcher's window as large as it has to be now.
fn size_launcher(w: &tauri::WebviewWindow) {
    let room = 2.0 * LAUNCHER_ROOM.load(Ordering::Relaxed) as f64;
    let _ = w.set_size(tauri::LogicalSize::new(LAUNCHER_W.load(Ordering::Relaxed) as f64 + room, launcher_h() + room));
}
/// The launcher stepped aside to copy the selection of the app behind it; it is coming back.
static GRABBING: AtomicBool = AtomicBool::new(false);
const LAUNCHER_H: f64 = 474.0;

/// Hides the launcher and tells it to clear itself while hidden, so the next open shows a fresh
/// search box on the very first frame instead of the old query for a moment.
fn hide_launcher(w: &tauri::WebviewWindow) {
    winkey::LAUNCHER_UP.store(false, Ordering::Release);
    let _ = w.hide();
    // it opens as the bar alone next time, with nothing typed
    if LAUNCHER_OPEN.swap(false, Ordering::Relaxed) {
        size_launcher(w);
    }
    let _ = w.emit("launcher-hide", ());
    nap::used(false);
    preview::forget();
    spare_memory(w, true);
}

/// A page that stays loaded while hidden, so it opens at once (the launcher, Lens), asks WebView2
/// to keep little memory meanwhile: caches and decoded pictures are let go, and taken again when
/// it is shown. `low` while hidden, false just before it shows.
pub(crate) fn spare_memory(w: &tauri::WebviewWindow, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2_19, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL};
    use windows_core::Interface;
    let _ = w.with_webview(move |page| unsafe {
        // an older WebView2 without the setting keeps its memory as before
        if let Ok(v) = page.controller().CoreWebView2().and_then(|c| c.cast::<ICoreWebView2_19>()) {
            let _ = v.SetMemoryUsageTargetLevel(if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL });
        }
    });
}

/// A window put away to the taskbar keeps little memory until it is opened again.
fn spare_when_minimized(w: &tauri::WebviewWindow) {
    let (page, away) = (w.clone(), AtomicBool::new(false));
    w.on_window_event(move |e| {
        if matches!(e, WindowEvent::Resized(_)) {
            let now = page.is_minimized().unwrap_or(false);
            if away.swap(now, Ordering::Relaxed) != now {
                if page.label() == "settings" {
                    res::settings_away(now);
                }
                spare_memory(&page, now);
            }
        }
    });
}

pub fn toggle_launcher(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("launcher").filter(|w| w.is_visible().unwrap_or(false)) {
        winkey::cancel_opening();
        hide_launcher(&w);
        return;
    }
    if nap::take_back() {
        winkey::cancel_opening();
        winkey::LAUNCHER_UP.store(false, Ordering::Release);
        return;
    }
    winkey::begin_opening();
    winkey::LAUNCHER_UP.store(true, Ordering::Release);
    if let Some(w) = nap::wake(app) {
        show_launcher(app, &w);
    }
}

pub(crate) fn launcher_room() -> f64 {
    LAUNCHER_ROOM.load(Ordering::Relaxed) as f64
}
/// Where the launcher comes up: on the display the pointer is on, placed in that display's pixels (a logical position is
/// worked out with the scale of the display the window is on now, which is wrong when the two displays differ).
/// `scale`: only on a display with this one.
pub(crate) fn launcher_spot(app: &AppHandle, w: Option<&tauri::WebviewWindow>, scale: Option<f64>) -> Option<(i32, i32)> {
    let on_pointer = app.cursor_position().ok().and_then(|p| app.monitor_from_point(p.x, p.y).ok().flatten());
    let m = on_pointer.or_else(|| w.and_then(|w| w.current_monitor().ok().flatten())).or_else(|| app.primary_monitor().ok().flatten())?;
    let s = m.scale_factor();
    if scale.is_some_and(|k| k != s) {
        return None;
    }
    let (mw, mh) = (m.size().width as f64, m.size().height as f64);
    let (mx, my) = (m.position().x as f64, m.position().y as f64);
    let lw = (LAUNCHER_W.load(Ordering::Relaxed) as f64 + 2.0 * launcher_room()) * s;
    Some(((mx + (mw - lw) / 2.0).round() as i32, (my + mh * 0.2 - launcher_room() * s).round() as i32))
}

pub(crate) fn show_launcher(app: &AppHandle, w: &tauri::WebviewWindow) {
    if let Some((x, y)) = launcher_spot(app, Some(w), None) {
        let _ = w.set_position(tauri::PhysicalPosition::new(x, y));
    }
    if let Ok(h) = w.hwnd() {
        fg::remember(h.0 as isize);
    }
    winkey::begin_opening();
    winkey::LAUNCHER_UP.store(true, Ordering::Release);
    nap::up(w);
    spare_memory(w, false);
    let _ = w.show();
    liquid::shown(w);
    force_foreground(w);
    // (its picture was there already: the page takes its place without coming in)
    let there = face::still_up();
    let _ = app.emit_to("launcher", "launcher-show", there);
    if there {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(90));
            face::still_gone();
        });
    }
}

/// Words dictated while the launcher is open go into its search box. They are handed over
/// directly instead of typed as keys, so they still arrive if focus moved during the take, and
/// the launcher is brought back to the front for them. False when the launcher is not open.
pub(crate) fn launcher_dictated(app: &AppHandle, text: &str) -> bool {
    let Some(w) = app.get_webview_window("launcher") else { return false };
    if !w.is_visible().unwrap_or(false) {
        return false;
    }
    let (w2, text) = (w.clone(), text.to_string());
    let _ = w.run_on_main_thread(move || {
        if !launcher_in_front(&w2) {
            force_foreground(&w2);
        }
        let _ = w2.emit_to("launcher", "launcher-dictated", text);
    });
    true
}

/// Windows only lets the app that got the last input take the foreground; a keyboard hook does
/// not count. Attaching to the foreground thread's input queue for a moment lifts that limit, so
/// the launcher gets keyboard focus every time instead of flashing in the background.
fn force_foreground(w: &tauri::WebviewWindow) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::WindowsAndMessaging::{BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, SetForegroundWindow};
    let Ok(h) = w.hwnd() else { return };
    let h = HWND(h.0 as _);
    unsafe {
        let fg = GetForegroundWindow();
        let fg_thread = GetWindowThreadProcessId(fg, None);
        let me = GetCurrentThreadId();
        let attached = fg_thread != 0 && fg_thread != me && AttachThreadInput(me, fg_thread, true).as_bool();
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        if attached {
            let _ = AttachThreadInput(me, fg_thread, false);
        }
        if GetForegroundWindow() != h {
            // Still refused: a key event of our own makes this process the last one with input,
            // which is all Windows asks for. 0xE8 is an unassigned key, so nothing reacts to it.
            use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, KEYBD_EVENT_FLAGS, VIRTUAL_KEY};
            let k = |f: KEYBD_EVENT_FLAGS| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), wScan: 0, dwFlags: f, time: 0, dwExtraInfo: winkey::OURS } } };
            SendInput(&[k(KEYBD_EVENT_FLAGS(0)), k(KEYEVENTF_KEYUP)], std::mem::size_of::<INPUT>() as i32);
            let _ = SetForegroundWindow(h);
        }
    }
    let _ = w.set_focus();
}

/// Windows 11 frame for our borderless windows: rounded corners, a hairline border in the theme
/// colour instead of the default light one, and a dark caption colour. Without the caption colour
/// Windows paints the frame's top edge in the accent colour when "show accent colour on title
/// bars" is on, which shows up as a bright line along the top of the window.
/// Colours are COLORREF, 0x00BBGGRR.
fn style_frame(w: &tauri::WebviewWindow, border: u32, caption: u32) {
    frame_as(w, border, caption, true);
}

/// The same, with Windows 11 corner preference derived from the look's `radius` (px):
/// `<= 2` sharp square, `<= 10` small rounded (4 px), otherwise normal rounded (8 px).
pub(crate) fn frame_corner(w: &tauri::WebviewWindow, border: u32, caption: u32, radius: f64) {
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_CAPTION_COLOR, DWMWA_WINDOW_CORNER_PREFERENCE,
        DWMWCP_DONOTROUND, DWMWCP_ROUND, DWMWCP_ROUNDSMALL,
    };
    let Ok(h) = w.hwnd() else { return };
    let h = HWND(h.0 as _);
    let corner = if radius <= 2.0 {
        DWMWCP_DONOTROUND
    } else if radius <= 10.0 {
        DWMWCP_ROUNDSMALL
    } else {
        DWMWCP_ROUND
    };
    unsafe {
        let _ = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &corner as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(h, DWMWA_BORDER_COLOR, &border as *const _ as _, 4);
        let _ = DwmSetWindowAttribute(h, DWMWA_CAPTION_COLOR, &caption as *const _ as _, 4);
    }
}

/// The same, with the corners Windows rounds or without: a window that draws its own must not get
/// them, as Windows' edge and shadow then follow another curve than what is drawn inside.
fn frame_as(w: &tauri::WebviewWindow, border: u32, caption: u32, round: bool) {
    frame_corner(w, border, caption, if round { 12.0 } else { 0.0 });
}

/// The launcher draws its own edge, so Windows draws none (DWMWA_COLOR_NONE). Of clear stone it fills
/// its window, which Windows blurs and rounds; of any other it stands free in a clear window, with
/// the corners of the look and a shadow of its own.
pub(crate) fn style_launcher(w: &tauri::WebviewWindow, clear: bool) -> u32 {
    frame_as(w, 0xFFFF_FFFE, 0x0018_1416, clear);
    let room = if clear { 0 } else { LAUNCHER_SHADOW };
    if LAUNCHER_ROOM.swap(room, Ordering::Relaxed) != room {
        size_launcher(w);
    }
    room
}

/// A launcher window that was just made: its frame as it was last, and gone when another app comes to the front.
pub(crate) fn dress_launcher(l: &tauri::WebviewWindow) {
    style_launcher(l, LAUNCHER_ROOM.load(Ordering::Relaxed) == 0);
    size_launcher(l);
    let l2 = l.clone();
    l.on_window_event(move |e| {
        if matches!(e, WindowEvent::Resized(_)) {
            liquid::fit(&l2, None);
        }
        // Focus bounces between the window and its webview while it opens, so a single
        // "lost focus" is not enough: wait a moment and hide only if another app
        // really is in front.
        if let WindowEvent::Focused(false) = e {
            let w = l2.clone();
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(140));
                // Dictating into it: stay until the words are in (they bring it back
                // to the front), then look again.
                let t0 = std::time::Instant::now();
                while (dictation::holding() || GRABBING.load(Ordering::SeqCst)) && t0.elapsed() < std::time::Duration::from_secs(120) {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                let w2 = w.clone();
                let _ = w.run_on_main_thread(move || {
                    // (a hidden page that goes to sleep loses the focus too: put away again, it counted as just used)
                    if w2.is_visible().unwrap_or(false) && !launcher_in_front(&w2) {
                        hide_launcher(&w2);
                    }
                });
            });
        }
    });
}

/// Puts the calling thread into background mode: low CPU, disk and memory priority. Chores that
/// run at start-up (the file index, the icon cache) use it so they never compete with the apps
/// the user is opening at the same time.
pub(crate) fn background_thread() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
    }
}

/// True when the foreground window belongs to the launcher (the frame or its webview).
fn launcher_in_front(w: &tauri::WebviewWindow) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetForegroundWindow, GA_ROOT};
    let Ok(h) = w.hwnd() else { return false };
    unsafe {
        let fg = GetForegroundWindow();
        !fg.is_invalid() && GetAncestor(fg, GA_ROOT).0 as isize == h.0 as isize
    }
}

pub(crate) fn open_chat_window(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window("chat") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    use tauri::utils::config::WindowEffectsConfig;
    tauri::WebviewWindowBuilder::new(app, "chat", tauri::WebviewUrl::App("chat.html".into()))
        .title("MoonAgent")
        .inner_size(1120.0, 740.0)
        .min_inner_size(640.0, 460.0)
        .center()
        .decorations(false) // (the page draws the title bar: ui/titlebar.ts)
        .theme(Some(tauri::Theme::Dark))
        .transparent(true)
        .effects(WindowEffectsConfig { effects: vec![backdrop()], ..Default::default() })
        .build()
        .map(|w| {
            style_frame(&w, 0x0024_1d2a, 0x001a_1618);
            spare_when_minimized(&w);
        })
        .map_err(|e| e.to_string())
}

/// FoolMoon runs once per user. A second copy (started by hand while the first sits in the tray)
/// had its own notch and its own microphone listeners, and switching listening off in one left
/// the other listening. Windows lets go of the name when the first copy exits. (Not while
/// developing, so a dev build can run next to the installed app.)
#[cfg_attr(debug_assertions, allow(dead_code))]
const SHOW_EVENT: windows::core::PCWSTR = windows::core::w!("Local\\FoolMoon.show");

/// Starting FoolMoon again while it runs opens the launcher of the copy that runs, rather than
/// doing nothing at all.
#[cfg_attr(debug_assertions, allow(dead_code))]
fn wake_first_copy() {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenEventW, SetEvent, EVENT_MODIFY_STATE};
    unsafe {
        if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, SHOW_EVENT) {
            let _ = SetEvent(h);
            let _ = CloseHandle(h);
        }
    }
}

/// The installer sets this before it replaces FoolMoon's files, so FoolMoon can stop its engines
/// and finish what it is writing instead of being cut off by taskkill.
#[cfg_attr(debug_assertions, allow(dead_code))]
const QUIT_EVENT: windows::core::PCWSTR = windows::core::w!("Local\\FoolMoon.quit");

#[cfg_attr(debug_assertions, allow(dead_code))]
fn listen_for_installer(app: AppHandle) {
    use windows::Win32::Foundation::WAIT_OBJECT_0;
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
    let Ok(h) = (unsafe { CreateEventW(None, true, false, QUIT_EVENT) }) else { return };
    let raw = h.0 as isize;
    std::thread::spawn(move || {
        if unsafe { WaitForSingleObject(windows::Win32::Foundation::HANDLE(raw as *mut _), INFINITE) } == WAIT_OBJECT_0 {
            app.exit(0);
        }
    });
}

/// Waits for a second start (see wake_first_copy) and opens the launcher for it.
#[cfg_attr(debug_assertions, allow(dead_code))]
fn listen_for_second_copy(app: AppHandle) {
    use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject, INFINITE};
    use windows::Win32::Foundation::WAIT_OBJECT_0;
    let Ok(h) = (unsafe { CreateEventW(None, false, false, SHOW_EVENT) }) else { return };
    let raw = h.0 as isize;
    std::thread::spawn(move || loop {
        let h = windows::Win32::Foundation::HANDLE(raw as *mut _);
        if unsafe { WaitForSingleObject(h, INFINITE) } != WAIT_OBJECT_0 {
            return;
        }
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            let shown = a.get_webview_window("launcher").is_some_and(|w| w.is_visible().unwrap_or(false));
            if !shown {
                toggle_launcher(&a);
            }
        });
    });
}

/// The other FoolMoon apps find the launcher in the shared list and can open its Apps page: by a
/// word while it runs, by starting it with `--apps` otherwise.
#[cfg_attr(debug_assertions, allow(dead_code))]
fn join_the_family(app: AppHandle) {
    let a = app.clone();
    let _ = foolmoon_core::call::on(foolmoon_core::apps::LAUNCHER, "apps", move || run_command(&a, "apps"));
    let c = app.clone();
    let _ = foolmoon_core::call::on(foolmoon_core::apps::LAUNCHER, "call", move || run_command(&c, "call"));
    let g = app.clone();
    let _ = foolmoon_core::call::on(foolmoon_core::apps::LAUNCHER, "play", move || run_command(&g, "play"));
    // the one screen snip of the family: MoonFiles' Win+Shift+S (without Explorer) and its control centre button ask for it
    let p = app.clone();
    let _ = foolmoon_core::call::on(foolmoon_core::apps::LAUNCHER, "snap", move || crate::snap::start(&p, "snap"));
    // the one search of the family: MoonFiles' dock search box opens the launcher
    let s = app.clone();
    let _ = foolmoon_core::call::on(foolmoon_core::apps::LAUNCHER, "show", move || {
        let a = s.clone();
        let _ = s.run_on_main_thread(move || {
            if !a.get_webview_window("launcher").is_some_and(|w| w.is_visible().unwrap_or(false)) {
                toggle_launcher(&a);
            }
        });
    });
    std::thread::spawn(move || {
        let _ = foolmoon_core::apps::register(foolmoon_core::apps::LAUNCHER, "FoolMoon", env!("CARGO_PKG_VERSION"), "");
        if std::env::args().any(|a| a == "--apps") {
            // the page is there once its window has loaded
            std::thread::sleep(std::time::Duration::from_millis(1200));
            run_command(&app, "apps");
        }
        for a in [callapp::CALL, callapp::PLAY] {
            if std::env::args().any(|x| x == a.arg) {
                run_command(&app, a.word);
            }
        }
    });
}

/// `FOOLMOON_STAGE=settings,launcher,notch,widgets,lyrics,setup`: only these windows, for looking at them. No keyboard hook, no shortcut, nothing
/// that listens or watches, so it can stand beside the FoolMoon someone works with.
#[cfg(debug_assertions)]
fn stage(app: &AppHandle, what: &str) {
    for one in what.split(',') {
        match one {
            "launcher" | "notch" => {
                let Some(w) = app.get_webview_window(one) else { continue };
                if one == "notch" {
                    notch::place(&w);
                } else {
                    let w2 = w.clone();
                    w.on_window_event(move |e| {
                        if matches!(e, WindowEvent::Resized(_)) {
                            liquid::fit(&w2, None);
                        }
                    });
                }
                let _ = w.show();
                liquid::shown(&w);
            }
            "widgets" => widgets::open(app),
            "nap" => nap::time_it(app),
            "cold" => nap::time_cold(app),
            "doze" => {
                let _ = app.get_webview_window("launcher").map(|w| w.destroy());
                notch::start(app.clone());
                doze::time_it(app);
            }
            "taskbar" => winshell::mind_taskbar(),
            "setup" => open_onboarding(app),
            "moon" => moon::init(app.clone()),
            "call" => {
                let _ = call::open(app, None);
            }
            "keys" => winkey::install(app.clone()),
            "lyrics" => {
                media::pretend();
                lyricbox::song(app, true);
            }
            // over the other windows, to look at them without moving any
            "widgets-front" => {
                widgets::open(app);
                if let Some(w) = app.get_webview_window(widgets::LABEL) {
                    let _ = w.set_always_on_bottom(false);
                    let _ = w.set_always_on_top(true);
                }
            }
            page => {
                let _ = open_settings(app, page.strip_prefix("settings").map(|p| p.trim_start_matches(':').to_string()).filter(|p| !p.is_empty()));
            }
        }
    }
}

/// The notch's window, just made: it lies over the others and lets the mouse through until the pointer is on the notch.
pub(crate) fn dress_notch(n: &tauri::WebviewWindow) {
    glass::no_window_to_switch_to(n);
    notch::place(n);
    let _ = n.set_ignore_cursor_events(true);
    let _ = n.show();
}

/// Mica on Windows 11. Windows 10 has no Mica and would leave the transparent window see-through,
/// so it gets acrylic, which it has had since 1803.
pub(crate) fn backdrop() -> tauri::window::Effect {
    let build: u32 = procs::reg(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "CurrentBuildNumber").parse().unwrap_or(22000);
    if build >= 22000 {
        tauri::window::Effect::Mica
    } else {
        tauri::window::Effect::Acrylic
    }
}

#[cfg_attr(debug_assertions, allow(dead_code))]
fn already_running() -> bool {
    use windows::core::w;
    use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows::Win32::System::Threading::CreateMutexW;
    // the handle is kept open for the life of the process on purpose
    unsafe { CreateMutexW(None, false, w!("Local\\FoolMoon.single")).is_ok() && GetLastError() == ERROR_ALREADY_EXISTS }
}

pub fn run() {
    let args: Vec<String> = std::env::args().collect();
    // the copy that waits to bring FoolMoon back after a crash (keeper.rs)
    if args.iter().any(|a| a == "--keep") {
        keeper::from_args(&args);
        return;
    }
    // the tools for another agent that MoonAgent thinks with (moon/outside.rs)
    if args.iter().any(|a| a == moon::outside::ARG) {
        moon::outside::bridge();
        return;
    }
    logs::catch_panics();
    // `--shelf <kind> <value> [from]`: puts it on the family's shelf (what MoonBrowser's chrome cannot do itself) and is done;
    // the notch hears of it from the file
    if args.iter().any(|a| a == "--shelf") {
        let ok = foolmoon_core::shelf::from_args(&args).is_some_and(|i| foolmoon_core::shelf::add(vec![i]).is_ok());
        std::process::exit(if ok { 0 } else { 2 });
    }
    // `--note <from> <where> <text>`: Not her yerde, a note sent from another app (moonnotes.rs)
    if let Some(ok) = moonnotes::from_args(&args) {
        std::process::exit(if ok { 0 } else { 2 });
    }
    // `--eval <file>`: scores MoonAgent on a set of commands and exits; no windows are made
    if let Some(code) = evals::from_args() {
        std::process::exit(code);
    }
    #[cfg(not(debug_assertions))]
    if already_running() {
        // (Windows' start-up list, after the sign-in task: FoolMoon is there, and nobody asked for its window)
        if args.iter().any(|a| a == settings::SIGN_IN) {
            return;
        }
        // (the Start menu's MoonCall and MoonPlay, and a pin on their windows, run `--call` and `--play`)
        let word = [("--apps", "apps"), (callapp::CALL.arg, callapp::CALL.word), (callapp::PLAY.arg, callapp::PLAY.word)].into_iter().find(|(a, _)| args.iter().any(|x| x == a)).map(|(_, w)| w);
        // its window may only come to the front by leave of the program the user started: this one
        let _ = unsafe { windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(windows::Win32::UI::WindowsAndMessaging::ASFW_ANY) };
        if !word.is_some_and(|w| foolmoon_core::call::tell(foolmoon_core::apps::LAUNCHER, w)) {
            wake_first_copy();
        }
        return;
    }
    #[cfg(not(debug_assertions))]
    keeper::start(&args);
    #[cfg(not(debug_assertions))]
    leftover::clear();
    vcrt::provide();
    // one worker for each core is the usual, 28 threads on a big PC for a program that mostly waits
    let workers = std::thread::available_parallelism().map_or(4, |n| n.get().min(4));
    if let Ok(rt) = tokio::runtime::Builder::new_multi_thread().worker_threads(workers).enable_all().build() {
        tauri::async_runtime::set(Box::leak(Box::new(rt)).handle().clone());
    }
    tauri::Builder::default()
        // no raw keyboard input for its windows: Windows would not call our keyboard hook while one of them is in front (winkey.rs)
        .device_event_filter(tauri::DeviceEventFilter::Always)
        .setup(|app| {
            let handle = app.handle().clone();
            #[cfg(not(debug_assertions))]
            listen_for_second_copy(handle.clone());
            #[cfg(not(debug_assertions))]
            listen_for_installer(handle.clone());
            #[cfg(not(debug_assertions))]
            join_the_family(handle.clone());
            let data = store::dir();
            settings::apply_basic(&settings::get());
            clipboard::start(handle.clone(), data.join("clipboard"));
            if !cfg!(debug_assertions) {
                std::thread::spawn(clipboard::serve);
                std::thread::spawn(moon::lend::serve);
            }
            settings::start_early();
            files::start();
            // search inside files: a small program of its own, low in the queue, gone when FoolMoon goes
            find::start();
            let apps = Arc::new(apps::Apps::new(data));
            let a = apps.clone();
            std::thread::spawn(move || a.refresh());
            apps::watch(apps.clone());
            app.manage(apps);
            app.manage(Arc::new(acp::Acp::new(handle.clone())));
            #[cfg(debug_assertions)]
            if let Ok(what) = std::env::var("FOOLMOON_STAGE") {
                stage(&handle, &what);
                return Ok(());
            }
            moon::init(handle.clone());
            dictation::start(handle.clone());
            // (a neural voice is not loaded here: its gigabytes were read at every start and let go
            // unused minutes later. It loads when somebody starts to talk or write to MoonAgent.)
            std::thread::spawn(voice::clean_temp);
            std::thread::spawn(meet::resume);
            res::start(handle.clone());

            if let Some(n) = app.get_webview_window("notch") {
                dress_notch(&n);
            }
            if let Some(l) = app.get_webview_window("launcher") {
                dress_launcher(&l);
            }
            let h = handle.clone();
            foolmoon_core::system::on_battery_saver(move |on| {
                let _ = h.emit("power", serde_json::json!({ "saver": on }));
            });
            notch::start(handle.clone());
            awake::init(handle.clone());
            uses::start(handle.clone());
            desks::init(handle.clone());
            waits::init(handle.clone());
            sticky::init(handle.clone());
            dues::init(handle.clone());
            day::init(handle.clone());
            flow::watch(handle.clone());
            appsets::start(handle.clone());
            sent::watch(handle.clone());
            phone::watch(handle.clone());
            std::thread::spawn(shelf::move_old);
            quiet::stay_quick();
            quiet::refresh();
            shelf::watch(handle.clone());
            winshell::watch(handle.clone());
            winshell::mind_taskbar();
            site::read();
            notch::watch_downloads(handle.clone());
            notch::watch_spaces(handle.clone());
            media::start(handle.clone());
            updater::start(handle.clone());
            mcp::start();
            pet::start(handle.clone());
            routine::start(handle.clone());
            system::restore_timers(&handle);
            // after several crashes in a row FoolMoon comes back without what is not needed
            let plain = keeper::plain();
            if !plain {
                wake::start();
            }
            messages::start();
            notices::start(handle.clone());
            keeper::tell(&handle, &std::env::args().collect::<Vec<_>>());
            call::init(handle.clone());
            play::start(handle.clone());
            cloud::start();
            luna::watch(app.handle().clone());
            mind::watch(app.handle().clone());
            cloud::people::start(app.handle().clone());
            cloud::letters::start();
            intent::birthdays(app.handle().clone());
            if !plain {
                std::thread::spawn(snap::hold_as_set);
            }
            // On the first run the setup window gets the machine to itself; the pet comes after it. Whoever knows FoolMoon already sees a new
            // setup once, beside everything they have.
            let first = !settings::stored().onboarded;
            if first || (settings::setup_due(&settings::stored()) && !plain) {
                open_onboarding(&handle);
            }
            if !first && !settings::stored().pet_off && !plain {
                pet::open(&handle);
            }
            if settings::stored().onboarded && settings::stored().widgets && !plain {
                widgets::open(&handle);
            }
            tray::start(&handle);
            winkey::install(handle);
            Ok(())
        })
        .invoke_handler({
            let all: Box<dyn Fn(tauri::ipc::Invoke) -> bool + Send + Sync> = Box::new(tauri::generate_handler![
            sticky::sticky_look, sticky::sticky_file, sticky::sticky_save, describe::describe_find, describe::describe_think, describe::describe_open, point::point_show, inside::inside_list, inside::inside_start, inside::inside_stop, inside::inside_forget, inside::inside_find, inside::inside_think, inside::inside_open, teach::teach_list, teach::teach_watch, teach::teach_run, teach::teach_keep, teach::teach_change, teach::teach_delete,
            pulse::sound_watch, router::router_connect, router::router_state, router::account_stop, chatgpt::chatgpt_state, chatgpt::chatgpt_connect, chatgpt::chatgpt_leave,
            chatgpt::chatgpt_models, chatgpt::chatgpt_model, luna::luna_state, luna::luna_code, luna::luna_use, luna::luna_try, luna::luna_refund, luna::luna_plans, luna::luna_pay, mind::mind_state, mind::mind_look, mind::mind_back, mind::mind_delete, mind::mind_bring, mind::mind_share, trophies::trophies_get, trophies::trophies_set, trophies::trophies_did,
            cmd::launcher::launcher_typed, nap::launcher_ready, doze::notch_rest, doze::notch_ready, doze::notch_face, doze::notch_sheet, doze::notch_drawn, site::site_mine, site::site_now, site::site_do, myvoice::myvoice_state, myvoice::myvoice_hear, myvoice::myvoice_stop, myvoice::myvoice_on, myvoice::myvoice_forget, meet::meet_state, meet::meet_said, meet::meet_find, meet::meet_ask, meet::meet_toggle, meet::meet_list, meet::meet_get, meet::meet_name, meet::meet_title, meet::meet_delete, meet::meet_play, meet::meet_text, meet::meet_note, meet::meet_sum, cmd::launcher::wm_run, cmd::launcher::sel_grab, cmd::launcher::sel_put, cmd::launcher::text_task,
            cmd::launcher::apps_list, cmd::launcher::app_icons, cmd::launcher::app_launch, cmd::launcher::apps_refresh, cmd::launcher::type_text,
            cmd::launcher::habits_record, cmd::launcher::habits_snapshot,
            cmd::launcher::app_quit, cmd::launcher::app_find, cmd::launcher::open_target, cmd::launcher::win_read, cmd::launcher::win_run, cmd::launcher::open_link, cmd::launcher::launcher_hide,
            cmd::launcher::launcher_look, cmd::launcher::launcher_fit, cmd::launcher::frame_look, cmd::launcher::battery_saver, cmd::launcher::port_owner, cmd::launcher::port_kill, cmd::launcher::focus_noise,
            cmd::launcher::focus_playing, cmd::launcher::play_cue,
            cmd::launcher::cue_file, cmd::launcher::system_run, cmd::launcher::system_state, cmd::launcher::volume_step,
            cmd::launcher::volume_set, cmd::launcher::weather_now, cmd::launcher::timers_list, cmd::launcher::timer_start,
            cmd::launcher::timer_cancel, cmd::launcher::timer_extend, cmd::launcher::focus_default_sites, cmd::launcher::browser_search, cmd::launcher::browser_tab_go, cmd::launcher::browser_tab_close, cmd::launcher::snippets_list, cmd::launcher::snippet_save, cmd::launcher::snippet_delete,
            cmd::launcher::snippet_paste, cmd::launcher::snippet_preview, cmd::launcher::links_list, cmd::launcher::link_save,
            cmd::launcher::link_delete, cmd::launcher::link_open, cmd::launcher::link_url,
            cmd::clips::clip_list, cmd::clips::clip_image, cmd::clips::clip_file, cmd::clips::clip_copy, cmd::clips::clip_paste, cmd::clips::clip_delete,
            cmd::clips::clip_pin, cmd::clips::clip_clear, cmd::clips::clip_pause, cmd::clips::clip_paused, cmd::clips::clip_ocr, cmd::clips::clip_set,
            cmd::finder::folder_pick, cmd::finder::path_is_dir, cmd::finder::files_search, cmd::finder::files_inside, notch::notch_downloads, play::play_open, callapp::own_apps, callapp::own_app_link, play::play_list, play::play_cover, play::play_picture, play::play_hero, play::play_do, play::play_mark, play::play_set, play::play_loads, play::play_saves, play::play_save, play::play_restore, play::play_save_drop, play::play_place, play::prices::play_prices, play::prices::play_gifts, play::shelf::play_shelf, play::shelf::play_search, play::shelf::play_fill, play::shelf::play_glance, play::shelf::play_film, play::prices::play_wish, play::prices::play_shop, loads::loads_list, loads::loads_do, loads::loads_add, day::day_today, desks::desks_list, desks::desk_now, desks::desk_save, desks::desk_open, desks::desk_back, desks::desk_change, desks::desk_lay, desks::desk_forget, desks::desk_delete, awake::awake_state, awake::awake_set, waits::waits_list, waits::wait_drop, waits::wait_meant, waits::wait_make, waits::wait_add, waits::wait_off, waits::wait_choices, away::away_agent, away::away_again, afar::afar_ask, afar::afar_over, yesno::perm_open, yesno::perm_over, outputs::outputs_list, outputs::output_choose, system::focus_kind_set, system::focus_kind_get, seen::seen_find, seen::seen_since, seen::seen_open, seen::seen_keep, clean::clean_scan, clean::clean_run, flow::flow_list, flow::flow_open, notch::set_sounds, notch::notch_hog, notch::hog_close, notch::hog_quiet, notch::hog_quiet_list, notch::hog_quiet_remove, moonnotes::moonnotes_here, moonnotes::moonnotes_capture, moonnotes::moonnotes_find, moonnotes::moonnotes_open, moonnotes::moonnotes_move_all, cmd::finder::files_status, cmd::finder::everything_install, lens::lens_open, lens::lens_shot, lens::lens_ready, lens::lens_close, lens::lens_act,
            postcard::postcard_qr, postcard::qr_rows, postcard::qr_copy, postcard::postcard_make, postcard::postcard_read, remake::remake_ways, remake::remake, remake::remake_stop, controls::controls_list, controls::controls_press, tidy::tidy_look, tidy::tidy_do, tidy::tidy_back, snap::snap_start, snap::replay_on, snap::snap_draw, snap::shots_wish, snap::shots_list, snap::shots_watch, snap::shot_thumb, snap::shot_image, snap::shot_copy, snap::shot_paste, snap::shot_words, snap::shot_private, snap::shot_pin, snap::shot_delete, snap::shot_save, snap::shot_mark, snap::mark_path, snap::mark_close, combos::win_keys,
            cmd::agent::live_set, cmd::agent::live_get, cmd::agent::live_start, cmd::finder::files_reindex,
            cmd::finder::file_preview, cmd::finder::file_model, cmd::finder::file_icons, cmd::finder::file_reveal, cmd::finder::file_peek, cmd::finder::file_trash, cmd::finder::file_copy,
            cmd::finder::shelf_list, cmd::finder::shelf_add, cmd::finder::shelf_note, cmd::finder::shelf_remove, cmd::finder::shelf_clear, cmd::finder::shelf_copy,
            cmd::finder::shelf_drag,
            cmd::agent::jobs_list, cmd::agent::job_cancel, cmd::agent::agent_tool_groups, cmd::agent::talk_send, cmd::agent::servers_list,
            cmd::agent::server_save, cmd::agent::server_remove, cmd::agent::server_probe, cmd::agent::moon_undo, cmd::agent::moon_history,
            cmd::agent::mcp_list, cmd::agent::mcp_save, cmd::agent::mcp_remove, cmd::agent::mcp_toggle, cmd::agent::skills_list,
            cmd::agent::skills_import, cmd::agent::skills_folder, cmd::agent::agents_list, cmd::agent::agent_install, cmd::agent::agent_choose, cmd::agent::media_thumb, cmd::agent::agent_prompt, cmd::agent::agent_cancel,
            cmd::agent::agent_permission, cmd::agent::moon_detect, cmd::agent::moon_reset, cmd::agent::moon_warm, cmd::agent::voice_warm, cmd::agent::chats_list, cmd::agent::chats_find, cmd::agent::chat_pick, cmd::agent::chat_paste,
            cmd::agent::chat_open, cmd::agent::chat_new, cmd::agent::chat_delete, cmd::agent::chat_rename, cmd::agent::chat_pin, cmd::agent::chat_view,
            cmd::agent::chat_window, cmd::agent::chat_take_back, cmd::agent::chat_export, cmd::agent::messages_list,
            inbox::inbox_list, inbox::inbox_reply, inbox::inbox_press, inbox::inbox_open, inbox::inbox_dismiss, inbox::inbox_clear, inbox::inbox_later, notices::notices, notices::notices_quiet, notices::notices_close, notices::notices_later, phone::phone_state, phone::phone_icons, phone::phone_send, phone::phone_ask, page::page_send, phone::device_do,
            cmd::agent::notes_list, cmd::agent::note_save, cmd::agent::note_delete, cmd::agent::todos_list, cmd::agent::todo_save,
            cmd::agent::todo_delete, cmd::agent::memory_list, cmd::agent::memory_delete, cmd::agent::memory_clear, cmd::agent::moon_intro,
            cmd::agent::moon_preview,
            cmd::engines::models_advice, cmd::engines::model_pull, cmd::engines::engine_get, cmd::engines::engine_fast, cmd::engines::model_cancel, cmd::engines::resources, cmd::engines::engine_unload, cmd::engines::engines_unload_idle,
            cmd::engines::model_remove, cmd::engines::models_move, cmd::engines::model_use, cmd::engines::sys_stats, cmd::engines::model_unload,
            cmd::engines::components_list, cmd::engines::component_install, cmd::engines::component_cancel, cmd::engines::component_remove, cmd::engines::components_leftovers, cmd::engines::components_clear,
            cmd::speech::dictation_status, cmd::speech::mic_test, cmd::speech::dictated, cmd::speech::dictated_forget, cmd::speech::tts_speak, cmd::speech::tts_stop, cmd::speech::tts_voices,
            cmd::speech::tts_test, cmd::speech::tts_prepare, cmd::speech::tts_check, cmd::speech::wake_status, cmd::speech::wake_test,
            cmd::speech::wake_toggle, cmd::speech::voice_catalog, cmd::speech::voice_explain, cmd::speech::talk_listen, cmd::speech::talk_stop, cmd::speech::barge_watch, cmd::speech::voices_list,
            cmd::speech::voice_clips, cmd::speech::voice_clip_add, cmd::speech::voice_clip_remove, cmd::speech::voice_piper_add, cmd::speech::voice_piper_remove, cmd::speech::voice_hardware,
            lyricbox::lyricbox_state, lyricbox::lyricbox_show, lyricbox::lyricbox_set, lyricbox::lyricbox_ready, cmd::playback::media_now, cmd::playback::media_lyrics, cmd::playback::media_control, cmd::playback::player_show,
            cmd::playback::player_sign_in, cmd::playback::player_captions, cmd::playback::player_close,
            cmd::playback::youtube_search, cmd::playback::youtube_thumb, cmd::playback::youtube_play_now,
            cmd::notch_pet::pet_undock, cmd::notch_pet::notch_place, cmd::notch_pet::pet_hit, cmd::notch_pet::pet_walk, cmd::notch_pet::pet_stop,
            pet::pet_bring, cmd::notch_pet::pet_spot, cmd::notch_pet::pet_show, cmd::notch_pet::pet_home, cmd::notch_pet::pet_action, cmd::notch_pet::pet_share, uses::uses_now, petmind::petmind_get, petmind::petmind_set, petmind::petmind_forget, petmind::petmind_lines, petmind::petmind_talk, petmind::petmind_write, routine::routine_do, routine::routine_list, routine::routine_set, cmd::notch_pet::packs_list,
            cmd::notch_pet::pack_get, cmd::notch_pet::pack_import, cmd::notch_pet::pack_remove, cmd::notch_pet::pack_export,
            cmd::notch_pet::pack_save_local, cmd::notch_pet::pack_share_encode, cmd::notch_pet::pack_share_import, cmd::notch_pet::theme_sync_write, cmd::notch_pet::theme_app_write, cmd::notch_pet::theme_app_list,
            taskbar::taskbar_set, taskbar::taskbar_click, taskbar::taskbar_focus, taskbar::taskbar_close, taskbar::taskbar_start, taskbar::taskbar_tray, taskbar::taskbar_panel, taskbar::taskbar_more, taskbar::taskbar_icon, cmd::notch_pet::notch_isles, cmd::notch_pet::notch_hit, cmd::notch_pet::notch_beside, cmd::notch_pet::notch_glass, cmd::notch_pet::notch_glass_at, cmd::notch_pet::notch_opened, cmd::notch_pet::notch_focus, cmd::notch_pet::notch_leave,
            cmd::app::keyboard_health, cmd::app::keyboard_off, cmd::app::settings_get, cmd::app::settings_set, cmd::app::settings_open,
            cmd::app::onboarding_done, cmd::app::onboarding_open, cmd::app::data_dir, cmd::app::ui_log, cmd::app::update_status, cmd::app::update_check,
            cmd::app::update_install, cmd::app::hotkeys_check, cmd::app::hotkey_try, cmd::app::backup_export, cmd::app::backup_import,
            cmd::app::winkey_enable, cmd::app::winkey_lesson,
            call::call_do, panes::call_panes, holdkey::call_hold, board::board_list, slow::slow_why, movein::movein_widgets, slow::slow_close, slow::family_health, board::board_add, board::board_sound, board::board_remove, call::call_back_start, call::call_back_state, call::call_back_code, call::call_back_take, call::call_back_stop, call::call_gif, call::call_state, call::call_small, call::call_ready, call::call_switch, call::call_ways, call::call_media, call::call_mark, call::call_open, call::call_paste, call::call_thumb, call::call_pick,
            cmd::family::family_show, cmd::family::family_page, cmd::family::family_check, cmd::family::family_install, cmd::family::family_open,
            appsets::appsets, appsets::appset, appsets::appset_wish, appsets::appset_open,
            cmd::family::family_close, cmd::family::family_remove, cmd::family::family_key, cmd::family::family_task_key,
            cloud::cloud_status, cloud::cloud_prefs, cloud::cloud_signup, cloud::cloud_verify_otp, cloud::cloud_resend,
            cloud::cloud_signin, cloud::cloud_recover, cloud::cloud_reset, cloud::cloud_signout, cloud::cloud_push, cloud::cloud_pull,
            veil::veil_get, veil::veil_set, cloud::people::people_me, cloud::people::people_save, cloud::people::people_off, cloud::people::people_find, cloud::people::people_ask,
            cloud::chats::cloud_chats, cloud::chats::cloud_chats_set, cloud::chats::cloud_chats_leave, cloud::sync::cloud_sync, cloud::shop::store_list, cloud::shop::store_put, cloud::shop::store_drop, cloud::shop::store_again, cloud::shop::store_mark, cloud::shop::store_report, call::call_link, call::call_caption, call::call_caption_can,
            cloud::people::people_asks, cloud::people::people_answer, cloud::people::people_block, cloud::people::people_blocked,
            cloud::cloud_ways, cloud::cloud_way, cloud::cloud_way_stop, cloud::cloud_lock, cloud::cloud_step, cloud::cloud_step_back, cloud::cloud_unlock, cloud::cloud_fresh, cloud::cloud_new_code, cloud::cloud_second_start, cloud::cloud_second_on, cloud::cloud_second_off, cloud::cloud_password, cloud::cloud_delete,
            notch::active_space_now, system::audio_sessions_list, system::audio_session_set,
            widgets::widgets_show, widgets::widgets_shape, widgets::widgets_glass, widgets::widgets_covered, market::market_peek, market::wallpaper_thumb, winshell::winshell_status, winshell::winshell_set_dock, winshell::winshell_pick_start, winshell::winshell_apply_dock_style, winshell::winshell_set_shell_guard,
            winshell::winshell_set_tweak, winshell::winshell_apply_preset, winshell::winshell_restore_windows,
            system::quick_controls_get, system::quick_volume_set, system::quick_mute_toggle, system::quick_dark_toggle, system::system_dark, system::quick_open_uri
            ]);
            move |i| {
                trophies::saw(i.message.command(), i.message.payload());
                all(i)
            }
        })
        .build(context())
        .expect("error while running FoolMoon")
        .run(|app, event| {
            // no page is left when all of them rest (nap.rs); only what is told to end it does
            if let tauri::RunEvent::ExitRequested { code: None, api, .. } = &event {
                api.prevent_exit();
            }
            if let tauri::RunEvent::Exit = event {
                // saying goodbye takes a few seconds: nothing of it stands on the screen meanwhile, not answering
                app.webview_windows().values().for_each(|w| drop(w.hide()));
                // The job ends these with FoolMoon anyway; stopping them here lets the model leave
                // the GPU and the voice worker finish its file before the process is gone.
                // the Win key is Windows' (or MoonFiles') again once FoolMoon is gone
                trophies::save();
                let _ = foolmoon_core::shared::set_flag("launcherWinKey", false);
                let _ = foolmoon_core::shared::set_flag("launcherNotch", false);
                site::mine(false);
                let _ = foolmoon_core::focus::set(None, &[]);
                let _ = foolmoon_core::shared::set_flag("launcherTaskKey", false);
                snap::stop_film(true);
                snap::replay::stop();
                if let Some(h) = clipboard::HIST.get() {
                    h.save();
                }
                clipboard::clear_shots();
                call::stop();
                engine::stop();
                whisper::stop();
                voice::stop_worker();
            }
        });
}

/* ---------- settings ---------- */

/// Runs a command bound to a global hotkey: window layouts act on the window in front, view
/// commands open the launcher straight into that view.
pub fn run_command(app: &AppHandle, cmd: &str) {
    // Hotkeys arrive on the keyboard hook's thread. A slow command there (telling every window
    // about dark mode, a window that does not answer) would stall typing, and Windows drops a hook
    // that keeps it waiting, after which no shortcut or Win key works. So commands run elsewhere.
    if let Some(a) = cmd.strip_prefix("sys:") {
        let a = a.to_string();
        std::thread::spawn(move || {
            if let Err(e) = system::run(&a) {
                logs::write("foolmoon", &format!("shortcut sys:{a}: {e}"));
            }
        });
        return;
    }
    if let Some(w) = cmd.strip_prefix("wm:") {
        fg::remember(0);
        let w = w.to_string();
        std::thread::spawn(move || {
            if let Err(e) = wm::run(&w) {
                logs::write("foolmoon", &format!("shortcut wm:{w}: {e}"));
            }
        });
        return;
    }
    // a desk set up by its key, or the windows put back as they were before it
    if cmd == "desk-back" || cmd.starts_with("desk:") {
        let (a, id) = (app.clone(), cmd.strip_prefix("desk:").map(String::from));
        std::thread::spawn(move || {
            let r = id.map_or_else(desks::back, |id| desks::open(&a, &id));
            if let Err(e) = r {
                logs::write("foolmoon", &format!("shortcut desk: {e}"));
            }
        });
        return;
    }
    // where to press in the app in front
    if let Some(goal) = cmd.strip_prefix("point:") {
        point::show(app, goal.to_string());
        return;
    }
    // the captions, a job that is shown or done again
    if matches!(cmd, "subs" | "subs:on" | "subs:off") || cmd.starts_with("teach:") {
        let (a, c) = (app.clone(), cmd.to_string());
        std::thread::spawn(move || {
            let r = match c.as_str() {
                "subs" => subs::toggle(),
                "subs:on" | "subs:off" => subs::set(c == "subs:on"),
                "teach:new" => teach::toggle(&a),
                "teach:keep" => teach::teach_keep().map(snap::tell),
                c => teach::run(&a, &c[6..]),
            };
            if let Err(e) = r {
                snap::tell(e);
            }
        });
        return;
    }
    // Lens: freeze the screen and search a part of it
    if cmd == "launcher" {
        let a = app.clone();
        let _ = app.run_on_main_thread(move || toggle_launcher(&a));
        return;
    }
    if cmd == "live" {
        live::start(app);
        return;
    }
    if cmd == "snap" || cmd.starts_with("snap:") {
        snap::start(app, cmd);
        return;
    }
    if cmd == "meet" {
        std::thread::spawn(|| {
            if let Err(e) = meet::toggle() {
                logs::write("foolmoon", &format!("recording: {e}"));
                moon::emit("meet-failed", serde_json::json!(e));
            }
        });
        return;
    }
    // another FoolMoon app; Windows' own when it will not open
    if let Some(id) = cmd.strip_prefix("app:") {
        let id = id.to_string();
        std::thread::spawn(move || {
            if family::open(&id).is_err() && id == "moonfiles" {
                let _ = shell::open("explorer.exe", "open");
            }
        });
        return;
    }
    if cmd == "call" {
        let a = app.clone();
        // building a window here would hold the thread that has to build it
        tauri::async_runtime::spawn(async move {
            let _ = call::open(&a, None);
        });
        return;
    }
    if cmd == "play" {
        let a = app.clone();
        tauri::async_runtime::spawn(async move {
            let _ = play::open(&a);
        });
        return;
    }
    if cmd == "lens" {
        lens::open(app);
        return;
    }
    // Keyboard mode: the notch takes the keyboard, open as if the pointer were on it.
    if cmd == "notch" {
        let a = app.clone();
        let _ = app.run_on_main_thread(move || {
            cmd::notch_pet::notch_focus(a.clone());
            let _ = a.emit_to("notch", "notch-keys", ());
        });
        return;
    }
    let a = app.clone();
    let view = cmd.to_string();
    let _ = app.run_on_main_thread(move || {
        if !a.get_webview_window("launcher").is_some_and(|w| w.is_visible().unwrap_or(false)) && !nap::coming() {
            toggle_launcher(&a);
        }
        nap::view(&a, view);
    });
}

pub(crate) fn open_settings(app: &AppHandle, page: Option<String>) -> Result<(), String> {
    if let Some(l) = app.get_webview_window("launcher") {
        hide_launcher(&l);
    }
    nap::forget_still();
    let page = page.filter(|p| p.chars().all(|c| c.is_ascii_alphanumeric()));
    if let Some(w) = app.get_webview_window("settings") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if let Some(p) = page {
            let _ = w.emit("settings-page", p);
        }
        return Ok(());
    }
    use tauri::utils::config::WindowEffectsConfig;
    let url = match &page {
        Some(p) => format!("settings.html#{p}"),
        None => "settings.html".into(),
    };
    tauri::WebviewWindowBuilder::new(app, "settings", tauri::WebviewUrl::App(url.into()))
        .title("FoolMoon")
        .inner_size(960.0, 720.0)
        .min_inner_size(760.0, 520.0)
        .center()
        .decorations(false) // (the page draws the title bar: ui/titlebar.ts)
        .theme(Some(tauri::Theme::Dark))
        .transparent(true)
        .effects(WindowEffectsConfig { effects: vec![backdrop()], ..Default::default() })
        .build()
        .map(|w| {
            // a dark edge, not the accent colour Windows would paint it in
            style_frame(&w, 0x0024_1d2a, 0x001a_1618);
            spare_when_minimized(&w);
        })
        .map_err(|e| e.to_string())
}

/// The cinematic first-run setup, shown until it is finished once.
fn open_onboarding(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("onboarding") {
        let _ = w.show();
        let _ = w.set_focus();
        return;
    }
    // as large as its workshops like, and never larger than the screen has room for
    let room = app.primary_monitor().ok().flatten().map_or((1200.0, 780.0), |m| {
        let s = m.size().to_logical::<f64>(m.scale_factor());
        (s.width - 48.0, s.height - 96.0)
    });
    let (width, height) = (room.0.clamp(900.0, 1200.0), room.1.clamp(600.0, 780.0));
    let built = tauri::WebviewWindowBuilder::new(app, "onboarding", tauri::WebviewUrl::App("onboarding.html".into()))
        .title("FoolMoon")
        .inner_size(width, height)
        // one size, but not `resizable(false)`: Windows then paints the frame around the page, white, instead of leaving it clear
        .min_inner_size(width, height)
        .max_inner_size(width, height)
        .maximizable(false)
        .center()
        .decorations(false)
        .theme(Some(tauri::Theme::Dark))
        .background_color(tauri::window::Color(14, 11, 12, 255))
        .build();
    if let Ok(w) = built {
        style_frame(&w, 0x0016_1014, 0x000C_0B0E); // #141016 border, #0E0B0C caption: the backdrop
        let _ = w.set_focus();
    }
}

fn context() -> tauri::Context {
    tauri::generate_context!()
}

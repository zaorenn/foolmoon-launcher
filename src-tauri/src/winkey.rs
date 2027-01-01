//! Takes over a lone press of the Windows key.
//!
//! The Win key press is held back from Windows. If another key follows while Win is down, we
//! replay "Win down + that key" so every Win combination (Win+E, Win+Shift+S, Win+V, ...) still
//! works. If Win is released on its own, Windows never saw it at all, so the Start menu cannot
//! open, and we toggle the launcher instead. Kept down for a moment it opens Start: MoonFiles' where
//! its dock is there, else the launcher.
//!
//! Windows' own Start and its search do not open at all while FoolMoon runs, unless Settings ▸ Shortcuts leaves them to Windows:
//! Ctrl+Esc is answered here, and where they come up another way (a click on Windows' own button, Win+S) they are closed and the
//! launcher opens (`start_came`). Nothing of Windows is changed for that: it lasts as long as this process does, so after a crash
//! the next press of Win is Windows' again. A FoolMoon that is there and does not answer gives it back too (`stuck`).
//!
//! Some of Windows' combinations are FoolMoon's while their switch is on (combos.rs): Win+Shift+S
//! and Print Screen open the capture, Win+V the clipboard history. Windows never sees their last
//! key. While the capture is up, every other key is the capture's too (snap/over.rs).
//!
//! The same hook handles hold-to-talk dictation: the dictation key is held back while it is
//! down (so Right Alt does not open menus), and if another key arrives in the meantime the key
//! is replayed so AltGr characters and shortcuts keep working.
//!
//! Alt+Space with Space kept down dictates into the launcher it opened: what is said goes into
//! its search box when Space comes up. A quick Alt+Space only opens it, as before.
//!
//! Windows takes a hook away without a word when it answers too slowly. A second hook on a thread of
//! its own stands behind the first for that: a key the first was not called for is handled there and
//! then in its place, so not even the press that finds it gone reaches Windows' own Start, and the
//! first is put back. (Raw Input told of a dropped hook before. It must not be used for the keyboard
//! anywhere in this process: Windows then no longer calls our hooks while a window of ours is in
//! front, and a press of Win with the launcher open opened Start.) Ctrl+Alt+Shift+F12, the tray menu or Settings ▸ Keys turn the hook
//! off entirely (a kill switch, kept across restarts; `--no-hook` starts without it), and it steps
//! aside by itself while a game's anti-cheat runs, so no key of that game passes through FoolMoon.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU16, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use serde_json::json;
use std::sync::OnceLock;
use tauri::AppHandle;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, GetKeyboardLayout, MapVirtualKeyExW, SendInput, ToUnicodeEx, INPUT, INPUT_0, INPUT_KEYBOARD,
    KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, MAPVK_VK_TO_VSC_EX, VIRTUAL_KEY, VK_BACK, VK_CAPITAL, VK_ESCAPE,
    VK_CONTROL, VK_LCONTROL, VK_LSHIFT, VK_LWIN, VK_MENU, VK_RMENU, VK_RSHIFT, VK_RWIN, VK_SHIFT, VK_SPACE,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage, KBDLLHOOKSTRUCT, LLKHF_EXTENDED,
    LLKHF_INJECTED, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

pub static ENABLED: AtomicBool = AtomicBool::new(true);
/// Win is physically down and Windows has not been told yet.
static HELD: AtomicBool = AtomicBool::new(false);
/// Win is down and Windows has been told (a combination is in progress).
static PASSED: AtomicBool = AtomicBool::new(false);
static WIN_VK: AtomicU16 = AtomicU16::new(0);
/// The Win key is physically down (from the hook's own view of real key events).
static WIN_PHYS: AtomicBool = AtomicBool::new(false);
/// Event time of the last Win key-down, auto-repeats included. A held key repeats every few
/// hundred ms, so a long silence means its key-up went somewhere else (the lock screen, a UAC
/// prompt) and Win is not really down any more.
static WIN_AT: AtomicU32 = AtomicU32::new(0);
static WIN_DOWN_AT: AtomicU32 = AtomicU32::new(0);
static WIN_MOUSE: AtomicBool = AtomicBool::new(false);
static FULLSCREEN_FRONT: AtomicBool = AtomicBool::new(false);
static LAST_SYS_WIN: AtomicU32 = AtomicU32::new(0); // 0 = unset, 1 = false, 2 = true
const WIN_STALE_MS: u32 = 2000;
const WIN_TAP_MAX_MS: u32 = 650;
/// Win kept down alone this long opens Start, while it is still down; let go before it, it opens the launcher.
const WIN_HOLD_MS: u32 = 420;
/// The press of Win that is being waited for: a later one, or its release, ends the wait.
static WIN_PRESS: AtomicU32 = AtomicU32::new(0);

/// Whether the press `mine` has become a hold: Win is still down and still kept from Windows (`held`), nothing was pressed with it
/// (`used`), no mouse button went down (Win and a drag moves windows) and no game is in front.
fn is_hold(mine: u32, now: u32, held: bool, used: bool, mouse: bool, fullscreen: bool) -> bool {
    mine == now && held && !used && !mouse && !fullscreen
}

/// Win went down: a moment later, if it is still down on its own, Start opens. Its release then does nothing more.
#[cfg_attr(test, allow(dead_code))]
fn arm_hold() {
    let mine = WIN_PRESS.fetch_add(1, Ordering::AcqRel).wrapping_add(1);
    if !taught("down") && !crate::combos::hold_on() {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(WIN_HOLD_MS as u64));
        let mouse = WIN_MOUSE.load(Ordering::Relaxed) || mouse_buttons_down();
        if is_hold(mine, WIN_PRESS.load(Ordering::Acquire), HELD.load(Ordering::Relaxed), WIN_USED.load(Ordering::Relaxed), mouse, FULLSCREEN_FRONT.load(Ordering::Relaxed))
            && !WIN_USED.swap(true, Ordering::AcqRel)
            && !taught("hold")
        {
            crate::winshell::open_start();
        }
    });
}

/// The first-run setup teaches this key: while it is in front, a press goes to its page instead of opening anything.
static LESSON: AtomicBool = AtomicBool::new(false);

pub fn lesson(on: bool) {
    LESSON.store(on, Ordering::Release);
}

/// Tells the setup what was done with Win ("down", "tap", "hold"). False when it is not listening: then the key does its work.
fn taught(what: &'static str) -> bool {
    use tauri::{Emitter, Manager};
    if !LESSON.load(Ordering::Acquire) {
        return false;
    }
    let Some(app) = APP.get().filter(|a| a.get_webview_window("onboarding").is_some()) else {
        LESSON.store(false, Ordering::Release);
        return false;
    };
    let app = app.clone();
    // (the hook that calls this has no time to wait for a page)
    std::thread::spawn(move || drop(app.emit_to("onboarding", "win-lesson", what)));
    true
}

fn mouse_buttons_down() -> bool {
    unsafe {
        (GetAsyncKeyState(0x01) as u16 & 0x8000 != 0)
            || (GetAsyncKeyState(0x02) as u16 & 0x8000 != 0)
            || (GetAsyncKeyState(0x04) as u16 & 0x8000 != 0)
    }
}

/// Returns true only when a Windows key release was a clean, brief standalone tap
/// (not a Win+key chord, not a Win+mouse drag, not a long hold, and not inside a fullscreen game).
pub(crate) fn is_pure_win_tap(held_ms: u32, mouse_used: bool, fullscreen: bool, allow_in_games: bool) -> bool {
    held_ms <= WIN_TAP_MAX_MS && !mouse_used && (!fullscreen || allow_in_games)
}
/// Debug builds treat synthetic key events carrying this mark as typed, so the hook can be
/// exercised from a script.
#[cfg(any(debug_assertions, test))]
pub(crate) const TEST_MARK: usize = 0x464D_4B59;
/// Dictation key (virtual key, 0 = off), set from the settings.
pub static DICT_VK: AtomicU16 = AtomicU16::new(0xA5);
/// Voice command key: held like the dictation key, but the words go to MoonAgent (0 = off).
pub static AGENT_VK: AtomicU16 = AtomicU16::new(0);
/// Which of the two keys started the recording that is running.
static DOWN_VK: AtomicU16 = AtomicU16::new(0);
/// The dictation key is down and recording.
static DICT_HELD: AtomicBool = AtomicBool::new(false);
/// Another key came while it was down: it was handed back to Windows as a normal key.
static DICT_REPLAYED: AtomicBool = AtomicBool::new(false);
/// Shift was down at some point while it was held: send the text to MoonAgent.
static DICT_AGENT: AtomicBool = AtomicBool::new(false);
/// The talk key came up while the hook was away and its take has ended: the key-up is still held
/// back, as Windows never saw the key go down.
static STOPPED_EARLY: AtomicBool = AtomicBool::new(false);
static APP: OnceLock<AppHandle> = OnceLock::new();

/// The launcher is open (set where it is shown and hidden), so Alt+Space can tell an open from a close.
pub static LAUNCHER_UP: AtomicBool = AtomicBool::new(false);
/// Space is physically down (from the hook's own view of real key events).
static SPACE_PHYS: AtomicBool = AtomicBool::new(false);
/// The press of Space that opened the launcher, while it is down: its number, 0 = none.
static TALK_ARMED: AtomicU32 = AtomicU32::new(0);
static TALK_SEQ: AtomicU32 = AtomicU32::new(0);
/// Dictation into the launcher is running for that press.
static TALK_ON: AtomicBool = AtomicBool::new(false);
/// How long Space has to stay down before it counts as talking rather than a quick Alt+Space.
const TALK_AFTER_MS: u64 = 350;
/// The press that is talking now (its TALK_ARMED number), for the watch on Space.
static TALK_RUN: AtomicU32 = AtomicU32::new(0);

/// Whether Space is down, as Windows itself has it. The hook's own view (SPACE_PHYS) misses a
/// key-up that came while Windows had dropped the hook; Space then counted as held from then on,
/// a quick Alt+Space started listening, and it listened until Esc, which threw the words away.
#[cfg(not(test))]
fn space_down() -> bool {
    unsafe { GetAsyncKeyState(VK_SPACE.0 as i32) as u16 & 0x8000 != 0 }
}
#[cfg(test)]
static TEST_SPACE: AtomicBool = AtomicBool::new(false);
#[cfg(test)]
fn space_down() -> bool {
    TEST_SPACE.load(Ordering::Acquire)
}

/// Space came up (seen by the hook or by the watch): a take that talks into the
/// launcher ends, and what was said goes into its search box.
fn release_talk() {
    SPACE_PHYS.store(false, Ordering::Release);
    TALK_ARMED.store(0, Ordering::Release);
    if TALK_ON.swap(false, Ordering::AcqRel) {
        crate::dictation::send(crate::dictation::Ev::Stop { agent: false });
    }
}

/// Alt+Space just opened the launcher: if Space is still down a moment later, listen until it
/// comes up. Called on the hook thread when the hotkey arrives.
fn arm_talk() {
    // Windows' own view, as the hook never sees keys typed into a program run as administrator
    let down = space_down();
    SPACE_PHYS.store(down, Ordering::Release);
    if !down {
        return; // already let go: a quick press
    }
    let seq = TALK_SEQ.fetch_add(1, Ordering::AcqRel).wrapping_add(1).max(1);
    TALK_ARMED.store(seq, Ordering::Release);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(TALK_AFTER_MS));
        let held = || TALK_ARMED.load(Ordering::Acquire) == seq && space_down();
        if !held() || DICT_HELD.load(Ordering::Relaxed) || TALK_ON.swap(true, Ordering::AcqRel) {
            return;
        }
        TALK_RUN.store(seq, Ordering::Release);
        crate::dictation::send(crate::dictation::Ev::Start { agent: false });
        // Space came up between the look and the start: the hook did not know to stop it
        if !held() && TALK_ON.swap(false, Ordering::AcqRel) {
            crate::dictation::send(crate::dictation::Ev::Cancel);
            return;
        }
        // Space is watched from here as well, so a key-up the hook never saw still ends the take
        let mut up = 0;
        while TALK_ON.load(Ordering::Acquire) && TALK_RUN.load(Ordering::Acquire) == seq {
            std::thread::sleep(std::time::Duration::from_millis(30));
            up = if space_down() { 0 } else { up + 1 };
            if up >= 2 {
                release_talk();
            }
        }
    });
}

/// Space while it opens the launcher or talks into it. Returns Some(result) when it handled the key.
fn talk_key(vk: u16, down: bool, up: bool) -> Option<LRESULT> {
    if vk == VK_SPACE.0 {
        if down {
            let again = SPACE_PHYS.swap(true, Ordering::AcqRel);
            if again && TALK_ARMED.load(Ordering::Acquire) != 0 {
                return Some(LRESULT(1)); // its auto-repeat would type spaces into the search box
            }
        } else if up {
            release_talk();
        }
        return None;
    }
    // Esc or any other key while it talks: never mind
    if down && TALK_ON.load(Ordering::Acquire) && !matches!(vk, 0x10..=0x12 | 0xA0..=0xA5) {
        TALK_ARMED.store(0, Ordering::Release);
        if TALK_ON.swap(false, Ordering::AcqRel) {
            crate::dictation::send(crate::dictation::Ev::Cancel);
        }
    }
    None
}

/// A key press as the hook saw it, with modifier state captured at that moment. The hook only
/// records this and returns; turning it into a character happens on another thread. Windows
/// silently removes a low-level hook that is slow to answer, which is what made the Win key
/// stop responding now and then.
struct KeyEv {
    vk: u16,
    scan: u32,
    shift: bool,
    caps: bool,
    altgr: bool,
    chord: bool,
    /// Typed while the launcher was opening: goes to its search box, not to the snippets.
    held: bool,
}
static KEYS: OnceLock<std::sync::mpsc::Sender<KeyEv>> = OnceLock::new();

/// The launcher takes a moment to appear and get focus after its key. Letters typed in that
/// moment would land in the app behind it (and a first letter pressed while Alt is still down
/// from Alt+Space reads as Alt+letter), so until the launcher says it is ready they are held back
/// here and handed to its search box. Tick count until which this lasts, 0 when not opening.
static OPENING_UNTIL: AtomicU32 = AtomicU32::new(0);
/// (longer than a page that has to be made anew may take, `PATIENCE` in nap.rs)
const OPENING_MS: u32 = 2800;
static TYPED: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// Keys whose key-down was held back; their key-up is held back too.
static SWALLOWED: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
/// The launcher took what was held; keys still caught (Alt is down) go straight to it.
static READY: AtomicBool = AtomicBool::new(false);
/// A letter was held back while Alt was down, so Windows saw Alt pressed on its own.
static ALT_SWALLOWED: AtomicBool = AtomicBool::new(false);
/// The window the last key typed for the snippets went to: one typed into another breaks a keyword.
static SNIP_WINDOW: AtomicIsize = AtomicIsize::new(0);
const ALT_KEYS: [u16; 3] = [0x12, 0xA4, 0xA5];

/// The launcher may be about to show: start holding typed keys for it. Called on the hook
/// thread the moment its key comes in, before the main thread gets to it, and again when it shows.
pub fn begin_opening() {
    let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount() };
    if !opening(now) {
        if let Ok(mut t) = TYPED.lock() {
            t.clear();
        }
        READY.store(false, Ordering::Release);
    }
    OPENING_UNTIL.store(now.wrapping_add(OPENING_MS).max(1), Ordering::Release);
}

/// The key closed the launcher instead: nothing is waiting for the keys.
pub fn cancel_opening() {
    OPENING_UNTIL.store(0, Ordering::Release);
    READY.store(false, Ordering::Release);
}

/// The launcher's search box has focus: what was typed on the way, and keys flow normally again
/// (once Alt from Alt+Space is let go; letters pressed before that still count as typed).
pub fn take_typed() -> String {
    READY.store(true, Ordering::Release);
    if unsafe { GetAsyncKeyState(VK_MENU.0 as i32) } as u16 & 0x8000 == 0 {
        OPENING_UNTIL.store(0, Ordering::Release);
    }
    // the conversion thread may still be on the last key
    std::thread::sleep(std::time::Duration::from_millis(12));
    TYPED.lock().map(|mut t| std::mem::take(&mut *t)).unwrap_or_default()
}

fn opening(now: u32) -> bool {
    let until = OPENING_UNTIL.load(Ordering::Acquire);
    until != 0 && (until.wrapping_sub(now) as i32) > 0
}

/// Holds a key back while the launcher opens. Modifiers and keys that act rather than type
/// (Esc, Enter, Tab, arrows, F-keys) and Ctrl shortcuts go through untouched.
unsafe fn hold_for_launcher(vk: u16, down: bool, up: bool, kb: &KBDLLHOOKSTRUCT) -> bool {
    let pressed = |k: VIRTUAL_KEY| (GetAsyncKeyState(k.0 as i32) as u16 & 0x8000) != 0;
    if up {
        if ALT_KEYS.contains(&vk) {
            if READY.load(Ordering::Acquire) {
                OPENING_UNTIL.store(0, Ordering::Release);
            }
            if ALT_SWALLOWED.swap(false, Ordering::Relaxed) {
                // Alt going up with nothing in between (the letters stayed here) would put the
                // launcher in menu mode, which eats the next key. A press of an unassigned key
                // first makes it a combination as far as Windows can tell.
                let ext = if kb.flags.0 & LLKHF_EXTENDED.0 != 0 { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
                send(&[key(MASK, 0, KEYBD_EVENT_FLAGS(0)), key(MASK, 0, KEYEVENTF_KEYUP), key(vk, kb.scanCode as u16, KEYEVENTF_KEYUP | ext)]);
                return true;
            }
            return false;
        }
        return SWALLOWED[vk as usize & 0xFF].swap(false, Ordering::Relaxed);
    }
    if !down || !opening(kb.time) {
        return false;
    }
    let acts = matches!(vk, 0x09 | 0x0D | 0x1B | 0x21..=0x28 | 0x2D | 0x2E | 0x5B | 0x5C | 0x5D | 0x70..=0x87)
        || matches!(vk, 0x10 | 0x11 | 0x12 | 0x14 | 0xA0..=0xA5);
    let altgr = pressed(VK_RMENU);
    if acts || (pressed(VK_CONTROL) && !altgr) {
        return false;
    }
    SWALLOWED[vk as usize & 0xFF].store(true, Ordering::Relaxed);
    if pressed(VK_MENU) && !altgr {
        ALT_SWALLOWED.store(true, Ordering::Relaxed);
    }
    if let Some(tx) = KEYS.get() {
        let _ = tx.send(KeyEv { vk, scan: kb.scanCode, shift: pressed(VK_SHIFT), caps: GetKeyState(VK_CAPITAL.0 as i32) & 1 != 0, altgr, chord: false, held: true });
    }
    true
}

/// On the keys of the PC beside this one, as MoonFiles brings them here (`TYPED_BESIDE` in its `remote_input.rs`).
const TYPED_BESIDE: usize = 0x464D_4B42;
/// On every key FoolMoon sends itself, to tell its own mask key (0xE8) from another program's.
pub(crate) const OURS: usize = 0x464D_4F4E;
/// A key nothing uses. Pressed while Win or Alt is down, letting that go is no lone tap any more:
/// it opens neither Start nor a menu.
const MASK: u16 = 0xE8;

fn key(vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: OURS } } }
}

fn send(v: &[INPUT]) {
    unsafe { SendInput(v, std::mem::size_of::<INPUT>() as i32) };
}

/// A tap of Win that Windows sees: Windows' own Start (or MoonFiles', where that has the key).
#[cfg_attr(test, allow(dead_code))]
pub fn tap_win() {
    send(&[key(VK_LWIN.0, 0, KEYEVENTF_EXTENDEDKEY), key(VK_LWIN.0, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP)]);
}

/// Presses a shortcut the way a person would (modifiers, key, then let go), for Settings to check
/// that Windows really delivers it. A key nothing uses goes in before Alt or Win is let go, so a
/// lone tap of them cannot open a menu or Start.
pub fn press_combo(mods: u32, vk: u16) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN};
    let mut held: Vec<(u16, KEYBD_EVENT_FLAGS)> = Vec::new();
    let none = KEYBD_EVENT_FLAGS(0);
    if mods & MOD_CONTROL.0 != 0 {
        held.push((VK_LCONTROL.0, none));
    }
    if mods & MOD_ALT.0 != 0 {
        held.push((0xA4, none));
    }
    if mods & MOD_SHIFT.0 != 0 {
        held.push((VK_LSHIFT.0, none));
    }
    if mods & MOD_WIN.0 != 0 {
        held.push((VK_LWIN.0, KEYEVENTF_EXTENDEDKEY));
    }
    // arrows, Insert, Delete, Home, End, Page Up and Page Down sit on the extended keypad
    let ext = if matches!(vk, 0x21..=0x28 | 0x2D | 0x2E) { KEYEVENTF_EXTENDEDKEY } else { none };
    let mut seq: Vec<INPUT> = held.iter().map(|&(k, f)| key(k, 0, f)).collect();
    seq.push(key(vk, 0, ext));
    seq.push(key(vk, 0, ext | KEYEVENTF_KEYUP));
    if mods & (MOD_ALT.0 | MOD_WIN.0) != 0 {
        seq.push(key(MASK, 0, none));
        seq.push(key(MASK, 0, KEYEVENTF_KEYUP));
    }
    seq.extend(held.iter().rev().map(|&(k, f)| key(k, 0, f | KEYEVENTF_KEYUP)));
    send(&seq);
}

/// A toggle has been queued on the main thread and has not run yet. Quick repeated presses while
/// the main thread is busy collapse into one, instead of opening and closing in a burst.
static TOGGLE_PENDING: AtomicBool = AtomicBool::new(false);

/// Since when the window has not come that was asked for (GetTickCount).
static TOGGLE_AT: AtomicU32 = AtomicU32::new(0);
const STUCK_MS: u32 = 1500;
/// The main thread has not answered for this long: FoolMoon hangs.
fn is_stuck(pending: bool, asked: u32, now: u32) -> bool {
    pending && now.wrapping_sub(asked) > STUCK_MS
}
fn stuck() -> bool {
    is_stuck(TOGGLE_PENDING.load(Ordering::Acquire), TOGGLE_AT.load(Ordering::Relaxed), now_tick())
}

pub(crate) fn toggle() {
    if taught("tap") {
        return;
    }
    if TOGGLE_PENDING.swap(true, Ordering::AcqRel) {
        // it hangs: the user still has a Start, Windows'
        if stuck() {
            #[cfg(not(test))]
            tap_win();
        }
        return;
    }
    TOGGLE_AT.store(now_tick(), Ordering::Relaxed);
    #[cfg(test)]
    TOGGLES.fetch_add(1, Ordering::AcqRel);
    begin_opening();
    if let Some(app) = APP.get() {
        let a = app.clone();
        if app
            .run_on_main_thread(move || {
                TOGGLE_PENDING.store(false, Ordering::Release);
                crate::toggle_launcher(&a);
            })
            .is_err()
        {
            TOGGLE_PENDING.store(false, Ordering::Release);
        }
    } else {
        TOGGLE_PENDING.store(false, Ordering::Release);
    }
}

#[cfg(test)]
static TOGGLES: AtomicU32 = AtomicU32::new(0);

/// How often a slow hook is looked for, to be written down.
const LOOK_TIMER: usize = 0xF00D;
const LOOK_MS: u32 = 5000;

/* ---------- health and the kill switch ---------- */

/// Times Windows dropped the hook (and it was put back), answers slower than SLOW_MS, the slowest.
static DROPS: AtomicU32 = AtomicU32::new(0);
static SLOW: AtomicU32 = AtomicU32::new(0);
static WORST_MS: AtomicU32 = AtomicU32::new(0);
const SLOW_MS: u32 = 120;
/// Why the hook is off now: the user's kill switch, or an anti-cheat that runs.
static PAUSE: AtomicU32 = AtomicU32::new(0);
pub const BY_USER: u32 = 1;
pub const BY_GAME: u32 = 2;
static GAME: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// Tells the hook thread to take the hook off or put it back.
const WM_HOOK_STATE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 8;
/// The kill switch's own shortcut: Ctrl+Alt+Shift+F12, registered on the hook thread.
const KILL_ID: i32 = 2;

fn now_tick() -> u32 {
    unsafe { windows::Win32::System::SystemInformation::GetTickCount() }
}

/// Turns one reason for keeping the hook off on or off; the hook thread follows at once.
pub fn set_pause(why: u32, on: bool) {
    let old = if on { PAUSE.fetch_or(why, Ordering::AcqRel) } else { PAUSE.fetch_and(!why, Ordering::AcqRel) };
    let new = if on { old | why } else { old & !why };
    if (old == 0) != (new == 0) {
        let tid = crate::settings::HOOK_THREAD.load(Ordering::Relaxed);
        if tid != 0 {
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(tid, WM_HOOK_STATE, WPARAM(0), LPARAM(0));
            }
        }
        crate::moon::emit("keyboard-health", health());
    }
}

/// The kill switch, flipped from its shortcut, the tray or Settings. Kept in the settings, so a
/// hook that misbehaves stays off after a restart too.
pub fn kill_switch(off: bool) {
    let mut s = crate::settings::stored();
    if s.hook_off != off {
        s.hook_off = off;
        crate::settings::set(s);
    }
    set_pause(BY_USER, off);
    crate::logs::write("keyboard", if off { "hook turned off by the user" } else { "hook turned back on by the user" });
    crate::tray::show_hook(!off);
}

/// How the hook is doing, for Settings ▸ Keys.
pub fn health() -> serde_json::Value {
    let p = PAUSE.load(Ordering::Relaxed);
    json!({
        "on": p == 0,
        "user_off": p & BY_USER != 0,
        "game": if p & BY_GAME != 0 { GAME.lock().map(|g| g.clone()).unwrap_or_default() } else { String::new() },
        "drops": DROPS.load(Ordering::Relaxed),
        "slow": SLOW.load(Ordering::Relaxed),
        "worst_ms": WORST_MS.load(Ordering::Relaxed),
    })
}

/// Lets go of everything held back, for when the hook goes away (dropped, or switched off) in the
/// middle of a press: no Win or talk key may stay half pressed.
/// A take that is talking goes on until its key really comes up, which the hook or the watch on
/// Space (arm_talk) still sees: forgetting it here left it listening until Esc.
unsafe fn forget_held() {
    crate::keymap::forget();
    HELD.store(false, Ordering::Relaxed);
    PASSED.store(false, Ordering::Relaxed);
    WIN_PHYS.store(false, Ordering::Relaxed);
    SPACE_PHYS.store(space_down(), Ordering::Relaxed);
    // a talk key already let go meanwhile ends its take now
    let dk = DOWN_VK.load(Ordering::Relaxed);
    if DICT_HELD.load(Ordering::Relaxed) && GetAsyncKeyState(dk as i32) as u16 & 0x8000 == 0 {
        talk_key_up(dk);
    }
    release_win();
}

/// The talk key is up although the hook was not there to see it: its take ends and what was said is
/// written, instead of the take listening on until Esc.
fn talk_key_up(vk: u16) {
    if vk != 0 && vk == DOWN_VK.load(Ordering::Relaxed) && !DICT_REPLAYED.load(Ordering::Relaxed) && DICT_HELD.swap(false, Ordering::AcqRel) {
        STOPPED_EARLY.store(true, Ordering::Relaxed);
        let shift = unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000 != 0 };
        crate::dictation::send(crate::dictation::Ev::Stop { agent: DICT_AGENT.load(Ordering::Relaxed) || shift });
    }
}

fn shared_keys() {
    crate::combos::refresh();
    crate::family::refresh_task_key();
    if let Some(ov) = crate::theme_sync::read_win_key_override() {
        let code = if ov { 2 } else { 1 };
        if LAST_SYS_WIN.swap(code, Ordering::Relaxed) != code {
            ENABLED.store(ov, Ordering::Relaxed);
            tell_owner(ov && PAUSE.load(Ordering::Relaxed) == 0);
        }
    }
}

/// While an anti-cheat runs the hook steps aside (unless Settings keep it), so nothing of the
/// game's input passes through FoolMoon and no replayed key can look like a cheat.
fn watch_games() {
    crate::theme_sync::register_app();
    // what the other apps' settings say about keys: read now and when the file changes
    shared_keys();
    match foolmoon_core::shared::watch(&["system.json", "apps.json"], |_| shared_keys()) {
        Ok(w) => std::mem::forget(w), // for as long as FoolMoon runs
        Err(e) => crate::logs::write("foolmoon", &format!("the shared settings are not watched: {e}")),
    }
    let _ = std::thread::Builder::new().name("foolmoon-ac-watch".into()).spawn(|| {
      let (mut front, mut since, mut looked) = (0isize, std::time::Instant::now(), None::<std::time::Instant>);
      let mut ac: Option<String> = None;
      loop {
        let s = crate::settings::stored();
        // every program there is gone through: often after another window came to the front (a game starts), now and then otherwise
        let f = crate::fg::front_now().0 as isize;
        if f != front {
            (front, since) = (f, std::time::Instant::now());
        }
        let gap = std::time::Duration::from_secs(if since.elapsed().as_secs() < 40 { 4 } else { 20 });
        if s.hook_in_games {
            (ac, looked) = (None, None);
        } else if looked.is_none_or(|t| t.elapsed() >= gap) {
            (ac, looked) = (crate::computer::anti_cheat(), Some(std::time::Instant::now()));
        }
        FULLSCREEN_FRONT.store(if s.hook_in_games { false } else { crate::notch::fullscreen_in_front() }, Ordering::Relaxed);
        let was = PAUSE.load(Ordering::Relaxed) & BY_GAME != 0;
        if let Some(name) = &ac {
            *GAME.lock().unwrap_or_else(|e| e.into_inner()) = name.clone();
        }
        if ac.is_some() != was {
            crate::logs::write("keyboard", &match &ac {
                Some(n) => format!("anti-cheat {n} runs: the hook steps aside"),
                None => "the anti-cheat is gone: the hook is back".into(),
            });
            set_pause(BY_GAME, ac.is_some());
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
      }
    });
}

/* ---------- the second hook ---------- */

/// The key events the first hook was called for, the newest over the oldest. (More than one: keys
/// it sends itself come by while it is still busy with the one that made it send them.)
static SEEN: [AtomicU64; 32] = [const { AtomicU64::new(0) }; 32];
static SEEN_AT: AtomicUsize = AtomicUsize::new(0);
/// The event the second hook handled in the first one's place. Windows may still hand it to the
/// first when its thread comes to, and one press must not count twice.
static STOOD_IN: AtomicU64 = AtomicU64::new(0);
/// The first hook is known to be gone and is being put back.
static LOST: AtomicBool = AtomicBool::new(false);
/// Events the second hook was called for, and how many in a row the first passed on without the
/// second hearing of them: it was dropped as well.
static HEARD: AtomicU32 = AtomicU32::new(0);
static UNHEARD: AtomicU32 = AtomicU32::new(0);
const UNHEARD_MAX: u32 = 24;
static SECOND_UP: AtomicBool = AtomicBool::new(false);
/// To the hook thread: the first hook, or the second, is gone.
const WM_LOST: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 9;
/// To the second hook's thread: on (1) or off (0).
const WM_SECOND: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 10;

fn event_id(kb: &KBDLLHOOKSTRUCT, msg: u32) -> u64 {
    (kb.time as u64) << 32 | (kb.vkCode as u64 & 0xFF) << 24 | (kb.flags.0 as u64 & 0xFF) << 16 | (msg as u64 & 0xFFFF)
}

fn note_seen(id: u64) {
    SEEN[SEEN_AT.fetch_add(1, Ordering::AcqRel) % SEEN.len()].store(id, Ordering::Release);
}

fn was_seen(id: u64) -> bool {
    SEEN.iter().any(|s| s.load(Ordering::Acquire) == id)
}

fn tell_hook_thread(msg: u32) {
    let tid = crate::settings::HOOK_THREAD.load(Ordering::Relaxed);
    if tid != 0 {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(tid, msg, WPARAM(0), LPARAM(0));
        }
    }
}

/// Behind the first hook: what that one holds back never comes here, what it passes on is let by,
/// and what it was not called for is handled as it would have been.
unsafe extern "system" fn second(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        HEARD.fetch_add(1, Ordering::AcqRel);
        let id = event_id(&*(lparam.0 as *const KBDLLHOOKSTRUCT), wparam.0 as u32);
        if !was_seen(id) {
            STOOD_IN.store(id, Ordering::Release);
            if !LOST.swap(true, Ordering::AcqRel) {
                tell_hook_thread(WM_LOST);
            }
            return hook_inner(code, wparam, lparam);
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// The second hook's thread. It does nothing else, so it always answers in time.
struct Second {
    tid: u32,
    done: std::sync::mpsc::Receiver<bool>,
}

impl Second {
    fn start() -> Option<Second> {
        use windows::Win32::System::Threading::{GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
        use windows::Win32::UI::WindowsAndMessaging::{PeekMessageW, UnhookWindowsHookEx, PM_NOREMOVE};
        let (id_tx, id_rx) = std::sync::mpsc::channel();
        let (tx, done) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name("foolmoon-winkey-2".into())
            .spawn(move || unsafe {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
                let mut msg = MSG::default();
                // (makes the thread's message queue before anyone posts to it)
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                let _ = id_tx.send(GetCurrentThreadId());
                let mut h = None;
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    if msg.message == WM_SECOND {
                        if let Some(old) = h.take() {
                            let _ = UnhookWindowsHookEx(old);
                        }
                        if msg.wParam.0 == 1 {
                            h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(second), GetModuleHandleW(None).ok().map(|m| m.into()), 0).ok();
                        }
                        let _ = tx.send(h.is_some());
                    }
                }
            })
            .ok()?;
        Some(Second { tid: id_rx.recv_timeout(std::time::Duration::from_secs(2)).ok()?, done })
    }

    /// Puts it up (again) or takes it down. It has to be up before the first hook is set: Windows
    /// asks the newest one first.
    fn set(&self, on: bool) -> bool {
        while self.done.try_recv().is_ok() {}
        unsafe { windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(self.tid, WM_SECOND, WPARAM(on as usize), LPARAM(0)) }.is_ok()
            && self.done.recv_timeout(std::time::Duration::from_millis(500)).unwrap_or(false)
    }
}

/// Both hooks, the second one first. A hook that is up already is replaced, never missing in between.
unsafe fn put_hooks(second: &Option<Second>, h: &mut Option<windows::Win32::UI::WindowsAndMessaging::HHOOK>) {
    use windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx;
    no_raw_keys();
    if let Some(s) = second {
        let up = s.set(true);
        SECOND_UP.store(up, Ordering::Relaxed);
        if !up {
            crate::logs::write("keyboard", "the second hook could not be set");
        }
    }
    if let Some(new) = set_hook() {
        if let Some(old) = h.replace(new) {
            let _ = UnhookWindowsHookEx(old);
        }
    }
    UNHEARD.store(0, Ordering::Relaxed);
    LOST.store(false, Ordering::Release);
}

/// What the hook thread is told about its hooks: to take them off or put them back (the kill switch, a
/// game's anti-cheat), or that Windows has dropped one.
unsafe fn mind_hooks(msg: u32, second: &Option<Second>, h: &mut Option<windows::Win32::UI::WindowsAndMessaging::HHOOK>) -> bool {
    if msg == WM_HOOK_STATE {
        if PAUSE.load(Ordering::Relaxed) != 0 {
            if let Some(old) = h.take() {
                let _ = windows::Win32::UI::WindowsAndMessaging::UnhookWindowsHookEx(old);
            }
            if let Some(s) = second {
                s.set(false);
            }
            // nothing may stay held back while the hook is away
            forget_held();
        } else if h.is_none() {
            put_hooks(second, h);
        }
        tell_owner(owner_now(h.is_some()));
        return true;
    }
    if msg != WM_LOST {
        return false;
    }
    if h.is_none() || PAUSE.load(Ordering::Relaxed) != 0 {
        LOST.store(false, Ordering::Release);
        return true;
    }
    if LOST.load(Ordering::Acquire) {
        // nothing the first one held is lost: the second goes on with it
        let n = DROPS.fetch_add(1, Ordering::Relaxed) + 1;
        crate::logs::write("keyboard", &format!("Windows dropped the hook; the second one stood in and it is back, {n} so far"));
    } else {
        crate::logs::write("keyboard", "the second hook no longer heard anything: put back");
    }
    put_hooks(second, h);
    crate::moon::emit("keyboard-health", health());
    true
}

/// Takes back raw keyboard input, whoever in this process asked for it (the window library does by
/// itself): see the top of this file for what it does to the hooks.
unsafe fn no_raw_keys() -> bool {
    use windows::Win32::UI::Input::{GetRegisteredRawInputDevices, RegisterRawInputDevices, RAWINPUTDEVICE, RIDEV_REMOVE};
    let size = std::mem::size_of::<RAWINPUTDEVICE>() as u32;
    let mut n = 0u32;
    GetRegisteredRawInputDevices(None, &mut n, size);
    if n == 0 {
        return false;
    }
    let mut all = vec![RAWINPUTDEVICE::default(); n as usize];
    let got = GetRegisteredRawInputDevices(Some(all.as_mut_ptr()), &mut n, size);
    if got == u32::MAX || !all.iter().take(got as usize).any(|d| d.usUsagePage == 1 && d.usUsage == 6) {
        return false;
    }
    let off = [RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_REMOVE, hwndTarget: Default::default() }];
    RegisterRawInputDevices(&off, size).is_ok()
}

/// Tells the other FoolMoon apps whether a tap of the Windows key is the launcher's now (the shared `system.json`, flag
/// `launcherWinKey`): MoonFiles' dock then leaves the key alone, so one press never opens two things, or Windows' own Start.
pub fn tell_owner(on: bool) {
    static LAST: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
    let code = if on { 2 } else { 1 };
    if LAST.swap(code, Ordering::Relaxed) == code {
        return;
    }
    let _ = std::thread::Builder::new().name("foolmoon-winkey-owner".into()).spawn(move || {
        if let Err(e) = foolmoon_core::shared::set_flag("launcherWinKey", on) {
            crate::logs::write("keyboard", &format!("could not tell the other apps who owns the Win key: {e}"));
        }
    });
}

fn owner_now(hooked: bool) -> bool {
    hooked && ENABLED.load(Ordering::Relaxed) && PAUSE.load(Ordering::Relaxed) == 0
}

unsafe fn set_hook() -> Option<windows::Win32::UI::WindowsAndMessaging::HHOOK> {
    let module = GetModuleHandleW(None).ok();
    SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), module.map(|m| m.into()), 0).ok()
}

/// Lets go of Win wherever Windows still thinks it is held.
unsafe fn release_win() {
    for w in [VK_LWIN, VK_RWIN] {
        if GetAsyncKeyState(w.0 as i32) as u16 & 0x8000 != 0 {
            // (with nothing pressed in between, this would be the lone tap that opens Start)
            send(&[key(MASK, 0, KEYBD_EVENT_FLAGS(0)), key(MASK, 0, KEYEVENTF_KEYUP), key(w.0, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP)]);
        }
    }
}

fn is_extended(vk: u16) -> bool {
    matches!(vk, 0xA5 | 0xA3 | 0x2D)
}

/// Dictation part of the hook. Returns Some(result) when it handled the key.
unsafe fn dictation(vk: u16, down: bool, up: bool, kb: &KBDLLHOOKSTRUCT) -> Option<LRESULT> {
    let dict = DICT_VK.load(Ordering::Relaxed);
    let cmd = AGENT_VK.load(Ordering::Relaxed);
    if dict == 0 && cmd == 0 {
        return None;
    }
    let pressed = |k: VIRTUAL_KEY| (GetAsyncKeyState(k.0 as i32) as u16 & 0x8000) != 0;
    if vk != 0 && (vk == dict || vk == cmd) {
        let held = DICT_HELD.load(Ordering::Relaxed);
        if held && DOWN_VK.load(Ordering::Relaxed) != vk {
            return None; // the other talk key is already in use; this one stays an ordinary key
        }
        if down {
            if DICT_REPLAYED.load(Ordering::Relaxed) {
                return None; // auto-repeat after it became a normal key
            }
            if !DICT_HELD.swap(true, Ordering::Relaxed) {
                STOPPED_EARLY.store(false, Ordering::Relaxed);
                DOWN_VK.store(vk, Ordering::Relaxed);
                let agent = vk == cmd;
                DICT_AGENT.store(agent || pressed(VK_SHIFT), Ordering::Relaxed);
                crate::dictation::send(crate::dictation::Ev::Start { agent });
            }
            return Some(LRESULT(1));
        }
        if up {
            if DOWN_VK.load(Ordering::Relaxed) != vk {
                return None;
            }
            let held = DICT_HELD.swap(false, Ordering::Relaxed);
            if DICT_REPLAYED.swap(false, Ordering::Relaxed) {
                return None; // Windows saw the down, so it must see the up
            }
            if held {
                let agent = DICT_AGENT.load(Ordering::Relaxed) || pressed(VK_SHIFT);
                crate::dictation::send(crate::dictation::Ev::Stop { agent });
                return Some(LRESULT(1));
            }
            if STOPPED_EARLY.swap(false, Ordering::Relaxed) {
                return Some(LRESULT(1));
            }
        }
        return None;
    }
    if down && DICT_HELD.load(Ordering::Relaxed) && !DICT_REPLAYED.load(Ordering::Relaxed) {
        if vk == VK_SHIFT.0 || vk == VK_LSHIFT.0 || vk == VK_RSHIFT.0 {
            DICT_AGENT.store(true, Ordering::Relaxed);
            return None;
        }
        if vk == VK_CONTROL.0 || vk == VK_LCONTROL.0 {
            return None; // AltGr sends a fake Left Ctrl first
        }
        // A real combination (AltGr+Q, RightCtrl+C…): stop listening and replay the key.
        DICT_REPLAYED.store(true, Ordering::Relaxed);
        crate::dictation::send(crate::dictation::Ev::Cancel);
        let dk = DOWN_VK.load(Ordering::Relaxed);
        let ext = |v: u16| if is_extended(v) { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
        let own = if kb.flags.0 & LLKHF_EXTENDED.0 != 0 { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
        send(&[key(dk, 0, ext(dk)), key(vk, kb.scanCode as u16, own)]);
        return Some(LRESULT(1));
    }
    None
}

/// Keys whose press was one of FoolMoon's combinations or went to the capture: their repeats and
/// their release are held back too.
static MINE: [AtomicBool; 256] = [const { AtomicBool::new(false) }; 256];
/// Win was part of such a combination: letting it go is not a lone press of it.
static WIN_USED: AtomicBool = AtomicBool::new(false);

/// Windows' combinations that are FoolMoon's, and the keys of the capture while it is up.
unsafe fn combo(vk: u16, down: bool) -> bool {
    let mine = &MINE[vk as usize & 0xFF];
    if !down {
        return mine.swap(false, Ordering::Relaxed);
    }
    if mine.load(Ordering::Relaxed) {
        // the capture moves its pointer for as long as an arrow is held
        if matches!(vk, 0x25..=0x28) {
            crate::snap::key(vk, false);
        }
        return true;
    }
    let pressed = |k: VIRTUAL_KEY| (GetAsyncKeyState(k.0 as i32) as u16 & 0x8000) != 0;
    use crate::combos::{ALT, CTRL, SHIFT, WIN};
    let win = WIN_PHYS.load(Ordering::Relaxed);
    let mods = (u8::from(win) * WIN) | (u8::from(pressed(VK_SHIFT)) * SHIFT) | (u8::from(pressed(VK_CONTROL)) * CTRL) | (u8::from(pressed(VK_MENU)) * ALT);
    if let Some(cmd) = crate::combos::find(mods, vk) {
        mine.store(true, Ordering::Relaxed);
        if HELD.load(Ordering::Relaxed) {
            WIN_USED.store(true, Ordering::Relaxed);
        } else if win {
            // Windows knows Win is down (Shift came after it, or Win is Windows' own): a key nothing
            // uses goes in, so that Start does not open when Win comes up
            send(&[key(MASK, 0, KEYBD_EVENT_FLAGS(0)), key(MASK, 0, KEYEVENTF_KEYUP)]);
        }
        if let Some(app) = APP.get() {
            let a = app.clone();
            std::thread::spawn(move || crate::run_command(&a, cmd));
        }
        return true;
    }
    if crate::snap::key(vk, win) {
        mine.store(true, Ordering::Relaxed);
        return true;
    }
    false
}

static TASK_HELD: AtomicBool = AtomicBool::new(false);

/// Ctrl+Shift+Esc while it is MoonTask's: the press opens it, and its repeats and its release are
/// kept back too. With Alt or Win in it, or only one of the two, it is another combination.
unsafe fn task_key(down: bool) -> bool {
    if !down {
        return TASK_HELD.swap(false, Ordering::Relaxed);
    }
    if TASK_HELD.load(Ordering::Relaxed) {
        return true;
    }
    let pressed = |k: VIRTUAL_KEY| (GetAsyncKeyState(k.0 as i32) as u16 & 0x8000) != 0;
    if !crate::family::has_task_key() || !pressed(VK_CONTROL) || !pressed(VK_SHIFT) || pressed(VK_MENU) || WIN_PHYS.load(Ordering::Relaxed) {
        return false;
    }
    TASK_HELD.store(true, Ordering::Relaxed);
    crate::family::task_key();
    true
}

static ESC_HELD: AtomicBool = AtomicBool::new(false);
/// Ctrl+Esc, Windows' other key for Start: ours while Windows' Start stays shut.
unsafe fn start_key(down: bool) -> bool {
    if !down {
        return ESC_HELD.swap(false, Ordering::Relaxed);
    }
    if ESC_HELD.load(Ordering::Relaxed) {
        return true;
    }
    let pressed = |k: VIRTUAL_KEY| (GetAsyncKeyState(k.0 as i32) as u16 & 0x8000) != 0;
    if !shuts() || !pressed(VK_CONTROL) || pressed(VK_SHIFT) || pressed(VK_MENU) || WIN_PHYS.load(Ordering::Relaxed) || FULLSCREEN_FRONT.load(Ordering::Relaxed) {
        return false;
    }
    ESC_HELD.store(true, Ordering::Relaxed);
    #[cfg(not(test))]
    std::thread::spawn(crate::winshell::open_start);
    true
}
/// Windows' Start is kept shut now: not while the hook is off, Win is left to Windows, or FoolMoon hangs.
fn shuts() -> bool {
    ENABLED.load(Ordering::Relaxed) && PAUSE.load(Ordering::Relaxed) == 0 && crate::combos::start_shut() && !stuck()
}
/// Windows' own Start menu or search, by its program.
fn is_start(exe: &str) -> bool {
    let name = exe.rsplit(['\\', '/']).next().unwrap_or_default();
    ["StartMenuExperienceHost.exe", "SearchHost.exe", "SearchApp.exe"].iter().any(|x| name.eq_ignore_ascii_case(x))
}
/// Windows' Start or search came to the front some other way: it is closed, and the launcher comes in its place.
fn start_came(front: windows::Win32::Foundation::HWND) {
    let starts = |h| crate::procs::exe_of_window(h).is_some_and(|e| is_start(&e));
    if !shuts() || !starts(front) {
        return;
    }
    static BUSY: AtomicBool = AtomicBool::new(false);
    if BUSY.swap(true, Ordering::AcqRel) {
        return;
    }
    std::thread::spawn(move || {
        let mut shut = false;
        for _ in 0..12 {
            // (Esc only ever goes to Start itself)
            if !starts(crate::fg::front_now()) {
                shut = true;
                break;
            }
            send(&[key(VK_ESCAPE.0, 0, KEYBD_EVENT_FLAGS(0)), key(VK_ESCAPE.0, 0, KEYEVENTF_KEYUP)]);
            std::thread::sleep(std::time::Duration::from_millis(60));
        }
        if shut && !LAUNCHER_UP.load(Ordering::Acquire) {
            toggle();
        }
        BUSY.store(false, Ordering::Release);
    });
}

/// The hook, timed: an answer that takes too long is how Windows comes to drop a hook.
unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let t0 = std::time::Instant::now();
    let heard = HEARD.load(Ordering::Acquire);
    if code >= 0 {
        let id = event_id(&*(lparam.0 as *const KBDLLHOOKSTRUCT), wparam.0 as u32);
        note_seen(id);
        if STOOD_IN.compare_exchange(id, 0, Ordering::AcqRel, Ordering::Acquire).is_ok() {
            return LRESULT(0); // too late: the second hook has dealt with it, and Windows no longer waits
        }
    }
    let r = hook_inner(code, wparam, lparam);
    if r.0 == 0 && code >= 0 {
        // passed on, so the second hook heard of it (unless another program between the two kept it)
        if HEARD.load(Ordering::Acquire) != heard {
            UNHEARD.store(0, Ordering::Relaxed);
        } else if SECOND_UP.load(Ordering::Relaxed) && UNHEARD.fetch_add(1, Ordering::Relaxed) + 1 == UNHEARD_MAX {
            tell_hook_thread(WM_LOST);
        }
    }
    let ms = t0.elapsed().as_millis() as u32;
    if ms >= SLOW_MS {
        SLOW.fetch_add(1, Ordering::Relaxed);
        WORST_MS.fetch_max(ms, Ordering::Relaxed);
    }
    r
}

unsafe fn hook_inner(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let mut injected = kb.flags.0 & LLKHF_INJECTED.0 != 0;
        #[cfg(any(debug_assertions, test))]
        if injected && kb.dwExtraInfo == TEST_MARK {
            injected = false;
        }
        // typed on the keyboard of the PC beside this one (MoonFiles, `remote_input.rs`): the user's own hand
        // (and what a key with another job became, keymap.rs: Esc from Caps Lock closes the capture as Esc does)
        let mapped = kb.dwExtraInfo == crate::keymap::MAPPED;
        if kb.dwExtraInfo == TYPED_BESIDE || mapped {
            injected = false;
        }
        let vk = kb.vkCode as u16;
        let msg = wparam.0 as u32;
        let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        if !injected && !mapped && (down || up) {
            let talks = vk == DICT_VK.load(Ordering::Relaxed) || vk == AGENT_VK.load(Ordering::Relaxed);
            if crate::keymap::key(vk, down, kb.time, talks) {
                return LRESULT(1);
            }
        }
        if !injected && vk == VK_ESCAPE.0 && (task_key(down) || start_key(down)) {
            return LRESULT(1);
        }
        if !injected {
            if let Some(r) = dictation(vk, down, up, kb) {
                return r;
            }
            if let Some(r) = talk_key(vk, down, up) {
                return r;
            }
        }
        let any_win = vk == VK_LWIN.0 || vk == VK_RWIN.0;
        // Another program took the key of a Win combination and says so with the mask key (MoonFiles'
        // Win+E, AutoHotkey): letting Win go now is no lone tap of it.
        if injected && down && vk == MASK && kb.dwExtraInfo != OURS && HELD.load(Ordering::Relaxed) {
            WIN_USED.store(true, Ordering::Relaxed);
        }
        // A new press of Win, as opposed to its auto-repeat.
        let mut fresh = false;
        if !injected && any_win {
            let was = WIN_PHYS.swap(down, Ordering::Relaxed);
            if down {
                let last = WIN_AT.swap(kb.time, Ordering::Relaxed);
                fresh = !was || kb.time.wrapping_sub(last) > WIN_STALE_MS;
            }
        }
        if !injected && !any_win && down && (HELD.load(Ordering::Relaxed) || WIN_PHYS.load(Ordering::Relaxed)) && kb.time.wrapping_sub(WIN_AT.load(Ordering::Relaxed)) > WIN_STALE_MS {
            // Win's key-up never reached us: this key must not turn into Win+key.
            HELD.store(false, Ordering::Relaxed);
            WIN_PHYS.store(false, Ordering::Relaxed);
        }
        // Safety net: if Windows still thinks Win is down although it is not physically held (a
        // lost key-up, a hook that Windows skipped once), every key would act as Win+key. Release
        // it before this key goes through.
        if !injected && !any_win && down && !WIN_PHYS.load(Ordering::Relaxed) && !HELD.load(Ordering::Relaxed) {
            release_win();
            PASSED.store(false, Ordering::Relaxed);
        }
        if !injected && !any_win && (down || up) && combo(vk, down) {
            return LRESULT(1);
        }
        let is_win = ENABLED.load(Ordering::Relaxed) && any_win;
        // (a letter from another program is typed as well: a remote desktop, PowerToys, a program that moves keys about)
        let typed = !injected || (kb.dwExtraInfo != OURS && matches!(vk, 0x20 | 0x30..=0x5A | 0x60..=0x6F | 0xBA..=0xE2));
        if typed && !any_win && !HELD.load(Ordering::Relaxed) && !PASSED.load(Ordering::Relaxed) && hold_for_launcher(vk, down, up, kb) {
            return LRESULT(1);
        }
        if !injected {
            if is_win && down {
                if PASSED.load(Ordering::Relaxed) {
                    if !fresh {
                        return CallNextHookEx(None, code, wparam, lparam); // auto-repeat during a combo
                    }
                    // The combo's key-up was lost; passing this press on would open Start.
                    PASSED.store(false, Ordering::Relaxed);
                    release_win();
                }
                if fresh {
                    WIN_USED.store(false, Ordering::Relaxed);
                    WIN_DOWN_AT.store(kb.time, Ordering::Relaxed);
                    WIN_MOUSE.store(mouse_buttons_down(), Ordering::Relaxed);
                    #[cfg(not(test))]
                    arm_hold();
                } else if mouse_buttons_down() {
                    WIN_MOUSE.store(true, Ordering::Relaxed);
                }
                HELD.store(true, Ordering::Relaxed);
                WIN_VK.store(vk, Ordering::Relaxed);
                return LRESULT(1); // hold it back (auto-repeat is swallowed too)
            }
            if is_win && up {
                WIN_PRESS.fetch_add(1, Ordering::AcqRel);
                if HELD.swap(false, Ordering::Relaxed) {
                    let held_ms = kb.time.wrapping_sub(WIN_DOWN_AT.load(Ordering::Relaxed));
                    let mouse_used = WIN_MOUSE.swap(false, Ordering::Relaxed) || mouse_buttons_down();
                    let fs = FULLSCREEN_FRONT.load(Ordering::Relaxed);
                    if !WIN_USED.swap(false, Ordering::Relaxed) && is_pure_win_tap(held_ms, mouse_used, fs, false) {
                        toggle(); // lone Win: Windows never saw it, so Start cannot open
                    }
                    return LRESULT(1);
                }
                PASSED.store(false, Ordering::Relaxed);
                return CallNextHookEx(None, code, wparam, lparam);
            }
            if down && ENABLED.load(Ordering::Relaxed) && HELD.swap(false, Ordering::Relaxed) {
                // A combination: tell Windows about Win first, then replay this key after it.
                // Win+L is handled by the secure desktop and ignores injected keys, so lock directly.
                if vk == b'L' as u16 {
                    let _ = windows::Win32::System::Shutdown::LockWorkStation();
                    return LRESULT(1);
                }
                PASSED.store(true, Ordering::Relaxed);
                let w = WIN_VK.load(Ordering::Relaxed);
                let ext = if kb.flags.0 & LLKHF_EXTENDED.0 != 0 { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
                send(&[key(w, 0, KEYEVENTF_EXTENDEDKEY), key(vk, kb.scanCode as u16, ext)]);
                return LRESULT(1);
            }
            if down && !PASSED.load(Ordering::Relaxed) {
                if let Some(tx) = KEYS.get() {
                    let pressed = |k: VIRTUAL_KEY| (GetAsyncKeyState(k.0 as i32) as u16 & 0x8000) != 0;
                    let altgr = pressed(VK_RMENU);
                    let _ = tx.send(KeyEv {
                        vk,
                        scan: kb.scanCode,
                        shift: pressed(VK_SHIFT),
                        caps: GetKeyState(VK_CAPITAL.0 as i32) & 1 != 0,
                        altgr,
                        chord: (pressed(VK_CONTROL) || pressed(VK_MENU)) && !altgr,
                        held: false,
                    });
                }
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

/// A letter caught after the launcher took the rest ("\u{8}" for Backspace).
fn to_launcher(text: &str) {
    use tauri::Emitter;
    if let Some(app) = APP.get() {
        let _ = app.emit_to("launcher", "launcher-type", text);
    }
}

/// Turns a key press into the character it types (layout-aware, Turkish included) for the
/// snippet watcher. Flag 0x4 keeps ToUnicodeEx from touching dead-key state.
unsafe fn feed_snippets(e: KeyEv) {
    let (vk, scan) = (e.vk, e.scan);
    // Shift, Ctrl, Alt, the Windows keys and the lock keys type nothing by themselves; pressing
    // Shift for a capital letter used to clear what had been typed of a snippet's keyword.
    if matches!(vk, 0x10..=0x12 | 0x14 | 0x5B | 0x5C | 0x90 | 0x91 | 0xA0..=0xA5) {
        return;
    }
    // Half a keyword typed in one window and the rest in another (clicked into, no Alt+Tab) is
    // not a keyword: expanding it would erase letters of the second window that belong there.
    let fg = GetForegroundWindow();
    if !e.held && SNIP_WINDOW.swap(fg.0 as isize, Ordering::Relaxed) != fg.0 as isize {
        crate::snippets::reset();
    }
    if vk == VK_BACK.0 {
        if e.held {
            if READY.load(Ordering::Acquire) {
                to_launcher("\u{8}");
            } else if let Ok(mut t) = TYPED.lock() {
                t.pop();
            }
        } else {
            crate::snippets::on_backspace();
        }
        return;
    }
    if e.chord {
        crate::snippets::reset();
        return;
    }
    let mut state = [0u8; 256];
    if e.shift {
        state[VK_SHIFT.0 as usize] = 0x80;
    }
    if e.caps {
        state[VK_CAPITAL.0 as usize] = 0x01;
    }
    if e.altgr {
        for k in [VK_CONTROL, VK_LCONTROL, VK_MENU, VK_RMENU] {
            state[k.0 as usize] = 0x80;
        }
    }
    let tid = GetWindowThreadProcessId(fg, None);
    let layout = GetKeyboardLayout(tid);
    let scan = if scan == 0 { MapVirtualKeyExW(vk as u32, MAPVK_VK_TO_VSC_EX, Some(layout)) } else { scan };
    let mut buf = [0u16; 4];
    let n = ToUnicodeEx(vk as u32, scan, &state, &mut buf, 0x4, Some(layout));
    match typed(n, &buf) {
        Some(c) if e.held => {
            if READY.load(Ordering::Acquire) {
                to_launcher(&c.to_string());
            } else if let Ok(mut t) = TYPED.lock() {
                t.push(c);
            }
        }
        Some(c) => crate::snippets::on_char(c),
        // Enter, Tab and Esc (which type a control character), arrows and the other keys that
        // type nothing, and dead keys break a keyword in progress. Enter and Tab used to be let
        // through, so a keyword was found across two lines and expanding it erased the line break.
        None if !e.held => crate::snippets::reset(),
        None => {}
    }
}

/// The one printable character ToUnicodeEx says a key typed, if it typed exactly one.
fn typed(n: i32, buf: &[u16]) -> Option<char> {
    if n != 1 {
        return None;
    }
    char::from_u32(*buf.first()? as u32).filter(|c| !c.is_control())
}

pub fn install(app: AppHandle) {
    let _ = APP.set(app);
    // the kill switch from last time, or --no-hook for this run only
    if crate::settings::stored().hook_off || std::env::args().any(|a| a == "--no-hook") {
        PAUSE.fetch_or(BY_USER, Ordering::Relaxed);
    }
    watch_games();
    let (tx, rx) = std::sync::mpsc::channel::<KeyEv>();
    let _ = KEYS.set(tx);
    let _ = std::thread::Builder::new()
        .name("foolmoon-snippets".into())
        .spawn(move || {
            for e in rx {
                unsafe { feed_snippets(e) };
            }
        });
    let _ = std::thread::Builder::new()
        .name("foolmoon-winkey".into())
        .spawn(|| unsafe {
            use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL};
            use windows::Win32::UI::WindowsAndMessaging::{PeekMessageW, SetTimer, PM_NOREMOVE, WM_TIMER};
            // The hook runs on this thread, so it must never wait behind the webviews.
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            // (the message queue first: what is posted to a thread without one is lost)
            let mut msg = MSG::default();
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            crate::settings::HOOK_THREAD.store(windows::Win32::System::Threading::GetCurrentThreadId(), Ordering::Relaxed);
            let second = Second::start();
            let mut h = None;
            if PAUSE.load(Ordering::Relaxed) == 0 {
                put_hooks(&second, &mut h);
            }
            tell_owner(owner_now(h.is_some()));
            if h.is_none() && PAUSE.load(Ordering::Relaxed) == 0 {
                crate::logs::write("keyboard", "the hook could not be set");
            }
            SetTimer(None, LOOK_TIMER, LOOK_MS, None);
            let mut slow_told = 0;
            // the kill switch's own shortcut works through RegisterHotKey, so it reaches FoolMoon
            // even when the hook is the problem
            use windows::Win32::UI::Input::KeyboardAndMouse::{MOD_CONTROL, MOD_SHIFT, VK_F12};
            let _ = RegisterHotKey(None, KILL_ID, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, VK_F12.0 as u32);
            // Alt+Space as a second way in (fails quietly if another launcher already owns it).
            use windows::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_ALT, MOD_NOREPEAT, VK_SPACE};
            let alt_space = RegisterHotKey(None, 1, MOD_ALT | MOD_NOREPEAT, VK_SPACE.0 as u32).is_ok();
            crate::settings::ALT_SPACE.store(alt_space, Ordering::Relaxed);
            if !alt_space {
                crate::logs::write("foolmoon", "winkey: Alt+Space is taken by another app");
            }
            // Command hotkeys from the settings live on this thread too.
            crate::settings::register_all();
            use windows::Win32::UI::Accessibility::SetWinEventHook;
            use windows::Win32::UI::WindowsAndMessaging::{EVENT_SYSTEM_FOREGROUND, WINEVENT_OUTOFCONTEXT};
            let _fronts = SetWinEventHook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, None, Some(front_changed), 0, 0, WINEVENT_OUTOFCONTEXT);
            crate::settings::front_changed(crate::fg::front_now());
            // A low-level hook needs a message loop on the thread that installed it.
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if mind_hooks(msg.message, &second, &mut h) {
                    continue;
                }
                if msg.message == WM_TIMER && msg.hwnd.is_invalid() {
                    let slow = SLOW.load(Ordering::Relaxed);
                    if slow != slow_told {
                        slow_told = slow;
                        crate::logs::write("keyboard", &format!("slow hook answers so far: {slow} (slowest {} ms)", WORST_MS.load(Ordering::Relaxed)));
                    }
                    if no_raw_keys() {
                        crate::logs::write("keyboard", "raw keyboard input was on in this program and is taken back: it keeps the hook from being called");
                    }
                    continue;
                }
                if msg.message == crate::settings::WM_REHOOK {
                    crate::settings::register_all();
                    continue;
                }
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_HOTKEY {
                    let id = msg.wParam.0 as i32;
                    if id == KILL_ID {
                        let off = PAUSE.load(Ordering::Relaxed) & BY_USER == 0;
                        std::thread::spawn(move || kill_switch(off));
                        continue;
                    }
                    if crate::settings::hotkey_hit(id) {
                        continue; // Settings is checking the shortcuts: count it, run nothing
                    }
                    if let Some(app) = APP.get() {
                        let a = app.clone();
                        if id == 1 {
                            if !LAUNCHER_UP.load(Ordering::Acquire) {
                                arm_talk();
                            }
                            begin_opening();
                            let _ = app.run_on_main_thread(move || crate::toggle_launcher(&a));
                        } else if let Some(cmd) = crate::settings::command_for(id) {
                            crate::run_command(&a, &cmd);
                        }
                    }
                    continue;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        });
}

/// Called between two messages of the hook's own thread.
unsafe extern "system" fn front_changed(_: windows::Win32::UI::Accessibility::HWINEVENTHOOK, _: u32, front: windows::Win32::Foundation::HWND, _: i32, _: i32, _: u32, _: u32) {
    crate::settings::front_changed(front);
    crate::routine::front(front);
    start_came(front);
    if let Some(a) = APP.get() {
        crate::errors::front(a, front);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_single_printable_character_counts_as_typed() {
        assert_eq!(typed(1, &['a' as u16, 0]), Some('a'));
        assert_eq!(typed(1, &['ş' as u16, 0]), Some('ş'));
        // Enter, Tab and Esc type control characters: they break a keyword, not extend it
        for c in ['\r', '\t', '\u{1b}', '\u{8}'] {
            assert_eq!(typed(1, &[c as u16, 0]), None, "{c:?}");
        }
        assert_eq!(typed(0, &[0, 0]), None); // an arrow
        assert_eq!(typed(-1, &['^' as u16, 0]), None); // a dead key
        assert_eq!(typed(2, &['^' as u16, 'x' as u16]), None);
    }
    use std::time::Duration;

    #[test]
    fn windows_start_is_known_and_given_back_by_one_that_hangs() {
        assert!(is_start(r"C:\Windows\SystemApps\Microsoft.Windows.StartMenuExperienceHost_cw5n1h2txyewy\StartMenuExperienceHost.exe") && is_start("searchhost.exe"));
        assert!(!is_start(r"C:\Program Files\Everything\Everything.exe") && !is_start(""));
        assert!(!is_stuck(false, 0, 9000) && !is_stuck(true, 8000, 9000) && is_stuck(true, 7000, 9000) && is_stuck(true, u32::MAX - 1000, 1000));
    }

    #[test]
    fn a_key_the_first_hook_was_not_called_for_is_told_from_one_it_was() {
        let ev = |vk: u32, time: u32| KBDLLHOOKSTRUCT { vkCode: vk, time, ..Default::default() };
        let (down, up) = (event_id(&ev(0x5B, 90_000), WM_KEYDOWN), event_id(&ev(0x5B, 90_000), WM_KEYUP));
        assert_ne!(down, up, "the press and the release of a quick tap can carry the same time");
        assert!(!was_seen(down));
        note_seen(down);
        assert!(was_seen(down));
        assert!(!was_seen(up));
        assert!(!was_seen(event_id(&ev(0x5B, 90_016), WM_KEYDOWN)), "its next repeat is another event");
        // keys it sends itself come by while it is still busy with this one
        for i in 0..6 {
            note_seen(event_id(&ev(0xE8, 90_001 + i), WM_KEYDOWN));
        }
        assert!(was_seen(down));
    }

    #[test]
    fn the_kill_switch_reasons_add_up() {
        let before = PAUSE.load(Ordering::Relaxed);
        set_pause(BY_GAME, true);
        set_pause(BY_USER, true);
        set_pause(BY_GAME, false);
        assert_eq!(PAUSE.load(Ordering::Relaxed) & (BY_USER | BY_GAME), BY_USER, "the user's switch holds after the game is gone");
        assert_eq!(health()["on"], false);
        set_pause(BY_USER, false);
        assert_eq!(PAUSE.load(Ordering::Relaxed) & (BY_USER | BY_GAME), 0);
        PAUSE.store(before, Ordering::Relaxed);
    }

    /// Space pressed or let go: Windows has it so, and the hook sees it unless `seen` is false
    /// (Windows had dropped the hook just then).
    fn space(down: bool, seen: bool) -> Option<LRESULT> {
        TEST_SPACE.store(down, Ordering::Release);
        if seen { talk_key(VK_SPACE.0, down, !down) } else { None }
    }

    /// One test for all of it: the talk state is the whole app's, and tests run side by side.
    #[test]
    fn space_held_after_alt_space_talks_until_it_comes_up() {
        let wait = || std::thread::sleep(Duration::from_millis(TALK_AFTER_MS + 150));
        // a quick Alt+Space: let go before it counts, nothing starts
        assert_eq!(space(true, true), None);
        arm_talk();
        std::thread::sleep(Duration::from_millis(80));
        assert_eq!(space(false, true), None);
        wait();
        assert!(!TALK_ON.load(Ordering::Acquire));
        // held: it starts, the repeats type nothing, and letting go stops it
        space(true, true);
        arm_talk();
        wait();
        assert!(TALK_ON.load(Ordering::Acquire));
        assert_eq!(talk_key(VK_SPACE.0, true, false), Some(LRESULT(1)));
        space(false, true);
        assert!(!TALK_ON.load(Ordering::Acquire));
        assert_eq!(TALK_ARMED.load(Ordering::Acquire), 0);
        // once up, Space is an ordinary key again
        assert_eq!(space(true, true), None);
        space(false, true);
        // Esc while it talks drops the take
        space(true, true);
        arm_talk();
        wait();
        assert!(TALK_ON.load(Ordering::Acquire));
        talk_key(0x1B, true, false);
        assert!(!TALK_ON.load(Ordering::Acquire));
        space(false, true);

        // Windows dropped the hook while Space was held, and its key-up never reached the hook:
        // the take still ends when Space comes up, and the words are written (Stop, not Cancel)
        space(true, true);
        arm_talk();
        wait();
        assert!(TALK_ON.load(Ordering::Acquire));
        unsafe { forget_held() }; // the hook put back meanwhile keeps the take going
        assert!(TALK_ON.load(Ordering::Acquire));
        space(false, false);
        std::thread::sleep(Duration::from_millis(150));
        assert!(!TALK_ON.load(Ordering::Acquire), "the watch on Space ended it");
        // the hook thinks Space is still down from that lost key-up: a quick Alt+Space only opens
        SPACE_PHYS.store(true, Ordering::Release);
        arm_talk();
        wait();
        assert!(!TALK_ON.load(Ordering::Acquire), "a key-up the hook missed must not start a take");
        assert!(!SPACE_PHYS.load(Ordering::Acquire));
        // a program run as administrator was in front: the hook saw neither the press nor the
        // release, and holding Space still talks until it comes up
        space(true, false);
        arm_talk();
        wait();
        assert!(TALK_ON.load(Ordering::Acquire));
        space(false, false);
        std::thread::sleep(Duration::from_millis(150));
        assert!(!TALK_ON.load(Ordering::Acquire));
        TEST_SPACE.store(false, Ordering::Release);
    }

    #[test]
    fn a_talk_key_let_go_while_the_hook_was_away_ends_its_take() {
        let k = DICT_VK.load(Ordering::Relaxed);
        let kb = KBDLLHOOKSTRUCT { vkCode: k as u32, ..Default::default() };
        unsafe {
            assert_eq!(dictation(k, true, false, &kb), Some(LRESULT(1)), "held back: a take starts");
            assert!(DICT_HELD.load(Ordering::Relaxed));
            talk_key_up(k);
            assert!(!DICT_HELD.load(Ordering::Relaxed), "the take ended");
            assert_eq!(dictation(k, false, true, &kb), Some(LRESULT(1)), "Windows never saw it go down");
            // the next press is an ordinary take again
            assert_eq!(dictation(k, true, false, &kb), Some(LRESULT(1)));
            assert_eq!(dictation(k, false, true, &kb), Some(LRESULT(1)));
            assert!(!DICT_HELD.load(Ordering::Relaxed));
            assert!(!STOPPED_EARLY.load(Ordering::Relaxed));
        }
    }

    #[test]
    fn solo_win_tap_guard_rejects_drags_long_holds_and_fullscreen() {
        assert!(is_pure_win_tap(90, false, false, false));
        assert!(is_pure_win_tap(650, false, false, false));
        assert!(!is_pure_win_tap(900, false, false, false), "long hold cancelled");
        assert!(!is_pure_win_tap(120, true, false, false), "Win+mouse drag");
        assert!(!is_pure_win_tap(100, false, true, false), "fullscreen game");
        assert!(is_pure_win_tap(100, false, true, true), "explicitly allowed in games");
    }

    #[test]
    fn only_a_press_of_win_kept_down_alone_is_a_hold() {
        assert!(is_hold(3, 3, true, false, false, false));
        assert!(!is_hold(3, 4, true, false, false, false), "let go, or pressed again");
        assert!(!is_hold(3, 3, false, false, false, false), "it became a combination");
        assert!(!is_hold(3, 3, true, true, false, false), "a combination of ours was pressed");
        assert!(!is_hold(3, 3, true, false, true, false), "Win and a drag");
        assert!(!is_hold(3, 3, true, false, false, true), "a game is in front");
        const { assert!(WIN_HOLD_MS < WIN_TAP_MAX_MS, "there is no length that does neither") };
    }

    /// On the real desktop: `cargo test --lib win_never_reaches_start -- --ignored --nocapture`.
    /// Waits for a quiet moment, then takes the front for about three seconds.
    #[test]
    #[ignore = "presses keys on the real desktop"]
    fn win_never_reaches_start() {
        use windows::core::w;
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
        use windows::Win32::UI::Input::{RegisterRawInputDevices, RAWINPUTDEVICE, RIDEV_INPUTSINK};
        use windows::Win32::UI::WindowsAndMessaging::*;
        let ms = |n| std::thread::sleep(Duration::from_millis(n));
        let press = |vk: u16, up: bool| {
            let f = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) } | if vk == VK_LWIN.0 { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
            let mut k = key(vk, 0, f);
            k.Anonymous.ki.dwExtraInfo = TEST_MARK;
            send(&[k]);
        };
        // (whether Windows saw Win go down, looked at while it is held)
        let tap = || {
            press(VK_LWIN.0, false);
            std::thread::sleep(Duration::from_millis(70));
            let leaked = unsafe { GetAsyncKeyState(VK_LWIN.0 as i32) } as u16 & 0x8000 != 0;
            press(VK_LWIN.0, true);
            std::thread::sleep(Duration::from_millis(500));
            leaked
        };
        unsafe {
            for _ in 0..600 {
                let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
                let _ = GetLastInputInfo(&mut li);
                if now_tick().wrapping_sub(li.dwTime) > 4000 {
                    break;
                }
                ms(200);
            }
            // the hooks on a thread of their own, as in the app; the message WM_APP drops the first one as Windows does
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let mut msg = MSG::default();
                let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
                crate::settings::HOOK_THREAD.store(windows::Win32::System::Threading::GetCurrentThreadId(), Ordering::Relaxed);
                let second = Second::start();
                let mut h = None;
                put_hooks(&second, &mut h);
                let _ = tx.send(h.is_some() && second.is_some());
                while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                    if msg.message == WM_APP {
                        let _ = UnhookWindowsHookEx(h.unwrap());
                    } else {
                        mind_hooks(msg.message, &second, &mut h);
                    }
                }
            });
            assert!(rx.recv_timeout(Duration::from_secs(3)).unwrap(), "both hooks are up");
            let before = GetForegroundWindow();
            let win = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST, w!("STATIC"), w!("FoolMoon key test"), WS_POPUP | WS_VISIBLE, 40, 40, 160, 40, None, None, None, None).unwrap();
            crate::fg::activate(win);
            let pump = || {
                let mut m = MSG::default();
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    DispatchMessageW(&m);
                }
            };
            ms(150);
            pump();
            let front = GetForegroundWindow() == win;

            let raw = |flags| RegisterRawInputDevices(&[RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: flags, hwndTarget: win }], std::mem::size_of::<RAWINPUTDEVICE>() as u32).is_ok();
            let called = || {
                let n = SEEN_AT.load(Ordering::Acquire);
                press(MASK, false);
                press(MASK, true);
                std::thread::sleep(Duration::from_millis(80));
                SEEN_AT.load(Ordering::Acquire) - n
            };
            let plain = called();
            let was_raw = raw(RIDEV_INPUTSINK);
            let with_raw = called();
            let taken_back = no_raw_keys();
            let again = called();

            let t = TOGGLES.load(Ordering::Acquire);
            let leak1 = tap();
            let (t1, front1) = (TOGGLES.load(Ordering::Acquire) - t, GetForegroundWindow() == win);
            tell_hook_thread(WM_APP);
            ms(80);
            let drops = DROPS.load(Ordering::Relaxed);
            let leak2 = tap();
            let (t2, front2) = (TOGGLES.load(Ordering::Acquire) - t, GetForegroundWindow() == win);
            let drops = DROPS.load(Ordering::Relaxed) - drops;
            let n = SEEN_AT.load(Ordering::Acquire);
            let leak3 = tap();
            let (t3, back) = (TOGGLES.load(Ordering::Acquire) - t, SEEN_AT.load(Ordering::Acquire) - n);

            let _ = DestroyWindow(win);
            crate::fg::activate(before);
            println!("own window in front: {front}\nhook called for a key: {plain}; with raw keyboard input on ({was_raw}): {with_raw}; taken back ({taken_back}): {again}");
            println!("Win, hook up: toggles {t1}, reached Windows {leak1}, still in front {front1}\nWin, hook dropped: toggles {t2}, reached Windows {leak2}, still in front {front2}, found {drops}\nWin after that: toggles {t3}, reached Windows {leak3}, first hook called {back}");
            assert!(front, "the test window got the front");
            assert_eq!((plain, again), (2, 2));
            assert_eq!((leak1, t1, front1), (false, 1, true));
            assert_eq!((leak2, t2, front2, drops), (false, 2, true, 1), "the second hook stood in");
            assert_eq!((leak3, t3, back), (false, 3, 2), "and the first is back");
        }
    }
}

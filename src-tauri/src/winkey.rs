//! Takes over a lone press of the Windows key.
//!
//! The Win key press is held back from Windows. If another key follows while Win is down, we
//! replay "Win down + that key" so every Win combination (Win+E, Win+Shift+S, Win+V, ...) still
//! works. If Win is released on its own, Windows never saw it at all, so the Start menu cannot
//! open, and we toggle the launcher instead. Ctrl+Esc still opens Start.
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
//! The hook watches itself. Raw Input sees every key too, even when Windows has dropped the hook
//! for answering slowly; keys that reach Raw Input but not the hook mean it was dropped, which is
//! logged and repaired at once. Ctrl+Alt+Shift+F12, the tray menu or Settings ▸ Keys turn the hook
//! off entirely (a kill switch, kept across restarts; `--no-hook` starts without it), and it steps
//! aside by itself while a game's anti-cheat runs, so no key of that game passes through FoolMoon.

use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU16, AtomicU32, Ordering};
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
#[cfg(debug_assertions)]
const TEST_MARK: usize = 0x464D_4B59;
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
/// Raw Input saw the talk key come up before the hook did and ended the take: the hook's key-up
/// is still held back, as Windows never saw the key go down.
static RAW_STOPPED: AtomicBool = AtomicBool::new(false);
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

/// Space came up (seen by the hook, by Raw Input or by the watch): a take that talks into the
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
const OPENING_MS: u32 = 1500;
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
                send(&[key(0xE8, 0, KEYBD_EVENT_FLAGS(0)), key(0xE8, 0, KEYEVENTF_KEYUP), key(vk, kb.scanCode as u16, KEYEVENTF_KEYUP | ext)]);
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

fn key(vk: u16, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

fn send(v: &[INPUT]) {
    unsafe { SendInput(v, std::mem::size_of::<INPUT>() as i32) };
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
        seq.push(key(0xE8, 0, none));
        seq.push(key(0xE8, 0, KEYEVENTF_KEYUP));
    }
    seq.extend(held.iter().rev().map(|&(k, f)| key(k, 0, f | KEYEVENTF_KEYUP)));
    send(&seq);
}

/// A toggle has been queued on the main thread and has not run yet. Quick repeated presses while
/// the main thread is busy collapse into one, instead of opening and closing in a burst.
static TOGGLE_PENDING: AtomicBool = AtomicBool::new(false);

fn toggle() {
    if TOGGLE_PENDING.swap(true, Ordering::AcqRel) {
        return;
    }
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

/// Windows drops a low-level hook without a word when it answers too slowly (a busy first run, a
/// machine under load). Raw Input tells us the keyboard is still active when the hook has stopped
/// answering. Check that signal often, and only replace the hook after a drop: periodically
/// removing a healthy hook created avoidable gaps in which Windows could see a lone Win press.
const REHOOK_TIMER: usize = 0xF00D;
const REHOOK_CHECK_MS: u32 = 10;
const DROP_GRACE_MS: u32 = 25;

/* ---------- health and the kill switch ---------- */

/// When the hook last saw a key from a real keyboard, and when Raw Input last did (tick counts).
static HOOK_AT: AtomicU32 = AtomicU32::new(0);
static RAW_AT: AtomicU32 = AtomicU32::new(0);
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
/// A take that is talking goes on until its key really comes up, which Raw Input (raw_up) and
/// the watch on Space (arm_talk) still see: forgetting it here left it listening until Esc.
unsafe fn forget_held() {
    HELD.store(false, Ordering::Relaxed);
    PASSED.store(false, Ordering::Relaxed);
    WIN_PHYS.store(false, Ordering::Relaxed);
    SPACE_PHYS.store(space_down(), Ordering::Relaxed);
    // a talk key already let go meanwhile ends its take now
    let dk = DOWN_VK.load(Ordering::Relaxed);
    if DICT_HELD.load(Ordering::Relaxed) && GetAsyncKeyState(dk as i32) as u16 & 0x8000 == 0 {
        raw_up(dk);
    }
    release_win();
}

/// The specific key Raw Input means: it says Alt, Ctrl and Shift without the side, which the
/// hook's own key codes have.
fn raw_vk(vkey: u16, flags: u16, make: u16) -> u16 {
    let e0 = flags & 2 != 0;
    match vkey {
        0x10 => if make == 0x36 { 0xA1 } else { 0xA0 },
        0x11 => if e0 { 0xA3 } else { 0xA2 },
        0x12 => if e0 { 0xA5 } else { 0xA4 },
        v => v,
    }
}

/// A key came up as Raw Input saw it, which it does even while Windows has dropped the hook: a
/// talk key let go then still ends its take, and what was said is written, instead of the take
/// listening on until Esc.
fn raw_up(vk: u16) {
    if vk == VK_SPACE.0 {
        if TALK_ON.load(Ordering::Acquire) || SPACE_PHYS.load(Ordering::Acquire) {
            release_talk();
        }
        return;
    }
    if vk != 0 && vk == DOWN_VK.load(Ordering::Relaxed) && !DICT_REPLAYED.load(Ordering::Relaxed) && DICT_HELD.swap(false, Ordering::AcqRel) {
        RAW_STOPPED.store(true, Ordering::Relaxed);
        let shift = unsafe { GetAsyncKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000 != 0 };
        crate::dictation::send(crate::dictation::Ev::Stop { agent: DICT_AGENT.load(Ordering::Relaxed) || shift });
    }
}

/// Keys typed into a window of a program that runs as administrator never reach the hook of a
/// program that doesn't (Windows keeps them apart), while Raw Input still sees them: that read as
/// the hook having been dropped, and it was put back a dozen times an evening for nothing.
fn front_is_admin() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
    static LAST: std::sync::Mutex<(isize, bool)> = std::sync::Mutex::new((0, false));
    let h = unsafe { GetForegroundWindow() };
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if last.0 != h.0 as isize {
        *last = (h.0 as isize, !h.is_invalid() && crate::computer::admin_window(h));
    }
    last.1
}

/// Keys reached Raw Input for a while after the hook last saw one: Windows dropped the hook.
fn dropped(raw: u32, hook: u32, now: u32) -> bool {
    raw != 0 && now.wrapping_sub(raw) < 10_000 && (raw.wrapping_sub(hook) as i32) > DROP_GRACE_MS as i32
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
    let _ = std::thread::Builder::new().name("foolmoon-ac-watch".into()).spawn(|| loop {
        let s = crate::settings::stored();
        let ac = if s.hook_in_games { None } else { crate::computer::anti_cheat() };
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
    });
}

/// Keeps Raw Input of the keyboard coming to a hidden window on the hook thread, whatever window
/// is in front, so a dropped hook can be noticed.
unsafe fn watch_raw_keys() {
    use windows::core::w;
    use windows::Win32::UI::Input::{RegisterRawInputDevices, RAWINPUTDEVICE, RIDEV_INPUTSINK};
    use windows::Win32::UI::WindowsAndMessaging::{CreateWindowExW, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE};
    let Ok(hwnd) = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!(""), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, None, None) else { return };
    let dev = [RAWINPUTDEVICE { usUsagePage: 1, usUsage: 6, dwFlags: RIDEV_INPUTSINK, hwndTarget: hwnd }];
    if RegisterRawInputDevices(&dev, std::mem::size_of::<RAWINPUTDEVICE>() as u32).is_err() {
        crate::logs::write("keyboard", "raw input unavailable: dropped hooks cannot be noticed");
    }
}

/// A key from a real keyboard (not one sent by a program) went down: Raw Input saw it.
unsafe fn on_raw(msg: &MSG) {
    use windows::Win32::UI::Input::{GetRawInputData, HRAWINPUT, RAWINPUT, RAWINPUTHEADER, RID_INPUT, RIM_TYPEKEYBOARD};
    let mut ri = RAWINPUT::default();
    let mut size = std::mem::size_of::<RAWINPUT>() as u32;
    let got = GetRawInputData(HRAWINPUT(msg.lParam.0 as _), RID_INPUT, Some(&mut ri as *mut _ as _), &mut size, std::mem::size_of::<RAWINPUTHEADER>() as u32);
    if got == u32::MAX || ri.header.dwType != RIM_TYPEKEYBOARD.0 || ri.header.hDevice.is_invalid() {
        return;
    }
    let k = ri.data.keyboard;
    if k.VKey == 0xFF {
        return;
    }
    if k.Flags & 1 != 0 {
        raw_up(raw_vk(k.VKey, k.Flags, k.MakeCode));
    } else if !front_is_admin() && !someone_elses_chord() {
        RAW_AT.store(msg.time, Ordering::Relaxed);
    }
}

/// A key pressed with Alt, Ctrl or Win held is part of a chord that another program's hook may keep to itself (MoonFiles' Alt+Tab
/// switcher takes the Tab, its dock Win+E's E, MoonTask Ctrl+Shift+Esc). That key reaches Raw Input and not this hook while the
/// hook is perfectly well: it says nothing about Windows having dropped it. Counting it put the hook back again and again, and a
/// Win pressed right then went to Windows and opened Start.
fn someone_elses_chord() -> bool {
    let down = |vk: u16| unsafe { GetAsyncKeyState(vk as i32) as u16 & 0x8000 != 0 };
    WIN_PHYS.load(Ordering::Relaxed) || HELD.load(Ordering::Relaxed) || down(VK_MENU.0) || down(VK_CONTROL.0) || down(VK_LWIN.0) || down(VK_RWIN.0)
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
            send(&[key(w.0, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP)]);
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
                RAW_STOPPED.store(false, Ordering::Relaxed);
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
            if RAW_STOPPED.swap(false, Ordering::Relaxed) {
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
            send(&[key(0xE8, 0, KEYBD_EVENT_FLAGS(0)), key(0xE8, 0, KEYEVENTF_KEYUP)]);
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

/// The hook, timed: an answer that takes too long is how Windows comes to drop a hook.
unsafe extern "system" fn hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let t0 = std::time::Instant::now();
    if code >= 0 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        if kb.flags.0 & LLKHF_INJECTED.0 == 0 {
            HOOK_AT.store(kb.time, Ordering::Relaxed);
        }
    }
    let r = hook_inner(code, wparam, lparam);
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
        #[allow(unused_mut)]
        let mut injected = kb.flags.0 & LLKHF_INJECTED.0 != 0;
        #[cfg(debug_assertions)]
        if injected && kb.dwExtraInfo == TEST_MARK {
            injected = false;
        }
        let vk = kb.vkCode as u16;
        let msg = wparam.0 as u32;
        let down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
        let up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
        if !injected && vk == VK_ESCAPE.0 && task_key(down) {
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
        if !injected && !any_win && !HELD.load(Ordering::Relaxed) && !PASSED.load(Ordering::Relaxed) && hold_for_launcher(vk, down, up, kb) {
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
                } else if mouse_buttons_down() {
                    WIN_MOUSE.store(true, Ordering::Relaxed);
                }
                HELD.store(true, Ordering::Relaxed);
                WIN_VK.store(vk, Ordering::Relaxed);
                return LRESULT(1); // hold it back (auto-repeat is swallowed too)
            }
            if is_win && up {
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
            use windows::Win32::UI::WindowsAndMessaging::{SetTimer, UnhookWindowsHookEx, WM_TIMER};
            // The hook runs on this thread, so it must never wait behind the webviews.
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            let mut h = if PAUSE.load(Ordering::Relaxed) == 0 { set_hook() } else { None };
            tell_owner(owner_now(h.is_some()));
            if h.is_none() && PAUSE.load(Ordering::Relaxed) == 0 {
                crate::logs::write("keyboard", "the hook could not be set");
            }
            watch_raw_keys();
            SetTimer(None, REHOOK_TIMER, REHOOK_CHECK_MS, None);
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
            crate::settings::HOOK_THREAD.store(windows::Win32::System::Threading::GetCurrentThreadId(), std::sync::atomic::Ordering::Relaxed);
            crate::settings::register_all();
            // A low-level hook needs a message loop on the thread that installed it.
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_INPUT {
                    on_raw(&msg);
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                    continue;
                }
                if msg.message == WM_HOOK_STATE {
                    let off = PAUSE.load(Ordering::Relaxed) != 0;
                    if off {
                        if let Some(old) = h.take() {
                            let _ = UnhookWindowsHookEx(old);
                        }
                        // nothing may stay held back while the hook is away
                        forget_held();
                    } else if h.is_none() {
                        h = set_hook();
                    }
                    tell_owner(owner_now(h.is_some()));
                    continue;
                }
                if msg.message == WM_TIMER && msg.hwnd.is_invalid() {
                    let slow = SLOW.load(Ordering::Relaxed);
                    if slow != slow_told {
                        slow_told = slow;
                        crate::logs::write("keyboard", &format!("slow hook answers so far: {slow} (slowest {} ms)", WORST_MS.load(Ordering::Relaxed)));
                    }
                    let Some(cur) = h else { continue };
                    let now = now_tick();
                    if dropped(RAW_AT.load(Ordering::Relaxed), HOOK_AT.load(Ordering::Relaxed), now) {
                        // Windows took the hook away: whatever it held is lost with it
                        let n = DROPS.fetch_add(1, Ordering::Relaxed) + 1;
                        crate::logs::write("keyboard", &format!("Windows dropped the hook (keys reached raw input but not the hook); put back, {n} so far"));
                        HOOK_AT.store(now, Ordering::Relaxed);
                        forget_held();
                        if let Some(n) = set_hook() {
                            let _ = UnhookWindowsHookEx(cur);
                            h = Some(n);
                        }
                        crate::moon::emit("keyboard-health", health());
                        continue;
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
    fn a_dropped_hook_is_told_from_a_quiet_keyboard() {
        // Keys reached Raw Input long after the hook stopped answering.
        assert!(dropped(10_000, 8_000, 11_000));
        // the hook saw the last key as well (it comes first)
        assert!(!dropped(10_000, 10_000, 11_000));
        assert!(!dropped(10_000, 9_980, 10_000), "a 20 ms scheduling difference is not a drop");
        assert!(dropped(10_000, 9_970, 10_000), "a 30 ms gap is recovered promptly");
        // nothing typed for a long while
        assert!(!dropped(10_000, 1_000, 40_000));
        assert!(!dropped(0, 0, 5_000));
        // the tick count wraps after 49 days
        assert!(dropped(1_000, u32::MAX - 1_000, 2_000));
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
        // Raw Input's key-up ends a take as well
        space(true, true);
        arm_talk();
        wait();
        assert!(TALK_ON.load(Ordering::Acquire));
        raw_up(VK_SPACE.0);
        assert!(!TALK_ON.load(Ordering::Acquire));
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
    fn a_talk_key_let_go_ends_its_take_even_when_only_raw_input_saw_it() {
        let k = DICT_VK.load(Ordering::Relaxed);
        let kb = KBDLLHOOKSTRUCT { vkCode: k as u32, ..Default::default() };
        unsafe {
            assert_eq!(dictation(k, true, false, &kb), Some(LRESULT(1)), "held back: a take starts");
            assert!(DICT_HELD.load(Ordering::Relaxed));
            raw_up(k);
            assert!(!DICT_HELD.load(Ordering::Relaxed), "Raw Input's key-up ended the take");
            assert_eq!(dictation(k, false, true, &kb), Some(LRESULT(1)), "Windows never saw it go down");
            // the next press is an ordinary take again
            assert_eq!(dictation(k, true, false, &kb), Some(LRESULT(1)));
            assert_eq!(dictation(k, false, true, &kb), Some(LRESULT(1)));
            assert!(!DICT_HELD.load(Ordering::Relaxed));
            assert!(!RAW_STOPPED.load(Ordering::Relaxed));
        }
    }

    #[test]
    fn raw_input_keys_are_told_by_their_side() {
        assert_eq!(raw_vk(0x12, 2, 0x38), 0xA5, "Right Alt");
        assert_eq!(raw_vk(0x12, 0, 0x38), 0xA4);
        assert_eq!(raw_vk(0x11, 2, 0x1D), 0xA3);
        assert_eq!(raw_vk(0x10, 0, 0x36), 0xA1, "Right Shift");
        assert_eq!(raw_vk(0x10, 0, 0x2A), 0xA0);
        assert_eq!(raw_vk(0x20, 0, 0x39), 0x20);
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
}

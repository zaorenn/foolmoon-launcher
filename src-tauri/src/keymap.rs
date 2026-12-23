//! Keys that do something else (Settings ▸ Shortcuts): a key hardly used is another one when it is tapped, and Ctrl, Alt or Shift
//! while it is held down, or it does one of FoolMoon's things. With Shift, or with any modifier for all but Caps Lock, it is
//! itself: Shift + Caps Lock still writes in capitals, and Alt+F4 still closes a window.
//!
//! The hook asks here first (winkey.rs). What is decided is decided by `Mind`, which sends nothing itself. While no key has a
//! job, one look at a flag is all it costs.

use crate::Lock;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, RwLock};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VIRTUAL_KEY};

/// What a key does, as Settings writes it down.
#[derive(Serialize, Deserialize, Clone, Default, PartialEq, Debug)]
#[serde(default)]
pub struct Job {
    /// Tapped: "" = itself, "none", "key:Escape", or a command as a shortcut has one ("clip", "sys:lock").
    pub tap: String,
    /// Held: "", "ctrl", "alt", "shift" or "all" (the three together, which hardly any program uses).
    pub hold: String,
}

/// The keys that may have a job. None that text is written with, and none that a shortcut begins with but the right hand's.
const FROM: &[(&str, u16)] = &[
    ("CapsLock", 0x14), ("ScrollLock", 0x91), ("Pause", 0x13), ("Insert", 0x2D), ("NumLock", 0x90), ("Menu", 0x5D), ("RightCtrl", 0xA3), ("RightShift", 0xA1),
    ("F1", 0x70), ("F2", 0x71), ("F3", 0x72), ("F4", 0x73), ("F5", 0x74), ("F6", 0x75), ("F7", 0x76), ("F8", 0x77), ("F9", 0x78), ("F10", 0x79), ("F11", 0x7A), ("F12", 0x7B),
];
const TO: &[(&str, u16)] = &[
    ("Escape", 0x1B), ("Backspace", 0x08), ("Delete", 0x2E), ("Enter", 0x0D), ("Tab", 0x09), ("Home", 0x24), ("End", 0x23), ("PageUp", 0x21), ("PageDown", 0x22), ("CapsLock", 0x14), ("PrintScreen", 0x2C),
];
const CAPS: u16 = 0x14;
const SHIFTS: [u16; 3] = [0x10, 0xA0, 0xA1];
const CTRL: u16 = 0xA2;
const ALT: u16 = 0xA4;
const SHIFT: u16 = 0xA0;
/// A key nothing uses: Alt let go after it opens no menu, and Shift tapped five times is no call for Sticky Keys.
const MASK: u16 = 0xE8;
/// A tap is shorter than this.
const TAP_MS: u32 = 300;
/// A held key repeats all the time. Nothing heard for this long: its key-up went elsewhere (the lock screen, a UAC prompt).
const LOST_MS: u32 = 8000;
/// On the keys sent from here. The hook takes them for typed ones, but not for a key with a job.
pub const MAPPED: usize = 0x464D_524D;

#[derive(Clone, PartialEq, Debug)]
enum Tap {
    Nothing,
    Key(u16),
    Run(String),
}
#[derive(Clone, PartialEq, Debug)]
struct Rule {
    tap: Tap,
    hold: Vec<u16>,
}
type Rules = HashMap<u16, Rule>;

#[derive(PartialEq, Debug)]
enum Out {
    Down(u16),
    Up(u16),
    Run(String),
}

/// What is held now.
#[derive(Default)]
struct Mind {
    /// Keys whose press was kept back: so are their repeats and their release.
    down: Vec<u16>,
    /// The one that is Ctrl, Alt or Shift meanwhile, since when, and whether another key was pressed with it.
    held: Option<(u16, u32, bool)>,
    mods: Vec<u16>,
    last: u32,
}

impl Mind {
    /// The modifiers it stands for are let go.
    fn let_go(&mut self, out: &mut Vec<Out>) {
        if self.held.take().is_some_and(|(_, _, used)| !used) {
            out.extend([Out::Down(MASK), Out::Up(MASK)]);
        }
        out.extend(self.mods.drain(..).rev().map(Out::Up));
    }

    /// A key moved: whether Windows must not see it, and what happens instead. `other`: a modifier is down besides.
    fn step(&mut self, rules: &Rules, vk: u16, down: bool, at: u32, shift: bool, other: bool) -> (bool, Vec<Out>) {
        let mut out = vec![];
        let held = self.held.map(|h| h.0);
        if held.is_some_and(|h| h != vk) {
            if at.wrapping_sub(self.last) > LOST_MS {
                self.let_go(&mut out);
                self.down.clear();
            } else if down && !SHIFTS.contains(&vk) {
                self.held = self.held.map(|(k, t, _)| (k, t, true));
            }
        }
        self.last = at;
        if !down {
            let Some(i) = self.down.iter().position(|k| *k == vk) else { return (false, out) };
            self.down.swap_remove(i);
            let rule = rules.get(&vk);
            if held == Some(vk) {
                let tapped = self.held.is_some_and(|(_, t, used)| !used && at.wrapping_sub(t) < TAP_MS);
                self.let_go(&mut out);
                match rule.map(|r| &r.tap) {
                    Some(Tap::Key(k)) if tapped => out.extend([Out::Down(*k), Out::Up(*k)]),
                    Some(Tap::Run(c)) if tapped => out.push(Out::Run(c.clone())),
                    _ => {}
                }
            } else if let Some(Tap::Key(k)) = rule.map(|r| &r.tap) {
                out.push(Out::Up(*k));
            }
            return (true, out);
        }
        let Some(rule) = rules.get(&vk) else { return (false, out) };
        if self.down.contains(&vk) {
            // held on: Backspace goes on deleting, a command is not run again
            if let (Tap::Key(k), true) = (&rule.tap, held != Some(vk)) {
                out.push(Out::Down(*k));
            }
            return (true, out);
        }
        if shift || (other && vk != CAPS) {
            return (false, out);
        }
        self.down.push(vk);
        if !rule.hold.is_empty() && self.held.is_none() {
            self.held = Some((vk, at, false));
            self.mods = rule.hold.clone();
            out.extend(rule.hold.iter().map(|m| Out::Down(*m)));
        } else {
            match &rule.tap {
                Tap::Key(k) => out.push(Out::Down(*k)),
                Tap::Run(c) => out.push(Out::Run(c.clone())),
                Tap::Nothing => {}
            }
        }
        (true, out)
    }
}

static ANY: AtomicBool = AtomicBool::new(false);
static RULES: RwLock<Option<Rules>> = RwLock::new(None);
static MIND: Mutex<Option<Mind>> = Mutex::new(None);

fn rules_of(jobs: &BTreeMap<String, Job>) -> Rules {
    jobs.iter()
        .filter_map(|(name, j)| {
            let vk = FROM.iter().find(|(n, _)| n == name)?.1;
            let hold = match j.hold.as_str() {
                "ctrl" => vec![CTRL],
                "alt" => vec![ALT],
                "shift" => vec![SHIFT],
                "all" => vec![CTRL, ALT, SHIFT],
                _ => vec![],
            };
            let tap = match j.tap.as_str() {
                "" if hold.is_empty() => return None,
                // a key that is Ctrl when held and itself when tapped
                "" => Tap::Key(vk),
                "none" => Tap::Nothing,
                t => match t.strip_prefix("key:") {
                    Some(k) => Tap::Key(TO.iter().find(|(n, _)| *n == k)?.1),
                    None => Tap::Run(t.into()),
                },
            };
            Some((vk, Rule { tap, hold }))
        })
        .collect()
}

pub fn apply(jobs: &BTreeMap<String, Job>) {
    let new = rules_of(jobs);
    let caps = new.contains_key(&CAPS);
    let any = !new.is_empty();
    {
        let mut r = RULES.write().unwrap_or_else(|e| e.into_inner());
        if r.as_ref().is_some_and(|o| *o == new) || (r.is_none() && !any) {
            return;
        }
        *r = Some(new);
    }
    forget();
    ANY.store(any, Ordering::Release);
    // capitals left on could not be switched off by the key any more
    if caps && unsafe { GetKeyState(CAPS as i32) } & 1 != 0 {
        send(&[Out::Down(CAPS), Out::Up(CAPS)]);
    }
}

/// The hook goes away (a game, the kill switch): nothing stays held.
pub fn forget() {
    if !ANY.load(Ordering::Acquire) {
        return;
    }
    let mut out = vec![];
    if let Some(m) = MIND.guard().as_mut() {
        m.let_go(&mut out);
        m.down.clear();
    }
    send(&out);
}

/// Called in the hook for every key a hand moved. True: Windows does not get to see it.
pub fn key(vk: u16, down: bool, at: u32, taken: bool) -> bool {
    if !ANY.load(Ordering::Acquire) || taken {
        return false;
    }
    // (the hook never waits: a key that comes while the rules are being written is an ordinary one)
    let (Ok(rules), Ok(mut mind)) = (RULES.try_read(), MIND.try_lock()) else { return false };
    let Some(rules) = rules.as_ref() else { return false };
    let mind = mind.get_or_insert_with(Mind::default);
    let pressed = |k: u16| unsafe { GetAsyncKeyState(k as i32) } as u16 & 0x8000 != 0;
    // only looked at when it matters
    let (shift, other) = if down && rules.contains_key(&vk) { (vk != 0xA1 && pressed(0x10), (vk != 0xA3 && pressed(0x11)) || pressed(0x12) || pressed(0x5B) || pressed(0x5C)) } else { (false, false) };
    let (mine, out) = mind.step(rules, vk, down, at, shift, other);
    if !out.is_empty() {
        send(&out);
    }
    mine
}

fn send(out: &[Out]) {
    let input = |vk: u16, up: bool| {
        let ext = if matches!(vk, 0x21..=0x24 | 0x2C..=0x2E) { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: ext | if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: MAPPED } } }
    };
    let keys: Vec<INPUT> = out
        .iter()
        .filter_map(|o| match o {
            Out::Down(k) => Some(input(*k, false)),
            Out::Up(k) => Some(input(*k, true)),
            Out::Run(_) => None,
        })
        .collect();
    if !keys.is_empty() {
        unsafe { SendInput(&keys, std::mem::size_of::<INPUT>() as i32) };
    }
    for o in out {
        if let (Out::Run(c), Some(app)) = (o, crate::moon::app()) {
            let (app, c) = (app.clone(), c.clone());
            std::thread::spawn(move || crate::run_command(&app, &c));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rules(l: &[(&str, &str, &str)]) -> Rules {
        rules_of(&l.iter().map(|(k, tap, hold)| (k.to_string(), Job { tap: tap.to_string(), hold: hold.to_string() })).collect())
    }
    const C: u16 = 0x43;
    const ESC: u16 = 0x1B;

    #[test]
    fn caps_lock_is_esc_when_tapped_and_ctrl_when_held() {
        let r = rules(&[("CapsLock", "key:Escape", "ctrl")]);
        let mut m = Mind::default();
        assert_eq!(m.step(&r, CAPS, true, 0, false, false), (true, vec![Out::Down(CTRL)]));
        assert_eq!(m.step(&r, CAPS, true, 30, false, false), (true, vec![]), "it repeats while it is held");
        assert_eq!(m.step(&r, CAPS, false, 90, false, false), (true, vec![Out::Down(MASK), Out::Up(MASK), Out::Up(CTRL), Out::Down(ESC), Out::Up(ESC)]));
        // Ctrl+C: C goes on to Windows, and no Esc follows however quick it was
        m.step(&r, CAPS, true, 200, false, false);
        assert_eq!(m.step(&r, C, true, 220, false, false), (false, vec![]));
        assert_eq!(m.step(&r, C, false, 240, false, false), (false, vec![]));
        assert_eq!(m.step(&r, CAPS, false, 260, false, false), (true, vec![Out::Up(CTRL)]));
        // held long and let go: nothing
        m.step(&r, CAPS, true, 1000, false, false);
        assert_eq!(m.step(&r, CAPS, false, 1900, false, false), (true, vec![Out::Down(MASK), Out::Up(MASK), Out::Up(CTRL)]));
        assert!(m.down.is_empty() && m.held.is_none() && m.mods.is_empty());
    }

    #[test]
    fn with_shift_it_is_itself_and_a_shortcut_of_another_key_stays() {
        let r = rules(&[("CapsLock", "none", ""), ("F4", "clip", "")]);
        let mut m = Mind::default();
        assert_eq!(m.step(&r, CAPS, true, 0, true, false), (false, vec![]));
        assert_eq!(m.step(&r, CAPS, false, 50, true, false), (false, vec![]), "Windows saw it go down, so it sees it come up");
        assert_eq!(m.step(&r, 0x73, true, 100, false, true), (false, vec![]), "Alt+F4");
        assert_eq!(m.step(&r, 0x73, false, 120, false, true), (false, vec![]));
        assert_eq!(m.step(&r, 0x73, true, 200, false, false), (true, vec![Out::Run("clip".into())]));
        assert_eq!(m.step(&r, 0x73, true, 230, false, false), (true, vec![]), "run once, however long it is held");
        assert_eq!(m.step(&r, 0x73, false, 260, false, false), (true, vec![]));
        assert_eq!(m.step(&r, CAPS, true, 300, false, false), (true, vec![]), "switched off");
        assert_eq!(m.step(&r, CAPS, false, 330, false, false), (true, vec![]));
    }

    #[test]
    fn a_key_that_is_another_repeats_as_that_one() {
        let r = rules(&[("CapsLock", "key:Backspace", "")]);
        let mut m = Mind::default();
        for t in [0, 500, 530] {
            assert_eq!(m.step(&r, CAPS, true, t, false, false), (true, vec![Out::Down(0x08)]));
        }
        assert_eq!(m.step(&r, CAPS, false, 560, false, false), (true, vec![Out::Up(0x08)]));
    }

    #[test]
    fn a_key_up_that_never_came_leaves_nothing_held() {
        let r = rules(&[("CapsLock", "", "ctrl")]);
        let mut m = Mind::default();
        m.step(&r, CAPS, true, 0, false, false);
        // the lock screen took the rest; half a minute later a letter is a letter
        assert_eq!(m.step(&r, C, true, 30_000, false, false), (false, vec![Out::Down(MASK), Out::Up(MASK), Out::Up(CTRL)]));
        assert!(m.held.is_none() && m.down.is_empty());
        assert_eq!(m.step(&r, CAPS, false, 30_100, false, false), (false, vec![]));
    }

    #[test]
    fn only_sensible_jobs_are_taken() {
        assert!(rules(&[("A", "none", ""), ("CapsLock", "", ""), ("Insert", "key:Nonsense", ""), ("LeftWin", "none", "")]).is_empty());
        assert_eq!(rules(&[("Menu", "none", "all")])[&0x5D], Rule { tap: Tap::Nothing, hold: vec![CTRL, ALT, SHIFT] });
    }
}

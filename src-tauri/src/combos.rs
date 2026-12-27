//! Windows' own key combinations that FoolMoon answers in Windows' place, each with a switch in
//! Settings ▸ Shortcuts. They are taken by the keyboard hook (winkey.rs), as Windows does not give
//! them to anyone who asks; with the hook off, or the switch off, Windows has them back.

use serde::Serialize;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

pub const WIN: u8 = 1;
pub const SHIFT: u8 = 2;
pub const CTRL: u8 = 4;
pub const ALT: u8 = 8;

pub struct Combo {
    /// Its switch; two combinations may share one.
    pub id: &'static str,
    mods: u8,
    vk: u16,
    /// What it does (see run_command).
    cmd: &'static str,
    /// On until it is switched off.
    own: bool,
    keys: &'static [&'static str],
}

const fn c(id: &'static str, mods: u8, vk: u16, cmd: &'static str, own: bool, keys: &'static [&'static str]) -> Combo {
    Combo { id, mods, vk, cmd, own, keys }
}
pub const ALL: [Combo; 11] = [
    c("snap", WIN | SHIFT, b'S' as u16, "snap", true, &["Win", "Shift", "S"]),
    c("print", 0, 0x2C, "snap", true, &["PrtSc"]),
    c("full", WIN, 0x2C, "snap:full", true, &["Win", "PrtSc"]),
    c("words", WIN | SHIFT, b'T' as u16, "snap:text", true, &["Win", "Shift", "T"]),
    c("color", WIN | SHIFT, b'C' as u16, "snap:color", true, &["Win", "Shift", "C"]),
    c("film", WIN | SHIFT, b'R' as u16, "snap:film", true, &["Win", "Shift", "R"]),
    c("draw", WIN | SHIFT, b'D' as u16, "snap:draw", true, &["Win", "Shift", "D"]),
    c("clip", WIN, b'V' as u16, "clip", true, &["Win", "V"]),
    c("emoji", WIN, 0xBE, "emoji", true, &["Win", "."]),
    c("emoji", WIN, 0xBA, "emoji", true, &["Win", ";"]),
    c("files", WIN, b'E' as u16, "app:moonfiles", false, &["Win", "E"]),
];

/// Win kept down on its own opens Start (winkey.rs); its switch stands with the others'.
pub const HOLD: &str = "hold";
static HOLD_ON: AtomicBool = AtomicBool::new(true);
/// Windows' own Start and search stay shut while FoolMoon runs (winkey.rs).
pub const START: &str = "start";
static START_SHUT: AtomicBool = AtomicBool::new(true);
pub fn start_shut() -> bool {
    START_SHUT.load(Ordering::Relaxed)
}
#[cfg_attr(test, allow(dead_code))]
pub fn hold_on() -> bool {
    HOLD_ON.load(Ordering::Relaxed)
}
fn hold_wanted(s: &crate::settings::Settings) -> bool {
    s.win_keys.get(HOLD).copied().unwrap_or(true)
}
fn shut_wanted(s: &crate::settings::Settings) -> bool {
    s.win_keys.get(START).copied().unwrap_or(true)
}

/// Which of them are on, a bit each: the hook has no time to look anything up.
static ON: AtomicU32 = AtomicU32::new(0);

/// What is on with these settings. A combination the user gave to another command stays that
/// command's, and MoonFiles' only counts while MoonFiles is there.
fn on(s: &crate::settings::Settings, files: bool) -> u32 {
    let own: Vec<(u8, u16)> = s.hotkeys.values().filter_map(|c| crate::settings::parse(c)).map(|(m, vk)| (bits(m.0), vk as u16)).collect();
    ALL.iter().enumerate().filter(|(_, c)| s.win_keys.get(c.id).copied().unwrap_or(c.own) && !own.contains(&(c.mods, c.vk)) && (c.id != "files" || files)).fold(0, |a, (i, _)| a | 1 << i)
}
/// RegisterHotKey's modifiers as ours.
fn bits(m: u32) -> u8 {
    (if m & 8 != 0 { WIN } else { 0 }) | (if m & 4 != 0 { SHIFT } else { 0 }) | (if m & 2 != 0 { CTRL } else { 0 }) | (if m & 1 != 0 { ALT } else { 0 })
}

pub fn refresh() {
    let files = foolmoon_core::apps::find("moonfiles").is_some();
    let s = crate::settings::stored();
    HOLD_ON.store(hold_wanted(&s), Ordering::Relaxed);
    START_SHUT.store(shut_wanted(&s), Ordering::Relaxed);
    ON.store(on(&s, files), Ordering::Relaxed);
}

/// What this key does with these modifiers, if it is one of ours now.
pub fn find(mods: u8, vk: u16) -> Option<&'static str> {
    find_in(ON.load(Ordering::Relaxed), mods, vk)
}
fn find_in(on: u32, mods: u8, vk: u16) -> Option<&'static str> {
    ALL.iter().enumerate().find(|(i, c)| on & 1 << i != 0 && c.vk == vk && c.mods == mods).map(|(_, c)| c.cmd)
}

/// One switch as Settings shows it.
#[derive(Serialize)]
pub struct Switch {
    id: &'static str,
    keys: Vec<&'static [&'static str]>,
    on: bool,
}
#[tauri::command]
pub fn win_keys() -> Vec<Switch> {
    let s = crate::settings::stored();
    let files = foolmoon_core::apps::find("moonfiles").is_some();
    let mut out = vec![Switch { id: START, keys: vec![&["Ctrl", "Esc"]], on: shut_wanted(&s) }, Switch { id: HOLD, keys: vec![&["Win"]], on: hold_wanted(&s) }];
    for c in ALL.iter().filter(|c| c.id != "files" || files) {
        match out.iter_mut().find(|o| o.id == c.id) {
            Some(o) => o.keys.push(c.keys),
            None => out.push(Switch { id: c.id, keys: vec![c.keys], on: s.win_keys.get(c.id).copied().unwrap_or(c.own) }),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    #[test]
    fn ours_unless_switched_off_or_given_to_something_else() {
        let mut s = Settings::default();
        let all = on(&s, false);
        assert_eq!(find_in(all, WIN | SHIFT, b'S' as u16), Some("snap"));
        assert_eq!(find_in(all, 0, 0x2C), Some("snap"));
        assert_eq!(find_in(all, WIN, 0x2C), Some("snap:full"));
        // only exactly those keys: the rest of Windows' combinations are Windows'
        assert_eq!(find_in(all, WIN, b'S' as u16), None);
        assert_eq!(find_in(all, WIN | SHIFT | CTRL, b'S' as u16), None);
        assert_eq!(find_in(all, ALT, 0x2C), None);
        assert_eq!(find_in(all, WIN, b'L' as u16), None);
        assert_eq!(find_in(all, WIN, b'E' as u16), None);
        s.win_keys.insert("clip".into(), false);
        s.win_keys.insert("files".into(), true);
        s.hotkeys.insert("sys:lock".into(), "Win+Shift+C".into());
        assert_eq!(find_in(on(&s, true), WIN, b'V' as u16), None);
        assert_eq!(find_in(on(&s, true), WIN, b'E' as u16), Some("app:moonfiles"));
        assert_eq!(find_in(on(&s, false), WIN, b'E' as u16), None, "not while MoonFiles is not there");
        assert_eq!(find_in(on(&s, true), WIN | SHIFT, b'C' as u16), None);
    }
}

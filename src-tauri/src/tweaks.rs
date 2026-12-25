//! Windows' own switches, in one table: what each writes under HKCU, and how it is undone.
//!
//! Before a value is changed for the first time it is written down (`tweaks-before.json`), so turning a
//! tweak off gives back what this PC had, not what Windows ships with. No admin rights, no patched
//! files, nothing loaded into other programs.

use crate::tools::t;
use crate::winshell::{delete_reg_value, read_reg_dword, read_reg_string, write_reg_dword, write_reg_string};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::sync::Mutex;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Val {
    D(u32),
    S(&'static str),
}
use Val::{D, S};

/// One registry value of a tweak.
pub struct Reg {
    key: &'static str,
    name: &'static str,
    on: Val,
    /// What Windows does with the value missing; written when nothing is known from before.
    off: Option<Val>,
    /// Windows may refuse to have it written (newer builds guard a few); the tweak works without it.
    maybe: bool,
}

const fn r(key: &'static str, name: &'static str, on: Val, off: Option<Val>) -> Reg {
    Reg { key, name, on, off, maybe: false }
}
const fn m(key: &'static str, name: &'static str, on: Val, off: Option<Val>) -> Reg {
    Reg { key, name, on, off, maybe: true }
}

const ADV: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const DEV: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\TaskbarDeveloperSettings";
const SEARCH: &str = r"Software\Microsoft\Windows\CurrentVersion\Search";
const POLICY: &str = r"Software\Policies\Microsoft\Windows\Explorer";
const CDM: &str = r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const THEME: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const SERIAL: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Serialize";
const DESKTOP: &str = r"Control Panel\Desktop";

/// Every tweak that is only registry values. The classic menu and the window animations have ways of
/// their own (winshell.rs).
pub const TABLE: &[(&str, &[Reg])] = &[
    ("disableBingSearch", &[r(SEARCH, "BingSearchEnabled", D(0), None), m(POLICY, "DisableSearchBoxSuggestions", D(1), None)]),
    ("cleanTaskbarBloat", &[r(ADV, "ShowTaskViewButton", D(0), Some(D(1))), r(SEARCH, "SearchboxTaskbarMode", D(0), Some(D(2))), m(ADV, "TaskbarDa", D(0), Some(D(1))), m(ADV, "TaskbarMn", D(0), Some(D(1)))]),
    ("showFileExtensions", &[r(ADV, "HideFileExt", D(0), Some(D(1)))]),
    ("taskbarLeft", &[r(ADV, "TaskbarAl", D(0), Some(D(1)))]),
    ("clockSeconds", &[r(ADV, "ShowSecondsInSystemClock", D(1), None)]),
    ("endTask", &[r(DEV, "TaskbarEndTask", D(1), None)]),
    ("showHidden", &[r(ADV, "Hidden", D(1), Some(D(2)))]),
    ("openThisPc", &[r(ADV, "LaunchTo", D(1), None)]),
    ("compactExplorer", &[r(ADV, "UseCompactMode", D(1), None)]),
    ("noShake", &[r(ADV, "DisallowShaking", D(1), None)]),
    ("noSnapBar", &[r(ADV, "EnableSnapBar", D(0), None)]),
    ("noAds", &[
        r(ADV, "Start_IrisRecommendations", D(0), None), r(ADV, "ShowSyncProviderNotifications", D(0), None),
        r(CDM, "SystemPaneSuggestionsEnabled", D(0), None), r(CDM, "SoftLandingEnabled", D(0), None),
        r(CDM, "SubscribedContent-338388Enabled", D(0), None), r(CDM, "SubscribedContent-338389Enabled", D(0), None), r(CDM, "SubscribedContent-353694Enabled", D(0), None),
    ]),
    ("noRecent", &[r(ADV, "Start_TrackDocs", D(0), None)]),
    ("fastMenus", &[r(DESKTOP, "MenuShowDelay", S("60"), Some(S("400")))]),
    ("noTransparency", &[r(THEME, "EnableTransparency", D(0), Some(D(1)))]),
    ("fastStartup", &[r(SERIAL, "StartupDelayInMSec", D(0), None)]),
];

fn read(x: &Reg) -> Option<Value> {
    match x.on {
        D(_) => read_reg_dword(x.key, x.name).map(|v| json!(v)),
        S(_) => read_reg_string(x.key, x.name).map(|v| json!(v)),
    }
}
fn as_json(v: Val) -> Value {
    match v {
        D(n) => json!(n),
        S(s) => json!(s),
    }
}
fn write(x: &Reg, v: &Value) -> Result<(), String> {
    match v {
        Value::Null => {
            delete_reg_value(x.key, x.name);
            Ok(())
        }
        Value::String(s) => write_reg_string(x.key, Some(x.name), s),
        v => write_reg_dword(x.key, x.name, v.as_u64().unwrap_or(0) as u32),
    }
}

fn is_on(regs: &[Reg]) -> bool {
    regs.iter().filter(|x| !x.maybe).all(|x| read(x) == Some(as_json(x.on)))
}

/// Every tweak of the table and whether it is on.
pub fn states() -> BTreeMap<String, bool> {
    TABLE.iter().map(|(id, regs)| (id.to_string(), is_on(regs))).collect()
}

/* ---------- what was there before ---------- */

static LOCK: Mutex<()> = Mutex::new(());

fn before_path() -> std::path::PathBuf {
    crate::store::dir().join("tweaks-before.json")
}
fn before() -> Map<String, Value> {
    crate::store::bytes(&before_path()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}
fn keep(m: &Map<String, Value>) -> Result<(), String> {
    let (p, tmp) = (before_path(), before_path().with_extension("tmp"));
    std::fs::create_dir_all(crate::store::dir()).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, serde_json::to_vec_pretty(m).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(tmp, p).map_err(|e| e.to_string())
}

fn set_regs(regs: &[Reg], on: bool) -> Result<(), String> {
    let _one = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut was = before();
    let name = |x: &Reg| format!("{}\\{}", x.key, x.name);
    if on {
        // written down first: a crash half way still leaves the way back
        // all of them, also one that already reads as wanted: off must leave that one alone too
        if !is_on(regs) {
            for x in regs {
                was.entry(name(x)).or_insert_with(|| read(x).unwrap_or(Value::Null));
            }
            keep(&was)?;
        }
    }
    let mut failed = None;
    for x in regs {
        let to = if on { as_json(x.on) } else { was.remove(&name(x)).unwrap_or_else(|| x.off.map(as_json).unwrap_or(Value::Null)) };
        if let Err(e) = write(x, &to) {
            if !x.maybe {
                failed = Some(e);
            }
        }
    }
    if let Some(e) = failed {
        return Err(e);
    }
    if !on {
        keep(&was)?;
    }
    Ok(())
}

/// Turns a tweak of the table on or off; None when the table does not have it.
pub fn set(id: &str, on: bool) -> Option<Result<(), String>> {
    let (_, regs) = TABLE.iter().find(|(n, _)| *n == id)?;
    let r = set_regs(regs, on);
    announce();
    Some(r.map_err(|e| format!("{} {e}", t("Bu ayar değiştirilemedi.", "This setting couldn't be changed."))))
}

/// Gives back every value the table changed.
pub fn restore_all() {
    for (_, regs) in TABLE {
        if is_on(regs) && regs.iter().any(|x| before().contains_key(&format!("{}\\{}", x.key, x.name))) {
            let _ = set_regs(regs, false);
        }
    }
    announce();
}

/// Tells open windows (the taskbar, Explorer) to read their settings again.
fn announce() {
    use windows::core::w;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};
    if cfg!(test) {
        return;
    }
    // on a thread of its own: a window slow to answer must not hold up the switch in Settings
    std::thread::spawn(|| {
        for area in [w!("TraySettings"), w!("ImmersiveColorSet"), w!("Policy")] {
            unsafe {
                SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(area.as_ptr() as isize), SMTO_ABORTIFHUNG, 120, None);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const K: &str = r"Software\FoolMoon\Tests\tweaks";

    #[test]
    fn turning_one_off_gives_back_what_was_there() {
        let regs = [r(K, "had", D(1), Some(D(9))), r(K, "missing", D(1), None), r(K, "word", S("60"), Some(S("400"))), r(K, "already", D(0), Some(D(1)))];
        for x in &regs {
            delete_reg_value(x.key, x.name);
        }
        write_reg_dword(K, "had", 7).unwrap();
        write_reg_dword(K, "already", 0).unwrap();
        write_reg_string(K, Some("word"), "250").unwrap();
        assert!(!is_on(&regs));
        set_regs(&regs, true).unwrap();
        assert!(is_on(&regs));
        // on twice does not take "on" for what was there before
        set_regs(&regs, true).unwrap();
        set_regs(&regs, false).unwrap();
        assert_eq!(read_reg_dword(K, "had"), Some(7));
        assert_eq!(read_reg_dword(K, "already"), Some(0), "it was so before, so it stays so");
        assert_eq!(read_reg_dword(K, "missing"), None);
        assert_eq!(read_reg_string(K, "word").as_deref(), Some("250"));
        for x in &regs {
            delete_reg_value(x.key, x.name);
        }
    }

    #[test]
    fn a_value_windows_guards_does_not_decide() {
        let regs = [r(K, "solid", D(1), None), m(K, "guarded", D(1), None)];
        write_reg_dword(K, "solid", 1).unwrap();
        assert!(is_on(&regs));
        delete_reg_value(K, "solid");
    }

    #[test]
    fn every_tweak_has_its_own_name_and_needs_something() {
        let mut ids: Vec<_> = TABLE.iter().map(|(id, _)| *id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), TABLE.len());
        assert!(TABLE.iter().all(|(_, regs)| regs.iter().any(|x| !x.maybe)));
    }
}

//! Native Windows shell replacement, 8-style Dock Styler & customization hub.
//!
//! Zero external patchers and zero admin rights required:
//! - Writes real MoonFiles Dock settings (`%APPDATA%\MoonFiles\settings.toml`)
//! - Optional Explorer replacement (`HKCU\...\Winlogon\Shell` -> `moonfiles-shellguard.exe`)
//! - Task Manager replacement (`taskMgrReplace` -> `Ctrl+Shift+Esc` opens MoonTask)
//! - Reversible HKCU & Win32 tweaks (classic context menu, Bing off, taskbar bloat, extensions, animations)

use crate::{family, tools::t};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const WINLOGON_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
const CLASSIC_MENU_KEY: &str = r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32";
const CLASSIC_MENU_PARENT: &str = r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}";
const GUARD_FILE: &str = "moonfiles-shellguard.exe";

#[cfg(test)]
pub const DOCK_STYLE_IDS: &[&str] = &[
    "floating_glass",
    "center_dock",
    "split_islands",
    "translucent_bar",
    "soft_pills",
    "classic_compact",
    "auto_minimal",
    "vertical_right",
];

/// The dock's plain switches: what Settings calls each, its key in MoonFiles' settings, and MoonFiles' own default.
const DOCK_SWITCHES: &[(&str, &str, bool)] = &[
    ("clockSeconds", "dock_clock_seconds", false),
    ("batteryLevel", "dock_battery_level", false),
    ("appBadges", "dock_app_badges", false),
    ("hoverPreviews", "dock_hover_previews", true),
    ("scrollVolume", "dock_scroll_volume", true),
    ("trayAllIcons", "dock_tray_all_icons", false),
    ("trayTwoRows", "dock_tray_two_rows", false),
    ("showDesktop", "dock_show_desktop", false),
    ("hidePlaces", "dock_hide_places", false),
    ("hideRecycleBin", "dock_hide_recycle_bin", false),
    ("hideDownloads", "dock_hide_downloads", false),
    ("allMonitors", "dock_all_monitors", true),
    ("pinsLeft", "dock_pins_left", false),
    ("thinWhenMaximized", "dock_thin_when_maximized", true),
    ("sideTall", "dock_side_tall", false),
    ("minimizeFlight", "dock_minimize_flight", false),
    ("lockIcons", "dock_lock_icons", false),
    ("startGrow", "dock_start_grow", true),
    ("performance", "dock_performance", false),
    ("leftCentre", "dock_left_centre", false),
    ("rightCentre", "dock_right_centre", false),
    ("handle", "dock_handle", false),
    ("onePiece", "dock_notch", false),
    // the rest of MoonFiles' own Dock page: one bar, one set of settings, whichever of the two programs is open
    ("reserve", "dock_reserve", true),
    ("autohideWindows", "dock_autohide_windows", false),
    ("thinOnHover", "dock_keep_thin_on_hover", false),
    ("compactWhenThin", "dock_compact_when_thin", false),
    ("backdropHideMaximized", "dock_backdrop_hide_maximized", false),
    ("barAppTheme", "dock_bar_app_theme", false),
    ("gapMenu", "dock_gap_menu", false),
    ("appMenu", "dock_app_menu", true),
    ("previewMiddleClose", "dock_preview_middle_close", false),
    ("showTaskManager", "dock_show_task_manager", false),
    ("moontask", "dock_moontask", false),
    ("startMainOnly", "dock_start_main_only", false),
    ("startRecommended", "dock_start_recommended", true),
    ("startAppOverview", "dock_start_app_overview", false),
    ("searchHypersearch", "dock_search_hypersearch", false),
    ("winSearch", "dock_win_search", false),
    ("switcherGlass", "dock_switcher_glass", true),
    ("switcherHoverSelects", "dock_switcher_hover_selects", false),
    ("volumeMixer", "dock_volume_mixer", false),
    ("volumePreviewSound", "dock_volume_preview_sound", false),
    ("ownNotifications", "dock_own_notifications", true),
    ("languageHint", "dock_language_hint", false),
    // (not a switch on the page: every look says it)
    ("sideSame", "dock_side_same", true),
    ("wearTheme", "dock_wear_theme", false),
    ("media", "dock_media", true),
    ("startNames", "dock_start_names", true),
    ("startBand", "dock_start_band", true),
    ("startPlates", "dock_start_plates", false),
    ("startHeadings", "dock_start_headings", true),
    ("startPhone", "dock_start_phone", true),
    ("panelCards", "dock_panel_cards", false),
    ("panelEdge", "dock_panel_edge", false),
    ("sliderThick", "dock_slider_thick", false),
    ("mediaCover", "dock_media_cover", false),
    ("calDense", "dock_cal_dense", false),
    ("calBar", "dock_cal_bar", false),
    ("clockLine", "dock_clock_line", false),
    ("clockPlate", "dock_clock_plate", false),
];

/// The dock's plain numbers: the name Settings calls them, MoonFiles' key, what it is unless chosen, the least and the most.
const DOCK_NUMBERS: &[(&str, &str, u32, u32, u32)] =
    &[("gap", "dock_left_centre_space", 48, 8, 64), ("float", "dock_float", 4, 0, 32), ("rim", "dock_rim", 0, 0, 100), ("startCols", "dock_start_cols", 6, 4, 8), ("startIcons", "dock_start_icons", 100, 75, 150), ("startHeight", "dock_start_height", 100, 60, 160),
      // (how the panels are made up and cut, a number for each choice; a corner of 255 is the dock's own)
      ("startLayout", "dock_start_layout", 0, 0, 4), ("startPlaces", "dock_start_places", 0, 0, 2), ("panelCorner", "dock_panel_corner", 255, 0, 255), ("panelForm", "dock_panel_form", 0, 0, 2), ("iconPlate", "dock_icon_plate", 0, 0, 3), ("trayCols", "dock_tray_cols", 6, 3, 8)];

/// ...and what is chosen out of a few words, the first unless chosen.
const DOCK_WORDS: &[(&str, &str, &[&str])] =
    &[("iconStyle", "dock_icon_style", &["own", "line", "mono"]), ("runningMark", "dock_running_mark", &["dot", "bar", "none"])];

/// The MoonFiles that first drew the capsules, the rim, the icons of one kind, the running mark and the handle...
const DOCK_SINCE: &str = "1.4.0-beta.5";
/// ...the one that first wore the theme, showed the playing song, let its Start panel be shaped and opened it when asked...
const DOCK_START_SINCE: &str = "1.4.0-beta.10";
/// ...the one whose Start panel first had the phone...
const DOCK_PHONE_SINCE: &str = "1.4.0-beta.11";
/// ...the one whose notch first unfolded into Start...
const DOCK_NOTCH_SINCE: &str = "1.4.0-beta.12";
/// ...and what of the above came with each. An older one leaves these lines of the file alone, so they are shown as it draws them: not at all.
const DOCK_NEWER: &[(&str, &[&str])] = &[
    (DOCK_NOTCH_SINCE, &["onePiece"]),
    (DOCK_PHONE_SINCE, &["startPhone"]),
    (DOCK_SINCE, &["startMoon", "rightCentre", "handle", "float", "rim", "iconStyle", "runningMark"]),
    (DOCK_START_SINCE, &["wearTheme", "media", "startNames", "startBand", "startPlates", "startCols", "startIcons", "startHeight", "startHeadings", "panelCards", "panelEdge", "sliderThick", "mediaCover", "calDense", "calBar", "clockLine", "clockPlate", "startLayout", "startPlaces", "panelCorner", "panelForm", "iconPlate", "trayCols"]),
];

/// The crescent, for `dock_start_icon`.
const START_MOON: &str = "moon";
const START_PICTURES: &[&str] = &["png", "svg", "ico", "jpg", "jpeg", "webp", "bmp", "gif"];

/// The value of `dock_start_icon` for what was chosen; none for a path that is no picture on this PC.
fn start_icon_value(v: &str) -> Option<String> {
    if v.is_empty() || v == START_MOON {
        return Some(format!("\"{v}\""));
    }
    let p = std::path::Path::new(v);
    let picture = p.extension().and_then(|e| e.to_str()).is_some_and(|e| START_PICTURES.contains(&e.to_ascii_lowercase().as_str()));
    // (forward slashes: nothing to escape in the file, and Windows takes them)
    (picture && p.is_file() && !v.contains(['"', '\n', '\r'])).then(|| format!("\"{}\"", v.replace('\\', "/")))
}

/// Whether the dock on this PC draws less than Settings knows. A MoonFiles that does not say its version is taken for a new one.
fn dock_lacks() -> Vec<&'static str> {
    lacks(&family::version_of("moonfiles"))
}
fn lacks(version: &str) -> Vec<&'static str> {
    DOCK_NEWER.iter().filter(|(since, _)| !version.is_empty() && crate::updater::newer(since, version)).flat_map(|(_, names)| names.iter().copied()).collect()
}

/// What an older dock does not draw, as it stands in a file that says nothing about it.
fn without_newer(plain: &mut std::collections::BTreeMap<String, serde_json::Value>, lacks: &[&str]) {
    for &(name, _, default) in DOCK_SWITCHES.iter().filter(|s| lacks.contains(&s.0)) {
        // (the song and the greeting are there unless switched off, but not on a dock that has none)
        plain.insert(name.into(), (default && !matches!(name, "media" | "startBand")).into());
    }
    for &(name, _, default, ..) in DOCK_NUMBERS.iter().filter(|s| lacks.contains(&s.0)) {
        plain.insert(name.into(), default.into());
    }
    for &(name, _, words) in DOCK_WORDS.iter().filter(|s| lacks.contains(&s.0)) {
        plain.insert(name.into(), words[0].into());
    }
}

/// The buttons the dock's right island may have (MoonFiles' `status_order`).
const DOCK_STATUS: &[&str] = &["eject", "security", "language", "ime-mode", "network", "volume", "battery"];

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockSettings {
    pub enabled: bool,
    pub position: String,
    pub size: String,
    pub autohide: bool,
    pub autohide_slide: bool,
    pub backdrop_always: bool,
    pub maximized_backdrop: String,
    pub corner_radius: u32,
    pub opaque: bool,
    pub opacity: u32,
    pub adaptive_tone: bool,
    pub magnify: String,
    pub hyperisland: bool,
    pub labels: bool,
    pub window_titles: bool,
    pub apps_left: bool,
    pub search: String,
    pub tray_compact: bool,
    pub icon_shadow: bool,
    pub lively: bool,
    pub running_divider: bool,
    pub own_start: bool,
    pub own_control_centre: bool,
    pub own_calendar: bool,
    pub active_style: String,
    pub config_exists: bool,
    /// Its size in percent (50–150); `size` is the old name of the same setting.
    pub size_pct: u32,
    /// Its own colour as #rrggbb, or empty.
    pub tint: String,
    /// The buttons that are not on its right island.
    pub status_hidden: Vec<String>,
    /// What Start wears: nothing for the four squares, `moon`, or a picture's path.
    pub start_icon: String,
    /// `DOCK_SWITCHES`, `DOCK_NUMBERS` and `DOCK_WORDS`, by the name Settings calls them.
    #[serde(flatten)]
    pub plain: std::collections::BTreeMap<String, serde_json::Value>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DockPatch {
    pub enabled: Option<bool>,
    pub position: Option<String>,
    pub size: Option<String>,
    pub autohide: Option<bool>,
    pub autohide_slide: Option<bool>,
    pub backdrop_always: Option<bool>,
    pub maximized_backdrop: Option<String>,
    pub corner_radius: Option<u32>,
    pub opaque: Option<bool>,
    pub opacity: Option<u32>,
    pub adaptive_tone: Option<bool>,
    pub magnify: Option<String>,
    pub hyperisland: Option<bool>,
    pub labels: Option<bool>,
    pub window_titles: Option<bool>,
    pub apps_left: Option<bool>,
    pub search: Option<String>,
    pub tray_compact: Option<bool>,
    pub icon_shadow: Option<bool>,
    pub lively: Option<bool>,
    pub running_divider: Option<bool>,
    pub own_start: Option<bool>,
    pub own_control_centre: Option<bool>,
    pub own_calendar: Option<bool>,
    pub size_pct: Option<u32>,
    pub tint: Option<String>,
    pub status_hidden: Option<Vec<String>>,
    pub start_icon: Option<String>,
    /// The plain ones (`DOCK_SWITCHES`, `DOCK_NUMBERS`, `DOCK_WORDS`); a name it does not know is left alone.
    #[serde(flatten)]
    pub rest: std::collections::BTreeMap<String, serde_json::Value>,
}

/// What the dock's glass is made of on this PC, for a preview that shows what will be there (src/settings/docklooks.ts `dockFill`).
#[derive(Clone, Debug, Serialize)]
pub struct DockGlass {
    pub dark: bool,
    /// The stone of FoolMoon's own glass while MoonFiles wears it; empty for the dock's own.
    pub stone: String,
}

/// As MoonFiles decides it (its foolmoon_bridge.rs `wear_glass`).
fn dock_glass() -> DockGlass {
    let text = moonfiles_settings_path().and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let worn = parse_toml_bool(&text, "follow_foolmoon", true)
        .then(|| foolmoon_core::Theme::load_for("moonfiles").or_else(foolmoon_core::Theme::load_shared))
        .flatten()
        .map(|t| t.choice.resolve())
        .filter(|l| l.material.liquid() && l.finish.clear > 0.02);
    match worn {
        Some(l) => DockGlass { dark: !l.tokens.light, stone: format!("#{:06x}", l.glass.tint.0 >> 8) },
        None => DockGlass { dark: read_reg_dword(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "SystemUsesLightTheme") == Some(0), stone: String::new() },
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WinShellStatus {
    pub moonfiles_installed: bool,
    /// What the MoonFiles on this PC is too old to draw (`DOCK_NEWER`).
    pub dock_lacks: Vec<&'static str>,
    pub dock_glass: DockGlass,
    pub moontask_installed: bool,
    pub shell_guard_available: bool,
    pub shell_guard_enabled: bool,
    pub explorer_is_shell: bool,
    pub has_shell_app_runtime: bool,
    pub task_mgr_replace: bool,
    pub dock: DockSettings,
    pub tweaks: std::collections::BTreeMap<String, bool>,
}

fn moonfiles_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("FoolMoon")
        .join("MoonFiles")
}

/// The pipe `moonfiles.exe --dock` answers in this Windows session. The dock puts the session's number into the name from the second
/// one on (rf-win's single_instance.rs), and after signing out and in again a PC with one user is in the second.
pub fn dock_pipe_name() -> String {
    // a try-out has a dock of its own
    #[cfg(debug_assertions)]
    if let Ok(p) = std::env::var("FOOLMOON_DOCK_PIPE") {
        return p;
    }
    let mut session = 0;
    let _ = unsafe { windows::Win32::System::RemoteDesktop::ProcessIdToSessionId(std::process::id(), &mut session) };
    dock_pipe_in(&std::env::var("USERNAME").unwrap_or_else(|_| "user".into()), session)
}

fn dock_pipe_in(user: &str, session: u32) -> String {
    let session = if session > 1 { format!("-s{session}") } else { String::new() };
    format!(r"\\.\pipe\moonfiles-dock-{user}{session}")
}

/// Opens Start, or closes it when it is open: the dock's own where it runs and answers to this, else the launcher; Windows' only where it
/// was left to Windows (combos.rs).
#[cfg_attr(test, allow(dead_code))]
pub fn open_start() {
    if !dock_lacks().contains(&"startCols") && send_dock_pipe("start") {
        return;
    }
    if crate::combos::start_shut() { crate::winkey::toggle() } else { crate::winkey::tap_win() }
}

/// A dock that hangs must not hang the launcher, so the write gives up after 400 ms.
pub(crate) fn send_dock_pipe(cmd: &str) -> bool {
    foolmoon_core::pipe::tell(&dock_pipe_name(), cmd, std::time::Duration::from_millis(400)).is_ok()
}

/// Starts, reloads, restarts (when changing edge), or stops the standalone `moonfiles.exe --dock` process directly.
fn sync_dock_process(wanted: bool, restart: bool) {
    if wanted {
        if send_dock_pipe(if restart { "restart" } else { "reload" }) {
            return;
        }
        let exe = moonfiles_dir().join("moonfiles.exe");
        if exe.is_file() {
            use std::os::windows::process::CommandExt;
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            let _ = std::process::Command::new(exe)
                .arg("--dock")
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP)
                .spawn();
        }
    } else {
        let _ = send_dock_pipe("stop");
    }
}

fn guard_path() -> Option<PathBuf> {
    let p = moonfiles_dir().join(GUARD_FILE);
    p.is_file().then_some(p)
}

fn moonfiles_settings_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("MoonFiles").join("settings.toml"))
}

fn has_shell_app_runtime() -> bool {
    let root = std::env::var_os("SystemRoot")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join("ShellAppRuntime.exe").is_file()
}

pub fn is_our_shell_value(value: &str) -> bool {
    value.to_ascii_lowercase().contains(&GUARD_FILE.to_ascii_lowercase())
}

pub fn read_reg_string(subkey: &str, name: &str) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let mut buf = [0u16; 512];
    let mut size = (buf.len() * 2) as u32;
    let res = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(subkey),
            &HSTRING::from(name),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut _),
            Some(&mut size),
        )
    };
    res.is_ok().then(|| {
        let len = (size as usize / 2).saturating_sub(1);
        String::from_utf16_lossy(&buf[..len])
    })
}

pub fn read_reg_dword(subkey: &str, name: &str) -> Option<u32> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
    let mut val = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    let res = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            &HSTRING::from(subkey),
            &HSTRING::from(name),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut val as *mut u32 as *mut _),
            Some(&mut size),
        )
    };
    res.is_ok().then_some(val)
}

fn reg_key_exists(subkey: &str) -> bool {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_READ};
    let mut hkey = HKEY::default();
    let res = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(subkey), None, KEY_READ, &mut hkey) };
    if res.is_ok() {
        unsafe {
            let _ = RegCloseKey(hkey);
        }
        true
    } else {
        false
    }
}

pub fn write_reg_string(subkey: &str, name: Option<&str>, value: &str) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ};
    let mut hkey = HKEY::default();
    let open = unsafe {
        RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(subkey), None, None, REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut hkey, None)
    };
    if open.is_err() {
        return Err(t("Kayıt defteri anahtarı açılamadı.", "Could not open registry key."));
    }
    let wide: Vec<u16> = value.encode_utf16().chain(Some(0)).collect();
    let bytes = unsafe { std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2) };
    let val_name = name.map(HSTRING::from);
    let set = unsafe {
        match val_name {
            Some(ref n) => RegSetValueExW(hkey, n, None, REG_SZ, Some(bytes)),
            None => RegSetValueExW(hkey, None, None, REG_SZ, Some(bytes)),
        }
    };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if set.is_err() { Err(t("Ayar yazılamadı.", "Could not write setting.")) } else { Ok(()) }
}

pub fn write_reg_dword(subkey: &str, name: &str, value: u32) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE};
    let mut hkey = HKEY::default();
    let open = unsafe {
        RegCreateKeyExW(HKEY_CURRENT_USER, &HSTRING::from(subkey), None, None, REG_OPTION_NON_VOLATILE, KEY_WRITE, None, &mut hkey, None)
    };
    if open.is_err() {
        return Err(t("Kayıt defteri anahtarı açılamadı.", "Could not open registry key."));
    }
    let bytes = value.to_le_bytes();
    let set = unsafe { RegSetValueExW(hkey, &HSTRING::from(name), None, REG_DWORD, Some(&bytes)) };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if set.is_err() { Err(t("Ayar yazılamadı.", "Could not write setting.")) } else { Ok(()) }
}

pub fn delete_reg_value(subkey: &str, name: &str) {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegCloseKey, RegDeleteValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE};
    let mut hkey = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(subkey), None, KEY_WRITE, &mut hkey) }.is_ok() {
        unsafe {
            let _ = RegDeleteValueW(hkey, &HSTRING::from(name));
            let _ = RegCloseKey(hkey);
        }
    }
}

fn delete_reg_key(subkey: &str) {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegDeleteKeyW, HKEY_CURRENT_USER};
    unsafe {
        let _ = RegDeleteKeyW(HKEY_CURRENT_USER, &HSTRING::from(subkey));
    }
}

fn explorer_is_shell() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{GetShellWindow, GetWindowThreadProcessId, IsWindowVisible};
    unsafe {
        let hwnd = GetShellWindow();
        if hwnd.0.is_null() || !IsWindowVisible(hwnd).as_bool() {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let Ok(process) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        let named = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(process);
        named && Path::new(&String::from_utf16_lossy(&buf[..len as usize])).file_name().is_some_and(|n| n.eq_ignore_ascii_case("explorer.exe"))
    }
}

fn get_client_animations() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
    let mut on: i32 = 1;
    let ok = unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some(&mut on as *mut i32 as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    if ok.is_ok() { on != 0 } else { true }
}

fn set_client_animations(on: bool) -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETCLIENTAREAANIMATION};
    let val = usize::from(on);
    let ok = unsafe { SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, Some(val as *mut _), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) };
    if ok.is_ok() { Ok(()) } else { Err(t("Animasyon ayarı uygulanamadı.", "Could not apply animation setting.")) }
}

fn notify_shell_assoc() {
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

/* ---------- pure TOML helpers for MoonFiles settings.toml ---------- */

/// Where the settings outside every table stand: for each its first and last line, and the line of the first table (or how many lines
/// there are). A value may run over many lines and hold lists of its own, whose lines start with a bracket as a table's name does.
fn top_level(lines: &[&str]) -> (Vec<(usize, usize)>, usize) {
    let mut keys = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let tr = lines[i].trim();
        if tr.starts_with('[') {
            return (keys, i);
        }
        let from = i;
        if !tr.is_empty() && !tr.starts_with('#') && tr.contains('=') {
            let (mut depth, mut long) = (0, None);
            loop {
                inside(lines[i], &mut depth, &mut long);
                if (depth <= 0 && long.is_none()) || i + 1 >= lines.len() {
                    break;
                }
                i += 1;
            }
            keys.push((from, i));
        }
        i += 1;
    }
    (keys, lines.len())
}

/// Goes along one line: how many brackets are open after it, and which text over several lines it ends in. What is written in quotes
/// or behind a # opens nothing.
fn inside(line: &str, depth: &mut i32, long: &mut Option<&'static str>) {
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        if let Some(q) = *long {
            let Some(end) = rest.find(q) else { return };
            rest = &rest[end + 3..];
            *long = None;
            continue;
        }
        if let Some(q) = ["\"\"\"", "'''"].into_iter().find(|q| rest.starts_with(q)) {
            *long = Some(q);
            rest = &rest[3..];
            continue;
        }
        rest = &rest[c.len_utf8()..];
        match c {
            '#' => return,
            '[' | '{' => *depth += 1,
            ']' | '}' => *depth -= 1,
            '"' | '\'' => {
                let mut held = false;
                let end = rest.char_indices().find(|&(_, x)| {
                    let done = x == c && !held;
                    held = c == '"' && x == '\\' && !held;
                    done
                });
                rest = end.map_or("", |(at, _)| &rest[at + 1..]);
            }
            _ => {}
        }
    }
}

fn key_of(line: &str) -> Option<&str> {
    line.split_once('=').map(|(k, _)| k.trim())
}

pub fn parse_toml_value<'a>(content: &'a str, key: &str) -> Option<&'a str> {
    let lines: Vec<&str> = content.lines().collect();
    let (from, _) = top_level(&lines).0.into_iter().find(|&(from, _)| key_of(lines[from]) == Some(key))?;
    let v = lines[from].split_once('=')?.1.trim();
    // a # inside quotes is a colour, not a comment
    if let Some(end) = v.strip_prefix('"').and_then(|r| r.find('"')) {
        return Some(&v[..end + 2]);
    }
    Some(v.split('#').next().unwrap_or(v).trim())
}

pub fn parse_toml_bool(content: &str, key: &str, default: bool) -> bool {
    match parse_toml_value(content, key) {
        Some("true") => true,
        Some("false") => false,
        _ => default,
    }
}

pub fn parse_toml_str(content: &str, key: &str, default: &str) -> String {
    match parse_toml_value(content, key) {
        Some(v) => v.trim_matches('"').to_string(),
        None => default.to_string(),
    }
}

pub fn parse_toml_u32(content: &str, key: &str, default: u32) -> u32 {
    parse_toml_value(content, key).and_then(|v| v.parse::<u32>().ok()).unwrap_or(default)
}

pub fn upsert_toml_value(content: &str, key: &str, value_literal: &str) -> String {
    let eol = if content.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<&str> = content.split('\n').map(|l| l.trim_end_matches('\r')).collect();
    let (keys, first_table) = top_level(&lines);
    let new = format!("{key} = {value_literal}");
    match keys.into_iter().find(|&(from, _)| key_of(lines[from]) == Some(key)) {
        // (a list written over several lines goes as a whole)
        Some((from, to)) => {
            lines.splice(from..=to, [new.as_str()]);
        }
        None => lines.insert(first_table, &new),
    }
    lines.join(eol)
}

/// The words of a list, written on one line or on several.
fn parse_toml_list(text: &str, key: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let Some((from, to)) = top_level(&lines).0.into_iter().find(|&(from, _)| key_of(lines[from]) == Some(key)) else { return Vec::new() };
    lines[from..=to].join("\n").split('"').skip(1).step_by(2).map(str::to_string).collect()
}

/// What a patch says about the plain numbers and words, as MoonFiles writes them.
fn plain_pairs(rest: &std::collections::BTreeMap<String, serde_json::Value>) -> Vec<(&'static str, String)> {
    let numbers = DOCK_NUMBERS.iter().filter_map(|&(name, key, _, min, max)| Some((key, rest.get(name)?.as_u64()?.clamp(min as u64, max as u64).to_string())));
    let words = DOCK_WORDS.iter().filter_map(|&(name, key, words)| {
        let v = rest.get(name)?.as_str()?;
        words.contains(&v).then(|| (key, format!("\"{v}\"")))
    });
    numbers.chain(words).collect()
}

/// Returns the TOML key/value pairs for one of the 8 built-in taskbar/dock presets.
pub fn dock_style_pairs(style_id: &str) -> Option<Vec<(&'static str, &'static str)>> {
    let pairs = match style_id {
        "floating_glass" => vec![
            ("dock_enabled", "true"),
            ("dock_position", "\"bottom\""),
            ("dock_backdrop_always", "false"),
            ("dock_corner_radius", "22"),
            ("dock_opaque", "false"),
            ("dock_opacity", "58"),
            ("dock_magnify", "\"subtle\""),
            ("dock_hyperisland", "true"),
            ("dock_autohide", "false"),
            ("dock_labels", "false"),
            ("dock_window_titles", "false"),
            ("dock_apps_left", "false"),
            ("dock_search", "\"icon\""),
            ("dock_icon_shadow", "true"),
            ("dock_adaptive_tone", "true"),
        ],
        "center_dock" => vec![
            ("dock_enabled", "true"),
            ("dock_position", "\"bottom\""),
            ("dock_backdrop_always", "false"),
            ("dock_corner_radius", "20"),
            ("dock_opaque", "false"),
            ("dock_opacity", "68"),
            ("dock_magnify", "\"full\""),
            ("dock_hyperisland", "true"),
            ("dock_autohide", "false"),
            ("dock_labels", "false"),
            ("dock_window_titles", "false"),
            ("dock_apps_left", "false"),
            ("dock_search", "\"icon\""),
            ("dock_icon_shadow", "true"),
            ("dock_lively", "true"),
            ("dock_minimize_flight", "true"),
        ],
        "split_islands" => vec![
            ("dock_enabled", "true"),
            ("dock_position", "\"bottom\""),
            ("dock_backdrop_always", "false"),
            ("dock_corner_radius", "18"),
            ("dock_opaque", "false"),
            ("dock_opacity", "70"),
            ("dock_magnify", "\"subtle\""),
            ("dock_hyperisland", "true"),
            ("dock_autohide", "false"),
            ("dock_labels", "false"),
            ("dock_apps_left", "false"),
            ("dock_left_centre", "false"),
            ("dock_running_divider", "true"),
            ("dock_search", "\"field\""),
        ],
        "translucent_bar" => vec![
            ("dock_enabled", "true"),
            ("dock_position", "\"bottom\""),
            ("dock_backdrop_always", "true"),
            ("dock_maximized_backdrop", "\"blur\""),
            ("dock_corner_radius", "0"),
            ("dock_opaque", "false"),
            ("dock_opacity", "38"),
            ("dock_magnify", "\"highlight\""),
            ("dock_hyperisland", "false"),
            ("dock_autohide", "false"),
            ("dock_labels", "false"),
            ("dock_apps_left", "false"),
            ("dock_adaptive_tone", "true"),
            ("dock_search", "\"icon\""),
        ],
        "soft_pills" => vec![
            ("dock_enabled", "true"),
            ("dock_position", "\"bottom\""),
            ("dock_backdrop_always", "false"),
            ("dock_corner_radius", "26"),
            ("dock_opaque", "false"),
            ("dock_opacity", "78"),
            ("dock_magnify", "\"subtle\""),
            ("dock_hyperisland", "true"),
            ("dock_autohide", "false"),
            ("dock_labels", "false"),
            ("dock_apps_left", "false"),
            ("dock_lively", "true"),
            ("dock_search", "\"icon\""),
        ],
        "classic_compact" => vec![
            ("dock_enabled", "true"),
            ("dock_position", "\"bottom\""),
            ("dock_size", "\"small\""),
            ("dock_backdrop_always", "true"),
            ("dock_maximized_backdrop", "\"solid\""),
            ("dock_corner_radius", "8"),
            ("dock_opaque", "true"),
            ("dock_opacity", "100"),
            ("dock_magnify", "\"highlight\""),
            ("dock_hyperisland", "false"),
            ("dock_autohide", "false"),
            ("dock_labels", "true"),
            ("dock_window_titles", "true"),
            ("dock_apps_left", "true"),
            ("dock_search", "\"field\""),
        ],
        "auto_minimal" => vec![
            ("dock_enabled", "true"),
            ("dock_position", "\"bottom\""),
            ("dock_size", "\"small\""),
            ("dock_backdrop_always", "false"),
            ("dock_corner_radius", "16"),
            ("dock_opaque", "false"),
            ("dock_opacity", "52"),
            ("dock_magnify", "\"subtle\""),
            ("dock_hyperisland", "true"),
            ("dock_autohide", "true"),
            ("dock_autohide_slide", "true"),
            ("dock_thin_when_maximized", "true"),
            ("dock_compact_when_thin", "true"),
            ("dock_labels", "false"),
            ("dock_search", "\"hidden\""),
        ],
        "vertical_right" => vec![
            ("dock_enabled", "true"),
            ("dock_position", "\"right\""),
            ("dock_backdrop_always", "false"),
            ("dock_corner_radius", "18"),
            ("dock_opaque", "false"),
            ("dock_opacity", "66"),
            ("dock_magnify", "\"subtle\""),
            ("dock_side_tall", "true"),
            ("dock_autohide", "false"),
            ("dock_labels", "false"),
            ("dock_search", "\"icon\""),
        ],
        _ => return None,
    };
    Some(pairs)
}

/// A style with all that would draw over it put aside, as the looks in Settings are (docklooks.ts `IN_FULL`).
fn style_in_full(style_id: &str) -> Option<Vec<(&'static str, String)>> {
    let mut pairs = dock_style_pairs(style_id)?;
    let bar = pairs.contains(&("dock_backdrop_always", "true"));
    for (k, v) in [
        ("dock_performance", "false"),
        ("dock_bar_app_theme", "false"),
        ("dock_backdrop_hide_maximized", "false"),
        ("dock_side_same", "true"),
        ("dock_tint", "\"\""),
        ("dock_thin_when_maximized", if bar { "true" } else { "false" }),
        ("dock_maximized_backdrop", if bar { "\"merge_bar\"" } else { "\"off\"" }),
    ] {
        if !pairs.iter().any(|p| p.0 == k) {
            pairs.push((k, v));
        }
    }
    // one bar is drawn only in room kept for it
    if bar {
        pairs.push(("dock_reserve", "true"));
    }
    Some(pairs.into_iter().map(|(k, v)| (k, v.to_string())).collect())
}

fn detect_style(d: &DockSettings) -> String {
    if d.position == "right" {
        return "vertical_right".into();
    }
    if d.autohide && d.search == "hidden" && d.corner_radius == 16 {
        return "auto_minimal".into();
    }
    if d.opaque && d.apps_left && d.labels {
        return "classic_compact".into();
    }
    if d.backdrop_always && !d.opaque && d.corner_radius == 0 {
        return "translucent_bar".into();
    }
    if !d.backdrop_always && d.corner_radius >= 25 {
        return "soft_pills".into();
    }
    if !d.backdrop_always && d.magnify == "full" && d.corner_radius == 20 {
        return "center_dock".into();
    }
    if !d.backdrop_always && d.search == "field" && d.running_divider {
        return "split_islands".into();
    }
    if !d.backdrop_always && d.corner_radius == 22 && d.opacity <= 62 {
        return "floating_glass".into();
    }
    String::new()
}

/// `dock_size` as MoonFiles writes it: one of four names, or a number (1.25 is 125 %).
fn size_pct(text: &str) -> u32 {
    let v = parse_toml_str(text, "dock_size", "small");
    let pct = match v.as_str() {
        "small" => 85.0,
        "medium" => 100.0,
        "large" => 120.0,
        "xlarge" => 140.0,
        n => n.parse::<f64>().map_or(85.0, |f| f * 100.0),
    };
    pct.clamp(50.0, 150.0).round() as u32
}

/// A colour as #rrggbb, or nothing for anything else.
fn tint_hex(v: &str) -> String {
    let t = v.trim().trim_start_matches('#').to_ascii_lowercase();
    if t.len() == 6 && t.bytes().all(|b| b.is_ascii_hexdigit()) { format!("#{t}") } else { String::new() }
}

fn read_dock() -> DockSettings {
    let path = moonfiles_settings_path();
    let exists = path.as_ref().is_some_and(|p| p.is_file());
    let text = path.and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    let mut d = DockSettings {
        enabled: parse_toml_bool(&text, "dock_enabled", false),
        position: parse_toml_str(&text, "dock_position", "bottom"),
        size: parse_toml_str(&text, "dock_size", "small"),
        autohide: parse_toml_bool(&text, "dock_autohide", false),
        autohide_slide: parse_toml_bool(&text, "dock_autohide_slide", false),
        backdrop_always: parse_toml_bool(&text, "dock_backdrop_always", false),
        maximized_backdrop: parse_toml_str(&text, "dock_maximized_backdrop", "off"),
        corner_radius: parse_toml_u32(&text, "dock_corner_radius", 24).clamp(0, 32),
        opaque: parse_toml_bool(&text, "dock_opaque", false),
        opacity: parse_toml_u32(&text, "dock_opacity", 50).clamp(20, 100),
        adaptive_tone: parse_toml_bool(&text, "dock_adaptive_tone", true),
        magnify: parse_toml_str(&text, "dock_magnify", "full"),
        hyperisland: parse_toml_bool(&text, "dock_hyperisland", false),
        labels: parse_toml_bool(&text, "dock_labels", false),
        window_titles: parse_toml_bool(&text, "dock_window_titles", false),
        apps_left: parse_toml_bool(&text, "dock_apps_left", false),
        search: parse_toml_str(&text, "dock_search", "field"),
        tray_compact: parse_toml_bool(&text, "dock_tray_compact", false),
        icon_shadow: parse_toml_bool(&text, "dock_icon_shadow", false),
        lively: parse_toml_bool(&text, "dock_lively", false),
        running_divider: parse_toml_bool(&text, "dock_running_divider", false),
        own_start: parse_toml_bool(&text, "dock_own_start", true),
        own_control_centre: parse_toml_bool(&text, "dock_own_control_centre", true),
        own_calendar: parse_toml_bool(&text, "dock_own_calendar", true),
        active_style: String::new(),
        config_exists: exists,
        size_pct: size_pct(&text),
        tint: tint_hex(&parse_toml_str(&text, "dock_tint", "")),
        // (MoonFiles writes a path between single quotes, where a backslash is a backslash)
        start_icon: parse_toml_str(&text, "dock_start_icon", "").trim_matches('\'').replace("\\\\", "\\"),
        status_hidden: parse_toml_list(&text, "dock_status_hidden").into_iter().filter(|s| DOCK_STATUS.contains(&s.as_str())).collect(),
        plain: DOCK_SWITCHES
            .iter()
            .map(|&(name, key, default)| (name.to_string(), parse_toml_bool(&text, key, default).into()))
            .chain(DOCK_NUMBERS.iter().map(|&(name, key, default, min, max)| (name.to_string(), parse_toml_u32(&text, key, default).clamp(min, max).into())))
            .chain(DOCK_WORDS.iter().map(|&(name, key, words)| {
                let v = parse_toml_str(&text, key, words[0]);
                (name.to_string(), if words.contains(&v.as_str()) { v } else { words[0].into() }.into())
            }))
            .collect(),
    };
    let lacks = dock_lacks();
    if !lacks.is_empty() {
        without_newer(&mut d.plain, &lacks);
        if d.start_icon == START_MOON && lacks.contains(&"startMoon") {
            d.start_icon.clear();
        }
    }
    d.active_style = detect_style(&d);
    d
}

/// MoonFiles' own lock around its settings: every process of it reads, changes and writes the file under this one (`FileLock` in its
/// settings_merge.rs), and so does the launcher, or one of the two would undo the other.
struct SettingsLock(windows::Win32::Foundation::HANDLE);
impl SettingsLock {
    fn take(path: &std::path::Path) -> Option<SettingsLock> {
        use windows::Win32::Foundation::{CloseHandle, WAIT_ABANDONED, WAIT_OBJECT_0};
        use windows::Win32::System::Threading::{CreateMutexW, WaitForSingleObject};
        let h = unsafe { CreateMutexW(None, false, &windows::core::HSTRING::from(lock_name(path))) }.ok()?;
        let got = unsafe { WaitForSingleObject(h, 3_000) };
        if got == WAIT_OBJECT_0 || got == WAIT_ABANDONED {
            return Some(SettingsLock(h));
        }
        let _ = unsafe { CloseHandle(h) };
        None
    }
}
impl Drop for SettingsLock {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::Threading::ReleaseMutex(self.0);
            let _ = windows::Win32::Foundation::CloseHandle(self.0);
        }
    }
}
fn lock_name(path: &std::path::Path) -> String {
    let h = path.to_string_lossy().to_lowercase().bytes().fold(0x811c_9dc5u32, |h, b| (h ^ u32::from(b)).wrapping_mul(0x0100_0193));
    format!("Local\\moonfiles-settings-{h:08x}")
}

fn write_dock_pairs(pairs: &[(&str, String)]) -> Result<(), String> {
    let path = moonfiles_settings_path().ok_or_else(|| t("Ayar klasörü bulunamadı.", "Config folder not found."))?;
    write_pairs(&path, pairs)
}

fn write_pairs(path: &std::path::Path, pairs: &[(&str, String)]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let _lock = SettingsLock::take(path);
    // a file that is there and cannot be read now is not an empty one: all else in it would be gone
    let old = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.to_string()),
    };
    let text = pairs.iter().fold(old.clone(), |text, (k, v)| upsert_toml_value(&text, k, v));
    if text == old {
        return Ok(());
    }
    // beside it first: whoever reads meanwhile sees the old file or the new one, never half of one
    let new = path.with_extension(format!("toml.{}.fm.tmp", std::process::id()));
    std::fs::write(&new, text).and_then(|_| std::fs::rename(&new, path)).map_err(|e| {
        let _ = std::fs::remove_file(&new);
        e.to_string()
    })
}

/// Tells Settings when MoonFiles' settings file was written, by MoonFiles itself or by hand: the page shows what is so.
pub fn watch(app: tauri::AppHandle) {
    use tauri::Emitter;
    // (only where MoonFiles is: its folder is not made for it)
    let Some(dir) = moonfiles_settings_path().and_then(|p| p.parent().map(Path::to_path_buf)).filter(|d| d.is_dir()) else { return };
    match foolmoon_core::shared::watch_in(&dir, &["settings.toml"], move |_| drop(app.emit("winshell-file", ()))) {
        Ok(w) => std::mem::forget(w), // for as long as FoolMoon runs
        Err(e) => crate::logs::write("foolmoon", &format!("the bar's settings are not watched: {e}")),
    }
}

/// The dock that wrote down that it hid Windows' taskbar (MoonFiles' `shell-state.json`), when that still stands.
fn hid_taskbar(state: &str) -> Option<u32> {
    serde_json::from_str::<serde_json::Value>(state).ok()?["hidden_taskbar"]["host_pid"].as_u64().and_then(|p| u32::try_from(p).ok()).filter(|p| *p != 0)
}

/// Windows' taskbar is hidden while MoonFiles' stands in for it. When the dock dies its guard shows Windows' again, and when the guard
/// dies the dock starts another; with both gone at once nobody did, and the screen stayed without a taskbar. So FoolMoon looks now and
/// then (one window, unless it is hidden) and starts a guard for the dock that is gone: it puts back everything that dock changed.
pub fn mind_taskbar() {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsWindowVisible};
    let _ = std::thread::Builder::new().name("foolmoon-taskbar".into()).spawn(|| {
        let mut gone = None;
        loop {
            std::thread::sleep(std::time::Duration::from_secs(5));
            let hidden = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.is_ok_and(|h| !unsafe { IsWindowVisible(h) }.as_bool());
            let Some(dir) = hidden.then(moonfiles_settings_path).flatten().and_then(|p| p.parent().map(Path::to_path_buf)) else {
                gone = None;
                continue;
            };
            let host = std::fs::read_to_string(dir.join("shell-state.json")).ok().and_then(|s| hid_taskbar(&s));
            let lost = host.filter(|pid| !crate::procs::exe_path(*pid).is_some_and(|e| e.to_ascii_lowercase().ends_with("moonfiles.exe")) && !crate::procs::processes().iter().any(|p| p.exe.eq_ignore_ascii_case(GUARD_FILE)));
            // seen twice: one that is being updated or started again is there by then
            if lost.is_some() && lost == gone {
                if let (Some(guard), Some(pid)) = (guard_path(), lost) {
                    crate::logs::write("foolmoon", "MoonFiles' taskbar and its guard are both gone: Windows' is shown again");
                    let _ = std::process::Command::new(guard).args(["--beside-guard", &pid.to_string(), "--state-dir"]).arg(&dir).spawn();
                }
            }
            gone = lost;
        }
    });
}

/// Whether the dock stands in for the taskbar.
pub fn dock_on() -> bool {
    read_dock().enabled
}

fn read_tweaks() -> std::collections::BTreeMap<String, bool> {
    let mut m = crate::tweaks::states();
    m.insert("classicContextMenu".into(), reg_key_exists(CLASSIC_MENU_KEY));
    m.insert("fastAnimations".into(), !get_client_animations());
    m
}

pub fn status() -> WinShellStatus {
    let shell_val = read_reg_string(WINLOGON_KEY, "Shell").unwrap_or_default();
    WinShellStatus {
        moonfiles_installed: moonfiles_dir().join("moonfiles.exe").is_file() || foolmoon_core::apps::find("moonfiles").is_some(),
        dock_lacks: dock_lacks(),
        dock_glass: dock_glass(),
        moontask_installed: family::has_app("moontask"),
        shell_guard_available: guard_path().is_some(),
        shell_guard_enabled: is_our_shell_value(&shell_val),
        explorer_is_shell: explorer_is_shell(),
        has_shell_app_runtime: has_shell_app_runtime(),
        task_mgr_replace: foolmoon_core::shared::flag("taskMgrReplace").unwrap_or(false),
        dock: read_dock(),
        tweaks: read_tweaks(),
    }
}

fn apply_tweak(name: &str, on: bool) -> Result<(), String> {
    match name {
        "classicContextMenu" => {
            if on {
                write_reg_string(CLASSIC_MENU_KEY, None, "")?;
            } else {
                delete_reg_key(CLASSIC_MENU_KEY);
                delete_reg_key(CLASSIC_MENU_PARENT);
            }
            Ok(())
        }
        "fastAnimations" => set_client_animations(!on),
        _ => {
            let r = crate::tweaks::set(name, on).unwrap_or_else(|| Err(t("Bilinmeyen ayar.", "Unknown tweak.")));
            if name == "showFileExtensions" || name == "showHidden" {
                notify_shell_assoc();
            }
            r
        }
    }
}

fn bool_lit(v: bool) -> String {
    if v { "true" } else { "false" }.into()
}

/* ---------- Tauri commands ---------- */

#[tauri::command]
pub async fn winshell_status() -> Result<WinShellStatus, String> {
    tauri::async_runtime::spawn_blocking(|| Ok(status()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn winshell_set_dock(patch: DockPatch) -> Result<WinShellStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let prev_pos = read_dock().position;
        let mut pairs: Vec<(&str, String)> = Vec::new();
        if let Some(v) = patch.enabled { pairs.push(("dock_enabled", bool_lit(v))); }
        let pos_changed = patch.position.as_deref().is_some_and(|p| p != prev_pos);
        if let Some(pos) = patch.position {
            let norm = if pos == "right" { "right" } else { "bottom" };
            pairs.push(("dock_position", format!("\"{norm}\"")));
        }
        if let Some(sz) = patch.size {
            let norm = match sz.as_str() { "medium" => "medium", "large" => "large", _ => "small" };
            pairs.push(("dock_size", format!("\"{norm}\"")));
        }
        if let Some(v) = patch.autohide { pairs.push(("dock_autohide", bool_lit(v))); }
        if let Some(v) = patch.autohide_slide { pairs.push(("dock_autohide_slide", bool_lit(v))); }
        if let Some(v) = patch.backdrop_always { pairs.push(("dock_backdrop_always", bool_lit(v))); }
        if let Some(mb) = patch.maximized_backdrop {
            let norm = match mb.as_str() { "off" => "off", "blur" => "blur", "solid" => "solid", _ => "merge_bar" };
            pairs.push(("dock_maximized_backdrop", format!("\"{norm}\"")));
        }
        if let Some(r) = patch.corner_radius { pairs.push(("dock_corner_radius", r.clamp(0, 32).to_string())); }
        if let Some(v) = patch.opaque { pairs.push(("dock_opaque", bool_lit(v))); }
        if let Some(o) = patch.opacity { pairs.push(("dock_opacity", o.clamp(20, 100).to_string())); }
        if let Some(v) = patch.adaptive_tone { pairs.push(("dock_adaptive_tone", bool_lit(v))); }
        if let Some(m) = patch.magnify {
            let norm = match m.as_str() { "off" => "off", "highlight" => "highlight", "full" => "full", _ => "subtle" };
            pairs.push(("dock_magnify", format!("\"{norm}\"")));
        }
        if let Some(v) = patch.hyperisland { pairs.push(("dock_hyperisland", bool_lit(v))); }
        if let Some(v) = patch.labels { pairs.push(("dock_labels", bool_lit(v))); }
        if let Some(v) = patch.window_titles { pairs.push(("dock_window_titles", bool_lit(v))); }
        if let Some(v) = patch.apps_left { pairs.push(("dock_apps_left", bool_lit(v))); }
        if let Some(s) = patch.search {
            let norm = match s.as_str() { "icon" => "icon", "hidden" => "hidden", _ => "field" };
            pairs.push(("dock_search", format!("\"{norm}\"")));
        }
        if let Some(v) = patch.tray_compact { pairs.push(("dock_tray_compact", bool_lit(v))); }
        if let Some(v) = patch.icon_shadow { pairs.push(("dock_icon_shadow", bool_lit(v))); }
        if let Some(v) = patch.lively { pairs.push(("dock_lively", bool_lit(v))); }
        if let Some(v) = patch.running_divider { pairs.push(("dock_running_divider", bool_lit(v))); }
        if let Some(v) = patch.own_start { pairs.push(("dock_own_start", bool_lit(v))); }
        if let Some(v) = patch.own_control_centre { pairs.push(("dock_own_control_centre", bool_lit(v))); }
        if let Some(v) = patch.own_calendar { pairs.push(("dock_own_calendar", bool_lit(v))); }
        if let Some(p) = patch.size_pct {
            pairs.push(("dock_size", format!("{:.2}", f64::from(p.clamp(50, 150)) / 100.0)));
        }
        if let Some(t) = patch.tint {
            pairs.push(("dock_tint", format!("\"{}\"", tint_hex(&t))));
        }
        if let Some(v) = patch.start_icon {
            let v = start_icon_value(&v).ok_or_else(|| t("Bu dosya bir resim değil ya da bulunamadı.", "That file is not a picture, or it is gone."))?;
            pairs.push(("dock_start_icon", v));
        }
        for &(name, key, _) in DOCK_SWITCHES {
            if let Some(v) = patch.rest.get(name).and_then(|v| v.as_bool()) {
                pairs.push((key, bool_lit(v)));
            }
        }
        pairs.extend(plain_pairs(&patch.rest));
        if let Some(hidden) = patch.status_hidden {
            let names: Vec<String> = DOCK_STATUS.iter().filter(|s| hidden.iter().any(|h| h == *s)).map(|s| format!("\"{s}\"")).collect();
            pairs.push(("dock_status_hidden", format!("[{}]", names.join(", "))));
        }
        if !pairs.is_empty() {
            write_dock_pairs(&pairs)?;
        }
        let cur = read_dock();
        sync_dock_process(cur.enabled, pos_changed);
        Ok(status())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Asks for a picture for Start, over Settings. Nothing when the picker was cancelled.
#[tauri::command]
pub async fn winshell_pick_start(app: tauri::AppHandle) -> Option<String> {
    use tauri::Manager;
    let owner = app.get_webview_window("settings").and_then(|w| w.hwnd().ok()).map_or(0, |h| h.0 as isize);
    let kinds = START_PICTURES.join(";*.");
    tauri::async_runtime::spawn_blocking(move || {
        crate::dialog::pick_file(owner, &t("Başlat logosu seç", "Choose a Start logo"), &t("Resimler", "Pictures"), &kinds).map(|p| p.display().to_string())
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
pub async fn winshell_apply_dock_style(style_id: String) -> Result<WinShellStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let owned = style_in_full(&style_id)
            .ok_or_else(|| t("Bilinmeyen görev çubuğu tasarımı.", "Unknown taskbar style."))?;
        let prev_pos = read_dock().position;
        let next_pos = owned.iter().find(|(k, _)| *k == "dock_position").map(|(_, v)| v.trim_matches('"')).unwrap_or("bottom");
        let pos_changed = next_pos != prev_pos;
        write_dock_pairs(&owned)?;
        sync_dock_process(true, pos_changed);
        Ok(status())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn winshell_set_shell_guard(on: bool) -> Result<WinShellStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if on {
            let guard = guard_path().ok_or_else(|| {
                t(
                    "Önce MoonFiles kurulmalı (shellguard bileşeni bulunamadı).",
                    "Install MoonFiles first (shellguard component not found).",
                )
            })?;
            write_dock_pairs(&[("dock_enabled", "true".into())])?;
            write_reg_string(WINLOGON_KEY, Some("Shell"), &format!("\"{}\"", guard.display()))?;
        } else if read_reg_string(WINLOGON_KEY, "Shell").is_some_and(|v| is_our_shell_value(&v)) {
            delete_reg_value(WINLOGON_KEY, "Shell");
        }
        Ok(status())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn winshell_set_tweak(name: String, on: bool) -> Result<WinShellStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        apply_tweak(&name, on)?;
        Ok(status())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn winshell_apply_preset(preset: String) -> Result<WinShellStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        match preset.as_str() {
            "full_eco" => {
                if family::has_app("moonfiles") {
                    write_dock_pairs(&style_in_full("split_islands").unwrap())?;
                    sync_dock_process(true, true);
                }
                if family::has_app("moontask") {
                    let _ = family::set_task_key(true);
                }
                let _ = apply_tweak("cleanTaskbarBloat", true);
                let _ = apply_tweak("disableBingSearch", true);
                let _ = apply_tweak("classicContextMenu", true);
            }
            "floating_glass" | "perch_glass" => {
                if !family::has_app("moonfiles") {
                    return Err(t("Bu görünüm için MoonFiles gerekiyor; önce Uygulamalar sayfasından kur.", "This look needs MoonFiles; install it from the Apps page first."));
                }
                write_dock_pairs(&style_in_full("floating_glass").unwrap())?;
                sync_dock_process(true, true);
                let _ = apply_tweak("cleanTaskbarBloat", true);
            }
            _ => return Err(t("Bilinmeyen önayar.", "Unknown preset.")),
        }
        Ok(status())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn winshell_restore_windows() -> Result<WinShellStatus, String> {
    tauri::async_runtime::spawn_blocking(|| {
        if read_reg_string(WINLOGON_KEY, "Shell").is_some_and(|v| is_our_shell_value(&v)) {
            delete_reg_value(WINLOGON_KEY, "Shell");
        }
        let _ = write_dock_pairs(&[("dock_enabled", "false".into())]);
        sync_dock_process(false, false);
        let _ = family::set_task_key(false);
        crate::tweaks::restore_all();
        let _ = apply_tweak("classicContextMenu", false);
        let _ = apply_tweak("fastAnimations", false);
        Ok(status())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hidden_taskbar_is_known_by_who_hid_it() {
        assert_eq!(hid_taskbar(r#"{"pending_restore":true,"hidden_taskbar":{"host_pid":26416,"windows":[]}}"#), Some(26416));
        for none in ["", "{}", r#"{"hidden_taskbar":null}"#, r#"{"hidden_taskbar":{"host_pid":0}}"#] {
            assert_eq!(hid_taskbar(none), None, "{none}");
        }
    }

    #[test]
    fn upserts_toml_values_without_breaking_comments_or_sections() {
        let src = "# header\ndock_enabled = false\ndock_position = \"bottom\"\n\n[ui]\nfont_size = 14\n";
        let out = upsert_toml_value(src, "dock_enabled", "true");
        let out = upsert_toml_value(&out, "dock_corner_radius", "20");
        assert!(out.contains("# header"));
        assert!(out.contains("dock_enabled = true"));
        assert!(out.contains("dock_corner_radius = 20"));
        assert!(out.contains("[ui]\nfont_size = 14"));
        assert!(parse_toml_bool(&out, "dock_enabled", false));
        assert_eq!(parse_toml_u32(&out, "dock_corner_radius", 16), 20);
        assert_eq!(parse_toml_str(&out, "dock_position", "right"), "bottom");
    }

    #[test]
    fn a_list_is_read_and_replaced_as_a_whole() {
        let src = "dock_status_hidden = [\n    \"volume\",\n    \"network\",\n]\ndock_rim = 20\n[ui]\nx = 1\n";
        assert_eq!(parse_toml_list(src, "dock_status_hidden"), ["volume", "network"]);
        assert!(parse_toml_list(src, "dock_status_order").is_empty());
        let out = upsert_toml_value(src, "dock_status_hidden", "[\"battery\"]");
        assert_eq!(out, "dock_status_hidden = [\"battery\"]\ndock_rim = 20\n[ui]\nx = 1\n");
        assert_eq!(parse_toml_list(&out, "dock_status_hidden"), ["battery"]);
        assert!(parse_toml_list("dock_status_hidden = []\n", "dock_status_hidden").is_empty());
    }

    #[test]
    fn plain_numbers_and_words_are_kept_within_what_the_dock_knows() {
        let rest = serde_json::from_str(r#"{"gap":500,"float":12,"rim":-3,"iconStyle":"line","runningMark":"star","x":1}"#).unwrap();
        assert_eq!(plain_pairs(&rest), [("dock_left_centre_space", "64".to_string()), ("dock_float", "12".into()), ("dock_icon_style", "\"line\"".into())]);
    }

    #[test]
    fn parses_crlf_and_ignores_section_keys() {
        let src = "dock_autohide = false\r\n[other]\r\ndock_enabled = true\r\n";
        assert!(!parse_toml_bool(src, "dock_autohide", true));
        assert!(!parse_toml_bool(src, "dock_enabled", false));
        let out = upsert_toml_value(src, "dock_enabled", "true");
        assert!(out.contains("dock_enabled = true\r\n[other]"));
    }

    #[test]
    fn matches_only_our_shell_guard() {
        assert!(is_our_shell_value(r#""C:\Users\a\AppData\Local\FoolMoon\MoonFiles\moonfiles-shellguard.exe""#));
        assert!(!is_our_shell_value("explorer.exe"));
        assert!(!is_our_shell_value("other-shell.exe"));
    }

    // As MoonFiles writes a list of lists. The new line went into the middle of it, MoonFiles could not read its file any more and
    // went back to how it came.
    #[test]
    fn a_new_setting_never_lands_inside_a_list() {
        let src = "alone = [\n    \"a]\", # ]\n    'C:\\x[',\n]\nwindow_display = [\n    \"78692035\",\n    [\n    1295.0,\n    127.0,\n],\n]\nwsl = false\n\n[columns]\nwsl = true\n";
        let out = upsert_toml_value(src, "dock_rim", "30");
        assert_eq!(out, src.replace("wsl = false\n\n[columns]", "wsl = false\n\ndock_rim = 30\n[columns]"));
        assert_eq!(parse_toml_value(&out, "dock_rim"), Some("30"), "and it is found again");
        assert_eq!(upsert_toml_value(&out, "dock_rim", "60"), out.replace("= 30", "= 60"), "once, not twice");
        assert_eq!((parse_toml_value(src, "wsl"), parse_toml_value(src, "window")), (Some("false"), None), "what stands after the list");
        assert_eq!(upsert_toml_value(src, "window_display", "[]"), format!("{}window_display = []\nwsl = false\n\n[columns]\nwsl = true\n", &src[..src.find("window_display").unwrap()]));
        let long = "note = '''\n[no table]\nwsl = 1\n'''\nwsl = 2\n[t]\n";
        assert_eq!(parse_toml_value(long, "wsl"), Some("2"));
    }

    #[test]
    fn the_settings_of_the_file_manager_are_written_whole_or_not_at_all() {
        let dir = std::env::temp_dir().join(format!("fm-dock-{}", std::process::id()));
        let p = dir.join("settings.toml");
        write_pairs(&p, &[("dock_enabled", "true".into())]).unwrap();
        write_pairs(&p, &[("dock_rim", "30".into()), ("dock_enabled", "false".into())]).unwrap();
        let text = std::fs::read_to_string(&p).unwrap();
        assert_eq!((parse_toml_value(&text, "dock_enabled"), parse_toml_value(&text, "dock_rim")), (Some("false"), Some("30")));
        // not text: left as it is
        std::fs::write(&p, [0xff, 0xfe, 0x41]).unwrap();
        assert!(write_pairs(&p, &[("dock_rim", "1".into())]).is_err());
        assert_eq!(std::fs::read(&p).unwrap(), [0xff, 0xfe, 0x41]);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "nothing left beside it");
        std::fs::remove_dir_all(&dir).unwrap();
        // the name MoonFiles gives its lock
        assert!(lock_name(std::path::Path::new("C:\\A")).starts_with("Local\\moonfiles-settings-") && lock_name(std::path::Path::new("C:\\A")) == lock_name(std::path::Path::new("c:\\a")));
    }

    #[test]
    fn all_eight_dock_style_presets_produce_valid_toml_keys() {
        assert_eq!(DOCK_STYLE_IDS.len(), 8);
        for id in DOCK_STYLE_IDS {
            let pairs = style_in_full(id).expect(id);
            assert_eq!(pairs.iter().map(|p| p.0).collect::<std::collections::BTreeSet<_>>().len(), pairs.len(), "{id}: a key twice");
            let mut text = String::new();
            for (k, v) in &pairs {
                assert!(k.starts_with("dock_"), "{id}: bad key {k}");
                assert!(!v.is_empty(), "{id}: empty value for {k}");
                text = upsert_toml_value(&text, k, v);
            }
            assert!(parse_toml_bool(&text, "dock_enabled", false), "{id} must enable dock");
            assert!(!parse_toml_bool(&text, "dock_performance", true), "{id}: its glass is seen");
            if parse_toml_bool(&text, "dock_backdrop_always", false) {
                assert!(parse_toml_bool(&text, "dock_reserve", false) && parse_toml_str(&text, "dock_maximized_backdrop", "off") != "off", "{id}: MoonFiles draws the bar");
            }
        }
        assert!(dock_style_pairs("unknown_style").is_none());
    }

    #[test]
    fn reads_the_size_as_a_name_or_a_number_and_only_a_whole_colour() {
        assert_eq!(size_pct("dock_size = \"large\"\n"), 120);
        assert_eq!(size_pct("dock_size = 1.05\n"), 105);
        assert_eq!(size_pct("dock_size = 9.0\n"), 150);
        assert_eq!(size_pct(""), 85);
    }

    #[test]
    fn start_wears_a_picture_that_is_there() {
        assert_eq!((start_icon_value("").as_deref(), start_icon_value("moon").as_deref()), (Some("\"\""), Some("\"moon\"")));
        assert_eq!(start_icon_value(r"C:\nowhere\logo.png"), None);
        let p = std::env::temp_dir().join(format!("fm-start-{}.png", std::process::id()));
        std::fs::write(&p, b"x").unwrap();
        let v = start_icon_value(&p.display().to_string()).unwrap();
        assert!(v.ends_with(".png\"") && !v.contains('\\'), "{v}");
        assert_eq!(start_icon_value(&p.with_extension("exe").display().to_string()), None);
        std::fs::remove_file(&p).unwrap();
    }

    #[test]
    fn what_an_older_dock_does_not_draw_is_not_shown() {
        let names: Vec<&str> = DOCK_SWITCHES.iter().map(|s| s.0).chain(DOCK_NUMBERS.iter().map(|s| s.0)).chain(DOCK_WORDS.iter().map(|s| s.0)).collect();
        assert!(DOCK_NEWER.iter().flat_map(|n| n.1).all(|n| *n == "startMoon" || names.contains(n)));
        assert_eq!((lacks(""), lacks("1.4.0-beta.12"), lacks("1.4.0")), (vec![], vec![], vec![]));
        assert_eq!((lacks("1.4.0-beta.11"), lacks("1.4.0-beta.10")), (vec!["onePiece"], vec!["onePiece", "startPhone"]));
        assert!(lacks("1.4.0-beta.9").contains(&"startCols") && !lacks("1.4.0-beta.9").contains(&"rim"));
        assert!(lacks("1.4.0-beta.4").contains(&"rim"));
        let mut p = std::collections::BTreeMap::from([("rim".to_string(), 30.into()), ("iconStyle".to_string(), "mono".into()), ("rightCentre".to_string(), true.into()), ("gap".to_string(), 8.into())]);
        without_newer(&mut p, &lacks("1.4.0-beta.4"));
        assert_eq!((&p["rim"], &p["iconStyle"], &p["rightCentre"], &p["runningMark"]), (&0.into(), &"own".into(), &false.into(), &"dot".into()));
        assert_eq!(p["gap"], 8, "the older one knows this one");
        assert!(crate::updater::newer(DOCK_SINCE, "1.4.0-beta.4") && !crate::updater::newer(DOCK_SINCE, DOCK_SINCE) && !crate::updater::newer(DOCK_SINCE, "1.4.0"));
        assert_eq!(parse_toml_str("dock_tint = \"#1a2b3c\" # mine\n", "dock_tint", ""), "#1a2b3c");
        assert_eq!(tint_hex("#1A2b3C"), "#1a2b3c");
        assert_eq!(tint_hex("red\"\ndock_enabled = true"), "");
    }

    #[test]
    fn a_patch_takes_the_plain_switches_by_name() {
        let p: DockPatch = serde_json::from_value(serde_json::json!({ "tint": "#102030", "clockSeconds": true, "unknown": 1 })).unwrap();
        assert_eq!(p.rest.get("clockSeconds").and_then(|v| v.as_bool()), Some(true));
        assert_eq!(p.tint.as_deref(), Some("#102030"));
        let mut names: Vec<_> = DOCK_SWITCHES.iter().map(|s| s.1).collect();
        names.dedup();
        assert_eq!(names.len(), DOCK_SWITCHES.len());
    }

    #[test]
    fn builds_valid_dock_pipe_name() {
        // the names rf-win's single_instance.rs gives them
        assert_eq!(dock_pipe_in("ay", 0), r"\\.\pipe\moonfiles-dock-ay");
        assert_eq!(dock_pipe_in("ay", 1), r"\\.\pipe\moonfiles-dock-ay");
        assert_eq!(dock_pipe_in("ay", 2), r"\\.\pipe\moonfiles-dock-ay-s2");
    }
}

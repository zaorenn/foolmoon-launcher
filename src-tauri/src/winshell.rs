//! Native Windows shell replacement & customization hub (zero Windhawk, zero admin required).
//!
//! Everything here reads/writes real system state:
//! - MoonFiles Dock configuration (`%APPDATA%\MoonFiles\settings.toml`)
//! - Optional Explorer shell replacement (`HKCU\...\Winlogon\Shell` -> `moonfiles-shellguard.exe`)
//! - Native Windows 11 HKCU & Win32 tweaks (classic context menu, Bing search off, taskbar bloat,
//!   file extensions, fast animations)
//! - Task Manager replacement flag (`taskMgrReplace` -> `Ctrl+Shift+Esc` opens MoonTask)
//!
//! A running Explorer is never killed abruptly from here.

use crate::{family, tools::t};
use serde::Serialize;
use std::path::{Path, PathBuf};

const WINLOGON_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Winlogon";
const CLASSIC_MENU_KEY: &str = r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32";
const CLASSIC_MENU_PARENT: &str = r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}";
const EXPLORER_POLICY_KEY: &str = r"Software\Policies\Microsoft\Windows\Explorer";
const ADVANCED_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced";
const SEARCH_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Search";
const GUARD_FILE: &str = "moonfiles-shellguard.exe";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockSettings {
    pub enabled: bool,
    pub position: String,
    pub autohide: bool,
    pub backdrop_always: bool,
    pub corner_radius: u32,
    pub hyperisland: bool,
    pub config_exists: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tweaks {
    pub classic_context_menu: bool,
    pub disable_bing_search: bool,
    pub clean_taskbar_bloat: bool,
    pub show_file_extensions: bool,
    pub fast_animations: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WinShellStatus {
    pub moonfiles_installed: bool,
    pub moontask_installed: bool,
    pub shell_guard_available: bool,
    pub shell_guard_enabled: bool,
    pub explorer_is_shell: bool,
    pub has_shell_app_runtime: bool,
    pub task_mgr_replace: bool,
    pub dock: DockSettings,
    pub tweaks: Tweaks,
}

fn moonfiles_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_default()
        .join("FoolMoon")
        .join("MoonFiles")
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

/// Checks whether the given Winlogon `Shell` value points to `moonfiles-shellguard.exe`.
pub fn is_our_shell_value(value: &str) -> bool {
    value.to_ascii_lowercase().contains(&GUARD_FILE.to_ascii_lowercase())
}

fn read_reg_string(subkey: &str, name: &str) -> Option<String> {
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

fn read_reg_dword(subkey: &str, name: &str) -> Option<u32> {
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

fn write_reg_string(subkey: &str, name: Option<&str>, value: &str) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ};
    let mut hkey = HKEY::default();
    let open = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(subkey),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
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
    if set.is_err() {
        Err(t("Ayar yazılamadı.", "Could not write setting."))
    } else {
        Ok(())
    }
}

fn write_reg_dword(subkey: &str, name: &str, value: u32) -> Result<(), String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegCloseKey, RegCreateKeyExW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_DWORD, REG_OPTION_NON_VOLATILE};
    let mut hkey = HKEY::default();
    let open = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            &HSTRING::from(subkey),
            None,
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
    };
    if open.is_err() {
        return Err(t("Kayıt defteri anahtarı açılamadı.", "Could not open registry key."));
    }
    let bytes = value.to_le_bytes();
    let set = unsafe { RegSetValueExW(hkey, &HSTRING::from(name), None, REG_DWORD, Some(&bytes)) };
    unsafe {
        let _ = RegCloseKey(hkey);
    }
    if set.is_err() {
        Err(t("Ayar yazılamadı.", "Could not write setting."))
    } else {
        Ok(())
    }
}

fn delete_reg_value(subkey: &str, name: &str) {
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
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_SETCLIENTAREAANIMATION,
            0,
            Some(val as *mut _),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    };
    if ok.is_ok() { Ok(()) } else { Err(t("Animasyon ayarı uygulanamadı.", "Could not apply animation setting.")) }
}

fn notify_shell_assoc() {
    use windows::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
}

/* ---------- pure TOML helpers for MoonFiles settings.toml ---------- */

pub fn parse_toml_value<'a>(content: &'a str, key: &str) -> Option<&'a str> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with('[') {
            break_if_section(trimmed);
            if trimmed.starts_with('[') {
                return None;
            }
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == key {
                return Some(v.split('#').next().unwrap_or(v).trim());
            }
        }
    }
    None
}

fn break_if_section(_s: &str) {}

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

/// Inserts or replaces a top-level key in a TOML document while preserving all other lines/comments.
pub fn upsert_toml_value(content: &str, key: &str, value_literal: &str) -> String {
    let eol = if content.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = content.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect();
    let mut first_section = lines.len();
    for (idx, line) in lines.iter().enumerate() {
        let tr = line.trim();
        if tr.starts_with('[') && idx < first_section {
            first_section = idx;
        }
        if idx < first_section && !tr.starts_with('#') {
            if let Some((k, _)) = tr.split_once('=') {
                if k.trim() == key {
                    lines[idx] = format!("{key} = {value_literal}");
                    return lines.join(eol);
                }
            }
        }
    }
    lines.insert(first_section, format!("{key} = {value_literal}"));
    lines.join(eol)
}

fn read_dock() -> DockSettings {
    let path = moonfiles_settings_path();
    let exists = path.as_ref().is_some_and(|p| p.is_file());
    let text = path.and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_default();
    DockSettings {
        enabled: parse_toml_bool(&text, "dock_enabled", false),
        position: parse_toml_str(&text, "dock_position", "bottom"),
        autohide: parse_toml_bool(&text, "dock_autohide", true),
        backdrop_always: parse_toml_bool(&text, "dock_backdrop_always", false),
        corner_radius: parse_toml_u32(&text, "dock_corner_radius", 16).clamp(8, 28),
        hyperisland: parse_toml_bool(&text, "dock_hyperisland", true),
        config_exists: exists,
    }
}

fn write_dock_pairs(pairs: &[(&str, String)]) -> Result<(), String> {
    let path = moonfiles_settings_path().ok_or_else(|| t("Ayar klasörü bulunamadı.", "Config folder not found."))?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut text = std::fs::read_to_string(&path).unwrap_or_default();
    for (k, v) in pairs {
        text = upsert_toml_value(&text, k, v);
    }
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

fn read_tweaks() -> Tweaks {
    let taskbar_da = read_reg_dword(ADVANCED_KEY, "TaskbarDa").unwrap_or(1);
    let task_view = read_reg_dword(ADVANCED_KEY, "ShowTaskViewButton").unwrap_or(1);
    let search_mode = read_reg_dword(SEARCH_KEY, "SearchboxTaskbarMode").unwrap_or(1);
    Tweaks {
        classic_context_menu: reg_key_exists(CLASSIC_MENU_KEY),
        disable_bing_search: read_reg_dword(EXPLORER_POLICY_KEY, "DisableSearchBoxSuggestions").unwrap_or(0) == 1,
        clean_taskbar_bloat: taskbar_da == 0 && task_view == 0 && search_mode == 0,
        show_file_extensions: read_reg_dword(ADVANCED_KEY, "HideFileExt").unwrap_or(1) == 0,
        fast_animations: !get_client_animations(),
    }
}

pub fn status() -> WinShellStatus {
    let shell_val = read_reg_string(WINLOGON_KEY, "Shell").unwrap_or_default();
    WinShellStatus {
        moonfiles_installed: moonfiles_dir().join("moonfiles.exe").is_file() || foolmoon_core::apps::find("moonfiles").is_some(),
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
        "disableBingSearch" => write_reg_dword(EXPLORER_POLICY_KEY, "DisableSearchBoxSuggestions", u32::from(on)),
        "cleanTaskbarBloat" => {
            if on {
                write_reg_dword(ADVANCED_KEY, "TaskbarDa", 0)?;
                write_reg_dword(ADVANCED_KEY, "ShowTaskViewButton", 0)?;
                write_reg_dword(ADVANCED_KEY, "TaskbarMn", 0)?;
                write_reg_dword(SEARCH_KEY, "SearchboxTaskbarMode", 0)?;
            } else {
                write_reg_dword(ADVANCED_KEY, "TaskbarDa", 1)?;
                write_reg_dword(ADVANCED_KEY, "ShowTaskViewButton", 1)?;
                write_reg_dword(ADVANCED_KEY, "TaskbarMn", 1)?;
                write_reg_dword(SEARCH_KEY, "SearchboxTaskbarMode", 2)?;
            }
            Ok(())
        }
        "showFileExtensions" => {
            write_reg_dword(ADVANCED_KEY, "HideFileExt", u32::from(!on))?;
            notify_shell_assoc();
            Ok(())
        }
        "fastAnimations" => set_client_animations(!on),
        _ => Err(t("Bilinmeyen ayar.", "Unknown tweak.")),
    }
}

/* ---------- Tauri commands ---------- */

#[tauri::command]
pub async fn winshell_status() -> Result<WinShellStatus, String> {
    tauri::async_runtime::spawn_blocking(|| Ok(status()))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn winshell_set_dock(
    enabled: Option<bool>,
    position: Option<String>,
    autohide: Option<bool>,
    backdrop_always: Option<bool>,
    corner_radius: Option<u32>,
    hyperisland: Option<bool>,
) -> Result<WinShellStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut pairs: Vec<(&str, String)> = Vec::new();
        if let Some(v) = enabled {
            pairs.push(("dock_enabled", if v { "true" } else { "false" }.into()));
        }
        if let Some(pos) = position {
            let norm = if pos == "right" { "right" } else { "bottom" };
            pairs.push(("dock_position", format!("\"{norm}\"")));
        }
        if let Some(v) = autohide {
            pairs.push(("dock_autohide", if v { "true" } else { "false" }.into()));
        }
        if let Some(v) = backdrop_always {
            pairs.push(("dock_backdrop_always", if v { "true" } else { "false" }.into()));
        }
        if let Some(r) = corner_radius {
            pairs.push(("dock_corner_radius", r.clamp(8, 28).to_string()));
        }
        if let Some(v) = hyperisland {
            pairs.push(("dock_hyperisland", if v { "true" } else { "false" }.into()));
        }
        if !pairs.is_empty() {
            write_dock_pairs(&pairs)?;
        }
        if enabled == Some(true) && family::has_app("moonfiles") {
            let _ = family::open("moonfiles");
        }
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
                    write_dock_pairs(&[
                        ("dock_enabled", "true".into()),
                        ("dock_backdrop_always", "false".into()),
                        ("dock_hyperisland", "true".into()),
                    ])?;
                    let _ = family::open("moonfiles");
                }
                if family::has_app("moontask") {
                    let _ = family::set_task_key(true);
                }
                let _ = apply_tweak("cleanTaskbarBloat", true);
                let _ = apply_tweak("disableBingSearch", true);
                let _ = apply_tweak("classicContextMenu", true);
            }
            "perch_glass" => {
                if family::has_app("moonfiles") {
                    write_dock_pairs(&[
                        ("dock_enabled", "true".into()),
                        ("dock_backdrop_always", "false".into()),
                        ("dock_corner_radius", "20".into()),
                        ("dock_hyperisland", "true".into()),
                        ("dock_autohide", "false".into()),
                    ])?;
                    let _ = family::open("moonfiles");
                }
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
        let _ = family::set_task_key(false);
        let _ = apply_tweak("cleanTaskbarBloat", false);
        let _ = apply_tweak("disableBingSearch", false);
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
}

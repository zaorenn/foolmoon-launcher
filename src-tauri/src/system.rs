//! System controls shared by the launcher's system commands and MoonAgent: power actions,
//! the Recycle Bin, light/dark mode, master volume, media keys and countdown timers.

use crate::text::Fold;
use serde::Serialize;
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows::Win32::System::Registry::{RegGetValueW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD};
use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY};
use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI, SHERB_NOSOUND};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_SETTINGCHANGE};

const NO_WINDOW: u32 = 0x0800_0000;

/* ---------- power ---------- */

/// "lock", "sleep", "restart", "shutdown", "sign-out".
pub fn power(action: &str) -> Result<(), String> {
    match action {
        "lock" => unsafe { windows::Win32::System::Shutdown::LockWorkStation() }.map_err(|e| e.to_string()),
        "sleep" => {
            // SetSuspendState(hibernate = false): sleep, or hibernate when the PC only supports that.
            let ok = unsafe { windows::Win32::System::Power::SetSuspendState(false, false, false) };
            if ok { Ok(()) } else { Err("sleep failed".into()) }
        }
        "restart" => shutdown_exe(&["/r", "/t", "0"]),
        "shutdown" => shutdown_exe(&["/s", "/hybrid", "/t", "0"]),
        "sign-out" => shutdown_exe(&["/l"]),
        _ => Err(format!("unknown power action: {action}")),
    }
}

fn shutdown_exe(args: &[&str]) -> Result<(), String> {
    std::process::Command::new("shutdown.exe").args(args).creation_flags(NO_WINDOW).spawn().map(|_| ()).map_err(|e| e.to_string())
}

pub fn empty_recycle_bin() -> Result<(), String> {
    // S_FALSE / "already empty" comes back as an error on some builds; treat it as done.
    let _ = unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) };
    Ok(())
}

/* ---------- light / dark mode ---------- */

const PERSONALIZE: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");

fn reg_dword(name: &str) -> Option<u32> {
    let mut v: u32 = 0;
    let mut n = 4u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, PERSONALIZE, &HSTRING::from(name), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as _), Some(&mut n)) };
    r.is_ok().then_some(v)
}

pub fn dark_mode() -> bool {
    reg_dword("AppsUseLightTheme") == Some(0)
}

/// Switches apps and the shell to dark (`true`) or light mode and tells running apps.
pub fn set_dark_mode(dark: bool) -> Result<(), String> {
    let v: u32 = if dark { 0 } else { 1 };
    for name in ["AppsUseLightTheme", "SystemUsesLightTheme"] {
        let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PERSONALIZE, &HSTRING::from(name), REG_DWORD.0, Some(&v as *const u32 as _), 4) };
        if r.is_err() {
            return Err(format!("registry: {r:?}"));
        }
    }
    let topic = HSTRING::from("ImmersiveColorSet");
    unsafe {
        let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_SETTINGCHANGE, WPARAM(0), LPARAM(topic.as_ptr() as isize), SMTO_ABORTIFHUNG, 200, None);
    }
    Ok(())
}

/* ---------- volume and media keys ---------- */

/// Callers open COM first (`Com::mta()`) and keep it open while they use the endpoint.
fn endpoint() -> Result<IAudioEndpointVolume, String> {
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).map_err(|e| e.to_string())?;
        dev.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None).map_err(|e| e.to_string())
    }
}

/// Master volume 0–100 and whether it is muted.
pub fn volume() -> Result<(u32, bool), String> {
    let _com = crate::com::Com::mta();
    let ep = endpoint()?;
    unsafe {
        let v = ep.GetMasterVolumeLevelScalar().map_err(|e| e.to_string())?;
        let m = ep.GetMute().map_err(|e| e.to_string())?.as_bool();
        Ok(((v * 100.0).round() as u32, m))
    }
}

pub fn set_volume(percent: u32) -> Result<(), String> {
    let _com = crate::com::Com::mta();
    let ep = endpoint()?;
    unsafe {
        ep.SetMasterVolumeLevelScalar(percent.min(100) as f32 / 100.0, std::ptr::null()).map_err(|e| e.to_string())?;
        if percent > 0 {
            let _ = ep.SetMute(false, std::ptr::null());
        }
    }
    Ok(())
}

pub fn set_mute(mute: bool) -> Result<(), String> {
    let _com = crate::com::Com::mta();
    let ep = endpoint()?;
    unsafe { ep.SetMute(mute, std::ptr::null()) }.map_err(|e| e.to_string())
}

/* ---------- per-app audio mixer ---------- */

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickControls {
    pub volume: u32,
    pub muted: bool,
    pub dark_mode: bool,
}

fn quick_snapshot() -> QuickControls {
    let (volume, muted) = self::volume().unwrap_or((50, false));
    QuickControls {
        volume,
        muted,
        dark_mode: dark_mode(),
    }
}

#[tauri::command]
pub fn quick_controls_get() -> QuickControls {
    quick_snapshot()
}

#[tauri::command]
pub fn quick_volume_set(percent: u32) -> Result<QuickControls, String> {
    set_volume(percent)?;
    Ok(quick_snapshot())
}

#[tauri::command]
pub fn quick_mute_toggle() -> Result<QuickControls, String> {
    let (_, muted) = volume().unwrap_or((50, false));
    set_mute(!muted)?;
    Ok(quick_snapshot())
}

#[tauri::command]
pub fn quick_dark_toggle() -> Result<QuickControls, String> {
    set_dark_mode(!dark_mode())?;
    Ok(quick_snapshot())
}

/// Light or dark, said outright: the look for the day and the one for the night take Windows along (ui/daynight.ts).
#[tauri::command]
pub fn system_dark(dark: bool) -> Result<(), String> {
    if dark_mode() == dark { Ok(()) } else { set_dark_mode(dark) }
}

#[tauri::command(async)]
pub fn quick_open_uri(kind: String) -> Result<(), String> {
    let uri = match kind.as_str() {
        "wifi" => "ms-settings:network-wifi",
        "bluetooth" => "ms-settings:bluetooth",
        "nightlight" => "ms-settings:nightlight",
        "display" => "ms-settings:display",
        "lock" => {
            unsafe {
                let _ = windows::Win32::System::Shutdown::LockWorkStation();
            }
            return Ok(());
        }
        _ => return Err("unknown quick action".into()),
    };
    crate::shell::open(uri, "open")
}

#[derive(Clone, Debug, Serialize)]
pub struct AudioSession {
    pub pid: u32,
    pub name: String,
    pub volume: u32,
    pub muted: bool,
    pub active: bool,
}

fn exe_name_of(pid: u32) -> String {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return format!("App {pid}");
        };
        let mut buf = [0u16; 260];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, windows::core::PWSTR(buf.as_mut_ptr()), &mut len).is_ok();
        let _ = CloseHandle(h);
        if !ok || len == 0 {
            return format!("App {pid}");
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]);
        let file = path.rsplit(['\\', '/']).next().unwrap_or(&path);
        file.strip_suffix(".exe").or_else(|| file.strip_suffix(".EXE")).unwrap_or(file).to_string()
    }
}

fn session_manager() -> Result<windows::Win32::Media::Audio::IAudioSessionManager2, String> {
    use windows::Win32::Media::Audio::IAudioSessionManager2;
    unsafe {
        let en: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let dev = en.GetDefaultAudioEndpoint(eRender, eConsole).map_err(|e| e.to_string())?;
        dev.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None).map_err(|e| e.to_string())
    }
}

/// Lists active/inactive per-app audio sessions grouped by PID (skipping system idle PID 0).
pub fn audio_sessions() -> Vec<AudioSession> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{AudioSessionStateActive, IAudioSessionControl2, ISimpleAudioVolume};
    let _com = crate::com::Com::mta();
    let Ok(mgr) = session_manager() else { return Vec::new() };
    let Ok(list) = (unsafe { mgr.GetSessionEnumerator() }) else { return Vec::new() };
    let count = unsafe { list.GetCount() }.unwrap_or(0);
    let mut by_pid: std::collections::BTreeMap<u32, AudioSession> = std::collections::BTreeMap::new();
    for i in 0..count {
        let Ok(ctrl) = (unsafe { list.GetSession(i) }) else { continue };
        let Ok(c2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
        let pid = unsafe { c2.GetProcessId() }.unwrap_or(0);
        if pid == 0 || pid == std::process::id() {
            continue;
        }
        let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() else { continue };
        let level = unsafe { vol.GetMasterVolume() }.unwrap_or(1.0);
        let muted = unsafe { vol.GetMute() }.map(|b| b.as_bool()).unwrap_or(false);
        let active = unsafe { ctrl.GetState() }.is_ok_and(|s| s == AudioSessionStateActive);
        by_pid
            .entry(pid)
            .and_modify(|s| {
                s.active |= active;
                s.muted &= muted;
            })
            .or_insert_with(|| AudioSession {
                pid,
                name: exe_name_of(pid),
                volume: (level * 100.0).round() as u32,
                muted,
                active,
            });
    }
    let mut out: Vec<AudioSession> = by_pid.into_values().collect();
    out.sort_by(|a, b| b.active.cmp(&a.active).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

/// Sets volume (0–100) and mute state for every audio session belonging to `pid`.
pub fn set_app_volume(pid: u32, percent: u32, muted: bool) -> Result<(), String> {
    use windows::core::Interface;
    use windows::Win32::Media::Audio::{IAudioSessionControl2, ISimpleAudioVolume};
    let _com = crate::com::Com::mta();
    let mgr = session_manager()?;
    let list = unsafe { mgr.GetSessionEnumerator() }.map_err(|e| e.to_string())?;
    let count = unsafe { list.GetCount() }.unwrap_or(0);
    let scalar = percent.min(100) as f32 / 100.0;
    let mut hit = false;
    for i in 0..count {
        let Ok(ctrl) = (unsafe { list.GetSession(i) }) else { continue };
        let Ok(c2) = ctrl.cast::<IAudioSessionControl2>() else { continue };
        if unsafe { c2.GetProcessId() }.unwrap_or(0) != pid {
            continue;
        }
        if let Ok(vol) = ctrl.cast::<ISimpleAudioVolume>() {
            unsafe {
                let _ = vol.SetMasterVolume(scalar, std::ptr::null());
                let _ = vol.SetMute(muted, std::ptr::null());
            }
            hit = true;
        }
    }
    if hit { Ok(()) } else { Err("session not found".into()) }
}

#[tauri::command]
pub fn audio_sessions_list() -> Vec<AudioSession> {
    audio_sessions()
}

#[tauri::command]
pub fn audio_session_set(pid: u32, volume: u32, muted: bool) -> Result<(), String> {
    set_app_volume(pid, volume, muted)
}

/// "play-pause", "next", "previous", "stop", "mute", "volume-up", "volume-down".
pub fn media_key(action: &str) -> Result<(), String> {
    let vk: u16 = match action {
        "play-pause" | "play" | "pause" => 0xB3,
        "next" => 0xB0,
        "previous" | "prev" => 0xB1,
        "stop" => 0xB2,
        "mute" => 0xAD,
        "volume-down" => 0xAE,
        "volume-up" => 0xAF,
        _ => return Err(format!("unknown media key: {action}")),
    };
    let k = |up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 } },
    };
    unsafe { SendInput(&[k(false), k(true)], std::mem::size_of::<INPUT>() as i32) };
    Ok(())
}

/// Win and a key, pressed for the user.
fn with_win(vk: u16) {
    let k = |vk: u16, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(vk), wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: crate::winkey::OURS } },
    };
    unsafe { SendInput(&[k(0x5B, false), k(vk, false), k(vk, true), k(0x5B, true)], std::mem::size_of::<INPUT>() as i32) };
}

/// The screens go dark until the mouse or a key is touched; the PC goes on.
fn screens_off() -> Result<(), String> {
    use tauri::Manager;
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SC_MONITORPOWER, WM_SYSCOMMAND};
    let w = crate::moon::app().and_then(|a| a.get_webview_window("notch")).and_then(|w| w.hwnd().ok()).ok_or("no window")?;
    // the hand is still on its way off the mouse
    std::thread::sleep(std::time::Duration::from_millis(400));
    unsafe { PostMessageW(Some(windows::Win32::Foundation::HWND(w.0)), WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2)) }.map_err(|e| e.message())
}

/// Runs a launcher/hotkey system command: "lock", "sleep", "restart", "shutdown", "sign-out",
/// "empty-trash", "desktop", "tasks", "screen-off", "dark-mode", "volume-up", "volume-down", "mute", "volume:40", media keys.
pub fn run(action: &str) -> Result<(), String> {
    if let Some(v) = action.strip_prefix("volume:") {
        return set_volume(v.trim().parse().map_err(|_| "bad volume")?);
    }
    match action {
        "lock" | "sleep" | "restart" | "shutdown" | "sign-out" => power(action),
        "empty-trash" => empty_recycle_bin(),
        "desktop" => {
            with_win(0x44);
            Ok(())
        }
        "tasks" => {
            with_win(0x09);
            Ok(())
        }
        "screen-off" => screens_off(),
        "wake" => {
            crate::wake::toggle();
            Ok(())
        }
        "dark-mode" => set_dark_mode(!dark_mode()),
        "awake" => crate::awake::said((!crate::awake::state().on).then_some(0)).map(|_| ()),
        "volume-up" | "volume-down" => {
            let (v, _) = volume()?;
            set_volume(if action == "volume-up" { (v + 10).min(100) } else { v.saturating_sub(10) })
        }
        "mute" => {
            let (_, m) = volume()?;
            set_mute(!m)
        }
        other => match other.strip_prefix("open:") {
            Some(place) => crate::shell::open(place_of(place).ok_or("unknown place")?, "open"),
            None => media_key(other),
        },
    }
}

/// The places of Windows the launcher opens by name (PLACES in src/i18n/launcher/winpages.ts).
fn place_of(name: &str) -> Option<&'static str> {
    Some(match name {
        "trash" => "shell:RecycleBinFolder",
        "pc" => "shell:MyComputerFolder",
        "downloads" => "shell:Downloads",
        "documents" => "shell:Personal",
        "desktop" => "shell:Desktop",
        "pictures" => "shell:My Pictures",
        "music" => "shell:My Music",
        "videos" => "shell:My Video",
        "devices" => "devmgmt.msc",
        "disks" => "diskmgmt.msc",
        "adapters" => "ncpa.cpl",
        _ => return None,
    })
}

/* ---------- timers ---------- */

#[derive(Serialize, serde::Deserialize, Clone)]
pub struct Timer {
    pub id: u64,
    pub label: String,
    /// Unix milliseconds when it rings.
    pub ends: u64,
    pub secs: u64,
    /// Set for a time of day ("7:30") rather than a countdown.
    #[serde(default)]
    pub alarm: bool,
}

static TIMERS: Mutex<Vec<Timer>> = Mutex::new(Vec::new());
static TIMER_SEQ: AtomicU64 = AtomicU64::new(1);

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn timers() -> Vec<Timer> {
    let mut v = TIMERS.lock().map(|t| t.clone()).unwrap_or_default();
    v.sort_by_key(|t| t.ends);
    v
}

/// Every running timer and alarm, so they outlive FoolMoon being closed or restarted for an update.
/// (The name is from when only alarms were kept: a 25-minute timer was lost on a restart.)
fn alarms_file() -> std::path::PathBuf {
    crate::store::dir().join("alarms.json")
}

/// A focus session ("focus 25" in the launcher: a timer named Odak or Focus) runs.
fn in_focus(list: &[Timer], now: u64) -> bool {
    list.iter().any(|t| !t.alarm && t.ends > now && matches!(t.label.as_str(), "Odak" | "Focus"))
}

/// When the focus session that runs ends, in Unix ms.
pub fn focus_until() -> Option<u64> {
    let now = crate::notes::now();
    timers().into_iter().filter(|t| in_focus(std::slice::from_ref(t), now)).map(|t| t.ends).max()
}

/// Akıllı Odak: the kind of focus session the next one is (and the running one, when changed meanwhile): work, game or present.
/// Kept in focus-kind.json; the notch's Focus tab chooses it.
static FOCUS_KIND: Mutex<Option<foolmoon_core::focus::Mode>> = Mutex::new(None);

fn kind_file() -> std::path::PathBuf {
    crate::store::dir().join("focus-kind.json")
}

pub fn focus_kind() -> foolmoon_core::focus::Mode {
    use foolmoon_core::focus::Mode;
    let mut g = FOCUS_KIND.lock().unwrap_or_else(|e| e.into_inner());
    *g.get_or_insert_with(|| crate::store::read::<String>(&kind_file()).and_then(|w| Mode::from_word(&w)).unwrap_or(Mode::Work))
}

/// Resolves the active Work focus blocklist: the user's configured list if set, else the built-in default.
pub fn focus_block_list() -> Vec<String> {
    crate::settings::get()
        .focus_sites
        .map(|list| list.into_iter().map(|s| s.trim().to_ascii_lowercase()).filter(|s| !s.is_empty()).collect())
        .unwrap_or_else(|| foolmoon_core::focus::BLOCK.iter().map(|s| s.to_string()).collect())
}

/// Tells the family whether a focus session runs and which kind (the shared `system.json`: `focus`, `focusMode`, `focusBlock`;
/// foolmoon_core::focus): MoonFiles' dock then keeps its bell's count and its island to itself, the notch holds messages until
/// the session ends, MoonBrowser keeps distracting sites waiting while working, MoonGet slows down and MoonTask tells of a
/// busy program sooner. Written only when the session state, kind, or blocklist changes.
fn tell_focus(on: bool) {
    use std::hash::{Hash, Hasher};
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let kind = focus_kind();
    let block = focus_block_list();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    on.hash(&mut h);
    (kind as u8).hash(&mut h);
    block.hash(&mut h);
    let sig = h.finish() | 1;
    if LAST.swap(sig, std::sync::atomic::Ordering::Relaxed) == sig {
        return;
    }
    let _ = foolmoon_core::focus::set(on.then_some(kind), &block);
}

/// Re-publishes the focus state (for example after the user edits `focus_sites` in Settings while a session runs).
pub fn refresh_focus() {
    tell_focus(in_focus(&timers(), crate::notes::now()));
}

/// The notch's Focus tab: which kind of session (`work`, `game`, `present`); a running one changes with it.
#[tauri::command]
pub fn focus_kind_set(app: AppHandle, kind: String) -> Result<(), String> {
    let k = foolmoon_core::focus::Mode::from_word(&kind).ok_or("unknown kind")?;
    *FOCUS_KIND.lock().unwrap_or_else(|e| e.into_inner()) = Some(k);
    let _ = crate::store::write(&kind_file(), &serde_json::to_vec(k.word()).unwrap_or_default());
    tell_focus(in_focus(&timers(), crate::notes::now()));
    let _ = app.emit("focus-kind", k.word());
    Ok(())
}

#[tauri::command]
pub fn focus_kind_get() -> String {
    focus_kind().word().to_string()
}

fn broadcast(app: &AppHandle) {
    let list = timers();
    tell_focus(in_focus(&list, crate::notes::now()));
    let _ = crate::store::write(&alarms_file(), &serde_json::to_vec(&list).unwrap_or_default());
    let _ = app.emit("timers", list);
}

/// Starts a countdown. When it ends the notch shows it and the label is spoken aloud.
pub fn start_timer(app: &AppHandle, secs: u64, label: &str) -> Timer {
    let tr = crate::tools::tr();
    let label = if label.trim().is_empty() { if tr { "Zamanlayıcı".to_string() } else { "Timer".to_string() } } else { label.trim().to_string() };
    arm(app, Timer { id: TIMER_SEQ.fetch_add(1, Ordering::Relaxed), label, ends: now_ms() + secs * 1000, secs, alarm: false })
}

/// Sets an alarm for `at` (unix ms).
pub fn start_alarm(app: &AppHandle, at: u64, label: &str) -> Timer {
    let label = if label.trim().is_empty() { "Alarm".to_string() } else { label.trim().to_string() };
    let secs = at.saturating_sub(now_ms()) / 1000;
    arm(app, Timer { id: TIMER_SEQ.fetch_add(1, Ordering::Relaxed), label, ends: at, secs, alarm: true })
}

/// Brings back the timers and alarms saved before FoolMoon was closed; ones that ended meanwhile
/// ring now.
pub fn restore_timers(app: &AppHandle) {
    let keep = still_due(crate::store::read(&alarms_file()).unwrap_or_default(), now_ms());
    // All back in the list before the file is written again: arming them one by one wrote a
    // file with only the first alarm in it, and quitting just then lost the others.
    if let Ok(mut list) = TIMERS.lock() {
        list.extend(keep.iter().cloned());
    }
    broadcast(app);
    for t in keep {
        watch(app, t);
    }
}

fn arm(app: &AppHandle, t: Timer) -> Timer {
    if let Ok(mut list) = TIMERS.lock() {
        list.push(t.clone());
    }
    broadcast(app);
    watch(app, t.clone());
    t
}

/// Waits for a listed timer to end (or be cancelled), then rings and says it.
fn watch(app: &AppHandle, t: Timer) {
    let tr = crate::tools::tr();
    let a = app.clone();
    std::thread::spawn(move || {
        // looked up in the list each time: it may have been cancelled, or given five minutes more
        let timer = loop {
            let left = {
                let Ok(mut list) = TIMERS.lock() else { return };
                let Some(at) = list.iter().position(|x| x.id == t.id) else { return };
                match list[at].ends.saturating_sub(now_ms()) {
                    0 => break list.remove(at),
                    left => left,
                }
            };
            std::thread::sleep(Duration::from_millis(left.min(500)));
        };
        broadcast(&a);
        crate::away::note(crate::away::Kind::Timer, &timer.label, "", if timer.alarm { "alarm" } else { "" }, None);
        // The PC slept through it (a closed lid): as after a restart, a moment more than an hour
        // gone is let go, where it rang and spoke hours late the moment the PC woke.
        if gone(&timer, now_ms()) {
            return;
        }
        let _ = a.emit("timer-done", &timer);
        if in_focus(std::slice::from_ref(&Timer { ends: u64::MAX, ..timer.clone() }), 0) {
            crate::day::focused((timer.secs / 60) as u32);
        }
        let muted = !timer.alarm && (focus_kind() == foolmoon_core::focus::Mode::Present || foolmoon_core::shared::flag("sounds") == Some(false));
        if timer.alarm {
            chime();
        }
        if !muted {
            let text = match (timer.alarm, tr) {
                (true, _) => format!("Alarm: {}.", timer.label),
                (false, true) => format!("{} bitti.", timer.label),
                (false, false) => format!("{} is done.", timer.label),
            };
            let _ = crate::tts::say(&a, &text, if tr { "tr" } else { "en" }, None, None, false);
        }
    });
}

/// Whether a timer ended so long ago (more than an hour) that the moment is gone and it is let go
/// without ringing: one saved before FoolMoon was closed, or one the PC slept through.
fn gone(t: &Timer, now: u64) -> bool {
    t.ends + 3_600_000 < now
}

/// The saved timers worth bringing back, with fresh ids: one that is gone is dropped quietly.
fn still_due(saved: Vec<Timer>, now: u64) -> Vec<Timer> {
    saved.into_iter().filter(|t| !gone(t, now)).map(|t| Timer { id: TIMER_SEQ.fetch_add(1, Ordering::Relaxed), ..t }).collect()
}

/// The Windows alarm sound, twice. Blocks for a few seconds; only called from a timer thread.
fn chime() {
    use windows::Win32::Media::Audio::{PlaySoundW, SND_FILENAME, SND_NODEFAULT, SND_SYNC};
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let f = HSTRING::from(format!("{windir}\\Media\\Alarm01.wav"));
    for _ in 0..2 {
        unsafe {
            let _ = PlaySoundW(&f, None, SND_FILENAME | SND_SYNC | SND_NODEFAULT);
        }
    }
}

pub fn cancel_timer(app: &AppHandle, id: u64) {
    if let Ok(mut list) = TIMERS.lock() {
        list.retain(|x| x.id != id);
    }
    broadcast(app);
}

/// Extends a running countdown timer by `extra_secs` seconds.
pub fn extend_timer(app: &AppHandle, id: u64, extra_secs: u64) -> Option<Timer> {
    let updated = {
        let mut list = TIMERS.lock().ok()?;
        let t = list.iter_mut().find(|x| x.id == id && !x.alarm)?;
        let now = now_ms();
        let base = t.ends.max(now);
        t.ends = base + extra_secs.saturating_mul(1000);
        t.secs = t.secs.saturating_add(extra_secs);
        t.clone()
    };
    broadcast(app);
    Some(updated)
}

/// "90", "5m", "1h30m", "2 dk", "10 sn", "1:30" -> seconds.
pub fn parse_duration(s: &str) -> Option<u64> {
    let s = s.trim().fold();
    if s.is_empty() {
        return None;
    }
    // a year at most: "inf" parses as a number too
    const MAX: f64 = 366.0 * 86_400.0;
    // "1:30" is a minute and a half, "1:30:00" an hour and a half
    if s.contains(':') {
        let parts: Vec<&str> = s.split(':').map(str::trim).collect();
        if parts.len() > 3 || parts[1..].iter().any(|p| p.len() != 2) {
            return None;
        }
        let mut t = 0u64;
        for p in parts {
            t = t.checked_mul(60)?.checked_add(p.parse::<u64>().ok()?)?;
        }
        return (t >= 1 && t as f64 <= MAX).then_some(t);
    }
    if let Ok(n) = s.parse::<f64>() {
        return (n > 0.0 && n * 60.0 <= MAX).then_some((n * 60.0).round() as u64); // a bare number means minutes
    }
    let mut total = 0f64;
    let mut num = String::new();
    let mut unit = String::new();
    let flush = |num: &mut String, unit: &mut String, total: &mut f64| -> Option<()> {
        if num.is_empty() {
            return Some(());
        }
        let n: f64 = num.replace(',', ".").parse().ok()?;
        // "5 dakikalık", "2 saatlik": the Turkish ending changes nothing
        let u = unit.trim();
        let u = ["lık", "lik", "luk", "lük"].iter().find_map(|e| u.strip_suffix(e)).filter(|r| !r.is_empty()).unwrap_or(u);
        let mul = match u {
            "h" | "hr" | "hour" | "hours" | "sa" | "saat" => 3600.0,
            "" | "m" | "min" | "mins" | "minute" | "minutes" | "dk" | "dak" | "dakika" => 60.0,
            "s" | "sec" | "secs" | "second" | "seconds" | "sn" | "san" | "saniye" => 1.0,
            _ => return None,
        };
        *total += n * mul;
        num.clear();
        unit.clear();
        Some(())
    };
    for c in s.chars() {
        if c.is_ascii_digit() || c == '.' || c == ',' {
            if !unit.is_empty() {
                flush(&mut num, &mut unit, &mut total)?;
            }
            num.push(c);
        } else if c.is_alphabetic() {
            unit.push(c);
        } else if c.is_whitespace() && !unit.is_empty() {
            flush(&mut num, &mut unit, &mut total)?;
        }
    }
    flush(&mut num, &mut unit, &mut total)?;
    (1.0..=MAX).contains(&total).then_some(total.round() as u64)
}

#[cfg(test)]
mod tests {
    use super::{gone, in_focus, parse_duration, still_due, Timer};

    #[test]
    fn a_focus_session_is_a_running_timer_named_focus_in_either_language() {
        let t = |label: &str, ends: u64, alarm: bool| Timer { id: 1, label: label.into(), ends, secs: 1500, alarm };
        let now = 1_000_000;
        assert!(in_focus(&[t("Tea", now + 9, false), t("Odak", now + 9, false)], now));
        assert!(in_focus(&[t("Focus", now + 9, false)], now));
        assert!(!in_focus(&[t("Odak", now - 1, false)], now), "ended");
        assert!(!in_focus(&[t("Focus", now + 9, true)], now), "an alarm is not a session");
        assert!(!in_focus(&[t("Tea", now + 9, false)], now));
    }

    #[test]
    fn timers_come_back_after_a_restart_as_alarms_do() {
        let t = |label: &str, ends: u64, alarm: bool| Timer { id: 900, label: label.into(), ends, secs: 1500, alarm };
        let now = 10_000_000;
        let back = still_due(vec![t("Tea", now + 60_000, false), t("Wake up", now + 600_000, true), t("Ended a while ago", now - 30_000, false), t("Gone", now - 3_700_000, true)], now);
        let labels: Vec<&str> = back.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(labels, ["Tea", "Wake up", "Ended a while ago"]);
        // ids are given again (900 may be a new timer's already), each its own
        assert!(back.iter().all(|t| t.id != 900));
        assert!(back[0].id != back[1].id && back[1].id != back[2].id);
    }

    #[test]
    fn an_alarm_slept_through_for_hours_does_not_ring_when_the_pc_wakes() {
        let wake = Timer { id: 1, label: "Wake up".into(), ends: 10_000_000, secs: 0, alarm: true };
        // a few minutes late (the lid opened soon after): it still rings
        assert!(!gone(&wake, wake.ends + 5 * 60_000));
        assert!(!gone(&wake, wake.ends + 3_600_000));
        // the evening after
        assert!(gone(&wake, wake.ends + 11 * 3_600_000));
    }
    #[test]
    fn durations() {
        assert_eq!(parse_duration("5"), Some(300));
        assert_eq!(parse_duration("90s"), Some(90));
        assert_eq!(parse_duration("1h30m"), Some(5400));
        assert_eq!(parse_duration("2 dk"), Some(120));
        assert_eq!(parse_duration("5 dakikalık"), Some(300));
        assert_eq!(parse_duration("2 saatlik"), Some(7200));
        assert_eq!(parse_duration("inf"), None);
        assert_eq!(parse_duration("99999999999h"), None);
        assert_eq!(parse_duration("1:30"), Some(90));
        assert_eq!(parse_duration("1:30:00"), Some(5400));
        assert_eq!(parse_duration("0:00"), None);
        assert_eq!(parse_duration("1:3"), None);
        assert_eq!(parse_duration("1:00:00:00"), None);
        assert_eq!(parse_duration("10 sn"), Some(10));
        assert_eq!(parse_duration("abc"), None);
    }
}

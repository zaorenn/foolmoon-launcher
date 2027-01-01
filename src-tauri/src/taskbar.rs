//! The taskbar around the notch (Settings, Notch): the pinned and the open apps, and what programs keep by the clock. Windows says when a
//! window opens, closes, comes to the front or changes its name; between those the thread sleeps, and with the setting off there is none.
//!
//! Where MoonFiles' dock is the taskbar it steps aside on the main screen for as long as this one is up (`notch <pid>` on its pipe; it
//! comes back by itself when FoolMoon ends), and tells what is in the notification area. Without it Windows' own panels are opened.

use crate::Lock;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::SystemTime;
use tauri::{AppHandle, Emitter, Manager};
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, PartialEq, serde::Serialize)]
pub struct Task {
    /// The program's path or the Store app's id, in small letters.
    pub key: String,
    pub app: String,
    /// The titles of its windows; none for a pinned app that is not running.
    pub titles: Vec<String>,
    pub icon: Option<String>,
    pub active: bool,
    pub pinned: bool,
    /// Its windows, in the order of `titles`.
    windows: Vec<isize>,
    #[serde(skip)]
    launch: String,
}

/// An app pinned to the taskbar: how a running one is known, and what starts it.
#[derive(Clone, Default, Debug, PartialEq)]
struct Pin {
    name: String,
    exe: String,
    aumid: String,
    launch: String,
    icon: String,
}

/// The thread that listens, 0 when there is none.
static WATCHER: AtomicU32 = AtomicU32::new(0);
/// Counts the starts and stops: a thread that was told to stop before it had its queue must not go on.
static WATCHER_GEN: AtomicU64 = AtomicU64::new(0);
/// The app window last in front. The notch takes the front when clicked, which must not count.
static FRONT: AtomicIsize = AtomicIsize::new(0);
static LAST: Mutex<Vec<Task>> = Mutex::new(Vec::new());
static ICONS: Mutex<Option<HashMap<String, Option<String>>>> = Mutex::new(None);
const MAX_ICONS_CACHE: usize = 256;
static PINS: Mutex<Option<(SystemTime, Vec<Pin>)>> = Mutex::new(None);

/// FoolMoon's windows that stand on a taskbar like any app's (the notch, the launcher and what floats do not).
const OWN: [&str; 6] = ["settings", "chat", "onboarding", "call", "play", "player"];

fn icon(of: &str) -> Option<String> {
    if let Some(i) = ICONS.guard().get_or_insert_with(HashMap::new).get(of) {
        return i.clone();
    }
    let i = crate::icons::render_name(of, 48, true).map(|p| crate::icons::data_url(&p));
    let mut cache = ICONS.guard();
    let map = cache.get_or_insert_with(HashMap::new);
    if map.len() >= MAX_ICONS_CACHE {
        map.clear();
    }
    map.insert(of.to_string(), i.clone());
    i
}

fn own_windows(app: &AppHandle) -> Vec<crate::procs::Win> {
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    OWN.iter()
        .filter_map(|l| app.get_webview_window(l))
        .filter_map(|w| w.hwnd().ok())
        .filter(|h| unsafe { IsWindowVisible(HWND(h.0)) }.as_bool())
        .map(|h| crate::procs::Win { hwnd: h.0 as isize, pid: std::process::id(), title: crate::procs::title_of(HWND(h.0)), exe: exe.clone() })
        .collect()
}

fn note_front() {
    let h = unsafe { GetForegroundWindow() };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    if h.is_invalid() {
        return;
    }
    if pid != std::process::id() || LAST.guard().iter().any(|t| t.windows.contains(&(h.0 as isize))) {
        FRONT.store(h.0 as isize, Ordering::Relaxed);
    }
}

/// Where the icon of the app `name` is on the taskbar: the middle of it, in physical pixels across. Windows' taskbar is asked;
/// MoonFiles' dock tells nobody its places, so there it is worked out from the order of the pins.
/// shortcut: apps running without a pin shift the dock's middle by half an icon each; let MoonFiles write its places down when that is not near enough.
pub fn icon_at(name: &str) -> Option<f64> {
    let want = name.trim().to_lowercase();
    if want.chars().count() < 3 {
        return None;
    }
    let same = |n: &str| {
        let n = n.to_lowercase();
        n.starts_with(&want) || n.contains(&want) || (n.chars().count() > 3 && want.contains(&n))
    };
    let dock = std::env::var_os("APPDATA").is_some_and(|d| PathBuf::from(d).join(r"MoonFiles\dock-pins.json").is_file()) && unsafe { windows::Win32::UI::WindowsAndMessaging::FindWindowW(windows::core::w!("Shell_TrayWnd"), None) }.map_or(true, |b| !unsafe { IsWindowVisible(b) }.as_bool());
    if dock {
        let (pins, screen) = (pins(), unsafe { windows::Win32::UI::WindowsAndMessaging::GetSystemMetrics(windows::Win32::UI::WindowsAndMessaging::SM_CXSCREEN) } as f64);
        let i = pins.iter().position(|p| same(&p.name))?;
        let slot = 48.0 * unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() } as f64 / 96.0;
        return Some(screen / 2.0 + (i as f64 - (pins.len() as f64 - 1.0) / 2.0) * slot);
    }
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants, UIA_ButtonControlTypeId, UIA_ControlTypePropertyId};
    let _com = crate::com::Com::mta();
    unsafe {
        let bar = windows::Win32::UI::WindowsAndMessaging::FindWindowW(windows::core::w!("Shell_TrayWnd"), None).ok()?;
        let ua: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let cond = ua.CreatePropertyCondition(UIA_ControlTypePropertyId, &UIA_ButtonControlTypeId.0.into()).ok()?;
        let all = ua.ElementFromHandle(bar).ok()?.FindAll(TreeScope_Descendants, &cond).ok()?;
        (0..all.Length().ok()?).filter_map(|i| all.GetElement(i).ok()).find(|e| e.CurrentName().is_ok_and(|n| same(&n.to_string()))).and_then(|e| e.CurrentBoundingRectangle().ok()).filter(|r| r.right > r.left).map(|r| (r.left + r.right) as f64 / 2.0)
    }
}

/// The dock's own pins where it has any, else those of Windows' taskbar. Read again only when they changed.
fn pins() -> Vec<Pin> {
    let Some(data) = std::env::var_os("APPDATA").map(PathBuf::from) else { return Vec::new() };
    let (dock, windows) = (data.join(r"MoonFiles\dock-pins.json"), data.join(r"Microsoft\Internet Explorer\Quick Launch\User Pinned\TaskBar"));
    let from = if dock.is_file() { &dock } else { &windows };
    let Ok(at) = std::fs::metadata(from).and_then(|m| m.modified()) else { return Vec::new() };
    if let Some((_, p)) = PINS.guard().as_ref().filter(|(t, _)| *t == at) {
        return p.clone();
    }
    let read = if from == &dock { std::fs::read(from).map(|b| dock_pins(&b)).unwrap_or_default() } else { linked(from) };
    *PINS.guard() = Some((at, read.clone()));
    read
}

/// MoonFiles' `dock-pins.json`. Pure.
fn dock_pins(json: &[u8]) -> Vec<Pin> {
    let v: serde_json::Value = serde_json::from_slice(json).unwrap_or_default();
    let place = |r: &serde_json::Value| match (r["kind"].as_str(), r["path"].as_str(), r["id"].as_str(), r["name"].as_str()) {
        (Some("packaged"), _, Some(id), _) => format!(r"shell:AppsFolder\{id}"),
        (Some("link" | "file"), Some(p), ..) => p.to_string(),
        (Some("shell"), _, _, Some(n)) => n.to_string(),
        _ => String::new(),
    };
    let small = |v: &serde_json::Value| v.as_str().unwrap_or_default().to_lowercase();
    v["pins"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| Pin { name: p["name"].as_str().unwrap_or_default().into(), exe: small(&p["exe"]), aumid: small(&p["aumid"]), launch: place(&p["launch"]), icon: place(&p["icon"]) })
        .filter(|p| !p.launch.is_empty())
        .collect()
}

/// The shortcuts in a folder, by name, with the program each starts.
fn linked(dir: &Path) -> Vec<Pin> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))).collect();
    all.sort();
    all.iter()
        .map(|p| {
            let exe = target(p).unwrap_or_default();
            let link = p.to_string_lossy().into_owned();
            Pin { name: p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), icon: if exe.is_empty() { link.clone() } else { exe.clone() }, exe: exe.to_lowercase(), aumid: String::new(), launch: link }
        })
        .collect()
}

pub(crate) fn target(link: &Path) -> Option<String> {
    use windows::core::{Interface, HSTRING};
    use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    let _com = crate::com::Com::sta();
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(link.as_os_str()), STGM_READ).ok()?;
        let mut buf = [0u16; 1024];
        l.GetPath(&mut buf, std::ptr::null_mut(), 0).ok()?;
        let s = String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(0)]);
        (!s.is_empty()).then_some(s)
    }
}

/// Whether a window of `exe` (or with this id of its own) belongs to the pin. A Store app's program lies in a folder named after its
/// id. Pure.
fn is_of(pin: &Pin, exe: &str, id: &str) -> bool {
    if !pin.exe.is_empty() && pin.exe == exe || !pin.aumid.is_empty() && pin.aumid == id {
        return true;
    }
    let Some((name, maker)) = pin.aumid.split_once('!').and_then(|(family, _)| family.rsplit_once('_')) else { return false };
    exe.split_once(r"\windowsapps\").and_then(|(_, r)| r.split_once('\\')).is_some_and(|(folder, _)| folder.starts_with(&format!("{name}_")) && folder.ends_with(&format!("__{maker}")))
}

/// Pinned apps first, in their order; then the others in the order they were first seen, so that an icon does not move when its
/// window comes to the front. Pure.
fn arrange(old: &[String], pins: Vec<Task>, mut others: Vec<Task>) -> Vec<Task> {
    others.sort_by_key(|t| old.iter().position(|k| *k == t.key).unwrap_or(usize::MAX));
    pins.into_iter().chain(others).collect()
}

fn read(app: &AppHandle) -> Vec<Task> {
    let front = FRONT.load(Ordering::Relaxed);
    let mut pinned: Vec<(Pin, Task)> = pins()
        .into_iter()
        .map(|p| {
            let key = if p.aumid.contains('!') || p.exe.is_empty() { format!("pin:{}", p.launch.to_lowercase()) } else { p.exe.clone() };
            let t = Task { key, app: p.name.clone(), titles: Vec::new(), icon: icon(&p.icon), active: false, pinned: true, windows: Vec::new(), launch: p.launch.clone() };
            (p, t)
        })
        .collect();
    let mut others: Vec<Task> = Vec::new();
    for w in crate::procs::windows().into_iter().chain(own_windows(app)) {
        let mut exe = w.exe.to_lowercase();
        // a Store app's window belongs to a frame of Windows: the app is known by the id on the window
        let id = if exe.ends_with(r"\applicationframehost.exe") { crate::desks::window_id(HWND(w.hwnd as _)) } else { String::new() };
        if !id.is_empty() {
            exe = id.to_lowercase();
        }
        let active = w.hwnd == front && !unsafe { IsIconic(HWND(w.hwnd as _)) }.as_bool();
        let at = pinned.iter().position(|(p, _)| is_of(p, &exe, &exe));
        let t = match at {
            Some(i) => &mut pinned[i].1,
            None => match others.iter().position(|t| t.key == exe) {
                Some(i) => &mut others[i],
                None => {
                    let (app, icon) = if id.is_empty() { (crate::procs::app_name(&w.exe), icon(&w.exe)) } else { (w.title.clone(), icon(&format!(r"shell:AppsFolder\{id}"))) };
                    others.push(Task { key: exe, app, titles: Vec::new(), icon, active: false, pinned: false, windows: Vec::new(), launch: String::new() });
                    others.last_mut().expect("just added")
                }
            },
        };
        t.windows.push(w.hwnd);
        t.titles.push(w.title);
        t.active |= active;
    }
    let old: Vec<String> = LAST.guard().iter().map(|t| t.key.clone()).collect();
    arrange(&old, pinned.into_iter().map(|p| p.1).collect(), others)
}

fn refresh(app: &AppHandle, gen: u64) {
    if WATCHER_GEN.load(Ordering::SeqCst) != gen {
        return;
    }
    let now = read(app);
    let mut last = LAST.guard();
    if WATCHER_GEN.load(Ordering::SeqCst) != gen {
        return;
    }
    if *last != now {
        *last = now.clone();
        drop(last);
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
        let listed = LAST.guard().iter().any(|t| t.windows.contains(&(h.0 as isize)));
        if !listed && !(IsWindowVisible(h).as_bool() && GetAncestor(h, GA_ROOT) == h) {
            return;
        }
        // a title that spins (a terminal, a page loading) is read at most once a second
        if listed && event == EVENT_OBJECT_NAMECHANGE {
            let _ = PostThreadMessageW(GetCurrentThreadId(), WM_APP, WPARAM(1000), LPARAM(0));
            return;
        }
    }
    let _ = PostThreadMessageW(GetCurrentThreadId(), WM_APP, WPARAM(120), LPARAM(0));
}

fn stop() {
    WATCHER_GEN.fetch_add(1, Ordering::SeqCst);
    let old = WATCHER.swap(0, Ordering::SeqCst);
    if old != 0 {
        let _ = unsafe { PostThreadMessageW(old, WM_QUIT, WPARAM(0), LPARAM(0)) };
    }
}

fn start(app: AppHandle) {
    stop();
    let gen = WATCHER_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = std::thread::Builder::new().name("foolmoon-taskbar".into()).spawn(move || unsafe {
        if WATCHER_GEN.load(Ordering::SeqCst) != gen {
            return;
        }
        // the queue has to be there before anybody is told of the thread
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, WM_USER, WM_USER, PM_NOREMOVE);
        WATCHER.store(GetCurrentThreadId(), Ordering::SeqCst);
        let hooks: Vec<_> = [
            (EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND),
            (EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND),
            (EVENT_OBJECT_DESTROY, EVENT_OBJECT_HIDE),
            (EVENT_OBJECT_NAMECHANGE, EVENT_OBJECT_NAMECHANGE),
            (EVENT_OBJECT_CLOAKED, EVENT_OBJECT_UNCLOAKED),
        ]
        .into_iter()
        .map(|(a, b)| SetWinEventHook(a, b, None, Some(changed), 0, 0, WINEVENT_OUTOFCONTEXT))
        .collect();
        note_front();
        refresh(&app, gen);
        // a burst of events becomes one look, a moment after the first
        let (mut due, mut wait) = (0usize, 0);
        while WATCHER_GEN.load(Ordering::SeqCst) == gen && GetMessageW(&mut m, None, 0, 0).0 > 0 {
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
                refresh(&app, gen);
            } else {
                DispatchMessageW(&m);
            }
        }
        if due != 0 {
            let _ = KillTimer(None, due);
        }
        for h in hooks {
            let _ = UnhookWinEvent(h);
        }
    });
}

/// Turns the listening on or off and gives the apps there are now.
#[tauri::command]
pub async fn taskbar_set(app: AppHandle, on: bool) -> Vec<Task> {
    let _ = tauri::async_runtime::spawn_blocking({
        let app = app.clone();
        move || {
            if let Some(w) = app.get_webview_window("notch") {
                crate::notch::set_isles(&w, on);
            }
            dock_link(&app, on)
        }
    })
    .await;
    if !on {
        stop();
        LAST.guard().clear();
        *ICONS.guard() = None;
        return Vec::new();
    }
    note_front();
    let a = app.clone();
    let now = tauri::async_runtime::spawn_blocking(move || read(&a)).await.unwrap_or_default();
    *LAST.guard() = now.clone();
    start(app);
    now
}

/// A click on an app: it starts when it is not running. None of its windows in front: the last used comes up. One in front: the next
/// of its windows, or with only one it is put away.
#[tauri::command]
pub async fn taskbar_click(key: String) -> Result<(), String> {
    let Some(t) = LAST.guard().iter().find(|t| t.key == key).cloned() else { return Ok(()) };
    let Some(&first) = t.windows.first() else {
        return tauri::async_runtime::spawn_blocking(move || crate::shell::open(&t.launch, "open")).await.map_err(|e| e.to_string())?;
    };
    let front = FRONT.load(Ordering::Relaxed);
    match t.windows.iter().position(|w| *w == front) {
        // (the last in Windows' order is the one longest out of sight: a click goes through them all)
        Some(_) if t.windows.len() > 1 => {
            crate::procs::bring_front(*t.windows.last().unwrap_or(&first));
        }
        Some(_) if !unsafe { IsIconic(HWND(front as _)) }.as_bool() => {
            let _ = unsafe { ShowWindow(HWND(front as _), SW_MINIMIZE) };
        }
        _ => {
            crate::procs::bring_front(first);
        }
    }
    Ok(())
}

/// The middle button: another window of the app, as on Windows' taskbar.
#[tauri::command]
pub async fn taskbar_more(key: String) -> Result<(), String> {
    let Some(t) = LAST.guard().iter().find(|t| t.key == key).cloned() else { return Ok(()) };
    let what = if !t.launch.is_empty() { t.launch } else if t.key.contains('!') { format!(r"shell:AppsFolder\{}", t.key) } else { t.key };
    tauri::async_runtime::spawn_blocking(move || crate::shell::open(&what, "open")).await.map_err(|e| e.to_string())?
}

/// Whether that is a window of an app on the taskbar: only those can be shown or closed from the list of an app's windows.
fn listed(hwnd: isize) -> bool {
    LAST.guard().iter().any(|t| t.windows.contains(&hwnd))
}

/// One window of an app comes to the front.
#[tauri::command]
pub async fn taskbar_focus(hwnd: isize) {
    if listed(hwnd) {
        crate::procs::bring_front(hwnd);
    }
}

/// One window of an app is asked to close, as its own X does.
#[tauri::command]
pub async fn taskbar_close(hwnd: isize) {
    if listed(hwnd) {
        let _ = unsafe { PostMessageW(Some(HWND(hwnd as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

#[tauri::command]
pub async fn taskbar_start() {
    let _ = tauri::async_runtime::spawn_blocking(crate::winshell::open_start).await;
}

/* ---------- MoonFiles' dock ---------- */

/// The dock answered: it is one that steps aside, and its panels can be asked for.
static DOCK: AtomicBool = AtomicBool::new(false);
static TRAY: Mutex<Vec<TrayIcon>> = Mutex::new(Vec::new());
static LINK: Mutex<Option<foolmoon_core::pipe::Server>> = Mutex::new(None);
const MAX_TRAY_ICONS: usize = 64;
const MAX_TRAY_PNG_LEN: usize = 64 * 1024;

/// A program's icon in the notification area, as the dock tells it.
#[derive(Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TrayIcon {
    key: String,
    id: String,
    #[serde(default)]
    tip: String,
    /// The picture, as a PNG in base64.
    #[serde(default)]
    png: String,
    /// The user keeps it behind the arrow.
    #[serde(default)]
    hidden: bool,
}

#[derive(serde::Deserialize)]
struct FromDock {
    /// The dock has just started and does not know yet that the notch is the taskbar.
    #[serde(default)]
    hello: bool,
    #[serde(default)]
    icons: Vec<TrayIcon>,
}

fn sanitize_tray(mut icons: Vec<TrayIcon>) -> Vec<TrayIcon> {
    icons.truncate(MAX_TRAY_ICONS);
    for ic in &mut icons {
        ic.key = ic.key.chars().take(128).collect();
        ic.id = ic.id.chars().take(128).collect();
        ic.tip = ic.tip.chars().take(256).collect();
        if ic.png.len() > MAX_TRAY_PNG_LEN {
            ic.png.clear();
        }
    }
    icons
}

/// The notch is the taskbar: said here, so that a thread that still tries for the pipe knows when to stop.
static WANTED: AtomicBool = AtomicBool::new(false);

fn dock_link(app: &AppHandle, on: bool) {
    let was = WANTED.swap(on, Ordering::SeqCst);
    if !on {
        LINK.guard().take();
        if was {
            crate::winshell::send_dock_pipe("notch off");
        }
        DOCK.store(false, Ordering::Relaxed);
        TRAY.guard().clear();
        return;
    }
    if !listen(app) && !was {
        // right after an update the FoolMoon before this one may still hold the name
        let app = app.clone();
        std::thread::spawn(move || {
            for _ in 0..40 {
                std::thread::sleep(std::time::Duration::from_millis(500));
                if !WANTED.load(Ordering::SeqCst) {
                    return;
                }
                if listen(&app) {
                    // (asked again, the dock tells the icons again)
                    crate::winshell::send_dock_pipe("notch off");
                    return aside();
                }
            }
            crate::logs::write("foolmoon", "taskbar: another program holds the tray's pipe");
        });
    }
    aside();
}

/// Listens to what the dock tells; false when another program has the name.
fn listen(app: &AppHandle) -> bool {
    let mut link = LINK.guard();
    if link.is_none() {
        let user = std::env::var("USERNAME").unwrap_or_else(|_| "user".into());
        let app = app.clone();
        let made = foolmoon_core::pipe::serve(&format!(r"\\.\pipe\foolmoon-tray-{user}"), 2, move |line| {
            let Ok(said) = serde_json::from_str::<FromDock>(line) else { return String::new() };
            if !WANTED.load(Ordering::SeqCst) {
                return String::new();
            }
            if said.hello {
                std::thread::spawn(aside);
                return String::new();
            }
            let icons = sanitize_tray(said.icons);
            DOCK.store(true, Ordering::Relaxed);
            *TRAY.guard() = icons.clone();
            let _ = app.emit_to("notch", "tray-icons", icons);
            String::new()
        });
        *link = made.ok();
    }
    link.is_some()
}

/// Asks the dock to leave the main screen to the notch until this program ends.
fn aside() {
    if !WANTED.load(Ordering::SeqCst) {
        return;
    }
    crate::winshell::send_dock_pipe(&format!("notch {}", std::process::id()));
}

/// Windows' own shell is there to open its panels. The dock may have a window of the same class before Explorer's.
fn explorer() -> bool {
    let mut at = None;
    while let Ok(h) = unsafe { FindWindowExW(None, at, w!("Shell_TrayWnd"), None) } {
        if crate::procs::exe_of_window(h).is_some_and(|e| e.to_lowercase().ends_with(r"\explorer.exe")) {
            return true;
        }
        at = Some(h);
    }
    false
}

#[derive(serde::Serialize)]
pub struct Tray {
    volume: u32,
    muted: bool,
    battery: Option<u8>,
    charging: bool,
    icons: Vec<TrayIcon>,
}

/// What the island by the clock shows.
#[tauri::command]
pub async fn taskbar_tray() -> Option<Tray> {
    tauri::async_runtime::spawn_blocking(|| {
        let (volume, muted) = crate::system::volume().unwrap_or_default();
        let power = crate::procs::power();
        Some(Tray { volume, muted, battery: power.map(|p| p.0), charging: power.is_some_and(|p| p.1), icons: TRAY.guard().clone() })
    })
    .await
    .ok()
    .flatten()
}

/// Quick settings or the notifications: the dock's where it is the taskbar, else Windows' own (Win+A, Win+N), and without either
/// the page of Windows' Settings.
#[tauri::command]
pub async fn taskbar_panel(which: String) {
    let notices = which == "notices";
    let _ = tauri::async_runtime::spawn_blocking(move || {
        if DOCK.load(Ordering::Relaxed) && crate::winshell::send_dock_pipe(if notices { "notifications" } else { "controls" }) {
            return;
        }
        if !explorer() {
            let _ = crate::shell::open(if notices { "ms-settings:notifications" } else { "ms-settings:network" }, "open");
            return;
        }
        crate::winkey::press_combo(windows::Win32::UI::Input::KeyboardAndMouse::MOD_WIN.0, if notices { b'N' } else { b'A' }.into());
    })
    .await;
}

/// A click on a program's icon in the notification area; `rect` is where it is drawn (page pixels). The dock hands it on.
#[tauri::command]
pub async fn taskbar_icon(window: tauri::WebviewWindow, key: String, id: String, kind: String, rect: [f64; 4]) {
    if !matches!(kind.as_str(), "left" | "double" | "right" | "middle") {
        return;
    }
    let (Ok(at), Ok(s)) = (window.outer_position(), window.scale_factor()) else { return };
    let px = |v: f64, from: i32| from + (v * s).round() as i32;
    let r = [px(rect[0], at.x), px(rect[1], at.y), px(rect[2], at.x), px(rect[3], at.y)];
    let _ = tauri::async_runtime::spawn_blocking(move || {
        // the program behind the icon opens its menu in front, which only who has just been clicked may allow
        let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        crate::winshell::send_dock_pipe(&serde_json::json!({ "tray": { "key": key, "id": id, "kind": kind, "rect": r } }).to_string());
    })
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(key: &str) -> Task {
        Task { key: key.into(), app: String::new(), titles: vec![], icon: None, active: false, pinned: false, windows: vec![], launch: String::new() }
    }

    #[test]
    fn icons_keep_their_places_and_new_ones_go_to_the_end() {
        let old = ["p", "a", "b", "c"].map(String::from);
        let got: Vec<String> = arrange(&old, vec![t("p")], vec![t("new"), t("c"), t("a")]).into_iter().map(|t| t.key).collect();
        assert_eq!(got, ["p", "a", "c", "new"]);
    }

    #[test]
    fn a_window_finds_its_pin() {
        let exe = Pin { exe: r"c:\zen\zen.exe".into(), aumid: "c8a7".into(), ..Pin::default() };
        assert!(is_of(&exe, r"c:\zen\zen.exe", "") && is_of(&exe, "", "c8a7") && !is_of(&exe, r"c:\zen\other.exe", ""));
        let store = Pin { aumid: "microsoft.outlookforwindows_8wekyb3d8bbwe!app".into(), ..Pin::default() };
        assert!(is_of(&store, r"c:\program files\windowsapps\microsoft.outlookforwindows_1.2.3_x64__8wekyb3d8bbwe\olk.exe", ""));
        assert!(!is_of(&store, r"c:\program files\windowsapps\microsoft.outlook_1.2.3_x64__8wekyb3d8bbwe\olk.exe", ""));
        // a pin nothing is known of takes nobody's window
        assert!(!is_of(&Pin::default(), "", ""));
    }

    #[test]
    fn the_docks_pins_are_read() {
        let j = br#"{"version":1,"pins":[{"name":"Zen","aumid":"C8","exe":"C:\\Zen\\zen.exe","launch":{"kind":"link","path":"C:\\p\\Zen.lnk"},"icon":{"kind":"file","path":"C:\\Zen\\zen.exe"}},
            {"name":"Mail","aumid":"m_1!a","exe":null,"launch":{"kind":"packaged","id":"M_1!A"},"icon":{"kind":"packaged","id":"M_1!A"}},{"name":"broken"}]}"#;
        let p = dock_pins(j);
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].exe.as_str(), p[0].launch.as_str()), (r"c:\zen\zen.exe", r"C:\p\Zen.lnk"));
        assert_eq!(p[1].launch, r"shell:AppsFolder\M_1!A");
        assert!(dock_pins(b"nonsense").is_empty());
    }

    #[test]
    fn tray_icons_are_bounded() {
        let mut many: Vec<TrayIcon> = (0..100).map(|i| TrayIcon { key: format!("k{i}"), id: "1".into(), tip: "t".repeat(400), png: "a".repeat(MAX_TRAY_PNG_LEN + 10), hidden: false }).collect();
        many = sanitize_tray(many);
        assert_eq!(many.len(), MAX_TRAY_ICONS);
        assert_eq!(many[0].tip.chars().count(), 256);
        assert!(many[0].png.is_empty());
    }
}

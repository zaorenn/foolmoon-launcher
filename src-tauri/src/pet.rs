//! Moon Pet: a little moon that lives on top of the taskbar.
//!
//! The pet's look and mood live in the web page (src/pet); this side owns the window: walking
//! it along the taskbar, letting it fall back down after the user drags it somewhere, letting
//! clicks through everywhere except the pet itself, and telling the page where the cursor is,
//! whether the user is away and whether a fullscreen app (a game, a film) wants the screen.

use crate::Lock;
use serde::Serialize;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetLastInputInfo, LASTINPUTINFO, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SystemParametersInfoW, SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};

/// A 3D character and the pictures that lie beside it, for the studio: how long the list is (four bytes), the list ([[name, bytes], …]), and
/// the files one after another. `path` was dropped on the window; without it the user chooses. Nothing when they chose nothing.
#[tauri::command]
pub async fn pet_bring(window: WebviewWindow, path: Option<String>) -> Result<tauri::ipc::Response, String> {
    let owner = window.hwnd().ok().map(|h| h.0 as isize).unwrap_or(0);
    let go = move || {
        let chosen = match path {
            Some(p) => vec![p],
            None => crate::dialog::pick_files(owner, &crate::tools::t("3B karakterin: FBX, VRM ya da GLB", "Your 3D character: FBX, VRM or GLB")),
        };
        if chosen.is_empty() { Ok(vec![]) } else { brought(&chosen) }
    };
    tauri::async_runtime::spawn_blocking(go).await.map_err(|e| e.to_string())?.map(tauri::ipc::Response::new)
}

const FIGURE: &[&str] = &["fbx", "vrm", "glb"];
const PICTURE: &[&str] = &["png", "jpg", "jpeg", "webp", "tga"];

fn brought(chosen: &[String]) -> Result<Vec<u8>, String> {
    let is = |p: &Path, l: &[&str]| p.extension().is_some_and(|e| l.iter().any(|x| e.eq_ignore_ascii_case(x)));
    let paths: Vec<PathBuf> = chosen.iter().map(PathBuf::from).collect();
    let main = paths.iter().find(|p| is(p, FIGURE)).ok_or("kind")?;
    if std::fs::metadata(main).map_err(|e| e.to_string())?.len() > 80 << 20 {
        return Err("big".into());
    }
    let body = std::fs::read(main).map_err(|e| e.to_string())?;
    let mut beside: Vec<PathBuf> = paths.iter().filter(|p| is(p, PICTURE)).cloned().collect();
    // an FBX often only names its pictures: they lie beside it or in a folder of their own there
    if is(main, &["fbx"]) {
        let here = main.parent().unwrap_or(Path::new(""));
        let low = |p: &Path| p.file_name().unwrap_or_default().to_string_lossy().to_lowercase();
        let all = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().take(2000).map(|e| e.path()).collect::<Vec<_>>();
        let named = |p: &Path| ["tex", "map", "material", "image"].iter().any(|w| low(p).contains(w)) || low(p).ends_with(".fbm");
        let mut places = vec![here.to_path_buf()];
        places.extend(all(here).into_iter().chain(here.parent().map(&all).unwrap_or_default()).filter(|p| named(p) && p.is_dir()));
        let mut more: Vec<PathBuf> = places.iter().flat_map(|d| all(d)).filter(|p| is(p, PICTURE) && !beside.contains(p)).collect();
        // those it names come first
        let text = String::from_utf8_lossy(&body).to_lowercase();
        more.sort_by_key(|p| !text.contains(&p.file_stem().unwrap_or_default().to_string_lossy().to_lowercase()));
        beside.extend(more.into_iter().take(60));
    }
    let mut list = vec![json!([main.file_name().unwrap_or_default().to_string_lossy(), body.len()])];
    let (mut files, mut room) = (body, 200usize << 20);
    for p in beside {
        let long = std::fs::metadata(&p).map(|m| m.len() as usize).unwrap_or(usize::MAX);
        if long > room {
            continue;
        }
        if let Ok(b) = std::fs::read(&p) {
            room = room.saturating_sub(b.len());
            list.push(json!([p.file_name().unwrap_or_default().to_string_lossy(), b.len()]));
            files.extend(b);
        }
    }
    let head = serde_json::to_vec(&list).map_err(|e| e.to_string())?;
    Ok([&(head.len() as u32).to_le_bytes()[..], &head, &files].concat())
}

pub const LABEL: &str = "pet";
/// Window size in CSS pixels; the moon itself is smaller, the rest is room for hops,
/// speech bubbles and the menu.
const SIZE: f64 = 220.0;
/// Taller than wide: a figure stands on the taskbar with its words above its head. What is empty lets clicks through.
const HIGH: f64 = 340.0;

#[derive(Default)]
struct State {
    /// Walk target (physical x of the window's left edge) and speed in CSS px per second.
    target: Option<(f64, f64)>,
    /// Where the walk has really got to, between whole pixels: a step is often less than one, and
    /// starting each one from the window's rounded position would leave the pet walking on the spot.
    walk_x: Option<f64>,
    vy: f64,
    /// Pet rectangle in CSS px inside the window (x, y, w, h), for click-through.
    hit: (f64, f64, f64, f64),
    away: bool,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut State) -> R) -> R {
    let mut g = STATE.guard();
    f(g.get_or_insert_with(State::default))
}

#[derive(Serialize, Clone)]
struct Step {
    moving: bool,
    dir: i8,
    falling: bool,
}

/// Physical work area of the primary screen (the desktop minus the taskbar).
fn work_area() -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut RECT as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    }
    r
}

/// No part of the rectangle at (x, y) is on any screen.
pub(crate) fn on_no_screen(x: f64, y: f64, w: f64, h: f64) -> bool {
    use windows::Win32::Graphics::Gdi::{MonitorFromRect, MONITOR_DEFAULTTONULL};
    let r = RECT { left: x as i32, top: y as i32, right: (x + w) as i32, bottom: (y + h) as i32 };
    unsafe { MonitorFromRect(&r, MONITOR_DEFAULTTONULL) }.is_invalid()
}

fn ground(win: &WebviewWindow) -> f64 {
    let scale = win.scale_factor().unwrap_or(1.0);
    work_area().bottom as f64 - HIGH * scale + 6.0 * scale
}

pub fn open(app: &AppHandle) {
    // docked in the notch, the pet is drawn there and needs no window of its own
    if app.get_webview_window(LABEL).is_some() || crate::settings::stored().pet_home == "notch" {
        return;
    }
    let built = tauri::WebviewWindowBuilder::new(app, LABEL, tauri::WebviewUrl::App("pet.html".into()))
        .title("Moon Pet")
        .inner_size(SIZE, HIGH)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .focusable(false)
        .position(crate::glass::OFF_SCREEN, crate::glass::OFF_SCREEN)
        .build();
    if let Ok(w) = built {
        crate::glass::no_window_to_switch_to(&w);
        let scale = w.scale_factor().unwrap_or(1.0);
        let wa = work_area();
        let x = wa.right as f64 - (SIZE + 140.0) * scale;
        let _ = w.set_position(PhysicalPosition::new(x as i32, ground(&w) as i32));
        let _ = w.set_ignore_cursor_events(true);
    }
}

/// Docks the pet in the notch or brings it back to the taskbar, and remembers the choice.
/// Blocking (it saves the settings): call it off the main thread.
pub fn set_home(app: &AppHandle, docked: bool) {
    let mut s = crate::settings::get();
    s.pet_home = if docked { "notch".into() } else { String::new() };
    s.pet_off = false;
    crate::settings::set(s);
    let a = app.clone();
    let _ = app.run_on_main_thread(move || if docked { close(&a) } else { open(&a) });
}

/// The pet was pulled out of the notch: its window follows the cursor until the button is let go.
static FOLLOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn undock(app: &AppHandle) {
    FOLLOW.store(true, std::sync::atomic::Ordering::Relaxed);
    set_home(app, false);
}

/// Is a point (physical pixels) on the notch, give or take `margin`?
fn on_notch(app: &AppHandle, x: i32, y: i32, margin: f64) -> bool {
    crate::notch::pill_on_screen(app).is_some_and(|(l, t, r, b)| {
        let (x, y) = (x as f64, y as f64);
        x >= l - margin && x <= r + margin && y >= t - margin && y <= b + margin
    })
}

pub fn close(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.close();
    }
}

/// Walk to `x` (0 = left edge of the screen, 1 = right edge) at `speed` CSS px per second.
pub fn walk(app: &AppHandle, x: f64, speed: f64) {
    let Some(w) = app.get_webview_window(LABEL) else { return };
    let scale = w.scale_factor().unwrap_or(1.0);
    let wa = work_area();
    let span = (wa.right - wa.left) as f64 - SIZE * scale;
    let tx = wa.left as f64 + span * x.clamp(0.0, 1.0);
    with(|s| s.target = Some((tx, speed.clamp(10.0, 400.0))));
}

/// Walks until its middle is over `px`, a physical x on the screen.
pub fn walk_to(app: &AppHandle, px: f64) {
    let Some(w) = app.get_webview_window(LABEL) else { return };
    let (half, wa) = (SIZE * w.scale_factor().unwrap_or(1.0) / 2.0, work_area());
    let tx = (px - half).clamp(wa.left as f64, (wa.right as f64 - 2.0 * half).max(wa.left as f64));
    with(|s| s.target = Some((tx, 190.0)));
}
pub fn arrived() -> bool {
    with(|s| s.target.is_none())
}

pub fn stop() {
    with(|s| {
        s.target = None;
        s.walk_x = None;
    });
}

pub fn set_hit(x: f64, y: f64, w: f64, h: f64) {
    with(|s| s.hit = (x, y, w, h));
}

/// Where the pet stands, 0–1 across the screen.
pub fn spot(app: &AppHandle) -> f64 {
    let Some(w) = app.get_webview_window(LABEL) else { return 0.5 };
    let scale = w.scale_factor().unwrap_or(1.0);
    let wa = work_area();
    let span = ((wa.right - wa.left) as f64 - SIZE * scale).max(1.0);
    w.outer_position().map(|p| ((p.x - wa.left) as f64 / span).clamp(0.0, 1.0)).unwrap_or(0.5)
}

/// How long nobody touches the PC before the sleeping pet stops moving altogether: its breathing
/// drawn twelve times a second is work for the graphics card that nobody is there to see.
const STILL_AFTER_SECS: u64 = 600;

pub(crate) fn idle_secs() -> u64 {
    unsafe {
        let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if GetLastInputInfo(&mut li).as_bool() {
            (GetTickCount().wrapping_sub(li.dwTime) / 1000) as u64
        } else {
            0
        }
    }
}

pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mut through = true;
        let mut last_cursor = (0i32, 0i32);
        let mut last_slow = Instant::now().checked_sub(Duration::from_secs(5)).unwrap_or_else(Instant::now);
        let mut was_idle = false;
        // nobody has been at the PC for a long while: the page stops animating and this loop
        // looks once a second
        let mut was_still = false;
        let mut was_falling = false;
        let mut last_step = Instant::now();
        // a drag of the pet is under way (the window moved while the button was down)
        let mut dragged = false;
        let mut last_pos: Option<PhysicalPosition<i32>> = None;
        let mut over_notch = false;
        // how far it swings while carried (-1 left … 1 right), and what the page was last told
        let mut swing = 0.0f64;
        let mut told_swing = 0.0f64;
        // every frame while it moves, often while the cursor is close (hover, the eyes), rarely otherwise
        let mut near = true;
        // the button was down on the last step: a new press off the pet closes its menu
        let mut was_down = false;
        loop {
            let busy = with(|s| s.target.is_some() || s.vy != 0.0);
            // the menu is open while the page claims the whole window; a click anywhere must be seen
            let menu = with(|s| s.hit.2 >= SIZE - 1.0);
            std::thread::sleep(Duration::from_millis(if busy || was_falling {
                16
            } else if near || menu {
                50
            } else if was_still {
                1000
            } else {
                120
            }));
            let Some(win) = app.get_webview_window(LABEL) else {
                std::thread::sleep(Duration::from_millis(500));
                continue;
            };
            let dt = last_step.elapsed().as_secs_f64().min(0.05);
            last_step = Instant::now();
            let (Ok(pos), Ok(scale)) = (win.outer_position(), win.scale_factor()) else { continue };
            let mut p = POINT::default();
            let _ = unsafe { GetCursorPos(&mut p) };
            let mouse_down = unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } as u16 & 0x8000 != 0;
            let floor = ground(&win);

            // Pulled out of the notch: the pet hangs from the cursor until it is let go.
            if FOLLOW.load(std::sync::atomic::Ordering::Relaxed) {
                let (hx, hy, hw, hh) = with(|s| s.hit);
                let (ax, ay) = if hw > 0.0 { (hx + hw / 2.0, hy + hh / 2.0) } else { (SIZE / 2.0, HIGH - 50.0) };
                let to = PhysicalPosition::new(p.x - (ax * scale) as i32, p.y - (ay * scale) as i32);
                if to != pos {
                    let _ = win.set_position(to);
                }
                if !mouse_down {
                    FOLLOW.store(false, std::sync::atomic::Ordering::Relaxed);
                }
                dragged = true;
                last_pos = Some(to);
                continue;
            }
            // Carried to the notch and let go there, it moves in.
            if mouse_down && last_pos.is_some_and(|l| l != pos) && with(|s| s.target.is_none()) {
                dragged = true;
            }
            // Carried, it swings against the way it is moved, like something held by its top.
            match last_pos {
                Some(l) if dragged && mouse_down => {
                    let v = (pos.x - l.x) as f64 / scale / dt.max(0.008);
                    swing += ((v / 900.0).clamp(-1.0, 1.0) - swing) * 0.35;
                    if swing.abs() < 0.02 {
                        swing = 0.0;
                    }
                }
                _ => swing = 0.0,
            }
            if (swing - told_swing).abs() > 0.04 || (swing == 0.0 && told_swing != 0.0) {
                told_swing = swing;
                let _ = app.emit_to(LABEL, "pet-swing", (swing * 100.0).round() / 100.0);
            }
            last_pos = Some(pos);
            let near_notch = dragged && mouse_down && on_notch(&app, p.x, p.y, 60.0 * scale);
            if near_notch != over_notch {
                over_notch = near_notch;
                let _ = app.emit_to("notch", "pet-near", near_notch);
            }
            if dragged && !mouse_down {
                dragged = false;
                if on_notch(&app, p.x, p.y, 60.0 * scale) {
                    let a = app.clone();
                    std::thread::spawn(move || set_home(&a, true));
                    std::thread::sleep(Duration::from_millis(300));
                    continue;
                }
            }

            // Falling back to the taskbar after a drag, with a little bounce.
            let mut y = pos.y as f64;
            // carry on from the exact spot the last step reached, unless the window was moved since
            let mut x = with(|s| s.walk_x).filter(|w| (w - pos.x as f64).abs() < 1.0).unwrap_or(pos.x as f64);
            let mut falling = false;
            if !mouse_down && y < floor - 1.0 {
                falling = true;
                let vy = with(|s| {
                    s.vy += 2600.0 * scale * dt;
                    s.vy
                });
                y = (y + vy * dt).min(floor);
                if y >= floor {
                    let bounce = with(|s| {
                        s.vy = if s.vy > 900.0 * scale { -s.vy * 0.28 } else { 0.0 };
                        s.vy
                    });
                    let _ = app.emit_to(LABEL, "pet-land", bounce == 0.0);
                    y = floor;
                }
            } else if y > floor + 1.0 {
                y = floor; // the taskbar moved or the screen changed
                with(|s| s.vy = 0.0);
            } else if !mouse_down {
                with(|s| s.vy = 0.0);
            }

            // On no screen at all (the one it was carried to taken away, or the resolution made
            // smaller), resting where nobody can see it: it comes back to the main one's taskbar. One
            // put on another screen on purpose stays there.
            if !mouse_down && !falling && with(|s| s.target.is_none()) && on_no_screen(x, y + (HIGH - SIZE) * scale, SIZE * scale, SIZE * scale) {
                let wa = work_area();
                x = x.clamp(wa.left as f64, (wa.right as f64 - SIZE * scale).max(wa.left as f64));
            }

            // Walking along the taskbar.
            let mut dir = 0i8;
            if let Some((tx, speed)) = with(|s| s.target) {
                if mouse_down && !through {
                    stop();
                } else {
                    let step = speed * scale * dt;
                    let d = tx - x;
                    if d.abs() <= step {
                        x = tx;
                        stop();
                        let _ = app.emit_to(LABEL, "pet-arrived", ());
                    } else {
                        dir = if d > 0.0 { 1 } else { -1 };
                        x += step * dir as f64;
                        with(|s| s.walk_x = Some(x));
                    }
                }
            }
            if x.round() as i32 != pos.x || (y - pos.y as f64).abs() >= 1.0 {
                let _ = win.set_position(PhysicalPosition::new(x.round() as i32, y.round() as i32));
            }
            if dir != 0 || falling != was_falling {
                let _ = app.emit_to(LABEL, "pet-step", Step { moving: dir != 0, dir, falling });
            }
            was_falling = falling;

            // Clicks reach the apps underneath except over the pet itself.
            let (hx, hy, hw, hh) = with(|s| s.hit);
            let cx = (p.x - x as i32) as f64 / scale;
            let cy = (p.y - y as i32) as f64 / scale;
            near = cx > -160.0 && cx < SIZE + 160.0 && cy > -160.0 && cy < HIGH + 160.0;
            let inside = cx >= hx && cx <= hx + hw && cy >= hy && cy <= hy + hh;
            if through == inside && !mouse_down {
                through = !inside;
                let _ = win.set_ignore_cursor_events(through);
                let _ = app.emit_to(LABEL, "pet-hover", inside);
            }
            // The window never takes focus, so a menu on it cannot learn of a click elsewhere itself.
            if mouse_down && !was_down && !inside && menu {
                let _ = app.emit_to(LABEL, "pet-click-away", ());
            }
            was_down = mouse_down;
            // Eyes follow the cursor.
            let rel = ((cx - SIZE / 2.0) as i32, (cy - HIGH + SIZE / 2.0) as i32);
            if (rel.0 - last_cursor.0).abs() > 3 || (rel.1 - last_cursor.1).abs() > 3 {
                last_cursor = rel;
                let _ = app.emit_to(LABEL, "pet-cursor", rel);
            }

            // Slow checks: away from the keyboard, fullscreen apps.
            if last_slow.elapsed() > Duration::from_secs(1) {
                last_slow = Instant::now();
                let secs = idle_secs();
                let idle = secs > 150;
                if idle != was_idle {
                    was_idle = idle;
                    let _ = app.emit_to(LABEL, "pet-idle", idle);
                }
                let still = secs > STILL_AFTER_SECS;
                if still != was_still {
                    was_still = still;
                    let _ = app.emit_to(LABEL, "pet-still", still);
                }
                let away = crate::notch::fills_a_screen(false);
                if with(|s| std::mem::replace(&mut s.away, away)) != away {
                    crate::glass::seen(&win, !away);
                    // the page is not told by Windows that it cannot be seen, and would go on drawing
                    let _ = app.emit_to(LABEL, "pet-away", away);
                }
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_brings_the_pictures_beside_it() {
        let d = std::env::temp_dir().join(format!("fm-bring-{}", std::process::id()));
        for (p, b) in [("model/rin.fbx", "..T_Face_D.."), ("model/T_Face_D.png", "face"), ("model/notes.txt", "no"), ("Textures/T_Hair.tga", "hair"), ("other/x.png", "no")] {
            std::fs::create_dir_all(d.join(p).parent().unwrap()).unwrap();
            std::fs::write(d.join(p), b).unwrap();
        }
        let b = brought(&[d.join("model/rin.fbx").to_string_lossy().into_owned()]).unwrap();
        let n = u32::from_le_bytes(b[..4].try_into().unwrap()) as usize;
        assert_eq!(serde_json::from_slice::<serde_json::Value>(&b[4..4 + n]).unwrap(), json!([["rin.fbx", 12], ["T_Face_D.png", 4], ["T_Hair.tga", 4]]));
        assert_eq!(&b[4 + n..], b"..T_Face_D..facehair");
        assert_eq!(brought(&["C:/x.exe".into()]), Err("kind".into()));
        std::fs::remove_dir_all(&d).unwrap();
    }
}

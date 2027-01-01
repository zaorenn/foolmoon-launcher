//! Göster, öğrensin: the user does a job once while FoolMoon watches, and has it done again with a press or by its name.
//!
//! - It watches only between the press that begins it and the one that ends it, with a paper on the screen that says so. What is done
//!   in FoolMoon's own windows is not part of it.
//! - A password is never taken: in a field for one, only "the user types here" is kept, and the job waits there for their hand.
//! - A click is kept by what was clicked (its name and kind) and only then by its place. Done again, the program in front has to be the
//!   one that was shown, and a button that is not there ends the job with a word; nothing is pressed or typed on a guess.
//! - A job MoonAgent did with its tools can be kept in the same list, when the user says so. Done again, the same tools run with the same
//!   words and no model is needed; what needs the user's yes asks for it each time.
//! - Only the user starts one. Esc or a pull at the mouse stops it. Kept sealed on this PC.

use crate::desks::Seat;
use crate::snap::paper::{self, At, Cut, Say, Told};
use crate::tools::t;
use crate::Lock;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::AppHandle;
use windows::core::BSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetDoubleClickTime, GetKeyState, GetKeyboardLayout, ToUnicodeEx};
use windows::Win32::UI::WindowsAndMessaging::*;

/// The most steps of one job, and the longest it is watched.
const MOST: usize = 300;
const LONGEST: Duration = Duration::from_secs(20 * 60);
/// A key looked at later than this may have gone to another field than the one that has the focus by now.
const LATE: u32 = 400;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Step {
    /// This window comes to the front. `same`: a further window of the program that was there already.
    App { seat: Seat, same: bool },
    Click {
        /// What was clicked, and its kind as Windows numbers them; an empty name is no help in finding it.
        name: String,
        kind: i32,
        /// The place in the window, and in the thing itself, in thousandths.
        at: [i32; 2],
        #[serde(rename = "in")]
        inside: [i32; 2],
        button: String,
        twice: bool,
    },
    Drag { from: [i32; 2], to: [i32; 2] },
    Scroll { at: [i32; 2], down: i32 },
    Keys { keys: String },
    Text { text: String },
    /// Something only the user types.
    Secret,
    /// What MoonAgent did with one of its tools.
    Tool { tool: String, args: serde_json::Value, title: String },
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Did {
    #[serde(flatten)]
    step: Step,
    /// How long after the one before, in milliseconds.
    wait: u32,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Lesson {
    id: String,
    name: String,
    steps: Vec<Did>,
}

static ALL: Mutex<Option<Vec<Lesson>>> = Mutex::new(None);

fn file() -> PathBuf {
    crate::store::dir().join("teach.json")
}
fn with<R>(f: impl FnOnce(&mut Vec<Lesson>) -> R) -> R {
    let mut g = ALL.guard();
    f(g.get_or_insert_with(|| crate::store::parse(&file(), crate::vault::read(&file())).unwrap_or_default()))
}
fn keep() {
    let bytes = with(|l| serde_json::to_vec(l).unwrap_or_default());
    if let Err(e) = crate::vault::write(&file(), &bytes) {
        crate::logs::write("foolmoon", &format!("teach.json: {e}"));
    }
    told();
}
pub fn resave() {
    if file().exists() {
        keep();
    }
}
fn told() {
    crate::moon::emit("teach", serde_json::Value::Null);
}

/* ---------- a job MoonAgent did ---------- */

/// What the last task asked for and did, while it can be kept.
static JUST: Mutex<Option<(String, Vec<Did>)>> = Mutex::new(None);

/// A model begins to think: what it did last is no longer offered. (What is done without one, "keep that" among it, leaves it.)
pub fn begins() {
    if JUST.guard().take().is_some() {
        crate::moon::emit("moon-recipe", serde_json::Value::Null);
    }
}
/// A task went well: `did` are its tools, each with what it was given, in order. Offered only when the same would do the same again: two
/// or more things done, none of them by the picture of the screen, and nothing that was read on the way went into them.
pub fn went_well(asked: &str, did: &[(String, serde_json::Value)]) {
    let mut read = false;
    let mut steps = vec![];
    for (tool, args) in did {
        let (title, kind) = crate::tools::describe(tool, args);
        if crate::computer::describe(tool, args).is_some() {
            return;
        }
        if matches!(kind, "read" | "search" | "think") {
            read = true;
            continue;
        }
        let own = |v: &serde_json::Value| v.as_str().is_none_or(|s| s.is_empty() || crate::decide::theirs(s, asked));
        if read && !args.as_object().is_none_or(|o| o.values().all(own)) || args.to_string().len() > 4000 {
            return;
        }
        steps.push(Did { step: Step::Tool { tool: tool.clone(), args: args.clone(), title }, wait: 0 });
    }
    if (2..=12).contains(&steps.len()) {
        let n = steps.len();
        *JUST.guard() = Some((asked.trim().chars().take(60).collect(), steps));
        crate::moon::emit("moon-recipe", serde_json::json!(n));
    }
}
/// Keeps what MoonAgent just did, under the words it was asked with: the same words do it again.
#[tauri::command]
pub fn teach_keep() -> Result<String, String> {
    let (name, steps) = JUST.guard().take().ok_or_else(|| t("Saklanacak bir iş yok. Birkaç adımlı bir iş bitince söyle.", "There is no job to keep. Say it when a job of a few steps is done."))?;
    let id = format!("{:x}", crate::notes::now());
    with(|l| {
        l.retain(|l| l.name != name);
        l.push(Lesson { id, name: name.clone(), steps });
    });
    keep();
    crate::moon::emit("moon-recipe", serde_json::Value::Null);
    Ok(t(&format!("Sakladım. “{name}” deyince aynısını yaparım."), &format!("Kept. Say “{name}” and I do the same again.")))
}

/* ---------- watching ---------- */

#[derive(Clone, Copy, Debug)]
enum Raw {
    Down { x: i32, y: i32, button: u8 },
    Up { x: i32, y: i32 },
    Wheel { x: i32, y: i32, by: i32 },
    /// A key with what was held, and whether caps lock was on.
    Key { vk: u16, scan: u16, held: Held, caps: bool },
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Held {
    ctrl: bool,
    alt: bool,
    shift: bool,
    win: bool,
    altgr: bool,
}

thread_local! {
    static OUT: RefCell<Option<Sender<(u32, Raw)>>> = const { RefCell::new(None) };
    static HELD: RefCell<Held> = const { RefCell::new(Held { ctrl: false, alt: false, shift: false, win: false, altgr: false }) };
}
/// The thread the hooks live on, while it watches.
static THREAD: AtomicU32 = AtomicU32::new(0);

fn send(time: u32, r: Raw) {
    OUT.with_borrow(|o| {
        if let Some(o) = o {
            let _ = o.send((time, r));
        }
    });
}

/// Made by a program, not by the hand (a key that FoolMoon gave another job counts as the hand's).
fn made(flag: bool, extra: usize) -> bool {
    #[cfg(any(debug_assertions, test))]
    if extra == crate::winkey::TEST_MARK {
        return false;
    }
    flag && extra != crate::keymap::MAPPED
}

unsafe extern "system" fn mouse(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let m = &*(lp.0 as *const MSLLHOOKSTRUCT);
        let (x, y) = (m.pt.x, m.pt.y);
        if !made(m.flags & LLMHF_INJECTED != 0, m.dwExtraInfo) {
            match wp.0 as u32 {
                WM_LBUTTONDOWN => send(m.time, Raw::Down { x, y, button: 0 }),
                WM_RBUTTONDOWN => send(m.time, Raw::Down { x, y, button: 1 }),
                WM_MBUTTONDOWN => send(m.time, Raw::Down { x, y, button: 2 }),
                WM_LBUTTONUP => send(m.time, Raw::Up { x, y }),
                WM_MOUSEWHEEL => send(m.time, Raw::Wheel { x, y, by: (m.mouseData >> 16) as i16 as i32 }),
                _ => {}
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

unsafe extern "system" fn keyboard(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 {
        let k = &*(lp.0 as *const KBDLLHOOKSTRUCT);
        if !made(k.flags.0 & LLKHF_INJECTED.0 != 0, k.dwExtraInfo) {
            let down = k.flags.0 & LLKHF_UP.0 == 0;
            let other = HELD.with_borrow_mut(|h| {
                match k.vkCode as u16 {
                    0x10 | 0xA0 | 0xA1 => h.shift = down,
                    0x11 | 0xA2 | 0xA3 => h.ctrl = down,
                    0xA5 => h.altgr = down,
                    0x12 | 0xA4 => h.alt = down,
                    0x5B | 0x5C => h.win = down,
                    _ => return Some(*h),
                }
                None
            });
            if let (Some(held), true) = (other, down) {
                send(k.time, Raw::Key { vk: k.vkCode as u16, scan: k.scanCode as u16, held, caps: GetKeyState(0x14) & 1 != 0 });
            }
        }
    }
    CallNextHookEx(None, code, wp, lp)
}

/// Turns what the hand does into steps.
struct Watcher {
    ua: IUIAutomation,
    steps: Vec<Did>,
    last: u32,
    /// The window in front as of the last step, and its program.
    at: (isize, String),
    /// Where the button went down, and the step that came of it.
    down: Option<(i32, i32, usize)>,
    /// The last click, for the second of two.
    click: (u32, i32, i32),
    /// What was open in a window is asked beside all this: a browser takes its time.
    later: Vec<(usize, std::thread::JoinHandle<Vec<String>>)>,
    told: Arc<Told>,
}

fn root(h: HWND) -> HWND {
    unsafe { GetAncestor(h, GA_ROOT) }
}
fn ours(h: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid == std::process::id()
}
fn class(h: HWND) -> String {
    let mut b = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut b) }.max(0) as usize;
    String::from_utf16_lossy(&b[..n])
}
/// The taskbar, the Start menu, the desktop: the way to a program. The program itself is the step.
fn way(h: HWND) -> bool {
    let exe = crate::procs::exe_of_window(h).unwrap_or_default().to_lowercase();
    matches!(class(h).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman" | "WorkerW" | "NotifyIconOverflowWindow" | "TopLevelWindowForOverflowXamlIsland" | "XamlExplorerHostIslandWindow" | "TaskListThumbnailWnd")
        || ["startmenuexperiencehost.exe", "searchhost.exe", "shellexperiencehost.exe"].iter().any(|e| exe.ends_with(e))
}

/// A point of a rectangle in thousandths, and back. Pure.
fn part(r: RECT, x: i32, y: i32) -> [i32; 2] {
    let f = |v: i32, a: i32, b: i32| ((v - a) as i64 * 1000 / (b - a).max(1) as i64) as i32;
    [f(x, r.left, r.right), f(y, r.top, r.bottom)]
}
fn whole(r: RECT, p: [i32; 2]) -> (i32, i32) {
    let f = |v: i32, a: i32, b: i32| a + ((v as i64 * (b - a) as i64 + 500) / 1000) as i32;
    (f(p[0], r.left, r.right), f(p[1], r.top, r.bottom))
}

/// The keys as `computer::hotkey` takes them; None for one that is only part of writing. Pure.
fn combo(vk: u16, h: Held) -> Option<String> {
    let plain = match vk {
        0x0D => "enter",
        0x1B => "esc",
        0x09 => "tab",
        0x08 => "backspace",
        0x2E => "delete",
        0x2D => "insert",
        0x24 => "home",
        0x23 => "end",
        0x21 => "pageup",
        0x22 => "pagedown",
        0x25 => "left",
        0x26 => "up",
        0x27 => "right",
        0x28 => "down",
        0x5D => "menu",
        _ => "",
    };
    let key = match vk {
        _ if !plain.is_empty() => plain.to_string(),
        0x70..=0x87 => format!("f{}", vk - 0x6F),
        0x30..=0x39 | 0x41..=0x5A => (vk as u8 as char).to_ascii_lowercase().to_string(),
        0x20 => "space".into(),
        0xBB => "plus".into(),
        0xBD => "minus".into(),
        _ => return None,
    };
    let held = (h.ctrl || h.alt) && !h.altgr || h.win;
    if !held && plain.is_empty() && !(0x70..=0x87).contains(&vk) {
        return None;
    }
    let mut out = String::new();
    for (on, n) in [(h.win, "win+"), (h.ctrl && !h.altgr, "ctrl+"), (h.alt && !h.altgr, "alt+"), (h.shift, "shift+")] {
        if on {
            out += n;
        }
    }
    Some(out + &key)
}

/// The letter a key writes on the keyboard of the window in front.
fn letter(vk: u16, scan: u16, h: Held, caps: bool) -> String {
    let mut s = [0u8; 256];
    for (k, on) in [(0x10, h.shift), (0x11, h.altgr), (0x12, h.altgr)] {
        s[k] = if on { 0x80 } else { 0 };
    }
    s[0x14] = caps as u8;
    unsafe {
        let layout = GetKeyboardLayout(GetWindowThreadProcessId(GetForegroundWindow(), None));
        let mut b = [0u16; 8];
        // (4: the state of an accent being typed stays as it is for the program itself)
        // shortcut: an accent typed as two keys is lost; feed them together when somebody needs it
        let n = ToUnicodeEx(vk as u32, scan as u32, &s, &mut b, 4, Some(layout));
        String::from_utf16_lossy(&b[..n.clamp(0, 8) as usize]).chars().filter(|c| !c.is_control()).collect()
    }
}

impl Watcher {
    /// Whether what is typed now goes into a field for a password. When Windows cannot say, it does.
    fn secret(&self) -> bool {
        unsafe { self.ua.GetFocusedElement().and_then(|e| e.CurrentIsPassword()) }.map_or(true, |p| p.as_bool())
    }
    fn push(&mut self, time: u32, step: Step) {
        let wait = if self.steps.is_empty() { 0 } else { time.wrapping_sub(self.last).clamp(60, 8000) };
        self.last = time;
        self.steps.push(Did { step, wait });
        let n = self.steps.len();
        self.told.say(|s| s.text = t(&format!("{n} adım gördüm"), &format!("{n} step{} seen", if n == 1 { "" } else { "s" })));
    }
    /// The window `h` is the one worked in now.
    fn window(&mut self, time: u32, h: HWND) {
        let now = h.0 as isize;
        if self.at.0 == now {
            return;
        }
        let Some((_, seat)) = crate::desks::open_now().into_iter().find(|w| w.0 == now) else { return };
        let same = self.at.1.eq_ignore_ascii_case(&seat.exe);
        self.at = (now, seat.exe.clone());
        if !same {
            let s = seat.clone();
            self.later.push((self.steps.len(), std::thread::spawn(move || {
                let mut w = [(now, s)];
                crate::deskopen::gather(&mut w);
                let [(_, s)] = w;
                // one page or file, the one that was in front
                if s.open.len() > 1 { crate::page::of(now, &s.exe, &s.title).map(|p| p.url).into_iter().collect() } else { s.open }
            })));
        }
        self.push(time, Step::App { seat, same });
    }
    /// What is under the pointer: its name, its kind and where in it the pointer is. The nearest thing around it that has a name.
    fn thing(&self, x: i32, y: i32) -> (String, i32, [i32; 2]) {
        unsafe {
            let Ok(mut e) = self.ua.ElementFromPoint(POINT { x, y }) else { return Default::default() };
            let walk = self.ua.ControlViewWalker();
            for _ in 0..4 {
                let (name, kind) = (e.CurrentName().unwrap_or_default().to_string(), e.CurrentControlType().map_or(0, |c| c.0));
                if !name.trim().is_empty() || SPACES.contains(&kind) {
                    return (name.chars().take(160).collect(), kind, e.CurrentBoundingRectangle().map_or([500, 500], |r| part(r, x, y)));
                }
                match walk.as_ref().ok().and_then(|w| w.GetParentElement(&e).ok()) {
                    Some(p) => e = p,
                    None => break,
                }
            }
            Default::default()
        }
    }
    fn see(&mut self, time: u32, r: Raw) {
        match r {
            Raw::Down { x, y, button } => {
                let h = root(unsafe { WindowFromPoint(POINT { x, y }) });
                if h.is_invalid() || ours(h) || way(h) {
                    self.down = None;
                    return;
                }
                let twice = button == 0 && time.wrapping_sub(self.click.0) < unsafe { GetDoubleClickTime() } && (x - self.click.1).abs() < 5 && (y - self.click.2).abs() < 5;
                self.click = (if twice { 0 } else { time }, x, y);
                if twice {
                    if let Some(Did { step: Step::Click { twice, .. }, .. }) = self.steps.last_mut() {
                        *twice = true;
                        return;
                    }
                }
                let (name, kind, inside) = self.thing(x, y);
                // (a menu or a list that drops down is a window of its own: the one it belongs to stays the one worked in)
                if unsafe { GetWindow(h, GW_OWNER) }.is_ok_and(|o| !o.is_invalid()) && class(h) != "#32770" || class(h) == "#32768" {
                } else {
                    self.window(time, h);
                }
                let at = part(crate::wm::frame(HWND(self.at.0 as _)), x, y);
                self.down = Some((x, y, self.steps.len()));
                self.push(time, Step::Click { name, kind, at, inside, button: ["left", "right", "middle"][button as usize].into(), twice: false });
            }
            Raw::Up { x, y } => {
                let Some((fx, fy, i)) = self.down.take() else { return };
                if (x - fx).abs().max((y - fy).abs()) > 10 && i + 1 == self.steps.len() {
                    let r = crate::wm::frame(HWND(self.at.0 as _));
                    self.steps[i].step = Step::Drag { from: part(r, fx, fy), to: part(r, x, y) };
                }
            }
            Raw::Wheel { x, y, by } => {
                let h = root(unsafe { WindowFromPoint(POINT { x, y }) });
                if h.is_invalid() || ours(h) || way(h) {
                    return;
                }
                if let Some(Did { step: Step::Scroll { down, .. }, .. }) = self.steps.last_mut().filter(|d| matches!(&d.step, Step::Scroll { down, .. } if (*down > 0) == (by < 0))) {
                    *down -= by;
                    self.last = time;
                    return;
                }
                self.window(time, h);
                self.push(time, Step::Scroll { at: part(crate::wm::frame(h), x, y), down: -by });
            }
            Raw::Key { vk, scan, held, caps } => {
                let h = root(crate::fg::front_now());
                if h.is_invalid() || ours(h) || way(h) {
                    return;
                }
                let keys = combo(vk, held);
                // (the keys that lead to another program: its window is the step)
                if held.win || matches!(keys.as_deref(), Some("alt+tab" | "alt+shift+tab")) {
                    return;
                }
                self.window(time, h);
                let late = unsafe { windows::Win32::System::SystemInformation::GetTickCount() }.wrapping_sub(time) > LATE;
                let last = self.steps.last().map(|d| &d.step);
                let writes = keys.is_none() || matches!(vk, 0x08 | 0x2E) && !held.ctrl;
                if writes && (late && last == Some(&Step::Secret) || self.secret() || late && !matches!(last, Some(Step::Text { .. }))) {
                    if last != Some(&Step::Secret) {
                        self.push(time, Step::Secret);
                    }
                    return;
                }
                if let Some(keys) = keys {
                    if let (0x08, false, Some(Did { step: Step::Text { text }, .. })) = (vk, held.ctrl, self.steps.last_mut()) {
                        text.pop();
                        if text.is_empty() {
                            self.steps.pop();
                        }
                        return;
                    }
                    return self.push(time, Step::Keys { keys });
                }
                let c = letter(vk, scan, held, caps);
                if c.is_empty() {
                    return;
                }
                if let Some(Did { step: Step::Text { text }, .. }) = self.steps.last_mut() {
                    text.push_str(&c);
                    self.last = time;
                    return;
                }
                self.push(time, Step::Text { text: c });
            }
        }
    }
    fn done(mut self) -> Vec<Did> {
        for (i, j) in std::mem::take(&mut self.later) {
            if let (Ok(o), Some(Did { step: Step::App { seat, .. }, .. })) = (j.join(), self.steps.get_mut(i)) {
                seat.open = o;
            }
        }
        // a program that was only passed through is no step
        let mut out: Vec<Did> = Vec::new();
        for d in self.steps {
            if matches!(d.step, Step::App { same: false, .. }) && matches!(out.last(), Some(Did { step: Step::App { .. }, .. })) {
                out.pop();
            }
            out.push(d);
        }
        out
    }
}

/// Kinds of things one works in rather than presses, where the place counts and not the name: an edit field, a page, a list, a pane,
/// a picture, something of the program's own.
const SPACES: [i32; 8] = [50004, 50030, 50033, 50008, 50006, 50025, 50032, 50026];

pub fn watching() -> bool {
    THREAD.load(SeqCst) != 0
}

/// Begins to watch, or ends it. What was seen is kept and shown.
pub fn toggle(app: &AppHandle) -> Result<(), String> {
    let id = THREAD.load(SeqCst);
    if id != 0 {
        let _ = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        return Ok(());
    }
    if RUNS.load(SeqCst) {
        return Err(t("Önce süren iş bitsin.", "Let the job that runs end first."));
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let steps = watch();
        told();
        if steps.is_empty() {
            return crate::snap::tell(t("Bir şey yapmadın, kaydetmedim.", "Nothing was done, so nothing is kept."));
        }
        let id = format!("{:x}", crate::notes::now());
        let name = with(|l| {
            let n = l.len() + 1;
            let name = t(&format!("Öğrendiğim {n}"), &format!("Learned {n}"));
            l.push(Lesson { id: id.clone(), name: name.clone(), steps });
            name
        });
        keep();
        crate::logs::write("foolmoon", &format!("a job was shown: {name}"));
        crate::run_command(&app, "teach");
    });
    Ok(())
}

fn watch() -> Vec<Did> {
    let (tx, rx): (_, Receiver<(u32, Raw)>) = channel();
    OUT.set(Some(tx));
    HELD.set(Held::default());
    let me = unsafe { GetCurrentThreadId() };
    unsafe {
        let mut m = MSG::default();
        let _ = PeekMessageW(&mut m, None, 0, 0, PM_NOREMOVE); // (so that it has a queue to be told to end)
    }
    if THREAD.compare_exchange(0, me, SeqCst, SeqCst).is_err() {
        return vec![];
    }
    told();
    let paper = Told::new(Say { head: t("İzliyorum", "Watching"), text: t("İşi bir kez yap", "Do the job once"), under: t("Bitince ✓’e bas. Parolalar kaydedilmez.", "Press ✓ when it is done. Passwords are not kept."), ..Default::default() });
    let p = paper.clone();
    std::thread::spawn(move || {
        let r = crate::wm::frame(crate::fg::front_now());
        let cut = Cut { wide: 300., rows: 0, size: 15., buttons: &[paper::CHECK], beat: 150 };
        paper::show(p, cut, At::High(((r.left + r.right) / 2, (r.top + r.bottom) / 2)), |_| true);
        let id = THREAD.load(SeqCst);
        if id != 0 {
            let _ = unsafe { PostThreadMessageW(id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        }
    });
    let p = paper.clone();
    let work = std::thread::spawn(move || {
        let _com = crate::com::Com::mta();
        let ua: IUIAutomation = unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok()?;
        let mut w = Watcher { ua, steps: vec![], last: 0, at: (0, String::new()), down: None, click: (0, 0, 0), later: vec![], told: p };
        while let Ok((time, r)) = rx.recv() {
            if w.steps.len() < MOST {
                w.see(time, r);
            }
        }
        Some(w.done())
    });
    unsafe {
        let module = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).ok().map(|m| m.into());
        let hooks = [SetWindowsHookExW(WH_MOUSE_LL, Some(mouse), module, 0), SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard), module, 0)];
        SetTimer(None, 0, LONGEST.as_millis() as u32, None);
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 && m.message != WM_TIMER {}
        for h in hooks.into_iter().flatten() {
            let _ = UnhookWindowsHookEx(h);
        }
    }
    OUT.set(None);
    paper.away();
    let steps = work.join().ok().flatten().unwrap_or_default();
    THREAD.store(0, SeqCst);
    steps
}

/* ---------- doing it again ---------- */

static RUNS: AtomicBool = AtomicBool::new(false);

struct Hand {
    told: Arc<Told>,
    stop: Arc<AtomicBool>,
    /// Where the pointer was left.
    left: Option<(i32, i32)>,
    /// The window worked in, and its program.
    at: (HWND, String),
}

fn pointer() -> (i32, i32) {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}
fn held(vk: i32) -> bool {
    (unsafe { GetAsyncKeyState(vk) }) as u16 & 0x8000 != 0
}

impl Hand {
    /// Sleeps, and says whether the user wants it to end.
    fn rest(&self, ms: u64) -> Result<(), String> {
        let end = Instant::now() + Duration::from_millis(ms);
        loop {
            let p = pointer();
            let pulled = self.left.is_some_and(|l| (l.0 - p.0).abs().max((l.1 - p.1).abs()) > 60);
            if self.stop.load(SeqCst) || held(0x1B) || pulled {
                return Err(t("Durdurdun.", "You stopped it."));
            }
            let Some(left) = end.checked_duration_since(Instant::now()).filter(|d| !d.is_zero()) else { return Ok(()) };
            std::thread::sleep(left.min(Duration::from_millis(40)));
        }
    }
    /// Tries something until it is there, for at most `secs`.
    fn until<T>(&self, secs: u64, mut f: impl FnMut() -> Option<T>) -> Result<Option<T>, String> {
        let end = Instant::now() + Duration::from_secs(secs);
        loop {
            if let Some(v) = f() {
                return Ok(Some(v));
            }
            if Instant::now() > end {
                return Ok(None);
            }
            self.rest(250)?;
        }
    }
    /// The window that has to be in front is; a dialog of the same program will do.
    fn front(&mut self) -> Result<(), String> {
        let right = |exe: &str| {
            let h = root(crate::fg::front_now());
            (crate::procs::exe_of_window(h).is_some_and(|e| e.eq_ignore_ascii_case(exe)) || is_framed(h, exe)).then_some(h)
        };
        if right(&self.at.1).is_none() {
            crate::fg::activate(self.at.0);
        }
        let exe = self.at.1.clone();
        let h = self.until(3, || right(&exe))?.ok_or_else(|| t("Öndeki pencere gösterdiğin program değil.", "The window in front is not the program you showed."))?;
        self.at.0 = h;
        Ok(())
    }

    fn app(&mut self, app: &AppHandle, seat: &Seat, same: bool) -> Result<(), String> {
        // the best of the open windows of that program; one of another paper does not count
        let find = |exact: bool| {
            let l = crate::desks::open_now();
            crate::desks::best(seat, &l).filter(|(_, s)| crate::deskopen::suits(seat, s) && (!exact || crate::desks::alike(&seat.title, &s.title) > 40)).cloned()
        };
        let got = if same {
            // a dialog comes up by itself; when it does not, the work goes on in the window there is
            self.until(6, || find(true))?
        } else {
            match find(false) {
                Some((h, s)) => {
                    if !seat.open.is_empty() {
                        crate::deskopen::fill(h, &s, seat);
                        self.rest(700)?;
                    }
                    Some((h, s))
                }
                None => {
                    crate::desks::start(app, seat)?;
                    Some(self.until(25, || find(false))?.ok_or_else(|| t(&format!("{} açılmadı.", seat.name), &format!("{} did not open.", seat.name)))?)
                }
            }
        };
        if let Some((h, s)) = got {
            crate::procs::bring_front(h);
            self.at = (HWND(h as _), s.exe);
            self.rest(350)?;
        }
        Ok(())
    }

    /// Where to click: on the thing of that name and kind nearest to where it was.
    fn aim(&self, name: &str, kind: i32, at: [i32; 2], inside: [i32; 2]) -> Result<(i32, i32), String> {
        let frame = crate::wm::frame(self.at.0);
        let place = whole(frame, at);
        if kind == 0 || name.trim().is_empty() || SPACES.contains(&kind) && kind != 50004 {
            return Ok(place);
        }
        let exe = self.at.1.clone();
        let look = || unsafe {
            let ua: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
            let is = |p, v: VARIANT| ua.CreatePropertyCondition(p, &v).ok();
            let c = ua.CreateAndCondition(&is(UIA_NamePropertyId, VARIANT::from(BSTR::from(name)))?, &is(UIA_ControlTypePropertyId, kind.into())?).ok()?;
            // a menu that dropped down is a window of its own
            let tops = crate::procs::tops(&exe);
            let mut best: Option<(i64, (i32, i32))> = None;
            for h in std::iter::once(self.at.0).chain(tops) {
                let Ok(all) = ua.ElementFromHandle(h).and_then(|e| e.FindAll(TreeScope_Descendants, &c)) else { continue };
                for i in 0..all.Length().unwrap_or(0) {
                    let Ok(e) = all.GetElement(i) else { continue };
                    let r = e.CurrentBoundingRectangle().unwrap_or_default();
                    if r.right <= r.left || r.bottom <= r.top || e.CurrentIsOffscreen().is_ok_and(|o| o.as_bool()) || !e.CurrentIsEnabled().is_ok_and(|o| o.as_bool()) {
                        continue;
                    }
                    let p = whole(r, inside);
                    let far = ((p.0 - place.0) as i64).pow(2) + ((p.1 - place.1) as i64).pow(2);
                    if best.is_none_or(|b| far < b.0) {
                        best = Some((far, p));
                    }
                }
                if best.is_some() {
                    break;
                }
            }
            best.map(|b| b.1)
        };
        match self.until(8, look)? {
            Some(p) => Ok(p),
            // a field may be called after what stands in it
            None if kind == 50004 => Ok(place),
            None => Err(t(&format!("“{name}” bulunamadı."), &format!("“{name}” was not found."))),
        }
    }

    /// Any step but that of a window.
    fn step(&mut self, s: &Step) -> Result<(), String> {
        self.front()?;
        match s {
            Step::App { .. } | Step::Tool { .. } => {}
            Step::Click { name, kind, at, inside, button, twice } => {
                let p = self.aim(name, *kind, *at, *inside)?;
                // (it may have been covered or changed while it was looked for)
                let under = root(unsafe { WindowFromPoint(POINT { x: p.0, y: p.1 }) });
                if !crate::procs::exe_of_window(under).is_some_and(|e| e.eq_ignore_ascii_case(&self.at.1)) && !is_framed(under, &self.at.1) {
                    return Err(t("Tıklanacak yerin üstünde başka bir pencere var.", "Another window lies over the place to click."));
                }
                crate::computer::click(p.0, p.1, button, *twice);
            }
            Step::Drag { from, to } => {
                let r = crate::wm::frame(self.at.0);
                crate::computer::drag(whole(r, *from), whole(r, *to));
            }
            Step::Scroll { at, down } => {
                let p = whole(crate::wm::frame(self.at.0), *at);
                crate::computer::move_to(p.0, p.1);
                crate::computer::scroll((*down + down.signum() * 60) / 120, 0);
            }
            Step::Keys { keys } => crate::computer::hotkey(keys)?,
            Step::Text { text } => crate::snippets::type_plain(text),
            Step::Secret => return self.user_types(),
        }
        self.left = Some(pointer());
        Ok(())
    }

    /// The user's own turn: it goes on when they have typed and paused for a moment.
    fn user_types(&mut self) -> Result<(), String> {
        self.told.say(|s| s.under = t("Burayı sen yaz, gerisi bende.", "Type this part yourself, I do the rest."));
        self.left = None;
        let typing = || (0x30..=0x5A).chain(0x60..=0x6F).chain(0xBA..=0xDF).any(held);
        let (begun, mut last) = (Instant::now(), None::<Instant>);
        while last.is_none_or(|l| l.elapsed() < Duration::from_millis(2500)) {
            if typing() {
                last = Some(Instant::now());
            }
            if begun.elapsed() > Duration::from_secs(120) {
                return Err(t("Parola yazılmadı.", "The password was not typed."));
            }
            self.rest(25)?;
        }
        self.left = Some(pointer());
        Ok(())
    }
}

/// A Store app's window belongs to a frame of Windows.
fn is_framed(h: HWND, exe: &str) -> bool {
    exe.to_lowercase().ends_with("applicationframehost.exe") && class(h) == "ApplicationFrameWindow"
}

/// Does a job again, from the press that asked for it to its last step.
pub fn run(app: &AppHandle, id: &str) -> Result<(), String> {
    let l = with(|l| l.iter().find(|l| l.id == id).cloned()).ok_or_else(|| t("Bu iş artık yok.", "That job is gone."))?;
    if watching() || RUNS.swap(true, SeqCst) {
        return Err(t("Önce süren iş bitsin.", "Let the job that runs end first."));
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let _com = crate::com::Com::mta();
        let stop = Arc::new(AtomicBool::new(false));
        let told = Told::new(Say { head: l.name.clone(), text: t("Başlıyor…", "Starting…"), under: t("Esc ya da fareyi çekmen durdurur.", "Esc or a pull at the mouse stops it."), ..Default::default() });
        let (p, s) = (told.clone(), stop.clone());
        std::thread::spawn(move || {
            paper::show(p, Cut { wide: 330., rows: 0, size: 14., buttons: &[paper::CLOSE], beat: 120 }, At::High(pointer()), |_| true);
            s.store(true, SeqCst);
        });
        // (the keys that asked for it are let go first, and the launcher is gone)
        crate::fg::wait_while(crate::fg::modifiers_held, Duration::from_secs(3));
        std::thread::sleep(Duration::from_millis(350));
        let h = root(crate::fg::front_now());
        let mut hand = Hand { told: told.clone(), stop, left: Some(pointer()), at: (h, crate::procs::exe_of_window(h).unwrap_or_default()) };
        let n = l.steps.len();
        let tools = l.steps.iter().any(|d| matches!(d.step, Step::Tool { .. }));
        if tools {
            crate::undo::begin(&l.name);
        }
        let mut r = Ok(());
        for (i, d) in l.steps.iter().enumerate() {
            told.say(|s| s.text = format!("{}/{n} · {}", i + 1, words(&d.step)));
            r = hand.rest(d.wait.min(1200) as u64).and_then(|()| match &d.step {
                Step::App { seat, same } => hand.app(&app, seat, *same),
                Step::Tool { tool, args, .. } => {
                    // (the mouse is the user's meanwhile: a yes may have to be pressed)
                    hand.left = None;
                    crate::intent::call(tool, args.clone()).1.map(drop)
                }
                s => hand.step(s),
            }).map_err(|e| t(&format!("{}. adımda durdu: {e}", i + 1), &format!("Stopped at step {}: {e}", i + 1)));
            if r.is_err() {
                break;
            }
        }
        if tools {
            crate::undo::finish();
        }
        told.away();
        RUNS.store(false, SeqCst);
        crate::logs::write("foolmoon", &format!("a shown job: {}", if r.is_ok() { "done" } else { "stopped" }));
        crate::snap::tell(r.err().unwrap_or_else(|| t("Tamam, bitti.", "Done.")));
    });
    Ok(())
}

/// A step as it is told to the user.
fn words(s: &Step) -> String {
    let short = |s: &str| if s.chars().count() > 40 { s.chars().take(39).chain(['…']).collect() } else { s.to_string() };
    match s {
        Step::App { seat, same: false } => t(&format!("{} penceresine geç", seat.name), &format!("Go to {}", seat.name)),
        Step::App { seat, .. } => t(&format!("“{}” penceresini bekle", short(&seat.title)), &format!("Wait for the window “{}”", short(&seat.title))),
        Step::Click { name, button, twice, kind, .. } => {
            let what = if name.trim().is_empty() || SPACES.contains(kind) { t("bu yere", "here") } else { format!("“{}”", short(name.trim())) };
            match (button.as_str(), twice) {
                ("right", _) => t(&format!("{what} sağ tıkla"), &format!("Right-click {what}")),
                (_, true) => t(&format!("{what} çift tıkla"), &format!("Double-click {what}")),
                _ => t(&format!("{what} tıkla"), &format!("Click {what}")),
            }
        }
        Step::Drag { .. } => t("Sürükle", "Drag"),
        Step::Scroll { down, .. } => if *down > 0 { t("Aşağı kaydır", "Scroll down") } else { t("Yukarı kaydır", "Scroll up") },
        Step::Keys { keys } => t(&format!("{} bas", keys_named(keys)), &format!("Press {}", keys_named(keys))),
        Step::Text { text } => t(&format!("“{}” yaz", short(text)), &format!("Type “{}”", short(text))),
        Step::Secret => t("Parolayı sen yazarsın", "You type the password"),
        Step::Tool { title, .. } => short(title),
    }
}
fn keys_named(k: &str) -> String {
    k.split('+').map(|p| p[..1].to_uppercase() + &p[1..]).collect::<Vec<_>>().join("+")
}

/* ---------- for the launcher ---------- */

/// The job whose name a sentence is, as `spoken` leaves it.
pub fn named(said: &str, spoken: impl Fn(&str) -> String) -> Option<(String, String)> {
    with(|l| l.iter().find(|l| !said.is_empty() && spoken(&l.name) == said).map(|l| (l.id.clone(), l.name.clone())))
}

#[derive(Serialize)]
pub struct View {
    id: String,
    name: String,
    steps: Vec<String>,
}

#[tauri::command]
pub fn teach_list() -> (bool, Vec<View>) {
    (watching(), with(|l| l.iter().rev().map(|l| View { id: l.id.clone(), name: l.name.clone(), steps: l.steps.iter().map(|d| words(&d.step)).collect() }).collect()))
}

#[tauri::command]
pub fn teach_watch(app: AppHandle) -> Result<(), String> {
    toggle(&app)
}

#[tauri::command]
pub fn teach_run(app: AppHandle, id: String) -> Result<(), String> {
    run(&app, &id)
}

/// Another name, or without one of its steps.
#[tauri::command]
pub fn teach_change(id: String, name: Option<String>, without: Option<usize>) {
    with(|l| {
        let Some(x) = l.iter_mut().find(|x| x.id == id) else { return };
        if let Some(n) = name.map(|n| n.trim().chars().take(60).collect::<String>()).filter(|n| !n.is_empty()) {
            x.name = n;
        }
        if let Some(i) = without.filter(|i| *i < x.steps.len() && x.steps.len() > 1) {
            x.steps.remove(i);
        }
    });
    keep();
}

#[tauri::command]
pub fn teach_delete(id: String) {
    with(|l| l.retain(|l| l.id != id));
    let (mut s, k) = (crate::settings::stored(), format!("teach:{id}"));
    if s.hotkeys.remove(&k).is_some() | s.aliases.remove(&k).is_some() {
        crate::settings::set(s);
    }
    keep();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What MoonAgent did is kept when the same calls would do the same again, and only then.
    #[test]
    fn a_job_of_moonagents_is_kept() {
        use serde_json::json;
        let asked = "süt al diye listeye ekle, bir de kapı şifresi 4 diye not al";
        let (a, b) = (("todo_add".to_string(), json!({"text": "süt al"})), ("note_add".to_string(), json!({"text": "kapı şifresi 4"})));
        let look = ("todos_list".to_string(), json!({}));
        let kept = |d: &[(String, serde_json::Value)]| {
            begins();
            went_well(asked, d);
            JUST.guard().as_ref().map_or(0, |j| j.1.len())
        };
        assert_eq!(kept(&[a.clone(), b.clone()]), 2);
        assert_eq!(kept(std::slice::from_ref(&a)), 0);
        // looked at something first: kept while the words are still the user's own
        assert_eq!(kept(&[look.clone(), a.clone(), b.clone()]), 2);
        assert_eq!(kept(&[look, a.clone(), ("note_add".into(), json!({"text": "listede ekmek vardı"}))]), 0);
        // by the picture of the screen it is never the same again
        assert_eq!(kept(&[a.clone(), b.clone(), ("click".into(), json!({"x": 1, "y": 2}))]), 0);
        // it is written down and read again with the jobs that were shown
        let d = vec![Did { step: Step::Tool { tool: a.0, args: a.1, title: "x".into() }, wait: 0 }, Did { step: Step::Secret, wait: 5 }];
        assert_eq!(serde_json::from_str::<Vec<Did>>(&serde_json::to_string(&d).unwrap()).unwrap(), d);
    }

    #[test]
    fn keys_are_told_from_writing() {
        let h = |f: fn(&mut Held)| {
            let mut h = Held::default();
            f(&mut h);
            h
        };
        assert_eq!(combo(0x53, h(|h| h.ctrl = true)).as_deref(), Some("ctrl+s"));
        assert_eq!(combo(0x09, h(|h| h.shift = true)).as_deref(), Some("shift+tab"));
        assert_eq!(combo(0x74, Held::default()).as_deref(), Some("f5"));
        assert_eq!(combo(0x41, h(|h| h.shift = true)), None, "a capital letter is written");
        // AltGr+Q is @ on a Turkish keyboard; Windows holds Ctrl with it
        assert_eq!(combo(0x51, h(|h| (h.ctrl, h.altgr) = (true, true))), None);
        for k in ["ctrl+s", "shift+tab", "f5", "enter", "pagedown", "ctrl+plus"] {
            assert!(k.split('+').all(|p| crate::computer::vk_of(p).is_some()), "{k}");
        }
    }

    #[test]
    fn a_place_in_a_window_is_found_again_when_it_is_larger() {
        let r = RECT { left: 100, top: 50, right: 500, bottom: 250 };
        assert_eq!(part(r, 300, 100), [500, 250]);
        assert_eq!(whole(r, [500, 250]), (300, 100));
        assert_eq!(whole(RECT { left: 0, top: 0, right: 800, bottom: 400 }, [500, 250]), (400, 100));
    }

    #[test]
    fn a_job_reads_back_as_it_was_written_and_says_nothing_of_a_password() {
        let click = Step::Click { name: "Kaydet".into(), kind: 50000, at: [1, 2], inside: [500, 500], button: "left".into(), twice: false };
        let l = Lesson { id: "1".into(), name: "x".into(), steps: [Step::App { seat: Seat { name: "Not Defteri".into(), ..Default::default() }, same: false }, click, Step::Secret, Step::Keys { keys: "ctrl+s".into() }].map(|step| Did { step, wait: 100 }).into() };
        let s = serde_json::to_string(&l).unwrap();
        assert_eq!(serde_json::from_str::<Lesson>(&s).unwrap(), l);
        assert!(s.contains(r#"{"do":"secret","wait":100}"#), "{s}");
        assert!(words(&l.steps[3].step).contains("Ctrl+S"));
    }

    /// A job is done by hand (by keys and clicks marked as such) in a window of another program, kept, and done again elsewhere.
    #[test]
    #[ignore]
    fn this_pc() {
        use windows::core::w;
        use windows::Win32::UI::Input::KeyboardAndMouse::*;
        let form = || {
            let ps = "Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.Text='FoolMoon teach trial'; $f.Width=420; $f.Height=260; $a=New-Object Windows.Forms.TextBox; $a.Top=20; $a.Left=20; $a.Width=200; $b=New-Object Windows.Forms.TextBox; $b.Top=60; $b.Left=20; $b.Width=200; $b.UseSystemPasswordChar=$true; $c=New-Object Windows.Forms.Button; $c.Text='Export now'; $c.Top=110; $c.Left=20; $c.Width=120; $c.Add_Click({$f.Text='Done '+$a.Text+'/'+$b.Text}); $f.Controls.AddRange(@($a,$b,$c)); $f.ShowDialog()";
            let c = std::process::Command::new("powershell").args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps]).spawn().unwrap();
            let h = (0..80)
                .find_map(|_| {
                    std::thread::sleep(Duration::from_millis(250));
                    unsafe { FindWindowW(None, w!("FoolMoon teach trial")) }.ok()
                })
                .expect("the trial window");
            std::thread::sleep(Duration::from_millis(500));
            crate::fg::activate(h);
            std::thread::sleep(Duration::from_millis(400));
            (c, h.0 as isize)
        };
        let put = |v: &[INPUT]| unsafe { SendInput(v, std::mem::size_of::<INPUT>() as i32) };
        let click = move |h: isize, x: i32, y: i32| unsafe {
            let mut p = POINT { x, y };
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(HWND(h as _), &mut p);
            SetCursorPos(p.x, p.y).unwrap();
            let m = |f| INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: f, dwExtraInfo: crate::winkey::TEST_MARK, ..Default::default() } } };
            put(&[m(MOUSEEVENTF_LEFTDOWN), m(MOUSEEVENTF_LEFTUP)]);
            std::thread::sleep(Duration::from_millis(900));
        };
        let typed = move |h: isize, s: &str| {
            for c in s.chars() {
                assert_eq!(root(crate::fg::front_now()).0 as isize, h, "another window came to the front");
                let k = |up| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(c.to_ascii_uppercase() as u16), dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() }, dwExtraInfo: crate::winkey::TEST_MARK, ..Default::default() } } };
                put(&[k(false)]);
                std::thread::sleep(Duration::from_millis(40));
                put(&[k(true)]);
                std::thread::sleep(Duration::from_millis(40));
            }
            std::thread::sleep(Duration::from_millis(500));
        };
        let (mut c, h) = form();
        let hand = std::thread::spawn(move || {
            while !watching() {
                std::thread::sleep(Duration::from_millis(20));
            }
            std::thread::sleep(Duration::from_millis(700));
            crate::fg::activate(HWND(h as _));
            std::thread::sleep(Duration::from_millis(300));
            click(h, 60, 30);
            typed(h, "plan");
            click(h, 60, 70);
            typed(h, "hush");
            click(h, 70, 122);
            unsafe { PostThreadMessageW(THREAD.load(SeqCst), WM_QUIT, WPARAM(0), LPARAM(0)) }.unwrap();
        });
        let steps = watch();
        let by_hand = hand.join();
        let title = crate::procs::title_of(HWND(h as _));
        let _ = c.kill();
        by_hand.unwrap();
        println!("{:?}", steps.iter().map(|d| words(&d.step)).collect::<Vec<_>>());
        assert_eq!(title, "Done plan/hush", "done by hand");
        let kinds: Vec<_> = steps.iter().map(|d| std::mem::discriminant(&d.step)).collect();
        let click_ = || Step::Click { name: String::new(), kind: 0, at: [0, 0], inside: [0, 0], button: String::new(), twice: false };
        let want = [Step::App { seat: Seat::default(), same: false }, click_(), Step::Text { text: String::new() }, click_(), Step::Secret, click_()];
        assert_eq!(kinds, want.iter().map(std::mem::discriminant).collect::<Vec<_>>(), "{steps:?}");
        assert!(!serde_json::to_string(&steps).unwrap().contains("hush"), "a password is never kept");

        // again, in a new window that stands elsewhere
        let (mut c, h) = form();
        unsafe { SetWindowPos(HWND(h as _), None, 420, 260, 0, 0, SWP_NOSIZE | SWP_NOZORDER) }.unwrap();
        let _com = crate::com::Com::mta();
        let mut again = Hand { told: Told::new(Say::default()), stop: Arc::default(), left: None, at: (HWND(h as _), crate::procs::exe_of_window(HWND(h as _)).unwrap()) };
        let mut r = Ok(());
        for d in &steps[1..] {
            if d.step == Step::Secret {
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(600));
                    typed(h, "mark");
                });
            }
            r = again.rest(300).and_then(|()| again.step(&d.step));
            if r.is_err() {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(500));
        let title = crate::procs::title_of(HWND(h as _));
        let gone = again.aim("No such button", 50000, [1, 1], [1, 1]);
        let _ = c.kill();
        assert_eq!((r, title.as_str()), (Ok(()), "Done plan/mark"));
        assert!(gone.is_err(), "a button that is not there is not guessed");
    }
}

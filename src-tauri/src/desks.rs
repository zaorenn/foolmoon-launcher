//! Desks: which windows are open and where they stand, kept under a name ("Work", "Game") and brought back with one word. What
//! is open goes to its place; what is not is started and put in its place when its window comes. The windows that are not part of
//! the desk are taken down, never closed, and "back" puts everything where it was before.

use crate::Lock;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, FILETIME, HWND, RECT};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows::Win32::UI::WindowsAndMessaging::{
    GetShellWindow, GetWindowLongW, GetWindowPlacement, GetWindowThreadProcessId, IsHungAppWindow, IsIconic, IsZoomed, SetWindowPos, ShowWindow, GWL_EXSTYLE, HWND_TOP, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SW_MAXIMIZE, SW_SHOWMINNOACTIVE, SW_SHOWNOACTIVATE, WINDOWPLACEMENT, WS_EX_NOACTIVATE, WS_EX_TRANSPARENT,
};

/// How long a program that was started gets to show its window.
const WAIT: Duration = Duration::from_secs(25);
const MOST: usize = 24;

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Stands {
    #[default]
    Free,
    Full,
    Down,
}

/// One window's place on a desk.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Seat {
    /// The program, as its whole path.
    pub exe: String,
    /// A Store app's own id, by which it is started; empty for other programs.
    #[serde(default)]
    pub app: String,
    pub name: String,
    /// What stood on the title bar: tells two windows of one program apart.
    #[serde(default)]
    pub title: String,
    /// Which screen, counted from the left, and the place on it in thousandths: left, top, width, height.
    #[serde(default)]
    pub screen: usize,
    pub at: [i32; 4],
    #[serde(default)]
    pub stands: Stands,
    /// What was open in it: a browser's tabs, a program's file, Explorer's folder (deskopen.rs).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open: Vec<String>,
}

/// What else changes when the desk is set up. What is None is left as it is.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Mood {
    /// Percent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<u32>,
    /// Windows' dark mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dark: Option<bool>,
    /// A focus session of so many minutes begins: notifications wait and distracting sites stay shut.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<u32>,
    /// FoolMoon's look, as src/ui/daynight.ts keeps one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub look: Option<serde_json::Value>,
}

impl Mood {
    /// Only what can be: from a window's words to what is kept. Pure.
    fn clean(self) -> Mood {
        Mood {
            volume: self.volume.map(|v| v.min(100)),
            focus: self.focus.filter(|f| *f > 0).map(|f| f.min(240)),
            look: self.look.filter(|l| l.is_object() && l.to_string().len() < 64 << 10),
            dark: self.dark,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Desk {
    pub id: String,
    pub name: String,
    /// The windows, front first.
    pub seats: Vec<Seat>,
    #[serde(default)]
    pub screens: usize,
    /// Set up by itself after Windows starts.
    #[serde(default)]
    pub start: bool,
    /// The windows that are not part of it stay up.
    #[serde(default)]
    pub others: bool,
    #[serde(default)]
    pub mood: Mood,
    /// Words the user left for the next time; shown when it is set up.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
    #[serde(default)]
    pub made: u64,
}

static DESKS: Mutex<Option<Vec<Desk>>> = Mutex::new(None);
/// How the windows stood before a desk was set up: each window and its place.
static BACK: Mutex<Vec<(isize, Seat)>> = Mutex::new(Vec::new());
/// The sound and the light before that, and whether the look was changed.
static MOOD: Mutex<Option<Mood>> = Mutex::new(None);
/// Counts what was set up; an older one that still waits for a program's window gives way.
static TURN: AtomicU64 = AtomicU64::new(0);

fn file() -> PathBuf {
    crate::store::dir().join("desks.json")
}

fn load(path: &Path) -> Vec<Desk> {
    crate::store::parse(path, crate::vault::read(path)).unwrap_or_default()
}

fn with<R>(f: impl FnOnce(&mut Vec<Desk>) -> R) -> R {
    let mut d = DESKS.guard();
    f(d.get_or_insert_with(|| load(&file())))
}

fn keep(app: &AppHandle) {
    let bytes = with(|d| serde_json::to_vec(d).unwrap_or_default());
    if let Err(e) = crate::vault::write(&file(), &bytes) {
        crate::logs::write("foolmoon", &format!("desks.json: {e}"));
    }
    let _ = app.emit("desks", ());
}

/* ---------- places ---------- */

/// A window's place as a share of its screen, in thousandths. Pure.
fn share(r: RECT, on: RECT) -> [i32; 4] {
    let (w, h) = ((on.right - on.left).max(1) as i64, (on.bottom - on.top).max(1) as i64);
    let x = |v: i32, of: i64| ((v as i64 * 1000 + of / 2).div_euclid(of)) as i32;
    [x(r.left - on.left, w), x(r.top - on.top, h), x(r.right - r.left, w), x(r.bottom - r.top, h)]
}

/// Where that is on a screen now: left, top, width, height, never larger than the screen or out of it. Pure.
fn spot(at: [i32; 4], on: RECT) -> (i32, i32, i32, i32) {
    let (w, h) = (on.right - on.left, on.bottom - on.top);
    let x = |v: i32, of: i32| ((v as i64 * of as i64 + 500).div_euclid(1000)) as i32;
    let (ww, hh) = (x(at[2], w).clamp(160.min(w), w), x(at[3], h).clamp(100.min(h), h));
    // (a part of a window may hang over the edge as it did, but its title bar stays within reach)
    let (left, top) = (x(at[0], w).clamp(80 - ww, w - 80), x(at[1], h).clamp(0, (h - 40).max(0)));
    (on.left + left, on.top + top, ww, hh)
}

/// The program a seat is for, however its folder is called now (an update of many programs moves them).
fn who(s: &Seat) -> String {
    if s.app.is_empty() { s.exe.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase() } else { s.app.to_lowercase() }
}

/// How alike two titles are: the same, or how much of their words they share. Pure.
pub(crate) fn alike(a: &str, b: &str) -> i32 {
    if a == b {
        return 100;
    }
    let words = |s: &str| s.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() > 1).map(String::from).collect::<HashSet<_>>();
    let (a, b) = (words(a), words(b));
    let all = a.union(&b).count();
    (a.intersection(&b).count() * 90).checked_div(all).unwrap_or(0) as i32
}

/// The open window of a seat's program that is most like it. Pure.
pub(crate) fn best<'a>(s: &Seat, open: &'a [(isize, Seat)]) -> Option<&'a (isize, Seat)> {
    open.iter().filter(|o| who(s) == who(&o.1)).min_by_key(|o| -alike(&s.title, &o.1.title))
}

/// Which open window goes to which seat: the same program's, the one with the most similar title first. A window goes to one
/// seat only. Pure.
fn seated(seats: &[Seat], open: &[Seat]) -> Vec<Option<usize>> {
    let mut pairs: Vec<(i32, usize, usize)> = Vec::new();
    for (i, s) in seats.iter().enumerate() {
        for (j, o) in open.iter().enumerate() {
            if who(s) == who(o) {
                pairs.push((alike(&s.title, &o.title), i, j));
            }
        }
    }
    pairs.sort_by_key(|p| (-p.0, p.1, p.2));
    let (mut out, mut taken) = (vec![None; seats.len()], HashSet::new());
    for (_, i, j) in pairs {
        if out[i].is_none() && taken.insert(j) {
            out[i] = Some(j);
        }
    }
    out
}

/* ---------- the windows ---------- */

/// A Store app's id, asked of its process.
fn app_id(pid: u32) -> String {
    use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return String::new() };
        let (mut buf, mut n) = ([0u16; 256], 256u32);
        let ok = GetApplicationUserModelId(p, &mut n, Some(PWSTR(buf.as_mut_ptr()))).is_ok();
        let _ = CloseHandle(p);
        if ok && n > 1 { String::from_utf16_lossy(&buf[..n as usize - 1]) } else { String::new() }
    }
}

/// The id a window carries itself: a Store app's window belongs to a frame of Windows, not to the app's process.
pub(crate) fn window_id(h: HWND) -> String {
    use windows::Win32::Foundation::PROPERTYKEY;
    use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
    const ID: PROPERTYKEY = PROPERTYKEY { fmtid: windows::core::GUID::from_u128(0x9F4C2855_9F79_4B39_A8D0_E1D42DE1D5F3), pid: 5 };
    let _com = crate::com::Com::mta();
    unsafe { SHGetPropertyStoreForWindow::<IPropertyStore>(h).and_then(|s| s.GetValue(&ID)) }.map(|v| v.to_string()).unwrap_or_default()
}

/// The open windows as they stand, front first.
pub(crate) fn open_now() -> Vec<(isize, Seat)> {
    let screens = crate::wm::screens();
    let mut ids: HashMap<u32, String> = HashMap::new();
    crate::procs::windows()
        .into_iter()
        .filter_map(|w| {
            let h = HWND(w.hwnd as _);
            // what floats over everything and takes no clicks is no window of a desk
            if unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & (WS_EX_NOACTIVATE.0 | WS_EX_TRANSPARENT.0) != 0 {
                return None;
            }
            let exe = w.exe.to_lowercase();
            let app = if exe.ends_with("applicationframehost.exe") {
                window_id(h)
            } else if exe.contains("\\windowsapps\\") {
                ids.entry(w.pid).or_insert_with(|| app_id(w.pid)).clone()
            } else {
                String::new()
            };
            let (down, full) = unsafe { (IsIconic(h).as_bool(), IsZoomed(h).as_bool()) };
            let r = if down || full { usual(h) } else { crate::wm::frame(h) };
            if !down && (r.right - r.left < 90 || r.bottom - r.top < 60) {
                return None;
            }
            let mid = if full { crate::wm::frame(h) } else { r };
            let mid = ((mid.left + mid.right) / 2, (mid.top + mid.bottom) / 2);
            let screen = screens.iter().position(|s| mid.0 >= s.left && mid.0 < s.right && mid.1 >= s.top && mid.1 < s.bottom).unwrap_or(0);
            let stands = if down { Stands::Down } else if full { Stands::Full } else { Stands::Free };
            let name = if exe.ends_with("applicationframehost.exe") { w.title.clone() } else { crate::procs::app_name(&w.exe) };
            Some((w.hwnd, Seat { app, name, title: w.title, screen, at: share(r, *screens.get(screen)?), stands, exe: w.exe, open: vec![] }))
        })
        .collect()
}

/// The place a window that is full or down goes back to.
fn usual(h: HWND) -> RECT {
    let mut p = WINDOWPLACEMENT { length: std::mem::size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
    if unsafe { GetWindowPlacement(h, &mut p) }.is_err() {
        return crate::wm::frame(h);
    }
    p.rcNormalPosition
}

/// Puts a window where its seat says, without bringing it to the front. Ok(false): it was there already.
fn put(h: isize, s: &Seat, screens: &[RECT]) -> Result<bool, String> {
    let w = HWND(h as _);
    let Some(on) = screens.get(s.screen).or(screens.last()) else { return Ok(false) };
    unsafe {
        if IsHungAppWindow(w).as_bool() {
            return Err(crate::tools::t("yanıt vermiyor", "is not responding"));
        }
        let (down, full) = (IsIconic(w).as_bool(), IsZoomed(w).as_bool());
        if s.stands == Stands::Down {
            if !down {
                let _ = ShowWindow(w, SW_SHOWMINNOACTIVE);
            }
            return Ok(!down);
        }
        let (x, y, ww, hh) = spot(s.at, *on);
        let f = crate::wm::frame(w);
        let near = |a: i32, b: i32| (a - b).abs() <= 2;
        let here = f.left < on.right && f.right > on.left && f.top < on.bottom && f.bottom > on.top;
        let there = !down && if s.stands == Stands::Full { full && here } else { !full && near(f.left, x) && near(f.top, y) && near(f.right - f.left, ww) && near(f.bottom - f.top, hh) };
        if !there {
            if down || full {
                let _ = ShowWindow(w, SW_SHOWNOACTIVATE);
            }
            crate::wm::place(w, x, y, ww, hh)?;
            if s.stands == Stands::Full {
                let _ = ShowWindow(w, SW_MAXIMIZE);
            }
        }
        let _ = SetWindowPos(w, Some(HWND_TOP), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        Ok(!there)
    }
}

pub(crate) fn start(app: &AppHandle, s: &Seat) -> Result<(), String> {
    if crate::deskopen::start(s)? {
        return Ok(());
    }
    if !s.app.is_empty() {
        return crate::shell::app(&s.app, false);
    }
    if Path::new(&s.exe).is_file() {
        return crate::shell::open(&s.exe, "open");
    }
    // moved by its own update: found by its name
    let apps = app.state::<Arc<crate::apps::Apps>>();
    let a = apps.named(&s.name).ok_or_else(|| crate::tools::t("artık yüklü değil", "is no longer installed"))?;
    apps.launch(&a.id, false)
}

/* ---------- what is asked ---------- */

fn names(l: &[String]) -> String {
    let mut seen = HashSet::new();
    l.iter().filter(|n| seen.insert(n.to_lowercase())).cloned().collect::<Vec<_>>().join(", ")
}

/// Sets a desk up. What it says is ready at once; the programs it starts are put in their places as they come.
pub fn open(app: &AppHandle, id: &str) -> Result<String, String> {
    let desk = with(|d| d.iter().find(|d| d.id == id).cloned()).ok_or_else(|| crate::tools::t("Bu masa artık yok.", "That desk is gone."))?;
    let said = arrange(&desk, |s| start(app, s));
    feel(app, &desk.mood);
    if !desk.note.is_empty() {
        note(&desk);
    }
    Ok(said)
}

/// What the user left written on the desk, as a paper at the right edge; only one at a time.
fn note(desk: &Desk) {
    use crate::snap::paper::{self, At, Cut, Say, Told};
    static UP: Mutex<Option<Arc<Told>>> = Mutex::new(None);
    let told = Told::new(Say { head: desk.name.clone(), text: desk.note.clone(), ..Default::default() });
    if let Some(old) = UP.guard().replace(told.clone()) {
        old.away();
    }
    let on = crate::wm::screens().first().copied().unwrap_or_default();
    std::thread::spawn(move || paper::show(told, Cut { wide: 270., rows: 0, size: 14., buttons: &[paper::CLOSE], beat: 300 }, At::Right(on.right - 24, on.top + 90), |_| true));
}

/// The sound, the light, the look and the focus of a desk; what was before is kept for `back`.
fn feel(app: &AppHandle, m: &Mood) {
    if *m == Mood::default() {
        return;
    }
    let mut was = MOOD.guard().take().unwrap_or_default();
    if let Some(v) = m.volume {
        was.volume = was.volume.or_else(|| crate::system::volume().ok().map(|v| v.0));
        let _ = crate::system::set_volume(v);
    }
    if let Some(d) = m.dark {
        was.dark = was.dark.or(Some(crate::system::dark_mode()));
        let _ = crate::system::set_dark_mode(d);
    }
    if let Some(l) = &m.look {
        was.look = Some(serde_json::Value::Null);
        let _ = app.emit_to("notch", "scene-look", l);
    }
    if let Some(min) = m.focus.filter(|_| crate::system::focus_until().is_none()) {
        crate::system::start_timer(app, min as u64 * 60, &crate::tools::t("Odak", "Focus"));
    }
    *MOOD.guard() = Some(was);
}

fn unfeel() {
    let Some(was) = MOOD.guard().take() else { return };
    if let Some(v) = was.volume {
        let _ = crate::system::set_volume(v);
    }
    if let Some(d) = was.dark {
        let _ = crate::system::set_dark_mode(d);
    }
    if was.look.is_some() {
        crate::moon::emit("scene-look", serde_json::Value::Null);
    }
}

fn arrange(desk: &Desk, start: impl Fn(&Seat) -> Result<(), String>) -> String {
    let before = open_now();
    let turn = TURN.fetch_add(1, Ordering::SeqCst) + 1;
    let screens = crate::wm::screens();
    let open: Vec<Seat> = before.iter().map(|b| b.1.clone()).collect();
    let mut to = seated(&desk.seats, &open);
    for (s, j) in desk.seats.iter().zip(&mut to) {
        *j = j.filter(|j| crate::deskopen::suits(s, &open[*j]));
    }
    *BACK.guard() = before.clone();
    if !desk.others {
        let used: HashSet<usize> = to.iter().flatten().copied().collect();
        for (j, (h, s)) in before.iter().enumerate() {
            if !used.contains(&j) && s.stands != Stands::Down {
                unsafe {
                    let _ = ShowWindow(HWND(*h as _), SW_SHOWMINNOACTIVE);
                }
            }
        }
    }
    let (mut placed, mut bad, mut coming) = (0, vec![], vec![]);
    // from the back to the front, so the last one laid down is the one that was on top
    for (i, s) in desk.seats.iter().enumerate().rev() {
        match to[i] {
            Some(j) => match put(before[j].0, s, &screens) {
                Ok(_) => placed += 1,
                Err(e) => bad.push(format!("{} ({})", s.name, e.trim_end_matches('.'))),
            },
            None => coming.push(s.clone()),
        }
    }
    coming.reverse();
    let front = desk.seats.iter().zip(&to).find(|(s, j)| s.stands != Stands::Down && j.is_some()).and_then(|(_, j)| *j).map(|j| before[j].0);
    if let Some(h) = front {
        crate::procs::bring_front(h);
    }
    // what was open in the windows that are up; slow to ask, so beside everything else
    let fill: Vec<_> = desk.seats.iter().zip(&to).filter(|(s, _)| !s.open.is_empty()).filter_map(|(s, j)| j.map(|j| (before[j].clone(), s.clone()))).collect();
    if !fill.is_empty() {
        std::thread::spawn(move || fill.into_iter().for_each(|((h, now), s)| crate::deskopen::fill(h, &now, &s)));
    }
    // each program is started once; one that opens a single window fills a single seat
    let (mut asked, mut opening) = (HashSet::new(), vec![]);
    for s in &coming {
        if asked.insert((who(s), s.open.clone())) {
            match start(s) {
                Ok(()) => opening.push(s.name.clone()),
                Err(e) => bad.push(format!("{} ({})", s.name, e.trim_end_matches('.'))),
            }
        }
    }
    if !opening.is_empty() {
        let known: HashSet<isize> = before.iter().map(|b| b.0).collect();
        std::thread::spawn(move || come(turn, coming, known, front.is_none()));
    }
    let tr = crate::tools::tr();
    let mut out = match (tr, placed) {
        (true, 0) => format!("{} masası kuruluyor.", desk.name),
        (true, n) => format!("{} masası kuruldu: {n} pencere yerinde.", desk.name),
        (false, 0) => format!("Setting up the {} desk.", desk.name),
        (false, n) => format!("The {} desk is set: {n} window{} in place.", desk.name, if n == 1 { "" } else { "s" }),
    };
    if !opening.is_empty() {
        out += &if tr { format!(" Açılıyor: {}.", names(&opening)) } else { format!(" Opening: {}.", names(&opening)) };
    }
    if !bad.is_empty() {
        out += &if tr { format!(" Yerine konamadı: {}.", names(&bad)) } else { format!(" Could not be placed: {}.", names(&bad)) };
    }
    out
}

/// Waits for the windows of the programs that were started and puts each in its place.
fn come(turn: u64, mut seats: Vec<Seat>, mut known: HashSet<isize>, mut front: bool) {
    let end = Instant::now() + WAIT;
    let mut again: Vec<(isize, Seat, Instant)> = vec![];
    while Instant::now() < end && (!seats.is_empty() || !again.is_empty()) {
        std::thread::sleep(Duration::from_millis(300));
        if TURN.load(Ordering::SeqCst) != turn {
            return;
        }
        let screens = crate::wm::screens();
        // a program may put its window where it likes a moment after it showed it: placed once more
        again.retain(|(h, s, at)| {
            let wait = at.elapsed() < Duration::from_millis(900);
            if !wait {
                let _ = put(*h, s, &screens);
            }
            wait
        });
        let new: Vec<(isize, Seat)> = open_now().into_iter().filter(|w| !known.contains(&w.0)).collect();
        if new.is_empty() {
            continue;
        }
        let to = seated(&seats, &new.iter().map(|n| n.1.clone()).collect::<Vec<_>>());
        let mut left = vec![];
        for (s, j) in seats.into_iter().zip(to) {
            let Some(j) = j else {
                left.push(s);
                continue;
            };
            known.insert(new[j].0);
            let _ = put(new[j].0, &s, &screens);
            if std::mem::take(&mut front) {
                crate::procs::bring_front(new[j].0);
            }
            again.push((new[j].0, s, Instant::now()));
        }
        seats = left;
    }
}

/// Puts every window back where it was before the last desk.
pub fn back() -> Result<String, String> {
    let was = std::mem::take(&mut *BACK.guard());
    unfeel();
    if was.is_empty() {
        return Err(crate::tools::t("Dönülecek bir önceki düzen yok.", "There is no earlier arrangement to go back to."));
    }
    TURN.fetch_add(1, Ordering::SeqCst);
    let screens = crate::wm::screens();
    let alive: HashSet<isize> = crate::procs::windows().iter().map(|w| w.hwnd).collect();
    for (h, s) in was.iter().rev().filter(|(h, _)| alive.contains(h)) {
        let _ = put(*h, s, &screens);
    }
    if let Some((h, _)) = was.iter().find(|(h, s)| s.stands != Stands::Down && alive.contains(h)) {
        crate::procs::bring_front(*h);
    }
    Ok(crate::tools::t("Pencereler önceki yerlerinde.", "The windows are back where they were."))
}

/// The windows as they stand become the desk by this name; one of that name is written over.
pub fn save(app: &AppHandle, name: &str, note: Option<String>) -> Result<String, String> {
    let name: String = name.trim().chars().take(40).collect();
    if name.is_empty() {
        return Err(crate::tools::t("Masaya bir ad ver.", "Give the desk a name."));
    }
    let mut wins: Vec<_> = open_now().into_iter().filter(|w| w.1.stands != Stands::Down).take(MOST).collect();
    crate::deskopen::gather(&mut wins);
    let seats: Vec<Seat> = wins.into_iter().map(|w| w.1).collect();
    if seats.is_empty() {
        return Err(crate::tools::t("Açık bir pencere yok.", "No window is open."));
    }
    let (n, screens) = (seats.len(), crate::wm::screens().len());
    with(|d| match d.iter_mut().find(|d| crate::text::fold(&d.name) == crate::text::fold(&name)) {
        Some(d) => {
            (d.seats, d.screens, d.made) = (seats, screens, crate::notes::now());
            if let Some(n) = note {
                d.note = clean_note(&n);
            }
        }
        None => d.push(Desk { note: clean_note(&note.unwrap_or_default()), id: format!("{:x}", crate::notes::now()), name: name.clone(), seats, screens, made: crate::notes::now(), ..Default::default() }),
    });
    keep(app);
    Ok(if crate::tools::tr() { format!("{name} masası kaydedildi: {n} pencere.") } else { format!("The {name} desk is saved: {n} window{}.", if n == 1 { "" } else { "s" }) })
}

fn clean_note(n: &str) -> String {
    n.trim().chars().take(600).collect()
}

/// The desk of a sentence that only names what one goes back to: "ödevime dön" is the desk "Ödev". `w` is the word as `norm` leaves it.
pub fn homeward(w: &str) -> Option<String> {
    with(|d| own_word(d, w).map(|d| d.name.clone()))
}

/// The desk whose name this is with an ending on it. Pure.
fn own_word<'a>(desks: &'a [Desk], w: &str) -> Option<&'a Desk> {
    const ENDS: [&str; 22] = ["", "e", "a", "ye", "ya", "ime", "ima", "ume", "uma", "me", "ma", "imize", "imiza", "umuze", "umuza", "lerime", "larima", "i", "u", "imi", "umu", "mi"];
    desks.iter().find(|d| {
        let n = crate::intent::norm(&d.name);
        // (kitap: "kitabıma" is not followed; a desk can be called as one likes)
        w.strip_prefix(n.as_str()).is_some_and(|end| ENDS.contains(&end.trim_start_matches('\'')))
    })
}

/// The desk somebody means by what they said. Pure.
fn meant<'a>(desks: &'a [Desk], said: &str) -> Option<&'a Desk> {
    let f = |s: &str| crate::text::fold(s.trim());
    let q = f(said);
    desks.iter().find(|d| f(&d.name) == q).or_else(|| {
        let mut l = desks.iter().filter(|d| f(&d.name).starts_with(&q) && q.chars().count() >= 2);
        l.next().filter(|_| l.next().is_none())
    })
}

/// Said to MoonAgent: "open", "save" or "back".
pub fn said(app: &AppHandle, what: &str, name: &str) -> Result<String, String> {
    match what {
        "save" => save(app, name, None),
        "back" => back(),
        _ => {
            let (id, all) = with(|d| (meant(d, name).map(|d| d.id.clone()), d.iter().map(|d| d.name.clone()).collect::<Vec<_>>()));
            match id {
                Some(id) => open(app, &id),
                None if all.is_empty() => Err(crate::tools::t("Henüz kayıtlı masan yok. Pencerelerini yerleştirip “bunu iş masası olarak kaydet” diyebilirsin.", "You have no desks yet. Place your windows and say “save this as my work desk”.")),
                None => Err(if crate::tools::tr() { format!("“{name}” adında bir masan yok. Masaların: {}.", all.join(", ")) } else { format!("You have no desk called “{name}”. Your desks: {}.", all.join(", ")) }),
            }
        }
    }
}

/// The desk that is set up by itself, once Windows has just started. FoolMoon started again later in the day leaves the windows
/// alone.
pub fn init(app: AppHandle) {
    std::thread::spawn(move || {
        let Some(id) = load(&file()).into_iter().find(|d| d.start).map(|d| d.id) else { return };
        if !just_signed_in() {
            return;
        }
        // the programs that start with Windows get to show themselves first
        std::thread::sleep(Duration::from_secs(9));
        match open(&app, &id) {
            Ok(t) | Err(t) => crate::logs::write("foolmoon", &format!("desk at start: {t}")),
        }
    });
}

/// Whether the desktop itself came up within the last four minutes.
fn just_signed_in() -> bool {
    use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
    use windows::Win32::System::Threading::GetProcessTimes;
    let mut pid = 0u32;
    let num = |f: FILETIME| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64;
    unsafe {
        GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid));
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let (mut made, mut a, mut b, mut c) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
        let ok = GetProcessTimes(p, &mut made, &mut a, &mut b, &mut c).is_ok();
        let _ = CloseHandle(p);
        ok && num(GetSystemTimeAsFileTime()).saturating_sub(num(made)) < 4 * 60 * 10_000_000
    }
}

/* ---------- for the windows of FoolMoon ---------- */

#[derive(Serialize)]
pub struct SeatView {
    name: String,
    icon: Option<String>,
    screen: usize,
    at: [i32; 4],
    stands: Stands,
    open: Vec<String>,
}

#[derive(Serialize)]
pub struct DeskView {
    note: String,
    id: String,
    name: String,
    screens: usize,
    /// The screens as they stand now, left, top, right, bottom: what the picture is drawn on.
    areas: Vec<[i32; 4]>,
    start: bool,
    others: bool,
    mood: Mood,
    seats: Vec<SeatView>,
}

fn icon(s: &Seat) -> Option<String> {
    static KNOWN: LazyLock<Mutex<HashMap<String, Option<String>>>> = LazyLock::new(Default::default);
    let k = who(s);
    if let Some(i) = KNOWN.guard().get(&k) {
        return i.clone();
    }
    let name = if s.app.is_empty() { s.exe.clone() } else { format!("shell:AppsFolder\\{}", s.app) };
    let i = crate::icons::render_name(&name, 48, true).map(|p| crate::icons::data_url(&p));
    KNOWN.guard().insert(k, i.clone());
    i
}

fn view(d: Desk) -> DeskView {
    let seats = d.seats.iter().map(|s| SeatView { name: s.name.clone(), icon: icon(s), screen: s.screen, at: s.at, stands: s.stands, open: s.open.clone() }).collect();
    DeskView { note: d.note, id: d.id, name: d.name, screens: d.screens.max(1), areas: crate::wm::screens().iter().map(|r| [r.left, r.top, r.right, r.bottom]).collect(), start: d.start, others: d.others, mood: d.mood, seats }
}

async fn off<R: Send + 'static>(f: impl FnOnce() -> R + Send + 'static) -> Result<R, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())
}

/// The desks, and the windows as they stand now, as a desk without a name.
#[tauri::command]
pub async fn desks_list() -> Result<Vec<DeskView>, String> {
    off(|| with(|d| d.clone()).into_iter().map(view).collect()).await
}

#[tauri::command]
pub async fn desk_now() -> Result<DeskView, String> {
    off(|| view(Desk { seats: open_now().into_iter().map(|w| w.1).filter(|s| s.stands != Stands::Down).take(MOST).collect(), screens: crate::wm::screens().len(), ..Default::default() })).await
}

#[tauri::command]
pub async fn desk_save(app: AppHandle, name: String, note: Option<String>) -> Result<String, String> {
    off(move || save(&app, &name, note)).await?
}

#[tauri::command]
pub async fn desk_open(app: AppHandle, id: String) -> Result<String, String> {
    off(move || open(&app, &id)).await?
}

#[tauri::command]
pub async fn desk_back() -> Result<String, String> {
    off(back).await?
}

/// A desk's name and its two switches. Only one desk is set up at the start.
#[tauri::command]
pub fn desk_change(app: AppHandle, id: String, name: String, start: bool, others: bool, mood: Option<Mood>, note: Option<String>) {
    with(|d| {
        for x in d.iter_mut() {
            if x.id == id {
                (x.start, x.others) = (start, others);
                if let Some(m) = &mood {
                    x.mood = m.clone().clean();
                }
                if let Some(n) = &note {
                    x.note = clean_note(n);
                }
                if !name.trim().is_empty() {
                    x.name = name.trim().chars().take(40).collect();
                }
            } else if start {
                x.start = false;
            }
        }
    });
    keep(&app);
}

/// One window as it was laid by hand on the picture: which of the desk's it is, and where it goes.
#[derive(Deserialize)]
pub struct Laid {
    from: usize,
    screen: usize,
    at: [i32; 4],
    stands: Stands,
}

/// The seats as they were laid, front first; one that is not there any more was taken off the desk. Pure.
fn laid(was: &[Seat], put: Vec<Laid>) -> Vec<Seat> {
    let mut used = HashSet::new();
    put.into_iter()
        .filter(|l| used.insert(l.from))
        .filter_map(|l| {
            let at = [l.at[0].clamp(-1000, 1000), l.at[1].clamp(0, 1000), l.at[2].clamp(50, 1000), l.at[3].clamp(50, 1000)];
            Some(Seat { screen: l.screen.min(15), at, stands: l.stands, ..was.get(l.from)?.clone() })
        })
        .collect()
}

#[tauri::command]
pub fn desk_lay(app: AppHandle, id: String, seats: Vec<Laid>) {
    with(|d| {
        if let Some(x) = d.iter_mut().find(|x| x.id == id) {
            let new = laid(&x.seats, seats);
            if !new.is_empty() {
                x.seats = new;
            }
        }
    });
    keep(&app);
}

/// A tab or a file that is not to be opened with the desk any more.
#[tauri::command]
pub fn desk_forget(app: AppHandle, id: String, what: String) {
    with(|d| d.iter_mut().filter(|x| x.id == id).flat_map(|x| &mut x.seats).for_each(|s| s.open.retain(|o| *o != what)));
    keep(&app);
}

#[tauri::command]
pub fn desk_delete(app: AppHandle, id: String) {
    with(|d| d.retain(|d| d.id != id));
    // its shortcut and its other name go with it
    let (mut s, k) = (crate::settings::stored(), format!("desk:{id}"));
    if s.hotkeys.remove(&k).is_some() | s.aliases.remove(&k).is_some() {
        crate::settings::set(s);
    }
    keep(&app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mood_is_kept_within_its_bounds_and_old_desks_have_none() {
        let m = Mood { volume: Some(300), dark: Some(true), focus: Some(9999), look: Some(serde_json::json!("x")) }.clean();
        assert_eq!(m, Mood { volume: Some(100), dark: Some(true), focus: Some(240), look: None });
        assert_eq!(Mood { focus: Some(0), ..Default::default() }.clean(), Mood::default());
        let d: Desk = serde_json::from_str(r#"{"id":"a","name":"İş","seats":[]}"#).unwrap();
        assert_eq!(d.mood, Mood::default());
        assert_eq!(serde_json::to_value(&d).unwrap()["mood"], serde_json::json!({}));
    }

    fn seat(exe: &str, title: &str) -> Seat {
        Seat { exe: format!("C:\\Apps\\{exe}"), name: exe.into(), title: title.into(), at: [0, 0, 500, 1000], ..Default::default() }
    }

    #[test]
    fn a_place_is_the_same_share_of_another_screen() {
        let hd = RECT { left: 0, top: 0, right: 1920, bottom: 1040 };
        let r = RECT { left: 960, top: 0, right: 1920, bottom: 1040 };
        let at = share(r, hd);
        assert_eq!(at, [500, 0, 500, 1000]);
        assert_eq!(spot(at, hd), (960, 0, 960, 1040));
        // a larger screen to the left of the first
        assert_eq!(spot(at, RECT { left: -2560, top: 0, right: 0, bottom: 1400 }), (-1280, 0, 1280, 1400));
        // one that hung over the edge still does, and its title bar stays in reach
        assert_eq!(spot(share(RECT { left: -200, top: 300, right: 700, bottom: 900 }, hd), hd).0, -200);
        assert_eq!(spot([2000, 2000, 500, 500], hd), (1840, 1000, 960, 520));
    }

    #[test]
    fn a_window_goes_to_the_seat_with_its_title_and_to_one_only() {
        let seats = [seat("code.exe", "notes.md - Work - Code"), seat("code.exe", "main.rs - FoolMoon - Code"), seat("spotify.exe", "Spotify")];
        let open = [seat("code.exe", "lib.rs - FoolMoon - Code"), seat("edge.exe", "News"), seat("code.exe", "todo.md - Work - Code")];
        assert_eq!(seated(&seats, &open), [Some(2), Some(0), None]);
        // another folder of the same program is still that program
        let mut moved = seat("spotify.exe", "A song");
        moved.exe = "D:\\Other\\Spotify.exe".into();
        assert_eq!(seated(&seats, &[moved]), [None, None, Some(0)]);
        // two seats and one window: the first of equals gets it
        assert_eq!(seated(&[seat("a.exe", "x"), seat("a.exe", "y")], &[seat("a.exe", "z")]), [Some(0), None]);
    }

    #[test]
    fn a_desk_is_found_by_its_name_as_it_is_said() {
        let d = |n: &str| Desk { name: n.into(), ..Default::default() };
        let all = [d("İş"), d("Oyun"), d("Okul"), d("Oturma")];
        assert_eq!(meant(&all, "iş").unwrap().name, "İş");
        assert_eq!(meant(&all, "OYUN").unwrap().name, "Oyun");
        assert_eq!(meant(&all, "oyu").unwrap().name, "Oyun");
        assert!(meant(&all, "o").is_none() && meant(&all, "ev").is_none());
        let all = [d("Ödev"), d("Work")];
        for (w, n) in [("odevime", Some("Ödev")), ("odeve", Some("Ödev")), ("odevimi", Some("Ödev")), ("work", Some("Work")), ("odevli", None), ("worker", None)] {
            assert_eq!(own_word(&all, w).map(|d| d.name.as_str()), n, "{w}");
        }
    }

    #[test]
    fn a_desk_reads_back_as_it_was_written() {
        let d = Desk { id: "1".into(), name: "İş".into(), seats: vec![Seat { stands: Stands::Full, screen: 1, ..seat("a.exe", "t") }], screens: 2, start: true, ..Default::default() };
        let s = serde_json::to_string(&d).unwrap();
        assert!(s.contains("\"stands\":\"full\""));
        assert_eq!(serde_json::from_str::<Desk>(&s).unwrap(), d);
    }

    #[test]
    fn windows_laid_by_hand_keep_what_they_are() {
        let was = [seat("a.exe", "x"), seat("b.exe", "y"), seat("c.exe", "z")];
        let l = |from, at| Laid { from, screen: 1, at, stands: Stands::Free };
        let now = laid(&was, vec![l(2, [0, 0, 500, 500]), l(0, [500, -5, 5000, 1]), l(2, [1, 1, 1, 1]), l(9, [0; 4])]);
        assert_eq!(now.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["c.exe", "a.exe"]);
        assert_eq!((now[0].screen, now[1].at), (1, [500, 0, 1000, 50]));
    }

    /// Two windows of its own are laid out, moved, put back by the desk, one closed and opened again by it; the user's stay.
    #[test]
    #[ignore]
    fn a_desk_puts_real_windows_in_their_places() {
        let form = |title: &str, x: i32| {
            let ps = format!("Add-Type -AssemblyName System.Windows.Forms; $f = New-Object Windows.Forms.Form; $f.Text = '{title}'; $f.StartPosition = 'Manual'; $f.SetBounds({x}, 200, 500, 400); [void]$f.ShowDialog()");
            use std::os::windows::process::CommandExt;
            std::process::Command::new("powershell").args(["-NoProfile", "-Command", &ps]).creation_flags(0x0800_0000).spawn().unwrap()
        };
        let mine = || open_now().into_iter().filter(|w| w.1.title.starts_with("FM desk")).collect::<Vec<_>>();
        let until = |n: usize| (0..100).any(|_| mine().len() == n || { std::thread::sleep(Duration::from_millis(100)); false });
        let (mut a, mut b) = (form("FM desk one", 100), form("FM desk two", 700));
        assert!(until(2), "{:?}", mine());
        let desk = Desk { name: "Deneme".into(), seats: mine().into_iter().map(|w| w.1).collect(), others: true, ..Default::default() };
        let screens = crate::wm::screens();
        for (h, s) in mine() {
            put(h, &Seat { at: [300, 300, 300, 300], ..s }, &screens).unwrap();
        }
        assert!(mine().iter().all(|w| w.1.at[..2] == [300, 300]), "{:?}", mine());
        println!("{}", arrange(&desk, |_| panic!("both are open")));
        let same = |l: Vec<(isize, Seat)>| desk.seats.iter().all(|s| l.iter().any(|w| w.1.title == s.title && w.1.at.iter().zip(s.at).all(|(a, b)| (a - b).abs() <= 2)));
        assert!(same(mine()), "{:?} wanted {:?}", mine(), desk.seats);
        println!("{}", back().unwrap());
        assert!(mine().iter().all(|w| w.1.at[..2] == [300, 300]), "back: {:?}", mine());
        // one closed: it is started again and put where it stood
        let _ = b.kill();
        let _ = b.wait();
        assert!(until(1));
        let again = std::cell::RefCell::new(None);
        println!("{}", arrange(&desk, |s| { *again.borrow_mut() = Some(form(&s.title, 900)); Ok(()) }));
        assert!(until(2));
        std::thread::sleep(Duration::from_millis(1600));
        let all = same(mine());
        let l = mine();
        let _ = a.kill();
        let _ = again.into_inner().unwrap().kill();
        assert!(all, "{l:?} wanted {:?}", desk.seats);
    }

    /// The windows of this PC, only looked at.
    #[test]
    #[ignore]
    fn the_windows_of_this_pc() {
        for (_, s) in open_now() {
            println!("{:?} {} [{}] {} {:?}", s.stands, s.name, s.app, s.screen, s.at);
        }
    }
}

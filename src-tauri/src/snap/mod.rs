//! Taking things from the screen: a part of it, a window, words that cannot be selected, a colour.
//! What Windows does with Win+Shift+S, but there at once, without a page or another program, and
//! without any model: Windows' own text recognition reads the words, on this PC.
//!
//! | file | what |
//! |---|---|
//! | `over.rs` | the window over every screen, and the copy of the screens on it |
//! | `scene.rs` | what the pointer and the keys do there, and how it is painted |
//! | `read.rs` | words in the order they are read, and picking them |
//! | `hush.rs` | what on a picture had better not be shared |
//! | `card.rs` | what stays afterwards: the card, a pinned picture, a word that it was copied |
//! | `film.rs` | a part of the screen as a film, and `sound.rs` what is heard with it |
//! | `dim.rs` | a screen that Windows makes darker, measured, so that pictures of it are not |
//! | `draw.rs` | drawing over the live screen |
//! | `marks.rs` | what friends point at on a shared screen |
//! | `long.rs` | a page longer than the screen, scrolled and joined |
//! | `spot.rs` | a place that is watched until it changes |
//! | `mini.rs` | a window kept small and alive over the others |
//! | `shots.rs` | the screenshots on this PC, found by what is written on them |

pub(crate) mod card;
mod dim;
mod draw;
pub(crate) mod film;
mod hush;
pub(crate) mod letters;
mod long;
mod mini;
pub mod marks;
pub(crate) mod over;
pub mod paper;
pub mod read;
pub mod replay;
pub(crate) mod scene;
pub mod shots;
mod signs;
pub mod spot;
pub(crate) mod sound;

use crate::Lock;
use foolmoon_core::paint::Pic;
use foolmoon_core::Color;
use scene::Mode;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

pub(crate) fn t(tr: &str, en: &str) -> String {
    if crate::tools::tr() { tr.into() } else { en.into() }
}

/// Whether a key the hook saw belongs to what is up here.
pub fn key(vk: u16, win: bool) -> bool {
    over::key(vk, win) || draw::key(vk, win)
}

/// "snap", "snap:text", "snap:color", "snap:full", "snap:film" or "snap:draw", from a key, a command or a voice command.
pub fn start(app: &AppHandle, cmd: &str) {
    let app = app.clone();
    let cmd = cmd.to_string();
    let _ = std::thread::Builder::new().name("foolmoon-capture".into()).spawn(move || run(&app, &cmd));
}

/// From the launcher's own list: the launcher goes first, so it is not in the picture.
#[tauri::command]
pub async fn snap_start(app: AppHandle, cmd: String) {
    if let Some(l) = app.get_webview_window("launcher").filter(|w| w.is_visible().unwrap_or(false)) {
        let _ = app.run_on_main_thread(move || crate::hide_launcher(&l));
        // its fade has to be over before the picture is taken
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    start(&app, &cmd);
}

fn run(app: &AppHandle, cmd: &str) {
    let mode = match cmd {
        // the same keys end it
        "snap:film" if stop_film(false) => return,
        "snap:film" => Mode::Film,
        "snap:last" => return last_ones(app, Duration::from_secs(30)),
        "snap:last5" => return last_ones(app, Duration::from_secs(300)),
        "snap:draw" => return draw(app, None),
        "snap:full" => {
            let mut p = windows::Win32::Foundation::POINT::default();
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
            }
            let all = over::monitors();
            let m = all.iter().map(|m| m.0).find(|r| p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom).or(all.first().map(|m| m.0));
            if let Some(pic) = m.and_then(dim::shot) {
                taken(app, pic, "", (p.x, p.y));
            }
            return;
        }
        "snap:mini" => {
            scene::WHY.store(scene::KEEP, Relaxed);
            Mode::Place
        }
        "snap:long" => {
            scene::WHY.store(scene::LONG, Relaxed);
            Mode::Place
        }
        _ if cmd == "snap:watch" || cmd.starts_with("snap:watch:") => return watch(app, cmd.strip_prefix("snap:watch:").unwrap_or_default().trim(), crate::waits::Then::Tell),
        "snap:text" => Mode::Text,
        "snap:color" => Mode::Color,
        _ => Mode::Area,
    };
    did(app, over::run(mode));
}

/// A place on the screen is chosen and then watched until it changes, or until `word` stands there.
pub fn watch(app: &AppHandle, word: &str, then: crate::waits::Then) {
    scene::WHY.store(scene::WATCH, Relaxed);
    match over::run(Mode::Place) {
        over::Got::Place(at) => said(crate::waits::watch(spot::place(at), word, then).unwrap_or_else(|e| e), None),
        // something else was taken instead
        got => did(app, got),
    }
}

fn did(app: &AppHandle, got: over::Got) {
    match got {
        over::Got::Nothing => {}
        over::Got::Place(at) if scene::WHY.load(Relaxed) == scene::LONG => match long::run(at) {
            Some(pic) => taken(app, pic, "", ((at.left + at.right) / 2, (at.top + at.bottom) / 2)),
            None => said(t("Burası kaymıyor", "This does not scroll"), None),
        },
        over::Got::Place(at) => {
            tell(t("Sürükle, tekerlekle boyutla, çift tıkla git, sağ tıkla kapat", "Drag it, wheel to size, double click to go there, right click to close"));
            if !mini::run(at) {
                said(t("Orada bir pencere yok", "There is no window there"), None);
            }
        }
        over::Got::Picture { pic, app: from, at } => {
            let mid = (at.0 + pic.w / 2, at.1 + pic.h / 2);
            taken(app, pic, &from, mid);
        }
        over::Got::Film(at) => {
            let app = app.clone();
            roll(at, &films(), &|on| {
                let _ = app.emit("film", on);
            });
        }
        over::Got::Text(s, c) => {
            if crate::snippets::set_clipboard(&s) {
                said(if c.is_some() { s } else { t("Yazı kopyalandı", "The words are copied") }, c);
            } else {
                said(busy(), None);
            }
        }
        over::Got::Search(q) => {
            let _ = crate::shell::open(&crate::tools::search_url("", &q), "open");
        }
        over::Got::Open(l) => {
            let _ = crate::shell::open(&l, "open");
        }
    }
}

fn draw(app: &AppHandle, on: Option<windows::Win32::Foundation::RECT>) {
    let left = || said(t("Çizim duruyor. Win+Shift+D ile sürdür", "The drawing stays. Win+Shift+D goes on with it"), None);
    draw::run(on, &|pic, at| taken(app, pic, "", at), &|| {
        std::thread::spawn(left);
    });
}

/// Draws over the screen this PC shares in a call, wherever the pointer is.
#[tauri::command]
pub fn snap_draw(app: AppHandle, on: marks::Shown) {
    let at = marks::place(&on);
    let _ = std::thread::Builder::new().name("foolmoon-draw".into()).spawn(move || draw(&app, at));
}

fn busy() -> String {
    t("Pano şu an kullanılamıyor", "The clipboard is busy right now")
}

/// The same from elsewhere, without waiting for it to go.
pub fn tell(s: String) {
    std::thread::spawn(move || said(s, None));
}

/// A word next to the pointer, gone in a moment.
fn said(s: String, swatch: Option<Color>) {
    let mut p = windows::Win32::Foundation::POINT::default();
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
    }
    let theme = foolmoon_core::Theme::load().unwrap_or_default();
    let (_, k) = card::around((p.x, p.y));
    let face = card::Word::new(&s, swatch, theme.choice.resolve(), k);
    card::live(Box::new(face), card::Place::Near((p.x, p.y)), k, theme.motion != "full", |_, _| false);
}

/// The picture goes to the clipboard first, then the card comes up, and only then it is packed,
/// kept as a file, put into the clipboard history and read.
fn taken(app: &AppHandle, pic: Pic, from: &str, at: (i32, i32)) {
    crate::trophies::did("shot", 1);
    let s = crate::settings::stored();
    let pic = Arc::new(pic);
    if !crate::clipboard::set_pic(&pic) {
        crate::logs::write("capture", "the clipboard was busy");
    }
    let file = Arc::new(OnceLock::new());
    if !s.snap_no_card {
        let (a, p, f, keep) = (app.clone(), pic.clone(), file.clone(), !s.snap_no_file);
        let _ = std::thread::Builder::new().name("foolmoon-card".into()).spawn(move || card::card(a, p, keep, f, at));
    }
    let Some(png) = shots::encode(&pic) else { return };
    let dir = if s.snap_no_file { passing() } else { shots::folder() };
    let _ = std::fs::create_dir_all(&dir);
    let path = shots::free(&dir, &shots::name(from));
    if let Err(e) = std::fs::write(&path, &png) {
        crate::logs::write("capture", &format!("{}: {e}", path.display()));
    } else {
        let _ = file.set(path.clone());
    }
    crate::clipboard::add_picture(png, pic.w as u32, pic.h as u32, from);
    if !s.snap_no_file {
        let _ = app.emit("shots-changed", ());
        let _com = crate::com::Com::mta();
        shots::note(&path, &pic, from);
        let _ = app.emit("shots-changed", ());
    }
}

/* ---------- a film ---------- */

/// The film that is being made.
static FILM: Mutex<Option<Arc<film::Talk>>> = Mutex::new(None);

pub fn filming() -> bool {
    FILM.guard().as_ref().is_some_and(|t| !t.done.load(Relaxed))
}
/// Ends the film that is being made; whether there was one. `wait`: until its file is whole.
pub fn stop_film(wait: bool) -> bool {
    let Some(talk) = FILM.guard().clone() else { return false };
    talk.stop.store(true, Relaxed);
    let t0 = std::time::Instant::now();
    while wait && !talk.done.load(Relaxed) && t0.elapsed() < Duration::from_secs(6) {
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

/// Which of the two is heard, as it was left last.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Heard {
    sound: bool,
    mic: bool,
}
impl Default for Heard {
    fn default() -> Heard {
        Heard { sound: true, mic: false }
    }
}
fn heard() -> PathBuf {
    crate::store::dir().join("film.json")
}

/// Where Windows' own recordings are too.
fn films() -> PathBuf {
    let videos = crate::tools::videos();
    let names = ["Ekran Kayıtları", "Screen Recordings"];
    names.iter().map(|n| videos.join(n)).find(|p| p.is_dir()).unwrap_or_else(|| videos.join(t(names[0], names[1])))
}

/// Records `at` into `dir` until it is stopped; `on` hears when it begins and ends.
fn roll(at: windows::Win32::Foundation::RECT, dir: &Path, on: &dyn Fn(bool)) {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    let talk = Arc::new(film::Talk::default());
    {
        let mut now = FILM.guard();
        if now.is_some() {
            return;
        }
        *now = Some(talk.clone());
    }
    let was: Heard = crate::store::bytes(&heard()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    talk.sound.store(was.sound, Relaxed);
    talk.mic.store(was.mic, Relaxed);
    let mid = ((at.left + at.right) / 2, (at.top + at.bottom) / 2);
    let mon = unsafe { MonitorFromPoint(POINT { x: mid.0, y: mid.1 }, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
    let _ = unsafe { GetMonitorInfoW(mon, &mut info) };
    let (all, free) = (info.rcMonitor, info.rcWork);
    let at = film::part(at, all);
    let (w, h) = (at.right - at.left, at.bottom - at.top);
    // the choosing is gone from the screen before the first picture
    std::thread::sleep(Duration::from_millis(60));
    let still = over::grab(at.left, at.top, w, h);
    let theme = foolmoon_core::Theme::load().unwrap_or_default();
    let (look, quiet, k) = (theme.choice.resolve(), theme.motion != "full", card::around(mid).1);
    let whole = w >= all.right - all.left && h >= all.bottom - all.top;
    if !whole {
        let b = (2. * k).round();
        let edge = card::Edge { size: (w as f32 + 2. * b, h as f32 + 2. * b), talk: talk.clone(), color: look.tokens.accent };
        let place = card::Place::At((at.left - b as i32, at.top - b as i32));
        let _ = std::thread::Builder::new().name("foolmoon-film-edge".into()).spawn(move || card::live(Box::new(edge), place, k, true, |_, _| false));
    }
    {
        let (sw, sh) = card::Face::size(&card::Strip::new(talk.clone(), look.clone(), k));
        // under the part; where there is no room, inside it at the bottom of the screen
        let below = at.bottom as f32 + 14. * k;
        let y = if below + sh > free.bottom as f32 - 6. * k { free.bottom as f32 - sh - 18. * k } else { below };
        let x = (mid.0 as f32 - sw / 2.).clamp(free.left as f32 + 8. * k, (free.right as f32 - sw - 8. * k).max(free.left as f32 + 8. * k));
        let (talk, look) = (talk.clone(), look.clone());
        let _ = std::thread::Builder::new().name("foolmoon-film-strip".into()).spawn(move || {
            let strip = card::Strip::new(talk.clone(), look, k);
            card::live(Box::new(strip), card::Place::At((x as i32, y as i32)), k, quiet, |a, _| {
                let flip = |b: &AtomicBool| {
                    b.fetch_xor(true, Relaxed);
                };
                match a {
                    card::Act::Stop => talk.stop.store(true, Relaxed),
                    card::Act::Trash => talk.drop.store(true, Relaxed),
                    card::Act::Pause => flip(&talk.pause),
                    card::Act::Mic => flip(&talk.mic),
                    card::Act::Sound => flip(&talk.sound),
                    _ => {}
                }
                if matches!(a, card::Act::Mic | card::Act::Sound) {
                    let now = Heard { sound: talk.sound.load(Relaxed), mic: talk.mic.load(Relaxed) };
                    let _ = std::fs::write(heard(), serde_json::to_vec(&now).unwrap_or_default());
                }
                false
            });
        });
    }
    let _ = std::fs::create_dir_all(dir);
    let path = shots::free(dir, &shots::name("").replace(".png", ".mp4"));
    let local = windows::Win32::Foundation::RECT { left: at.left - all.left, top: at.top - all.top, right: at.right - all.left, bottom: at.bottom - all.top };
    on(true);
    // a fault in it ends the film, not the strip's wait for its end
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| film::film(mon, local, &path, &talk))).unwrap_or_else(|_| Err("panic".into()));
    talk.done.store(true, Relaxed);
    *FILM.guard() = None;
    on(false);
    match r {
        Err(e) => said(e, None),
        Ok(()) if talk.drop.load(Relaxed) => {}
        Ok(()) => {
            crate::trophies::did("film", 1);
            let size = std::fs::metadata(&path).map_or(0, |m| m.len());
            let say = format!("{}  ·  {}", card::clock(talk.long().as_secs().max(1)), megabytes(size));
            let pic = still.unwrap_or_else(|| Pic::new(160, 90));
            let face = card::Card::film(&pic, say, look, k);
            done(face, path, mid, k, quiet);
        }
    }
}

/// Whether the last minutes are held ready, as Settings has it. Off again, what was held is thrown away.
pub fn hold(on: bool) -> Result<(), String> {
    if !on {
        replay::stop();
        return Ok(());
    }
    if !crate::luna::has() {
        replay::stop();
        return Err(t("Son dakikaları hazır tutmak Luna'da.", "Holding the last minutes ready comes with Luna."));
    }
    replay::start(|on| crate::moon::emit("replay", serde_json::json!(on)))
}
/// Switched in Settings: what stands in the way is said.
pub fn switched(on: bool) {
    if let Err(e) = hold(on) {
        said(e, None);
    }
}
/// When FoolMoon starts.
pub fn hold_as_set() {
    replay::sweep();
    if crate::settings::stored().replay {
        if let Err(e) = hold(true) {
            crate::logs::write("film", &format!("the last minutes are not held: {e}"));
        }
    }
}
#[tauri::command]
pub fn replay_on() -> bool {
    replay::on()
}
/// The last `last` of the main screen as a file beside the other recordings.
pub fn keep_last(last: Duration) -> Result<(PathBuf, Duration), String> {
    if !crate::luna::has() {
        replay::stop();
        return Err(t("Son dakikaları hazır tutmak Luna'da.", "Holding the last minutes ready comes with Luna."));
    }
    let r = replay::save(last, &films())?;
    crate::trophies::did("film", 1);
    Ok(r)
}
fn last_ones(_app: &AppHandle, last: Duration) {
    match keep_last(last) {
        Err(e) => said(e, None),
        Ok((path, long)) => {
            let size = std::fs::metadata(&path).map_or(0, |m| m.len());
            let mut p = windows::Win32::Foundation::POINT::default();
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
            }
            let theme = foolmoon_core::Theme::load().unwrap_or_default();
            let k = card::around((p.x, p.y)).1;
            let face = card::Card::film(&Pic::new(160, 90), format!("{}  ·  {}", card::clock(long.as_secs().max(1)), megabytes(size)), theme.choice.resolve(), k);
            done(face, path, (p.x, p.y), k, theme.motion != "full");
        }
    }
}

fn megabytes(b: u64) -> String {
    let s = if b < 10 << 20 { format!("{:.1} MB", b.max(1 << 17) as f64 / 1048576.) } else { format!("{} MB", b >> 20) };
    if crate::tools::tr() { s.replace('.', ",") } else { s }
}
/// The card for a finished film.
fn done(face: card::Card, path: PathBuf, at: (i32, i32), k: f32, quiet: bool) {
    card::live(Box::new(face), card::Place::Corner(at), k, quiet, |a, hwnd| match a {
        card::Act::Drag => {
            let _ = crate::shelf::drag(Some(hwnd), &[path.to_string_lossy().into_owned()]);
            false
        }
        card::Act::Play => {
            let _ = crate::shell::open(&path.to_string_lossy(), "open");
            true
        }
        card::Act::Copy => {
            crate::clipboard::set_files(&[path.to_string_lossy().into_owned()]);
            true
        }
        card::Act::All => {
            let _ = crate::shell::reveal(&path);
            true
        }
        // for a chat: made, and ready to be pasted
        card::Act::Gif => {
            let path = path.clone();
            std::thread::spawn(move || {
                said(t("GIF hazırlanıyor", "Making the GIF"), None);
                match crate::remake::make(&[path], "gif", &mut |_| ()) {
                    Ok(p) if crate::clipboard::set_files(&p.iter().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>()) => {
                        let size = p.first().and_then(|p| std::fs::metadata(p).ok()).map_or(0, |m| m.len());
                        said(format!("{}  ·  {}", t("GIF kopyalandı", "The GIF is copied"), megabytes(size)), None);
                    }
                    Ok(_) => said(busy(), None),
                    Err(e) => said(e, None),
                }
            });
            true
        }
        card::Act::Trash => {
            // (a film still being read by another program stays, and so does its card)
            crate::files::trash(&path.to_string_lossy()).is_ok()
        }
        _ => false,
    });
}

/// Pictures that are not kept still have to be a file to be dragged; they go after a day.
fn passing() -> PathBuf {
    let d = std::env::temp_dir().join("FoolMoon").join("shots");
    for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
        let old = e.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|t| t > Duration::from_secs(86_400)));
        if old {
            let _ = std::fs::remove_file(e.path());
        }
    }
    d
}

/// The window in front, as it is kept when the user asks for that.
pub struct Piece {
    pub app: String,
    pub title: String,
    pub text: String,
    pub png: Vec<u8>,
    /// So many places on it were covered.
    pub hidden: usize,
}
/// Reads the window in front. One that does not let itself be filmed is left alone, and what looks like a password, a key or a number to
/// keep is covered on the picture and left out of the words.
pub fn front_piece() -> Result<Piece, String> {
    let h = crate::fg::front_now();
    if h.is_invalid() || crate::fg::ours_in_front() {
        return Err(t("Önde saklanacak bir pencere yok.", "There is no window in front to keep."));
    }
    piece_of(h)
}
fn piece_of(h: windows::Win32::Foundation::HWND) -> Result<Piece, String> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowDisplayAffinity, GetWindowThreadProcessId, WDA_NONE};
    let none = || t("Önde saklanacak bir pencere yok.", "There is no window in front to keep.");
    let title = crate::procs::title_of(h);
    if title.trim().is_empty() {
        return Err(none());
    }
    let (mut shut, mut pid, mut r) = (0u32, 0u32, RECT::default());
    unsafe {
        let _ = GetWindowDisplayAffinity(h, &mut shut);
        GetWindowThreadProcessId(h, Some(&mut pid));
        DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as *mut _, std::mem::size_of::<RECT>() as u32).map_err(|_| none())?;
    }
    if shut != WDA_NONE.0 {
        return Err(t("Bu pencere ekranının alınmasını istemiyor, saklamadım.", "This window doesn't want its picture taken, so I didn't keep it."));
    }
    // only what is on a screen
    let on = over::monitors().into_iter().map(|m| m.0).fold(None::<RECT>, |a, m| Some(a.map_or(m, |a| RECT { left: a.left.min(m.left), top: a.top.min(m.top), right: a.right.max(m.right), bottom: a.bottom.max(m.bottom) }))).ok_or_else(none)?;
    let r = RECT { left: r.left.max(on.left), top: r.top.max(on.top), right: r.right.min(on.right), bottom: r.bottom.min(on.bottom) };
    if r.right - r.left < 40 || r.bottom - r.top < 40 {
        return Err(none());
    }
    let pic = dim::shot(r).ok_or_else(|| t("Ekranın görüntüsü alınamadı.", "The screen's picture could not be taken."))?;
    let app = crate::procs::exe_path(pid).map(|e| crate::procs::app_name(&e)).unwrap_or_default();
    let _com = crate::com::Com::mta();
    let (page, each) = read::read_each(&pic).unwrap_or_default();
    let (pic, text, hidden) = covered(pic, &page, &each);
    Ok(Piece { app, title, text, png: shots::encode(&pic).ok_or_else(|| t("Görüntü hazırlanamadı.", "The picture could not be made."))?, hidden })
}
/// What had better not be seen, also where only one look found it.
fn to_hide(page: &read::Page, each: &[read::Page]) -> Vec<foolmoon_core::paint::Rect> {
    let mut hide = hush::find(page);
    for b in each.iter().flat_map(hush::find) {
        // (two looks at one place differ by a pixel or two)
        match hide.iter_mut().find(|h| { let c = h.cut(&b); c.w.max(0.) * c.h.max(0.) > 0.6 * (b.w * b.h).min(h.w * h.h) }) {
            Some(h) => *h = h.join(&b),
            None => hide.push(b),
        }
    }
    hide
}
/// The picture with what had better not be kept painted over, the words without it, and how many places that were.
fn covered(mut pic: Pic, page: &read::Page, each: &[read::Page]) -> (Pic, String, usize) {
    let hide = to_hide(page, each);
    for b in &hide {
        let (x0, y0) = ((b.x.max(0.) as i32).min(pic.w), (b.y.max(0.) as i32).min(pic.h));
        let (x1, y1) = ((b.right().ceil() as i32).clamp(x0, pic.w), (b.bottom().ceil() as i32).clamp(y0, pic.h));
        for y in y0..y1 {
            pic.px[(y * pic.w + x0) as usize..(y * pic.w + x1) as usize].fill(0xFF20_2020);
        }
    }
    let open: Vec<usize> = (0..page.words.len())
        .filter(|&i| {
            let r = &page.words[i].at;
            let (x, y) = (r.x + r.w / 2., r.y + r.h / 2.);
            !hide.iter().any(|b| x >= b.x && x <= b.right() && y >= b.y && y <= b.bottom())
        })
        .collect();
    let text = page.text(&open, false);
    (pic, text, hide.len())
}

/// Reads the QR codes on the screens and copies what they say: that, and the web address the first one leads to.
pub fn code_on_screen() -> Result<(String, Option<String>), String> {
    let codes: Vec<String> = over::monitors().iter().filter_map(|(m, ..)| over::grab(m.left, m.top, m.right - m.left, m.bottom - m.top)).flat_map(|p| read::code_words(&p)).collect();
    let Some(first) = codes.first() else { return Err(t("Ekranda okunabilen bir QR kodu göremedim. Biraz büyütüp yeniden dene.", "I see no QR code on the screen that can be read. Try it a little larger.")) };
    let all = codes.join("\n");
    let link = read::link(first).filter(|l| l.starts_with("http"));
    let copied = if crate::snippets::set_clipboard(&all) { t("Kopyaladım.", "Copied.") } else { busy() };
    Ok((format!("{}: {all}\n{copied}", t("Kodda yazan", "The code says")), link))
}

/// Reads the words on a picture and copies them.
fn words_of(pic: &Pic, _at: (i32, i32)) {
    let _com = crate::com::Com::mta();
    match shots::words(pic) {
        Ok(s) if s.trim().is_empty() => said(t("Resimde yazı yok", "There are no words on it"), None),
        Ok(s) if crate::snippets::set_clipboard(&s) => said(t("Resimdeki yazı kopyalandı", "Its words are copied"), None),
        Ok(_) => said(busy(), None),
        Err(e) => said(e, None),
    }
}

/// Keeps a picture on top of everything until it is put away. `at`: its middle on the desktop.
fn pin(pic: Arc<Pic>, at: Option<(i32, i32)>) {
    let _ = std::thread::Builder::new().name("foolmoon-pin".into()).spawn(move || {
        let at = at.unwrap_or_else(|| {
            let mut p = windows::Win32::Foundation::POINT::default();
            unsafe {
                let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
            }
            (p.x, p.y)
        });
        let theme = foolmoon_core::Theme::load().unwrap_or_default();
        let (room, k) = card::around(at);
        let face = card::Pin::new(pic.clone(), theme.choice.resolve(), k, (room.w, room.h));
        let (w, h) = card::Face::size(&face);
        let r = foolmoon_core::paint::Rect::new(at.0 as f32 - w / 2., at.1 as f32 - h / 2., w, h).within(&room);
        card::live(Box::new(face), card::Place::At((r.x as i32, r.y as i32)), k, theme.motion != "full", |a, _| {
            if *a == card::Act::Copy {
                crate::clipboard::set_pic(&pic);
            }
            false
        });
    });
}

/* ---------- the list in the launcher ---------- */

/// The picture the list is opened for, and the one that is being drawn on.
static WISH: Mutex<Option<String>> = Mutex::new(None);
static MARK: Mutex<Option<String>> = Mutex::new(None);

/// Opens the list with this picture first.
fn show(app: &AppHandle, path: &str) {
    *WISH.guard() = Some(path.into());
    crate::run_command(app, "shots");
    let _ = app.emit("shots-wish", ());
}

/// Opens the window for drawing on a picture: as large as the picture, as far as the screen allows.
fn draw_on(app: &AppHandle, path: &std::path::Path) -> Result<(), String> {
    *MARK.guard() = Some(path.to_string_lossy().into_owned());
    if let Some(w) = app.get_webview_window("mark") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = w.emit("mark-open", ());
        return Ok(());
    }
    let (w, h) = image::image_dimensions(path).map_err(|e| e.to_string())?;
    let mut p = windows::Win32::Foundation::POINT::default();
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut p);
    }
    let (room, k) = card::around((p.x, p.y));
    let (rw, rh) = ((room.w / k) as f64, (room.h / k) as f64);
    let size = ((w as f32 / k) as f64 + 84.).clamp(760., (rw * 0.9).max(760.));
    let tall = ((h as f32 / k) as f64 + 132.).clamp(460., (rh * 0.9).max(460.));
    let at = ((room.x / k) as f64 + (rw - size) / 2., (room.y / k) as f64 + (rh - tall) / 2.);
    use tauri::utils::config::WindowEffectsConfig;
    tauri::WebviewWindowBuilder::new(app, "mark", tauri::WebviewUrl::App("mark.html".into()))
        .title("FoolMoon")
        .inner_size(size, tall)
        .min_inner_size(700., 420.)
        .position(at.0, at.1.max((room.y / k) as f64))
        .theme(Some(tauri::Theme::Dark))
        .transparent(true)
        .effects(WindowEffectsConfig { effects: vec![crate::backdrop()], ..Default::default() })
        .build()
        .map(|w| {
            crate::style_frame(&w, 0x0024_1d2a, 0x001a_1618);
            let _ = w.set_focus();
        })
        .map_err(|e| e.to_string())
}
#[tauri::command]
pub async fn shot_mark(app: AppHandle, path: String) -> Result<(), String> {
    let p = shots::ours(&path)?;
    draw_on(&app, &p)
}
#[tauri::command]
pub fn mark_path() -> Option<String> {
    MARK.guard().clone()
}
#[tauri::command]
pub async fn mark_close(app: AppHandle) {
    if let Some(w) = app.get_webview_window("mark") {
        let _ = w.close();
    }
}

async fn off<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn shots_wish() -> Option<String> {
    WISH.guard().take()
}
#[tauri::command]
pub async fn shots_list() -> Result<Vec<shots::Shot>, String> {
    off(|| Ok(shots::list())).await
}
/// The list is open (its unread pictures are read), or closed again.
#[tauri::command]
pub async fn shots_watch(app: AppHandle, open: bool) {
    shots::watch(&app, open);
}
#[tauri::command]
pub async fn shot_thumb(path: String) -> Result<Option<String>, String> {
    off(move || {
        let p = shots::ours(&path)?;
        Ok(crate::icons::render_name(&p.to_string_lossy(), 256, false).map(|png| crate::icons::data_url(&png)))
    })
    .await
}
/// The picture as it is on the disk, to look at closely or to draw on.
#[tauri::command]
pub async fn shot_image(path: String) -> Result<tauri::ipc::Response, String> {
    off(move || std::fs::read(shots::ours(&path)?).map(tauri::ipc::Response::new).map_err(|e| e.to_string())).await
}
fn pic_at(path: &str) -> Result<Pic, String> {
    shots::load(&shots::ours(path)?).ok_or_else(|| t("Bu resim açılamadı.", "That picture couldn't be opened."))
}
#[tauri::command]
pub async fn shot_copy(path: String) -> Result<(), String> {
    off(move || crate::clipboard::set_pic(&pic_at(&path)?).then_some(()).ok_or_else(busy)).await
}
/// Into the app that was in front before the launcher.
#[tauri::command]
pub async fn shot_paste(app: AppHandle, path: String) -> Result<(), String> {
    off(move || crate::clipboard::set_pic(&pic_at(&path)?).then_some(()).ok_or_else(busy)).await?;
    crate::cmd::launcher::launcher_hide(app);
    crate::cmd::launcher::back_to_app().await;
    let _ = tauri::async_runtime::spawn_blocking(crate::fg::send_paste).await;
    Ok(())
}
/// Copies the words on it; how many lines there were.
#[tauri::command]
pub async fn shot_words(path: String) -> Result<usize, String> {
    off(move || {
        let _com = crate::com::Com::mta();
        let s = shots::words(&pic_at(&path)?)?;
        if s.trim().is_empty() {
            return Ok(0);
        }
        crate::snippets::set_clipboard(&s).then(|| s.lines().filter(|l| !l.trim().is_empty()).count()).ok_or_else(busy)
    })
    .await
}
/// Where something private is written on it: [x, y, w, h] in its own pixels.
#[tauri::command]
pub async fn shot_private(path: String) -> Result<Vec<[f32; 4]>, String> {
    off(move || {
        let _com = crate::com::Com::mta();
        let (page, each) = read::read_each(&pic_at(&path)?)?;
        Ok(to_hide(&page, &each).iter().map(|r| [r.x, r.y, r.w, r.h]).collect())
    })
    .await
}
#[tauri::command]
pub async fn shot_pin(path: String) -> Result<(), String> {
    off(move || {
        pin(Arc::new(pic_at(&path)?), None);
        Ok(())
    })
    .await
}
#[tauri::command]
pub async fn shot_delete(app: AppHandle, path: String) -> Result<(), String> {
    off(move || {
        shots::forget(&app, &shots::ours(&path)?)
    })
    .await
}
/// A picture that was drawn on: kept next to the one it was made from, and copied. The body is the
/// PNG, the header the name of the first one.
#[tauri::command]
pub async fn shot_save(app: AppHandle, request: tauri::ipc::Request<'_>) -> Result<String, String> {
    let from = request.headers().get("x-from").and_then(|h| h.to_str().ok()).map(percent).unwrap_or_default();
    let tauri::ipc::InvokeBody::Raw(png) = request.body().clone() else { return Err("no picture".into()) };
    off(move || {
        let img = image::load_from_memory_with_format(&png, image::ImageFormat::Png).map_err(|e| e.to_string())?.into_rgba8();
        let px = img.pixels().map(|c| 0xFF00_0000 | (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32).collect();
        let pic = Pic { w: img.width() as i32, h: img.height() as i32, px };
        crate::clipboard::set_pic(&pic);
        let old = shots::ours(&from)?;
        let stem = old.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let mark = t("çizimli", "marked");
        let name = if stem.contains(&format!(" - {mark}")) { format!("{stem}.png") } else { format!("{stem} - {mark}.png") };
        let path = shots::free(old.parent().unwrap_or(&shots::folder()), &name);
        std::fs::write(&path, shots::encode(&pic).ok_or("no picture")?).map_err(|e| e.to_string())?;
        let _com = crate::com::Com::mta();
        shots::note(&path, &pic, "");
        let _ = app.emit("shots-changed", ());
        Ok(path.to_string_lossy().into_owned())
    })
    .await
}
/// A header only holds plain letters: the rest comes as %C3%BC.
fn percent(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let hex = (b[i] == b'%').then(|| b.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok())).flatten();
        out.push(hex.unwrap_or(b[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    /// A window of the test's own, with a password and a card number on it: its words are read, and those two are not among them.
    #[test]
    #[ignore]
    fn a_window_is_kept_without_its_secrets() {
        use windows::core::w;
        use windows::Win32::Foundation::{COLORREF, RECT};
        use windows::Win32::Graphics::Gdi::*;
        use windows::Win32::UI::WindowsAndMessaging::*;
        let Ok(out) = std::env::var("FOOLMOON_OUT") else { return };
        unsafe {
            let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), w!("Elektrik faturası"), WS_POPUP | WS_VISIBLE, 60, 60, 900, 420, None, None, None, None).unwrap();
            let dc = GetDC(Some(h));
            FillRect(dc, &RECT { left: 0, top: 0, right: 900, bottom: 420 }, HBRUSH(GetStockObject(WHITE_BRUSH).0));
            let f = CreateFontW(-30, 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
            let was = SelectObject(dc, f.into());
            SetTextColor(dc, COLORREF(0));
            for (n, s) in ["Son ödeme tarihi 14 Ocak", "Toplam tutar 845 lira", "Şifre: Kx7!pQ92zL", "Kart 5412 7534 8821 0094", "IBAN TR33 0006 1005 1978 6457 8413 26"].iter().enumerate() {
                let s: Vec<u16> = s.encode_utf16().collect();
                let _ = TextOutW(dc, 40, 30 + n as i32 * 75, &s);
            }
            SelectObject(dc, was);
            let _ = DeleteObject(f.into());
            ReleaseDC(Some(h), dc);
            let _ = GdiFlush();
            std::thread::sleep(std::time::Duration::from_millis(300));
            let shown = super::piece_of(h);
            // one that does not want to be filmed is left alone
            let _ = SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
            let shut = super::piece_of(h).map(|p| p.title);
            let _ = DestroyWindow(h);
            let p = shown.unwrap();
            println!("{} | {} | hidden {} | {:?}", p.app, p.title, p.hidden, p.text);
            let file = std::path::Path::new(&out).join("kept.png");
            std::fs::write(&file, &p.png).unwrap();
            let pic = shots::load(&file).unwrap();
            for l in super::read::read_each(&pic).unwrap().1 {
                println!("one look: {:?}", l.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>());
            }
            assert!(p.text.contains("845") && p.text.contains("14 Ocak"));
            assert!(!p.text.contains("7534") && !p.text.contains("0006") && !p.text.contains("pQ92") && p.hidden >= 3);
            assert!(shut.is_err());
        }
    }

    use super::*;

    /// The whole way on the real screen, over a window of its own: the strip comes, is pressed (by a message: the mouse stays where
    /// it is), the film ends, the card comes and goes. FOOLMOON_OUT=<dir> cargo test the_whole_recording -- --ignored --nocapture
    #[test]
    #[ignore]
    fn the_whole_recording() {
        use windows::core::w;
        use windows::Win32::Foundation::{HWND, LPARAM, RECT, WPARAM};
        use windows::Win32::UI::WindowsAndMessaging::*;
        let Ok(out) = std::env::var("FOOLMOON_OUT") else { return };
        let dir = PathBuf::from(out).join("roll");
        let _ = std::fs::remove_dir_all(&dir);
        let at = RECT { left: 80, top: 80, right: 720, bottom: 440 };
        // (its own class: the running FoolMoon's cards are left alone)
        let me = std::process::id();
        let windows = move || {
            let (mut all, mut h) = (Vec::new(), HWND::default());
            while let Ok(n) = unsafe { FindWindowExW(None, Some(h), w!("FoolMoonCard"), None) } {
                let mut pid = 0;
                unsafe { GetWindowThreadProcessId(n, Some(&mut pid)) };
                if pid == me && unsafe { IsWindowVisible(n) }.as_bool() {
                    let mut r = RECT::default();
                    let _ = unsafe { GetWindowRect(n, &mut r) };
                    all.push((n.0 as isize, r));
                }
                h = n;
            }
            all
        };
        let press = |h: isize, x: f32, y: f32| unsafe {
            let p = LPARAM((x as isize & 0xFFFF) | (y as isize) << 16);
            let _ = PostMessageW(Some(HWND(h as _)), WM_LBUTTONDOWN, WPARAM(1), p);
            let _ = PostMessageW(Some(HWND(h as _)), WM_LBUTTONUP, WPARAM(0), p);
        };
        unsafe {
            let stage = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("Static"), w!(""), WS_POPUP | WS_VISIBLE | WINDOW_STYLE(4), 80, 80, 640, 360, None, None, None, None).unwrap();
            let turn = |ms: u64| {
                let t0 = std::time::Instant::now();
                while t0.elapsed() < Duration::from_millis(ms) {
                    let mut m = MSG::default();
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                        DispatchMessageW(&m);
                    }
                    std::thread::sleep(Duration::from_millis(8));
                }
            };
            turn(100);
            let d2 = dir.clone();
            let t0 = std::time::Instant::now();
            let job = std::thread::spawn(move || roll(at, &d2, &|on| println!("film {on} at {} ms", t0.elapsed().as_millis())));
            turn(1200);
            let seen = windows();
            println!("while it runs: {:?}", seen.iter().map(|(_, r)| (r.left, r.top, r.right - r.left, r.bottom - r.top)).collect::<Vec<_>>());
            assert_eq!(seen.len(), 2, "the red edge and the strip");
            let k = card::around((400, 260)).1;
            let (strip, r) = seen.iter().copied().min_by_key(|(_, r)| r.bottom - r.top).unwrap();
            let pad = (card::AROUND * k).round();
            let (w, h) = ((r.right - r.left) as f32 - 2. * pad, (r.bottom - r.top) as f32 - 2. * pad);
            // pause, on again, stop: the strip's third and fourth buttons
            let cell = |i: f32| w - 6. * k - 36. * k * i - 4. * k * (i - 1.) + 18. * k + pad;
            press(strip, cell(3.), h / 2. + pad);
            turn(800);
            press(strip, cell(3.), h / 2. + pad);
            turn(900);
            press(strip, cell(2.), h / 2. + pad);
            turn(1600);
            let seen = windows();
            println!("after it: {:?}, {} ms", seen.iter().map(|(_, r)| (r.left, r.top, r.right - r.left, r.bottom - r.top)).collect::<Vec<_>>(), t0.elapsed().as_millis());
            assert_eq!(seen.len(), 1, "only the card");
            assert!(FILM.guard().is_none());
            // put away with the other button
            let _ = PostMessageW(Some(HWND(seen[0].0 as _)), WM_RBUTTONUP, WPARAM(0), LPARAM(0));
            turn(600);
            assert!(windows().is_empty() && job.is_finished());
            let _ = DestroyWindow(stage);
        }
        let films: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|f| (f.path(), f.metadata().unwrap().len())).collect();
        println!("{films:?}");
        assert!(films.len() == 1 && films[0].1 > 10_000);
    }

    #[test]
    fn a_name_comes_back_whole_from_a_header() {
        assert_eq!(super::percent("C:%5CEkran%20g%C3%B6r%C3%BCnt%C3%BCs%C3%BC%205%.png"), "C:\\Ekran görüntüsü 5%.png");
    }
}

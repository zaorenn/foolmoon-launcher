//! What stays on the screen after something was taken: a word that it was copied, a small card with
//! the picture on it, and pictures pinned over everything else. Each is one little window with a
//! thread of its own, and both are gone when it closes.

use super::film::Talk;
use super::letters::Letters;
use super::over::{monitors, Back};
use super::scene::{cast, thin};
use super::{signs, t};
use foolmoon_core::paint::{Canvas, Mark, Pic, Rect};
use foolmoon_core::{Color, Look};
use std::cell::{Cell as Flag, RefCell};
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tauri::AppHandle;
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Ole::{OleInitialize, OleUninitialize};
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetDoubleClickTime as double_time, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT};
use windows::Win32::UI::WindowsAndMessaging::*;

/// Room around the stone for its shadow.
pub(super) const AROUND: f32 = 44.;

/// What a little window does with the pointer.
#[derive(Clone, PartialEq, Debug)]
pub enum Act {
    Nothing,
    Close,
    /// The window is held and goes where the pointer goes.
    Carry,
    /// The file on the card is being dragged out.
    Drag,
    Edit,
    Words,
    Pin,
    Copy,
    All,
    Trash,
    Grow(f32),
    /// Only to be painted again.
    Paint,
    Play,
    Sound,
    Mic,
    Pause,
    Stop,
    Gif,
    /// A paper's own button, by its number.
    Button(usize),
}

pub trait Face {
    /// Without the room for its shadow.
    fn size(&self) -> (f32, f32);
    fn paint(&self, c: &mut Canvas, at: Rect, k: f32);
    /// The pointer is here (from the stone's corner), or has left. Whether it looks different now.
    fn over(&mut self, _p: Option<(f32, f32)>) -> bool {
        false
    }
    /// The button went down here, then up without having moved, or moved away while held.
    fn press(&self, _p: (f32, f32)) -> Act {
        Act::Nothing
    }
    fn pull(&self, _p: (f32, f32)) -> Act {
        Act::Nothing
    }
    fn wheel(&self, _up: bool) -> Act {
        Act::Nothing
    }
    fn act(&mut self, _a: &Act) {}
    /// It changes by itself: how often it is asked, in milliseconds, and what it wants then.
    fn beat(&self) -> Option<u32> {
        None
    }
    fn tick(&mut self) -> Act {
        Act::Nothing
    }
    /// It is on the screen, but on no picture and no film of it.
    fn unseen(&self) -> bool {
        false
    }
    /// Only to be looked at: clicks go to what is under it.
    fn ghost(&self) -> bool {
        false
    }
    /// How long it stays when nobody is on it.
    fn stays(&self) -> Option<Duration>;
}

fn stone(c: &mut Canvas, look: &Look, r: &Rect, rad: f32, k: f32) {
    c.relief(r, rad, &cast(look), k);
    c.fill(r, rad, look.tokens.float.with_alpha(1.));
    let lip: Vec<_> = look.relief.raise2.iter().copied().filter(|s| s.inset).collect();
    c.relief(r, rad, &lip, k);
}

/* ---------- a word ---------- */

pub struct Word {
    look: Look,
    letters: RefCell<Letters>,
    say: String,
    swatch: Option<Color>,
    k: f32,
}
impl Word {
    pub fn new(say: &str, swatch: Option<Color>, look: Look, k: f32) -> Word {
        Word { look, letters: RefCell::new(Letters::new()), say: say.into(), swatch, k }
    }
}
impl Face for Word {
    fn size(&self) -> (f32, f32) {
        let m = self.letters.borrow_mut().get(&self.say, 13. * self.k, 600);
        ((m.w as f32 + 52. * self.k).ceil(), (38. * self.k).round())
    }
    fn paint(&self, c: &mut Canvas, r: Rect, k: f32) {
        stone(c, &self.look, &r, 12. * k, k);
        let t = &self.look.tokens;
        match self.swatch {
            Some(col) => {
                let d = Rect::new(r.x + 14. * k, r.mid().1 - 8. * k, 16. * k, 16. * k);
                c.fill(&d, 99., col);
                c.ring(&d, 99., k, t.edge);
            }
            None => c.sign(signs::CHECK, r.x + 12. * k, r.mid().1 - 9. * k, 18. * k, 1.9 * k, t.ink1, t.accent_ink),
        }
        let m = self.letters.borrow_mut().get(&self.say, 13. * k, 600);
        c.mask(&m, r.x + 38. * k, r.mid().1 - m.h as f32 / 2., t.ink1);
    }
    fn stays(&self) -> Option<Duration> {
        Some(Duration::from_millis(1300))
    }
}

/* ---------- the card ---------- */

pub struct Card {
    look: Look,
    letters: RefCell<Letters>,
    thumb: Pic,
    was: (i32, i32),
    /// The picture is not kept as a file, so there is none to show in the folder.
    kept: bool,
    /// It is a film, and this is what is said about it.
    film: Option<String>,
    hover: Option<(f32, f32)>,
    k: f32,
}
impl Card {
    pub fn new(pic: &Pic, kept: bool, look: Look, k: f32) -> Card {
        let (w, h) = (pic.w as f32, pic.h as f32);
        let s = (248. * k / w).min(160. * k / h).min(1.);
        Card { look, letters: RefCell::new(Letters::new()), thumb: pic.scaled((w * s).round() as i32, (h * s).round() as i32), was: (pic.w, pic.h), kept, film: None, hover: None, k }
    }
    pub fn film(pic: &Pic, say: String, look: Look, k: f32) -> Card {
        Card { film: Some(say), ..Card::new(pic, true, look, k) }
    }
    fn cells(&self) -> Vec<(Act, &'static [Mark], Rect)> {
        let (w, h) = self.size();
        let all: &[(Act, &'static [Mark])] = if self.film.is_some() {
            &[(Act::Play, signs::PLAY), (Act::Copy, signs::SHOTS), (Act::Gif, &[]), (Act::All, signs::FOLDER), (Act::Trash, signs::TRASH)]
        } else {
            &[(Act::Edit, signs::PEN), (Act::Words, signs::TEXT), (Act::Pin, signs::PIN), (Act::All, signs::SHOTS), (Act::Trash, signs::TRASH)]
        };
        let n = all.len() as f32;
        let side = 36. * self.k;
        let gap = (w - 16. * self.k - n * side) / (n - 1.);
        all.iter().enumerate().map(|(i, (a, s))| (a.clone(), *s, Rect::new(8. * self.k + i as f32 * (side + gap), h - side - 5. * self.k, side, side))).collect()
    }
    fn thumb_at(&self) -> Rect {
        let (w, _) = self.size();
        Rect::new(((w - self.thumb.w as f32) / 2.).round(), (10. * self.k).round(), self.thumb.w as f32, self.thumb.h as f32)
    }
}
impl Face for Card {
    fn size(&self) -> (f32, f32) {
        let k = self.k;
        (((self.thumb.w as f32).max(196. * k) + 20. * k).round(), (self.thumb.h as f32 + 10. * k + 46. * k).round())
    }
    fn paint(&self, c: &mut Canvas, r: Rect, k: f32) {
        stone(c, &self.look, &r, 16. * k, k);
        let t = &self.look.tokens;
        let p = self.thumb_at().moved(r.x, r.y);
        // the picture lies in a hollow of the stone
        c.fill(&p.grow(2. * k), 9. * k, t.sunk);
        c.picture(&self.thumb, &p, 7. * k, 1.);
        c.relief(&p, 7. * k, &self.look.relief.sink1, k);
        c.ring(&p, 7. * k, k, t.line);
        if self.film.is_some() {
            let (x, y) = p.mid();
            let r = Rect::new(x - 19. * k, y - 19. * k, 38. * k, 38. * k);
            c.fill(&r, 99., Color::BLACK.with_alpha(0.55));
            c.sign(signs::PLAY, x - 9. * k, y - 10. * k, 20. * k, 2. * k, Color::WHITE, Color::WHITE);
        }
        let Some(at) = self.hover else {
            let y = r.bottom() - 23. * k;
            c.sign(signs::CHECK, r.x + 12. * k, y - 9. * k, 18. * k, 1.9 * k, t.ink1, t.accent_ink);
            let mut l = self.letters.borrow_mut();
            let a = l.get(&self.film.as_ref().map_or_else(t_copied, |_| t_recorded()), 13. * k, 600);
            c.mask(&a, r.x + 36. * k, y - a.h as f32 / 2., t.ink1);
            let b = l.get(&self.film.clone().unwrap_or_else(|| format!("{} × {}", self.was.0, self.was.1)), 12. * k, 400);
            c.mask(&b, r.right() - 14. * k - b.w as f32, y - b.h as f32 / 2., t.ink2);
            return;
        };
        for (a, s, cell) in self.cells() {
            let on = cell.holds(at.0, at.1);
            let cell = cell.moved(r.x, r.y);
            if on {
                c.fill(&cell, 10. * k, t.raise.with_alpha(1.));
                c.relief(&cell, 10. * k, &self.look.relief.raise1, k);
            }
            if a == Act::Gif {
                let m = self.letters.borrow_mut().get("GIF", 11.5 * k, 700);
                let (x, y) = cell.mid();
                c.mask(&m, x - m.w as f32 / 2., y - m.h as f32 / 2., if on { t.ink1 } else { t.ink2 });
                continue;
            }
            let dull = a == Act::All && !self.kept;
            c.sign(s, cell.x + 9. * k, cell.y + 9. * k, 18. * k, 1.7 * k, thin(if on { t.ink1 } else { t.ink2 }, if dull { 0.5 } else { 1. }), t.accent_ink);
        }
    }
    fn over(&mut self, p: Option<(f32, f32)>) -> bool {
        let on = |p: Option<(f32, f32)>| p.map(|(x, y)| self.cells().iter().position(|c| c.2.holds(x, y)));
        let new = on(p) != on(self.hover);
        self.hover = p;
        new
    }
    fn press(&self, p: (f32, f32)) -> Act {
        match self.cells().into_iter().find(|c| c.2.holds(p.0, p.1)) {
            Some((a, ..)) => a,
            None if self.thumb_at().holds(p.0, p.1) => if self.film.is_some() { Act::Play } else { Act::Edit },
            None => Act::Nothing,
        }
    }
    fn pull(&self, _: (f32, f32)) -> Act {
        Act::Drag
    }
    fn stays(&self) -> Option<Duration> {
        Some(Duration::from_secs(6))
    }
}
fn t_recorded() -> String {
    t("Kaydedildi", "Recorded")
}
fn t_copied() -> String {
    t("Kopyalandı", "Copied")
}

/* ---------- while a film is made ---------- */

/// The strip that stands by while the screen is filmed: how long it is, what is heard, and the way
/// to stop. It is not in the film itself.
pub struct Strip {
    look: Look,
    letters: RefCell<Letters>,
    talk: Arc<Talk>,
    hover: Option<(f32, f32)>,
    /// What it shows now, to know when that changes.
    shows: (u64, bool, bool, bool, u32),
    loud: f32,
    k: f32,
}
impl Strip {
    pub fn new(talk: Arc<Talk>, look: Look, k: f32) -> Strip {
        Strip { look, letters: RefCell::new(Letters::new()), talk, hover: None, shows: (u64::MAX, false, false, false, 0), loud: 0., k }
    }
    fn cells(&self) -> [(Act, Rect); 5] {
        let (w, _) = self.size();
        let (k, s) = (self.k, 36. * self.k);
        let at = |i: f32| Rect::new(w - 6. * k - s * i - 4. * k * (i - 1.), 6. * k, s, s);
        [(Act::Sound, at(5.)), (Act::Mic, at(4.)), (Act::Pause, at(3.)), (Act::Stop, at(2.)), (Act::Trash, at(1.))]
    }
}
/// 0:07, 12:34, 1:02:03.
pub fn clock(s: u64) -> String {
    if s < 3600 { format!("{}:{:02}", s / 60, s % 60) } else { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) }
}
impl Face for Strip {
    fn size(&self) -> (f32, f32) {
        // it does not change its width from second to second
        let long = self.talk.long().as_secs() >= 3600;
        ((((if long { 100. } else { 82. }) + 5. * 36. + 4. * 4. + 6.) * self.k).round(), (48. * self.k).round())
    }
    fn paint(&self, c: &mut Canvas, r: Rect, k: f32) {
        stone(c, &self.look, &r, 16. * k, k);
        let t = &self.look.tokens;
        let still = self.talk.pause.load(Relaxed);
        // a red moon that grows with what is heard
        let (x, y) = (r.x + 23. * k, r.mid().1);
        let red = if still { t.ink3 } else { t.accent };
        let halo = (6. + 7. * self.loud) * k;
        c.fill(&Rect::new(x - halo, y - halo, halo * 2., halo * 2.), 99., red.with_alpha(0.28));
        c.fill(&Rect::new(x - 5.5 * k, y - 5.5 * k, 11. * k, 11. * k), 99., red);
        let m = self.letters.borrow_mut().get(&clock(self.talk.long().as_secs()), 14. * k, 600);
        c.mask(&m, r.x + 38. * k, y - m.h as f32 / 2., if still { t.ink2 } else { t.ink1 });
        for (a, cell) in self.cells() {
            let on = self.hover.is_some_and(|(x, y)| cell.holds(x, y));
            let cell = cell.moved(r.x, r.y);
            if a == Act::Stop {
                c.fill(&cell, 11. * k, t.accent);
                c.relief(&cell, 11. * k, &self.look.relief.raise1, k);
                if on {
                    c.fill(&cell, 11. * k, Color::WHITE.with_alpha(0.14));
                }
                let (x, y) = cell.mid();
                c.fill(&Rect::new(x - 5.5 * k, y - 5.5 * k, 11. * k, 11. * k), 2.5 * k, t.on_accent);
                continue;
            }
            if on {
                c.fill(&cell, 10. * k, t.raise.with_alpha(1.));
                c.relief(&cell, 10. * k, &self.look.relief.raise1, k);
            }
            let (sign, lit) = match a {
                Act::Sound => if self.talk.sound.load(Relaxed) { (signs::SOUND, true) } else { (signs::HUSH, false) },
                Act::Mic => if self.talk.mic.load(Relaxed) { (signs::MIC, true) } else { (signs::NO_MIC, false) },
                Act::Pause => (if still { signs::PLAY } else { signs::PAUSE }, true),
                _ => (signs::TRASH, true),
            };
            c.sign(sign, cell.x + 9. * k, cell.y + 9. * k, 18. * k, 1.7 * k, if on { t.ink1 } else if lit { t.ink2 } else { t.ink3 }, t.accent_ink);
        }
    }
    fn over(&mut self, p: Option<(f32, f32)>) -> bool {
        let on = |p: Option<(f32, f32)>| p.map(|(x, y)| self.cells().iter().position(|c| c.1.holds(x, y)));
        let new = on(p) != on(self.hover);
        self.hover = p;
        new
    }
    fn press(&self, p: (f32, f32)) -> Act {
        self.cells().into_iter().find(|c| c.1.holds(p.0, p.1)).map_or(Act::Nothing, |c| c.0)
    }
    fn pull(&self, _: (f32, f32)) -> Act {
        Act::Carry
    }
    fn beat(&self) -> Option<u32> {
        Some(66)
    }
    fn tick(&mut self) -> Act {
        if self.talk.done.load(Relaxed) {
            return Act::Close;
        }
        // up at once, down slowly, as a needle would
        let to = self.talk.loud();
        self.loud = if to > self.loud { to } else { self.loud + (to - self.loud) * 0.25 };
        let t = &self.talk;
        let now = (t.long().as_secs(), t.pause.load(Relaxed), t.mic.load(Relaxed), t.sound.load(Relaxed), (self.loud * 24.) as u32);
        let new = now != self.shows;
        self.shows = now;
        if new { Act::Paint } else { Act::Nothing }
    }
    fn unseen(&self) -> bool {
        true
    }
    fn stays(&self) -> Option<Duration> {
        None
    }
}

/// The edge of what is being filmed.
pub struct Edge {
    pub size: (f32, f32),
    pub talk: Arc<Talk>,
    pub color: Color,
}
impl Face for Edge {
    fn size(&self) -> (f32, f32) {
        self.size
    }
    fn paint(&self, c: &mut Canvas, r: Rect, k: f32) {
        c.ring(&r, 0., 2. * k, self.color.with_alpha(0.9));
    }
    fn beat(&self) -> Option<u32> {
        Some(120)
    }
    fn tick(&mut self) -> Act {
        if self.talk.done.load(Relaxed) { Act::Close } else { Act::Nothing }
    }
    fn unseen(&self) -> bool {
        true
    }
    fn ghost(&self) -> bool {
        true
    }
    fn stays(&self) -> Option<Duration> {
        None
    }
}

/* ---------- a pinned picture ---------- */

pub struct Pin {
    look: Look,
    full: Arc<Pic>,
    shown: Pic,
    size: f32,
    hover: Option<(f32, f32)>,
    k: f32,
}
impl Pin {
    pub fn new(full: Arc<Pic>, look: Look, k: f32, room: (f32, f32)) -> Pin {
        let size = (room.0 * 0.8 / full.w as f32).min(room.1 * 0.8 / full.h as f32).min(1.);
        let mut p = Pin { look, shown: Pic::new(1, 1), full, size, hover: None, k };
        p.fit();
        p
    }
    fn fit(&mut self) {
        self.shown = self.full.scaled((self.full.w as f32 * self.size).round() as i32, (self.full.h as f32 * self.size).round() as i32);
    }
    fn cells(&self) -> [(Act, &'static [Mark], Rect); 2] {
        let (w, _) = self.size();
        let s = 28. * self.k;
        let at = |i: f32| Rect::new(w - (s + 6. * self.k) * i, 6. * self.k, s, s);
        [(Act::Close, signs::CLOSE, at(1.)), (Act::Copy, signs::SHOTS, at(2.))]
    }
}
impl Face for Pin {
    fn size(&self) -> (f32, f32) {
        (self.shown.w as f32, self.shown.h as f32)
    }
    fn paint(&self, c: &mut Canvas, r: Rect, k: f32) {
        let rad = 8. * k;
        c.relief(&r, rad, &cast(&self.look), k);
        c.picture(&self.shown, &r, rad, 1.);
        c.ring(&r, rad, k, Color::WHITE.with_alpha(0.22));
        let (w, h) = self.size();
        let Some(at) = self.hover.filter(|_| w > 90. * k && h > 50. * k) else { return };
        let t = &self.look.tokens;
        for (_, s, cell) in self.cells() {
            let on = cell.holds(at.0, at.1);
            let cell = cell.moved(r.x, r.y);
            stone(c, &self.look, &cell, 9. * k, k * 0.5);
            c.sign(s, cell.x + 6. * k, cell.y + 6. * k, 16. * k, 1.7 * k, if on { t.ink1 } else { t.ink2 }, t.accent_ink);
        }
    }
    fn over(&mut self, p: Option<(f32, f32)>) -> bool {
        let on = |p: Option<(f32, f32)>| p.map(|(x, y)| self.cells().iter().position(|c| c.2.holds(x, y)));
        let new = on(p) != on(self.hover);
        self.hover = p;
        new
    }
    fn press(&self, p: (f32, f32)) -> Act {
        self.cells().into_iter().find(|c| c.2.holds(p.0, p.1)).map_or(Act::Nothing, |c| c.0)
    }
    fn pull(&self, _: (f32, f32)) -> Act {
        Act::Carry
    }
    fn wheel(&self, up: bool) -> Act {
        Act::Grow(if up { 1.12 } else { 1. / 1.12 })
    }
    fn act(&mut self, a: &Act) {
        if let Act::Grow(f) = a {
            let most = (6000. / self.full.w.max(self.full.h) as f32).min(6.);
            self.size = (self.size * f).clamp((48. / self.full.w.min(self.full.h) as f32).min(1.), most.max(1.));
            self.fit();
        }
    }
    fn stays(&self) -> Option<Duration> {
        None
    }
}

/* ---------- their window ---------- */

struct Live {
    face: Box<dyn Face>,
    k: f32,
    /// Where the stone's corner is on the desktop.
    at: (i32, i32),
    down: Option<(f32, f32)>,
    last: Option<Instant>,
    acts: Vec<Act>,
    dirty: bool,
    inside: bool,
}
thread_local! {
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
    static NOW: Flag<bool> = const { Flag::new(false) };
}

/// Where a little window comes up: in the lower right corner of the screen around a point, or under it.
pub enum Place {
    Corner((i32, i32)),
    Near((i32, i32)),
    At((i32, i32)),
}

/// The screen around a point: what is free of the taskbar, and its scale.
pub fn around(p: (i32, i32)) -> (Rect, f32) {
    let all = monitors();
    let m = all.iter().find(|(r, ..)| p.0 >= r.left && p.0 < r.right && p.1 >= r.top && p.1 < r.bottom).or(all.first());
    m.map_or((Rect::new(0., 0., 1280., 720.), 1.), |(_, w, k)| (Rect::new(w.left as f32, w.top as f32, (w.right - w.left) as f32, (w.bottom - w.top) as f32), *k))
}

/// Shows `face` and stays until it is closed or its time is up. `on` does what was asked of it, with
/// the window for a drag; what it returns is whether the window goes.
pub fn live(face: Box<dyn Face>, place: Place, k: f32, still: bool, mut on: impl FnMut(&Act, HWND) -> bool) {
    unsafe {
        let ole = OleInitialize(None).is_ok();
        let _ = show(face, place, k, still, &mut on);
        LIVE.set(None);
        if ole {
            OleUninitialize();
        }
    }
}

unsafe fn show(face: Box<dyn Face>, place: Place, k: f32, still: bool, on: &mut dyn FnMut(&Act, HWND) -> bool) -> Option<()> {
    let inst = GetModuleHandleW(None).ok()?;
    let class = w!("FoolMoonCard");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() });
    let hwnd = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED, class, w!("FoolMoon"), WS_POPUP, 0, 0, 1, 1, None, None, Some(inst.into()), None).ok()?;
    if face.ghost() {
        SetWindowLongW(hwnd, GWL_EXSTYLE, GetWindowLongW(hwnd, GWL_EXSTYLE) | WS_EX_TRANSPARENT.0 as i32);
    }
    if face.unseen() {
        let _ = SetWindowDisplayAffinity(hwnd, WDA_EXCLUDEFROMCAPTURE);
    }
    let beat = face.beat();
    let (w, h) = face.size();
    let at = match place {
        Place::Corner(p) => {
            let (r, _) = around(p);
            (r.right() - w - 18. * k, r.bottom() - h - 18. * k)
        }
        Place::Near(p) => {
            let (r, _) = around(p);
            let b = Rect::new(p.0 as f32 - w / 2., p.1 as f32 + 22. * k, w, h).within(&r.grow(-10. * k));
            (b.x, b.y)
        }
        Place::At(p) => (p.0 as f32, p.1 as f32),
    };
    let stays = face.stays();
    LIVE.set(Some(Live { face, k, at: (at.0 as i32, at.1 as i32), down: None, last: None, acts: Vec::new(), dirty: true, inside: false }));
    let mut back: Option<Back> = None;
    let (mut a, mut to) = (if still { 1f32 } else { 0. }, 1f32);
    let (mut last, mut left) = (Instant::now(), stays.unwrap_or_default());
    let mut shown = false;
    loop {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        let dt = last.elapsed();
        last = Instant::now();
        if beat.is_some() {
            LIVE.with_borrow_mut(|l| {
                let Some(l) = l.as_mut() else { return };
                match l.face.tick() {
                    Act::Nothing => {}
                    Act::Paint => l.dirty = true,
                    a => l.acts.push(a),
                }
            });
        }
        let (acts, dirty, inside) = LIVE.with_borrow_mut(|l| l.as_mut().map(|l| (std::mem::take(&mut l.acts), std::mem::take(&mut l.dirty), l.inside)).unwrap_or_default());
        for act in acts {
            if act == Act::Close || on(&act, hwnd) {
                to = 0.;
            }
        }
        // the time only runs while nobody is on it
        if stays.is_some() && !inside && to > 0. {
            left = left.saturating_sub(dt);
            if left.is_zero() {
                to = 0.;
            }
        }
        let moving = a != to;
        if moving {
            let n = a + (to - a) * (1. - (-dt.as_secs_f32().min(0.05) / if to > 0. { 0.06 } else { 0.045 }).exp());
            a = if still || (n - to).abs() < 0.01 { to } else { n };
        }
        if dirty {
            LIVE.with_borrow(|l| {
                let Some(l) = l.as_ref() else { return };
                let (w, h) = l.face.size();
                let pad = (AROUND * l.k).round();
                let (bw, bh) = ((w + 2. * pad) as i32, (h + 2. * pad) as i32);
                if back.as_ref().is_none_or(|b| (b.w, b.h) != (bw, bh)) {
                    back = Back::new(bw, bh);
                }
                if let Some(b) = back.as_mut() {
                    let mut c = b.canvas();
                    c.clear();
                    l.face.paint(&mut c, Rect::new(pad, pad, w, h), l.k);
                }
            });
        }
        if dirty || moving || !shown {
            let at = LIVE.with_borrow(|l| l.as_ref().map(|l| l.at)).unwrap_or_default();
            let pad = (AROUND * k).round() as i32;
            let rise = ((1. - a) * 22. * k) as i32;
            if let Some(b) = back.as_ref() {
                let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: (a * 255.) as u8, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
                let pos = POINT { x: at.0 - pad, y: at.1 - pad + rise };
                let _ = UpdateLayeredWindow(hwnd, None, Some(&pos), Some(&SIZE { cx: b.w, cy: b.h }), Some(b.dc), Some(&POINT::default()), COLORREF(0), Some(&blend), ULW_ALPHA);
            }
            if !shown {
                let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                shown = true;
            }
        }
        if a == 0. && to == 0. {
            break;
        }
        if a != to {
            let _ = DwmFlush();
        } else {
            MsgWaitForMultipleObjectsEx(None, beat.unwrap_or(if stays.is_some() { 100 } else { u32::MAX }), QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
    let _ = DestroyWindow(hwnd);
    Some(())
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let with = |f: &mut dyn FnMut(&mut Live)| {
        LIVE.with(|l| {
            if let Ok(mut l) = l.try_borrow_mut() {
                if let Some(l) = l.as_mut() {
                    f(l);
                }
            }
        })
    };
    let raw = ((lp.0 & 0xFFFF) as i16 as f32, (lp.0 >> 16 & 0xFFFF) as i16 as f32);
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        // the room for the shadow belongs to whatever is under it
        WM_NCHITTEST => {
            let mut hit = HTTRANSPARENT;
            with(&mut |l| {
                let (w, h) = l.face.size();
                if Rect::new(l.at.0 as f32, l.at.1 as f32, w, h).holds(raw.0, raw.1) {
                    hit = HTCLIENT as i32;
                }
            });
            return LRESULT(hit as isize);
        }
        WM_MOUSEMOVE => {
            let mut carry = false;
            with(&mut |l| {
                let pad = (AROUND * l.k).round();
                let p = (raw.0 - pad, raw.1 - pad);
                if !l.inside {
                    l.inside = true;
                    let mut e = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: h, dwHoverTime: 0 };
                    let _ = TrackMouseEvent(&mut e);
                }
                l.dirty |= l.face.over(Some(p));
                if let Some(d) = l.down {
                    if (d.0 - p.0).hypot(d.1 - p.1) > 5. * l.k {
                        l.down = None;
                        match l.face.pull(d) {
                            Act::Carry => carry = true,
                            a => l.acts.push(a),
                        }
                    }
                }
            });
            if carry {
                // Windows moves it, so it snaps to the pointer at the screen's own pace
                let _ = ReleaseCapture();
                SendMessageW(h, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0)));
            }
        }
        WM_MOVE => with(&mut |l| {
            let pad = (AROUND * l.k).round() as i32;
            l.at = (raw.0 as i32 + pad, raw.1 as i32 + pad);
        }),
        WM_MOUSELEAVE => with(&mut |l| {
            l.inside = false;
            l.dirty |= l.face.over(None);
        }),
        WM_LBUTTONDOWN => {
            SetCapture(h);
            with(&mut |l| {
                let pad = (AROUND * l.k).round();
                let p = (raw.0 - pad, raw.1 - pad);
                l.down = Some(p);
                // twice puts a pinned picture away
                let twice = l.last.is_some_and(|t| t.elapsed() < Duration::from_millis(double_time() as u64));
                l.last = Some(Instant::now());
                if twice && l.face.stays().is_none() && l.face.press(p) == Act::Nothing {
                    l.acts.push(Act::Close);
                }
            });
        }
        WM_LBUTTONUP => {
            let _ = ReleaseCapture();
            with(&mut |l| {
                if let Some(p) = l.down.take() {
                    let a = l.face.press(p);
                    if a != Act::Nothing {
                        l.acts.push(a);
                    }
                }
            });
        }
        WM_RBUTTONUP | WM_MBUTTONUP => with(&mut |l| l.acts.push(Act::Close)),
        WM_MOUSEWHEEL => with(&mut |l| {
            let a = l.face.wheel((wp.0 >> 16 & 0xFFFF) as i16 > 0);
            if let Act::Grow(_) = a {
                // it grows around the pointer, which stays on the same spot of the picture
                let (w, h) = l.face.size();
                let (fx, fy) = ((raw.0 - l.at.0 as f32) / w, (raw.1 - l.at.1 as f32) / h);
                l.face.act(&a);
                let (nw, nh) = l.face.size();
                l.at.0 -= ((nw - w) * fx).round() as i32;
                l.at.1 -= ((nh - h) * fy).round() as i32;
                l.dirty = true;
            }
        }),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

/// What the card's buttons do, on the thread of its window.
pub fn card(app: AppHandle, pic: Arc<Pic>, kept: bool, file: Arc<OnceLock<PathBuf>>, at: (i32, i32)) {
    let theme = foolmoon_core::Theme::load().unwrap_or_default();
    let look = theme.choice.resolve();
    let (_, k) = around(at);
    let face = Card::new(&pic, kept, look, k);
    live(Box::new(face), Place::Corner(at), k, theme.motion != "full", move |a, hwnd| {
        // the file is written while the card comes up; by the time of a click it is there
        let path = || {
            let t0 = Instant::now();
            while file.get().is_none() && t0.elapsed() < Duration::from_secs(5) {
                std::thread::sleep(Duration::from_millis(10));
            }
            file.get().cloned()
        };
        match a {
            Act::Drag => {
                if let Some(p) = path() {
                    let _ = crate::shelf::drag(Some(hwnd), &[p.to_string_lossy().into_owned()]);
                }
                false
            }
            Act::Edit => {
                if let Some(p) = path() {
                    if let Err(e) = super::draw_on(&app, &p) {
                        crate::logs::write("capture", &format!("draw: {e}"));
                    }
                }
                true
            }
            // a picture that is not kept is not in the list either
            Act::All => {
                super::show(&app, &path().filter(|_| kept).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default());
                true
            }
            Act::Words => {
                let (pic, at) = (pic.clone(), at);
                std::thread::spawn(move || super::words_of(&pic, at));
                true
            }
            Act::Pin => {
                super::pin(pic.clone(), Some(at));
                true
            }
            Act::Trash => {
                path().is_none_or(|p| super::shots::forget(&app, &p).is_ok())
            }
            _ => false,
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> Look {
        foolmoon_core::Choice::default().resolve()
    }

    #[test]
    fn the_card_is_as_large_as_its_picture_needs_and_its_buttons_stay_on_it() {
        for (w, h) in [(2560, 1440), (300, 1400), (40, 12), (3, 3)] {
            let c = Card::new(&Pic::new(w, h), true, look(), 1.25);
            let (cw, ch) = c.size();
            assert!(cw <= 280. * 1.25 && ch <= 230. * 1.25, "{w}x{h}: {cw}x{ch}");
            let all = Rect::new(0., 0., cw, ch);
            let cells = c.cells();
            for (i, (_, _, r)) in cells.iter().enumerate() {
                assert!(all.cut(r) == *r);
                assert!(cells.iter().skip(i + 1).all(|o| o.2.cut(r).is_empty()));
                assert!(r.cut(&c.thumb_at()).is_empty());
            }
            assert_eq!(c.press(cells[2].2.mid()), Act::Pin);
        }
    }

    /// Like capture_looks in scene.rs, for what stays afterwards.
    #[test]
    #[ignore]
    fn card_looks() {
        let (Ok(desk), Ok(out)) = (std::env::var("FOOLMOON_DESK"), std::env::var("FOOLMOON_OUT")) else { return };
        let pic = super::super::shots::load(std::path::Path::new(&desk)).unwrap();
        let mut o = Pic { w: 1200, h: 620, px: pic.crop(&Rect::new(500., 380., 1200., 620.)).unwrap().px };
        for (row, m) in [foolmoon_core::Material::Moonstone, foolmoon_core::Material::Ceramic].into_iter().enumerate() {
            let l = foolmoon_core::Choice { material: m, ..Default::default() }.resolve();
            let part = Arc::new(pic.crop(&Rect::new(120., 80., 1100., 760.)).unwrap());
            let mut hot = Card::new(&part, true, l.clone(), 1.);
            let cell = hot.cells()[2].2.mid();
            hot.over(Some(cell));
            let mut pin = Pin::new(Arc::new(pic.crop(&Rect::new(160., 310., 300., 200.)).unwrap()), l.clone(), 1., (1920., 1040.));
            pin.over(Some((10., 10.)));
            let faces: Vec<Box<dyn Face>> = vec![Box::new(Card::new(&part, true, l.clone(), 1.)), Box::new(hot), Box::new(pin), Box::new(Word::new("#9CC3FF", Some(Color::parse("#9CC3FF").unwrap()), l.clone(), 1.)), Box::new(Word::new("Yazı kopyalandı", None, l, 1.))];
            let mut x = 40.;
            for (i, f) in faces.iter().enumerate() {
                let (w, h) = f.size();
                let y = 50. + row as f32 * 280. + if i == 4 { 70. } else { 0. };
                f.paint(&mut o.canvas(), Rect::new(if i == 4 { x - 160. } else { x }, y, w, h), 1.);
                x += if i == 3 { 160. } else { w + 40. };
            }
        }
        for (row, m) in [foolmoon_core::Material::Moonstone, foolmoon_core::Material::Ceramic].into_iter().enumerate() {
            let l = foolmoon_core::Choice { material: m, ..Default::default() }.resolve();
            let talk = Arc::new(Talk::default());
            talk.sound.store(true, Relaxed);
            let mut a = Strip::new(talk.clone(), l.clone(), 1.);
            a.loud = 0.7;
            let y = 268. + row as f32 * 268.;
            a.paint(&mut o.canvas(), Rect::new(760., y - 160., a.size().0, a.size().1), 1.);
            talk.pause.store(true, Relaxed);
            let mut b = Strip::new(talk, l.clone(), 1.);
            b.talk.mic.store(true, Relaxed);
            b.talk.sound.store(false, Relaxed);
            b.over(Some(b.cells()[2].1.mid()));
            b.paint(&mut o.canvas(), Rect::new(760., y - 90., b.size().0, b.size().1), 1.);
            let part = pic.crop(&Rect::new(120., 80., 1100., 760.)).unwrap();
            let mut f = Card::film(&part, "0:12  ·  3,4 MB".into(), l, 1.);
            if row == 1 {
                f.over(Some(f.cells()[2].2.mid()));
            }
            f.paint(&mut o.canvas(), Rect::new(470., y - 218., f.size().0, f.size().1), 1.);
        }
        std::fs::write(format!("{out}/cards.png"), super::super::shots::encode(&o).unwrap()).unwrap();
    }

    #[test]
    fn the_strip_says_what_is_going_on_and_goes_with_the_film() {
        let talk = Arc::new(Talk::default());
        let mut s = Strip::new(talk.clone(), look(), 1.5);
        let (w, h) = s.size();
        let cells = s.cells();
        for (i, (a, r)) in cells.iter().enumerate() {
            assert!(Rect::new(0., 0., w, h).cut(r) == *r && cells.iter().skip(i + 1).all(|o| o.1.cut(r).is_empty()));
            assert_eq!(s.press(r.mid()), *a);
        }
        // room for the time beside them, however long it gets
        assert!(cells[0].1.x > (38. + s.letters.borrow_mut().get("59:59", 14. * 1.5, 600).w as f32 / 1.5) * 1.5);
        assert_eq!((s.tick(), s.tick()), (Act::Paint, Act::Nothing));
        talk.mic.store(true, Relaxed);
        assert_eq!(s.tick(), Act::Paint);
        assert!(s.unseen() && s.stays().is_none());
        talk.done.store(true, Relaxed);
        assert_eq!(s.tick(), Act::Close);
        assert_eq!([clock(7), clock(754), clock(3723)], ["0:07", "12:34", "1:02:03"]);
    }

    #[test]
    fn a_pin_grows_around_the_pointer_and_keeps_to_sane_sizes() {
        let mut p = Pin::new(Arc::new(Pic::new(400, 200)), look(), 1., (1920., 1040.));
        assert_eq!(p.size(), (400., 200.));
        p.act(&Act::Grow(1.5));
        assert_eq!(p.size(), (600., 300.));
        (0..60).for_each(|_| p.act(&Act::Grow(0.5)));
        assert_eq!(p.size().1, 48.);
        (0..20).for_each(|_| p.act(&Act::Grow(1.5)));
        assert_eq!(p.size().0, 2400.);
        // larger than the screen: it comes in smaller
        let big = Pin::new(Arc::new(Pic::new(3840, 2160)), look(), 1., (1920., 1040.));
        assert!(big.size().0 <= 1536. && big.size().1 <= 832.);
    }
}

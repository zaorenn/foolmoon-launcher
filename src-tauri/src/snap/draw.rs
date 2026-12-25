//! Drawing over the live screen, for showing somebody something: a pen, a marker, arrows, boxes, circles and a light that
//! goes out by itself. What is under it goes on moving. It is on the picture a call or a film takes of the screen, so those
//! who watch see it too. The same keys, or Esc, put it away.
//!
//! `Board` is what is drawn and what the pointer and the keys do to it, without any window; the rest is the window.

use super::letters::Letters;
use super::marks::Cover;
use super::over::{monitors, Back};
use super::scene::{cast, thin};
use super::{signs, t};
use foolmoon_core::paint::{Canvas, Mark, Rect};
use foolmoon_core::{Color, Look};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::time::{Duration, Instant};
use windows::core::w;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::Graphics::Gdi::{AC_SRC_ALPHA, AC_SRC_OVER, BLENDFUNCTION};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, ReleaseCapture, SetCapture, VK_CONTROL, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;

type P = (f32, f32);

#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize, serde::Deserialize)]
pub enum Tool {
    Pen,
    Marker,
    Arrow,
    Box,
    Round,
    Light,
}
const TOOLS: [Tool; 6] = [Tool::Pen, Tool::Marker, Tool::Arrow, Tool::Box, Tool::Round, Tool::Light];
/// The colours, each with the letter that picks it.
const INKS: [(u32, u8); 6] = [(0xF04A_4FFF, b'R'), (0xFFC8_36FF, b'Y'), (0x35C7_6CFF, b'G'), (0x3D9B_FFFF, b'B'), (0xFFFF_FFFF, b'W'), (0x1615_19FF, b'K')];
/// Held still this long, a line drawn by hand becomes the shape it was meant to be.
const STILL: Duration = Duration::from_millis(520);
/// How long light stays, and how long it takes to go.
const LIT: f32 = 0.9;
const GOES: f32 = 0.6;
const CELL: f32 = 38.;
const PAD: f32 = 5.;
const GAP: f32 = 12.;

/// As it was left last time.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
struct Kept {
    tool: Tool,
    ink: usize,
    size: f32,
}
impl Default for Kept {
    fn default() -> Kept {
        Kept { tool: Tool::Pen, ink: 0, size: 4. }
    }
}

struct Stroke {
    tool: Tool,
    color: Color,
    half: f32,
    /// What it takes of each pixel, and for light its bright middle.
    cover: Cover,
    core: Cover,
}
impl Stroke {
    fn bounds(&self) -> Rect {
        self.cover.bounds()
    }
    fn reach(tool: Tool, half: f32) -> f32 {
        if tool == Tool::Light { half * 4. + 4. } else { 0. }
    }
    fn of(tool: Tool, color: Color, half: f32, lines: &[[P; 2]]) -> Stroke {
        let mut s = Stroke { tool, color, half, cover: Cover::default(), core: Cover::default() };
        let all = lines.iter().map(|l| Rect::span(l[0], l[1])).reduce(|a, b| span(&a, &b)).unwrap_or_default();
        s.cover.room(&all.grow(half + 2.));
        lines.iter().for_each(|l| s.line(l[0], l[1]));
        s
    }
    fn line(&mut self, a: P, b: P) {
        // in short pieces: a long slanted one would look at every pixel of the box around it
        let n = ((b.0 - a.0).hypot(b.1 - a.1) / 56.).ceil().max(1.) as i32;
        let at = |i: i32| (a.0 + (b.0 - a.0) * i as f32 / n as f32, a.1 + (b.1 - a.1) * i as f32 / n as f32);
        for i in 0..n {
            self.cover.add(at(i), at(i + 1), self.half, Stroke::reach(self.tool, self.half));
            if self.tool == Tool::Light {
                self.core.add(at(i), at(i + 1), self.half * 0.4, 0.);
            }
        }
    }
    fn hits(&self, p: P) -> bool {
        self.cover.near(p, 9)
    }
    fn paint(&self, c: &mut Canvas, a: f32) {
        let a = if self.tool == Tool::Marker { 0.42 * a } else { a };
        self.cover.paint(c, thin(self.color, a));
        if self.tool == Tool::Light {
            self.core.paint(c, Color::WHITE.with_alpha(0.85 * a as f64));
        }
    }
}
/// Around both; an empty one (a straight line) counts too.
fn span(a: &Rect, b: &Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect::new(x, y, a.right().max(b.right()) - x, a.bottom().max(b.bottom()) - y)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Shape {
    Line,
    Box(Rect),
    Round(Rect),
}
/// The lines a shape is made of.
fn lines(s: &Shape, a: P, b: P) -> Vec<[P; 2]> {
    match s {
        Shape::Line => vec![[a, b]],
        Shape::Box(r) => {
            let p = [(r.x, r.y), (r.right(), r.y), (r.right(), r.bottom()), (r.x, r.bottom())];
            (0..4).map(|i| [p[i], p[(i + 1) % 4]]).collect()
        }
        Shape::Round(r) => {
            let (m, n) = (r.mid(), ((r.w + r.h) / 5.).clamp(24., 480.) as usize);
            let at = |i: usize| { let t = i as f32 / n as f32 * std::f32::consts::TAU; (m.0 + r.w / 2. * t.cos(), m.1 + r.h / 2. * t.sin()) };
            (0..n).map(|i| [at(i), at(i + 1)]).collect()
        }
    }
}
fn arrow(a: P, b: P, half: f32) -> Vec<[P; 2]> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let long = dx.hypot(dy);
    if long < 1. {
        return vec![[a, b]];
    }
    let (ux, uy) = (dx / long, dy / long);
    let head = (half * 7. + 6.).min(long * 0.6);
    let wing = |s: f32| (b.0 - head * (ux * 0.82 - s * uy * 0.57), b.1 - head * (uy * 0.82 + s * ux * 0.57));
    vec![[a, b], [b, wing(1.)], [b, wing(-1.)]]
}
/// What a line drawn by hand was meant to be: straight, a circle or a box. None when it is a drawing.
fn meant(p: &[P]) -> Option<Shape> {
    let (a, b) = (*p.first()?, *p.last()?);
    let long: f32 = p.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
    if long < 40. {
        return None;
    }
    // at even steps along it: where the hand was slow there are more points than anywhere else
    let (step, mut even, mut left) = (long / 72., vec![a], long / 72.);
    for w in p.windows(2) {
        let d = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        let mut at = left;
        while at <= d {
            let t = at / d;
            even.push((w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t));
            at += step;
        }
        left = at - d;
    }
    let apart = (b.0 - a.0).hypot(b.1 - a.1);
    if apart > long * 0.8 {
        let off = even.iter().map(|q| ((b.0 - a.0) * (a.1 - q.1) - (a.0 - q.0) * (b.1 - a.1)).abs() / apart).fold(0., f32::max);
        return (off < apart * 0.09).then_some(Shape::Line);
    }
    if apart > long * 0.2 {
        return None;
    }
    let (x0, x1) = even.iter().fold((f32::MAX, f32::MIN), |m, q| (m.0.min(q.0), m.1.max(q.0)));
    let (y0, y1) = even.iter().fold((f32::MAX, f32::MIN), |m, q| (m.0.min(q.1), m.1.max(q.1)));
    let r = Rect::new(x0, y0, x1 - x0, y1 - y0);
    if r.w < 14. || r.h < 14. {
        return None;
    }
    let (m, n) = (r.mid(), even.len() as f32);
    let round = even.iter().map(|q| (((q.0 - m.0) / r.w * 2.).hypot((q.1 - m.1) / r.h * 2.) - 1.).abs()).sum::<f32>() / n;
    let square = even.iter().map(|q| ((q.0 - x0).min(x1 - q.0) / r.w * 2.).min((q.1 - y0).min(y1 - q.1) / r.h * 2.)).sum::<f32>() / n;
    if round.min(square) > 0.11 {
        return None;
    }
    // nearly as wide as high was meant to be the same
    let r = if (r.w / r.h - 1.).abs() < 0.12 { let s = (r.w + r.h) / 2.; Rect::new(m.0 - s / 2., m.1 - s / 2., s, s) } else { r };
    Some(if round < square { Shape::Round(r) } else { Shape::Box(r) })
}
/// Shift: a line goes along the nearest eighth of a turn, a box is as wide as it is high.
fn straight(tool: Tool, a: P, b: P) -> P {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if matches!(tool, Tool::Box | Tool::Round) {
        let s = dx.abs().max(dy.abs());
        return (a.0 + s.copysign(dx), a.1 + s.copysign(dy));
    }
    let e = std::f32::consts::FRAC_PI_4;
    let (long, turn) = (dx.hypot(dy), (dy.atan2(dx) / e).round() * e);
    (a.0 + long * turn.cos(), a.1 + long * turn.sin())
}

/// What is being drawn now.
struct Now {
    pts: Vec<P>,
    stroke: Stroke,
    /// The line was made into a shape: only a straight one still follows the pointer.
    fixed: Option<Shape>,
    held: Instant,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cell {
    Tool(usize),
    Ink(usize),
    Undo,
    Sweep,
    Picture,
    Through,
    Close,
}
/// What the window has to do.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Do {
    Close,
    Picture,
    Through,
}

pub struct Board {
    size: (f32, f32),
    k: f32,
    look: Look,
    quiet: bool,
    letters: RefCell<Letters>,
    kept: Kept,
    done: Vec<Rc<Stroke>>,
    /// What was there before each step, and what was taken back.
    past: Vec<Vec<Rc<Stroke>>>,
    ahead: Vec<Vec<Rc<Stroke>>>,
    lights: Vec<(Stroke, Instant)>,
    now: Option<Now>,
    ptr: P,
    bar: Rect,
    /// How much of the bar is there, and whether it is wanted at all.
    bar_a: f32,
    bar_on: bool,
    hover: Option<Cell>,
    /// The width is being changed: it is shown at the pointer until then.
    sized: Option<Instant>,
    /// Clicks go to what is under the drawing.
    through: bool,
    dirty: Option<Rect>,
    todo: Vec<Do>,
}
impl Board {
    fn new(size: (f32, f32), k: f32, look: Look, quiet: bool, kept: Kept) -> Board {
        let kept = Kept { ink: kept.ink.min(INKS.len() - 1), size: kept.size.clamp(1., 24.), ..kept };
        let mut b = Board { size, k, look, quiet, letters: RefCell::new(Letters::new()), kept, done: vec![], past: vec![], ahead: vec![], lights: vec![], now: None, ptr: (size.0 / 2., size.1 / 2.), bar: Rect::default(), bar_a: 0., bar_on: true, hover: None, sized: None, through: false, dirty: None, todo: vec![] };
        let (w, h) = (b.cells().last().map_or(0., |c| c.1.right()) + PAD * k, (CELL + PAD * 2.) * k);
        b.bar = Rect::new(((size.0 - w) / 2.).round(), (size.1 - 76. * k - h).round(), w.round(), h.round());
        b.mark(Rect::new(0., 0., size.0, size.1));
        b
    }
    fn mark(&mut self, r: Rect) {
        self.dirty = Some(match self.dirty {
            Some(d) => span(&d, &r),
            None => r,
        });
    }
    /// The part to be painted again, once.
    fn dirty(&mut self) -> Option<Rect> {
        let all = Rect::new(0., 0., self.size.0, self.size.1);
        self.dirty.take().map(|r| r.grow(2.).cut(&all)).filter(|r| !r.is_empty())
    }
    fn bar_room(&self) -> Rect {
        self.bar.grow(64. * self.k)
    }
    fn half(&self) -> f32 {
        self.kept.size * self.k / 2. * if self.kept.tool == Tool::Marker { 4.5 } else { 1. }
    }
    fn ink(&self) -> Color {
        Color(INKS[self.kept.ink].0)
    }
    fn cells(&self) -> Vec<(Cell, Rect)> {
        let k = self.k;
        let mut x = self.bar.x + PAD * k;
        let groups: [Vec<Cell>; 3] = [(0..TOOLS.len()).map(Cell::Tool).collect(), (0..INKS.len()).map(Cell::Ink).collect(), vec![Cell::Undo, Cell::Sweep, Cell::Picture, Cell::Through, Cell::Close]];
        let mut out = Vec::new();
        for g in groups {
            for c in g {
                let w = if matches!(c, Cell::Ink(_)) { 28. } else { CELL } * k;
                out.push((c, Rect::new(x, self.bar.y + PAD * k, w, CELL * k)));
                x += w;
            }
            x += GAP * k;
        }
        out
    }
    fn cell_at(&self, p: P) -> Option<Cell> {
        (self.bar_a > 0.5).then(|| self.cells().into_iter().find(|(_, r)| r.holds(p.0, p.1)).map(|c| c.0)).flatten()
    }
    fn says(c: Cell) -> (String, String) {
        let (name, key) = match c {
            Cell::Tool(i) => (
                [t("Kalem", "Pen"), t("Fosforlu", "Marker"), t("Ok", "Arrow"), t("Kutu", "Box"), t("Daire", "Circle"), t("Işık", "Light")][i].clone(),
                (i + 1).to_string(),
            ),
            Cell::Ink(i) => ([t("Kırmızı", "Red"), t("Sarı", "Yellow"), t("Yeşil", "Green"), t("Mavi", "Blue"), t("Beyaz", "White"), t("Siyah", "Black")][i].clone(), (INKS[i].1 as char).to_string()),
            Cell::Undo => (t("Geri al", "Undo"), "Ctrl+Z".into()),
            Cell::Sweep => (t("Hepsini sil", "Clear all"), "E".into()),
            Cell::Picture => (t("Çizimle birlikte görüntü al", "Screenshot with the drawing"), "Ctrl+C".into()),
            Cell::Through => (t("Çizim kalsın, alttakini kullan", "Keep it, use what is under it"), t("Boşluk", "Space")),
            Cell::Close => (t("Kapat", "Close"), "Esc".into()),
        };
        (name, key)
    }

    /* ---- what is done ---- */

    fn step(&mut self) {
        self.past.push(self.done.clone());
        if self.past.len() > 100 {
            self.past.remove(0);
        }
        self.ahead.clear();
    }
    fn swap(&mut self, back: bool) {
        let Some(to) = (if back { self.past.pop() } else { self.ahead.pop() }) else { return };
        let was = std::mem::replace(&mut self.done, to);
        for s in was.iter().filter(|s| !self.done.iter().any(|d| Rc::ptr_eq(d, s))).chain(self.done.iter().filter(|s| !was.iter().any(|d| Rc::ptr_eq(d, s)))).map(|s| s.bounds()).collect::<Vec<_>>() {
            self.mark(s);
        }
        if back { self.ahead.push(was) } else { self.past.push(was) }
    }
    fn sweep(&mut self) {
        if !self.done.is_empty() {
            self.step();
            for s in std::mem::take(&mut self.done) {
                self.mark(s.bounds());
            }
        }
    }
    fn act(&mut self, c: Cell) {
        match c {
            Cell::Tool(i) => self.kept.tool = TOOLS[i],
            Cell::Ink(i) => self.kept.ink = i,
            Cell::Undo => self.swap(true),
            Cell::Sweep => self.sweep(),
            Cell::Picture => self.todo.push(Do::Picture),
            Cell::Through => self.todo.push(Do::Through),
            Cell::Close => self.todo.push(Do::Close),
        }
        self.mark(self.bar_room());
    }
    fn key(&mut self, vk: u16, ctrl: bool, shift: bool) {
        match (vk, ctrl) {
            // first what is being drawn, then the drawing
            (0x1B, _) if self.now.is_some() => {
                if let Some(n) = self.now.take() {
                    self.mark(n.stroke.bounds());
                }
            }
            (0x1B, _) => self.act(Cell::Close),
            (0x5A, true) if shift => self.swap(false),
            (0x5A, true) | (0x08, false) => self.swap(true),
            (0x59, true) => self.swap(false),
            (0x43, true) => self.act(Cell::Picture),
            (0x45 | 0x2E, false) => self.sweep(),
            (0x20, false) => self.act(Cell::Through),
            (0x09, false) => {
                self.bar_on = !self.bar_on;
                self.hover = None;
            }
            (0x31..=0x36, false) => self.act(Cell::Tool(vk as usize - 0x31)),
            (0x61..=0x66, false) => self.act(Cell::Tool(vk as usize - 0x61)),
            (0x26 | 0xBB | 0x6B, _) => self.wheel(true),
            (0x28 | 0xBD | 0x6D, _) => self.wheel(false),
            (_, false) => {
                if let Some(i) = INKS.iter().position(|c| c.1 as u16 == vk) {
                    self.act(Cell::Ink(i));
                }
            }
            _ => {}
        }
    }
    fn wheel(&mut self, up: bool) {
        self.kept.size = (self.kept.size * if up { 1.2 } else { 1. / 1.2 }).clamp(1., 24.);
        self.mark(self.brush());
        self.sized = Some(Instant::now());
        self.mark(self.brush());
    }
    /// Where the width is shown.
    fn brush(&self) -> Rect {
        Rect::new(self.ptr.0, self.ptr.1, 0., 0.).grow(24. * self.k * 2.4 + 4.)
    }
    fn press(&mut self, p: P) {
        self.ptr = p;
        if let Some(c) = self.cell_at(p) {
            return self.act(c);
        }
        if self.bar_a > 0.5 && self.bar.holds(p.0, p.1) {
            return;
        }
        let (tool, half) = (self.kept.tool, self.half());
        // a dot, until it is moved
        let stroke = Stroke::of(tool, self.ink(), half, &[[p, p]]);
        self.mark(stroke.bounds());
        self.hover = None;
        self.now = Some(Now { pts: vec![p], stroke, fixed: None, held: Instant::now() });
    }
    fn moved(&mut self, p: P, shift: bool) {
        if self.sized.is_some() {
            self.mark(self.brush());
        }
        self.ptr = p;
        if self.sized.is_some() {
            self.mark(self.brush());
        }
        let Some(mut n) = self.now.take() else {
            let h = self.cell_at(p);
            if h != self.hover {
                self.hover = h;
                self.mark(self.bar_room());
            }
            return;
        };
        let (a, last) = (n.pts[0], *n.pts.last().unwrap_or(&p));
        let free = matches!(n.stroke.tool, Tool::Pen | Tool::Marker | Tool::Light);
        if (p.0 - last.0).hypot(p.1 - last.1) > 3. * self.k {
            n.held = Instant::now();
        }
        if n.fixed.is_some() || !free || shift {
            if matches!(n.fixed, Some(Shape::Box(_) | Shape::Round(_))) {
                self.now = Some(n);
                return;
            }
            let b = if shift { straight(n.stroke.tool, a, p) } else { p };
            let made = match n.stroke.tool {
                Tool::Arrow => arrow(a, b, n.stroke.half),
                Tool::Box => lines(&Shape::Box(Rect::span(a, b)), a, b),
                Tool::Round => lines(&Shape::Round(Rect::span(a, b)), a, b),
                _ => lines(&Shape::Line, a, b),
            };
            self.mark(n.stroke.bounds());
            n.stroke = Stroke::of(n.stroke.tool, n.stroke.color, n.stroke.half, &made);
            self.mark(n.stroke.bounds());
            // from here it goes on as a line drawn by hand would
            n.pts = vec![a, b];
        } else if (p.0 - last.0).hypot(p.1 - last.1) >= 1.5 {
            n.pts.push(p);
            // through the middles of the pieces, bent toward the points: no corners where the hand made none
            let mid = |a: P, b: P| ((a.0 + b.0) / 2., (a.1 + b.1) / 2.);
            let l = n.pts.len();
            let (q0, q1, q2) = (if l > 2 { mid(n.pts[l - 3], n.pts[l - 2]) } else { a }, n.pts[l - 2], mid(n.pts[l - 2], p));
            let steps = (((q2.0 - q0.0).hypot(q2.1 - q0.1) / 5.).ceil() as i32).clamp(1, 24);
            let at = |i: i32| { let t = i as f32 / steps as f32; let u = 1. - t; (u * u * q0.0 + 2. * u * t * q1.0 + t * t * q2.0, u * u * q0.1 + 2. * u * t * q1.1 + t * t * q2.1) };
            for i in 0..steps {
                let (x, y) = (at(i), at(i + 1));
                n.stroke.line(x, y);
                self.mark(Rect::span(x, y).grow(n.stroke.half + Stroke::reach(n.stroke.tool, n.stroke.half) + 2.));
            }
        }
        self.now = Some(n);
    }
    fn release(&mut self) {
        let Some(mut n) = self.now.take() else { return };
        // the last half piece
        if n.fixed.is_none() && n.pts.len() > 2 {
            let l = n.pts.len();
            let (a, b) = (n.pts[l - 2], n.pts[l - 1]);
            n.stroke.line(((a.0 + b.0) / 2., (a.1 + b.1) / 2.), b);
        }
        self.mark(n.stroke.bounds());
        if n.stroke.tool == Tool::Light {
            self.lights.push((n.stroke, Instant::now()));
        } else {
            self.step();
            self.done.push(Rc::new(n.stroke));
        }
        self.mark(self.bar_room());
    }
    /// The other button: what is under the pointer goes, the last one drawn first.
    fn rub(&mut self, p: P) {
        if self.now.is_none() {
            if let Some(i) = self.done.iter().rposition(|s| s.hits(p)) {
                self.step();
                let s = self.done.remove(i);
                self.mark(s.bounds());
            }
        }
    }
    /// One picture later. Whether anything still moves.
    fn tick(&mut self, dt: f32) -> bool {
        let want = if self.bar_on && !self.through && self.now.is_none() { 1. } else { 0. };
        let mut moving = false;
        if self.bar_a != want {
            self.bar_a = if self.quiet { want } else if want > self.bar_a { (self.bar_a + dt / 0.16).min(1.) } else { (self.bar_a - dt / 0.1).max(0.) };
            self.mark(self.bar_room());
            moving = true;
        }
        if self.sized.is_some_and(|s| s.elapsed().as_millis() > 700) {
            self.mark(self.brush());
            self.sized = None;
        }
        let gone: Vec<Rect> = self.lights.iter().filter(|l| l.1.elapsed().as_secs_f32() > LIT).map(|l| l.0.bounds()).collect();
        moving |= !gone.is_empty();
        gone.into_iter().for_each(|r| self.mark(r));
        self.lights.retain(|l| l.1.elapsed().as_secs_f32() < LIT + GOES);
        if let Some(n) = self.now.as_mut().filter(|n| n.stroke.tool == Tool::Pen && n.fixed.is_none() && n.pts.len() > 3 && n.held.elapsed() > STILL) {
            match meant(&n.pts) {
                Some(s) => {
                    let (a, b) = (n.pts[0], n.pts[n.pts.len() - 1]);
                    let was = n.stroke.bounds();
                    n.stroke = Stroke::of(Tool::Pen, n.stroke.color, n.stroke.half, &lines(&s, a, b));
                    n.fixed = Some(s);
                    let is = n.stroke.bounds();
                    self.mark(was);
                    self.mark(is);
                }
                // looked at once: it is asked again when the hand has gone on
                None => n.held = Instant::now() + Duration::from_secs(3600),
            }
        }
        moving
    }
    /// How long nothing will change by itself.
    fn rest(&self) -> u32 {
        if self.now.is_some() || self.sized.is_some() { 60 } else if !self.lights.is_empty() { 30 } else { 1000 }
    }

    /* ---- how it looks ---- */

    fn paint(&self, c: &mut Canvas) {
        // nearly nothing, but not nothing: a pixel that is not there at all lets clicks through
        let ground = if self.through { 0 } else { 0x0100_0000 };
        let r = c.clipped();
        let (x0, x1) = (r.x as usize, r.right() as usize);
        for y in r.y as usize..r.bottom() as usize {
            let o = y * c.w as usize;
            c.px[o + x0..o + x1].fill(ground);
        }
        let sees = |b: Rect| !b.cut(&r).is_empty();
        for s in self.done.iter().filter(|s| sees(s.bounds())) {
            s.paint(c, 1.);
        }
        for (s, at) in &self.lights {
            s.paint(c, (1. - (at.elapsed().as_secs_f32() - LIT).max(0.) / GOES).clamp(0., 1.));
        }
        if let Some(n) = &self.now {
            n.stroke.paint(c, 1.);
        }
        if self.sized.is_some() {
            let h = self.half();
            let b = Rect::new(self.ptr.0 - h, self.ptr.1 - h, h * 2., h * 2.);
            c.fill(&b.grow(1.5 * self.k), 999., Color::WHITE.with_alpha(0.9));
            c.fill(&b, 999., self.ink());
        }
        if self.bar_a > 0. && sees(self.bar_room()) {
            self.paint_bar(c);
        }
    }
    fn paint_bar(&self, c: &mut Canvas) {
        let (k, a, l) = (self.k, self.bar_a, &self.look);
        let up = (1. - a) * 14. * k;
        let b = self.bar.moved(0., up);
        let t = &l.tokens;
        let shade = |s: &[foolmoon_core::Shade]| super::scene::faded(s, a);
        c.relief(&b, 16. * k, &shade(&cast(l)), k);
        c.fill(&b, 16. * k, thin(t.float.with_alpha(1.), a));
        let lip: Vec<_> = l.relief.raise2.iter().copied().filter(|s| s.inset).collect();
        c.relief(&b, 16. * k, &shade(&lip), k);
        for (cell, r) in self.cells() {
            let r = r.moved(0., up);
            let hot = self.hover == Some(cell);
            if let Cell::Ink(i) = cell {
                let on = self.kept.ink == i;
                let (m, d) = (r.mid(), if on { 9. } else if hot { 8.5 } else { 7.5 } * k);
                let dot = Rect::new(m.0 - d, m.1 - d, d * 2., d * 2.);
                if on {
                    c.ring(&dot.grow(3.5 * k), 999., 1.8 * k, thin(t.ink1, a));
                }
                c.fill(&dot, 999., thin(Color(INKS[i].0), a));
                c.ring(&dot, 999., k, thin(t.ink1, 0.22 * a));
                continue;
            }
            let on = matches!(cell, Cell::Tool(i) if TOOLS[i] == self.kept.tool);
            let inner = r.grow(-k);
            if on {
                c.fill(&inner, 11. * k, thin(t.sunk.with_alpha(1.), a));
                c.relief(&inner, 11. * k, &shade(&l.relief.sink1), k);
            } else if hot {
                c.fill(&inner, 11. * k, thin(t.ink1, 0.09 * a));
            }
            let dull = match cell {
                Cell::Undo => self.past.is_empty(),
                Cell::Sweep => self.done.is_empty(),
                _ => false,
            };
            let sign: &[Mark] = match cell {
                Cell::Tool(i) => [signs::PEN, signs::MARKER, signs::ARROW, signs::BOX, signs::ROUND, signs::LIGHT][i],
                Cell::Undo => signs::UNDO,
                Cell::Sweep => signs::TRASH,
                Cell::Picture => signs::AREA,
                Cell::Through => signs::HAND,
                _ => signs::CLOSE,
            };
            let ink = if on || hot { t.ink1 } else { t.ink2 };
            let a = if dull { 0.45 * a } else { a };
            let m = r.mid();
            c.sign(sign, m.0 - 10. * k, m.1 - 10. * k, 20. * k, 1.7 * k, thin(ink, a), thin(t.accent_ink, a));
        }
        // its name and its key, over the one the pointer is on
        if let Some((cell, r)) = self.hover.and_then(|h| self.cells().into_iter().find(|c| c.0 == h)) {
            let (name, key) = Board::says(cell);
            let mut l = self.letters.borrow_mut();
            let (n, m) = (l.get(&name, 13. * k, 600), l.get(&key, 12. * k, 400));
            let w = (n.w + m.w) as f32 + 34. * k;
            let p = Rect::new(r.mid().0 - w / 2., b.y - 40. * k, w, 30. * k).within(&Rect::new(8. * k, 0., self.size.0 - 16. * k, self.size.1));
            c.relief(&p, 10. * k, &shade(&cast(&self.look)), k * 0.6);
            c.fill(&p, 10. * k, thin(t.float.with_alpha(1.), a));
            c.mask(&n, p.x + 12. * k, p.mid().1 - n.h as f32 / 2., thin(t.ink1, a));
            c.mask(&m, p.x + 22. * k + n.w as f32, p.mid().1 - m.h as f32 / 2., thin(t.ink2, a));
        }
    }
}

/* ---------- the window ---------- */

const WM_KEY: u32 = WM_APP + 1;
const WM_AGAIN: u32 = WM_APP + 2;
static UP: AtomicIsize = AtomicIsize::new(0);
static BUSY: AtomicBool = AtomicBool::new(false);
/// Clicks and keys go to what is under it.
static THROUGH: AtomicBool = AtomicBool::new(false);

thread_local! {
    static BOARD: RefCell<Option<Board>> = const { RefCell::new(None) };
}

/// Whether a key the hook saw is the drawing's. Called on the hook's thread; only posts.
pub fn key(vk: u16, win: bool) -> bool {
    let h = UP.load(Ordering::Acquire);
    if h == 0 || win || THROUGH.load(Ordering::Acquire) || matches!(vk, 0x10..=0x12 | 0x14 | 0x5B | 0x5C | 0x90 | 0x91 | 0xA0..=0xB7) {
        return false;
    }
    unsafe {
        let held = |k: i32| GetAsyncKeyState(k) as u16 & 0x8000 != 0;
        // Alt+Tab and the like stay Windows'
        if held(0x12) {
            return false;
        }
        let mods = isize::from(held(VK_CONTROL.0 as i32)) | isize::from(held(VK_SHIFT.0 as i32)) << 1;
        let _ = PostMessageW(Some(HWND(h as _)), WM_KEY, WPARAM(vk as usize), LPARAM(mods));
    }
    true
}

fn file() -> std::path::PathBuf {
    crate::store::dir().join("draw.json")
}

/// Draws over the screen `on` (or the one the pointer is on) until it is put away. Called again while it is up, it goes; or, where the
/// drawing was left to stand, it is drawn on again. `shot` gets a picture of the screen with the drawing.
pub fn run(on: Option<RECT>, shot: &dyn Fn(foolmoon_core::paint::Pic, (i32, i32)), left: &dyn Fn()) {
    let up = UP.load(Ordering::Acquire);
    if up != 0 {
        unsafe {
            let _ = PostMessageW(Some(HWND(up as _)), WM_AGAIN, WPARAM(0), LPARAM(0));
        }
        return;
    }
    let Some(_taken) = crate::Taken::take(&BUSY) else { return };
    // (a panic in there must not leave the next one believing a board is still up)
    struct Down;
    impl Drop for Down {
        fn drop(&mut self) {
            UP.store(0, Ordering::Release);
            THROUGH.store(false, Ordering::Release);
            BOARD.set(None);
        }
    }
    let _down = Down;
    let _ = unsafe { show(on, shot, left) };
}

unsafe fn show(on: Option<RECT>, shot: &dyn Fn(foolmoon_core::paint::Pic, (i32, i32)), left: &dyn Fn()) -> Option<()> {
    let t0 = Instant::now();
    let mut p = POINT::default();
    let _ = GetCursorPos(&mut p);
    if let Some(r) = on {
        p = POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
    }
    let all = monitors();
    let (r, _, k) = *all.iter().find(|(r, ..)| p.x >= r.left && p.x < r.right && p.y >= r.top && p.y < r.bottom).or(all.first())?;
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    let theme = foolmoon_core::Theme::load().unwrap_or_default();
    let kept: Kept = crate::store::bytes(&file()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut back = Back::new(w, h)?;
    BOARD.set(Some(Board::new((w as f32, h as f32), k, theme.choice.resolve(), theme.motion != "full", kept)));
    let inst = GetModuleHandleW(None).ok()?;
    let class = w!("FoolMoonDraw");
    RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst.into(), lpszClassName: class, ..Default::default() });
    let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED;
    let hwnd = CreateWindowExW(ex, class, w!("FoolMoon"), WS_POPUP, r.left, r.top, w, h, None, None, Some(inst.into()), None).ok()?;
    frame(hwnd, &mut back, r, 0.);
    let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE);
    UP.store(hwnd.0 as isize, Ordering::Release);
    crate::logs::write("draw", &format!("up in {} ms ({w}x{h})", t0.elapsed().as_millis()));
    // with the hook switched off the keys have to come the ordinary way
    let hook = crate::winkey::health()["on"] == true;
    if !hook {
        crate::fg::activate(hwnd);
    }
    let mut last = Instant::now();
    'up: loop {
        let mut m = MSG::default();
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            if m.message == WM_QUIT {
                break 'up;
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        // every place the pointer went is read, but no more than one picture is made of them in the time of one
        let since = last.elapsed();
        if since < Duration::from_millis(7) {
            MsgWaitForMultipleObjectsEx(None, 7 - since.as_millis() as u32, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            continue;
        }
        last = Instant::now();
        let (moving, rest) = frame(hwnd, &mut back, r, since.as_secs_f32().min(0.05));
        let todo = BOARD.with_borrow_mut(|b| b.as_mut().map(|b| std::mem::take(&mut b.todo)).unwrap_or_default());
        for d in todo {
            match d {
                Do::Close => break 'up,
                Do::Picture => {
                    let bar = |a: f32| BOARD.with_borrow_mut(|b| {
                        if let Some(b) = b.as_mut() {
                            (b.bar_a, b.hover) = (a, None);
                            b.mark(b.bar_room());
                        }
                    });
                    bar(0.);
                    push(hwnd, &mut back, r);
                    let _ = DwmFlush();
                    let _ = DwmFlush();
                    if let Some(pic) = super::dim::shot(r) {
                        shot(pic, (p.x, p.y));
                    }
                }
                Do::Through => {
                    let on = BOARD.with_borrow_mut(|b| b.as_mut().map(|b| {
                        b.through = !b.through;
                        b.hover = None;
                        b.mark(Rect::new(0., 0., b.size.0, b.size.1));
                        // nothing drawn: there is nothing to leave
                        (b.through, b.done.is_empty())
                    }));
                    let Some((on, empty)) = on else { break 'up };
                    if on && empty {
                        break 'up;
                    }
                    let ex = if on { ex | WS_EX_TRANSPARENT } else { ex };
                    SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex.0 as isize);
                    THROUGH.store(on, Ordering::Release);
                    if on {
                        left();
                    } else if !hook {
                        crate::fg::activate(hwnd);
                    }
                }
            }
        }
        if !moving {
            MsgWaitForMultipleObjectsEx(None, rest, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
        }
    }
    if let Some(k) = BOARD.with_borrow(|b| b.as_ref().map(|b| b.kept)).filter(|k| *k != kept) {
        let _ = serde_json::to_vec(&k).map(|b| std::fs::write(file(), b));
    }
    UP.store(0, Ordering::Release);
    let _ = ReleaseCapture();
    let _ = DestroyWindow(hwnd);
    Some(())
}

/// Time goes on, and what changed is painted and shown. Whether anything still moves, and how long it may rest.
unsafe fn frame(hwnd: HWND, back: &mut Back, at: RECT, dt: f32) -> (bool, u32) {
    let r = BOARD.with_borrow_mut(|b| b.as_mut().map_or((false, 1000), |b| (b.tick(dt), b.rest())));
    push(hwnd, back, at);
    r
}
/// How long the pictures took, for the trial of the real window.
#[cfg(test)]
static SLOW: std::sync::Mutex<(u32, Duration, Duration)> = std::sync::Mutex::new((0, Duration::ZERO, Duration::ZERO));
unsafe fn push(hwnd: HWND, back: &mut Back, at: RECT) {
    #[cfg(test)]
    let t = Instant::now();
    let dirty = BOARD.with_borrow_mut(|b| {
        let b = b.as_mut()?;
        let r = b.dirty()?;
        let mut c = back.canvas();
        c.clip(&r);
        b.paint(&mut c);
        Some(c.clipped())
    });
    let Some(d) = dirty else { return };
    let part = RECT { left: d.x as i32, top: d.y as i32, right: d.right() as i32, bottom: d.bottom() as i32 };
    let blend = BLENDFUNCTION { BlendOp: AC_SRC_OVER as u8, SourceConstantAlpha: 255, AlphaFormat: AC_SRC_ALPHA as u8, ..Default::default() };
    let (to, size, from) = (POINT { x: at.left, y: at.top }, SIZE { cx: back.w, cy: back.h }, POINT::default());
    let info = UPDATELAYEREDWINDOWINFO { cbSize: std::mem::size_of::<UPDATELAYEREDWINDOWINFO>() as u32, pptDst: &to, psize: &size, hdcSrc: back.dc, pptSrc: &from, crKey: COLORREF(0), pblend: &blend, dwFlags: ULW_ALPHA, prcDirty: &part, ..Default::default() };
    let _ = UpdateLayeredWindowIndirect(hwnd, &info);
    #[cfg(test)]
    {
        let mut s = SLOW.lock().unwrap();
        *s = (s.0 + 1, s.1 + t.elapsed(), s.2.max(t.elapsed()));
    }
}

unsafe extern "system" fn proc(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let at = || ((lp.0 & 0xFFFF) as i16 as f32, (lp.0 >> 16 & 0xFFFF) as i16 as f32);
    // Windows may call back in the middle of one of our own calls: that one is left to it
    let with = |f: &mut dyn FnMut(&mut Board)| {
        BOARD.with(|s| {
            if let Ok(mut s) = s.try_borrow_mut() {
                if let Some(b) = s.as_mut() {
                    f(b);
                }
            }
        })
    };
    match m {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_SETCURSOR => {
            let mut hand = false;
            with(&mut |b| hand = b.hover.is_some());
            SetCursor(LoadCursorW(None, if hand { IDC_ARROW } else { IDC_CROSS }).ok());
            return LRESULT(1);
        }
        WM_MOUSEMOVE => with(&mut |b| b.moved(at(), wp.0 & 4 != 0)),
        WM_LBUTTONDOWN => {
            SetCapture(h);
            with(&mut |b| b.press(at()));
        }
        WM_LBUTTONUP => {
            with(&mut |b| {
                b.moved(at(), wp.0 & 4 != 0);
                b.release();
            });
            let _ = ReleaseCapture();
        }
        WM_CAPTURECHANGED => with(&mut |b| b.release()),
        WM_RBUTTONDOWN => with(&mut |b| b.rub(at())),
        WM_MOUSEWHEEL => with(&mut |b| b.wheel((wp.0 >> 16 & 0xFFFF) as i16 > 0)),
        WM_KEY => with(&mut |b| b.key(wp.0 as u16, lp.0 & 1 != 0, lp.0 & 2 != 0)),
        WM_KEYDOWN => {
            let held = |k: i32| GetAsyncKeyState(k) as u16 & 0x8000 != 0;
            with(&mut |b| b.key(wp.0 as u16, held(VK_CONTROL.0 as i32), held(VK_SHIFT.0 as i32)));
        }
        WM_AGAIN => with(&mut |b| b.todo.push(if b.through { Do::Through } else { Do::Close })),
        WM_DISPLAYCHANGE | WM_CLOSE => with(&mut |b| b.todo.push(Do::Close)),
        _ => return DefWindowProcW(h, m, wp, lp),
    }
    LRESULT(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board() -> Board {
        let mut b = Board::new((1600., 900.), 1., foolmoon_core::Choice::default().resolve(), true, Kept::default());
        b.tick(0.);
        b.dirty();
        b
    }
    fn drag(b: &mut Board, pts: &[P], shift: bool) {
        b.press(pts[0]);
        pts[1..].iter().for_each(|p| b.moved(*p, shift));
        b.release();
    }
    fn circle(n: usize, rx: f32, ry: f32, wobble: f32) -> Vec<P> {
        (0..=n).map(|i| { let t = i as f32 / n as f32 * std::f32::consts::TAU; let k = 1. + wobble * (t * 5.).sin(); (400. + rx * k * t.cos(), 300. + ry * k * t.sin()) }).collect()
    }

    #[test]
    fn a_line_held_still_becomes_what_it_was_meant_to_be() {
        assert!(matches!(meant(&circle(60, 100., 100., 0.04)), Some(Shape::Round(r)) if r.w == r.h && (r.w - 200.).abs() < 14.));
        assert!(matches!(meant(&circle(60, 200., 80., 0.03)), Some(Shape::Round(r)) if r.w > r.h * 2.));
        let side = |a: P, b: P| (0..20).map(move |i| { let t = i as f32 / 20.; (a.0 + (b.0 - a.0) * t + (i % 3) as f32 * 2., a.1 + (b.1 - a.1) * t + (i % 2) as f32 * 3.) });
        let boxed: Vec<P> = side((100., 100.), (400., 104.)).chain(side((400., 104.), (396., 260.))).chain(side((396., 260.), (98., 258.))).chain(side((98., 258.), (104., 108.))).collect();
        assert!(matches!(meant(&boxed), Some(Shape::Box(r)) if (r.w - 304.).abs() < 12. && (r.h - 160.).abs() < 12.));
        assert_eq!(meant(&side((10., 10.), (500., 90.)).collect::<Vec<_>>()), Some(Shape::Line));
        // a wave, a spiral and a dot stay what they are
        assert_eq!(meant(&(0..80).map(|i| (i as f32 * 6., 200. + 60. * (i as f32 / 6.).sin())).collect::<Vec<_>>()), None);
        assert_eq!(meant(&(0..200).map(|i| { let t = i as f32 / 12.; (300. + t * 9. * t.cos(), 300. + t * 9. * t.sin()) }).collect::<Vec<_>>()), None);
        assert_eq!(meant(&[(5., 5.), (6., 5.), (7., 6.)]), None);
    }

    #[test]
    fn what_is_drawn_can_be_taken_back_and_rubbed_out() {
        let mut b = board();
        drag(&mut b, &[(100., 100.), (150., 120.), (220., 130.), (300., 100.)], false);
        assert!(b.dirty().is_some_and(|r| r.x < 100. && r.right() > 300.));
        b.key(0x33, false, false);
        drag(&mut b, &[(500., 500.), (700., 420.)], false);
        assert_eq!((b.done.len(), b.kept.tool), (2, Tool::Arrow));
        // the other button takes the one it is on, and only that
        b.rub((900., 200.));
        assert_eq!(b.done.len(), 2);
        b.rub((600., 460.));
        assert_eq!((b.done.len(), b.done[0].tool), (1, Tool::Pen));
        b.key(0x5A, true, false);
        assert_eq!(b.done.len(), 2);
        b.key(0x45, false, false);
        assert!(b.done.is_empty());
        b.key(0x5A, true, false);
        b.key(0x5A, true, false);
        assert_eq!(b.done.len(), 1);
        b.key(0x59, true, false);
        assert_eq!(b.done.len(), 2);
        // a new line ends what could still be brought back
        b.key(0x5A, true, false);
        drag(&mut b, &[(10., 10.), (40., 40.)], false);
        b.key(0x59, true, false);
        assert_eq!(b.done.len(), 2);
        // Esc: first the line being drawn, then the whole
        b.press((50., 50.));
        b.key(0x1B, false, false);
        assert!(b.now.is_none() && b.todo.is_empty());
        b.key(0x1B, false, false);
        assert_eq!(b.todo, [Do::Close]);
    }

    #[test]
    fn light_goes_out_and_is_no_step() {
        let mut b = board();
        b.key(0x36, false, false);
        drag(&mut b, &[(100., 100.), (200., 200.), (300., 150.)], false);
        assert_eq!((b.done.len(), b.past.len(), b.lights.len()), (0, 0, 1));
        b.lights[0].1 = Instant::now() - Duration::from_secs_f32(LIT + 0.1);
        assert!(b.tick(0.016));
        b.lights[0].1 = Instant::now() - Duration::from_secs_f32(LIT + GOES);
        b.tick(0.016);
        assert!(b.lights.is_empty() && b.dirty().is_some());
        assert!(!b.tick(0.016));
    }

    #[test]
    fn the_bar_takes_its_clicks_and_stands_aside_while_drawing() {
        let mut b = board();
        let at = |b: &Board, c: Cell| b.cells().into_iter().find(|x| x.0 == c).unwrap().1.mid();
        let p = at(&b, Cell::Ink(3));
        b.press(p);
        b.release();
        assert!(b.done.is_empty() && b.kept.ink == 3);
        b.moved(at(&b, Cell::Close), false);
        assert_eq!(b.hover, Some(Cell::Close));
        b.press((300., 300.));
        b.tick(1.);
        assert_eq!(b.bar_a, 0.);
        // over where the bar was, the line goes on
        b.moved(p, false);
        b.release();
        assert_eq!((b.done.len(), b.kept.ink), (1, 3));
        b.tick(1.);
        assert_eq!(b.bar_a, 1.);
        b.key(0x09, false, false);
        b.tick(1.);
        assert_eq!((b.bar_a, b.cell_at(p)), (0., None));
        // every cell has a name, and they do not lie on each other
        let c = b.cells();
        assert!(c.iter().all(|x| !Board::says(x.0).0.is_empty()) && c.windows(2).all(|w| w[0].1.right() <= w[1].1.x + 0.01) && c.last().unwrap().1.right() < b.bar.right());
    }

    #[test]
    fn shift_makes_it_straight() {
        let p = straight(Tool::Arrow, (0., 0.), (100., 8.));
        assert!((p.1).abs() < 0.01 && (p.0 - 100.3).abs() < 0.1);
        assert_eq!(straight(Tool::Box, (10., 10.), (110., -20.)), (110., -90.));
    }

    /// The real window for a few seconds: a line at the speed of a good mouse, a picture with it, left to stand and taken up
    /// again. What was on the screen is thrown away unseen.
    #[test]
    #[ignore]
    fn drawing_live() {
        use std::sync::Mutex;
        let t0 = Instant::now();
        let (seen, left) = (Mutex::new(None), AtomicBool::new(false));
        std::thread::scope(|s| {
            s.spawn(|| {
                // whatever goes wrong here, the sheet does not stay on the screen
                struct Off;
                impl Drop for Off {
                    fn drop(&mut self) {
                        let _ = unsafe { PostMessageW(Some(HWND(UP.load(Ordering::Acquire) as _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                    }
                }
                let _off = Off;
                let wait = |f: &dyn Fn() -> bool| {
                    let t = Instant::now();
                    while !f() && t.elapsed().as_secs() < 5 {
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    assert!(f());
                };
                wait(&|| UP.load(Ordering::Acquire) != 0);
                println!("up after {} ms", t0.elapsed().as_millis());
                let h = HWND(UP.load(Ordering::Acquire) as _);
                let put = |m: u32, w: usize, l: isize| unsafe { PostMessageW(Some(h), m, WPARAM(w), LPARAM(l)) }.unwrap();
                let at = |x: i32, y: i32| (y as isize) << 16 | x as isize;
                for (key, y) in [(0x31, 300), (0x32, 420), (0x36, 540)] {
                    put(WM_KEY, key, 0);
                    put(WM_KEY, b'G' as usize, 0);
                    put(WM_LBUTTONDOWN, 1, at(200, y));
                    for i in 0..500 {
                        put(WM_MOUSEMOVE, 1, at(200 + i * 2, y + (60. * (i as f32 / 40.).sin()) as i32));
                        std::thread::sleep(Duration::from_millis(1));
                    }
                    put(WM_LBUTTONUP, 0, at(1200, y));
                }
                put(WM_KEY, b'C' as usize, 1);
                wait(&|| seen.lock().unwrap().is_some());
                put(WM_KEY, 0x20, 0);
                wait(&|| THROUGH.load(Ordering::Acquire));
                assert!(!key(0x41, false) && unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_TRANSPARENT.0 != 0);
                run(None, &|_, _| (), &|| ());
                wait(&|| !THROUGH.load(Ordering::Acquire));
                assert!(key(0x1B, false));
                wait(&|| UP.load(Ordering::Acquire) == 0);
                assert!(!key(0x41, false));
            });
            run(None, &|pic, _| *seen.lock().unwrap() = Some(pic), &|| left.store(true, Ordering::SeqCst));
        });
        let pic = seen.into_inner().unwrap().unwrap();
        let green = (0..pic.w).filter(|&x| (230..370).any(|y| [(16, 0x35), (8, 0xC7), (0, 0x6C)].iter().all(|(s, v)| (pic.at(x, y) >> s & 255).abs_diff(*v) < 6))).count();
        println!("{green} columns with the line on them; painting took {:?}", SLOW.lock().unwrap());
        assert!(green > 700 && left.load(Ordering::SeqCst));
    }

    /// Everything on one picture, to be looked at, and how long painting takes: FOOLMOON_OUT=<folder>.
    #[test]
    #[ignore]
    fn drawing_looks() {
        let Ok(out) = std::env::var("FOOLMOON_OUT") else { return };
        for (name, light) in [("dark", false), ("light", true)] {
            let look = foolmoon_core::Choice { material: if light { foolmoon_core::Material::Paper } else { Default::default() }, ..Default::default() }.resolve();
            let mut b = Board::new((1600., 760.), 1.5, look, true, Kept { size: 5., ..Default::default() });
            b.tick(0.);
            let wave: Vec<P> = (0..70).map(|i| (90. + i as f32 * 6., 160. + 60. * (i as f32 / 7.).sin())).collect();
            drag(&mut b, &wave, false);
            b.kept.ink = 1;
            b.kept.tool = Tool::Marker;
            drag(&mut b, &(0..40).map(|i| (100. + i as f32 * 11., 330. + (i % 3) as f32)).collect::<Vec<_>>(), false);
            (b.kept.ink, b.kept.tool) = (2, Tool::Arrow);
            drag(&mut b, &[(640., 420.), (900., 160.)], false);
            (b.kept.ink, b.kept.tool) = (3, Tool::Box);
            drag(&mut b, &[(980., 90.), (1240., 260.)], false);
            (b.kept.ink, b.kept.tool) = (4, Tool::Round);
            drag(&mut b, &[(1290., 90.), (1500., 260.)], false);
            (b.kept.ink, b.kept.tool) = (0, Tool::Light);
            drag(&mut b, &(0..60).map(|i| (980. + i as f32 * 8., 380. + 40. * (i as f32 / 9.).cos())).collect::<Vec<_>>(), false);
            b.kept.tool = Tool::Pen;
            b.tick(1.);
            b.hover = Some(Cell::Through);
            let mut pic = foolmoon_core::paint::Pic::new(1600, 760);
            let mut c = pic.canvas();
            let t = Instant::now();
            b.paint(&mut c);
            println!("{name}: {:.1} ms for all of it", t.elapsed().as_secs_f64() * 1000.);
            // on something, as it would be on the screen
            pic.px.iter_mut().enumerate().for_each(|(i, p)| {
                let under: u32 = if (i % 1600) < 800 { 0xF4_F2EE } else { 0x22_2026 };
                let a = 255 - (*p >> 24);
                let ch = |s: u32| ((under >> s & 255) * a / 255 + (*p >> s & 255)).min(255) << s;
                *p = 0xFF00_0000 | ch(16) | ch(8) | ch(0);
            });
            std::fs::write(format!("{out}/draw-{name}.png"), super::super::shots::encode(&pic).unwrap()).unwrap();
        }
    }
}

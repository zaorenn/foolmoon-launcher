//! The frozen screen and what happens on it: no windows and no waiting in here, only what the
//! pointer and the keys do to it and how it is painted, so all of it can be tried without a screen.

use super::letters::Letters;
use super::read::{self, Page};
use super::signs;
use super::t;
use foolmoon_core::paint::{Canvas, Mark, Pane, Pic, Rect};
use foolmoon_core::{Color, Look, Shade};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// A part of the screen, a window, or all of it.
    Area,
    /// The words on it.
    Text,
    /// The colour of a point.
    Color,
    /// A part of the screen, a window, or all of it, as a film.
    Film,
    /// A part of the screen or a window that is watched, kept small and alive, or scrolled; `WHY` says which.
    Place,
}
/// What the place being chosen is for: to be watched, kept in sight, or taken whole while it is scrolled.
pub const WATCH: u8 = 0;
pub const KEEP: u8 = 1;
pub const LONG: u8 = 2;
pub static WHY: AtomicU8 = AtomicU8::new(WATCH);
impl Mode {
    /// Something with edges is being taken.
    fn cuts(self) -> bool {
        matches!(self, Mode::Area | Mode::Film | Mode::Place)
    }
}

/// One monitor, placed on the picture; `k` is how much larger than usual everything is on it.
#[derive(Clone, Copy, Debug)]
pub struct Screen {
    pub at: Rect,
    pub k: f32,
}
/// A window as it stood, front first.
#[derive(Clone, Debug)]
pub struct Win {
    pub at: Rect,
    pub app: String,
}

/// What the scene asks of whoever shows it.
#[derive(Clone, PartialEq, Debug)]
pub enum Do {
    Close,
    Take { at: Rect, app: String },
    Film(Rect),
    Place(Rect),
    /// Text for the clipboard; the scene stays.
    Copy(String),
    /// Text for the clipboard, and that was it: a colour, or words copied with a key.
    Last(String, Option<Color>),
    Search(String),
    Open(String),
    /// Read the words on this screen.
    Read(usize),
    /// Move the pointer by so many pixels.
    Nudge(i32, i32),
}

enum Reading {
    No,
    Busy,
    Done(Page),
    Failed(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Cell {
    Mode(Mode),
    Full,
    Close,
    Search,
    Open,
    Flow,
}

/// How a colour is written: #RRGGBB, rgb(…) or hsl(…). Kept for the next time.
static FORMAT: AtomicU8 = AtomicU8::new(0);

pub struct Scene {
    pub pic: Pic,
    screens: Vec<Screen>,
    wins: Vec<Win>,
    look: Look,
    glass: Pane,
    /// Nothing moves on its own: animations are off.
    still: bool,
    mode: Mode,
    ptr: (f32, f32),
    down: Option<(f32, f32)>,
    drag: bool,
    /// What shines: where it is now, where it is going and how much of it shows.
    lit: Rect,
    lit_a: f32,
    light: f32,
    bar: Rect,
    bar_a: f32,
    hover: Option<Cell>,
    reading: Vec<Reading>,
    page_a: f32,
    /// The words picked, on which screen, and the word the pointer started at.
    picked: Vec<usize>,
    on: usize,
    anchor: Option<usize>,
    flow: bool,
    pill: Option<Rect>,
    pill_a: f32,
    dirty: Rect,
    letters: RefCell<Letters>,
    out: VecDeque<Do>,
}

fn glide(v: f32, to: f32, dt: f32, time: f32) -> f32 {
    let n = v + (to - v) * (1. - (-dt / time).exp());
    if (n - to).abs() < 0.004 { to } else { n }
}
pub fn faded(s: &[Shade], a: f32) -> Vec<Shade> {
    s.iter().map(|s| Shade { color: s.color.with_alpha((s.color.alpha() * a) as f64), ..*s }).collect()
}
/// What floats over someone else's window: only its shadow falls there. The light a pale stone throws
/// back would stand around it like a halo.
pub fn cast(look: &Look) -> Vec<Shade> {
    let dark = |c: Color| (c.rgb() >> 16 & 255) + (c.rgb() >> 8 & 255) + (c.rgb() & 255) < 384;
    look.relief.float.iter().copied().filter(|s| s.inset || dark(s.color)).collect()
}
pub fn thin(c: Color, a: f32) -> Color {
    c.with_alpha((c.alpha() * a) as f64)
}

impl Scene {
    pub fn new(pic: Pic, screens: Vec<Screen>, wins: Vec<Win>, look: Look, mode: Mode, still: bool, at: (f32, f32)) -> Scene {
        let n = screens.len();
        let mut s = Scene {
            glass: Pane::of(&look),
            pic,
            screens,
            wins,
            look,
            still,
            mode,
            ptr: at,
            down: None,
            drag: false,
            lit: Rect::default(),
            lit_a: 0.,
            light: 1.,
            bar: Rect::default(),
            bar_a: 0.,
            hover: None,
            reading: (0..n).map(|_| Reading::No).collect(),
            page_a: 0.,
            picked: Vec::new(),
            on: 0,
            anchor: None,
            flow: false,
            pill: None,
            pill_a: 0.,
            dirty: Rect::default(),
            letters: RefCell::new(Letters::new()),
            out: VecDeque::new(),
        };
        s.dirty = s.pic.rect();
        s.lit = s.target().0;
        s.lay_bar();
        s.want_words();
        s
    }

    pub fn next(&mut self) -> Option<Do> {
        self.out.pop_front()
    }
    /// What has to be painted again.
    pub fn dirty(&mut self) -> Option<Rect> {
        let r = std::mem::take(&mut self.dirty).cut(&self.pic.rect());
        (!r.is_empty()).then_some(r)
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    fn mark(&mut self, r: Rect) {
        self.dirty = self.dirty.join(&r);
    }
    fn mark_all(&mut self) {
        self.dirty = self.pic.rect();
    }
    /// A screen that Windows shows darker than it was meant to be: its part of the picture as it was.
    pub fn lift(&mut self, at: [i32; 4], left: super::dim::Left) {
        super::dim::lift(&mut self.pic, at, left);
        self.mark_all();
    }
    fn screen(&self) -> usize {
        let (x, y) = self.ptr;
        self.screens.iter().position(|s| s.at.holds(x, y)).unwrap_or(0)
    }
    fn k(&self) -> f32 {
        self.screens[self.screen()].k
    }
    pub fn screen_rect(&self, i: usize) -> Rect {
        self.screens[i].at
    }

    /// What a click would take: the window under the pointer, or the whole screen.
    fn target(&self) -> (Rect, String) {
        let here = self.screens[self.screen()].at;
        match self.wins.iter().find(|w| w.at.holds(self.ptr.0, self.ptr.1)) {
            Some(w) => (w.at.cut(&here), w.app.clone()),
            None => (here, String::new()),
        }
    }
    /// The app whose window the middle of `r` is in.
    fn app_at(&self, r: &Rect) -> String {
        let (x, y) = r.mid();
        self.wins.iter().find(|w| w.at.holds(x, y)).map(|w| w.app.clone()).unwrap_or_default()
    }

    /* ---- what happens ---- */

    pub fn set_mode(&mut self, m: Mode) {
        if self.mode != m {
            self.unpick();
            self.mode = m;
            (self.down, self.drag) = (None, false);
            self.page_a = 0.;
            self.lit_a = 0.;
            self.lit = self.target().0;
            self.want_words();
            self.mark_all();
        }
    }
    fn want_words(&mut self) {
        let i = self.screen();
        if self.mode == Mode::Text && matches!(self.reading[i], Reading::No) {
            self.reading[i] = Reading::Busy;
            self.out.push_back(Do::Read(i));
        }
    }
    /// The words of a screen are read: first as seen at a glance, then for good. What is being picked
    /// from the first is not pulled away.
    pub fn words(&mut self, screen: usize, page: Result<Page, String>) {
        let seen = matches!(self.reading[screen], Reading::Done(_));
        if seen && (page.is_err() || (screen == self.on && (self.down.is_some() || !self.picked.is_empty()))) {
            return;
        }
        self.reading[screen] = match page {
            Ok(p) => Reading::Done(p),
            Err(e) => Reading::Failed(e),
        };
        if screen == self.screen() {
            if !seen {
                self.page_a = if self.still { 1. } else { 0. };
            }
            self.mark(self.screens[screen].at);
        }
    }
    fn page(&self, i: usize) -> Option<&Page> {
        match self.reading.get(i)? {
            Reading::Done(p) => Some(p),
            _ => None,
        }
    }
    fn unpick(&mut self) {
        if let Some(p) = self.pill.take() {
            self.mark(p.grow(60. * self.k()));
        }
        self.mark_picked();
        self.picked.clear();
        self.anchor = None;
        self.pill_a = 0.;
    }
    fn mark_picked(&mut self) {
        let Some(p) = self.page(self.on) else { return };
        let r = p.boxes(&self.picked).iter().fold(Rect::default(), |a, b| a.join(b));
        if !r.is_empty() {
            self.mark(r.grow(12.));
        }
    }
    fn pick(&mut self, words: Vec<usize>) {
        if words != self.picked {
            self.mark_picked();
            self.picked = words;
            self.mark_picked();
        }
    }
    fn picked_text(&self) -> String {
        self.page(self.on).map(|p| p.text(&self.picked, self.flow)).unwrap_or_default()
    }

    pub fn moved(&mut self, x: f32, y: f32) {
        if (x, y) == self.ptr {
            return;
        }
        let before = (self.screen(), self.ptr);
        let old = self.bar.grow(60. * self.k());
        self.ptr = (x, y);
        if self.screen() != before.0 {
            self.mark(old);
            self.bar_a = 0.;
            self.lay_bar();
            self.want_words();
            if self.mode == Mode::Text {
                self.mark_all();
            }
        }
        let k = self.k();
        match self.mode {
            Mode::Color => {
                for p in [before.1, self.ptr] {
                    self.mark(Rect::new(p.0 - 1., p.1 - 1., 2., 2.).grow(170. * k));
                }
            }
            Mode::Area | Mode::Film | Mode::Place => {
                if let Some(d) = self.down {
                    if !self.drag && (d.0 - x).hypot(d.1 - y) > 4. * k {
                        self.drag = true;
                        self.mark(self.lit.grow(36. * k));
                    }
                    if self.drag {
                        self.mark(self.lit.grow(130. * k));
                        // both the pixel it started on and the one it is on belong to it
                        let r = Rect::span((d.0.floor(), d.1.floor()), (x.floor(), y.floor()));
                        self.lit = Rect { w: r.w + 1., h: r.h + 1., ..r }.cut(&self.pic.rect());
                        self.lit_a = 1.;
                        self.mark(self.lit.grow(130. * k));
                    }
                }
            }
            Mode::Text => {
                if let Some(d) = self.down {
                    self.drag |= (d.0 - x).hypot(d.1 - y) > 4. * k;
                    let words: Option<Vec<usize>> = match (self.page(self.on), self.anchor) {
                        (Some(p), Some(a)) if self.drag => {
                            let b = p.toward(x, y, a);
                            Some((a.min(b)..=a.max(b)).collect())
                        }
                        (Some(p), None) if self.drag => Some(p.inside(&Rect::span(d, (x, y)))),
                        _ => None,
                    };
                    if self.anchor.is_none() {
                        self.mark(Rect::span(d, before.1).grow(4. * k));
                        self.mark(Rect::span(d, (x, y)).grow(4. * k));
                    }
                    if let Some(w) = words {
                        self.pick(w);
                    }
                }
            }
        }
        let h = if self.down.is_some() { None } else { self.cell_at(x, y) };
        if h != self.hover {
            self.hover = h;
            self.mark(self.bar.grow(4.));
            if let Some(p) = self.pill {
                self.mark(p.grow(4.));
            }
        }
    }

    pub fn pressed(&mut self, clicks: u32) {
        let (x, y) = self.ptr;
        if let Some(c) = self.cell_at(x, y) {
            return self.press_cell(c);
        }
        if self.bar.holds(x, y) || self.pill.is_some_and(|p| p.holds(x, y)) {
            return;
        }
        match self.mode {
            Mode::Color => {
                let c = self.color();
                self.out.push_back(Do::Last(written(c), Some(c)));
            }
            Mode::Area | Mode::Film | Mode::Place => self.down = Some(self.ptr),
            Mode::Text => {
                self.unpick();
                self.on = self.screen();
                (self.down, self.drag) = (Some(self.ptr), false);
                let reach = 5. * self.k();
                let Some(p) = self.page(self.on) else { return };
                let Some(i) = p.under(x, y, reach) else { return };
                let words = match clicks {
                    0 | 1 => vec![i],
                    2 => p.line_of(i),
                    _ => p.piece_of(i),
                };
                self.anchor = Some(i);
                self.pick(words);
            }
        }
    }

    pub fn released(&mut self) {
        let Some(d) = self.down.take() else { return };
        let drag = std::mem::take(&mut self.drag);
        match self.mode {
            Mode::Area | Mode::Film | Mode::Place => {
                let (at, app) = if drag && self.lit.w >= 3. && self.lit.h >= 3. { (self.lit, self.app_at(&self.lit)) } else { self.target() };
                self.take(at, app);
            }
            Mode::Text => {
                self.mark(Rect::span(d, self.ptr).grow(6. * self.k()));
                if !self.picked.is_empty() {
                    self.flow = false;
                    self.out.push_back(Do::Copy(self.picked_text()));
                    self.lay_pill();
                }
            }
            Mode::Color => {}
        }
    }

    fn press_cell(&mut self, c: Cell) {
        match c {
            Cell::Mode(m) => self.set_mode(m),
            Cell::Close => self.out.push_back(Do::Close),
            Cell::Full => self.full(),
            Cell::Search => {
                let q = self.picked_text().split_whitespace().collect::<Vec<_>>().join(" ");
                self.out.push_back(Do::Search(q.chars().take(300).collect()));
            }
            Cell::Open => {
                if let Some(l) = read::link(&self.picked_text()) {
                    self.out.push_back(Do::Open(l));
                }
            }
            Cell::Flow => {
                self.flow = !self.flow;
                self.out.push_back(Do::Copy(self.picked_text()));
                // its words change, and with them its width
                let (was, a) = (self.pill, self.pill_a);
                self.lay_pill();
                self.pill_a = a;
                if let Some(p) = was {
                    self.mark(p.grow(60. * self.k()));
                }
            }
        }
    }
    fn full(&mut self) {
        let at = self.screens[self.screen()].at;
        self.take(at, String::new());
    }
    fn take(&mut self, at: Rect, app: String) {
        self.out.push_back(match self.mode {
            Mode::Film => Do::Film(at),
            Mode::Place => Do::Place(at),
            _ => Do::Take { at, app },
        });
    }

    /// The wheel: another way to write the colour.
    pub fn wheel(&mut self, up: bool) {
        if self.mode == Mode::Color {
            let f = FORMAT.load(Ordering::Relaxed);
            FORMAT.store((f + if up { 2 } else { 1 }) % 3, Ordering::Relaxed);
            let p = self.ptr;
            self.mark(Rect::new(p.0 - 1., p.1 - 1., 2., 2.).grow(170. * self.k()));
        }
    }

    pub fn key(&mut self, vk: u16, ctrl: bool, shift: bool) {
        let step = if shift { 10 } else { 1 };
        let all = self.page(self.screen()).map(|p| (0..p.words.len()).collect::<Vec<_>>()).unwrap_or_default();
        match vk {
            0x1B if self.down.is_some() => {
                (self.down, self.drag) = (None, false);
                self.unpick();
                self.mark_all();
            }
            0x1B => self.out.push_back(Do::Close),
            0x25 => self.out.push_back(Do::Nudge(-step, 0)),
            0x26 => self.out.push_back(Do::Nudge(0, -step)),
            0x27 => self.out.push_back(Do::Nudge(step, 0)),
            0x28 => self.out.push_back(Do::Nudge(0, step)),
            0x41 if ctrl && self.mode == Mode::Text && !all.is_empty() => {
                self.unpick();
                self.on = self.screen();
                self.pick(all);
                self.flow = false;
                self.out.push_back(Do::Copy(self.picked_text()));
                self.lay_pill();
            }
            0x0D | 0x20 | 0x43 if self.mode == Mode::Text && (ctrl || vk != 0x43) => {
                if self.picked.is_empty() {
                    self.on = self.screen();
                    self.picked = all;
                }
                if !self.picked.is_empty() {
                    self.out.push_back(Do::Last(self.picked_text(), None));
                }
            }
            0x0D | 0x20 if self.mode == Mode::Color => self.pressed(1),
            0x0D | 0x20 => self.full(),
            0x09 => self.wheel(!shift),
            _ if ctrl => {}
            0x43 => self.set_mode(Mode::Color),
            0x54 => self.set_mode(Mode::Text),
            0x53 | 0x52 => self.set_mode(Mode::Area),
            0x56 => self.set_mode(Mode::Film),
            _ => {}
        }
    }

    /// Time passes; whether something is still moving.
    pub fn tick(&mut self, dt: f32) -> bool {
        let dt = if self.still { 10. } else { dt.min(0.05) };
        let k = self.k();
        let mut moving = false;
        let light = match self.mode {
            Mode::Area | Mode::Film | Mode::Place => 0.5,
            Mode::Text => 0.4,
            Mode::Color => 1.,
        };
        if self.light != light {
            self.light = glide(self.light, light, dt, 0.04);
            self.mark_all();
            moving = true;
        }
        if self.mode.cuts() && !self.drag {
            let on = if self.bar.holds(self.ptr.0, self.ptr.1) { 0. } else { 1. };
            let to = self.target().0;
            if self.lit != to || self.lit_a != on {
                let was = self.lit;
                self.lit_a = glide(self.lit_a, on, dt, 0.05);
                let f = 1. - (-dt / 0.045).exp();
                self.lit = self.lit.toward(&to, f);
                let far = (self.lit.x - to.x).abs() + (self.lit.y - to.y).abs() + (self.lit.right() - to.right()).abs() + (self.lit.bottom() - to.bottom()).abs();
                if far < 1. {
                    self.lit = to;
                }
                self.mark(was.join(&self.lit).grow(36. * k));
                moving = true;
            }
        }
        let bar = if self.drag { 0. } else { 1. };
        if self.bar_a != bar {
            self.bar_a = glide(self.bar_a, bar, dt, 0.055);
            self.mark(self.bar.grow(60. * k));
            moving = true;
        }
        if self.mode == Mode::Text && self.page(self.screen()).is_some() && self.page_a != 1. {
            self.page_a = glide(self.page_a, 1., dt, 0.07);
            self.mark(self.screens[self.screen()].at);
            moving = true;
        }
        if let Some(p) = self.pill {
            if self.pill_a != 1. {
                self.pill_a = glide(self.pill_a, 1., dt, 0.05);
                self.mark(p.grow(60. * k));
                moving = true;
            }
        }
        // the moon on the bar goes round while the words are read
        if self.busy() && !self.still {
            self.mark(self.bar.grow(2.));
            moving = true;
        }
        moving
    }
    fn busy(&self) -> bool {
        self.mode == Mode::Text && matches!(self.reading[self.screen()], Reading::Busy)
    }
    /// What the pointer looks like here.
    pub fn pointer(&self) -> Pointer {
        let (x, y) = self.ptr;
        if self.down.is_none() && (self.cell_at(x, y).is_some() || self.bar.holds(x, y)) {
            return Pointer::Arrow;
        }
        match self.mode {
            Mode::Color => Pointer::None,
            Mode::Text if self.anchor.is_some() && self.down.is_some() => Pointer::Beam,
            Mode::Text if self.page(self.screen()).is_some_and(|p| p.under(x, y, 5. * self.k()).is_some()) => Pointer::Beam,
            _ => Pointer::Cross,
        }
    }

    /* ---- where things are ---- */

    fn width(&self, s: &str, px: f32, weight: i32) -> f32 {
        self.letters.borrow_mut().get(s, px, weight).w as f32
    }
    fn hints(m: Mode) -> String {
        match m {
            Mode::Area => t("Sürükle ya da bir pencereye tıkla", "Drag, or click a window"),
            Mode::Color => t("Rengi kopyalamak için tıkla", "Click to copy the colour"),
            Mode::Text => t("Yazının üstünde sürükle", "Drag over the words"),
            Mode::Film => t("Filme alınacak yeri seç", "Choose what to record"),
            Mode::Place if WHY.load(Ordering::Relaxed) == KEEP => t("Küçük kalacak yeri seç", "Choose what to keep in sight"),
            Mode::Place if WHY.load(Ordering::Relaxed) == LONG => t("Kayan yeri seç; fareyi oynatınca biter", "Choose what scrolls; moving the mouse ends it"),
            Mode::Place => t("Gözlenecek yeri seç", "Choose what to watch"),
        }
    }
    fn hint(&self) -> String {
        match self.hover {
            Some(Cell::Full) => t("Tüm ekran  ·  Enter", "The whole screen  ·  Enter"),
            Some(Cell::Close) => t("Kapat  ·  Esc", "Close  ·  Esc"),
            Some(Cell::Mode(Mode::Area)) => t("Bölge ya da pencere  ·  S", "Part or window  ·  S"),
            Some(Cell::Mode(Mode::Text)) => t("Yazı ve QR kodu  ·  T", "Words and QR codes  ·  T"),
            Some(Cell::Mode(Mode::Color)) => t("Renk  ·  C", "Colour  ·  C"),
            Some(Cell::Mode(Mode::Film)) => t("Ekran kaydı  ·  V", "Screen recording  ·  V"),
            _ => match (self.mode, &self.reading[self.screen()]) {
                (Mode::Text, Reading::Busy | Reading::No) => t("Yazılar okunuyor", "Reading the words"),
                (Mode::Text, Reading::Failed(e)) => e.clone(),
                (Mode::Text, Reading::Done(p)) if p.is_empty() => t("Bu ekranda yazı ya da kod yok", "No words or codes on this screen"),
                (Mode::Text, Reading::Done(p)) if p.is_code(0) || p.is_code(p.words.len() - 1) => t("Yazının üstünde sürükle, koda tıkla", "Drag over the words, click the code"),
                (m, _) => Scene::hints(m),
            },
        }
    }
    fn lay_bar(&mut self) {
        let s = self.screens[self.screen()];
        let k = s.k;
        let hint = [Mode::Area, Mode::Text, Mode::Color, Mode::Film, Mode::Place].map(|m| self.width(&Scene::hints(m), 13. * k, 400)).into_iter().fold(0., f32::max);
        let cells = (BAR_CELL * 6. + 5. * 2. + 14. * 2.) * k;
        // on a narrow screen the words on it give way, never the buttons
        let w = cells + hint.min((s.at.w - 24. * k - cells).max(0.));
        let h = (BAR_CELL + 10.) * k;
        self.bar = Rect::new((s.at.mid().0 - w / 2.).round(), (s.at.bottom() - 76. * k - h).round(), w.round(), h.round());
    }
    fn bar_cells(&self) -> [(Cell, Rect); 6] {
        let (k, b) = (self.k(), self.bar);
        let c = BAR_CELL * k;
        let at = |x: f32| Rect::new(x, b.y + 5. * k, c, c);
        let l = b.x + 5. * k;
        let r = b.right() - 5. * k - 2. * c;
        [(Cell::Mode(Mode::Area), at(l)), (Cell::Mode(Mode::Text), at(l + c)), (Cell::Mode(Mode::Color), at(l + 2. * c)), (Cell::Mode(Mode::Film), at(l + 3. * c)), (Cell::Full, at(r)), (Cell::Close, at(r + c))]
    }
    fn pill_cells(&self) -> Vec<(Cell, Rect, String)> {
        let Some(b) = self.pill else { return Vec::new() };
        let k = self.k();
        let mut x = b.x + 48. * k + self.width(&self.copied(), 13. * k, 600);
        self.pill_acts()
            .into_iter()
            .map(|(c, s)| {
                let w = 46. * k + self.width(&s, 13. * k, 400);
                let r = Rect::new(x, b.y + 4. * k, w, b.h - 8. * k);
                x += w;
                (c, r, s)
            })
            .collect()
    }
    fn pill_acts(&self) -> Vec<(Cell, String)> {
        let mut v = vec![(Cell::Search, t("Ara", "Search"))];
        let text = self.picked_text();
        if read::link(&text).is_some() {
            v.insert(0, (Cell::Open, t("Aç", "Open")));
        }
        if self.flow || text.contains('\n') {
            v.push((Cell::Flow, if self.flow { t("Satırları ayır", "Keep lines") } else { t("Tek satır yap", "Join lines") }));
        }
        v
    }
    /// A code is not read by eye: what it says stands there before anything is opened.
    fn copied(&self) -> String {
        match (self.page(self.on), &self.picked[..]) {
            (Some(p), [i]) if p.is_code(*i) => {
                let s = p.words[*i].text.lines().next().unwrap_or_default().trim_start_matches("https://").trim_end_matches('/');
                if s.chars().count() > 46 { format!("{}…", s.chars().take(45).collect::<String>()) } else { s.into() }
            }
            _ => t("Kopyalandı", "Copied"),
        }
    }
    fn lay_pill(&mut self) {
        let k = self.k();
        let Some(p) = self.page(self.on) else { return };
        let around = p.boxes(&self.picked).iter().fold(Rect::default(), |a, b| a.join(b));
        let here = self.screens[self.on].at;
        self.pill = Some(Rect::new(0., 0., 0., 40. * k));
        let last = self.pill_cells().last().map_or(0., |c| c.1.right());
        let (w, h) = (last + 4. * k, 40. * k);
        let mut r = Rect::new(around.mid().0 - w / 2., around.bottom() + 14. * k, w, h);
        // under the words; over them where there is no room, or where the bar is
        if r.bottom() > here.bottom() - 10. * k || !r.grow(10. * k).cut(&self.bar).is_empty() {
            r.y = around.y - 14. * k - h;
        }
        let r = r.within(&here.grow(-10. * k));
        let r = Rect::new(r.x.round(), r.y.round(), r.w.round(), r.h.round());
        self.pill = Some(r);
        self.pill_a = 0.;
        self.mark(r.grow(60. * k));
    }
    fn cell_at(&self, x: f32, y: f32) -> Option<Cell> {
        let bar = if self.bar_a > 0.3 { self.bar_cells().to_vec() } else { vec![] };
        self.pill_cells().into_iter().map(|(c, r, _)| (c, r)).chain(bar).find(|(_, r)| r.holds(x, y)).map(|(c, _)| c)
    }

    /* ---- how it looks ---- */

    pub fn paint(&self, c: &mut Canvas, time: f32) {
        c.dimmed(&self.pic, (self.light * 256.) as u32);
        match self.mode {
            Mode::Area | Mode::Film | Mode::Place => self.paint_area(c),
            Mode::Text => self.paint_words(c),
            Mode::Color => {}
        }
        if self.bar_a > 0.01 {
            self.paint_bar(c, time);
        }
        if self.mode == Mode::Color && !self.bar.holds(self.ptr.0, self.ptr.1) {
            self.paint_loupe(c);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn say(&self, c: &mut Canvas, s: &str, x: f32, mid: f32, px: f32, weight: i32, ink: Color) {
        let m = self.letters.borrow_mut().get(s, px, weight);
        c.mask(&m, x, mid - m.h as f32 / 2., ink);
    }
    /// A pane of the same glass everywhere: shadow, glass, the light on its edge.
    fn pane(&self, c: &mut Canvas, r: &Rect, rad: f32, k: f32, a: f32) {
        if r.grow(60. * k).cut(&c.clipped()).is_empty() {
            return;
        }
        c.relief(r, rad, &faded(&cast(&self.look), a), k);
        c.glass(r, rad, &self.glass, &self.pic, (0., 0.), k, a);
    }
    fn sign(&self, c: &mut Canvas, s: &[Mark], r: &Rect, size: f32, k: f32, ink: Color) {
        let (x, y) = r.mid();
        c.sign(s, x - size / 2., y - size / 2., size, 1.7 * k, ink, thin(self.look.tokens.accent_ink, ink.alpha()));
    }

    fn paint_area(&self, c: &mut Canvas) {
        let k = self.k();
        let r = Rect::new(self.lit.x.round(), self.lit.y.round(), self.lit.w.round(), self.lit.h.round());
        if self.lit_a <= 0.01 || r.is_empty() {
            return;
        }
        let rad = if self.drag { 0. } else { 8. * k };
        c.reveal(&self.pic, &r, rad, self.lit_a);
        let out = r.grow(1.5 * k);
        c.relief(&out, rad + 1.5 * k, &[Shade { inset: false, x: 0., y: 3., blur: 18., color: Color::BLACK.with_alpha(0.4 * self.lit_a as f64) }], k);
        // what will be a film is framed in red
        let rim = if matches!(self.mode, Mode::Film | Mode::Place) { self.look.tokens.accent } else { Color::WHITE };
        c.ring(&out, rad + 1.5 * k, 1.5 * k, rim.with_alpha(0.95 * self.lit_a as f64));
        if !self.drag {
            return;
        }
        // a small red moon rides the corner that is being pulled
        let (px, py) = self.ptr;
        let d = self.down.unwrap_or(self.ptr);
        let corner = (if px >= d.0 { out.right() } else { out.x }, if py >= d.1 { out.bottom() } else { out.y });
        let moon = Rect::new(corner.0 - 4.5 * k, corner.1 - 4.5 * k, 9. * k, 9. * k);
        c.fill(&moon.grow(1.5 * k), 20. * k, Color::WHITE);
        c.fill(&moon, 20. * k, self.look.tokens.accent);
        let s = format!("{} × {}", r.w as i32, r.h as i32);
        let (w, h) = (self.width(&s, 12.5 * k, 600) + 20. * k, 28. * k);
        let here = self.screens[self.screen()].at.grow(-8. * k);
        let mut p = Rect::new(if px >= d.0 { corner.0 - w } else { corner.0 }, if py >= d.1 { corner.1 + 12. * k } else { corner.1 - 12. * k - h }, w, h);
        if p.bottom() > here.bottom() || p.y < here.y {
            // no room outside: inside the corner
            p.y = if py >= d.1 { corner.1 - 12. * k - h } else { corner.1 + 12. * k };
            p.x += if px >= d.0 { -12. * k } else { 12. * k };
        }
        let p = p.within(&here);
        let p = Rect::new(p.x.round(), p.y.round(), p.w.round(), p.h.round());
        self.pane(c, &p, 9. * k, k, 1.);
        self.say(c, &s, p.x + 10. * k, p.mid().1, 12.5 * k, 600, self.look.tokens.ink1);
    }

    fn paint_words(&self, c: &mut Canvas) {
        let k = self.k();
        let Some(page) = self.page(self.screen()) else { return };
        let clip = c.clipped();
        // what can be picked lies in the light, the rest of the screen in the dark
        let all: Vec<usize> = (0..page.words.len()).collect();
        for b in page.boxes(&all) {
            let b = Rect::new((b.x - 5. * k).floor(), (b.y - 3. * k).floor(), (b.w + 10. * k).ceil(), (b.h + 6. * k).ceil());
            if !b.cut(&clip).is_empty() {
                c.reveal(&self.pic, &b, 5. * k, 0.92 * self.page_a);
            }
        }
        let t = &self.look.tokens;
        if self.on == self.screen() {
            for b in page.boxes(&self.picked) {
                let b = Rect::new((b.x - 3. * k).floor(), (b.y - 2. * k).floor(), (b.w + 6. * k).ceil(), (b.h + 4. * k).ceil());
                c.fill(&b, 4. * k, t.accent.with_alpha(0.42));
            }
        }
        if let (Some(d), None, true) = (self.down, self.anchor, self.drag) {
            let r = Rect::span(d, self.ptr);
            c.ring(&r, 4. * k, 1.2 * k, Color::WHITE.with_alpha(0.8));
        }
        let Some(p) = self.pill else { return };
        let a = self.pill_a;
        let up = (1. - a) * 8. * k;
        let p = p.moved(0., up);
        self.pane(c, &p, 13. * k, k, a);
        let ink = thin(t.ink1, a);
        self.sign(c, signs::CHECK, &Rect::new(p.x + 12. * k, p.y, 18. * k, p.h), 18. * k, k, ink);
        self.say(c, &self.copied(), p.x + 36. * k, p.mid().1, 13. * k, 600, ink);
        for (cell, r, s) in self.pill_cells() {
            let r = r.moved(0., up);
            if self.hover == Some(cell) {
                c.fill(&r, 9. * k, thin(t.ink1, 0.1 * a));
            }
            let sign = match cell {
                Cell::Open => signs::OPEN,
                Cell::Flow => signs::FLOW,
                _ => signs::SEARCH,
            };
            self.sign(c, sign, &Rect::new(r.x + 10. * k, r.y, 18. * k, r.h), 17. * k, k, ink);
            self.say(c, &s, r.x + 34. * k, r.mid().1, 13. * k, 400, ink);
        }
    }

    fn paint_bar(&self, c: &mut Canvas, time: f32) {
        let (k, a, t) = (self.k(), self.bar_a, &self.look.tokens);
        let up = (1. - a) * 16. * k;
        let b = self.bar.moved(0., up);
        if b.grow(60. * k).cut(&c.clipped()).is_empty() {
            return;
        }
        self.pane(c, &b, 16. * k, k, a);
        for (cell, r) in self.bar_cells() {
            let r = r.moved(0., up);
            let on = cell == Cell::Mode(self.mode);
            let inner = r.grow(-k);
            if on {
                // pressed into the glass
                c.fill(&inner, 11. * k, thin(t.sunk, 0.85 * a));
                c.relief(&inner, 11. * k, &faded(&self.look.relief.sink1, a), k);
            } else if self.hover == Some(cell) {
                c.fill(&inner, 11. * k, thin(t.ink1, 0.09 * a));
            }
            let sign = match cell {
                Cell::Mode(Mode::Area) => signs::AREA,
                Cell::Mode(Mode::Text) => signs::TEXT,
                Cell::Mode(Mode::Color) => signs::COLOR,
                Cell::Mode(Mode::Film) => signs::FILM,
                Cell::Full => signs::FULL,
                _ => signs::CLOSE,
            };
            self.sign(c, sign, &r, 20. * k, k, thin(if on || self.hover == Some(cell) { t.ink1 } else { t.ink2 }, a));
        }
        let cells = self.bar_cells();
        let from = cells[3].1.right() + 14. * k;
        let room = cells[4].1.x - 14. * k - from;
        let s = self.hint();
        let moon_w = if self.busy() { 22. * k } else { 0. };
        let fits = self.width(&s, 13. * k, 400) <= room - moon_w;
        let mut x = from + (room - moon_w - if fits { self.width(&s, 13. * k, 400) } else { 0. }).max(0.) / 2.;
        if self.busy() {
            // a moon that waxes while the words are read
            let r = Rect::new(x, b.mid().1 - 7. * k, 14. * k, 14. * k);
            c.fill(&r, 20. * k, thin(t.ink1, 0.16 * a));
            moon(c, &r, (time * 0.9).fract(), thin(t.ink1, a));
            x += moon_w;
        }
        if fits {
            self.say(c, &s, x, b.mid().1, 13. * k, 400, thin(t.ink2, a));
        }
    }

    fn color(&self) -> Color {
        Color(self.pic.at(self.ptr.0 as i32, self.ptr.1 as i32) << 8 | 255)
    }
    /// The colour under the pointer and its neighbours, large; the pointer itself is the one in the middle.
    fn paint_loupe(&self, c: &mut Canvas) {
        const N: i32 = 6;
        let (k, t) = (self.k(), &self.look.tokens);
        let cell = (11. * k).round();
        let (px, py) = (self.ptr.0.floor(), self.ptr.1.floor());
        let side = cell * (2 * N + 1) as f32;
        let lens = Rect::new(px - (side / 2.).floor(), py - (side / 2.).floor(), side, side);
        let frame = lens.grow((7. * k).round());
        self.pane(c, &frame, 999., k, 1.);
        let mut big = Pic::new(side as i32, side as i32);
        let (w, cell_i) = (big.w, cell as i32);
        for (i, out) in big.px.iter_mut().enumerate() {
            let (x, y) = (i as i32 % w, i as i32 / w);
            let p = self.pic.at(px as i32 + x / cell_i - N, py as i32 + y / cell_i - N) | 0xFF00_0000;
            // hairlines between the pixels, only felt
            *out = if x % cell_i == 0 || y % cell_i == 0 { felt(p) } else { p };
        }
        c.picture(&big, &lens, side / 2., 1.);
        c.relief(&lens, side / 2., &self.look.relief.sink2, k);
        let one = Rect::new(lens.x + cell * N as f32, lens.y + cell * N as f32, cell, cell);
        c.ring(&one.grow(2.5 * k), 3. * k, 2.5 * k, Color::BLACK.with_alpha(0.55));
        c.ring(&one.grow(1.5 * k), 2. * k, 1.5 * k, Color::WHITE);
        // what would be copied
        let col = self.color();
        let s = written(col);
        let (w, h) = (self.width(&s, 13. * k, 600) + 48. * k, 32. * k);
        let here = self.screens[self.screen()].at.grow(-8. * k);
        let mut p = Rect::new(frame.mid().0 - w / 2., frame.bottom() + 10. * k, w, h);
        if p.bottom() > here.bottom() {
            p.y = frame.y - 10. * k - h;
        }
        let p = p.within(&here);
        let p = Rect::new(p.x.round(), p.y.round(), p.w.round(), p.h.round());
        self.pane(c, &p, 10. * k, k, 1.);
        let dot = Rect::new(p.x + 12. * k, p.mid().1 - 7. * k, 14. * k, 14. * k);
        c.fill(&dot, 99., col);
        c.ring(&dot, 99., k, t.edge);
        self.say(c, &s, dot.right() + 8. * k, p.mid().1, 13. * k, 600, t.ink1);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pointer {
    Arrow,
    Cross,
    Beam,
    None,
}

const BAR_CELL: f32 = 40.;

/// A little darker where it is light and lighter where it is dark.
fn felt(p: u32) -> u32 {
    let d = |s: u32| {
        let v = p >> s & 255;
        if v > 127 { v - 20 } else { v + 20 }
    };
    0xFF00_0000 | d(16) << 16 | d(8) << 8 | d(0)
}

/// The lit part of a moon, `at` from new (0) to full (0.5) and back.
pub fn moon(c: &mut Canvas, r: &Rect, at: f32, ink: Color) {
    let (cx, cy) = r.mid();
    let rad = r.w / 2.;
    let lit = 1. - (at * 2. - 1.).abs();
    for i in 0..r.h.ceil() as i32 {
        let y = r.y + i as f32;
        let half = (rad * rad - (y + 0.5 - cy).powi(2)).max(0.).sqrt();
        let w = 2. * half * lit;
        let x = if at < 0.5 { cx + half - w } else { cx - half };
        if w > 0.2 {
            c.fill(&Rect::new(x, y, w, 1.), 0., ink);
        }
    }
}

/// A colour in words, the way it was last asked for.
pub fn written(c: Color) -> String {
    write_as(c, FORMAT.load(Ordering::Relaxed))
}
fn write_as(c: Color, format: u8) -> String {
    let [r, g, b] = [16, 8, 0].map(|s| c.rgb() >> s & 255);
    match format {
        1 => format!("rgb({r}, {g}, {b})"),
        2 => {
            let [r, g, b] = [r, g, b].map(|v| v as f64 / 255.);
            let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
            let (l, d) = ((hi + lo) / 2., hi - lo);
            let s = if d == 0. { 0. } else { d / (1. - (2. * l - 1.).abs()) };
            let h = if d == 0. {
                0.
            } else if hi == r {
                ((g - b) / d).rem_euclid(6.)
            } else if hi == g {
                (b - r) / d + 2.
            } else {
                (r - g) / d + 4.
            };
            format!("hsl({:.0}, {:.0}%, {:.0}%)", h * 60., s * 100., l * 100.)
        }
        _ => format!("#{:06X}", c.rgb()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::read::Word;
    use super::*;

    fn scene(mode: Mode) -> Scene {
        let pic = Pic { w: 1600, h: 900, px: vec![0xFF30_6090; 1600 * 900] };
        let screens = vec![Screen { at: Rect::new(0., 0., 1000., 900.), k: 1. }, Screen { at: Rect::new(1000., 0., 600., 900.), k: 1.5 }];
        let wins = vec![Win { at: Rect::new(100., 100., 300., 200.), app: "notepad".into() }, Win { at: Rect::new(50., 50., 900., 700.), app: "chrome".into() }];
        Scene::new(pic, screens, wins, foolmoon_core::Choice::default().resolve(), mode, true, (500., 500.))
    }
    fn page() -> Page {
        let w = |t: &str, x: f32, y: f32| Word { text: t.into(), at: Rect::new(x, y, 60., 20.) };
        Page::new(vec![vec![w("Hello", 200., 200.), w("there", 270., 200.)], vec![w("example.org", 200., 226.)]])
    }
    fn all(s: &mut Scene) -> Vec<Do> {
        std::iter::from_fn(|| s.next()).collect()
    }

    #[test]
    fn a_click_takes_the_window_a_drag_the_part() {
        let mut s = scene(Mode::Area);
        s.tick(0.1);
        s.moved(150., 150.);
        s.pressed(1);
        s.moved(152., 151.); // a shaky hand is not a drag
        s.released();
        assert_eq!(all(&mut s), [Do::Take { at: Rect::new(100., 100., 300., 200.), app: "notepad".into() }]);
        s.moved(600., 600.);
        s.pressed(1);
        s.moved(400., 450.);
        s.released();
        assert_eq!(all(&mut s), [Do::Take { at: Rect::new(400., 450., 201., 151.), app: "chrome".into() }]);
        // nothing under it: the screen the pointer is on
        s.moved(1300., 300.);
        s.pressed(1);
        s.released();
        assert_eq!(all(&mut s), [Do::Take { at: Rect::new(1000., 0., 600., 900.), app: String::new() }]);
        s.key(0x0D, false, false);
        assert!(matches!(&all(&mut s)[..], [Do::Take { at, .. }] if at.w == 600.));
        // Esc lets a drag go first, then closes
        s.moved(300., 300.);
        s.pressed(1);
        s.moved(380., 380.);
        s.key(0x1B, false, false);
        s.released();
        assert_eq!(all(&mut s), []);
        s.key(0x1B, false, false);
        assert_eq!(all(&mut s), [Do::Close]);
    }

    #[test]
    fn a_film_is_chosen_the_same_way() {
        let mut s = scene(Mode::Area);
        s.key(0x56, false, false);
        assert_eq!(s.mode(), Mode::Film);
        s.moved(150., 150.);
        s.pressed(1);
        s.released();
        s.moved(600., 600.);
        s.pressed(1);
        s.moved(400., 450.);
        s.released();
        s.key(0x0D, false, false);
        assert_eq!(all(&mut s), [Do::Film(Rect::new(100., 100., 300., 200.)), Do::Film(Rect::new(400., 450., 201., 151.)), Do::Film(Rect::new(0., 0., 1000., 900.))]);
    }

    #[test]
    fn words_are_read_picked_copied_and_joined() {
        let mut s = scene(Mode::Text);
        assert_eq!(all(&mut s), [Do::Read(0)]);
        s.words(0, Ok(page()));
        s.moved(210., 210.);
        assert_eq!(s.pointer(), Pointer::Beam);
        s.pressed(1);
        s.moved(240., 236.);
        s.released();
        assert_eq!(all(&mut s), [Do::Copy("Hello there\nexample.org".into())]);
        // the pill: the address in it can be opened, the lines joined
        let cells = s.pill_cells();
        assert_eq!(cells.iter().map(|c| c.0).collect::<Vec<_>>(), [Cell::Open, Cell::Search, Cell::Flow]);
        let press = |s: &mut Scene, c: Cell| {
            let r = s.pill_cells().into_iter().find(|x| x.0 == c).unwrap().1;
            let (x, y) = r.mid();
            s.moved(x, y);
            s.pressed(1);
            all(s)
        };
        assert_eq!(press(&mut s, Cell::Flow), [Do::Copy("Hello there example.org".into())]);
        assert_eq!(press(&mut s, Cell::Open), [Do::Open("https://example.org".into())]);
        // twice on a word is its line; Ctrl+A everything; Enter copies and is done
        s.moved(280., 210.);
        s.pressed(2);
        s.released();
        assert_eq!(all(&mut s), [Do::Copy("Hello there".into())]);
        s.key(0x41, true, false);
        assert_eq!(all(&mut s).len(), 1);
        s.key(0x0D, false, false);
        assert_eq!(all(&mut s), [Do::Last("Hello there\nexample.org".into(), None)]);
        // a box drawn beside the words takes those inside it
        s.moved(400., 190.);
        s.pressed(1);
        s.moved(265., 222.);
        s.released();
        assert_eq!(all(&mut s), [Do::Copy("there".into())]);
        // the better reading comes while something is picked: the picked stays
        s.words(0, Ok(Page::default()));
        assert_eq!(s.picked_text(), "there");
        s.unpick();
        s.words(0, Err("gone".into()));
        assert!(s.page(0).is_some_and(|p| !p.is_empty()));
        // another screen is read when the pointer gets there, once
        s.moved(1200., 300.);
        s.moved(1210., 300.);
        assert_eq!(all(&mut s), [Do::Read(1)]);
    }

    #[test]
    fn a_colour_is_written_three_ways() {
        let c = Color::parse("#DB3036").unwrap();
        assert_eq!([0, 1, 2].map(|f| write_as(c, f)), ["#DB3036", "rgb(219, 48, 54)", "hsl(358, 70%, 52%)"]);
        let mut s = scene(Mode::Color);
        s.pressed(1);
        assert!(matches!(&all(&mut s)[..], [Do::Last(_, Some(c))] if c.rgb() == 0x306090));
        s.key(0x27, false, true);
        assert_eq!(all(&mut s), [Do::Nudge(10, 0)]);
        s.key(0x54, false, false);
        assert_eq!(s.mode(), Mode::Text);
    }

    #[test]
    fn the_bar_is_where_the_pointer_is_and_only_what_changed_is_painted() {
        let mut s = scene(Mode::Area);
        while s.tick(0.1) {}
        s.dirty();
        assert!(s.screens[0].at.cut(&s.bar) == s.bar);
        let close = s.bar_cells()[5].1.mid();
        s.moved(close.0, close.1);
        s.dirty();
        s.pressed(1);
        assert_eq!(all(&mut s), [Do::Close]);
        assert_eq!(s.pointer(), Pointer::Arrow);
        s.moved(1300., 300.);
        assert!(s.screens[1].at.cut(&s.bar) == s.bar);
        while s.tick(0.1) {}
        s.dirty();
        s.moved(1310., 300.);
        assert!(!s.tick(0.1) && s.dirty().is_none());
    }

    /// Paints every state onto a picture of a desktop, to be looked at:
    /// FOOLMOON_DESK=<png> FOOLMOON_OUT=<folder> cargo test --release capture_looks -- --ignored
    #[test]
    #[ignore]
    fn capture_looks() {
        let (Ok(desk), Ok(out)) = (std::env::var("FOOLMOON_DESK"), std::env::var("FOOLMOON_OUT")) else { return };
        let pic = super::super::shots::load(std::path::Path::new(&desk)).unwrap();
        let wins = vec![Win { at: Rect::new(860., 420., 820., 500.), app: "Terminal".into() }, Win { at: Rect::new(120., 80., 1100., 760.), app: "Tarayıcı".into() }];
        let t0 = std::time::Instant::now();
        let page = read::read(&pic, || true, |p| println!("first {} words after {} ms", p.words.len(), t0.elapsed().as_millis())).unwrap();
        println!("read {} words in {} ms", page.words.len(), t0.elapsed().as_millis());
        println!("{}", page.text(&(0..page.words.len()).collect::<Vec<_>>(), false));
        for (look, m) in [("stone", foolmoon_core::Material::Moonstone), ("ceramic", foolmoon_core::Material::Ceramic), ("glass", foolmoon_core::Material::Glass)] {
            let l = foolmoon_core::Choice { material: m, ..Default::default() }.resolve();
            let k = if look == "ceramic" { 1.5 } else { 1. };
            let make = |mode, at| Scene::new(pic.clone(), vec![Screen { at: pic.rect(), k }], wins.clone(), l.clone(), mode, true, at);
            let save = |s: &mut Scene, name: &str| {
                while s.tick(0.1) {}
                let mut o = Pic::new(pic.w, pic.h);
                let t0 = std::time::Instant::now();
                s.paint(&mut o.canvas(), 0.3);
                println!("{look}-{name}: {:.1} ms", t0.elapsed().as_secs_f64() * 1000.);
                std::fs::write(format!("{out}/{look}-{name}.png"), super::super::shots::encode(&o).unwrap()).unwrap();
            };
            save(&mut make(Mode::Area, (1200., 600.)), "window");
            let mut s = make(Mode::Area, (300., 420.));
            s.pressed(1);
            s.moved(900., 780.);
            save(&mut s, "drag");
            let mut s = make(Mode::Film, (300., 420.));
            s.pressed(1);
            s.moved(900., 780.);
            save(&mut s, "film-drag");
            save(&mut make(Mode::Film, (1200., 600.)), "film");
            let mut s = make(Mode::Text, (300., 420.));
            s.words(0, Ok(page.clone()));
            s.moved(page.words[12].at.mid().0, page.words[12].at.mid().1);
            s.pressed(1);
            let to = page.words[34].at.mid();
            s.moved(to.0, to.1);
            s.released();
            save(&mut s, "words");
            save(&mut make(Mode::Color, (560., 610.)), "color");
        }
    }
}

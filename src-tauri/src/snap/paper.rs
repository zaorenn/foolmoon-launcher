//! A small piece of paper over everything else, whose words another thread may change while it is up: a note stuck to a page, the
//! captions of what the PC plays, how far a shown job has come. Drawn like the card (card.rs), so it has no page of its own in memory.

use super::card::{around, live, Act, Face, Place};
use super::letters::Letters;
use super::scene::cast;
use crate::Lock;
use foolmoon_core::paint::{Canvas, Mark, Mask, Rect};
use foolmoon_core::Look;
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

pub use super::signs::{CHECK, CLOSE, TRASH};

#[derive(Clone, Default)]
pub struct Say {
    /// What it is about, small, at the top.
    pub head: String,
    pub text: String,
    /// Said more quietly under it.
    pub under: String,
    pub gone: bool,
}

/// What a paper says, and how often that changed.
#[derive(Default)]
pub struct Told(Mutex<(u64, Say)>);
impl Told {
    pub fn new(s: Say) -> Arc<Told> {
        Arc::new(Told(Mutex::new((1, s))))
    }
    pub fn say(&self, f: impl FnOnce(&mut Say)) {
        let mut g = self.0.guard();
        f(&mut g.1);
        g.0 += 1;
    }
    /// It goes from the screen by itself a moment later.
    pub fn away(&self) {
        self.say(|s| s.gone = true);
    }
    #[cfg(test)]
    pub fn now(&self) -> Say {
        self.is().1
    }
    fn is(&self) -> (u64, Say) {
        self.0.guard().clone()
    }
}

/// How one looks: its width, and the lines it always has room for (0: as many as its words need).
#[derive(Clone, Copy)]
pub struct Cut {
    pub wide: f32,
    pub rows: usize,
    pub size: f32,
    pub buttons: &'static [&'static [Mark]],
    /// How often its words are looked at, in milliseconds.
    pub beat: u32,
}

/// Breaks words into lines no wider than `w`; a word longer than that is cut. `wide` measures one.
fn wrap(text: &str, w: f32, gap: f32, mut wide: impl FnMut(&str) -> f32) -> Vec<String> {
    let mut out = Vec::new();
    for l in text.lines() {
        let (mut line, mut at) = (String::new(), 0.);
        for word in l.split_whitespace() {
            let mut rest = word.to_string();
            while !rest.is_empty() {
                let n = wide(&rest);
                if at > 0. && at + gap + n <= w {
                    line = format!("{line} {rest}");
                    at += gap + n;
                    break;
                }
                if at > 0. {
                    out.push(std::mem::take(&mut line));
                    at = 0.;
                }
                if n <= w {
                    (line, at) = (rest, n);
                    break;
                }
                let all = rest.chars().count();
                let fit = (1..all).rev().find(|k| wide(&rest.chars().take(*k).collect::<String>()) <= w).unwrap_or(1);
                out.push(rest.chars().take(fit).collect());
                rest = rest.chars().skip(fit).collect();
            }
        }
        out.push(line);
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    out
}

struct Paper {
    told: Arc<Told>,
    seen: u64,
    cut: Cut,
    k: f32,
    look: Look,
    letters: RefCell<Letters>,
    head: Option<Rc<Mask>>,
    text: Vec<Rc<Mask>>,
    under: Vec<Rc<Mask>>,
    over: Option<usize>,
}

const PAD: f32 = 14.;
const TOP: f32 = 34.;
impl Paper {
    fn new(told: Arc<Told>, cut: Cut, look: Look, k: f32) -> Paper {
        let mut p = Paper { told, seen: 0, cut, k, look, letters: RefCell::new(Letters::new()), head: None, text: vec![], under: vec![], over: None };
        p.read();
        p
    }
    fn read(&mut self) -> Say {
        let (n, s) = self.told.is();
        self.seen = n;
        let (k, c) = (self.k, self.cut);
        let w = (c.wide - 2. * PAD) * k;
        let l = self.letters.get_mut();
        let mut lay = |t: &str, px: f32, weight: i32, most: usize, w: f32, newest: bool| {
            let mut v = wrap(t, w, px * 0.27, |s| l.get(s, px, weight).w as f32);
            // (of captions the newest words are wanted, of a note its beginning)
            if v.len() > most {
                v = if newest { v.split_off(v.len() - most) } else { v[..most].to_vec() };
                if !newest {
                    v[most - 1].push('…');
                }
            }
            v.iter().map(|s| l.get(s, px, weight)).collect::<Vec<_>>()
        };
        let room = w - c.buttons.len() as f32 * 26. * k;
        self.head = lay(&s.head, 11.5 * k, 600, 1, room, false).pop();
        self.text = lay(&s.text, c.size * k, 500, if c.rows > 0 { c.rows } else { 14 }, w, c.rows > 0);
        self.under = lay(&s.under, 12.5 * k, 400, if c.rows > 0 { 1 } else { 3 }, w, c.rows > 0);
        s
    }
    fn line(&self) -> f32 {
        (self.cut.size * 1.42 * self.k).round()
    }
    fn button(&self, i: usize) -> Rect {
        let k = self.k;
        Rect::new(self.size().0 - (10. + 26. * (self.cut.buttons.len() - i) as f32) * k, 5. * k, 26. * k, 26. * k)
    }
    fn at(&self, p: (f32, f32)) -> Option<usize> {
        (0..self.cut.buttons.len()).find(|i| self.button(*i).holds(p.0, p.1))
    }
}
impl Face for Paper {
    fn size(&self) -> (f32, f32) {
        let rows = self.cut.rows.max(self.text.len()) as f32;
        let under = if self.cut.rows > 0 { 1. } else { self.under.len() as f32 } * 18. * self.k;
        ((self.cut.wide * self.k).round(), (TOP * self.k + rows * self.line() + under + 12. * self.k).round())
    }
    fn paint(&self, c: &mut Canvas, r: Rect, k: f32) {
        let t = &self.look.tokens;
        let rad = 14. * k;
        c.relief(&r, rad, &cast(&self.look), k);
        c.fill(&r, rad, t.float.with_alpha(1.));
        let lip: Vec<_> = self.look.relief.raise2.iter().copied().filter(|s| s.inset).collect();
        c.relief(&r, rad, &lip, k);
        c.fill(&Rect::new(r.x + PAD * k, r.y + 14. * k, 3. * k, 9. * k), 99., t.accent);
        if let Some(m) = &self.head {
            c.mask(m, r.x + (PAD + 9.) * k, r.y + 18.5 * k - m.h as f32 / 2., t.ink3);
        }
        for (i, b) in self.cut.buttons.iter().enumerate() {
            let at = self.button(i).moved(r.x, r.y);
            if self.over == Some(i) {
                c.fill(&at, 8. * k, t.raise);
            }
            c.sign(b, at.x + 5. * k, at.y + 5. * k, 16. * k, 1.6 * k, t.ink2, t.accent_ink);
        }
        let mut y = r.y + TOP * k;
        for m in &self.text {
            c.mask(m, r.x + PAD * k, (y + (self.line() - m.h as f32) / 2.).round(), t.ink1);
            y += self.line();
        }
        y = y.max(r.y + TOP * k + self.cut.rows as f32 * self.line());
        for m in &self.under {
            c.mask(m, r.x + PAD * k, (y + (18. * k - m.h as f32) / 2.).round(), t.ink3);
            y += 18. * k;
        }
    }
    fn over(&mut self, p: Option<(f32, f32)>) -> bool {
        let now = p.and_then(|p| self.at(p));
        std::mem::replace(&mut self.over, now) != now
    }
    fn press(&self, p: (f32, f32)) -> Act {
        // (a second click on the words must not put it away)
        self.at(p).map_or(Act::Paint, Act::Button)
    }
    fn pull(&self, _p: (f32, f32)) -> Act {
        Act::Carry
    }
    fn beat(&self) -> Option<u32> {
        Some(self.cut.beat)
    }
    fn tick(&mut self) -> Act {
        if self.told.0.guard().0 == self.seen {
            return Act::Nothing;
        }
        if self.read().gone { Act::Close } else { Act::Paint }
    }
    fn stays(&self) -> Option<Duration> {
        None
    }
}

/// Where one comes up.
pub enum At {
    /// Its upper right corner here.
    Right(i32, i32),
    /// In the middle of the screen around this point, at its lower or upper edge.
    Low((i32, i32)),
    High((i32, i32)),
}

/// Shows one until it is taken away or closed; `on` gets the button that was pressed and says whether it goes.
pub fn show(told: Arc<Told>, cut: Cut, at: At, mut on: impl FnMut(usize) -> bool) {
    let theme = foolmoon_core::Theme::load().unwrap_or_default();
    let p = match at {
        At::Right(x, y) | At::Low((x, y)) | At::High((x, y)) => (x, y),
    };
    let (room, k) = around(p);
    let face = Paper::new(told, cut, theme.choice.resolve(), k);
    let (w, h) = face.size();
    let r = match at {
        At::Right(x, y) => Rect::new(x as f32 - w, y as f32, w, h),
        At::Low(_) => Rect::new(room.mid().0 - w / 2., room.bottom() - h - 26. * k, w, h),
        At::High(_) => Rect::new(room.mid().0 - w / 2., room.y + 54. * k, w, h),
    }
    .within(&room.grow(-8. * k));
    live(Box::new(face), Place::At((r.x as i32, r.y as i32)), k, theme.motion != "full", |a, _| matches!(a, Act::Button(i) if on(*i)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_broken_where_they_fit_and_none_is_lost() {
        let w = |t: &str, n: f32| wrap(t, n, 1., |s| s.chars().count() as f32);
        assert_eq!(w("bir iki üç dört", 7.), ["bir iki", "üç dört"]);
        assert_eq!(w("a\n\nb\n", 9.), ["a", "", "b"]);
        assert_eq!(w("https://uzunadres x", 6.), ["https:", "//uzun", "adres", "x"]);
        assert!(w("  ", 5.).is_empty());
    }

    #[test]
    fn it_grows_with_its_words_unless_it_has_its_lines_and_goes_when_told() {
        let look = foolmoon_core::Choice::default().resolve();
        let cut = Cut { wide: 250., rows: 0, size: 14., buttons: &[CLOSE, TRASH], beat: 200 };
        let t = Told::new(Say { head: "a.test".into(), text: "kısa".into(), ..Default::default() });
        let mut p = Paper::new(t.clone(), cut, look.clone(), 1.);
        let h = p.size().1;
        assert_eq!(p.tick(), Act::Nothing);
        t.say(|s| s.text = "çok daha uzun bir not ".repeat(6));
        assert_eq!(p.tick(), Act::Paint);
        assert!(p.size().1 > h);
        assert_eq!(p.press(p.button(1).mid()), Act::Button(1));
        t.away();
        assert_eq!(p.tick(), Act::Close);
        let c = Paper::new(Told::new(Say::default()), Cut { rows: 2, ..cut }, look, 1.);
        assert!(c.size().1 > 2. * c.line());
    }
}

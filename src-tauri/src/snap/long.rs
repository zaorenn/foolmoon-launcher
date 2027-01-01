//! A picture longer than the screen: a page or a list is scrolled for the user, and what comes up is joined where it overlaps. What
//! stays put meanwhile (a heading, a bar at the foot) is in the picture once. The joining is without a screen, so it can be tried.

use super::over::grab;
use foolmoon_core::paint::Pic;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{GetCursorPos, SetCursorPos};

/// Nothing longer than this: most programs cannot open it, and it is all held in memory at once.
const TALLEST: usize = 24_000;
const LARGEST: usize = 40_000_000;
const STEPS: usize = 120;
const PARTS: usize = 32;

/// One row of a picture in 32 parts, and whether there is anything on it.
#[derive(Clone)]
struct Row([u32; PARTS], bool);

/// The same row, but for a scroll bar or something that moves at its side.
fn same(a: &Row, b: &Row) -> bool {
    a.0.iter().zip(&b.0).filter(|(a, b)| a == b).count() >= PARTS - 3
}
fn rows(p: &Pic) -> Vec<Row> {
    let w = p.w as usize;
    p.px.chunks_exact(w)
        .map(|r| {
            let mut parts = [0u32; PARTS];
            for (i, part) in parts.iter_mut().enumerate() {
                *part = r[i * w / PARTS..(i + 1) * w / PARTS].iter().fold(2_166_136_261, |h: u32, c| (h ^ (c & 0xFF_FFFF)).wrapping_mul(16_777_619).rotate_left(5));
            }
            let body = &r[..w * (PARTS - 3) / PARTS];
            Row(parts, body.iter().any(|c| c & 0xFF_FFFF != body[0] & 0xFF_FFFF))
        })
        .collect()
}

#[derive(Debug, PartialEq)]
pub enum Step {
    /// So many rows came up.
    Moved(usize),
    /// Nothing moved: this is the end.
    End,
    /// Nothing of the last picture is found in this one.
    Lost,
}

pub struct Long {
    w: usize,
    h: usize,
    px: Vec<u32>,
    /// How far down the last picture lies, and the rows of it.
    at: usize,
    last: (Pic, Vec<Row>),
    by: usize,
}
impl Long {
    pub fn new(p: Pic) -> Long {
        let r = rows(&p);
        Long { w: p.w as usize, h: p.h as usize, px: Vec::new(), at: 0, last: (p, r), by: 0 }
    }
    pub fn add(&mut self, p: Pic) -> Step {
        if (p.w as usize, p.h as usize) != (self.w, self.h) {
            return Step::Lost;
        }
        let (h, new, old) = (self.h, rows(&p), &self.last.1);
        let still = old.iter().zip(&new).filter(|(a, b)| same(a, b)).count();
        if still * 100 >= h * 99 {
            return Step::End;
        }
        // what stands at the top and the foot of both is no part of what scrolls
        let top = old.iter().zip(&new).take_while(|(a, b)| same(a, b)).count();
        let foot = old.iter().rev().zip(new.iter().rev()).take_while(|(a, b)| same(a, b)).count();
        let end = h - foot;
        let Some(d) = moved(&old[top..end], &new[top..end], self.by) else { return Step::Lost };
        if self.px.is_empty() {
            self.px.extend_from_slice(&self.last.0.px[..end * self.w]);
        }
        self.at += d;
        // rows that were taken for the foot, being as empty as it, come with the next picture
        let have = (self.px.len() / self.w).saturating_sub(self.at).clamp(top, h);
        if have < end {
            self.px.extend_from_slice(&p.px[have * self.w..end * self.w]);
        }
        self.last = (p, new);
        self.by = d;
        Step::Moved(d)
    }
    pub fn tall(&self) -> usize {
        self.px.len() / self.w
    }
    pub fn done(mut self) -> Pic {
        let have = (self.px.len() / self.w).saturating_sub(self.at).min(self.h);
        self.px.extend_from_slice(&self.last.0.px[have * self.w..]);
        Pic { w: self.w as i32, h: (self.px.len() / self.w) as i32, px: self.px }
    }
}

/// By how many rows `b` is further down than `a`: where nearly all that overlaps is the same. Of several (lines that look alike) the
/// one where the most parts of them are the same (lines may differ in a number only), then the one nearest to the step before.
fn moved(a: &[Row], b: &[Row], before: usize) -> Option<usize> {
    let n = a.len();
    let least = (n / 8).max(12);
    let fits = |d: usize| {
        let (mut ink, mut hit, mut miss, mut parts) = (0, 0, 0, 0);
        for (x, y) in a[d..].iter().zip(b) {
            if x.1 || y.1 {
                ink += 1;
                parts += x.0.iter().zip(&y.0).filter(|(a, b)| a == b).count();
                if same(x, y) { hit += 1 } else { miss += 1 }
                if miss > n / 16 {
                    return None;
                }
            }
        }
        (ink >= 6 && hit * 100 >= ink * 94).then_some(parts * 1000 / ink)
    };
    (1..n.saturating_sub(least)).filter_map(|d| fits(d).map(|s| (d, s))).max_by_key(|(d, s)| (*s, std::cmp::Reverse(if before == 0 { *d } else { d.abs_diff(before) }))).map(|x| x.0)
}

/// Scrolls what lies under `r` to its end and gives the whole of it. The user ends it earlier by moving the mouse. None: it does not scroll.
pub fn run(r: RECT) -> Option<Pic> {
    let (x, y, w, h) = (r.left, r.top, r.right - r.left, r.bottom - r.top);
    let mut from = POINT::default();
    let mid = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
    unsafe {
        let _ = GetCursorPos(&mut from);
        let _ = SetCursorPos(mid.0, mid.1);
    }
    let took = || unsafe {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        (p.x - mid.0).abs() > 12 || (p.y - mid.1).abs() > 12
    };
    std::thread::sleep(Duration::from_millis(150));
    let mut long = Long::new(grab(x, y, w, h)?);
    let (mut notches, mut any) = (1, false);
    for _ in 0..STEPS {
        crate::computer::scroll(notches, 0);
        // a page that glides is waited for
        let t0 = Instant::now();
        let mut p = None;
        while t0.elapsed() < Duration::from_millis(1500) {
            std::thread::sleep(Duration::from_millis(90));
            let now = grab(x, y, w, h)?;
            if p.as_ref() == Some(&now) {
                break;
            }
            p = Some(now);
        }
        match long.add(p?) {
            Step::Moved(d) => {
                any = true;
                // as far at once as still leaves a good overlap
                notches = ((h as usize * 11 / 20) / (d / notches as usize).max(1)).clamp(1, 12) as i32;
            }
            Step::End | Step::Lost => break,
        }
        if long.tall() >= TALLEST.min(LARGEST / w.max(1) as usize) || took() {
            break;
        }
    }
    if !took() {
        unsafe {
            let _ = SetCursorPos(from.x, from.y);
        }
    }
    any.then(|| long.done())
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 320;
    /// A page of lines that all differ, with gaps between them and every fifth of them empty.
    fn page(tall: usize) -> Vec<u32> {
        (0..tall * W).map(|i| {
            let (x, y) = (i % W, i / W);
            let line = y / 20;
            if y % 20 < 12 && line % 5 != 4 && x > 10 && x < 40 + line * 37 % 220 && (x * 7 + line * line * 13 + y % 20 * 3) % 11 < 5 { 0xFF20_2020 } else { 0xFFFF_FFFF }
        }).collect()
    }
    /// What of it is on the screen, with a heading, a foot and a scroll bar.
    fn seen(page: &[u32], at: usize, h: usize) -> Pic {
        let tall = page.len() / W;
        let px = (0..h * W).map(|i| {
            let (x, y) = (i % W, i / W);
            if y < 30 { 0xFF00_0080 + (x / 9 % 2) as u32 } else if y >= h - 24 { 0xFF00_8000 + (x / 5 % 2) as u32 } else if x >= W - 14 {
                if (at * h / tall..(at + h) * h / tall).contains(&y) { 0xFF88_8888 } else { 0xFFDD_DDDD }
            } else { page[(at + y - 30) * W + x] }
        }).collect();
        Pic { w: W as i32, h: h as i32, px }
    }

    #[test]
    fn a_page_is_joined_whole_with_its_heading_and_foot_once() {
        let (all, h) = (page(1800), 400);
        let body = h - 54;
        let mut l = Long::new(seen(&all, 0, h));
        let mut at = 0;
        for d in [53, 190, 200, 200, 117, 200, 200, 200, 200] {
            let d = d.min(1800 - body - at);
            at += d;
            assert_eq!(l.add(seen(&all, at, h)), if d == 0 { Step::End } else { Step::Moved(d) }, "at {at}");
        }
        assert_eq!(at, 1800 - body);
        assert_eq!(l.add(seen(&all, at, h)), Step::End);
        let p = l.done();
        assert_eq!(p.h, 1800 + 54);
        for y in 0..1800 {
            let (a, b) = ((y + 30) * W, y * W);
            assert!(p.px[a..a + W - 14] == all[b..b + W - 14], "row {y}");
        }
        assert_eq!(p.px[(p.h as usize - 1) * W], 0xFF00_8000);
    }

    #[test]
    fn lines_that_differ_in_a_number_only_are_told_apart() {
        // the same five lines over and over, but for a small mark of its own in each
        let all: Vec<u32> = (0..1800 * W).map(|i| {
            let (x, y) = (i % W, i / W);
            let line = y / 20;
            let ink = y % 20 < 12 && if (20..28).contains(&x) { line >> (x - 20) & 1 == 1 } else { x > 40 && x < 100 + line % 5 * 30 && x % 3 == 0 };
            if ink { 0xFF20_2020 } else { 0xFFFF_FFFF }
        }).collect();
        let mut l = Long::new(seen(&all, 0, 400));
        for (at, d) in [(20, 20), (230, 210), (440, 210)] {
            assert_eq!(l.add(seen(&all, at, 400)), Step::Moved(d));
        }
    }

    #[test]
    fn another_page_is_not_joined() {
        let mut l = Long::new(seen(&page(1800), 0, 400));
        let other: Vec<u32> = page(1800).into_iter().rev().collect();
        assert_eq!(l.add(seen(&other, 700, 400)), Step::Lost);
        assert_eq!(l.done().h, 400);
    }

    #[test]
    #[ignore = "scrolls a window of its own on this PC for a moment"]
    fn this_pc() {
        use windows::core::{w, HSTRING};
        use windows::Win32::UI::WindowsAndMessaging::*;
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || unsafe {
            let text: String = (1..=150).map(|n| format!("Line {n}: {}\r\n", "abcdefghij".repeat(n * 7 % 5 + 1))).collect();
            let h = CreateWindowExW(WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, w!("EDIT"), &HSTRING::from(text), WS_POPUP | WS_VISIBLE | WS_VSCROLL | WINDOW_STYLE((ES_MULTILINE | ES_READONLY) as u32), 60, 60, 500, 420, None, None, None, None).unwrap();
            tx.send(h.0 as isize).unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).0 > 0 {
                DispatchMessageW(&m);
            }
        });
        let h = rx.recv().unwrap();
        std::thread::sleep(Duration::from_millis(600));
        let t0 = Instant::now();
        let p = run(RECT { left: 60, top: 60, right: 560, bottom: 480 }).expect("it scrolls");
        eprintln!("{} x {} in {:?}", p.w, p.h, t0.elapsed());
        let text = super::super::shots::words(&p).unwrap();
        unsafe {
            let _ = PostMessageW(Some(windows::Win32::Foundation::HWND(h as _)), WM_QUIT, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(0));
        }
        // (a gap is read into a number now and then)
        let read: String = text.chars().filter(|c| !c.is_whitespace()).collect();
        for n in 1..=150 {
            assert_eq!(read.matches(&format!("Line{n}:a")).count(), 1, "line {n} is there once\n{text}");
        }
    }
}

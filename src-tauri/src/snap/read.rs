//! The words on a picture of the screen, put back in the order a person reads them, so that what
//! cannot be selected where it stands can be selected here. Windows' own text recognition reads
//! them, on this PC.

use crate::computer;
use foolmoon_core::paint::{Pic, Rect};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq)]
pub struct Word {
    pub text: String,
    pub at: Rect,
}

/// What stands on a picture: pieces of text (a paragraph, a column, a button), each in lines.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub words: Vec<Word>,
    /// For every word its line and its piece, both counted through the page.
    place: Vec<(usize, usize)>,
    /// How many of the words, at their end, are QR codes: what they say, where they stand.
    codes: usize,
}

/// Recognition makes the fewest mistakes with screen text made about this much larger. One look at
/// it still misreads a word here and there, and never the same one at every size: several looks
/// vote (reading_score below found these three; more, or light and dark swapped, gained nothing).
const LOOKS: [f32; 3] = [2., 2.5, 3.];
const LONGEST: f32 = 6400.;

type Line = Vec<Word>;

/// Reads a picture. `first` gets what the quickest look saw, so that something can be picked at
/// once; what comes back is what all of them agree on. Once `wanted` says no, the rest is left.
/// Takes a moment: never on a thread that draws.
pub fn read(pic: &Pic, wanted: impl Fn() -> bool + Sync, first: impl Fn(Page) + Sync) -> Result<Page, String> {
    seen(pic, wanted, first).map(|s| s.0)
}
/// What all looks agree on, and what each of them saw alone: for hiding something, one of them is enough.
pub fn read_each(pic: &Pic) -> Result<(Page, Vec<Page>), String> {
    let (all, mut each) = seen(pic, || true, |_| {})?;
    // recognition passes over a line now and then, a row of figures more than others: what looks like one is read by itself
    let g = grey(pic);
    let _com = crate::com::Com::mta();
    let mut more: Vec<Line> = Vec::new();
    for r in unread(&g, &each) {
        for l in [2.5, 3.5].into_iter().filter_map(|k| look(&cut_out(&g, r), k, &|| true).ok()) {
            let l: Vec<Line> = l.into_iter().map(|l| l.into_iter().map(|w| Word { at: Rect::new(w.at.x + (r.0 as f32 - ROOM as f32), w.at.y + (r.1 as f32 - ROOM as f32), w.at.w, w.at.h), ..w }).collect()).collect();
            if more.iter().flatten().all(|m| l.iter().flatten().all(|w| size(&m.at.cut(&w.at)) < 0.15 * size(&w.at))) {
                more.extend(l.iter().cloned());
            }
            each.push(page(l));
        }
    }
    Ok((if more.is_empty() { all } else { all.with_lines(page(more)) }, each))
}

/// So much empty ground is left around a line that is read by itself.
const ROOM: usize = 24;
/// (x, y, width, height) of what looks like a line of text and none of the looks read.
fn unread(g: &Grey, each: &[Page]) -> Vec<(usize, usize, usize, usize)> {
    let mut ink = vec![false; g.w * g.h];
    for y in 0..g.h {
        for x in 1..g.w {
            ink[y * g.w + x] = g.px[y * g.w + x].abs_diff(g.px[y * g.w + x - 1]) > 50;
        }
    }
    for w in each.iter().flat_map(|p| &p.words) {
        let p = 4. + w.at.h * 0.25;
        let (x0, x1) = ((w.at.x - p).max(0.) as usize, ((w.at.right() + p).max(0.) as usize).min(g.w));
        for y in (w.at.y - p).max(0.) as usize..((w.at.bottom() + p).max(0.) as usize).min(g.h) {
            ink[y * g.w + x0.min(x1)..y * g.w + x1].fill(false);
        }
    }
    let full = |y: usize| ink[y * g.w..(y + 1) * g.w].iter().filter(|i| **i).count() >= 4;
    let (mut out, mut y) = (vec![], 0);
    while y < g.h && out.len() < 24 {
        if !full(y) {
            y += 1;
            continue;
        }
        let from = y;
        while y < g.h && (y..(y + 3).min(g.h)).any(full) {
            y += 1;
        }
        let tall = y - from;
        if !(8..=90).contains(&tall) {
            continue;
        }
        // side by side there may be several
        let mut at: Option<(usize, usize, usize)> = None;
        for x in 0..=g.w {
            let n = if x < g.w { (from..y).filter(|y| ink[y * g.w + x]).count() } else { 0 };
            match &mut at {
                Some((a, b, all)) if x == g.w || x - *b > tall * 3 => {
                    if *b - *a >= tall * 2 && *all >= (*b - *a) / 2 {
                        out.push((*a, from, *b - *a + 1, tall));
                    }
                    at = (n > 0).then_some((x, x, n));
                }
                Some((_, b, all)) if n > 0 => {
                    *b = x;
                    *all += n;
                }
                None if n > 0 => at = Some((x, x, n)),
                _ => {}
            }
        }
    }
    out
}
/// That part by itself, on the ground it stands on.
fn cut_out(g: &Grey, (x, y, w, h): (usize, usize, usize, usize)) -> Grey {
    let ground = g.px[y * g.w + x.saturating_sub(3)];
    let (to_w, to_h) = (w + ROOM * 2, h + ROOM * 2);
    let mut px = vec![ground; to_w * to_h];
    for row in 0..h {
        let from = (y + row) * g.w + x;
        let to = (row + ROOM) * to_w + ROOM;
        px[to..to + w].copy_from_slice(&g.px[from..from + w]);
    }
    Grey { w: to_w, h: to_h, px }
}
fn seen(pic: &Pic, wanted: impl Fn() -> bool + Sync, first: impl Fn(Page) + Sync) -> Result<(Page, Vec<Page>), String> {
    let grey = grey(pic);
    let next = AtomicUsize::new(0);
    let looks: Mutex<Vec<Result<Vec<Line>, String>>> = Mutex::new(Vec::new());
    let hands = std::thread::available_parallelism().map_or(2, |n| n.get() / 2).clamp(1, LOOKS.len());
    let signs: Mutex<Vec<Word>> = Mutex::new(Vec::new());
    let seen_codes = || signs.lock().unwrap_or_else(|e| e.into_inner()).clone();
    std::thread::scope(|s| {
        s.spawn(|| {
            let c = codes(&grey, &wanted);
            *signs.lock().unwrap_or_else(|e| e.into_inner()) = c;
        });
        for _ in 0..hands {
            s.spawn(|| {
                let _com = crate::com::Com::mta();
                while let Some(l) = LOOKS.get(next.fetch_add(1, Ordering::Relaxed)).filter(|_| wanted()) {
                    let seen = look(&grey, *l, &wanted);
                    let mut all = looks.lock().unwrap_or_else(|e| e.into_inner());
                    if let (true, Ok(l)) = (all.iter().all(|l| l.is_err()), &seen) {
                        first(page(l.clone()).with(seen_codes()));
                    }
                    all.push(seen);
                }
            });
        }
    });
    let looks = looks.into_inner().unwrap_or_default();
    let why = looks.iter().find_map(|l| l.as_ref().err().cloned());
    let good: Vec<Vec<Line>> = looks.into_iter().flatten().collect();
    let codes = seen_codes();
    if good.is_empty() {
        // a language Windows cannot read does not hide a code
        return if codes.is_empty() { Err(why.unwrap_or_default()) } else { Ok((Page::default().with(codes), vec![])) };
    }
    let each = good.iter().map(|l| page(l.clone())).collect();
    Ok((page(vote(good)).with(codes), each))
}

/// The same with a single look, for finding a picture by its words.
pub fn read_lightly(pic: &Pic) -> Result<Page, String> {
    Ok(page(look(&grey(pic), 2., &|| true)?))
}

fn page(mut lines: Vec<Line>) -> Page {
    for w in lines.iter_mut().flatten() {
        w.text = mended(&w.text);
    }
    Page::new(whole(lines))
}

/// A picture in shades of grey, which is all recognition looks at.
struct Grey {
    w: usize,
    h: usize,
    px: Vec<u8>,
}
fn grey(p: &Pic) -> Grey {
    let px = p.px.iter().map(|c| (((c >> 16 & 255) * 77 + (c >> 8 & 255) * 151 + (c & 255) * 28) >> 8) as u8).collect();
    Grey { w: p.w as usize, h: p.h as usize, px }
}

/// The QR codes on a picture, each as one word that says what the code does. Light on dark is tried when nothing is found.
fn codes(g: &Grey, wanted: &dyn Fn() -> bool) -> Vec<Word> {
    let read = |flip: u8| -> Vec<Word> {
        let mut p = rqrr::PreparedImage::prepare_from_greyscale(g.w, g.h, |x, y| g.px[y * g.w + x] ^ flip);
        p.detect_grids()
            .iter()
            .filter_map(|c| {
                let (_, text) = c.decode().ok()?;
                let r = c.bounds.iter().fold(Rect::default(), |r, p| r.join(&Rect::new(p.x as f32, p.y as f32, 1., 1.)));
                (!text.trim().is_empty()).then(|| Word { text: plain(text.trim()), at: r })
            })
            .collect()
    };
    if g.w < 21 || g.h < 21 || !wanted() {
        return vec![];
    }
    let found = read(0);
    if found.is_empty() && wanted() { read(255) } else { found }
}

/// What the codes on a picture say.
pub fn code_words(pic: &Pic) -> Vec<String> {
    codes(&grey(pic), &|| true).into_iter().map(|w| w.text).collect()
}

/// What a code says, as a person reads it: the one of a Wi-Fi is its name and its password.
fn plain(code: &str) -> String {
    let Some(body) = code.strip_prefix("WIFI:") else { return code.into() };
    let (mut parts, mut cur, mut kept) = (Vec::new(), String::new(), false);
    for c in body.chars() {
        match c {
            _ if std::mem::take(&mut kept) => cur.push(c),
            '\\' => kept = true,
            ';' => parts.push(std::mem::take(&mut cur)),
            _ => cur.push(c),
        }
    }
    let of = |k: &str| parts.iter().find_map(|p| p.strip_prefix(k)).filter(|v| !v.is_empty());
    let Some(name) = of("S:") else { return code.into() };
    match of("P:") {
        Some(p) => format!("Wi-Fi: {name}\n{p}"),
        None => format!("Wi-Fi: {name}"),
    }
}

/// Which four pixels make one of the larger picture, and how much of each (of 256), so that letters
/// stay sharp when they grow.
fn shares(from: usize, to: usize) -> Vec<(usize, [i32; 4])> {
    let k = from as f32 / to as f32;
    (0..to)
        .map(|i| {
            let x = (i as f32 + 0.5) * k - 0.5;
            let (n, t) = (x.floor(), x - x.floor());
            let (t2, t3) = (t * t, t * t * t);
            let f = [-0.5 * t3 + t2 - 0.5 * t, 1.5 * t3 - 2.5 * t2 + 1., -1.5 * t3 + 2. * t2 + 0.5 * t, 0.5 * t3 - 0.5 * t2];
            let mut s = f.map(|v| (v * 256.).round() as i32);
            s[1] += 256 - s.iter().sum::<i32>();
            ((n + 1.) as usize, s)
        })
        .collect()
}

fn look(g: &Grey, grown: f32, wanted: &dyn Fn() -> bool) -> Result<Vec<Line>, String> {
    if g.w < 8 || g.h < 8 {
        return Ok(vec![]);
    }
    let most = LONGEST.min(computer::ocr_limit() as f32);
    let k = (most / g.w.max(g.h) as f32).min(grown);
    let (w, h) = (((g.w as f32 * k) as usize).max(40), ((g.h as f32 * k) as usize).max(40));
    let (across, down) = (shares(g.w, w), shares(g.h, h));
    // the four rows the next one is made of, each already as wide as it will be
    let mut rows: [(usize, Vec<i16>); 4] = std::array::from_fn(|_| (usize::MAX, vec![0; w]));
    let mut edge = vec![0u8; g.w + 4];
    let lines = computer::ocr_grey(w as u32, h as u32, |y, out| {
        if y % 64 == 0 && !wanted() {
            return false;
        }
        let (n, part) = &down[y];
        for i in 0..4 {
            let src = (n + i).saturating_sub(2).min(g.h - 1);
            let held = &mut rows[(n + i) % 4];
            if held.0 == n + i {
                continue;
            }
            held.0 = n + i;
            let line = &g.px[src * g.w..(src + 1) * g.w];
            // one more pixel before and two after, so that the rim needs no care
            edge[0] = line[0];
            edge[1] = line[0];
            edge[2..g.w + 2].copy_from_slice(line);
            edge[g.w + 2..].fill(line[g.w - 1]);
            for (o, (n, s)) in held.1.iter_mut().zip(&across) {
                let p = &edge[*n..n + 4];
                *o = (p.iter().zip(s).map(|(p, s)| *p as i32 * s).sum::<i32>() >> 4) as i16;
            }
        }
        let r: [&[i16]; 4] = std::array::from_fn(|i| &rows[(n + i) % 4].1[..w]);
        for (x, o) in out.iter_mut().enumerate() {
            let v = (0..4).map(|i| r[i][x] as i32 * part[i]).sum::<i32>() >> 12;
            *o = v.clamp(0, 255) as u8;
        }
        true
    })?;
    let (kx, ky) = (w as f32 / g.w as f32, h as f32 / g.h as f32);
    let word = |w: computer::Word| {
        let (w_, h) = (w.w as f32 / kx, w.h as f32 / ky);
        Word { text: w.text, at: Rect::new(w.x as f32 / kx - w_ / 2., w.y as f32 / ky - h / 2., w_, h) }
    };
    Ok(lines.into_iter().map(|l| l.into_iter().map(word).collect()).collect())
}

fn size(r: &Rect) -> f32 {
    r.w.max(0.) * r.h.max(0.)
}
/// Two looks at the same word.
fn same(a: &Rect, b: &Rect) -> bool {
    size(&a.cut(b)) > 0.55 * size(a).max(size(b))
}

/// One reading out of several: the one the others agree with most, with the words most of them
/// read differently changed, and those it missed and two others have put in.
fn vote(mut all: Vec<Vec<Line>>) -> Vec<Line> {
    let agree = |i: usize| -> usize {
        let others = || all.iter().enumerate().filter(|(j, _)| *j != i).flat_map(|(_, l)| l.iter().flatten());
        all[i].iter().flatten().map(|w| others().filter(|o| o.text == w.text && same(&o.at, &w.at)).count()).sum()
    };
    let best = (0..all.len()).max_by_key(|&i| (agree(i), all.len() - i)).unwrap_or(0);
    let mut base = all.swap_remove(best);
    for w in base.iter_mut().flatten() {
        let mut said: Vec<(&str, usize)> = vec![(&w.text, 1)];
        for o in all.iter().flat_map(|l| l.iter().flatten()).filter(|o| same(&o.at, &w.at)) {
            match said.iter_mut().find(|s| s.0 == o.text) {
                Some(s) => s.1 += 1,
                None => said.push((&o.text, 1)),
            }
        }
        let most = said.iter().map(|s| s.1).max().unwrap_or(1);
        let text = said.iter().find(|s| s.1 == most).map(|s| s.0.to_string());
        w.text = text.unwrap_or_default();
    }
    let mut missed: Vec<Word> = Vec::new();
    for (i, l) in all.iter().enumerate() {
        for w in l.iter().flatten() {
            let free = |r: &Rect| size(&r.cut(&w.at)) < 0.15 * size(&w.at);
            let seen = || all.iter().enumerate().any(|(j, o)| j != i && o.iter().flatten().any(|o| same(&o.at, &w.at)));
            if base.iter().flatten().all(|b| free(&b.at)) && missed.iter().all(|b| free(&b.at)) && seen() {
                missed.push(w.clone());
            }
        }
    }
    base.extend(missed.into_iter().map(|w| vec![w]));
    base
}

/// Pieces of one line that came apart go back together.
fn whole(mut lines: Vec<Line>) -> Vec<Line> {
    lines.retain(|l| !l.is_empty());
    lines.sort_by(|a, b| a[0].at.x.total_cmp(&b[0].at.x));
    let mut out: Vec<Line> = Vec::new();
    for l in lines {
        let a = around(&l);
        let fits = out.iter_mut().find(|o| {
            let e = &o[o.len() - 1].at;
            let (low, high) = (e.h.min(a.h), e.h.max(a.h));
            let gap = a.x - e.right();
            high < low * 1.8 && (e.mid().1 - a.mid().1).abs() < low * 0.35 && gap > -0.4 * low && gap < 1.5 * low
        });
        match fits {
            Some(o) => o.extend(l),
            None => out.push(l),
        }
    }
    out
}

/// What recognition gets wrong in things only computers write: "ox80070005;", "C:XUsersXme".
fn mended(s: &str) -> String {
    let b = s.as_bytes();
    let code = s.trim_end_matches([';', ',', '.', ')', ':']);
    if code.len() > 3 && matches!(b[0], b'o' | b'O' | b'0') && b[1] == b'x' && code[2..].bytes().all(|c| c.is_ascii_hexdigit() || c == b'o' || c == b'O') {
        return format!("0x{}{}", code[2..].replace(['o', 'O'], "0"), &s[code.len()..]);
    }
    // a path: the strokes between its names are taken for an X
    if b.len() > 3 && b[0].is_ascii_uppercase() && b[1] == b':' && matches!(b[2], b'X' | b'\\') && b[3].is_ascii_alphanumeric() {
        let mut out = format!("{}:\\", &s[..1]);
        let rest: Vec<char> = s[3..].chars().collect();
        for (i, &c) in rest.iter().enumerate() {
            let parts = c == 'X' && i > 0 && (rest[i - 1].is_lowercase() || rest[i - 1].is_ascii_digit()) && rest.get(i + 1).is_some_and(|n| n.is_alphanumeric());
            out.push(if parts { '\\' } else { c });
        }
        return out;
    }
    s.into()
}

/// Written without spaces between the words.
fn joined(c: char) -> bool {
    matches!(c as u32, 0x3040..=0x30FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0xFF00..=0xFF60 | 0x3000..=0x303F)
}

impl Page {
    pub fn new(lines: Vec<Vec<Word>>) -> Page {
        // two columns side by side come as one line: a wide gap parts them
        let mut rows: Vec<(Rect, Vec<Word>)> = Vec::new();
        for line in lines {
            let tall = line.iter().map(|w| w.at.h).fold(0., f32::max);
            let mut cur: Vec<Word> = Vec::new();
            for w in line {
                if cur.last().is_some_and(|l| w.at.x - l.at.right() > tall * 2.) {
                    rows.push((around(&cur), std::mem::take(&mut cur)));
                }
                cur.push(w);
            }
            if !cur.is_empty() {
                rows.push((around(&cur), cur));
            }
        }
        rows.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        // a line belongs to the piece it stands right under, in letters of about the same size
        let mut pieces: Vec<(Rect, Vec<usize>)> = Vec::new();
        for (i, (r, _)) in rows.iter().enumerate() {
            let under = |p: &(Rect, Vec<usize>)| {
                let last = &rows[p.1[p.1.len() - 1]].0;
                let (gap, like) = (r.y - last.bottom(), r.h / last.h.max(1.));
                let over = r.right().min(last.right()) - r.x.max(last.x);
                gap > -0.5 * r.h && gap < 1.1 * r.h.min(last.h) && (0.6..1.65).contains(&like) && over > 0.
            };
            match pieces.iter_mut().filter(|p| under(p)).min_by(|a, b| (a.0.x - r.x).abs().total_cmp(&(b.0.x - r.x).abs())) {
                Some(p) => {
                    p.0 = p.0.join(r);
                    p.1.push(i);
                }
                None => pieces.push((*r, vec![i])),
            }
        }
        let mut page = Page::default();
        let mut n = 0;
        for (b, p) in in_order(&pieces.iter().map(|p| p.0).collect::<Vec<_>>()).into_iter().enumerate() {
            for &i in &pieces[p].1 {
                for w in std::mem::take(&mut rows[i].1) {
                    page.words.push(w);
                    page.place.push((n, b));
                }
                n += 1;
            }
        }
        page
    }

    /// The same page with the codes on it. What was read out of a code's own squares goes.
    /// The lines of another reading of the same picture, after its own.
    fn with_lines(mut self, more: Page) -> Page {
        let at = self.words.len() - self.codes;
        let (l, p) = self.place.iter().fold((0, 0), |a, p| (a.0.max(p.0 + 1), a.1.max(p.1 + 1)));
        self.words.splice(at..at, more.words);
        self.place.splice(at..at, more.place.into_iter().map(|x| (x.0 + l, x.1 + p)));
        self
    }
    pub fn with(mut self, codes: Vec<Word>) -> Page {
        if codes.is_empty() {
            return self;
        }
        let keep: Vec<bool> = self.words.iter().map(|w| { let (x, y) = w.at.mid(); !codes.iter().any(|c| c.at.holds(x, y)) }).collect();
        let mut k = keep.iter();
        self.words.retain(|_| *k.next().unwrap());
        let mut k = keep.iter();
        self.place.retain(|_| *k.next().unwrap());
        self.codes = codes.len();
        for c in codes {
            let (line, piece) = self.place.last().map_or((0, 0), |p| (p.0 + 1, p.1 + 1));
            let piece = self.place.iter().map(|p| p.1 + 1).max().unwrap_or(piece);
            self.words.push(c);
            self.place.push((line, piece));
        }
        self
    }
    pub fn is_code(&self, i: usize) -> bool {
        i + self.codes >= self.words.len()
    }

    pub fn is_empty(&self) -> bool {
        self.words.is_empty()
    }
    #[cfg(test)]
    pub fn lines(&self) -> usize {
        self.place.last().map_or(0, |p| p.0 + 1)
    }

    /// The word under a point, or within `reach` of it.
    pub fn under(&self, x: f32, y: f32, reach: f32) -> Option<usize> {
        (0..self.words.len()).map(|i| (i, off(&self.words[i].at, x, y))).filter(|(_, d)| *d <= reach).min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
    }
    /// Where a selection that started at word `from` ends when the pointer is here: the line it is
    /// level with, in the piece it is nearest to, then the word nearest along it.
    pub fn toward(&self, x: f32, y: f32, from: usize) -> usize {
        let home = self.place[from].1;
        let far = |i: usize| {
            let r = &self.words[i].at;
            let (dx, dy) = (beside(r.x, r.right(), x), beside(r.y, r.bottom(), y));
            // past the end of a line is still that line; another piece has to be really nearer
            dy * 3. + dx * if self.place[i].1 == home { 0.35 } else { 1.2 }
        };
        (0..self.words.len()).min_by(|&a, &b| far(a).total_cmp(&far(b))).unwrap_or(from)
    }
    /// The words whose middle is inside a box drawn around them.
    pub fn inside(&self, r: &Rect) -> Vec<usize> {
        (0..self.words.len()).filter(|&i| { let (x, y) = self.words[i].at.mid(); r.holds(x, y) }).collect()
    }
    pub fn line_of(&self, i: usize) -> Vec<usize> {
        (0..self.words.len()).filter(|&j| self.place[j].0 == self.place[i].0).collect()
    }
    pub fn piece_of(&self, i: usize) -> Vec<usize> {
        (0..self.words.len()).filter(|&j| self.place[j].1 == self.place[i].1).collect()
    }

    /// What was picked as text: a line is a line, an empty one parts two pieces. `flow` puts the
    /// lines of a piece back into one, as it was written before the window was too narrow for it.
    pub fn text(&self, picked: &[usize], flow: bool) -> String {
        let mut out = String::new();
        let mut last: Option<usize> = None;
        for &i in picked {
            let w = &self.words[i].text;
            if let Some(l) = last {
                let (a, b) = (self.place[l], self.place[i]);
                let glued = out.chars().last().is_some_and(joined) && w.chars().next().is_some_and(joined);
                if a.1 != b.1 {
                    out.push_str(if flow { "\n" } else { "\n\n" });
                } else if a.0 != b.0 && !flow {
                    out.push('\n');
                } else if a.0 != b.0 && out.ends_with('-') && out.len() > 1 && w.chars().next().is_some_and(char::is_lowercase) {
                    out.pop(); // a word broken at the end of the line
                } else if !glued {
                    out.push(' ');
                }
            }
            out.push_str(w);
            last = Some(i);
        }
        out
    }
    /// One box for each line of what was picked.
    pub fn boxes(&self, picked: &[usize]) -> Vec<Rect> {
        let mut out: Vec<(usize, Rect)> = Vec::new();
        for &i in picked {
            let (l, r) = (self.place[i].0, self.words[i].at);
            match out.last_mut() {
                Some((n, b)) if *n == l => *b = b.join(&r),
                _ => out.push((l, r)),
            }
        }
        out.into_iter().map(|b| b.1).collect()
    }
}

fn around(words: &[Word]) -> Rect {
    words.iter().fold(Rect::default(), |r, w| r.join(&w.at))
}
fn beside(a: f32, b: f32, v: f32) -> f32 {
    (a - v).max(v - b).max(0.)
}
fn off(r: &Rect, x: f32, y: f32) -> f32 {
    beside(r.x, r.right(), x).hypot(beside(r.y, r.bottom(), y))
}

/// Pieces as they are read: what stands beside another is read from the left, everything else
/// from the top.
fn in_order(r: &[Rect]) -> Vec<usize> {
    let before = |a: &Rect, b: &Rect| {
        let level = a.bottom().min(b.bottom()) - a.y.max(b.y);
        if level > 0.5 * a.h.min(b.h) { a.x < b.x } else { a.y < b.y }
    };
    let mut left: Vec<usize> = (0..r.len()).collect();
    let mut out = Vec::with_capacity(r.len());
    while !left.is_empty() {
        // the one with the fewest still waiting to be read before it; the topmost of those
        let k = (0..left.len())
            .min_by_key(|&k| (left.iter().filter(|&&j| j != left[k] && before(&r[j], &r[left[k]])).count(), r[left[k]].y as i32))
            .unwrap_or(0);
        out.push(left.swap_remove(k));
    }
    out
}

/// Where a piece of text leads: a web address or a mail address in it, ready to be opened.
pub fn link(text: &str) -> Option<String> {
    let ends = ["com", "org", "net", "io", "dev", "app", "tr", "de", "uk", "eu", "gov", "edu", "me", "tv", "gg", "ai", "co", "info", "xyz", "fr", "nl"];
    let mut words = text.split_whitespace();
    let found = words.find_map(|w| {
        let w = w.trim_matches(|c: char| "()[]{}<>\"'“”‘’,;:!?".contains(c)).trim_end_matches('.');
        let low = w.to_lowercase();
        if low.starts_with("https://") || low.starts_with("http://") {
            return (low.len() > 10).then(|| w.to_string());
        }
        let host = low.split(['/', '?', '#']).next().unwrap_or("");
        if let Some((who, at)) = host.split_once('@') {
            let fine = !who.is_empty() && at.contains('.') && !at.starts_with('.') && at.chars().all(|c| c.is_ascii_alphanumeric() || ".-".contains(c));
            return fine.then(|| format!("mailto:{w}"));
        }
        let parts: Vec<&str> = host.split('.').collect();
        let named = parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
        (parts.len() > 1 && named && (parts[0] == "www" || ends.contains(parts.last()?))).then(|| format!("https://{w}"))
    });
    found.filter(|f| f.len() < 2000)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A code drawn on a white square, `dot` pixels for each of its squares.
    fn drawn(text: &str, dot: usize, ink: u32, paper: u32) -> Pic {
        let q = qrcode::QrCode::new(text).unwrap();
        let (n, c) = (q.width(), q.to_colors());
        let size = (n + 8) * dot;
        let mut p = Pic::new(size as i32 + 200, size as i32 + 60);
        p.px.fill(0xFF20_2020);
        for y in 0..size {
            for x in 0..size {
                let (i, j) = ((x / dot).wrapping_sub(4), (y / dot).wrapping_sub(4));
                let on = i < n && j < n && c[j * n + i] == qrcode::Color::Dark;
                p.px[(y + 30) * p.w as usize + x + 100] = if on { ink } else { paper };
            }
        }
        p
    }

    #[test]
    fn codes_on_the_screen_are_read_where_they_stand() {
        for (dot, ink, paper) in [(3, 0xFF00_0000, 0xFFFF_FFFF), (6, 0xFF40_1010, 0xFFEE_EEEE), (5, 0xFFFF_FFFF, 0xFF10_1010)] {
            let l = codes(&grey(&drawn("https://example.org/masa?x=1", dot, ink, paper)), &|| true);
            assert_eq!(l.len(), 1, "{dot} {ink:x}");
            assert_eq!(l[0].text, "https://example.org/masa?x=1");
            assert!((l[0].at.x - (100 + 4 * dot) as f32).abs() < dot as f32 * 1.5 && l[0].at.w > 20. * dot as f32, "{:?}", l[0].at);
        }
    }

    /// How long looking for codes takes on the screens as they are.
    #[test]
    #[ignore]
    fn codes_on_this_screen() {
        for (m, ..) in super::super::over::monitors() {
            let g = grey(&super::super::over::grab(m.left, m.top, m.right - m.left, m.bottom - m.top).unwrap());
            let t0 = std::time::Instant::now();
            let n = codes(&g, &|| true).len();
            println!("{}x{}: {n} codes, {} ms", g.w, g.h, t0.elapsed().as_millis());
        }
    }

    #[test]
    fn what_was_read_out_of_a_codes_squares_goes() {
        let w = |t: &str, x: f32| Word { text: t.into(), at: Rect::new(x, 10., 20., 10.) };
        let p = Page::new(vec![vec![w("Menu", 0.), w("ooE", 100.)]]).with(vec![Word { text: "https://kafe.example/menu".into(), at: Rect::new(90., 0., 60., 60.) }]);
        assert_eq!(p.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(), ["Menu", "https://kafe.example/menu"]);
        assert!(!p.is_code(0) && p.is_code(1));
        assert_eq!(p.piece_of(1), [1]);
        assert_eq!(link(&p.text(&[1], false)).as_deref(), Some("https://kafe.example/menu"));
    }

    #[test]
    fn a_wifi_code_is_its_name_and_password() {
        assert_eq!(plain(r"WIFI:T:WPA;S:Kafe\;Bir;P:a\:b\\c;H:false;;"), "Wi-Fi: Kafe;Bir\na:b\\c");
        assert_eq!(plain("WIFI:S:Açık;T:nopass;;"), "Wi-Fi: Açık");
        assert_eq!(plain("WIFI:?"), "WIFI:?");
        assert_eq!(plain("tel:112"), "tel:112");
    }

    /// Words set out like type: each letter 10 wide, 20 high.
    fn line(x: f32, y: f32, text: &str) -> Vec<Word> {
        let mut at = x;
        text.split(' ').map(|w| {
            let width = w.chars().count() as f32 * 10.;
            let r = Rect::new(at, y, width, 20.);
            at += width + 8.;
            Word { text: w.into(), at: r }
        }).collect()
    }
    fn all(p: &Page) -> Vec<usize> {
        (0..p.words.len()).collect()
    }

    #[test]
    fn growing_keeps_what_is_flat_flat_and_what_is_sharp_in_place() {
        for (a, b) in [(10, 25), (7, 14), (100, 150), (5, 5)] {
            let s = shares(a, b);
            assert_eq!(s.len(), b);
            assert!(s.iter().all(|(n, p)| p.iter().sum::<i32>() == 256 && *n <= a));
        }
        // the same size comes out untouched
        assert!(shares(5, 5).iter().enumerate().all(|(i, (n, p))| *n == i + 1 && *p == [0, 256, 0, 0]));
    }

    #[test]
    fn several_looks_make_one_reading() {
        let one = |t: &str| vec![line(0., 0., t)];
        let mut first = one("error: 386 passed");
        first.push(line(0., 40., "hint:"));
        let mut more = one("error: 306 passed");
        more.push(line(0., 40., "hint: ox80070005"));
        let v = vote(vec![first, more.clone(), more, one("errar: 306 passed")]);
        let p = Page::new(whole(v));
        assert_eq!(p.text(&all(&p), false), "error: 306 passed\nhint: ox80070005");
        // a word only one of them saw is not believed
        let v = vote(vec![one("a word"), one("a word"), vec![line(0., 0., "a word"), line(300., 90., "dirt")]]);
        assert_eq!(v.iter().flatten().count(), 2);
    }

    #[test]
    fn a_line_that_came_apart_is_one_again_and_columns_are_not() {
        let w = whole(vec![line(200., 1., "ignored"), line(0., 0., "passed; 0 failed; 12"), line(0., 30., "next"), line(400., 0., "far")]);
        assert_eq!(w.iter().map(|l| l.len()).collect::<Vec<_>>(), [5, 1, 1]);
        let w = whole(vec![line(0., 0., "12"), line(28., 1., "ignored"), line(0., 30., "next")]);
        assert_eq!(w.iter().map(|l| l.len()).collect::<Vec<_>>(), [2, 1]);
    }

    #[test]
    fn what_only_computers_write_is_mended() {
        assert_eq!(["ox80070005;", "OxFFo0", "C:Xproje»", "oxen", "C:", "X:XyX", "C:\\UsersXmeXreport_2026.pdf", "MaxX"].map(mended), ["0x80070005;", "0xFF00", "C:\\proje»", "oxen", "C:", "X:\\yX", "C:\\Users\\me\\report_2026.pdf", "MaxX"]);
    }

    #[test]
    fn columns_are_read_one_after_the_other() {
        // recognition hands two columns over as one line each
        let mut a = line(0., 0., "left one");
        a.extend(line(400., 2., "right one"));
        let mut b = line(0., 26., "left two");
        b.extend(line(400., 28., "right two"));
        let p = Page::new(vec![a, b, line(0., 120., "below both")]);
        assert_eq!(p.text(&all(&p), false), "left one\nleft two\n\nright one\nright two\n\nbelow both");
        assert_eq!(p.lines(), 5);
        // a selection dragged down the left column stays in it
        let from = p.under(10., 8., 4.).unwrap();
        let to = p.toward(150., 36., from);
        assert_eq!(p.text(&(from..=to).collect::<Vec<_>>(), false), "left one\nleft two");
        // past the end of a line is its last word
        assert_eq!(p.words[p.toward(300., 8., from)].text, "one");
    }

    #[test]
    fn lines_go_back_into_one() {
        let p = Page::new(vec![line(0., 0., "A para- "), line(0., 24., "graph of"), line(0., 48., "three lines")]);
        let p2 = Page::new(vec![line(0., 0., "A para-"), line(0., 24., "graph of"), line(0., 48., "three lines")]);
        assert_eq!(p2.text(&all(&p2), true), "A paragraph of three lines");
        assert_eq!(p2.text(&all(&p2), false), "A para-\ngraph of\nthree lines");
        assert_eq!(p.lines(), 3);
        assert_eq!(p2.boxes(&all(&p2)).len(), 3);
        // Japanese has no spaces to put back
        let j = Page::new(vec![vec![Word { text: "月".into(), at: Rect::new(0., 0., 20., 20.) }, Word { text: "石".into(), at: Rect::new(22., 0., 20., 20.) }]]);
        assert_eq!(j.text(&all(&j), false), "月石");
    }

    #[test]
    fn a_box_takes_what_is_inside_it_and_two_clicks_a_line() {
        let p = Page::new(vec![line(0., 0., "one two three"), line(0., 100., "four five")]);
        let words = |v: Vec<usize>| v.iter().map(|&i| p.words[i].text.clone()).collect::<Vec<_>>();
        assert_eq!(words(p.inside(&Rect::new(30., -5., 120., 40.))), ["two", "three"]);
        assert_eq!(words(p.line_of(0)), ["one", "two", "three"]);
        assert_eq!(p.under(500., 500., 10.), None);
        assert!(Page::new(vec![]).is_empty());
    }

    #[test]
    fn an_address_is_found_in_what_was_picked() {
        assert_eq!(link("see https://foolmoon.dev/a?b=1, please").as_deref(), Some("https://foolmoon.dev/a?b=1"));
        assert_eq!(link("(github.com/zaorenn)").as_deref(), Some("https://github.com/zaorenn"));
        assert_eq!(link("Write to me@example.org.").as_deref(), Some("mailto:me@example.org"));
        assert_eq!(link("version 1.2.3 of setup.exe, e.g. this").as_deref(), None);
    }

    /// How well the looks read screens whose words are known; to choose LOOKS by.
    /// node scripts/ocr-screens.mjs <folder>; FOOLMOON_OCR=<folder> cargo test --release reading_score -- --ignored --nocapture
    #[test]
    #[ignore]
    fn reading_score() {
        let Ok(dir) = std::env::var("FOOLMOON_OCR") else { return };
        let right: Vec<String> = std::fs::read_to_string(format!("{dir}/ocr.txt")).unwrap().split_whitespace().map(String::from).collect();
        let pics: Vec<(String, Grey)> = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "png")).map(|e| (e.file_name().to_string_lossy().into_owned(), grey(&super::super::shots::load(&e.path()).unwrap()))).collect();
        // the share of the words that came out exactly right
        let score = |p: &Page| {
            let mut got: Vec<&str> = p.words.iter().map(|w| w.text.as_str()).collect();
            right.iter().filter(|r| got.iter().position(|g| g == r).map(|i| got.swap_remove(i)).is_some()).count() as f32 / right.len() as f32
        };
        let all = [1.5f32, 1.75, 2., 2.25, 2.5, 2.75, 3., 3.5];
        let seen: Vec<Vec<Vec<Line>>> = pics.iter().map(|p| all.iter().map(|l| look(&p.1, *l, &|| true).unwrap()).collect()).collect();
        for (i, l) in all.iter().enumerate() {
            let s: f32 = seen.iter().map(|p| score(&page(p[i].clone()))).sum::<f32>() / pics.len() as f32;
            println!("{l:?}: {:.1} %", s * 100.);
        }
        let of = |set: &[usize]| seen.iter().map(|p| score(&page(vote(set.iter().map(|&i| p[i].clone()).collect())))).sum::<f32>() / pics.len() as f32;
        let mut sets: Vec<(f32, Vec<usize>)> = Vec::new();
        for m in 1u32..1 << all.len() {
            if matches!(m.count_ones(), 3 | 5) {
                let set: Vec<usize> = (0..all.len()).filter(|i| m & 1 << i != 0).collect();
                sets.push((of(&set), set));
            }
        }
        sets.sort_by(|a, b| b.0.total_cmp(&a.0));
        for n in [3, 5] {
            for (s, set) in sets.iter().filter(|s| s.1.len() == n).take(4) {
                println!("{:.1} % {:?}", s * 100., set.iter().map(|&i| all[i]).collect::<Vec<_>>());
            }
        }
        for p in &pics {
            let read = page(vote(LOOKS.iter().map(|l| look(&p.1, *l, &|| true).unwrap()).collect()));
            println!("{}: {:.1} %", p.0, score(&read) * 100.);
        }
    }
}

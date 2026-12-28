//! `words.bin`: the jobs and their parts, and how a sentence is cut into the pieces of words the model knows.

use crate::{Labels, Own};
use std::collections::HashMap;

pub struct Bytes<'a>(pub &'a [u8]);
impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if n > self.0.len() {
            return Err("words.bin is cut short".into());
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Ok(a)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u32(&mut self) -> Result<u32, String> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    fn size(&mut self, most: usize) -> Result<usize, String> {
        match self.u32()? as usize {
            n if n <= most => Ok(n),
            n => Err(format!("{n} in words.bin cannot be right")),
        }
    }
    fn f32(&mut self) -> Result<f32, String> {
        self.u32().map(f32::from_bits)
    }
    fn text(&mut self) -> Result<String, String> {
        let n = self.u8()? as usize;
        String::from_utf8(self.take(n)?.to_vec()).map_err(|_| "a name in words.bin is no text".into())
    }
}

pub struct Head {
    pub layers: usize,
    pub dim: usize,
    pub heads: usize,
    pub mid: usize,
    pub pieces: usize,
    pub every: usize,
    pub window: usize,
    pub look_heads: usize,
    pub slots: usize,
    pub limit: usize,
    pub theta: [f32; 2],
    pub line: f32,
    pub danger_line: f32,
    pub bias: f32,
}
impl Head {
    pub fn read(r: &mut Bytes) -> Result<Head, String> {
        if r.take(4)? != b"LUNA" {
            return Err("words.bin is not of a model".into());
        }
        let engine = r.u32()?;
        if engine != crate::ENGINE {
            return Err(format!("made for engine {engine}, this is {}", crate::ENGINE));
        }
        let h = Head {
            layers: r.size(64)?,
            dim: r.size(4096)?,
            heads: r.size(64)?,
            mid: r.size(16384)?,
            pieces: r.size(1_000_000)?,
            every: r.size(64)?,
            window: r.size(4096)?,
            look_heads: r.size(64)?,
            slots: r.size(8)?,
            limit: r.size(512)?,
            theta: [r.f32()?, r.f32()?],
            line: r.f32()?,
            danger_line: r.f32()?,
            bias: r.f32()?,
        };
        let shares = |k: usize| k > 0 && h.dim % k == 0 && h.dim / k % 2 == 0;
        let lines = |l: f32| l > 0.0 && l < 1.0;
        if h.dim == 0 || !shares(h.heads) || !shares(h.look_heads) || h.mid == 0 || h.every == 0 || h.slots == 0 || h.limit < 8 || !lines(h.line) || !lines(h.danger_line) || h.theta.iter().any(|t| t.is_nan() || *t < 1.0) {
            return Err("the sizes in words.bin do not fit together".into());
        }
        Ok(h)
    }
}

pub fn labels(r: &mut Bytes, _: &Head) -> Result<Labels, String> {
    let n = r.size(1000)?;
    let parts = (0..n).map(|_| r.text()).collect::<Result<Vec<_>, _>>()?;
    let n = r.size(5000)?;
    let (mut classes, mut own, mut danger) = (Vec::new(), Vec::new(), Vec::new());
    for _ in 0..n {
        classes.push(r.text()?);
        danger.push(r.u8()? == 1);
        let k = r.u8()?;
        if k > 0 && parts.is_empty() {
            return Err("words.bin gives a job a part when there are none".into());
        }
        own.push((0..k).map(|_| Ok(Own { part: r.size(parts.len().saturating_sub(1))?, kind: r.text()?, must: r.u8()? == 1 })).collect::<Result<Vec<_>, String>>()?);
    }
    // the first one is: nothing is asked for
    if classes.first().map(String::as_str) != Some("none") {
        return Err("the list of jobs does not begin as it should".into());
    }
    Ok(Labels { classes, parts, own, danger })
}

/// A piece of a word: which one, and which letters of the sentence it covers (the space before a word belongs to its first piece).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub id: u32,
    pub from: usize,
    pub to: usize,
}

pub struct Words {
    pub start: u32,
    pub end: u32,
    letters: HashMap<char, u32>,
    bytes: Vec<u32>,
    /// Two pieces that are one when they stand side by side: which come first, and what they become.
    join: HashMap<(u32, u32), (u32, u32)>,
}
impl Words {
    pub fn read(r: &mut Bytes, pieces: usize) -> Result<Words, String> {
        let known = |id: u32| if (id as usize) < pieces { Ok(id) } else { Err("a piece in words.bin is not there".to_string()) };
        let (start, end) = (known(r.u32()?)?, known(r.u32()?)?);
        let bytes = (0..256).map(|_| known(r.u32()?)).collect::<Result<_, _>>()?;
        let n = r.size(200_000)?;
        let letters = (0..n).map(|_| Ok((char::from_u32(r.u32()?).ok_or("a letter in words.bin is none")?, known(r.u32()?)?))).collect::<Result<_, String>>()?;
        let n = r.size(4_000_000)?;
        let mut join = HashMap::with_capacity(n);
        for i in 0..n {
            let (a, b, to) = (r.u32()?, r.u32()?, known(r.u32()?)?);
            join.entry((a, b)).or_insert((i as u32, to));
        }
        Ok(Words { start, end, letters, bytes, join })
    }

    /// `say` in pieces, word by word: the pair that comes first in the list is joined until none is left.
    pub fn cut(&self, say: &[char]) -> Vec<Piece> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < say.len() {
            // a word with the space before it; the first one has none in the sentence, but is cut as if it had
            let from = i;
            i += usize::from(say[i] == ' ');
            let mut w = Vec::new();
            self.letter('▁', from, i, &mut w);
            while i < say.len() && say[i] != ' ' {
                self.letter(say[i], i, i + 1, &mut w);
                i += 1;
            }
            while let Some((_, at, to)) = w.windows(2).enumerate().filter_map(|(k, p)| self.join.get(&(p[0].id, p[1].id)).map(|(first, to)| (*first, k, *to))).min() {
                w[at] = Piece { id: to, from: w[at].from, to: w[at + 1].to };
                w.remove(at + 1);
            }
            out.extend(w);
        }
        out
    }
    fn letter(&self, c: char, from: usize, to: usize, w: &mut Vec<Piece>) {
        match self.letters.get(&c) {
            Some(id) => w.push(Piece { id: *id, from, to }),
            None => w.extend(c.encode_utf8(&mut [0; 4]).bytes().map(|b| Piece { id: self.bytes[b as usize], from, to })),
        }
    }
}

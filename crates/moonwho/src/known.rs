//! One voice that is known, learned from a few sentences, and whether something said is that voice. The numbers come from a second,
//! stronger model (`OWNER`, for ONNX: samples in, 192 numbers out) that whoever uses this runs; here is what is put into it and what its
//! answer means. It was taught on more than a hundred thousand people, so nearness alone says whose voice it is: no crowd is needed to
//! compare with. The print grows with what is surely the voice, so another room or microphone is learned by itself.
//! Not a lock: a recording of the voice passes.

use crate::RATE;

/// ReDimNet2-B3 by Palabra.ai (MIT), its weights in one byte each. Takes `WINDOW` samples (-1 to 1) and works on Windows 10 2004 and later.
pub const OWNER: &[u8] = include_bytes!("../model/known.onnx");
/// How much of the sound the model hears at once.
pub const WINDOW: usize = RATE * 2;
const WIDE: usize = 192;
pub type Mark = [f32; WIDE];

/// Under this much speech nothing can be said about whose it is.
const LEAST: usize = RATE * 35 / 100;
/// How near a voice has to be, by the seconds of speech there are: the less was said, the less even the same voice is like itself.
/// (Measured on 40 readers, 108 people saying single words and 28 made voices, each in four rooms.)
const NEAR: [(f32, f32); 5] = [(0.35, 0.36), (0.7, 0.38), (1.2, 0.43), (2., 0.46), (4., 0.48)];
/// So much nearer than it has to be, with so much speech, and the voice is learned from.
const SURE: f32 = 0.08;
const ENOUGH: usize = RATE * 12 / 10;
/// Out of how many of the last times the grown half of the print is made.
const TIMES: u32 = 20;

fn near(a: &Mark, b: &Mark) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
fn mean<'a>(v: impl IntoIterator<Item = &'a Mark>) -> Option<Mark> {
    let mut s = [0f32; WIDE];
    v.into_iter().for_each(|p| s.iter_mut().zip(p).for_each(|(s, p)| *s += p));
    let l = near(&s, &s).sqrt();
    (l.is_finite() && l > 1e-6).then(|| s.map(|v| v / l))
}
fn least(len: usize) -> f32 {
    let s = len as f32 / RATE as f32;
    let i = NEAR.iter().position(|n| s < n.0).unwrap_or(NEAR.len() - 1).max(1);
    let (a, b) = (NEAR[i - 1], NEAR[i]);
    a.1 + (b.1 - a.1) * ((s - a.0) / (b.0 - a.0)).clamp(0., 1.)
}

/// Only the speech in it: what is much quieter than its loud parts goes.
pub fn speech_only(sound: &[i16]) -> Vec<i16> {
    let loud = |c: &[i16]| c.iter().map(|v| f32::from(*v).powi(2)).sum::<f32>() / c.len() as f32;
    let mut all: Vec<f32> = sound.chunks(RATE / 50).map(loud).collect();
    all.sort_by(f32::total_cmp);
    let Some(top) = all.get(all.len() * 9 / 10).copied() else { return Vec::new() };
    // (25 dB; and never the noise of an empty room)
    let least = (top / 316.).max(900.);
    sound.chunks(RATE / 50).filter(|c| loud(c) >= least).flatten().copied().collect()
}

/// What runs the model: `WINDOW` samples in, its numbers out.
pub type Run<'a> = &'a dyn Fn(&[f32]) -> Option<Vec<f32>>;

/// What speech sounds like: short speech is said again until the model has enough, long speech is heard in windows that overlap.
fn mark(run: Run, x: &[i16]) -> Option<Mark> {
    let last = x.len().saturating_sub(WINDOW);
    let n = last.div_ceil(WINDOW / 2);
    let all: Vec<Mark> = (0..=n)
        .map(|i| {
            let w: Vec<f32> = x[i * last / n.max(1)..].iter().cycle().take(WINDOW).map(|v| f32::from(*v) / 32768.).collect();
            mean(&[<Mark>::try_from(run(&w)?).ok()?])
        })
        .collect::<Option<_>>()?;
    mean(&all)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    /// From the sentences that were said for it.
    taught: Mark,
    /// From what was surely this voice since then, and how many times that was.
    grown: Mark,
    times: u32,
}

/// What came of listening: whose it is, and what was learned from it.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    /// 1 and more: it is the voice.
    pub score: f32,
    pub better: Option<Known>,
}

impl Known {
    /// `said`: the sentences as they were recorded, three at least. None when they are too short, or not of one person.
    pub fn learn(run: Run, said: &[Vec<i16>]) -> Option<Known> {
        let said: Vec<Vec<i16>> = said.iter().map(|x| speech_only(x)).collect();
        if said.len() < 3 || said.iter().any(|x| x.len() < RATE) {
            return None;
        }
        let all: Vec<Mark> = said.iter().map(|x| mark(run, x)).collect::<Option<_>>()?;
        let alike = |i: usize| mean(all.iter().enumerate().filter(|(j, _)| *j != i).map(|x| x.1)).is_some_and(|rest| near(&rest, &all[i]) >= least(said[i].len()));
        if !(0..all.len()).all(alike) {
            return None;
        }
        Some(Known { taught: mean(&all)?, grown: [0.; WIDE], times: 0 })
    }

    fn now(&self) -> Mark {
        mean([&self.taught, &self.grown]).unwrap_or(self.taught)
    }

    /// None when there is too little speech in it to say, or the model does not run.
    pub fn hear(&self, run: Run, sound: &[i16]) -> Option<Match> {
        let x = speech_only(sound);
        // (somebody else may join in later: the beginning says who asks)
        let x = &x[..x.len().min(RATE * 6)];
        if x.len() < LEAST {
            return None;
        }
        let (m, need) = (mark(run, x)?, least(x.len()));
        let score = near(&m, &self.now());
        // (what was taught has to agree as well, so that it never grows into somebody else)
        let better = (x.len() >= ENOUGH && score >= need + SURE && near(&m, &self.taught) >= need).then(|| {
            let times = (self.times + 1).min(TIMES);
            let part = 1. / times as f32;
            let grown = std::array::from_fn(|i| self.grown[i] * (1. - part) + m[i] * part);
            Known { taught: self.taught, grown: mean(&[grown]).unwrap_or(m), times }
        });
        Some(Match { score: score / need, better })
    }

    pub fn numbers(&self) -> Vec<f32> {
        self.taught.iter().chain(&self.grown).copied().chain([self.times as f32]).collect()
    }
    pub fn read(n: &[f32]) -> Option<Known> {
        let (taught, rest) = n.split_first_chunk::<WIDE>()?;
        let (grown, rest) = rest.split_first_chunk::<WIDE>()?;
        (rest.len() == 1 && n.iter().all(|v| v.is_finite())).then_some(())?;
        Some(Known { taught: *taught, grown: *grown, times: rest[0] as u32 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model that hears one thing only: how high the first number is.
    fn run(x: &[f32]) -> Option<Vec<f32>> {
        assert_eq!(x.len(), WINDOW);
        let a = x[0] * 4.;
        Some((0..WIDE).map(|i| match i { 0 => a.cos(), 1 => a.sin(), _ => 0. }).collect())
    }
    fn say(v: i16, secs: f32) -> Vec<i16> {
        vec![v; (RATE as f32 * secs) as usize]
    }

    #[test]
    fn one_voice_is_learned_and_known_again() {
        assert!(Known::learn(&run, &vec![say(3000, 2.); 2]).is_none(), "two sentences are too few");
        assert!(Known::learn(&run, &vec![say(3000, 0.5); 4]).is_none(), "too short");
        assert!(Known::learn(&run, &[say(3000, 2.), say(3000, 2.), say(3000, 2.), say(20000, 2.)]).is_none(), "somebody else among them");
        let k = Known::learn(&run, &vec![say(3000, 2.); 4]).unwrap();
        assert!(k.hear(&run, &say(3000, 8.)).unwrap().score > 1. && k.hear(&run, &say(20000, 2.)).unwrap().score < 1.);
        assert_eq!(k.hear(&run, &say(3000, 0.2)), None);
        assert_eq!(k.hear(&|_| None, &say(3000, 2.)), None);
        assert!(speech_only(&vec![5; RATE]).is_empty() && speech_only(&[]).is_empty());
        assert_eq!(Known::read(&k.numbers()), Some(k.clone()));
        assert!(Known::read(&k.numbers()[1..]).is_none() && Known::read(&[f32::NAN; 385]).is_none());
    }

    #[test]
    fn it_grows_with_the_voice_and_never_into_another_one() {
        let first = Known::learn(&run, &vec![say(3000, 2.); 4]).unwrap();
        // the same voice, a little different every day, from now on; a word is nothing to learn from
        assert_eq!(first.hear(&run, &say(5000, 0.8)).unwrap().better, None);
        let mut k = first.clone();
        for _ in 0..50 {
            k = k.hear(&run, &say(5000, 2.)).unwrap().better.unwrap();
        }
        let score = |k: &Known| k.hear(&run, &say(7000, 2.)).unwrap().score;
        assert!(score(&k) > score(&first) && k.times == TIMES);
        // however it goes on, it stays near what was taught
        for v in (5000..20000).step_by(100) {
            k = k.hear(&run, &say(v, 2.)).unwrap().better.unwrap_or(k);
        }
        assert!(near(&k.now(), &k.taught) > 0.7);
        assert!(k.hear(&run, &say(20000, 2.)).unwrap().score < 1.);
    }

    #[test]
    fn less_is_asked_of_a_word_than_of_a_sentence() {
        assert!(least(0) == 0.36 && least(RATE * 9) == 0.48);
        assert!((1..60).all(|i| least(i * RATE / 10) >= least((i - 1) * RATE / 10)));
    }
}

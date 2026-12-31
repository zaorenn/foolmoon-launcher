//! One voice that is known, learned from a few sentences. A word as short as "Hey Moon" says little about a voice, and how near it comes
//! to anybody hangs on the microphone and the room as well. So it is not asked how near it is, but how much nearer to this voice than to
//! the others of a small crowd (`others.bin`: 28 made voices in three rooms, since a room makes voices alike). Not a lock: a recording of the voice passes.

use crate::{near, unit, Print, Voice, RATE};

/// Under this much speech nothing can be said about whose it is.
const LEAST: usize = RATE * 35 / 100;
/// Up to here a piece of speech is held against short pieces, and from here against long ones.
const SHORT: usize = RATE * 12 / 10;
/// How much the model hears at once.
const WINDOW: usize = RATE * 16 / 10;
/// What is asked of a word and of a sentence, of what the voice's own reached among themselves.
/// (Measured on 28 made voices in three rooms: tests/known.rs. The same voice sounds different on another day, so little is asked.)
const PART: [f32; 2] = [0.25, 0.4];

fn mean<'a>(v: impl IntoIterator<Item = &'a Print>) -> Print {
    let mut s = [0f32; 256];
    v.into_iter().for_each(|p| s.iter_mut().zip(p).for_each(|(s, p)| *s += p));
    unit(&s)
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

fn prints(v: &Voice, x: &[i16], wide: usize) -> Vec<Print> {
    if x.len() <= wide {
        return vec![v.print(x)];
    }
    (0..=(x.len() - wide) / (wide / 2)).map(|i| v.print(&x[i * wide / 2..][..wide])).collect()
}

/// One sentence, in short pieces and in long ones.
type Heard = (Vec<Print>, Vec<Print>);
fn heard(v: &Voice, x: &[i16]) -> Heard {
    (prints(v, x, RATE * 8 / 10), prints(v, x, WINDOW))
}

/// What a voice sounds like in short pieces and in long ones.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    short: Print,
    long: Print,
}
impl Sound {
    /// `said`: speech only.
    pub fn of(v: &Voice, said: &[Vec<i16>]) -> Sound {
        Sound::from(&said.iter().map(|x| heard(v, x)).collect::<Vec<_>>())
    }
    fn from<'a>(said: impl IntoIterator<Item = &'a Heard> + Copy) -> Sound {
        Sound { short: mean(said.into_iter().flat_map(|h| &h.0)), long: mean(said.into_iter().flat_map(|h| &h.1)) }
    }
    fn side(&self, len: usize) -> &Print {
        if len < SHORT { &self.short } else { &self.long }
    }
    pub fn numbers(&self) -> Vec<f32> {
        self.short.iter().chain(&self.long).copied().collect()
    }
    pub fn read(n: &[f32]) -> Option<Sound> {
        let (a, b) = n.split_at_checked(256)?;
        n.iter().all(|v| v.is_finite()).then_some(())?;
        Some(Sound { short: a.try_into().ok()?, long: b.try_into().ok()? })
    }
}

/// The crowd every voice is held against.
pub fn others() -> Vec<Sound> {
    let n: Vec<f32> = include_bytes!("../model/others.bin").chunks_exact(2).map(|b| crate::voice::half([b[0], b[1]])).collect();
    n.chunks_exact(512).filter_map(Sound::read).collect()
}

/// How much nearer speech comes to one voice than to those of the crowd that are nearest to it.
fn ahead(v: &Voice, of: &Sound, crowd: &[Sound], x: &[i16]) -> f32 {
    lead(&mean(&prints(v, x, WINDOW)), x.len(), of, crowd)
}
fn lead(p: &Print, len: usize, of: &Sound, crowd: &[Sound]) -> f32 {
    let mut c: Vec<f32> = crowd.iter().map(|o| near(p, o.side(len))).collect();
    c.sort_by(|a, b| b.total_cmp(a));
    let n = c.len().clamp(1, 5);
    near(p, of.side(len)) - c.iter().take(n).sum::<f32>() / n as f32
}

#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub sound: Sound,
    /// How far ahead of the crowd it has to be: a word, a sentence.
    pub least: [f32; 2],
}
impl Known {
    /// `said`: the sentences as they were recorded, three at least. None when they are too short, or not of one person.
    pub fn learn(v: &Voice, crowd: &[Sound], said: &[Vec<i16>]) -> Option<Known> {
        let said: Vec<Vec<i16>> = said.iter().map(|x| speech_only(x)).collect();
        if said.len() < 3 || said.iter().any(|x| x.len() < RATE) {
            return None;
        }
        // each sentence, and its beginning alone, against what the others make: so much this voice reaches here, on this microphone
        let all: Vec<Heard> = said.iter().map(|x| heard(v, x)).collect();
        let mut own: [Vec<f32>; 2] = Default::default();
        for (i, x) in said.iter().enumerate() {
            let rest: Vec<Heard> = all.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, h)| h.clone()).collect();
            let (s, few) = (Sound::from(&rest), RATE * 7 / 10);
            own[0].push(lead(&v.print(&x[..few]), few, &s, crowd));
            own[1].push(lead(&mean(&all[i].1), x.len().max(SHORT), &s, crowd));
        }
        let usual = own.map(|mut o| {
            o.sort_by(f32::total_cmp);
            (o[(o.len() - 1) / 2] + o[o.len() / 2]) / 2.
        });
        // (a voice that is not ahead of the crowd with whole sentences is not one voice)
        (usual[1] > 0.03).then(|| Known { sound: Sound::from(&all), least: [0, 1].map(|i| (usual[i] * PART[i]).max(0.01)) })
    }

    /// Whether this is the voice that is known; None when there is too little speech in it to say.
    pub fn is(&self, v: &Voice, crowd: &[Sound], sound: &[i16]) -> Option<bool> {
        self.score(v, crowd, sound).map(|s| s >= 1.)
    }
    /// 1 and more: it is.
    pub fn score(&self, v: &Voice, crowd: &[Sound], sound: &[i16]) -> Option<f32> {
        let x = speech_only(sound);
        // (somebody else may join in later: the beginning says who asks)
        (x.len() >= LEAST).then(|| ahead(v, &self.sound, crowd, &x[..x.len().min(RATE * 6)]) / self.least[usize::from(x.len() >= SHORT)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_crowd_reads_and_noise_or_too_little_is_nobody() {
        let (v, crowd) = (crate::own().unwrap(), others());
        assert_eq!(crowd.len(), 84);
        let mut dice = 7u32;
        let hiss: Vec<i16> = (0..RATE * 2).map(|_| { dice = dice.wrapping_mul(1664525).wrapping_add(1013904223); (dice >> 19) as i16 - 4096 }).collect();
        assert!(Known::learn(&v, &crowd, &vec![hiss.clone(); 2]).is_none(), "two sentences are too few");
        assert!(Known::learn(&v, &crowd, &vec![hiss[..RATE / 2].to_vec(); 4]).is_none(), "too short");
        assert!(speech_only(&vec![5; RATE]).is_empty() && speech_only(&[]).is_empty());
        let k = Known { sound: crowd[0].clone(), least: [0.01; 2] };
        assert_eq!(k.is(&v, &crowd[3..], &hiss[..RATE / 5]), None);
    }
}

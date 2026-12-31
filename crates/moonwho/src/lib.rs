//! Who speaks when. A recording is read twice from the disk in small pieces, so an hour of it needs no more memory than a minute: once
//! for where there is speech, once to hear what each stretch of it sounds like. A small model (`voice.rs`) turns 1.6 seconds of speech
//! into 256 numbers that lie close together for the same voice; what lies together is one person.
//!
//! It knows nobody: the people are 0, 1, 2… in the order they first speak, and nothing about a voice is kept.

mod known;
mod voice;
pub use known::{speech_only, Known, Match, Run, OWNER, WINDOW};
pub use voice::{Print, Voice};

/// The model that comes with it; read where it lies in the program, and into memory only while it is held.
pub fn own() -> Option<Voice> {
    Voice::open(include_bytes!("../model/moon-who.bin"))
}

/// Samples a second, of everything here.
pub const RATE: usize = 16_000;
/// Loudness is looked at in pieces of 20 ms.
const FRAME: usize = RATE / 50;
/// What the model hears at once, and how far apart it listens.
const HEARS: usize = 80;
const STEP: usize = 40;
/// A pause this long ends an utterance; one shorter than that is left out.
const PAUSE: usize = 18;
const LEAST: usize = 13;
/// Voices nearer to each other than this are one person. (Measured on conversations of two to five voices: tests/talk.rs.)
const SAME: f32 = 0.80;
/// The microphone hears what the loudspeakers say as well: a window as near as this to what the PC plays at that moment is its echo.
const ECHO: f32 = 0.66;
/// Nobody is added to a conversation for less than this, when somebody else sounds like it.
const FEW: usize = 125;

/// One side of a recording: a microphone, or what the PC plays. `read` fills the piece from the given sample on and says how many
/// there were.
pub struct Track<'a> {
    pub read: Box<dyn FnMut(usize, &mut [i16]) -> usize + 'a>,
    pub len: usize,
}

/// Somebody speaks on `track` from one sample to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turn {
    pub track: usize,
    pub who: usize,
    pub from: usize,
    pub to: usize,
}

/// How loud each frame is, in dB below the loudest there can be.
fn loud(t: &mut Track) -> Vec<f32> {
    let mut out = Vec::with_capacity(t.len / FRAME + 1);
    let mut buf = vec![0i16; FRAME * 50];
    let mut at = 0;
    while at < t.len {
        let n = (t.read)(at, &mut buf).min(buf.len());
        if n == 0 {
            break;
        }
        out.extend(buf[..n].chunks(FRAME).map(|c| {
            let e = c.iter().map(|v| (*v as f32 / 32768.).powi(2)).sum::<f32>() / c.len() as f32;
            10. * (e + 1e-10).log10()
        }));
        at += n;
    }
    out
}

/// Where there is speech, in frames: louder than the quiet of the half minute around it.
fn speech(db: &[f32]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (i, part) in db.chunks(1500).enumerate() {
        let mut s = part.to_vec();
        s.sort_by(f32::total_cmp);
        let least = (s[s.len() / 10] + 9.).clamp(-55., -32.);
        for (j, _) in part.iter().enumerate().filter(|(_, v)| **v > least) {
            let f = i * 1500 + j;
            match out.last_mut() {
                Some(l) if f - l.1 < PAUSE => l.1 = f + 1,
                _ => out.push((f, f + 1)),
            }
        }
    }
    out.retain(|(a, b)| b - a >= LEAST);
    out
}

/// A window of speech and what it sounds like.
struct Heard {
    track: usize,
    from: usize,
    to: usize,
    print: Print,
}

fn near(a: &Print, b: &Print) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
fn unit(v: &Print) -> Print {
    let l = near(v, v).sqrt().max(1e-9);
    v.map(|x| x / l)
}

/// Which windows are the same person. `people`: how many there are, when somebody said so.
fn gather(all: &[Heard], people: Option<usize>) -> Vec<usize> {
    struct Group {
        sum: Print,
        mid: Print,
        long: usize,
    }
    // first into small groups that are surely one voice, never more than 192, so that a long evening stays small too
    let mut groups: Vec<Group> = Vec::new();
    let mut of: Vec<usize> = all
        .iter()
        .map(|h| {
            let best = groups.iter().enumerate().map(|(i, g)| (near(&g.mid, &h.print), i)).max_by(|a, b| a.0.total_cmp(&b.0));
            let i = match best {
                Some((s, i)) if s > 0.86 || groups.len() >= 192 => i,
                _ => {
                    groups.push(Group { sum: [0.; 256], mid: h.print, long: 0 });
                    groups.len() - 1
                }
            };
            let g = &mut groups[i];
            g.sum.iter_mut().zip(&h.print).for_each(|(s, p)| *s += p);
            g.mid = unit(&g.sum);
            g.long += h.to - h.from;
            i
        })
        .collect();
    let mut join = |groups: &mut Vec<Group>, a: usize, b: usize| {
        let (a, b) = (a.min(b), a.max(b));
        let gone = groups.remove(b);
        let g = &mut groups[a];
        g.sum.iter_mut().zip(&gone.sum).for_each(|(s, p)| *s += p);
        g.mid = unit(&g.sum);
        g.long += gone.long;
        of.iter_mut().for_each(|o| *o = if *o == b { a } else { *o - usize::from(*o > b) });
    };
    // then the two nearest become one, again and again
    loop {
        let mut best = (f32::MIN, 0, 0);
        for a in 0..groups.len() {
            for b in a + 1..groups.len() {
                // a group of a few words says little about a voice: it is taken for nearer than it looks
                let few = groups[a].long.min(groups[b].long) as f32 / FEW as f32;
                let s = near(&groups[a].mid, &groups[b].mid) + if people.is_none() { 0.10 * (1. - few).max(0.) } else { 0. };
                if s > best.0 {
                    best = (s, a, b);
                }
            }
        }
        let go = match people {
            Some(n) => groups.len() > n.max(1),
            None => best.0 > SAME,
        };
        if groups.len() < 2 || !go {
            break;
        }
        join(&mut groups, best.1, best.2);
    }
    // whoever was hardly heard is most likely one of the others
    while people.is_none() && groups.len() > 1 {
        let Some(few) = (0..groups.len()).filter(|i| groups[*i].long < FEW).min_by_key(|i| groups[*i].long) else { break };
        let to = (0..groups.len()).filter(|i| *i != few).max_by(|a, b| near(&groups[*a].mid, &groups[few].mid).total_cmp(&near(&groups[*b].mid, &groups[few].mid)));
        join(&mut groups, few, to.unwrap_or(0));
    }
    of
}

/// Takes out what the microphone heard of the PC's own sound.
fn drop_echo(all: &mut Vec<Heard>) {
    let pc: Vec<(usize, usize, Print)> = all.iter().filter(|h| h.track == 1).map(|h| (h.from, h.to, h.print)).collect();
    all.retain(|h| {
        let first = pc.partition_point(|p| p.0 + HEARS < h.from);
        let over = pc[first..].iter().take_while(|p| p.0 < h.to).filter(|p| 2 * p.1.min(h.to).saturating_sub(p.0.max(h.from)) >= h.to - h.from);
        h.track != 0 || !over.into_iter().any(|p| near(&p.2, &h.print) > ECHO)
    });
}

/// Who speaks when on all the tracks, in order. `far` is told how far it is (0 to 1) and stops it with false.
pub fn turns(tracks: &mut [Track], voice: &Voice, people: Option<usize>, far: &mut dyn FnMut(f32) -> bool) -> Option<Vec<Turn>> {
    let louds: Vec<Vec<f32>> = tracks.iter_mut().map(loud).collect();
    let said: Vec<(usize, usize, usize)> = louds.iter().enumerate().flat_map(|(t, db)| speech(db).into_iter().map(move |(a, b)| (t, a, b))).collect();
    let mut at: Vec<(usize, usize, usize)> = Vec::new();
    for &(t, a, b) in &said {
        // windows over the utterance; the last one ends where it ends
        for from in (a..).step_by(STEP) {
            let from = if from + HEARS > b { b.saturating_sub(HEARS).max(a) } else { from };
            at.push((t, from, b.min(from + HEARS)));
            if from + HEARS >= b {
                break;
            }
        }
    }
    // a few at a time, side by side: the sound of more is never in memory
    let hands = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4);
    let mut all: Vec<Heard> = Vec::with_capacity(at.len());
    for some in at.chunks(hands * 8) {
        let sound: Vec<Vec<i16>> = some
            .iter()
            .map(|&(t, a, b)| {
                let mut s = vec![0i16; (b - a) * FRAME];
                let n = (tracks[t].read)(a * FRAME, &mut s).min(s.len());
                s.truncate(n);
                s
            })
            .collect();
        let prints: Vec<Print> = std::thread::scope(|s| {
            let work: Vec<_> = sound.chunks(sound.len().div_ceil(hands)).map(|c| s.spawn(move || c.iter().map(|w| voice.print(w)).collect::<Vec<_>>())).collect();
            work.into_iter().flat_map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
        });
        all.extend(some.iter().zip(prints).map(|(&(track, from, to), print)| Heard { track, from, to, print }));
        if !far(all.len() as f32 / at.len() as f32) {
            return None;
        }
    }
    drop_echo(&mut all);
    let of = gather(&all, people);
    let mut out: Vec<Turn> = Vec::new();
    let mut i = 0;
    for &(t, a, b) in &said {
        let mut n = i;
        while n < all.len() && all[n].track == t && all[n].from >= a && all[n].to <= b {
            n += 1;
        }
        if n == i {
            continue;
        }
        // (what was an echo at its beginning or its end is no longer there)
        let (a, b) = (if all[i].from < a + STEP { a } else { all[i].from }, if all[n - 1].to + STEP > b { b } else { all[n - 1].to });
        let mut names = of[i..n].to_vec();
        // one window that hears somebody else between two that agree was a cough, or two at once
        for k in 1..names.len().saturating_sub(1) {
            if names[k - 1] == names[k + 1] {
                names[k] = names[k - 1];
            }
        }
        let mut from = a;
        for k in 0..names.len() {
            let to = match names.get(k + 1) {
                None => b,
                Some(next) if *next == names[k] => continue,
                // where one stops and the next begins: the quietest moment between the middles of the two windows
                Some(_) => {
                    let mid = |h: &Heard| (h.from + h.to) / 2;
                    let (x, y) = (mid(&all[i + k]).max(from + 1), mid(&all[i + k + 1]).min(b));
                    (x..y.max(x + 1)).min_by(|p, q| louds[t][*p].total_cmp(&louds[t][*q])).unwrap_or(x)
                }
            };
            out.push(Turn { track: t, who: names[k], from: from * FRAME, to: to * FRAME });
            from = to;
        }
        i = n;
    }
    out.sort_by_key(|t| (t.from, t.track));
    Some(tidy(out))
}

/// The echo of the others in the microphone goes, what one person says in one go is one turn, and the people are numbered as they
/// first speak.
fn tidy(all: Vec<Turn>) -> Vec<Turn> {
    let echo = |t: &Turn| {
        let over: usize = all.iter().filter(|o| o.track != t.track && o.who == t.who).map(|o| o.to.min(t.to).saturating_sub(o.from.max(t.from))).sum();
        t.track == 0 && over * 2 > t.to - t.from
    };
    let mut out: Vec<Turn> = Vec::new();
    for t in all.iter().filter(|t| !echo(t)) {
        match out.last_mut() {
            Some(l) if l.who == t.who && l.track == t.track && t.from < l.to + 2 * RATE && t.to - l.from < 28 * RATE => l.to = l.to.max(t.to),
            _ => out.push(*t),
        }
    }
    let mut names: Vec<usize> = Vec::new();
    for t in &mut out {
        t.who = names.iter().position(|n| *n == t.who).unwrap_or_else(|| {
            names.push(t.who);
            names.len() - 1
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speech_is_what_is_louder_than_the_room() {
        let mut db = vec![-60.; 400];
        db[50..100].fill(-25.);
        db[110..150].fill(-25.); // a breath between
        db[300..305].fill(-20.); // a click
        assert_eq!(speech(&db), [(50, 150)]);
        assert!(speech(&vec![-100.; 400]).is_empty() && speech(&[]).is_empty());
    }

    #[test]
    fn the_echo_goes_and_the_first_to_speak_is_the_first() {
        let t = |track, who, from: usize, to: usize| Turn { track, who, from: from * RATE, to: to * RATE };
        let got = tidy(vec![t(1, 7, 0, 5), t(0, 7, 0, 5), t(0, 3, 6, 8), t(0, 3, 9, 12), t(1, 7, 13, 14)]);
        assert_eq!(got, [t(1, 0, 0, 5), t(0, 1, 6, 12), t(1, 0, 13, 14)]);
    }

    #[test]
    fn what_the_microphone_hears_of_the_pc_is_nobody() {
        let h = |track, from, dir: usize| Heard { track, from, to: from + 80, print: std::array::from_fn(|i| f32::from(u8::from(i == dir))) };
        let mut all = vec![h(0, 0, 1), h(0, 400, 1), h(0, 800, 2), h(1, 10, 1), h(1, 790, 1)];
        drop_echo(&mut all);
        // the same voice at another moment, and another voice at the same moment, both stay
        assert_eq!(all.iter().map(|h| (h.track, h.from)).collect::<Vec<_>>(), [(0, 400), (0, 800), (1, 10), (1, 790)]);
    }

    #[test]
    fn a_silent_recording_has_nobody_in_it() {
        let v = Voice::open(include_bytes!("../model/moon-who.bin")).unwrap();
        let t = Track { read: Box::new(|_, b| { b.fill(0); b.len() }), len: RATE * 4 };
        assert_eq!(turns(&mut [t], &v, None, &mut |_| true), Some(vec![]));
    }
}

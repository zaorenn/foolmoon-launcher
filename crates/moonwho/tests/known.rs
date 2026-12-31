//! `MOONWHO_HEY=<folder of name-eN.wav (four sentences) and name-tN.wav (what is said later), 16-bit mono> cargo test --release --test known --
//! --ignored --nocapture`: how often a voice that was learned is turned away, and how often another one is let in. The first half of the
//! voices is the crowd of the second one and the other way round. With `MOONWHO_CROWD=1` it writes `model/others.bin` from them instead.

use moonwho::{own, speech_only, Known, Sound, RATE};
use std::collections::BTreeMap;

type Said = BTreeMap<String, Vec<Vec<i16>>>;

fn wav(p: &std::path::Path) -> Vec<i16> {
    let b = std::fs::read(p).unwrap();
    let from = u32::from_le_bytes(b[24..28].try_into().unwrap()) as f64 / RATE as f64;
    let x: Vec<f64> = b[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f64).collect();
    (0..(x.len() as f64 / from) as usize - 2).map(|i| { let p = i as f64 * from; let k = p as usize; (x[k] + (x[k + 1] - x[k]) * p.fract()) as i16 }).collect()
}

/// A room: its echoes, how dull it is, how loud it hisses, how far away the microphone is.
type Room = (&'static [(usize, f32)], f32, f32, f32);
fn hall(x: &[i16], (taps, dull, hiss, far): Room, d: &mut u64) -> Vec<i16> {
    let mut l = 0f32;
    (0..x.len()).map(|i| {
        let v = x[i] as f32 + taps.iter().filter(|t| i >= t.0).map(|(t, a)| a * x[i - t] as f32).sum::<f32>();
        l += dull * (v - l);
        *d = d.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (l * far + ((*d >> 33) % 2001) as f32 / 1000. * hiss - hiss) as i16
    }).collect()
}
/// The crowd's rooms; none of them is one that is tried.
const CROWD: [Room; 3] = [(&[], 1., 15., 1.), (&[(170, 0.4), (490, 0.4), (910, 0.3), (1730, 0.2), (3300, 0.12)], 0.6, 60., 0.6), (&[(310, 0.25), (1100, 0.15)], 0.8, 150., 0.35)];
const TRIED: [(&str, Room); 3] = [("clean", (&[], 1., 20., 1.)), ("quiet, with noise", (&[], 1., 120., 0.3)), ("echoing", (&[(230, 0.45), (610, 0.35), (1370, 0.25), (2900, 0.15)], 0.5, 80., 0.5))];

fn half(x: f32) -> [u8; 2] {
    let b = x.to_bits();
    let e = (b >> 23 & 255) as i32 - 112;
    (if e <= 0 { 0 } else { ((e as u16) << 10) + (b >> 13 & 1023) as u16 + (b >> 12 & 1) as u16 }).to_le_bytes()
}

#[test]
#[ignore = "needs a folder of voices"]
fn a_known_voice_is_let_in_and_others_are_not() {
    let (mut taught, mut later) = (Said::new(), Said::new());
    let mut files: Vec<_> = std::fs::read_dir(std::env::var("MOONWHO_HEY").unwrap()).unwrap().flatten().map(|f| f.path()).collect();
    files.sort();
    for f in files {
        let n = f.file_stem().unwrap().to_string_lossy().into_owned();
        let (who, what) = n.rsplit_once('-').unwrap();
        if what.starts_with('e') { &mut taught } else { &mut later }.entry(who.into()).or_default().push(wav(&f));
    }
    let v = own().unwrap();
    if std::env::var("MOONWHO_CROWD").is_ok() {
        let mut d = 77u64;
        let all: Vec<u8> = taught.values().flat_map(|u| CROWD.map(|r| Sound::of(&v, &u.iter().map(|x| speech_only(&hall(x, r, &mut d))).collect::<Vec<_>>()))).flat_map(|s| s.numbers()).flat_map(half).collect();
        return std::fs::write("model/others.bin", all).unwrap();
    }
    let (names, crowd) = (taught.keys().collect::<Vec<_>>(), moonwho::others());
    assert_eq!(crowd.len(), 3 * names.len());
    std::thread::scope(|s| {
        for (room, (label, r)) in TRIED.into_iter().enumerate() {
            let (v, taught, later, names, crowd) = (&v, &taught, &later, &names, &crowd);
            s.spawn(move || {
                let mut d = 9 + room as u64;
                let heard: Vec<Vec<Vec<i16>>> = names.iter().map(|n| later[*n].iter().map(|x| hall(x, r, &mut d)).collect()).collect();
                // of a word and of a sentence: turned away, own, let in, others
                let mut n = [[0usize; 4]; 2];
                // (every third voice is taught, held against all of its half)
                for m in (0..names.len()).step_by(3) {
                    let cr: Vec<Sound> = crowd.iter().enumerate().filter(|(i, _)| i / 3 % 2 != m % 2).map(|x| x.1.clone()).collect();
                    let k = Known::learn(v, &cr, &taught[names[m]].iter().map(|x| hall(x, r, &mut d)).collect::<Vec<_>>()).expect(names[m]);
                    for w in (m % 2..names.len()).step_by(2) {
                        for x in &heard[w] {
                            let c = &mut n[usize::from(speech_only(x).len() >= RATE * 12 / 10)];
                            let yes = k.is(v, &cr, x) == Some(true);
                            if w == m { c[0] += usize::from(!yes); c[1] += 1 } else { c[2] += usize::from(yes); c[3] += 1 }
                        }
                    }
                }
                for (what, c) in ["a word", "a sentence"].iter().zip(n) {
                    let (away, inside) = (100. * c[0] as f32 / c[1] as f32, 100. * c[2] as f32 / c[3] as f32);
                    println!("{label}, {what}: turned away {away:.0} % of {}, let in {inside:.1} % of {}", c[1], c[3]);
                    assert!(away <= 20. && inside <= 12., "{label}, {what}");
                }
            });
        }
    });
}

//! `MOONWHO_VOICES=<folder of name-N.wav, 16-bit mono> cargo test --test talk -- --ignored --nocapture`: conversations put together from
//! recordings of single voices, and how much of the time the right person was named.

use moonwho::{turns, Track, Voice, RATE};
use std::collections::{BTreeMap, HashMap};

fn wav(p: &std::path::Path) -> Vec<i16> {
    let b = std::fs::read(p).unwrap();
    let from = u32::from_le_bytes(b[24..28].try_into().unwrap()) as f64 / RATE as f64;
    let x: Vec<f64> = b[44..].chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f64).collect();
    (0..(x.len() as f64 / from) as usize - 2).map(|i| { let p = i as f64 * from; let k = p as usize; (x[k] + (x[k + 1] - x[k]) * p.fract()) as i16 }).collect()
}

#[test]
#[ignore = "needs a folder of voices"]
fn people_are_told_apart() {
    let dir = std::env::var("MOONWHO_VOICES").unwrap();
    let mut by: BTreeMap<String, Vec<Vec<i16>>> = BTreeMap::new();
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let n = e.file_name().to_string_lossy().into_owned();
        by.entry(n.rsplit_once('-').unwrap().0.to_string()).or_default().push(wav(&e.path()));
    }
    let names: Vec<&String> = by.keys().collect();
    let v = Voice::open(include_bytes!("../model/moon-who.bin")).unwrap();
    let mut dice = 7u64;
    let mut roll = |n: usize| { dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (dice >> 33) as usize % n };
    let (mut good, mut all, mut count, mut runs, mut took, mut long) = (0usize, 0usize, 0, 0, 0f32, 0f32);
    for people in 1..=5 {
        for _ in 0..4 {
            let mut who: Vec<usize> = Vec::new();
            while who.len() < people { let k = roll(names.len()); if !who.contains(&k) { who.push(k) } }
            let (mut x, mut truth, mut last) = (vec![0i16; RATE / 2], Vec::new(), 99);
            for _ in 0..20 {
                let mut p = roll(people);
                if p == last { p = (p + 1) % people }
                last = p;
                let s = &by[names[who[p]]];
                let s = &s[roll(s.len())];
                truth.push((p, x.len(), x.len() + s.len()));
                x.extend(s);
                x.extend(vec![0i16; [800, 3200, 8000, 16000][roll(4)]]);
            }
            // a room is never silent
            for s in &mut x { *s = s.saturating_add(roll(60) as i16 - 30) }
            let t = std::time::Instant::now();
            let got = turns(&mut [Track { len: x.len(), read: Box::new(|at, b| { let n = b.len().min(x.len().saturating_sub(at)); b[..n].copy_from_slice(&x[at..at + n]); n }) }], &v, None, &mut |_| true).unwrap();
            took += t.elapsed().as_secs_f32();
            long += x.len() as f32 / RATE as f32;
            // each name is held against the person it covers most
            let mut over: HashMap<(usize, usize), usize> = HashMap::new();
            for g in &got { for (p, a, b) in &truth { *over.entry((g.who, *p)).or_default() += g.to.min(*b).saturating_sub(g.from.max(*a)) } }
            let mut pairs: Vec<_> = over.iter().collect();
            pairs.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
            let (mut g, mut p, mut ok) = (vec![], vec![], 0);
            for ((a, b), n) in pairs { if !g.contains(a) && !p.contains(b) { g.push(*a); p.push(*b); ok += n } }
            let whole: usize = truth.iter().map(|t| t.2 - t.1).sum();
            let found = got.iter().map(|g| g.who + 1).max().unwrap_or(0);
            println!("{people} people: found {found}, right {:.1} %  {:?}", 100. * ok as f32 / whole as f32, who.iter().map(|w| names[*w].as_str()).collect::<Vec<_>>());
            good += ok; all += whole; runs += 1; count += usize::from(found == people);
        }
    }
    let right = 100. * good as f32 / all as f32;
    println!("right {right:.1} %, the number of people right in {count} of {runs}; {:.0} s of sound took {took:.1} s", long);
    assert!(right > 85.);
}

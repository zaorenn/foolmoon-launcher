//! A pack that is not right is refused with a reason and never brings the app down. Made here from made-up numbers, very small.
use moonluna::{Job, Model, Part};
use std::path::{Path, PathBuf};

const D: usize = 24;
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}
fn u(o: &mut Vec<u8>, v: &[u32]) {
    v.iter().for_each(|v| o.extend(v.to_le_bytes()));
}
fn t(o: &mut Vec<u8>, s: &str) {
    o.push(s.len() as u8);
    o.extend(s.bytes());
}
fn words() -> Vec<u8> {
    let mut o = b"LUNA".to_vec();
    let letters: Vec<char> = "▁abcdefghijklmnoprstuvyzçğıöşü'".chars().collect();
    let pieces = 256 + 3 + letters.len() as u32 + 1;
    u(&mut o, &[1, 4, D as u32, 2, 32, pieces, 3, 5, 6, 3, 64]);
    [160000f32, 160000.0, 0.8, 0.9, 0.5].iter().for_each(|v| o.extend(v.to_le_bytes()));
    u(&mut o, &[2]);
    ["app", "text"].iter().for_each(|s| t(&mut o, s));
    u(&mut o, &[3]);
    for (c, danger, own) in [("none", 0, &[][..]), ("app.close", 1, &[(0u32, "app", 1u8)][..]), ("note.add", 0, &[(1, "text", 1)][..])] {
        t(&mut o, c);
        o.extend([danger, own.len() as u8]);
        for (p, k, must) in own {
            u(&mut o, &[*p]);
            t(&mut o, k);
            o.push(*must);
        }
    }
    u(&mut o, &[1, 2]);
    u(&mut o, &(3..259).collect::<Vec<u32>>());
    u(&mut o, &[letters.len() as u32]);
    letters.iter().enumerate().for_each(|(i, c)| u(&mut o, &[*c as u32, 259 + i as u32]));
    u(&mut o, &[1, 260, 261, 259 + letters.len() as u32]);
    o
}
fn weights() -> Vec<u8> {
    let (mut o, mut d) = (Vec::new(), Dice(9));
    let pieces = 256 + 3 + "▁abcdefghijklmnoprstuvyzçğıöşü'".chars().count() + 1;
    let floats = |o: &mut Vec<u8>, d: &mut Dice, n: usize, at: f32| (0..n).for_each(|_| o.extend((at + (d.next() % 100) as f32 * 1e-3).to_le_bytes()));
    let matrix = |o: &mut Vec<u8>, d: &mut Dice, r: usize, c: usize, bias: bool| {
        floats(o, d, r, 0.004);
        if bias {
            floats(o, d, r, 0.0);
        }
        (0..r * c).for_each(|_| o.push(d.next() as u8));
    };
    matrix(&mut o, &mut d, pieces, D, false);
    floats(&mut o, &mut d, D, 1.0);
    for i in 0..4 {
        if i > 0 {
            floats(&mut o, &mut d, D, 1.0);
        }
        matrix(&mut o, &mut d, 3 * D, D, false);
        matrix(&mut o, &mut d, D, D, false);
        floats(&mut o, &mut d, D, 1.0);
        matrix(&mut o, &mut d, 64, D, false);
        matrix(&mut o, &mut d, D, 32, false);
    }
    floats(&mut o, &mut d, D, 1.0);
    floats(&mut o, &mut d, 3 * D, 0.0);
    matrix(&mut o, &mut d, 3 * D, D, true);
    matrix(&mut o, &mut d, D, D, true);
    floats(&mut o, &mut d, 2 * D, 0.5);
    matrix(&mut o, &mut d, D, D, true);
    matrix(&mut o, &mut d, 3, D, true);
    matrix(&mut o, &mut d, 3, D, false);
    matrix(&mut o, &mut d, D, 3 * D, true);
    matrix(&mut o, &mut d, 3, D, true);
    o
}
fn put(name: &str, w: &[u8], parts: &[&[u8]]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("moonluna-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("words.bin"), w).unwrap();
    parts.iter().enumerate().for_each(|(i, p)| std::fs::write(dir.join(format!("weights-{}.bin", i + 1)), p).unwrap());
    dir
}
fn why(dir: &Path) -> String {
    let e = Model::open(dir).err().unwrap_or_default();
    let _ = std::fs::remove_dir_all(dir);
    e
}

#[test]
fn a_whole_pack_opens_and_answers_whatever_is_said() {
    let (w, b) = (words(), weights());
    let dir = put("whole", &w, &[&b[..1000], &b[1000..5001], &b[5001..]]);
    let m = Model::open(&dir).expect("it is whole");
    assert_eq!(m.knows(), ["app.close", "note.add"]);
    let before = [Job { id: "app.close".into(), parts: vec![("app".into(), Part::Said("Moon".into()))] }, Job { id: "not.known".into(), parts: vec![] }];
    for say in ["", "   ", "a", "onu kapat", "İĞÜ 🌙 日本語 \u{0}\u{301}", "'", "''''", "\"açık", "…", "az önceki\tşeyi\n\nsil", &"uzun ".repeat(400), &"x".repeat(5000)] {
        for past in [&before[..], &before[..1], &[]] {
            let r = m.ask(say, past);
            assert!((0.0..=1.0).contains(&r.sure) && r.jobs.len() <= 3, "{say}: {r:?}");
            assert_eq!(r, m.ask(say, past), "the same is said twice");
        }
    }
    assert!(m.ask(&"uzun ".repeat(400), &[]).jobs.is_empty(), "too long to be read whole");
    let m = std::sync::Arc::new(m);
    let many: Vec<_> = (0..6).map(|_| { let m = m.clone(); std::thread::spawn(move || m.ask("moon kapat ve not al", &[])) }).collect();
    let all: Vec<_> = many.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(all.windows(2).all(|p| p[0] == p[1]), "asked by six at once");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_pack_that_is_not_right_is_refused() {
    let (w, b) = (words(), weights());
    assert!(why(&put("short", &w, &[&b[..b.len() - 1]])).contains("cut short"));
    assert!(why(&put("long", &w, &[&b, b"x"])).contains("more in them"));
    assert!(why(&put("gap", &w, &[])).contains("cut short"));
    assert!(why(&put("other", b"PK\x03\x04 something else", &[&b])).contains("not of a model"));
    let mut later = w.clone();
    later[4] = 2;
    assert!(why(&put("later", &later, &[&b])).contains("engine 2"));
    assert!(why(&put("more", &[&w[..], b"x"].concat(), &[&b])).contains("more in it"));
    assert!(why(&std::env::temp_dir().join("moonluna-not-there")).contains("words.bin"));
    for n in (0..w.len()).step_by(37) {
        assert!(!why(&put("cut", &w[..n], &[&b])).is_empty(), "cut at {n}");
    }
}

#[test]
fn wrong_numbers_in_the_list_bring_nothing_down() {
    let (w, b, mut d) = (words(), weights(), Dice(5));
    for i in 0..300 {
        let mut bad = w.clone();
        let at = (d.next() % if i % 2 == 0 { 100 } else { bad.len() as u64 }) as usize;
        bad[at] = d.next() as u8;
        let dir = put("bad", &bad, &[&b]);
        if let Ok(m) = Model::open(&dir) {
            m.ask("onu kapat ve not al", &[]);
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}

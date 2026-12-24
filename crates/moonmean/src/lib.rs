//! What a sentence asks for when it is said in no fixed way: "biri kapıda, dursun şu müzik" stops the music. A small language
//! model of our own (MiniLM, trained further on commands; see scripts/meaning) picks one action out of a list and marks the
//! words it is about. It runs here on one thread of the processor, in a few hundredths of a second, needs no other program, and
//! can be let go of when nothing has been said for a while: it is read from the disk again faster than a word is spoken.
//!

use std::collections::HashMap;

const HEADS: usize = 12;
/// The most pieces of a sentence that are read, and the most of its letters looked at.
const PIECES: usize = 48;
const LETTERS: usize = 400;

/// What was understood: the action by its name in the model, the words it is about as they were said ("" when none), and how sure.
#[derive(Debug, Clone, PartialEq)]
pub struct Meant {
    pub what: String,
    pub about: String,
    pub sure: f32,
}

/// Numbers kept in a byte each, with one scale for a row.
struct Mat {
    cols: usize,
    scale: Vec<f32>,
    w: Vec<i8>,
}

struct Linear {
    m: Mat,
    bias: Vec<f32>,
}

struct Norm {
    w: Vec<f32>,
    b: Vec<f32>,
}

struct Layer {
    q: Linear,
    k: Linear,
    v: Linear,
    o: Linear,
    n1: Norm,
    up: Linear,
    down: Linear,
    n2: Norm,
}

pub struct Model {
    dim: usize,
    pieces: HashMap<String, (u32, f32)>,
    longest: usize,
    unknown: f32,
    names: Vec<String>,
    words: Mat,
    place: Vec<f32>,
    n0: Norm,
    layers: Vec<Layer>,
    pick: Linear,
    mark: Linear,
}

/// Reads the file from its start; every take fails when the file is too short.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        if n > self.0.len() {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn u32(&mut self) -> Option<usize> {
        Some(u32::from_le_bytes(self.take(4)?.try_into().ok()?) as usize)
    }
    fn floats(&mut self, n: usize) -> Option<Vec<f32>> {
        Some(self.take(n.checked_mul(4)?)?.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
    }
    fn text(&mut self) -> Option<String> {
        let n = self.take(1)?[0] as usize;
        String::from_utf8(self.take(n)?.to_vec()).ok()
    }
    fn mat(&mut self, rows: usize, cols: usize) -> Option<Mat> {
        let scale = self.floats(rows)?;
        let w = self.take(rows.checked_mul(cols)?)?.iter().map(|b| *b as i8).collect();
        Some(Mat { cols, scale, w })
    }
    fn linear(&mut self, rows: usize, cols: usize) -> Option<Linear> {
        Some(Linear { m: self.mat(rows, cols)?, bias: self.floats(rows)? })
    }
    fn norm(&mut self, n: usize) -> Option<Norm> {
        Some(Norm { w: self.floats(n)?, b: self.floats(n)? })
    }
}

impl Model {
    /// The model as `scripts/meaning/pack.py` writes it. Nothing for a file that is not one, or is cut short.
    pub fn read(bytes: &[u8]) -> Option<Model> {
        let mut r = Reader(bytes);
        if r.take(4)? != b"MMN1" {
            return None;
        }
        let (layers, dim, n, classes, places) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?);
        if dim == 0 || dim % HEADS != 0 || dim > 4096 || layers > 48 || places < PIECES || n > 1_000_000 || classes == 0 || classes > 1000 {
            return None;
        }
        let mut pieces = HashMap::with_capacity(n);
        let mut unknown = f32::MAX;
        for i in 0..n {
            let p = r.text()?;
            let score = r.floats(1)?[0];
            unknown = unknown.min(score);
            pieces.insert(p, (i as u32, score));
        }
        let names = (0..classes).map(|_| r.text()).collect::<Option<Vec<_>>>()?;
        let words = r.mat(n, dim)?;
        let place = r.floats(places * dim)?;
        let n0 = r.norm(dim)?;
        let layers = (0..layers)
            .map(|_| {
                Some(Layer {
                    q: r.linear(dim, dim)?,
                    k: r.linear(dim, dim)?,
                    v: r.linear(dim, dim)?,
                    o: r.linear(dim, dim)?,
                    n1: r.norm(dim)?,
                    up: r.linear(dim * 4, dim)?,
                    down: r.linear(dim, dim * 4)?,
                    n2: r.norm(dim)?,
                })
            })
            .collect::<Option<Vec<_>>>()?;
        let pick = r.linear(classes, dim)?;
        let mark = r.linear(1, dim)?;
        let longest = pieces.keys().map(|p| p.chars().count()).max()?;
        r.0.is_empty().then_some(Model { dim, pieces, longest, unknown: unknown - 10.0, names, words, place, n0, layers, pick, mark })
    }

    /// A word cut into the pieces the model knows, the likeliest way there is.
    fn cut(&self, word: &str) -> Vec<u32> {
        let c: Vec<char> = std::iter::once('▁').chain(word.chars()).collect();
        let mut best = vec![(f32::MIN, 0usize, 0u32); c.len() + 1];
        best[0].0 = 0.0;
        let mut s = String::new();
        for i in 0..c.len() {
            let here = best[i].0;
            s.clear();
            for j in i..c.len().min(i + self.longest) {
                s.push(c[j]);
                if let Some((id, score)) = self.pieces.get(&s) {
                    if here + score > best[j + 1].0 {
                        best[j + 1] = (here + score, i, *id);
                    }
                }
            }
            if here + self.unknown > best[i + 1].0 {
                best[i + 1] = (here + self.unknown, i, 3);
            }
        }
        let mut out = Vec::new();
        let mut j = c.len();
        while j > 0 {
            out.push(best[j].2);
            j = best[j].1;
        }
        out.reverse();
        out
    }

    /// What `text` asks for.
    pub fn ask(&self, text: &str) -> Option<Meant> {
        let mut ids = vec![0u32];
        let mut first = Vec::new();
        let said = words(text);
        for (w, _, _) in &said {
            let p = self.cut(w);
            if ids.len() + p.len() >= PIECES {
                break;
            }
            first.push(ids.len());
            ids.extend(p);
        }
        if first.is_empty() {
            return None;
        }
        ids.push(2);
        let (n, d) = (ids.len(), self.dim);
        let mut x = vec![0f32; n * d];
        for (i, id) in ids.iter().enumerate() {
            let at = *id as usize;
            for (k, v) in x[i * d..(i + 1) * d].iter_mut().enumerate() {
                *v = self.words.w[at * d + k] as f32 * self.words.scale[at] + self.place[i * d + k];
            }
        }
        self.n0.on(&mut x);
        for l in &self.layers {
            l.on(&mut x, n, d);
        }
        // which action: the mean of all the pieces
        let mut mean = vec![0f32; d];
        for row in x.chunks_exact(d) {
            mean.iter_mut().zip(row).for_each(|(m, v)| *m += v / n as f32);
        }
        let mut p = self.pick.on(&mean, 1);
        soft(&mut p);
        let (at, sure) = p.iter().copied().enumerate().max_by(|a, b| a.1.total_cmp(&b.1))?;
        // the words it is about: from the first one marked to the last
        let marks = self.mark.on(&x, n);
        let on: Vec<usize> = first.iter().enumerate().filter(|(_, f)| marks[**f] > 0.0).map(|(i, _)| i).collect();
        let about = match (on.first(), on.last()) {
            (Some(a), Some(b)) => text[said[*a].1..said[*b].2].to_string(),
            _ => String::new(),
        };
        Some(Meant { what: self.names[at].clone(), about, sure })
    }
}

impl Norm {
    fn on(&self, x: &mut [f32]) {
        let d = self.w.len();
        for row in x.chunks_exact_mut(d) {
            let mean = row.iter().sum::<f32>() / d as f32;
            let var = row.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / d as f32;
            let s = 1.0 / (var + 1e-12).sqrt();
            for ((v, w), b) in row.iter_mut().zip(&self.w).zip(&self.b) {
                *v = (*v - mean) * s * w + b;
            }
        }
    }
}

impl Linear {
    /// `x` is `n` rows of what goes in; `n` rows of what comes out.
    fn on(&self, x: &[f32], n: usize) -> Vec<f32> {
        let (rows, cols) = (self.bias.len(), self.m.cols);
        let mut out = vec![0f32; n * rows];
        let mut buf = vec![0f32; cols];
        for r in 0..rows {
            let w = &self.m.w[r * cols..(r + 1) * cols];
            buf.iter_mut().zip(w).for_each(|(b, w)| *b = *w as f32);
            for i in 0..n {
                out[i * rows + r] = dot(&buf, &x[i * cols..(i + 1) * cols]) * self.m.scale[r] + self.bias[r];
            }
        }
        out
    }
}

impl Layer {
    fn on(&self, x: &mut [f32], n: usize, d: usize) {
        let (q, k, v) = (self.q.on(x, n), self.k.on(x, n), self.v.on(x, n));
        let h = d / HEADS;
        let root = 1.0 / (h as f32).sqrt();
        let mut seen = vec![0f32; n * d];
        let mut at = vec![0f32; n];
        for head in 0..HEADS {
            let part = |i: usize| i * d + head * h..i * d + head * h + h;
            for i in 0..n {
                for j in 0..n {
                    at[j] = dot(&q[part(i)], &k[part(j)]) * root;
                }
                soft(&mut at);
                for j in 0..n {
                    let a = at[j];
                    seen[part(i)].iter_mut().zip(&v[part(j)]).for_each(|(s, v)| *s += a * v);
                }
            }
        }
        add(x, &self.o.on(&seen, n));
        self.n1.on(x);
        let mut up = self.up.on(x, n);
        up.iter_mut().for_each(|v| *v = gelu(*v));
        add(x, &self.down.on(&up, n));
        self.n2.on(x);
    }
}

fn add(x: &mut [f32], y: &[f32]) {
    x.iter_mut().zip(y).for_each(|(a, b)| *a += b);
}

fn soft(x: &mut [f32]) {
    let top = x.iter().copied().fold(f32::MIN, f32::max);
    x.iter_mut().for_each(|v| *v = (*v - top).exp());
    let sum: f32 = x.iter().sum();
    x.iter_mut().for_each(|v| *v /= sum);
}

/// The smooth step between the layers, x·Φ(x), by a formula right to seven places (Abramowitz and Stegun 7.1.26).
fn gelu(x: f32) -> f32 {
    let z = x.abs() * std::f32::consts::FRAC_1_SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let erf = 1.0 - t * (0.254_829_6 + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4)))) * (-z * z).exp();
    0.5 * x * (1.0 + if x < 0.0 { -erf } else { erf })
}

fn dot(a: &[f32], b: &[f32]) -> f32 {
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
        // SAFETY: the processor has what the function is built for, looked at just now.
        return unsafe { dot_wide(a, b) };
    }
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn dot_wide(a: &[f32], b: &[f32]) -> f32 {
    use std::arch::x86_64::*;
    let mut s = [_mm256_setzero_ps(); 4];
    let (mut p, mut q) = (a.chunks_exact(32), b.chunks_exact(32));
    for (x, y) in (&mut p).zip(&mut q) {
        for (i, s) in s.iter_mut().enumerate() {
            // SAFETY: both pieces are 32 numbers long, and `i` goes to 3.
            *s = unsafe { _mm256_fmadd_ps(_mm256_loadu_ps(x.as_ptr().add(i * 8)), _mm256_loadu_ps(y.as_ptr().add(i * 8)), *s) };
        }
    }
    let all = _mm256_add_ps(_mm256_add_ps(s[0], s[1]), _mm256_add_ps(s[2], s[3]));
    let mut out = [0f32; 8];
    // SAFETY: there is room for eight.
    unsafe { _mm256_storeu_ps(out.as_mut_ptr(), all) };
    out.iter().sum::<f32>() + p.remainder().iter().zip(q.remainder()).map(|(x, y)| x * y).sum::<f32>()
}

/// Small letters the Turkish way, as the model was taught.
fn low(c: char, out: &mut String) {
    match c {
        'İ' => out.push('i'),
        'I' => out.push('ı'),
        '’' | '‘' | '`' => out.push('\''),
        _ => out.extend(c.to_lowercase()),
    }
}

/// The words of a sentence without the marks around them, and where each stands in it.
fn words(text: &str) -> Vec<(String, usize, usize)> {
    let mut out = Vec::new();
    let end = text.char_indices().nth(LETTERS).map_or(text.len(), |(i, _)| i);
    let mut from = None;
    for (i, c) in text[..end].char_indices().chain([(end, ' ')]) {
        if !c.is_whitespace() {
            from.get_or_insert(i);
            continue;
        }
        let Some(a) = from.take() else { continue };
        let w = &text[a..i];
        let left = w.trim_start_matches(|c: char| !c.is_alphanumeric());
        let a = a + w.len() - left.len();
        let w = left.trim_end_matches(|c: char| !c.is_alphanumeric() && c != '%');
        if !w.is_empty() {
            let mut s = String::with_capacity(w.len());
            w.chars().for_each(|c| low(c, &mut s));
            out.push((s, a, a + w.len()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SURE: f32 = 0.7;
    fn held() -> Model {
        let own = concat!(env!("CARGO_MANIFEST_DIR"), "/model/moon-meaning.bin").to_string();
        Model::read(&std::fs::read(std::env::var("MEAN_MODEL").unwrap_or(own)).unwrap()).unwrap()
    }

    /// What a sentence loses when it is typed in a hurry or heard badly: its marks, its Turkish letters, a letter of a long word.
    /// `luck` says which.
    fn hurried(text: &str, luck: u64) -> String {
        let mut t: String = text.chars().filter(|c| !",.!?;:…\"".contains(*c)).collect();
        if luck & 1 == 0 {
            t = t.chars().map(|c| match c { 'ı' => 'i', 'İ' => 'I', 'ş' => 's', 'Ş' => 'S', 'ğ' => 'g', 'ç' => 'c', 'Ç' => 'C', 'ö' => 'o', 'Ö' => 'O', 'ü' => 'u', 'Ü' => 'U', c => c }).collect();
        }
        if luck & 6 == 0 {
            let mut w: Vec<String> = t.split(' ').map(String::from).collect();
            let n = w.len();
            let one = &mut w[(luck >> 8) as usize % n];
            if one.chars().count() > 5 {
                let mut c: Vec<char> = one.chars().collect();
                c.swap(2, 3);
                *one = c.into_iter().collect();
            }
            t = w.join(" ");
        }
        t
    }

    /// 775 sentences of forty invented people: shy, rude, hurried, long-winded, young and old. Another model wrote them and none was
    /// trained on. They are asked as written, and again as if typed in a hurry, each time spoiled in another way, so nothing here can
    /// be learned by heart. Another list, an action and a sentence on each line with a tab between: `MEAN_SAID=<file> cargo test
    /// many_people -- --nocapture`.
    #[test]
    fn many_people() {
        let m = held();
        let own = std::env::var("MEAN_SAID").ok();
        let t = match &own {
            Some(f) => std::fs::read_to_string(f).unwrap(),
            None => include_str!("../model/people.txt").to_string(),
        };
        let rows: Vec<(&str, &str)> = t.lines().filter_map(|l| l.split_once('\t')).collect();
        let mut luck = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64 | 1;
        println!("luck {luck}");
        let mut spoiled = Vec::new();
        for r in &rows {
            luck ^= luck << 13;
            luck ^= luck >> 7;
            luck ^= luck << 17;
            spoiled.push((r.0, hurried(r.1, luck)));
        }
        let plain = tally(&m, &rows, true);
        let hurry = tally(&m, &spoiled.iter().map(|r| (r.0, r.1.as_str())).collect::<Vec<_>>(), false);
        println!("as written: right {}, wrong {}; in a hurry: right {}, wrong {}; of {}", plain.0, plain.1, hurry.0, hurry.1, rows.len());
        if own.is_none() {
            let part = |n: usize| n as f32 / rows.len() as f32;
            assert!(part(plain.0) >= 0.62 && part(plain.1) <= 0.07, "as written");
            assert!(part(hurry.0) >= 0.52 && part(hurry.1) <= 0.09, "in a hurry");
        }
    }

    /// How often what was meant would be done, and how often something else; the rest goes to the big model.
    fn tally(m: &Model, rows: &[(&str, &str)], tell: bool) -> (usize, usize) {
        let part = rows.len().div_ceil(6).max(1);
        let said: Vec<(String, f32)> = std::thread::scope(|s| {
            let jobs: Vec<_> = rows.chunks(part).map(|c| s.spawn(|| c.iter().map(|r| m.ask(r.1).map_or((String::new(), 0.0), |a| (a.what, a.sure))).collect::<Vec<_>>())).collect();
            jobs.into_iter().flat_map(|j| j.join().unwrap()).collect()
        });
        let (mut right, mut wrong) = (0, 0);
        let mut by: std::collections::BTreeMap<&str, [usize; 3]> = Default::default();
        for ((want, text), (got, sure)) in rows.iter().zip(&said) {
            let acts = got != "chat" && *sure >= SURE;
            let e = by.entry(want).or_default();
            e[0] += 1;
            if acts && got == want {
                (right, e[1]) = (right + 1, e[1] + 1);
            } else if acts {
                (wrong, e[2]) = (wrong + 1, e[2] + 1);
                if tell {
                    println!("  {want} -> {got} {sure:.2}: {text}");
                }
            }
        }
        if tell {
            for (k, e) in &by {
                println!("{k:14} of {:4}: done right {:4}, wrong {:3}, left to the model {:4}", e[0], e[1], e[2], e[0] - e[1] - e[2]);
            }
        }
        (right, wrong)
    }

    #[test]
    fn a_file_that_is_no_model_is_refused() {
        assert!(Model::read(b"").is_none());
        assert!(Model::read(b"MMN1").is_none());
        let whole = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/model/moon-meaning.bin")).unwrap();
        assert!(Model::read(&whole[..whole.len() - 1]).is_none(), "cut short");
        assert!(Model::read(&whole).is_some());
    }

    #[test]
    fn words_stand_where_they_were_said() {
        let t = "  Hey, IŞIK’ı aç! %50";
        let w = words(t);
        assert_eq!(w.iter().map(|w| w.0.as_str()).collect::<Vec<_>>(), ["hey", "ışık'ı", "aç", "50"]);
        assert_eq!(&t[w[1].1..w[1].2], "IŞIK’ı");
        assert!(words("?! …").is_empty());
        // long, odd or empty text neither fails nor takes long
        let m = held();
        for t in ["", "   ", "🙂🙂", &"a".repeat(5000), &"ş ".repeat(5000)] {
            let _ = m.ask(t);
        }
    }

    /// The exam: every sentence with what it asks for, none of them ever used to teach the model.
    #[test]
    fn it_understands_what_is_said_freely() {
        let m = held();
        let (mut ok, mut all, mut wrong, mut done, mut arg, mut args) = (0, 0, 0, 0, 0, 0);
        let mut second = (0, 0);
        let mut later = false;
        let t0 = std::time::Instant::now();
        for l in include_str!("../model/exam.txt").lines() {
            if l.starts_with("# the second") {
                later = true;
            }
            let Some((what, rest)) = l.split_once('|') else { continue };
            let (say, about) = rest.split_once(" => ").unwrap_or((rest, ""));
            let g = m.ask(say).unwrap();
            let right = g.what == what;
            all += 1;
            ok += right as usize;
            second = if later { (second.0 + right as usize, second.1 + 1) } else { second };
            if g.sure >= SURE && g.what != "chat" {
                done += 1;
                wrong += !right as usize;
            }
            if right && !about.is_empty() {
                args += 1;
                arg += (g.about == about) as usize;
            }
            if !right || (!about.is_empty() && g.about != about) {
                println!("{}{say} -> {g:?} (want {what} {about:?})", if later { "2: " } else { "" });
            }
        }
        println!("{ok}/{all} right, second paper {second:?}, {wrong} of {done} done were wrong, {arg}/{args} words, {:?} each", t0.elapsed() / all as u32);
        assert!(ok * 100 >= all * 92, "{ok}/{all}");
        assert!(wrong * 100 <= done * 4, "{wrong}/{done}");
    }
}

//! The sums. Weights are whole numbers of one byte with a scale for each row; what runs through them are ordinary numbers.

use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

type Task = Box<dyn FnOnce() + Send + 'static>;

struct PoolInner {
    work: Vec<Sender<Task>>,
    done: Receiver<bool>,
    hands: Vec<JoinHandle<()>>,
}

/// Persistent worker pool reused across questions so threads are not respawned per sentence.
pub struct Pool {
    inner: Mutex<PoolInner>,
}
impl Pool {
    /// How many hands are used when nobody says otherwise.
    pub fn usual() -> usize {
        std::thread::available_parallelism().map_or(1, |c| c.get() / 2).clamp(1, 4)
    }
    /// Creates a reusable pool with up to `most` total threads (including the caller).
    pub fn new(n: usize, most: usize) -> Pool {
        let (tell, done) = channel();
        let (mut work, mut hands) = (Vec::new(), Vec::new());
        for _ in 1..if n < 8 { most.min(2) } else { most.min(16) } {
            let (give, take) = channel::<Task>();
            let tell = tell.clone();
            let hand = std::thread::Builder::new().name("moonluna".into()).spawn(move || {
                for t in take {
                    let fine = std::panic::catch_unwind(std::panic::AssertUnwindSafe(t)).is_ok();
                    if tell.send(fine).is_err() {
                        return;
                    }
                }
            });
            // no helper to be had: the work is done with fewer
            if let Ok(hand) = hand {
                work.push(give);
                hands.push(hand);
            }
        }
        Pool { inner: Mutex::new(PoolInner { work, done, hands }) }
    }

    /// Has `f` run once for each piece of `rows`, side by side, and gives back what they made, in order.
    fn split<T: Send>(&self, rows: usize, f: impl Fn(std::ops::Range<usize>) -> T + Sync) -> Vec<T> {
        let inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        let k = (inner.work.len() + 1).min(rows.max(1));
        let part = |i: usize| rows * i / k..rows * (i + 1) / k;
        let mut out: Vec<Option<T>> = (0..k).map(|_| None).collect();
        let (mine, theirs) = out.split_first_mut().expect("at least one");
        let (mut sent, mut back) = (0, Vec::new());
        for (i, (o, give)) in theirs.iter_mut().zip(&inner.work).enumerate() {
            let f = &f;
            let t: Box<dyn FnOnce() + Send + '_> = Box::new(move || *o = Some(f(part(i + 1))));
            // SAFETY: the task leans on `f` and `out`, which outlive it: this function does not return, and does not unwind past
            // them, before every task that was handed out has said that it is over (the loop below).
            let t: Task = unsafe { std::mem::transmute::<Box<dyn FnOnce() + Send + '_>, Task>(t) };
            // a hand that is gone gives the task back, and it is done here
            match give.send(t) {
                Ok(()) => sent += 1,
                Err(t) => back.push(t.0),
            }
        }
        let own = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            back.into_iter().for_each(|t| t());
            f(part(0))
        }));
        let fine = (0..sent).fold(true, |a, _| inner.done.recv().expect("a helper is gone") && a);
        match own {
            Ok(v) if fine => *mine = Some(v),
            _ => panic!("a helper failed"),
        }
        out.into_iter().map(|v| v.expect("every piece was made")).collect()
    }
}
impl Drop for Pool {
    fn drop(&mut self) {
        if let Ok(inner) = self.inner.get_mut() {
            inner.work.clear();
            for h in inner.hands.drain(..) {
                let _ = h.join();
            }
        }
    }
}

/// Backing storage for quantized matrix weights: either a slice of a memory-mapped file or an owned buffer.
pub enum Weights {
    Owned(Vec<i8>),
    Shared { buf: Arc<dyn AsRef<[u8]> + Send + Sync>, offset: usize, len: usize },
}
impl Weights {
    pub fn as_slice(&self) -> &[i8] {
        match self {
            Weights::Owned(v) => v.as_slice(),
            Weights::Shared { buf, offset, len } => {
                let bytes = buf.as_ref().as_ref();
                let s = &bytes[*offset..*offset + *len];
                // SAFETY: `i8` has alignment 1 and identical layout to `u8`.
                unsafe { std::slice::from_raw_parts(s.as_ptr().cast::<i8>(), s.len()) }
            }
        }
    }
}

pub struct Matrix {
    pub rows: usize,
    pub cols: usize,
    pub scale: Vec<f32>,
    pub bias: Option<Vec<f32>>,
    pub w: Weights,
}
impl Matrix {
    /// One row as it is.
    pub fn row(&self, r: usize, to: &mut [f32]) {
        let s = self.scale[r];
        let w = self.w.as_slice();
        to.iter_mut().zip(&w[r * self.cols..(r + 1) * self.cols]).for_each(|(t, w)| *t = *w as f32 * s);
    }

    /// `x` is `n` rows of what goes in; `n` rows of what comes out.
    pub fn on(&self, x: &[f32], n: usize, pool: &Pool) -> Vec<f32> {
        debug_assert_eq!(x.len(), n * self.cols);
        if n == 0 || self.rows == 0 {
            return vec![0f32; n * self.rows];
        }
        let w = self.w.as_slice();
        let some = |rows: std::ops::Range<usize>| {
            let mut out = vec![0f32; rows.len() * n];
            for (r, out) in rows.zip(out.chunks_exact_mut(n)) {
                line(&w[r * self.cols..(r + 1) * self.cols], self.scale[r], x, out);
                if let Some(b) = &self.bias {
                    out.iter_mut().for_each(|o| *o += b[r]);
                }
            }
            out
        };
        // too little to share
        let parts = if self.rows * self.cols * n < 400_000 { vec![some(0..self.rows)] } else { pool.split(self.rows, some) };
        let mut out = vec![0f32; n * self.rows];
        for (r, line) in parts.iter().flat_map(|p| p.chunks_exact(n)).enumerate() {
            line.iter().enumerate().for_each(|(i, v)| out[i * self.rows + r] = *v);
        }
        out
    }
}

/// How far each pair of numbers is turned at each place of the sentence.
pub fn turns(freq: &[f32], n: usize) -> Vec<(f32, f32)> {
    (0..n).flat_map(|i| freq.iter().map(move |f| (i as f32 * f).sin_cos())).collect()
}

/// Every piece looks at the others, no farther than `far`.
pub fn attend(qkv: &[f32], n: usize, d: usize, heads: usize, turns: &[(f32, f32)], far: usize) -> Vec<f32> {
    let h = d / heads;
    let half = h / 2;
    let root = 1.0 / (h as f32).sqrt();
    let mut out = vec![0f32; n * d];
    let (mut q, mut k, mut at) = (vec![0f32; n * h], vec![0f32; n * h], vec![0f32; n]);
    for head in 0..heads {
        for i in 0..n {
            let row = &qkv[i * 3 * d..(i + 1) * 3 * d];
            let t = &turns[i * half..(i + 1) * half];
            for (to, from) in [(&mut q, &row[head * h..(head + 1) * h]), (&mut k, &row[d + head * h..d + (head + 1) * h])] {
                let to = &mut to[i * h..(i + 1) * h];
                for (j, (sin, cos)) in t.iter().enumerate() {
                    let (a, b) = (from[j], from[j + half]);
                    to[j] = a * cos - b * sin;
                    to[j + half] = b * cos + a * sin;
                }
            }
        }
        for i in 0..n {
            let (a, b) = (i.saturating_sub(far), (i + far + 1).min(n));
            for j in a..b {
                at[j] = dot(&q[i * h..(i + 1) * h], &k[j * h..(j + 1) * h]) * root;
            }
            soft(&mut at[a..b]);
            let to = &mut out[i * d + head * h..i * d + (head + 1) * h];
            for j in a..b {
                let v = &qkv[j * 3 * d + 2 * d + head * h..j * 3 * d + 2 * d + (head + 1) * h];
                to.iter_mut().zip(v).for_each(|(t, v)| *t += at[j] * v);
            }
        }
    }
    out
}

pub fn add(x: &mut [f32], y: &[f32]) {
    x.iter_mut().zip(y).for_each(|(a, b)| *a += b);
}

/// Numbers made into shares of one.
pub fn soft(x: &mut [f32]) {
    let top = x.iter().copied().fold(f32::MIN, f32::max);
    x.iter_mut().for_each(|v| *v = (*v - top).exp());
    let sum: f32 = x.iter().sum();
    x.iter_mut().for_each(|v| *v /= sum);
}

/// The smooth step between the layers, x·Φ(x), by a formula right to seven places (Abramowitz and Stegun 7.1.26).
pub fn gelu(x: f32) -> f32 {
    let z = x.abs() * std::f32::consts::FRAC_1_SQRT_2;
    let t = 1.0 / (1.0 + 0.327_591_1 * z);
    let erf = 1.0 - t * (0.254_829_6 + t * (-0.284_496_74 + t * (1.421_413_7 + t * (-1.453_152 + t * 1.061_405_4)))) * (-z * z).exp();
    0.5 * x * (1.0 + if x < 0.0 { -erf } else { erf })
}

/// One row of weights with every row of `x`, converting `i8` weights directly inside registers.
fn line(w: &[i8], scale: f32, x: &[f32], out: &mut [f32]) {
    assert!(x.len() == out.len() * w.len());
    #[cfg(target_arch = "x86_64")]
    if is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") {
        // SAFETY: the processor has what the function is built for, and the lengths were looked at just now.
        return unsafe { line_wide(w, scale, x, out) };
    }
    for (o, xr) in out.iter_mut().zip(x.chunks_exact(w.len())) {
        *o = w.iter().zip(xr).map(|(&wi, &xi)| wi as f32 * xi).sum::<f32>() * scale;
    }
}

/// Fused i8 -> f32 dot products with no scratch buffer: four rows of `x` at a time, 16 weights per step.
/// # Safety
/// `x` holds `out.len()` rows of length `w.len()`, and the processor has AVX2 and FMA.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn line_wide(w: &[i8], scale: f32, x: &[f32], out: &mut [f32]) {
    use std::arch::x86_64::*;
    let (n, even) = (w.len(), w.len() / 16 * 16);
    let sum = |v: __m256| {
        let v = _mm_add_ps(_mm256_castps256_ps128(v), _mm256_extractf128_ps::<1>(v));
        let v = _mm_add_ps(v, _mm_movehl_ps(v, v));
        _mm_cvtss_f32(_mm_add_ss(v, _mm_movehdup_ps(v)))
    };
    let mut fours = out.chunks_exact_mut(4);
    let mut at = 0;
    for four in &mut fours {
        let mut a = [_mm256_setzero_ps(); 4];
        let mut b = [_mm256_setzero_ps(); 4];
        for i in (0..even).step_by(16) {
            // SAFETY: `i + 16` is within a row, and row `at + 3` is within `x`.
            unsafe {
                let p = _mm256_cvtepi32_ps(_mm256_cvtepi8_epi32(_mm_loadl_epi64(w.as_ptr().add(i).cast())));
                let q = _mm256_cvtepi32_ps(_mm256_cvtepi8_epi32(_mm_loadl_epi64(w.as_ptr().add(i + 8).cast())));
                for k in 0..4 {
                    let xp = x.as_ptr().add((at + k) * n + i);
                    a[k] = _mm256_fmadd_ps(p, _mm256_loadu_ps(xp), a[k]);
                    b[k] = _mm256_fmadd_ps(q, _mm256_loadu_ps(xp.add(8)), b[k]);
                }
            }
        }
        for (k, o) in four.iter_mut().enumerate() {
            let rest = (at + k) * n;
            let tail: f32 = (even..n).map(|i| w[i] as f32 * x[rest + i]).sum();
            *o = (sum(_mm256_add_ps(a[k], b[k])) + tail) * scale;
        }
        at += 4;
    }
    for o in fours.into_remainder() {
        let xr = &x[at * n..(at + 1) * n];
        let mut a = _mm256_setzero_ps();
        let mut b = _mm256_setzero_ps();
        for i in (0..even).step_by(16) {
            // SAFETY: `i + 16` is within both slices.
            unsafe {
                let p = _mm256_cvtepi32_ps(_mm256_cvtepi8_epi32(_mm_loadl_epi64(w.as_ptr().add(i).cast())));
                let q = _mm256_cvtepi32_ps(_mm256_cvtepi8_epi32(_mm_loadl_epi64(w.as_ptr().add(i + 8).cast())));
                let xp = xr.as_ptr().add(i);
                a = _mm256_fmadd_ps(p, _mm256_loadu_ps(xp), a);
                b = _mm256_fmadd_ps(q, _mm256_loadu_ps(xp.add(8)), b);
            }
        }
        let tail: f32 = (even..n).map(|i| w[i] as f32 * xr[i]).sum();
        *o = (sum(_mm256_add_ps(a, b)) + tail) * scale;
        at += 1;
    }
}

pub fn dot(a: &[f32], b: &[f32]) -> f32 {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shared_work_is_the_same_as_work_done_alone() {
        let raw: Vec<i8> = (0..97 * 130).map(|i| (i * 31 % 255) as u8 as i8).collect();
        let m = Matrix { rows: 97, cols: 130, scale: (0..97).map(|i| 0.01 + i as f32 * 1e-4).collect(), bias: Some((0..97).map(|i| i as f32).collect()), w: Weights::Owned(raw.clone()) };
        let x: Vec<f32> = (0..40 * 130).map(|i| ((i * 7) % 13) as f32 - 6.0).collect();
        let (many, out) = (Pool::new(40, 4), m.on(&x, 40, &Pool { inner: Mutex::new(PoolInner { work: vec![], done: channel().1, hands: vec![] }) }));
        assert_eq!(m.on(&x, 40, &many), out);
        assert!(m.on(&[], 0, &many).is_empty());
        let by_hand: f32 = (0..130).map(|c| raw[5 * 130 + c] as f32 * m.scale[5] * x[3 * 130 + c]).sum::<f32>() + 5.0;
        assert!((out[3 * 97 + 5] - by_hand).abs() < 0.01);
        // Remainder rows (not divisible by 4) match scalar too.
        let out3 = m.on(&x[..3 * 130], 3, &many);
        let by_hand3: f32 = (0..130).map(|c| raw[7 * 130 + c] as f32 * m.scale[7] * x[2 * 130 + c]).sum::<f32>() + 7.0;
        assert!((out3[2 * 97 + 7] - by_hand3).abs() < 0.01);
    }

    #[test]
    fn a_helper_that_fails_does_not_leave_the_rest_waiting() {
        let p = Pool::new(40, 4);
        for bad in 0..2 {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| p.split(100, |r| assert!(!r.contains(&(bad * 99)), "on purpose"))));
            assert!(r.is_err());
        }
        assert_eq!(p.split(10, |r| r.len()).iter().sum::<usize>(), 10);
    }

    #[test]
    fn the_smooth_step_and_shares() {
        assert!((gelu(1.0) - 0.841_344_7).abs() < 1e-6 && (gelu(-1.0) + 0.158_655_3).abs() < 1e-6 && gelu(0.0) == 0.0);
        let mut x = [1.0, 2.0, 3.0];
        soft(&mut x);
        assert!((x.iter().sum::<f32>() - 1.0).abs() < 1e-6 && x[2] > x[1] && x[1] > x[0]);
    }
}

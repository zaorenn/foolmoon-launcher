//! What a voice sounds like, as 256 numbers. The model is Resemble AI's voice encoder (MIT): three layers with a memory over a picture
//! of the sound, 1.4 million weights. It runs here on one thread of the processor and needs no other program.

const BANDS: usize = 40;
const WIDE: usize = 256;
const FFT: usize = 400;
const HOP: usize = 160;
const FRAMES: usize = 160;

pub type Print = [f32; WIDE];

/// Weights by columns: a number that comes in is spread over a whole column, which the processor does eight at a time.
struct Matrix {
    rows: usize,
    by_col: Vec<f32>,
}
impl Matrix {
    fn add(&self, x: &[f32], to: &mut [f32]) {
        for (v, col) in x.iter().zip(self.by_col.chunks_exact(self.rows)).filter(|(v, _)| **v != 0.) {
            to.iter_mut().zip(col).for_each(|(t, w)| *t += v * w);
        }
    }
}

pub struct Voice {
    layers: Vec<(Matrix, Matrix, Vec<f32>)>,
    end: (Matrix, Vec<f32>),
    bands: Vec<Vec<(usize, f32)>>,
    hann: Vec<f32>,
    turn: Vec<(f32, f32)>,
}

pub(crate) fn half(b: [u8; 2]) -> f32 {
    let v = u16::from_le_bytes(b);
    let (sign, e, m) = (if v >> 15 == 1 { -1. } else { 1. }, (v >> 10 & 31) as i32, (v & 1023) as f32);
    sign * if e == 0 { m * 2f32.powi(-24) } else { (1. + m / 1024.) * 2f32.powi(e - 15) }
}

struct Reader<'a>(&'a [u8]);
impl Reader<'_> {
    fn count(&mut self) -> Option<usize> {
        let (a, b) = self.0.split_first_chunk::<4>()?;
        self.0 = b;
        Some(u32::from_le_bytes(*a) as usize).filter(|n| *n <= 4096)
    }
    fn many(&mut self, n: usize) -> Option<Vec<f32>> {
        let (a, b) = self.0.split_at_checked(n * 2)?;
        self.0 = b;
        Some(a.chunks_exact(2).map(|c| half([c[0], c[1]])).collect())
    }
    fn matrix(&mut self, rows: usize, cols: usize) -> Option<Matrix> {
        if (self.count()?, self.count()?) != (rows, cols) {
            return None;
        }
        let w = self.many(rows * cols)?;
        Some(Matrix { rows, by_col: (0..cols).flat_map(|c| (0..rows).map(move |r| (r, c))).map(|(r, c)| w[r * cols + c]).collect() })
    }
    fn list(&mut self, n: usize) -> Option<Vec<f32>> {
        (self.count()? == n).then(|| self.many(n)).flatten()
    }
}

impl Voice {
    /// Reads the model; None when it is not one.
    pub fn open(b: &[u8]) -> Option<Voice> {
        let mut r = Reader(b.strip_prefix(b"MWHO1")?);
        let mut w = Vec::new();
        for cols in [BANDS, WIDE, WIDE] {
            w.push((r.matrix(4 * WIDE, cols)?, r.matrix(4 * WIDE, WIDE)?));
        }
        let end = r.matrix(WIDE, WIDE)?;
        let layers = w.into_iter().map(|(a, b)| Some((a, b, r.list(4 * WIDE)?))).collect::<Option<Vec<_>>>()?;
        let end = (end, r.list(WIDE)?);
        let tau = std::f32::consts::TAU;
        Some(Voice { layers, end, bands: bands(), hann: (0..FFT).map(|i| 0.5 - 0.5 * (tau * i as f32 / FFT as f32).cos()).collect(), turn: (0..FFT).map(|i| { let (s, c) = (-tau * i as f32 / FFT as f32).sin_cos(); (c, s) }).collect() })
    }

    /// What 1.6 seconds of speech sound like (less is filled up with quiet), as a vector of length one.
    pub fn print(&self, sound: &[i16]) -> Print {
        let mut mel = vec![0f32; FRAMES * BANDS];
        self.picture(sound, &mut mel);
        #[cfg(target_arch = "x86_64")]
        if std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("fma") {
            // SAFETY: the processor was asked just now
            return unsafe { self.fast(&mel) };
        }
        self.think(&mel)
    }

    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2,fma")]
    unsafe fn fast(&self, mel: &[f32]) -> Print {
        self.think(mel)
    }

    #[inline(always)]
    fn think(&self, mel: &[f32]) -> Print {
        let mut h = [[0f32; WIDE]; 3];
        let mut c = [[0f32; WIDE]; 3];
        let mut g = [0f32; 4 * WIDE];
        for x in mel.chunks_exact(BANDS) {
            for (l, (from_in, from_self, bias)) in self.layers.iter().enumerate() {
                g.copy_from_slice(bias);
                if l == 0 { from_in.add(x, &mut g) } else { from_in.add(&h[l - 1], &mut g) }
                from_self.add(&h[l], &mut g);
                let soft = |v: f32| 1. / (1. + (-v).exp());
                for i in 0..WIDE {
                    c[l][i] = soft(g[WIDE + i]) * c[l][i] + soft(g[i]) * g[2 * WIDE + i].tanh();
                    h[l][i] = soft(g[3 * WIDE + i]) * c[l][i].tanh();
                }
            }
        }
        let mut out: Print = std::array::from_fn(|i| self.end.1[i]);
        self.end.0.add(&h[2], &mut out);
        out.iter_mut().for_each(|v| *v = v.max(0.));
        let long = out.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-9);
        out.map(|v| v / long)
    }

    /// The sound as a picture: how strong each of 40 bands is, a hundred times a second.
    fn picture(&self, sound: &[i16], mel: &mut [f32]) {
        let n = sound.len() as isize;
        if n < FFT as isize {
            return;
        }
        // before its beginning and after its end it is mirrored
        let at = |i: isize| sound[(if i < 0 { -i } else if i >= n { 2 * n - 2 - i } else { i }) as usize] as f32 / 32768.;
        let mut a = vec![(0f32, 0f32); FFT];
        let mut b = a.clone();
        for (f, row) in mel.chunks_exact_mut(BANDS).enumerate().take(1 + sound.len() / HOP) {
            let from = (f * HOP) as isize - FFT as isize / 2;
            a.iter_mut().zip(&self.hann).enumerate().for_each(|(i, (a, w))| *a = (at(from + i as isize) * w, 0.));
            self.waves(&a, 1, &mut b);
            for (to, band) in row.iter_mut().zip(&self.bands) {
                *to = band.iter().map(|(k, w)| (b[*k].0.powi(2) + b[*k].1.powi(2)) * w).sum();
            }
        }
    }

    /// Fourier's sum over every `step`-th number of `x`.
    fn waves(&self, x: &[(f32, f32)], step: usize, to: &mut [(f32, f32)]) {
        let n = to.len();
        if n == 1 {
            to[0] = x[0];
            return;
        }
        let p = if n % 2 == 0 { 2 } else { 5 };
        let m = n / p;
        for (k, part) in to.chunks_exact_mut(m).enumerate() {
            self.waves(&x[k * step..], step * p, part);
        }
        let mul = |a: (f32, f32), b: (f32, f32)| (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0);
        for j in 0..m {
            let mut t = [(0f32, 0f32); 5];
            for (k, t) in t.iter_mut().enumerate().take(p) {
                *t = mul(to[k * m + j], self.turn[k * j * step % FFT]);
            }
            for q in 0..p {
                to[q * m + j] = (0..p).map(|k| mul(t[k], self.turn[k * q * m * step % FFT])).fold((0., 0.), |a, b| (a.0 + b.0, a.1 + b.1));
            }
        }
    }
}

/// The bands: triangles, even in width up to 1 kHz and wider and wider above, each of the same area.
fn bands() -> Vec<Vec<(usize, f32)>> {
    let step = 6.4f32.ln() / 27.;
    let hz = |m: f32| if m < 15. { m * 200. / 3. } else { 1000. * (step * (m - 15.)).exp() };
    let top = 15. + 8f32.ln() / step;
    let edge: Vec<f32> = (0..BANDS + 2).map(|i| hz(top * i as f32 / (BANDS + 1) as f32)).collect();
    edge.windows(3)
        .map(|e| {
            (0..=FFT / 2)
                .filter_map(|k| {
                    let f = k as f32 * 16_000. / FFT as f32;
                    let w = ((f - e[0]) / (e[1] - e[0])).min((e[2] - f) / (e[2] - e[1]));
                    (w > 0.).then_some((k, w * 2. / (e[2] - e[0])))
                })
                .collect()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same sound through the model it was made from (its own program, in Python) gave these.
    #[test]
    fn it_hears_what_the_original_hears() {
        let v = Voice::open(include_bytes!("../model/moon-who.bin")).unwrap();
        let sound: Vec<i16> = (0..25_600)
            .map(|i| {
                let (t, w) = (i as f64 / 16_000., std::f64::consts::TAU);
                let y = 0.3 * (w * (140. * t + 30. * t * t)).sin() + if (w * 3. * t).sin() > 0. { 0.15 * (w * 700. * t).sin() } else { 0. } + 0.05 * (w * 2500. * t).sin();
                (y * 32768.).round() as i16
            })
            .collect();
        let mut mel = vec![0f32; FRAMES * BANDS];
        v.picture(&sound, &mut mel);
        for (got, want) in mel[80 * BANDS..].iter().zip([0.032469835, 8.364165, 9.68078, 0.27130163]) {
            assert!((got - want).abs() < 0.01 * want.max(0.1), "{got} {want}");
        }
        let want = [0.0, 0.05997, 0.0, 0.26429, 0.09394, 0.0, 0.05377, 0.0, 0.0, 0.0, 0.0565, 0.01452, 0.0, 0.15449, 0.10983, 0.05002];
        let got = v.print(&sound);
        for (got, want) in got.iter().step_by(16).zip(want) {
            assert!((got - want).abs() < 0.01, "{got} {want}");
        }
        assert!(v.think(&mel).iter().zip(&got).all(|(a, b)| (a - b).abs() < 1e-3));
        assert!(Voice::open(b"MWHO1").is_none() && Voice::open(b"").is_none());
    }
}

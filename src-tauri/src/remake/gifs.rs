//! A film as a GIF: twelve pictures a second, 640 across at most, half a minute at most. Of each
//! picture only what changed since the one before is written, in colours chosen for just that, so a
//! screen on which little moves makes a small file that is still sharp.

use super::t;
use std::io::BufWriter;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::core::{Interface, Result, HSTRING};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;

const FPS: i64 = 12;
const WIDE: u32 = 640;
const LONGEST: i64 = 30 * 10_000_000;

pub fn from_film(from: &Path, to: &Path, stop: &AtomicBool, at: &mut dyn FnMut(f64)) -> std::result::Result<PathBuf, String> {
    let no = |e: windows::core::Error| {
        crate::logs::write("remake", &format!("gif: {e}"));
        t("Windows bu videoyu açamıyor.", "Windows can't open this film.")
    };
    unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.map_err(no)?;
    let r = (|| {
        let film = Film::open(from).map_err(no)?;
        let file = std::fs::File::create(to).map_err(|e| e.to_string())?;
        let mut g = Gif::new(BufWriter::new(file), film.w as u16, film.h as u16)?;
        let long = film.long.clamp(1, LONGEST);
        // the picture that is on now, and since when, in hundredths of a second
        let mut held: Option<(Vec<u8>, i64)> = None;
        let mut due = 0i64;
        while let Some((when, px)) = film.next().map_err(no)? {
            if stop.load(Relaxed) || when > LONGEST {
                break;
            }
            if when + 10_000 < due {
                continue;
            }
            due = (when * FPS / 10_000_000 + 1) * 10_000_000 / FPS;
            let now = when / 100_000;
            if let Some((p, since)) = held.replace((px, now)) {
                g.add(&p, (now - since).max(2))?;
            }
            at(when as f64 / long as f64);
        }
        if let Some((p, since)) = held {
            g.add(&p, (long / 100_000 - since).clamp(8, 300))?;
        }
        g.end()
    })();
    unsafe {
        let _ = MFShutdown();
    }
    if r.is_err() || stop.load(Relaxed) {
        let _ = std::fs::remove_file(to);
        r?;
        return Err(t("Durduruldu.", "Stopped."));
    }
    Ok(to.to_path_buf())
}

/// The pictures of a film, one after the other, already small.
struct Film {
    reader: IMFSourceReader,
    w: u32,
    h: u32,
    long: i64,
}
const PICTURE: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
impl Film {
    fn open(p: &Path) -> Result<Film> {
        unsafe {
            let mut a = None;
            MFCreateAttributes(&mut a, 1)?;
            let a: IMFAttributes = a.ok_or_else(windows::core::Error::empty)?;
            // turns, scales and changes colours on the way
            a.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
            let reader = MFCreateSourceReaderFromURL(&HSTRING::from(p.as_os_str()), &a)?;
            reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            reader.SetStreamSelection(PICTURE, true)?;
            let own = reader.GetNativeMediaType(PICTURE, 0)?;
            let size = own.GetUINT64(&MF_MT_FRAME_SIZE)?;
            let (mut w, mut h) = ((size >> 32) as u32, size as u32);
            // a film from a phone held upright lies on its side in the file
            if matches!(own.GetUINT32(&MF_MT_VIDEO_ROTATION).unwrap_or(0), 90 | 270) {
                std::mem::swap(&mut w, &mut h);
            }
            let (w, h) = super::size(w, h, WIDE);
            let m = MFCreateMediaType()?;
            m.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
            m.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_RGB32)?;
            m.SetUINT64(&MF_MT_FRAME_SIZE, (w as u64) << 32 | h as u64)?;
            reader.SetCurrentMediaType(PICTURE, None, &m)?;
            let long: PROPVARIANT = reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32, &MF_PD_DURATION)?;
            let long = u64::try_from(&long).unwrap_or(0) as i64;
            Ok(Film { reader, w, h, long })
        }
    }
    /// When it is shown, and its pixels: red, green, blue, from the top left.
    fn next(&self) -> Result<Option<(i64, Vec<u8>)>> {
        unsafe {
            loop {
                let (mut flags, mut when, mut s) = (0u32, 0i64, None);
                self.reader.ReadSample(PICTURE, 0, None, Some(&mut flags), Some(&mut when), Some(&mut s))?;
                if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                    return Ok(None);
                }
                let Some(s): Option<IMFSample> = s else { continue };
                let b = s.ConvertToContiguousBuffer()?;
                let (w, h) = (self.w as usize, self.h as usize);
                let mut out = Vec::with_capacity(w * h * 3);
                let mut row = |p: *const u8| out.extend(std::slice::from_raw_parts(p, w * 4).as_chunks::<4>().0.iter().flat_map(|c| [c[2], c[1], c[0]]));
                // the rows may be stored from the bottom up, and with a gap behind each
                if let Ok(b2) = b.cast::<IMF2DBuffer>() {
                    let (mut p, mut pitch) = (std::ptr::null_mut(), 0i32);
                    b2.Lock2D(&mut p, &mut pitch)?;
                    (0..h).for_each(|y| row(p.offset(y as isize * pitch as isize)));
                    b2.Unlock2D()?;
                } else {
                    let mut p = std::ptr::null_mut();
                    b.Lock(&mut p, None, None)?;
                    (0..h).for_each(|y| row(p.add(y * w * 4)));
                    b.Unlock()?;
                }
                return Ok(Some((when, out)));
            }
        }
    }
}

struct Gif<W: std::io::Write> {
    to: gif::Encoder<W>,
    w: usize,
    h: usize,
    /// Each pixel as the film had it when it was last written.
    seen: Vec<u8>,
    first: bool,
    /// Time of pictures in which nothing changed.
    idle: i64,
}
/// Colours this close are the same to the eye; a film's noise is not worth writing.
const CLOSE: i32 = 7;
fn alike(a: &[u8], b: &[u8]) -> bool {
    (0..3).all(|i| (a[i] as i32 - b[i] as i32).abs() <= CLOSE)
}
impl<W: std::io::Write> Gif<W> {
    fn new(to: W, w: u16, h: u16) -> std::result::Result<Gif<W>, String> {
        let mut to = gif::Encoder::new(to, w, h, &[]).map_err(|e| e.to_string())?;
        to.set_repeat(gif::Repeat::Infinite).map_err(|e| e.to_string())?;
        Ok(Gif { to, w: w as usize, h: h as usize, seen: vec![0; w as usize * h as usize * 3], first: true, idle: 0 })
    }
    /// A picture that stays for `long` hundredths of a second.
    fn add(&mut self, px: &[u8], long: i64) -> std::result::Result<(), String> {
        let (w, h) = (self.w, self.h);
        let new = |i: usize| self.first || !alike(&px[i * 3..i * 3 + 3], &self.seen[i * 3..i * 3 + 3]);
        let (mut l, mut t, mut r, mut b) = (w, h, 0, 0);
        for y in 0..h {
            for x in 0..w {
                if new(y * w + x) {
                    (l, r, t, b) = (l.min(x), r.max(x + 1), t.min(y), b.max(y + 1));
                }
            }
        }
        if r <= l {
            // nothing moved: a single still pixel keeps the time
            self.idle += long;
            if self.idle < 100 {
                return Ok(());
            }
            let d = std::mem::take(&mut self.idle);
            let f = gif::Frame { delay: d.min(60_000) as u16, width: 1, height: 1, transparent: Some(0), palette: Some(vec![0; 6]), buffer: vec![0].into(), ..Default::default() };
            return self.to.write_frame(&f).map_err(|e| e.to_string());
        }
        if self.idle > 0 {
            let d = std::mem::take(&mut self.idle);
            let f = gif::Frame { delay: d as u16, width: 1, height: 1, transparent: Some(0), palette: Some(vec![0; 6]), buffer: vec![0].into(), ..Default::default() };
            self.to.write_frame(&f).map_err(|e| e.to_string())?;
        }
        let part: Vec<usize> = (t..b).flat_map(|y| (l..r).map(move |x| y * w + x)).collect();
        let fresh: Vec<bool> = part.iter().map(|&i| new(i)).collect();
        let p = Palette::of(part.iter().zip(&fresh).filter(|(_, n)| **n).map(|(&i, _)| [px[i * 3], px[i * 3 + 1], px[i * 3 + 2]]));
        let mut out = Vec::with_capacity(part.len());
        for (&i, new) in part.iter().zip(fresh) {
            if !new {
                out.push(0);
                continue;
            }
            let n = p.find([px[i * 3], px[i * 3 + 1], px[i * 3 + 2]], i % w, i / w);
            out.push(n);
            self.seen[i * 3..i * 3 + 3].copy_from_slice(&px[i * 3..i * 3 + 3]);
        }
        self.first = false;
        let f = gif::Frame {
            delay: long.min(60_000) as u16,
            dispose: gif::DisposalMethod::Keep,
            transparent: Some(0),
            left: l as u16,
            top: t as u16,
            width: (r - l) as u16,
            height: (b - t) as u16,
            palette: Some(p.colors.concat()),
            buffer: out.into(),
            ..Default::default()
        };
        self.to.write_frame(&f).map_err(|e| e.to_string())
    }
    fn end(self) -> std::result::Result<(), String> {
        self.to.into_inner().map(drop).map_err(|e| e.to_string())
    }
}

/// Up to 255 colours that stand for all that are there; the first place is for "as it was".
struct Palette {
    colors: Vec<[u8; 3]>,
    /// The nearest of them for every colour, told apart by five bits of each part.
    near: Vec<u8>,
    /// Every colour has its own place: nothing has to be mixed.
    whole: bool,
}
fn cell(c: [u8; 3]) -> usize {
    (c[0] as usize >> 3) << 10 | (c[1] as usize >> 3) << 5 | c[2] as usize >> 3
}
impl Palette {
    fn of(px: impl Iterator<Item = [u8; 3]>) -> Palette {
        // how often, and the sum of what fell into it
        let mut many = vec![(0u32, [0u32; 3]); 1 << 15];
        for c in px {
            let m = &mut many[cell(c)];
            m.0 += 1;
            (0..3).for_each(|i| m.1[i] += c[i] as u32);
        }
        let mut all: Vec<(usize, u32, [f32; 3])> = many.iter().enumerate().filter(|(_, m)| m.0 > 0).map(|(i, m)| (i, m.0, m.1.map(|s| s as f32 / m.0 as f32))).collect();
        let whole = all.len() <= 255;
        // boxes around the colours; the one with the most to lose is cut in two, until there are enough
        let mut boxes = vec![(0, all.len())];
        let worth = |b: &[(usize, u32, [f32; 3])]| -> (f32, usize) {
            let n: f32 = b.iter().map(|c| c.1 as f32).sum();
            let v = [0, 1, 2].map(|i| {
                let mid = b.iter().map(|c| c.2[i] * c.1 as f32).sum::<f32>() / n;
                b.iter().map(|c| (c.2[i] - mid).powi(2) * c.1 as f32).sum::<f32>()
            });
            let i = (0..3).max_by(|a, b| v[*a].total_cmp(&v[*b])).unwrap_or(0);
            (v[i], i)
        };
        let mut worths = vec![worth(&all)];
        while boxes.len() < 255 {
            let Some((n, &(v, axis))) = worths.iter().enumerate().filter(|(n, _)| boxes[*n].1 - boxes[*n].0 > 1).max_by(|a, b| a.1 .0.total_cmp(&b.1 .0)) else { break };
            if v <= 0. {
                break;
            }
            let (from, to) = boxes[n];
            all[from..to].sort_by(|a, b| a.2[axis].total_cmp(&b.2[axis]));
            let sum: f32 = all[from..to].iter().map(|c| c.1 as f32).sum();
            let mid = all[from..to].iter().map(|c| c.2[axis] * c.1 as f32).sum::<f32>() / sum;
            let cut = from + all[from..to].partition_point(|c| c.2[axis] < mid).clamp(1, to - from - 1);
            boxes[n] = (from, cut);
            boxes.push((cut, to));
            worths[n] = worth(&all[from..cut]);
            worths.push(worth(&all[cut..to]));
        }
        let mut colors = vec![[0u8; 3]];
        let mut near = vec![0u8; 1 << 15];
        for (from, to) in boxes {
            let b = &all[from..to];
            let n: f32 = b.iter().map(|c| c.1 as f32).sum();
            if n == 0. {
                continue;
            }
            b.iter().for_each(|c| near[c.0] = colors.len() as u8);
            colors.push([0, 1, 2].map(|i| (b.iter().map(|c| c.2[i] * c.1 as f32).sum::<f32>() / n).round() as u8));
        }
        if colors.len() == 1 {
            colors.push([0; 3]);
        }
        Palette { colors, near, whole }
    }
    /// The colour for a pixel. Where there are too few, two of them take turns, so that a soft
    /// slope of colour does not become steps.
    fn find(&self, c: [u8; 3], x: usize, y: usize) -> u8 {
        const TURN: [[i32; 4]; 4] = [[-7, 1, -5, 3], [5, -3, 7, -1], [-4, 4, -6, 2], [8, 0, 6, -2]];
        let n = self.near[cell(c)];
        if self.whole {
            return n;
        }
        let d = TURN[y % 4][x % 4];
        let m = self.near[cell(c.map(|v| (v as i32 + d).clamp(0, 255) as u8))];
        if m == 0 { n } else { m }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play(b: &[u8]) -> Vec<(u16, Vec<u8>)> {
        let mut o = gif::DecodeOptions::new();
        o.set_color_output(gif::ColorOutput::RGBA);
        let mut d = o.read_info(b).unwrap();
        let (w, h) = (d.width() as usize, d.height() as usize);
        let mut on = vec![0u8; w * h * 4];
        let mut out = Vec::new();
        while let Some(f) = d.read_next_frame().unwrap() {
            for y in 0..f.height as usize {
                for x in 0..f.width as usize {
                    let s = &f.buffer[(y * f.width as usize + x) * 4..][..4];
                    if s[3] > 0 {
                        on[((y + f.top as usize) * w + x + f.left as usize) * 4..][..4].copy_from_slice(s);
                    }
                }
            }
            out.push((f.delay, on.clone()));
        }
        out
    }

    #[test]
    fn only_what_changed_is_written_and_all_of_it_is_seen() {
        let (w, h) = (120usize, 80usize);
        let pic = |at: usize| -> Vec<u8> {
            (0..w * h).flat_map(|i| if (i % w).abs_diff(at) < 6 && (i / w).abs_diff(40) < 6 { [230, 40, 40] } else { [(i % w) as u8 * 2, (i / w) as u8 * 3, 90] }).collect()
        };
        let mut b = Vec::new();
        let mut g = Gif::new(&mut b, w as u16, h as u16).unwrap();
        g.add(&pic(20), 8).unwrap();
        let first = g.seen.clone();
        // still for a while, then it jumps
        (0..5).for_each(|_| g.add(&pic(20), 8).unwrap());
        assert!(g.seen == first);
        g.add(&pic(90), 8).unwrap();
        g.end().unwrap();
        let v = play(&b);
        assert_eq!(v.iter().map(|f| f.0).collect::<Vec<_>>(), [8, 40, 8]);
        let close = |a: &[u8], p: &[u8]| a.chunks(4).zip(p.chunks(3)).all(|(a, p)| (0..3).all(|i| a[i].abs_diff(p[i]) < 26));
        assert!(close(&v[0].1, &pic(20)) && close(&v[2].1, &pic(90)));
        // the second jump takes far less room than a whole picture
        assert!(b.len() < 14_000, "{}", b.len());
    }

    #[test]
    fn few_colours_are_kept_exactly() {
        let p = Palette::of([[255, 0, 0], [0, 255, 0], [16, 17, 18]].into_iter());
        assert!(p.whole && p.colors.len() == 4);
        assert_eq!(p.colors[p.find([16, 17, 18], 3, 2) as usize], [16, 17, 18]);
        // many: 255 at most, each close to what it stands for
        let all: Vec<[u8; 3]> = (0..40_000u32).map(|i| [(i % 256) as u8, (i / 157) as u8, ((i * 7) % 256) as u8]).collect();
        let p = Palette::of(all.iter().copied());
        assert!(!p.whole && p.colors.len() == 256);
        let off = all.iter().map(|c| { let f = p.colors[p.find(*c, 1, 3) as usize]; (0..3).map(|i| f[i].abs_diff(c[i]) as f64).sum::<f64>() }).sum::<f64>() / all.len() as f64;
        assert!(off < 45., "{off}");
    }
}

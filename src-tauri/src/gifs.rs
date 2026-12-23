//! A GIF as a profile wants it: cut to what is seen, made small, and light enough to be sent to every friend and to play beside a game.

use image::codecs::gif::{GifDecoder, GifEncoder, Repeat};
use image::{imageops, AnimationDecoder, Delay, Frame, ImageDecoder, Limits, RgbaImage};
use std::time::Duration;

/// Longer ones are cut there.
const LONGEST: Duration = Duration::from_secs(12);
const MOST_FRAMES: usize = 240;

/// The part of a w × h picture that fills `to`: `x` and `y` are shares of what sticks out, `zoom` how much closer it is. Pure.
fn part((w, h): (u32, u32), to: (u32, u32), (x, y, zoom): (f32, f32, f32)) -> (u32, u32, u32, u32) {
    let k = (to.0 as f32 / w as f32).max(to.1 as f32 / h as f32) * zoom.clamp(1.0, 4.0);
    let (cw, ch) = (((to.0 as f32 / k).round() as u32).clamp(1, w), ((to.1 as f32 / k).round() as u32).clamp(1, h));
    (((w - cw) as f32 * x.clamp(0.0, 1.0)) as u32, ((h - ch) as f32 * y.clamp(0.0, 1.0)) as u32, cw, ch)
}

pub fn small(gif: &[u8], to: (u32, u32), at: (f32, f32, f32), most: usize) -> Option<Vec<u8>> {
    let mut d = GifDecoder::new(std::io::Cursor::new(gif)).ok()?;
    let mut l = Limits::default();
    (l.max_image_width, l.max_image_height, l.max_alloc) = (Some(4096), Some(4096), Some(256 << 20));
    d.set_limits(l).ok()?;
    let mut all: Vec<(RgbaImage, Duration)> = vec![];
    let mut long = Duration::ZERO;
    for f in d.into_frames() {
        // the end of a file that breaks off is left out, what came before is good
        let Ok(f) = f else { break };
        // (browsers show anything quicker than 20 ms as 100 ms)
        let mut t: Duration = f.delay().into();
        if t < Duration::from_millis(20) {
            t = Duration::from_millis(100);
        }
        let b = f.into_buffer();
        let (x, y, w, h) = part(b.dimensions(), to, at);
        let cut = imageops::crop_imm(&b, x, y, w, h).to_image();
        // too many a second cost more than they show
        match all.last_mut() {
            Some((_, was)) if *was < Duration::from_millis(40) => *was += t,
            _ => all.push((imageops::resize(&cut, to.0, to.1, imageops::FilterType::Triangle), t)),
        }
        long += t;
        if long >= LONGEST || all.len() >= MOST_FRAMES {
            break;
        }
    }
    if all.is_empty() {
        return None;
    }
    // every frame, then every second one, then every third, smaller at the end, until it is light enough
    for (step, scale) in [(1, 1.0), (2, 1.0), (3, 1.0), (3, 0.75), (4, 0.6), (6, 0.5)] {
        let b = pack(&all, step, scale)?;
        if b.len() <= most {
            return Some(b);
        }
    }
    None
}

fn pack(all: &[(RgbaImage, Duration)], step: usize, scale: f32) -> Option<Vec<u8>> {
    let mut out = vec![];
    {
        let mut e = GifEncoder::new_with_speed(&mut out, 10);
        e.set_repeat(Repeat::Infinite).ok()?;
        for c in all.chunks(step) {
            let t: Duration = c.iter().map(|f| f.1).sum();
            let p = &c[0].0;
            let p = if scale < 1.0 { imageops::resize(p, (p.width() as f32 * scale) as u32, (p.height() as f32 * scale) as u32, imageops::FilterType::Triangle) } else { p.clone() };
            e.encode_frame(Frame::from_parts(p, 0, 0, Delay::from_saturating_duration(t))).ok()?;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gif(w: u32, h: u32, n: u32, ms: u32) -> Vec<u8> {
        let mut out = vec![];
        {
            let mut e = GifEncoder::new_with_speed(&mut out, 30);
            for i in 0..n {
                // noise, which packs as badly as a film does
                let p = RgbaImage::from_fn(w, h, |x, y| { let r = (x * 7919 + y * 104_729 + i * 1_299_709).wrapping_mul(2_654_435_761) >> 13; image::Rgba([r as u8, (r >> 8) as u8, (r >> 4) as u8, 255]) });
                e.encode_frame(Frame::from_parts(p, 0, 0, Delay::from_numer_denom_ms(ms, 1))).unwrap();
            }
        }
        out
    }

    #[test]
    fn a_gif_comes_out_small_moving_and_as_long_as_it_was() {
        let b = small(&gif(400, 200, 20, 50), (160, 160), (0.5, 0.5, 1.0), 3 << 20).unwrap();
        let f = GifDecoder::new(std::io::Cursor::new(&b)).unwrap().into_frames().collect_frames().unwrap();
        assert_eq!((f.len(), f[0].buffer().dimensions()), (20, (160, 160)));
        assert_eq!(f.iter().map(|f| Duration::from(f.delay())).sum::<Duration>(), Duration::from_secs(1));
    }

    #[test]
    fn one_that_is_too_heavy_gets_fewer_pictures_not_a_no() {
        let all = small(&gif(160, 160, 24, 50), (160, 160), (0.5, 0.5, 1.0), 3 << 20).unwrap();
        let b = small(&gif(160, 160, 24, 50), (160, 160), (0.5, 0.5, 1.0), all.len() / 2 + 2000).unwrap();
        let f = GifDecoder::new(std::io::Cursor::new(&b)).unwrap().into_frames().collect_frames().unwrap();
        assert!(b.len() < all.len() && f.len() >= 6);
        assert!(small(b"GIF89a", (160, 160), (0.5, 0.5, 1.0), 3 << 20).is_none());
    }

    #[test]
    fn what_is_seen_is_what_is_cut() {
        assert_eq!(part((900, 300), (160, 160), (0.0, 0.5, 1.0)), (0, 0, 300, 300));
        assert_eq!(part((900, 300), (160, 160), (1.0, 0.5, 2.0)), (750, 75, 150, 150));
    }
}

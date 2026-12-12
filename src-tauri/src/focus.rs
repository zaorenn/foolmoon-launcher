//! Focus sessions: a timer from the launcher ("focus 25") with soft brown noise under it if
//! wanted. The noise is made here once (a loop that joins without a click), played by Windows'
//! own media player, and stops by itself when its timer ends or is cancelled.

use crate::Lock;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use windows::core::HSTRING;
use windows::Media::Core::MediaSource;
use windows::Media::Playback::MediaPlayer;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

const RATE: u32 = 22_050;
const SECONDS: u32 = 24;
/// The last second fades into the first, so the loop has no seam.
const JOIN: u32 = RATE;

static PLAYER: Mutex<Option<MediaPlayer>> = Mutex::new(None);
/// The timer the noise belongs to (0 = none, or it runs until stopped).
static TIMER: AtomicU64 = AtomicU64::new(0);
static WATCH: AtomicU64 = AtomicU64::new(0);

fn file() -> PathBuf {
    crate::store::dir().join("brown-noise.wav")
}

/// Brown noise: white noise summed up with a slow leak, so the low end carries it (a rumble
/// like rain on a roof, not a hiss), as 16-bit mono samples.
fn samples() -> Vec<i16> {
    let n = (RATE * SECONDS) as usize;
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let mut white = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
    };
    let mut last = 0.0f64;
    let mut raw: Vec<f64> = (0..n)
        .map(|_| {
            last = (last + 0.02 * white()) / 1.02;
            last
        })
        .collect();
    // the end fades into the start, so looping it is seamless
    let join = JOIN as usize;
    for i in 0..join {
        let k = i as f64 / join as f64;
        raw[i] = raw[i] * k + raw[n - join + i] * (1.0 - k);
    }
    raw.truncate(n - join);
    let peak = raw.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-9);
    raw.iter().map(|v| (v / peak * 0.8 * i16::MAX as f64) as i16).collect()
}

/// 16-bit mono PCM at 22 050 Hz as a WAV file.
pub(crate) fn wav(samples: &[i16]) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

fn ensure_file() -> Result<PathBuf, String> {
    let f = file();
    if !f.is_file() {
        crate::store::write(&f, &wav(&samples())).map_err(|e| e.to_string())?;
    }
    Ok(f)
}

/// Starts or stops the noise. With `timer`, it stops when that timer is gone.
pub fn noise(on: bool, timer: u64) -> Result<bool, String> {
    if let Some(p) = PLAYER.guard().take() {
        let _ = p.Pause();
        let _ = p.Close();
    }
    TIMER.store(0, Ordering::Relaxed);
    if !on {
        return Ok(false);
    }
    let path = ensure_file()?;
    let _ = unsafe { RoInitialize(RO_INIT_MULTITHREADED) };
    let play = || -> windows::core::Result<MediaPlayer> {
        let file = windows::Storage::StorageFile::GetFileFromPathAsync(&HSTRING::from(path.as_os_str()))?.get()?;
        let player = MediaPlayer::new()?;
        // not the media keys' business: play/pause there is for the user's music
        player.CommandManager()?.SetIsEnabled(false)?;
        player.SetSource(&MediaSource::CreateFromStorageFile(&file)?)?;
        player.SetIsLoopingEnabled(true)?;
        player.SetVolume(0.35)?;
        player.Play()?;
        Ok(player)
    };
    let player = play().map_err(|e| e.to_string())?;
    *PLAYER.guard() = Some(player);
    TIMER.store(timer, Ordering::Relaxed);
    if timer != 0 {
        watch();
    }
    Ok(true)
}

pub fn playing() -> bool {
    PLAYER.guard().is_some()
}

/// Every few seconds: is the noise's timer still running? One watcher at a time.
fn watch() {
    let me = WATCH.fetch_add(1, Ordering::Relaxed) + 1;
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        if WATCH.load(Ordering::Relaxed) != me {
            return;
        }
        let t = TIMER.load(Ordering::Relaxed);
        if t == 0 {
            return;
        }
        if !crate::system::timers().iter().any(|x| x.id == t) {
            let _ = noise(false, 0);
            return;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_a_quiet_enough_seamless_loop() {
        let s = samples();
        assert_eq!(s.len(), ((SECONDS - 1) * RATE) as usize);
        let peak = s.iter().map(|v| v.unsigned_abs()).max().unwrap();
        assert!(peak > 20_000 && peak <= (0.8 * i16::MAX as f64) as u16 + 1, "{peak}");
        // the last sample leads into the first without a jump
        let jump = (i32::from(s[s.len() - 1]) - i32::from(s[0])).abs();
        assert!(jump < 2_000, "seam {jump}");
    }

    #[test]
    fn writes_a_wav_header() {
        let w = wav(&[0, 1, -1]);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(&w[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes([w[40], w[41], w[42], w[43]]), 6);
        assert_eq!(w.len(), 50);
    }
}

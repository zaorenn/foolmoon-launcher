//! What is heard while a film is made: what the PC plays and, when it is switched on, the
//! microphone, laid over each other on one timeline. A PC that plays nothing sends nothing, so every
//! piece goes to the place it was heard at and the rest is silence.

use std::collections::VecDeque;
use windows::core::Result;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_ALL};

pub const RATE: i64 = 48_000;
/// 100-nanosecond steps to samples and back.
pub fn samples(t: i64) -> i64 {
    t * RATE / 10_000_000
}
pub fn time(n: i64) -> i64 {
    n * 10_000_000 / RATE
}

/// The time in the film for a time of the PC's clock, both in 100 ns: pauses are cut out.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    start: i64,
    away: i64,
    since: Option<i64>,
}
impl Clock {
    pub fn new(start: i64) -> Clock {
        Clock { start, away: 0, since: None }
    }
    /// `None`: that was during the pause.
    pub fn at(&self, now: i64) -> Option<i64> {
        match self.since {
            Some(s) if now >= s => None,
            _ => Some((now - self.start - self.away).max(0)),
        }
    }
    /// How long the film is by now.
    pub fn long(&self, now: i64) -> i64 {
        (self.since.unwrap_or(now).min(now) - self.start - self.away).max(0)
    }
    pub fn pause(&mut self, on: bool, now: i64) {
        match (on, self.since) {
            (true, None) => self.since = Some(now),
            (false, Some(s)) => {
                self.away += now - s;
                self.since = None;
            }
            _ => {}
        }
    }
}

/// What one source brought, from sample `from` on.
#[derive(Default)]
pub struct Track {
    from: i64,
    heard: VecDeque<[f32; 2]>,
}
impl Track {
    /// Where a piece belongs may be off by this much without there being a hole in it.
    const LOOSE: i64 = RATE / 20;

    pub fn put(&mut self, at: i64, piece: impl ExactSizeIterator<Item = [f32; 2]>) {
        let end = self.from + self.heard.len() as i64;
        if at > end + Self::LOOSE {
            // ten seconds at most: a clock gone wrong must not eat the memory
            let gap = (at - end).min(RATE * 10);
            self.heard.extend(std::iter::repeat_n([0.; 2], gap as usize));
        }
        // what comes too late for its place is left out rather than played late
        let late = (self.from - at - Self::LOOSE).clamp(0, piece.len() as i64) as usize;
        self.heard.extend(piece.skip(if self.heard.is_empty() { late } else { 0 }));
    }
    /// Adds what was heard in `out.len()` samples from `at` on, and forgets it.
    pub fn mix(&mut self, at: i64, out: &mut [[f32; 2]]) {
        if at > self.from {
            let n = ((at - self.from) as usize).min(self.heard.len());
            self.heard.drain(..n);
            self.from = at;
        }
        let first = (self.from - at).max(0) as usize;
        for o in out.iter_mut().skip(first) {
            let Some(s) = self.heard.pop_front() else { break };
            (o[0], o[1]) = (o[0] + s[0], o[1] + s[1]);
        }
        self.from = self.from.max(at + out.len() as i64);
    }
}

/// Two loud things at once are bent at the top instead of cut off. Gives the loudest of it too.
pub fn to_pcm(mix: &[[f32; 2]]) -> (Vec<u8>, f32) {
    let mut out = Vec::with_capacity(mix.len() * 4);
    let mut top = 0f32;
    for v in mix.iter().flatten() {
        let a = v.abs();
        let b = if a <= 0.8 { a } else { 0.8 + 0.2 * ((a - 0.8) / 0.2).tanh() };
        top = top.max(b);
        out.extend_from_slice(&((b.copysign(*v) * 32767.) as i16).to_le_bytes());
    }
    (out, top)
}

/// One source of sound, as Windows hands it out.
pub struct Ear {
    client: IAudioClient,
    get: IAudioCaptureClient,
    id: String,
    pub track: Track,
}
impl Ear {
    /// `pc`: what the PC plays; otherwise the microphone.
    pub fn open(pc: bool) -> Result<Ear> {
        unsafe {
            let d = device(pc)?;
            let client: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
            // 32-bit float stereo, whatever the device itself runs at: Windows converts
            let f = WAVEFORMATEX { wFormatTag: 3, nChannels: 2, nSamplesPerSec: RATE as u32, nAvgBytesPerSec: RATE as u32 * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 0 };
            let flags = AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY | if pc { AUDCLNT_STREAMFLAGS_LOOPBACK } else { 0 };
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 5_000_000, 0, &f, None)?;
            let get: IAudioCaptureClient = client.GetService()?;
            client.Start()?;
            Ok(Ear { client, get, id: name(&d), track: Track::default() })
        }
    }
    /// The device this one listens to is no longer the one in use (headphones were put on).
    pub fn moved(&self, pc: bool) -> bool {
        device(pc).is_ok_and(|d| name(&d) != self.id)
    }
    pub fn listen(&mut self, clock: &Clock) -> Result<()> {
        unsafe {
            while self.get.GetNextPacketSize()? > 0 {
                let (mut data, mut n, mut flags, mut when) = (std::ptr::null_mut(), 0u32, 0u32, 0u64);
                self.get.GetBuffer(&mut data, &mut n, &mut flags, None, Some(&mut when))?;
                if let Some(t) = clock.at(when as i64) {
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        self.track.put(samples(t), std::iter::repeat_n([0f32; 2], n as usize));
                    } else {
                        let p = std::slice::from_raw_parts(data as *const [f32; 2], n as usize);
                        self.track.put(samples(t), p.iter().copied());
                    }
                }
                self.get.ReleaseBuffer(n)?;
            }
            Ok(())
        }
    }
}
impl Drop for Ear {
    fn drop(&mut self) {
        unsafe {
            let _ = self.client.Stop();
        }
    }
}
fn device(pc: bool) -> Result<IMMDevice> {
    unsafe {
        let all: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        all.GetDefaultAudioEndpoint(if pc { eRender } else { eCapture }, eConsole)
    }
}
fn name(d: &IMMDevice) -> String {
    unsafe {
        d.GetId().map_or(String::new(), |p| {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            s
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(v: f32, n: usize) -> impl ExactSizeIterator<Item = [f32; 2]> {
        std::iter::repeat_n([v; 2], n)
    }

    #[test]
    fn a_pause_is_cut_out_of_the_time() {
        let mut c = Clock::new(1000);
        assert_eq!((c.at(900), c.at(1500)), (Some(0), Some(500)));
        c.pause(true, 2000);
        c.pause(true, 2100);
        // what was heard before the pause still arrives during it
        assert_eq!((c.at(1900), c.at(2000), c.long(2500)), (Some(900), None, 1000));
        c.pause(false, 5000);
        assert_eq!((c.at(5000), c.at(5200), c.long(5200)), (Some(1000), Some(1200), 1200));
    }

    #[test]
    fn every_piece_is_heard_where_it_belongs() {
        let mut t = Track::default();
        t.put(0, tone(0.5, 100));
        t.put(110, tone(0.25, 100)); // the clock is a little off: no hole
        t.put(10_000, tone(1., 10)); // nothing played in between
        let mut out = vec![[0f32; 2]; 10_020];
        t.mix(0, &mut out);
        assert_eq!((out[0][0], out[99][0], out[100][0], out[199][0], out[200][0], out[9_999][0], out[10_000][0], out[10_009][0], out[10_010][0]), (0.5, 0.5, 0.25, 0.25, 0., 0., 1., 1., 0.));
        // long after its place: left out, and what follows is on time again
        t.put(5000, tone(1., 100));
        t.put(20_000, tone(0.5, 5));
        let mut out = vec![[0.1f32; 2]; 10_000];
        t.mix(10_020, &mut out);
        assert!(out[..9_980].iter().all(|v| v[0] == 0.1), "{:?}", out.iter().position(|v| v[0] != 0.1));
        assert!((out[9_980][0] - 0.6).abs() < 1e-6 && out[9_985][0] == 0.1);
    }

    #[test]
    fn a_source_switched_on_later_starts_there() {
        let mut t = Track::default();
        t.put(48_000, tone(1., 480));
        let mut early = vec![[0f32; 2]; 48_000];
        t.mix(0, &mut early);
        assert!(early.iter().all(|v| v[0] == 0.));
        let mut now = vec![[0f32; 2]; 480];
        t.mix(48_000, &mut now);
        assert!(now.iter().all(|v| v[1] == 1.));
    }

    #[test]
    fn two_loud_things_are_not_cut_off() {
        let (b, top) = to_pcm(&[[0.5, -0.5], [1.7, -2.]]);
        let v: Vec<i16> = b.chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!((v[0], v[1]), (16383, -16383));
        assert!(v[2] > 32_000 && v[3] < -32_000 && top <= 1.);
        assert_eq!(time(samples(10_000_000)), 10_000_000);
    }
}

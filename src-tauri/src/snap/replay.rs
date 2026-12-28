//! The last minutes of the screen, held ready while the user has that switched on, so that something that has just happened can still be
//! kept. The card's own encoder makes the film as in `film.rs`; what comes out of it goes round in a ring of small files on this PC, of
//! which the oldest is thrown away again and again. Asked for, the last part is put into an ordinary MP4 without being encoded anew.
//!
//! It is off until it is switched on, the notch shows while it is on, and the ring is gone when it is switched off.

use super::film::{self, Talk, To};
use super::sound::{samples, RATE};
use super::t;
use crate::Lock;
use std::collections::VecDeque;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Media::MediaFoundation::IMFSampleGrabberSinkCallback as Taker;
use windows62::core::{implement, Ref, Result as Done, GUID};
use windows62::Win32::Media::MediaFoundation::{IMFClockStateSink_Impl, IMFPresentationClock, IMFSampleGrabberSinkCallback, IMFSampleGrabberSinkCallback_Impl};

/// So much is held, in 100 ns, and so long is one file of the ring.
pub const MOST: i64 = 300 * 10_000_000;
const PIECE: i64 = 5 * 10_000_000;

/// The shape of the picture in the ring.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub w: u32,
    pub h: u32,
    pub fps: u32,
}

struct Piece {
    path: PathBuf,
    /// When its first and its last picture were seen.
    from: i64,
    to: i64,
}

#[derive(Default)]
struct Inside {
    shape: Option<Shape>,
    file: Option<std::io::BufWriter<std::fs::File>>,
    pieces: VecDeque<Piece>,
    next: u64,
    /// Being read: nothing is thrown away meanwhile.
    held: bool,
    /// The disk did not take something: what is missing would be a hole in the film.
    failed: bool,
    /// It is over: nothing is taken any more.
    closed: bool,
}

/// One thing out of the ring: a picture as the encoder made it, or a stretch of sound.
#[derive(Clone, Debug, PartialEq)]
pub enum Bit {
    Picture { at: i64, long: i64, key: bool, data: Vec<u8> },
    /// 16-bit stereo from sample `at` on.
    Sound { at: i64, pcm: Vec<u8> },
}

pub struct Ring {
    dir: PathBuf,
    most: i64,
    now: Mutex<Inside>,
}

impl Ring {
    pub fn new(dir: PathBuf, most: i64) -> std::io::Result<Ring> {
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir)?;
        Ok(Ring { dir, most, now: Mutex::default() })
    }
    pub fn dir(&self) -> &Path {
        &self.dir
    }
    /// A film begins: what is there from another one does not fit to it.
    pub fn begin(&self, shape: Shape) {
        let mut n = self.now.guard();
        n.file = None;
        n.pieces.drain(..).for_each(|p| drop(std::fs::remove_file(p.path)));
        n.shape = Some(shape);
        n.failed = false;
    }
    pub fn failed(&self) -> bool {
        self.now.guard().failed
    }
    pub fn picture(&self, at: i64, long: i64, data: &[u8]) {
        let key = is_key(data);
        let mut n = self.now.guard();
        if n.closed {
            return;
        }
        // a file begins with a picture that stands by itself, so that each can be the first
        if key && n.pieces.back().is_none_or(|p| at - p.from >= PIECE) {
            if let Err(e) = self.turn(&mut n, at) {
                crate::logs::write("film", &format!("the ring: {e}"));
                n.failed = true;
                return;
            }
        }
        put(&mut n, 1 | u8::from(key) << 1, at, long, data);
        if let Some(p) = n.pieces.back_mut() {
            p.to = p.to.max(at + long);
        }
    }
    pub fn sound(&self, at: i64, pcm: &[u8]) {
        put(&mut self.now.guard(), 0, at, 0, pcm);
    }
    /// Everything that was held is thrown away, whoever still has the ring in hand.
    pub fn close(&self) {
        let mut n = self.now.guard();
        n.closed = true;
        n.file = None;
        n.pieces.clear();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
    /// The next file, and the oldest are thrown away.
    fn turn(&self, n: &mut Inside, at: i64) -> std::io::Result<()> {
        if let Some(mut f) = n.file.take() {
            f.flush()?;
        }
        let path = self.dir.join(format!("{}.bit", n.next));
        n.next += 1;
        n.file = Some(std::io::BufWriter::with_capacity(256 << 10, std::fs::File::create(&path)?));
        n.pieces.push_back(Piece { path, from: at, to: at });
        while !n.held && n.pieces.len() > 2 && at - n.pieces[1].from >= self.most {
            if let Some(p) = n.pieces.pop_front() {
                let _ = std::fs::remove_file(p.path);
            }
        }
        Ok(())
    }
    /// How long what is there is.
    pub fn long(&self) -> Duration {
        let n = self.now.guard();
        let (a, b) = (n.pieces.front().map_or(0, |p| p.from), n.pieces.back().map_or(0, |p| p.to));
        Duration::from_nanos((b - a).max(0) as u64 * 100)
    }
    /// What the pictures in it look like.
    pub fn shape(&self) -> Option<Shape> {
        self.now.guard().shape
    }
    /// Everything of the last `last`, from the picture before it that stands by itself on, each to `take`.
    fn read(&self, last: i64, mut take: impl FnMut(Bit) -> Result<(), String>) -> Result<Shape, String> {
        let (shape, files, from) = {
            let mut n = self.now.guard();
            if let Some(Err(e)) = n.file.as_mut().map(|f| f.flush()) {
                return Err(e.to_string());
            }
            let end = n.pieces.back().map_or(0, |p| p.to);
            let from = end - last;
            let first = n.pieces.iter().rposition(|p| p.from <= from).unwrap_or(0);
            let files: Vec<PathBuf> = n.pieces.iter().skip(first).map(|p| p.path.clone()).collect();
            n.held = true;
            (n.shape, files, from)
        };
        struct Free<'a>(&'a Ring);
        impl Drop for Free<'_> {
            fn drop(&mut self) {
                self.0.now.guard().held = false;
            }
        }
        let _free = Free(self);
        let shape = shape.filter(|_| !files.is_empty()).ok_or_else(|| t("Henüz tutulan bir görüntü yok.", "Nothing is held yet."))?;
        // where it begins: the last picture at or before that moment that stands by itself
        let start = last_key_at(files.first(), from)?;
        for f in &files {
            bits(Some(f), &mut |b| match b {
                Bit::Picture { at, .. } if at < start => Ok(()),
                Bit::Picture { at, long, key, data } => take(Bit::Picture { at: at - start, long, key, data }),
                Bit::Sound { at, pcm } => {
                    let first = samples(start);
                    let skip = ((first - at).max(0) as usize * 4).min(pcm.len());
                    if skip == pcm.len() { Ok(()) } else { take(Bit::Sound { at: (at - first).max(0), pcm: pcm[skip..].to_vec() }) }
                }
            })?;
        }
        Ok(shape)
    }
}
impl Drop for Ring {
    fn drop(&mut self) {
        self.close();
    }
}

fn put(n: &mut Inside, kind: u8, at: i64, long: i64, data: &[u8]) {
    let Some(f) = n.file.as_mut() else { return };
    let mut head = [0u8; 21];
    head[0] = kind;
    head[1..9].copy_from_slice(&at.to_le_bytes());
    head[9..17].copy_from_slice(&long.to_le_bytes());
    head[17..].copy_from_slice(&(data.len() as u32).to_le_bytes());
    if f.write_all(&head).and_then(|_| f.write_all(data)).is_err() {
        n.failed = true;
    }
}
/// Scans only packet headers to locate the last keyframe timestamp at or before `from`.
fn last_key_at(path: Option<&PathBuf>, from: i64) -> Result<i64, String> {
    let Some(path) = path else { return Ok(i64::MIN) };
    let mut f = std::io::BufReader::with_capacity(64 << 10, std::fs::File::open(path).map_err(|e| e.to_string())?);
    let mut head = [0u8; 21];
    let mut start = i64::MIN;
    while f.read_exact(&mut head).is_ok() {
        let at = i64::from_le_bytes(head[1..9].try_into().unwrap_or_default());
        let size = u32::from_le_bytes(head[17..].try_into().unwrap_or_default()) as usize;
        let clamped = size.min(64 << 20);
        if head[0] & 1 == 1 && head[0] & 2 != 0 && (start == i64::MIN || at <= from) {
            start = at;
        }
        if f.seek(SeekFrom::Current(clamped as i64)).is_err() {
            break;
        }
    }
    Ok(start)
}

/// What one file of the ring holds, in its order. One that is still being written ends where it ends.
fn bits(path: Option<&PathBuf>, take: &mut dyn FnMut(Bit) -> Result<(), String>) -> Result<(), String> {
    let Some(path) = path else { return Ok(()) };
    let mut f = std::io::BufReader::with_capacity(1 << 20, std::fs::File::open(path).map_err(|e| e.to_string())?);
    let mut head = [0u8; 21];
    while f.read_exact(&mut head).is_ok() {
        let num = |a: usize| i64::from_le_bytes(head[a..a + 8].try_into().unwrap_or_default());
        let size = u32::from_le_bytes(head[17..].try_into().unwrap_or_default()) as usize;
        let mut data = vec![0; size.min(64 << 20)];
        if f.read_exact(&mut data).is_err() {
            break;
        }
        take(if head[0] & 1 == 1 { Bit::Picture { at: num(1), long: num(9), key: head[0] & 2 != 0, data } } else { Bit::Sound { at: num(1), pcm: data } })?;
    }
    Ok(())
}

/// The parts of an encoded picture: (its kind, where it begins, where it ends), the start mark left out.
fn parts(data: &[u8]) -> Vec<(u8, usize, usize)> {
    let mut at: Vec<(usize, usize)> = vec![];
    let mut i = 0;
    while i + 3 < data.len() {
        if data[i] == 0 && data[i + 1] == 0 && data[i + 2] == 1 {
            // (the mark may have one zero more in front)
            at.push((if i > 0 && data[i - 1] == 0 { i - 1 } else { i }, i + 3));
            i += 3;
        } else {
            i += 1;
        }
    }
    (0..at.len()).map(|n| (data[at[n].1] & 0x1F, at[n].1, at.get(n + 1).map_or(data.len(), |x| x.0))).collect()
}
/// Can a film begin with this picture?
fn is_key(data: &[u8]) -> bool {
    parts(data).iter().any(|p| p.0 == 5)
}
/// What a player has to know before the first picture, as it stands in one that a film can begin with.
pub fn opening(data: &[u8]) -> Vec<u8> {
    let mut out = vec![];
    for (_, a, b) in parts(data).into_iter().filter(|p| matches!(p.0, 7 | 8)) {
        out.extend_from_slice(&[0, 0, 0, 1]);
        out.extend_from_slice(&data[a..b]);
    }
    out
}

/// Takes what the encoder made and puts it into the ring.
#[implement(IMFSampleGrabberSinkCallback)]
struct Catch(Arc<Ring>);
pub fn catch(ring: &Arc<Ring>) -> Taker {
    use windows::core::Interface as _;
    use windows62::core::Interface as _;
    let c: IMFSampleGrabberSinkCallback = Catch(ring.clone()).into();
    // SAFETY: one and the same interface of Windows, as the two versions of its description here name it
    unsafe { Taker::from_raw(c.into_raw()) }
}
impl IMFClockStateSink_Impl for Catch_Impl {
    fn OnClockStart(&self, _: i64, _: i64) -> Done<()> {
        Ok(())
    }
    fn OnClockStop(&self, _: i64) -> Done<()> {
        Ok(())
    }
    fn OnClockPause(&self, _: i64) -> Done<()> {
        Ok(())
    }
    fn OnClockRestart(&self, _: i64) -> Done<()> {
        Ok(())
    }
    fn OnClockSetRate(&self, _: i64, _: f32) -> Done<()> {
        Ok(())
    }
}
impl IMFSampleGrabberSinkCallback_Impl for Catch_Impl {
    fn OnSetPresentationClock(&self, _: Ref<'_, IMFPresentationClock>) -> Done<()> {
        Ok(())
    }
    fn OnProcessSample(&self, _: *const GUID, _: u32, at: i64, long: i64, data: *const u8, size: u32) -> Done<()> {
        if !data.is_null() && size > 0 {
            self.0.picture(at, long, unsafe { std::slice::from_raw_parts(data, size as usize) });
        }
        Ok(())
    }
    fn OnShutdown(&self) -> Done<()> {
        Ok(())
    }
}

/* ---------- switching it on ---------- */

struct Now {
    talk: Arc<Talk>,
    ring: Arc<Ring>,
    /// It is not wanted any more.
    over: Arc<AtomicBool>,
}
static NOW: Mutex<Option<Now>> = Mutex::new(None);

fn place() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("app.foolmoon").join("replay")
}
/// What a FoolMoon that ended in the middle of it left behind.
pub fn sweep() {
    if !on() {
        let _ = std::fs::remove_dir_all(place());
    }
}
pub fn on() -> bool {
    NOW.guard().is_some()
}

/// Holds the last minutes of the main screen from now on. `tell` hears when it begins and ends.
pub fn start(tell: impl Fn(bool) + Send + 'static) -> Result<(), String> {
    let mut now = NOW.guard();
    if now.is_some() {
        return Ok(());
    }
    // (a folder of its own: the one before may still be on its way out)
    let ring = Arc::new(Ring::new(place().join(crate::notes::now().to_string()), MOST).map_err(|e| e.to_string())?);
    if crate::engine::free_bytes(ring.dir()) < 2 << 30 {
        return Err(t("Diskte yeterli yer yok (en az 2 GB boş olmalı).", "There is not enough room on the disk (2 GB have to be free)."));
    }
    let (talk, over) = (Arc::new(Talk::default()), Arc::new(AtomicBool::new(false)));
    talk.sound.store(true, Relaxed);
    *now = Some(Now { talk: talk.clone(), ring: ring.clone(), over: over.clone() });
    drop(now);
    std::thread::Builder::new()
        .name("foolmoon-replay".into())
        .spawn(move || {
            tell(true);
            let mut wrong = 0;
            // a screen that changes its size, or goes away and comes back, ends a film: the next one begins
            while !over.load(Relaxed) {
                let t0 = std::time::Instant::now();
                let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| film::film_main(To::Ring(&ring), &talk))).unwrap_or_else(|_| Err("panic".into()));
                if over.load(Relaxed) {
                    break;
                }
                wrong = if r.is_err() || t0.elapsed() < Duration::from_secs(10) { wrong + 1 } else { 0 };
                if wrong > 10 {
                    crate::logs::write("film", &format!("holding the last minutes ends: {r:?}"));
                    break;
                }
                (0..20 * wrong.clamp(1, 6)).take_while(|_| !over.load(Relaxed)).for_each(|_| std::thread::sleep(Duration::from_millis(100)));
            }
            let mut now = NOW.guard();
            if now.as_ref().is_some_and(|n| Arc::ptr_eq(&n.over, &over)) {
                *now = None;
            }
            drop(now);
            ring.close();
            tell(on());
        })
        .map_err(|e| e.to_string())?;
    Ok(())
}
pub fn stop() {
    if let Some(n) = NOW.guard().take() {
        n.over.store(true, Relaxed);
        n.talk.stop.store(true, Relaxed);
    }
}

/// The last `last` as an MP4 in `dir`: where it is and how long it became.
pub fn save(last: Duration, dir: &Path) -> Result<(PathBuf, Duration), String> {
    let ring = NOW.guard().as_ref().map(|n| n.ring.clone()).ok_or_else(|| t("Son dakikalar tutulmuyor. “Tekrar kaydını aç” de, bundan sonrası hazır dursun.", "The last minutes are not being held. Say “turn on instant replay” and from then on they are."))?;
    write(&ring, last, dir)
}
pub fn write(ring: &Ring, last: Duration, dir: &Path) -> Result<(PathBuf, Duration), String> {
    if ring.long() < Duration::from_millis(500) {
        return Err(t("Kayıt daha yeni başladı, biraz sonra yeniden dene.", "It has only just begun, try again in a moment."));
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    if crate::engine::free_bytes(dir) < 600 << 20 {
        return Err(t("Diskte yer yok (en az 600 MB gerekir).", "There is no room on the disk (600 MB at least)."));
    }
    let path = super::shots::free(dir, &super::shots::name("").replace(".png", ".mp4"));
    let _com = crate::com::Com::mta();
    let shape = ring.shape().ok_or_else(|| t("Henüz tutulan bir görüntü yok.", "Nothing is held yet."))?;
    let r = film::join(&path, shape, |take| ring.read((last.as_nanos() / 100) as i64, take).map(|_| ()));
    match r {
        Ok(long) => Ok((path, Duration::from_nanos(long.max(0) as u64 * 100))),
        Err(e) => {
            let _ = std::fs::remove_file(&path);
            crate::logs::write("film", &format!("the last minutes: {e}"));
            Err(e)
        }
    }
}

const _: () = assert!(RATE == 48_000);

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture as an encoder writes it: a key one brings what a player has to know first.
    fn pic(key: bool, n: u8) -> Vec<u8> {
        if key { vec![0, 0, 0, 1, 0x67, 1, 2, 0, 0, 0, 1, 0x68, 3, 0, 0, 1, 0x65, n] } else { vec![0, 0, 0, 1, 0x41, n] }
    }
    const SEC: i64 = 10_000_000;

    #[test]
    fn an_encoded_picture_is_read_as_what_it_is() {
        assert!(is_key(&pic(true, 9)) && !is_key(&pic(false, 9)) && !is_key(&[]) && !is_key(&[0, 0, 1]));
        assert_eq!(opening(&pic(true, 9)), [0, 0, 0, 1, 0x67, 1, 2, 0, 0, 0, 1, 0x68, 3]);
        assert!(opening(&pic(false, 9)).is_empty());
    }

    #[test]
    fn the_ring_holds_the_last_minutes_and_gives_out_what_is_asked_for() {
        let dir = std::env::temp_dir().join(format!("fm-ring-{}", std::process::id()));
        let ring = Ring::new(dir.clone(), 30 * SEC).unwrap();
        ring.begin(Shape { w: 640, h: 360, fps: 10 });
        // what comes before the first picture has no place
        ring.sound(0, &[1; 8]);
        for i in 0..600i64 {
            let at = i * SEC / 10;
            ring.picture(at, SEC / 10, &pic(i % 20 == 0, (i % 251) as u8));
            ring.sound(samples(at), &vec![(i % 251) as u8; RATE as usize / 10 * 4]);
        }
        // a minute went in; thirty seconds and at most two pieces more are there
        let long = ring.long().as_secs();
        assert!((30..=42).contains(&long), "{long}");
        assert!(std::fs::read_dir(&dir).unwrap().count() <= 8);
        let mut got = vec![];
        let shape = ring.read(10 * SEC, |b| { got.push(b); Ok(()) }).unwrap();
        assert_eq!(shape, Shape { w: 640, h: 360, fps: 10 });
        let pics: Vec<(i64, bool)> = got.iter().filter_map(|b| match b { Bit::Picture { at, key, .. } => Some((*at, *key)), _ => None }).collect();
        // ten seconds, and from the picture before that stands by itself
        assert_eq!((pics[0], pics.len()), ((0, true), 100));
        assert_eq!(pics.last().unwrap().0, 99 * SEC / 10);
        let sound: usize = got.iter().map(|b| match b { Bit::Sound { pcm, .. } => pcm.len(), _ => 0 }).sum();
        assert_eq!(sound, RATE as usize * 4 * 10);
        assert!(got.iter().any(|b| matches!(b, Bit::Sound { at: 0, .. })));
        // more than there is: all there is
        let mut n = 0;
        ring.read(900 * SEC, |b| { n += i32::from(matches!(b, Bit::Picture { .. })); Ok(()) }).unwrap();
        assert!(n >= 300);
        // another film: the one before is gone
        ring.begin(Shape { w: 800, h: 600, fps: 60 });
        assert!(ring.read(SEC, |_| Ok(())).is_err() && ring.long().is_zero());
        // over: it is gone at once, and what still comes is not taken
        ring.close();
        ring.picture(0, SEC, &pic(true, 1));
        assert!(!dir.exists() && ring.long().is_zero());
    }
}

//! "Only answer me": the user's voice, learned from a few sentences, and whether something said is theirs (crates/moonwho). What was
//! said to teach it stays in memory until it is learned; only numbers are kept, sealed on this PC. It keeps other people and the
//! television out. It is no lock: a recording of the voice passes.

use crate::Lock;
use moonwho::Known;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const RATE: usize = moonwho::RATE;
/// How many sentences are asked for.
pub const STEPS: usize = 4;

#[derive(Clone)]
struct Mine {
    on: bool,
    known: Known,
}
/// Read once from the disk; the outer None is "not looked yet".
static MINE: Mutex<Option<Option<Mine>>> = Mutex::new(None);
/// The sentences said so far.
static SAID: Mutex<Vec<Vec<i16>>> = Mutex::new(Vec::new());
/// Bumped to stop the listening for a sentence.
static GEN: AtomicU64 = AtomicU64::new(0);

fn t(tr: &str, en: &str) -> String {
    if crate::tools::tr() { tr } else { en }.into()
}
fn file() -> PathBuf {
    crate::store::dir().join("myvoice.bin")
}

fn pack(m: &Mine) -> Vec<u8> {
    json!({ "on": m.on, "least": m.known.least, "sound": m.known.sound.numbers() }).to_string().into_bytes()
}
fn unpack(b: &[u8]) -> Option<Mine> {
    let v: Value = serde_json::from_slice(b).ok()?;
    let n: Vec<f32> = v["sound"].as_array()?.iter().map(|x| x.as_f64().map(|x| x as f32)).collect::<Option<_>>()?;
    let least = |i: usize| v["least"][i].as_f64().filter(|l| *l > 0.).map(|l| l as f32);
    let least = [least(0)?, least(1)?];
    Some(Mine { on: v["on"] == true, known: Known { sound: moonwho::Sound::read(&n)?, least } })
}

fn with<R>(f: impl FnOnce(&mut Option<Mine>) -> R) -> R {
    f(MINE.guard().get_or_insert_with(|| if cfg!(test) { None } else { crate::vault::read(&file()).and_then(|b| unpack(&b)) }))
}

/// Only the voice that was learned is answered.
pub fn on() -> bool {
    with(|m| m.as_ref().is_some_and(|m| m.on))
}

/// Whether this may be answered: always, unless only one voice is; then only what is surely long enough, and theirs.
pub fn mine(sound: &[f32]) -> bool {
    let Some(known) = with(|m| m.as_ref().filter(|m| m.on).map(|m| m.known.clone())) else { return true };
    // (the model is in memory for this moment only: it takes 15 ms to read)
    let Some(v) = moonwho::own() else { return false };
    known.is(&v, &moonwho::others(), &whole(sound)) == Some(true)
}

fn whole(s: &[f32]) -> Vec<i16> {
    s.iter().map(|v| (v * 32767.) as i16).collect()
}

fn state() -> Value {
    let (known, on) = with(|m| (m.is_some(), m.as_ref().is_some_and(|m| m.on)));
    json!({ "known": known, "on": on, "steps": STEPS, "said": SAID.guard().len() })
}

/// Listens for one sentence, up to the pause after it. How loud it is goes to the page ("myvoice-level").
fn sentence(gen: u64) -> Result<Vec<i16>, String> {
    let rec = crate::dictation::listen_mic()?;
    let (t0, mut all, mut heard) = (Instant::now(), Vec::<f32>::new(), None::<Instant>);
    let mut floor = 0.004f32;
    loop {
        std::thread::sleep(Duration::from_millis(50));
        if GEN.load(SeqCst) != gen {
            return Err(String::new());
        }
        let s = crate::dictation::to_16k(&rec.take(), rec.rate);
        let loud = (s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32).sqrt();
        crate::moon::emit("myvoice-level", json!((loud * 6.).min(1.)));
        all.extend(s);
        if loud > (floor * 3.2).max(0.009) {
            heard = Some(Instant::now());
        } else {
            floor = floor * 0.95 + loud * 0.05;
        }
        // a breath in the middle is no end
        if heard.is_some_and(|h| h.elapsed() > Duration::from_millis(1100)) || t0.elapsed() > Duration::from_secs(12) {
            break;
        }
    }
    let said = whole(&all);
    if heard.is_none() || moonwho::speech_only(&said).len() < RATE {
        return Err(t("Çok kısa ya da çok sessiz geldi. Cümleyi normal sesinle, sonuna kadar söyle.", "That was too short or too quiet. Say the whole sentence in your normal voice."));
    }
    Ok(said)
}

/// What was said in all steps becomes the voice that is known.
fn learn(said: &[Vec<i16>]) -> Result<Known, String> {
    let v = moonwho::own().ok_or("the voice model does not read")?;
    Known::learn(&v, &moonwho::others(), said).ok_or_else(|| t("Cümleler birbirine yeterince benzemedi. Sessiz bir yerde, yalnız sen konuşarak yeniden dene.", "The sentences did not sound enough alike. Try again in a quiet place, with only you speaking."))
}

fn keep(m: Option<Mine>) -> Result<(), String> {
    match &m {
        Some(m) => crate::vault::write_sealed(&file(), &pack(m)).map_err(|e| e.to_string())?,
        None if file().exists() => std::fs::remove_file(file()).map_err(|e| e.to_string())?,
        None => {}
    }
    with(|k| *k = m);
    // the Windows listener cannot tell voices apart: which one may listen is settled anew
    if crate::settings::stored().wake_word {
        crate::wake::restart();
    }
    Ok(())
}

#[tauri::command]
pub fn myvoice_state() -> Value {
    state()
}

/// Sentence number `step` (from 0) is listened to. After the last one the voice is learned, and from then on only it is answered.
#[tauri::command]
pub async fn myvoice_hear(step: usize) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let gen = GEN.fetch_add(1, SeqCst) + 1;
        crate::wake::pause();
        let r = sentence(gen);
        if step + 1 < STEPS || r.is_err() {
            crate::wake::resume();
        }
        let said = {
            let mut all = SAID.guard();
            let one = r?;
            all.truncate(step);
            all.push(one);
            if all.len() < STEPS {
                return Ok(state());
            }
            std::mem::take(&mut *all)
        };
        // (nothing is listened to any more: it is being learned)
        crate::moon::emit("myvoice-level", json!(-1));
        let learned = learn(&said);
        crate::wake::resume();
        let known = learned?;
        // (left while it was learning)
        if GEN.load(SeqCst) == gen {
            keep(Some(Mine { on: true, known }))?;
        }
        Ok(state())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The page was left, or the user stops: nothing of what was said is kept.
#[tauri::command]
pub fn myvoice_stop() {
    GEN.fetch_add(1, SeqCst);
    SAID.guard().clear();
}

#[tauri::command]
pub async fn myvoice_on(on: bool) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(m) = with(|m| m.clone()) {
            keep(Some(Mine { on, ..m }))?;
        }
        Ok(state())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn myvoice_forget() -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(|| keep(None).map(|()| state())).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_reads_back_and_a_damaged_file_is_nobody() {
        let n: Vec<f32> = (0..512).map(|i| i as f32 / 512.).collect();
        let m = Mine { on: true, known: Known { sound: moonwho::Sound::read(&n).unwrap(), least: [0.05, 0.07] } };
        let b = unpack(&pack(&m)).unwrap();
        assert!(b.on && b.known == m.known);
        assert!(unpack(b"{}").is_none() && unpack(&pack(&m)[..200]).is_none());
        // nobody was learned: everybody is answered
        assert!(!on() && mine(&[]));
    }

    /// `FOOLMOON_HEY=<folder of name-eN.wav and name-tN.wav, 24 kHz>`: the whole way, from what the microphone gives to yes or no.
    #[test]
    #[ignore = "needs a folder of voices"]
    fn only_the_voice_that_was_taught_is_answered() {
        let dir = PathBuf::from(std::env::var("FOOLMOON_HEY").unwrap());
        let read = |n: &str| {
            let b = std::fs::read(dir.join(n)).unwrap();
            let x: Vec<f32> = b[44..].chunks_exact(2).map(|c| f32::from(i16::from_le_bytes([c[0], c[1]])) / 32768.).collect();
            crate::dictation::to_16k(&x, 24_000)
        };
        let known = learn(&(0..STEPS).map(|i| whole(&read(&format!("bm_george-e{i}.wav")))).collect::<Vec<_>>()).unwrap();
        with(|m| *m = unpack(&pack(&Mine { on: true, known })));
        let t0 = Instant::now();
        let got: Vec<bool> = ["bm_george", "am_michael", "bf_emma", "af_heart"].iter().flat_map(|n| [0, 4, 5].map(|i| mine(&read(&format!("{n}-t{i}.wav"))))).collect();
        println!("{got:?}, {:.0?} each", t0.elapsed() / got.len() as u32);
        assert!(got[..3].iter().all(|y| *y) && got[3..].iter().filter(|y| **y).count() <= 1);
        // nothing heard is nobody, while only one voice is answered
        assert!(!mine(&[]));
        with(|m| *m = None);
    }
}

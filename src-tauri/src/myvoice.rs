//! "Only answer me": the user's voice, learned from a few sentences, and whether something said is theirs (crates/moonwho). What was
//! said to teach it stays in memory until it is learned; only numbers are kept, sealed on this PC, and they grow with what is surely
//! the user. The model is run by Windows itself. It keeps other people and the television out. It is no lock: a recording passes.

use crate::Lock;
use moonwho::Known;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::{h, Interface};
use windows::Storage::Streams::{DataWriter, InMemoryRandomAccessStream, RandomAccessStreamReference};
use windows::AI::MachineLearning::{LearningModel, LearningModelBinding, LearningModelDevice, LearningModelDeviceKind, LearningModelSession, LearningModelSessionOptions, TensorFloat};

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
    json!({ "on": m.on, "sound": m.known.numbers() }).to_string().into_bytes()
}
fn unpack(b: &[u8]) -> Option<Mine> {
    let v: Value = serde_json::from_slice(b).ok()?;
    let n: Vec<f32> = v["sound"].as_array()?.iter().map(|x| x.as_f64().map(|x| x as f32)).collect::<Option<_>>()?;
    Some(Mine { on: v["on"] == true, known: Known::read(&n)? })
}

/// The model in memory, for as long as this is held.
struct Model(LearningModelSession);
impl Model {
    fn open() -> windows::core::Result<Model> {
        let s = InMemoryRandomAccessStream::new()?;
        let w = DataWriter::CreateDataWriter(&s)?;
        w.WriteBytes(moonwho::OWNER)?;
        w.StoreAsync()?.get()?;
        w.DetachStream()?;
        let m = LearningModel::LoadFromStream(&RandomAccessStreamReference::CreateFromStream(&s)?)?;
        // (the graphics card would have to wake up for it)
        let on = LearningModelDevice::Create(LearningModelDeviceKind::Cpu)?;
        let o = LearningModelSessionOptions::new()?;
        o.SetCloseModelOnSessionCreation(true)?;
        Ok(Model(LearningModelSession::CreateFromModelOnDeviceWithSessionOptions(&m, &on, &o)?))
    }
    fn run(&self, x: &[f32]) -> windows::core::Result<Vec<f32>> {
        let b = LearningModelBinding::CreateFromSession(&self.0)?;
        b.Bind(h!("x"), &TensorFloat::CreateFromShapeArrayAndDataArray(&[1, x.len() as i64], x)?)?;
        let y: TensorFloat = self.0.Evaluate(&b, h!(""))?.Outputs()?.Lookup(h!("y"))?.cast()?;
        Ok(y.GetAsVectorView()?.into_iter().collect())
    }
}
impl Drop for Model {
    fn drop(&mut self) {
        let _ = self.0.Close();
    }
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
    let heard = model(|v| known.hear(&|x| v.run(x).ok(), &whole(sound))).unwrap_or_else(|e| {
        crate::logs::write("foolmoon", &format!("voice model: {e}"));
        None
    });
    let Some(heard) = heard else { return false };
    if let Some(better) = heard.better {
        // (unless it was taught anew or forgotten meanwhile)
        let kept = with(|m| m.as_mut().filter(|m| m.known == known).map(|m| { m.known = better; pack(m) }));
        if let (Some(b), false) = (kept, cfg!(test)) {
            let _ = crate::vault::write_sealed(&file(), &b);
        }
    }
    heard.score >= 1.
}

/// Reading the model takes a third of a second and it holds about 80 MB. So it is read while somebody begins to speak, and goes when
/// nothing was asked of it for a while.
static HELD: Mutex<Option<(Model, Instant)>> = Mutex::new(None);
const STAYS: Duration = Duration::from_secs(8);

fn model<R>(ask: impl FnOnce(&Model) -> R) -> windows::core::Result<R> {
    let mut held = HELD.guard();
    let (m, _) = match held.take() {
        Some(h) => h,
        None => {
            let new = (Model::open()?, Instant::now());
            std::thread::spawn(|| loop {
                std::thread::sleep(Duration::from_secs(2));
                let mut h = HELD.guard();
                if h.as_ref().is_none_or(|(_, asked)| asked.elapsed() > STAYS) {
                    *h = None;
                    return;
                }
            });
            new
        }
    };
    let r = ask(&m);
    *held = Some((m, Instant::now()));
    Ok(r)
}

/// Somebody begins to speak: whose voice it is will be asked in a moment.
pub fn soon() {
    if on() {
        std::thread::spawn(|| model(|_| ()));
    }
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
    let (t0, mut all, mut heard, mut room) = (Instant::now(), Vec::<f32>::new(), None::<Instant>, crate::dictation::Room::default());
    loop {
        std::thread::sleep(Duration::from_millis(50));
        if GEN.load(SeqCst) != gen {
            return Err(String::new());
        }
        let s = crate::dictation::to_16k(&rec.take(), rec.rate);
        let loud = (s.iter().map(|v| v * v).sum::<f32>() / s.len().max(1) as f32).sqrt();
        let level = (loud * 6.).min(1.);
        crate::moon::emit("myvoice-level", json!(level));
        all.extend(s);
        if room.speech(level) {
            heard = Some(Instant::now());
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
    model(|v| Known::learn(&|x| v.run(x).ok(), said))
        .map_err(|e| t(&format!("Ses tanıma bu Windows'ta çalışmadı: {e}"), &format!("Telling voices apart does not work on this Windows: {e}")))?
        .ok_or_else(|| t("Cümleler birbirine yeterince benzemedi. Sessiz bir yerde, yalnız sen konuşarak yeniden dene.", "The sentences did not sound enough alike. Try again in a quiet place, with only you speaking."))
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
        // not only while one is said: between two of them the next one, which begins with the name, would be taken for a request
        crate::wake::teaching(true);
        let r = sentence(gen);
        if step + 1 < STEPS || r.is_err() {
            // (the window may be closed without a word)
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs(60));
                if GEN.load(SeqCst) == gen {
                    crate::wake::teaching(false);
                }
            });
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
        if GEN.load(SeqCst) == gen {
            crate::wake::teaching(false);
        }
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
    std::thread::spawn(|| crate::wake::teaching(false));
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
    use std::collections::{BTreeMap, HashMap};

    #[test]
    fn what_is_kept_reads_back_and_a_damaged_file_is_nobody() {
        let n: Vec<f32> = (0..385).map(|i| i as f32 / 512.).collect();
        let m = Mine { on: true, known: Known::read(&n).unwrap() };
        let b = unpack(&pack(&m)).unwrap();
        assert!(b.on && b.known == m.known);
        assert!(unpack(b"{}").is_none() && unpack(&pack(&m)[..200]).is_none());
        // nobody was learned: everybody is answered
        assert!(!on() && mine(&[]));
    }

    /// The same sound through the model it was made from (its own program, in Python) gave these.
    #[test]
    fn windows_runs_the_model_as_it_was_made() {
        let x: Vec<f32> = (0..moonwho::WINDOW)
            .map(|i| {
                let (t, w) = (i as f64 / 16_000., std::f64::consts::TAU);
                (0.3 * (w * (140. * t + 30. * t * t)).sin() + if (w * 3. * t).sin() > 0. { 0.15 * (w * 700. * t).sin() } else { 0. }) as f32
            })
            .collect();
        let got = Model::open().unwrap().run(&x).unwrap();
        let long = got.iter().map(|v| v * v).sum::<f32>().sqrt();
        let want = [0.06928, -0.0865, -0.05937, -0.00364, 0.09516, -0.03525, 0.17287, -0.02295, -0.03267, 0.00053, -0.02862, -0.04568];
        for (got, want) in got.iter().step_by(16).zip(want) {
            assert!((got / long - want).abs() < 0.02, "{} {want}", got / long);
        }
    }

    /// `FOOLMOON_HEY=<folder of name-eN.wav (four sentences to teach) and name-tN.wav (what is said later)>`: the whole way for
    /// everybody in it, from what the microphone gives to yes or no.
    #[test]
    #[ignore = "needs a folder of voices"]
    fn only_the_voice_that_was_taught_is_answered() {
        let dir = PathBuf::from(std::env::var("FOOLMOON_HEY").unwrap());
        let mut all: BTreeMap<String, [Vec<Vec<i16>>; 2]> = BTreeMap::new();
        let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|f| f.path()).collect();
        files.sort();
        for f in files {
            let b = std::fs::read(&f).unwrap();
            let x: Vec<f32> = b[44..].as_chunks::<2>().0.iter().map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.).collect();
            let name = f.file_stem().unwrap().to_string_lossy().into_owned();
            let (who, what) = name.rsplit_once('-').unwrap();
            let rate = u32::from_le_bytes(b[24..28].try_into().unwrap());
            all.entry(who.into()).or_default()[usize::from(what.starts_with('t'))].push(whole(&crate::dictation::to_16k(&x, rate)));
        }
        let (v, seen) = (Model::open().unwrap(), Mutex::new(HashMap::<Vec<u32>, Vec<f32>>::new()));
        let run = |x: &[f32]| {
            let key: Vec<u32> = x.iter().step_by(7).map(|v| v.to_bits()).collect();
            if let Some(y) = seen.guard().get(&key) {
                return Some(y.clone());
            }
            let y = v.run(x).ok()?;
            seen.guard().insert(key, y.clone());
            Some(y)
        };
        let mut n = [0usize; 5];
        for (who, [taught, _]) in &all {
            let Some(k) = Known::learn(&run, taught) else { n[4] += 1; println!("{who} was not learned"); continue };
            for (other, [_, later]) in &all {
                for yes in later.iter().filter_map(|x| k.hear(&run, x)).map(|h| h.score >= 1.) {
                    if who == other { n[0] += usize::from(!yes); n[1] += 1 } else { n[2] += usize::from(yes); n[3] += 1 }
                }
            }
        }
        println!("{} voices, {} not learned: turned away {} of {}, let in {} of {}", all.len(), n[4], n[0], n[1], n[2], n[3]);
        assert!(n[0] * 20 <= n[1] && n[2] * 16 <= n[3] && n[4] * 10 <= all.len());
        // and as the program asks: how long it takes from nothing
        let (_, [taught, later]) = all.iter().next().unwrap();
        with(|m| *m = unpack(&pack(&Mine { on: true, known: learn(taught).unwrap() })));
        let said: Vec<f32> = later[later.len() - 1].iter().map(|v| f32::from(*v) / 32768.).collect();
        for _ in 0..3 {
            let t0 = Instant::now();
            assert!(mine(&said));
            println!("answered after {:.0?}", t0.elapsed());
        }
        // nothing heard is nobody, while only one voice is answered
        assert!(!mine(&[]));
        with(|m| *m = None);
    }
}

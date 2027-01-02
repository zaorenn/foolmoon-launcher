//! Hold-to-talk dictation, no AI model involved.
//!
//! The keyboard hook reports when the dictation key goes down and up. While it is held the
//! microphone is recorded (16 kHz mono) and its level drives the notch waveform. Two engines
//! turn speech into text:
//! - Windows speech recognition: continuous dictation with live partial results.
//! - Whisper (whisper.cpp): fully offline, runs on the recording after the key is released;
//!   only available once the user installed it in Settings ▸ Components.
//!
//! With Whisper the words still show up while the key is held: whisper.rs keeps a server with
//! the model loaded and the recording so far is run through it every half second or so.
//!
//! On release the text is typed into the focused app, or sent to MoonAgent as a question when
//! the voice command key was used (or Shift was held with the dictation key). After the
//! "Hey Moon" wake word (wake.rs) it runs hands-free: the text goes to MoonAgent and recording
//! ends when the speaker pauses.

use crate::text::Fold;
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample};
use serde::Serialize;
use serde_json::json;
use std::os::windows::process::CommandExt;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use windows::core::HSTRING;
use windows::Foundation::TypedEventHandler;
use windows::Media::SpeechRecognition::{SpeechContinuousRecognitionSession, SpeechRecognitionResultStatus, SpeechRecognitionScenario, SpeechRecognitionTopicConstraint, SpeechRecognizer};

const RATE: u32 = 16_000;
const MAX_SECS: usize = 600;

pub enum Ev {
    /// A key went down; `agent` when it was the voice command key.
    Start { agent: bool },
    /// Started by the wake word: goes to MoonAgent and stops by itself after a pause in speech.
    Hands,
    /// Conversation mode, after an answer: like Hands, but silence just ends the conversation.
    Follow,
    Stop { agent: bool },
    Cancel,
}

static TX: OnceLock<Mutex<Sender<Ev>>> = OnceLock::new();
/// Current microphone level, f32 bits (0..1).
static LEVEL: AtomicU32 = AtomicU32::new(0);

#[derive(Serialize, Clone)]
struct State<'a> {
    state: &'a str, // listening | transcribing | done | error | idle
    agent: bool,
    engine: &'a str,
    text: &'a str,
    /// For errors: where the fix is ("settings:voice" or an ms-settings: page), empty if none.
    action: &'a str,
}

/// Why dictation cannot run, in words for the user, and where to fix it.
struct Problem {
    text: String,
    action: &'static str,
}

fn problem(tr_text: &str, en_text: &str, action: &'static str) -> Problem {
    Problem { text: if crate::tools::tr() { tr_text.into() } else { en_text.into() }, action }
}

/// A take started with the key is in progress (from the key going down until its words are out).
static HELD_TAKE: AtomicBool = AtomicBool::new(false);

/// Someone is dictating with the key right now; the launcher stays open meanwhile.
pub fn holding() -> bool {
    HELD_TAKE.load(Ordering::Acquire)
}

/// A take is in progress, however it was started.
static TAKE: AtomicBool = AtomicBool::new(false);

pub fn recording() -> bool {
    TAKE.load(Ordering::Acquire)
}

struct TakeDone;
impl Drop for TakeDone {
    fn drop(&mut self) {
        TAKE.store(false, Ordering::Release);
        HELD_TAKE.store(false, Ordering::Release);
    }
}

pub fn send(e: Ev) {
    if let Some(tx) = TX.get().and_then(|m| m.lock().ok()) {
        let _ = tx.send(e);
    }
}

pub fn start(app: AppHandle) {
    let (tx, rx) = channel();
    if TX.set(Mutex::new(tx)).is_err() {
        return;
    }
    let _ = std::thread::Builder::new().name("foolmoon-dictation".into()).spawn(move || worker(app, rx));
}

fn emit_state(app: &AppHandle, state: &str, agent: bool, engine: &str, text: &str) {
    let _ = app.emit("dict-state", State { state, agent, engine, text, action: "" });
}

fn emit_problem(app: &AppHandle, engine: &str, p: &Problem) {
    let _ = app.emit("dict-state", State { state: "error", agent: false, engine, text: &p.text, action: p.action });
}

/* ---------- microphone ---------- */

pub(crate) struct Recording {
    _stream: Option<cpal::Stream>,
    _feed: Option<StopOnDrop>,
    samples: Arc<Mutex<Vec<f32>>>,
    pub(crate) rate: u32,
}

impl Recording {
    /// The samples that came in since the last call, at the device's rate.
    pub(crate) fn take(&self) -> Vec<f32> {
        self.samples.lock().map(|mut s| std::mem::take(&mut *s)).unwrap_or_default()
    }
}

static WAKE_LEVEL: AtomicU32 = AtomicU32::new(0);

/// The chosen microphone for the wake word, which drains it as it goes (see Recording::take).
pub(crate) fn listen_mic() -> Result<Recording, String> {
    #[cfg(debug_assertions)]
    if let Some(r) = test_feed(&WAKE_LEVEL) {
        return Ok(r);
    }
    open_mic(&crate::settings::stored().dict_mic, &WAKE_LEVEL).map_err(|p| p.text)
}

/// Audio at the device's rate as 16 kHz, Whisper's rate.
pub(crate) fn to_16k(src: &[f32], from: u32) -> Vec<f32> {
    resample(src, from)
}

/// The language dictation listens in ("tr" or "en").
pub(crate) fn lang_now() -> &'static str {
    dict_lang()
}

/// Ends a feeding thread when the recording is dropped.
struct StopOnDrop(Arc<AtomicBool>);
impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Microphone sensitivity from Settings, f32 bits: every sample is multiplied by it.
static GAIN: AtomicU32 = AtomicU32::new(0x3F80_0000); // 1.0

/// The pause that ends a hands-free request, from Settings ▸ Dictation (0 = the default 1.2 s).
pub fn pause_ms(vad_ms: u32) -> u64 {
    match vad_ms {
        0 => 1200,
        ms => ms.clamp(400, 4000) as u64,
    }
}

/// Sets the microphone sensitivity (0 = as it comes).
pub fn set_gain(g: f64) {
    let g = if g > 0.0 { g.clamp(0.5, 4.0) as f32 } else { 1.0 };
    GAIN.store(g.to_bits(), Ordering::Relaxed);
}

fn push<T>(data: &[T], channels: usize, buf: &Mutex<Vec<f32>>, cap: usize, level: &AtomicU32)
where
    T: Sample,
    f32: FromSample<T>,
{
    let gain = f32::from_bits(GAIN.load(Ordering::Relaxed));
    let mut sum = 0f32;
    let mut n = 0usize;
    if let Ok(mut b) = buf.lock() {
        for frame in data.chunks(channels.max(1)) {
            let v = (frame.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / frame.len() as f32 * gain).clamp(-1.0, 1.0);
            sum += v * v;
            n += 1;
            if b.len() < cap {
                b.push(v);
            }
        }
    }
    if n > 0 {
        let rms = (sum / n as f32).sqrt();
        // speech sits around 0.02-0.2 RMS; spread that over the waveform's range. The loudest
        // block since the last look is kept, so short syllables still move the waveform.
        let v = (rms * 6.0).min(1.0);
        if v > f32::from_bits(level.load(Ordering::Relaxed)) {
            level.store(v.to_bits(), Ordering::Relaxed);
        }
    }
}

/// What the microphone says went wrong. A gap of a few milliseconds comes all day while the PC is busy and is told once in ten minutes, with
/// how many there were; it used to fill the log.
fn mic_fault(e: cpal::Error) {
    static GAPS: Mutex<(Option<Instant>, u32)> = Mutex::new((None, 0));
    let said = e.to_string();
    if !said.contains("underrun") && !said.contains("overrun") {
        crate::logs::write("foolmoon", &format!("mic: {said}"));
        return;
    }
    let mut g = GAPS.lock().unwrap_or_else(|e| e.into_inner());
    g.1 += 1;
    if g.0.is_none_or(|t| t.elapsed() > Duration::from_secs(600)) {
        crate::logs::write("foolmoon", &format!("mic: {} short gaps since the last such line", g.1));
        *g = (Some(Instant::now()), 0);
    }
}

fn build<T>(dev: &cpal::Device, cfg: cpal::StreamConfig, buf: Arc<Mutex<Vec<f32>>>, cap: usize, level: &'static AtomicU32) -> Result<cpal::Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let ch = cfg.channels as usize;
    dev.build_input_stream(cfg, move |data: &[T], _: &_| push(data, ch, &buf, cap, level), mic_fault, None).map_err(|e| e.to_string())
}

fn no_mic() -> Problem {
    problem(
        "Mikrofon bulunamadı. Bir mikrofon tak ya da Ses ayarlarından giriş aygıtını seç.",
        "No microphone found. Plug one in or pick an input device in Sound settings.",
        "ms-settings:sound",
    )
}

fn mic_problem(raw: &str) -> Problem {
    let l = raw.fold();
    if l.contains("denied") || l.contains("80070005") || l.contains("erişim") || l.contains("erisim") {
        return problem(
            "Mikrofon izni kapalı. Ayarlar ▸ Gizlilik ve güvenlik ▸ Mikrofon'da masaüstü uygulamalarına izin ver.",
            "Microphone access is off. Allow desktop apps in Settings ▸ Privacy & security ▸ Microphone.",
            "ms-settings:privacy-microphone",
        );
    }
    let mut p = no_mic();
    p.text = format!("{} ({raw})", p.text);
    p
}

/// A microphone Windows knows about, for the picker in Settings ▸ Dictation.
#[derive(Serialize, Clone)]
pub struct Mic {
    id: String,
    name: String,
    /// Windows' default input device.
    default: bool,
}

pub fn mics() -> Vec<Mic> {
    let host = cpal::default_host();
    let def = host.default_input_device().and_then(|d| d.id().ok()).map(|i| i.to_string());
    let Ok(devs) = host.input_devices() else { return Vec::new() };
    devs.filter_map(|d| {
        let id = d.id().ok()?.to_string();
        let name = d.description().ok()?.name().to_string();
        Some(Mic { default: def.as_deref() == Some(id.as_str()), id, name })
    })
    .collect()
}

/// The microphone picked in Settings when it is plugged in, otherwise Windows' default.
fn input_device(want: &str) -> Option<cpal::Device> {
    let host = cpal::default_host();
    if !want.is_empty() {
        if let Some(d) = want.parse::<cpal::DeviceId>().ok().and_then(|id| host.device_by_id(&id)) {
            return Some(d);
        }
    }
    host.default_input_device()
}

/// The name of the microphone dictation records from, if there is one.
pub fn mic_name() -> Option<String> {
    let dev = input_device(&crate::settings::stored().dict_mic)?;
    dev.description().ok().map(|d| d.name().to_string())
}

fn record() -> Result<Recording, Problem> {
    #[cfg(debug_assertions)]
    if let Some(r) = test_feed(&LEVEL) {
        return Ok(r);
    }
    open_mic(&crate::settings::stored().dict_mic, &LEVEL)
}

fn open_mic(want: &str, level: &'static AtomicU32) -> Result<Recording, Problem> {
    let dev = input_device(want).ok_or_else(no_mic)?;
    let sc = dev.default_input_config().map_err(|e| mic_problem(&e.to_string()))?;
    let rate = sc.sample_rate();
    let fmt = sc.sample_format();
    let cfg: cpal::StreamConfig = sc.into();
    let samples = Arc::new(Mutex::new(Vec::with_capacity(rate as usize * 10)));
    let cap = rate as usize * MAX_SECS;
    let stream = match fmt {
        SampleFormat::F32 => build::<f32>(&dev, cfg, samples.clone(), cap, level),
        SampleFormat::I16 => build::<i16>(&dev, cfg, samples.clone(), cap, level),
        SampleFormat::I32 => build::<i32>(&dev, cfg, samples.clone(), cap, level),
        SampleFormat::U16 => build::<u16>(&dev, cfg, samples.clone(), cap, level),
        SampleFormat::I8 => build::<i8>(&dev, cfg, samples.clone(), cap, level),
        f => Err(format!("unsupported microphone format {f}")),
    }
    .map_err(|e| mic_problem(&e))?;
    stream.play().map_err(|e| mic_problem(&e.to_string()))?;
    Ok(Recording { _stream: Some(stream), _feed: None, samples, rate })
}

/// Debug builds only: when %TEMP%\foolmoon-test-speech.wav exists, dictation hears that file
/// (played in real time) instead of the microphone, so the whole path can be tried without
/// anyone speaking.
#[cfg(debug_assertions)]
fn test_feed(level: &'static AtomicU32) -> Option<Recording> {
    let b = std::fs::read(std::env::temp_dir().join("foolmoon-test-speech.wav")).ok()?;
    if b.len() < 44 || &b[..4] != b"RIFF" {
        return None;
    }
    let ch = u16::from_le_bytes([b[22], b[23]]).max(1) as usize;
    let rate = u32::from_le_bytes([b[24], b[25], b[26], b[27]]);
    let data = b.windows(4).position(|w| w == b"data").map(|p| p + 8)?;
    let pcm: Vec<f32> = b[data..].chunks_exact(2 * ch).map(|f| f.as_chunks::<2>().0.iter().map(|s| i16::from_le_bytes(*s) as f32 / 32768.0).sum::<f32>() / ch as f32).collect();
    let samples = Arc::new(Mutex::new(Vec::new()));
    let stop = Arc::new(AtomicBool::new(false));
    let (buf, st) = (samples.clone(), stop.clone());
    std::thread::spawn(move || {
        let step = rate as usize / 50;
        for chunk in pcm.chunks(step) {
            if st.load(Ordering::Relaxed) {
                return;
            }
            push(chunk, 1, &buf, usize::MAX, level);
            std::thread::sleep(Duration::from_millis(20));
        }
        // then room silence until the key comes up
        while !st.load(Ordering::Relaxed) {
            push(&vec![0f32; step], 1, &buf, usize::MAX, level);
            std::thread::sleep(Duration::from_millis(20));
        }
    });
    Some(Recording { _stream: None, _feed: Some(StopOnDrop(stop)), samples, rate })
}

/// Which mic test is the current one: a test asked for while another runs (another mic picked
/// mid-test) takes its place, instead of being turned away while the old mic's level is shown.
static TEST_GEN: AtomicU64 = AtomicU64::new(0);
static TEST_LEVEL: AtomicU32 = AtomicU32::new(0);

/// Listens to a microphone for a few seconds and streams its level ("mic-level", 0..1, then -1
/// when done) so the user can see the right one is picked.
pub fn test_mic(app: AppHandle, id: String) -> Result<(), String> {
    let gen = TEST_GEN.fetch_add(1, Ordering::AcqRel) + 1;
    let current = move || TEST_GEN.load(Ordering::Acquire) == gen;
    std::thread::spawn(move || {
        match open_mic(&id, &TEST_LEVEL) {
            Ok(rec) => {
                let t0 = Instant::now();
                while t0.elapsed() < Duration::from_secs(6) {
                    std::thread::sleep(Duration::from_millis(60));
                    // replaced by a newer test: that one reports from here on, and says when it ends
                    if !current() {
                        return;
                    }
                    let v = f32::from_bits(TEST_LEVEL.swap(0, Ordering::Relaxed));
                    let _ = app.emit("mic-level", v);
                }
                drop(rec);
            }
            Err(p) if current() => {
                let _ = app.emit("mic-level-error", p.text);
            }
            Err(_) => return,
        }
        if current() {
            let _ = app.emit("mic-level", -1.0f32);
        }
    });
    Ok(())
}

/// Loudest 50 ms stretch of a recording, as RMS. Speech is well above 0.01; a quiet room is not.
fn peak_rms(samples: &[f32]) -> f32 {
    samples.chunks((RATE / 20) as usize).map(|c| (c.iter().map(|s| s * s).sum::<f32>() / c.len().max(1) as f32).sqrt()).fold(0.0, f32::max)
}

/// Linear resampling to 16 kHz.
fn resample(src: &[f32], from: u32) -> Vec<f32> {
    if from == RATE || src.is_empty() {
        return src.to_vec();
    }
    let ratio = from as f64 / RATE as f64;
    let n = (src.len() as f64 / ratio) as usize;
    (0..n)
        .map(|i| {
            let p = i as f64 * ratio;
            let j = p as usize;
            let f = (p - j as f64) as f32;
            let a = src[j.min(src.len() - 1)];
            let b = src[(j + 1).min(src.len() - 1)];
            a + (b - a) * f
        })
        .collect()
}

/// 16-bit PCM mono WAV.
pub(crate) fn wav(samples: &[f32]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut v = Vec::with_capacity(44 + data_len as usize);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&(36 + data_len).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes()); // PCM
    v.extend_from_slice(&1u16.to_le_bytes()); // mono
    v.extend_from_slice(&RATE.to_le_bytes());
    v.extend_from_slice(&(RATE * 2).to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&data_len.to_le_bytes());
    for s in samples {
        v.extend_from_slice(&((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
    }
    v
}

/* ---------- Windows speech recognition ---------- */

struct WinRec {
    _rec: SpeechRecognizer,
    session: SpeechContinuousRecognitionSession,
    finals: Arc<Mutex<Vec<String>>>,
    hypo: Arc<Mutex<String>>,
}

fn ro_init() {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
    }
}

/// Languages Windows can take dictation in on this PC ("en-US", …). Empty when no speech
/// language pack is installed, which is common: Windows only ships one with some display
/// languages, and there is none for Turkish at all.
pub fn win_languages() -> Vec<String> {
    ro_init();
    SpeechRecognizer::SupportedTopicLanguages().map(|v| v.into_iter().filter_map(|l| l.LanguageTag().ok().map(|t| t.to_string())).collect()).unwrap_or_default()
}

/// The language to dictate in: the one picked in Settings, otherwise the one the user most likely
/// speaks. Whisper itself is let find out which is spoken (whisper_lang); this is for Windows
/// speech, the wake word, and for reading again what Whisper took for a third language.
fn dict_lang() -> &'static str {
    match crate::settings::stored().dict_lang.as_str() {
        "tr" => "tr",
        "en" => "en",
        _ if speaks_turkish() => "tr",
        _ => "en",
    }
}

/// What Whisper is told to listen for: the language picked in Settings; with Automatic none, so
/// it hears for itself whether Turkish or English is spoken. It was told the app's language, so a
/// Turkish speaker with FoolMoon in English got Whisper's English guesses at Turkish speech: a
/// translation, or the same few words over and over.
fn whisper_lang() -> &'static str {
    match crate::settings::stored().dict_lang.as_str() {
        "tr" => "tr",
        "en" => "en",
        _ => "auto",
    }
}

/// The user most likely speaks Turkish: FoolMoon or Windows is in Turkish, or a Turkish keyboard
/// is installed (many keep Windows and the app in English and type in Turkish).
fn speaks_turkish() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyboardLayoutList, HKL};
    static SIGNS: OnceLock<bool> = OnceLock::new();
    const TURKISH: usize = 0x1f;
    crate::tools::tr()
        || *SIGNS.get_or_init(|| unsafe {
            let mut list = [HKL::default(); 32];
            let n = GetKeyboardLayoutList(Some(&mut list)).clamp(0, 32) as usize;
            windows::Win32::Globalization::GetUserDefaultUILanguage() as usize & 0x3ff == TURKISH || list[..n].iter().any(|h| h.0 as usize & 0x3ff == TURKISH)
        })
}

/// Whisper heard Turkish or English, as its text tells: letters from another alphabet, or the
/// letters of the Turkic languages written like Turkish (Azerbaijani's ə, Turkmen's ň; short
/// Turkish is now and then taken for one of them), mean it took the speech for another language.
fn ours(text: &str) -> bool {
    !text.chars().any(|c| c.is_alphabetic() && c as u32 > 0x24F || matches!(c, 'ə' | 'Ə' | 'ň' | 'Ň'))
}

/// Whisper over speech in the dictation language. With Automatic it first hears which language
/// is spoken; what it took for neither Turkish nor English is read again in the likely one.
fn transcribe(samples: &[f32], quick: bool, wait: Duration) -> Option<Result<String, String>> {
    let lang = whisper_lang();
    // the user's word book: Whisper spells words it was told to expect their way
    let hint = crate::dictpolish::prompt(&crate::settings::stored().dict_words);
    match crate::whisper::transcribe_with(samples, lang, quick, wait, &hint)? {
        Ok(t) if lang == "auto" && !ours(&t) => crate::whisper::transcribe_with(samples, dict_lang(), quick, wait, &hint),
        r => Some(r),
    }
}

/// The Windows dictation language to use for `want` ("tr"/"en"), if Windows has one.
fn win_lang_for(langs: &[String], want: &str) -> Option<String> {
    langs.iter().find(|l| l.fold().starts_with(want)).cloned()
}

fn win_recognizer(app: &AppHandle, tag: &str) -> Result<WinRec, String> {
    // Windows sends what it hears to Microsoft; Whisper listens on this PC
    crate::veil::shut()?;
    ro_init();
    let e = |x: windows::core::Error| format!("0x{:08X} {}", x.code().0 as u32, x.message());
    let l = windows::Globalization::Language::CreateLanguage(&HSTRING::from(tag)).map_err(e)?;
    let rec = SpeechRecognizer::Create(&l).map_err(e)?;
    let topic = SpeechRecognitionTopicConstraint::Create(SpeechRecognitionScenario::Dictation, &HSTRING::from("dictation")).map_err(e)?;
    rec.Constraints().map_err(e)?.Append(&topic).map_err(e)?;
    let compiled = rec.CompileConstraintsAsync().map_err(e)?.get().map_err(e)?;
    if compiled.Status().map_err(e)? != SpeechRecognitionResultStatus::Success {
        return Err(format!("{:?}", compiled.Status().map_err(e)?));
    }
    // A pause in the middle of a sentence must not end the session while the key is held.
    if let Ok(s) = rec.ContinuousRecognitionSession() {
        let _ = s.SetAutoStopSilenceTimeout(windows::Foundation::TimeSpan { Duration: (MAX_SECS as i64) * 10_000_000 });
    }
    let finals = Arc::new(Mutex::new(Vec::new()));
    let hypo = Arc::new(Mutex::new(String::new()));
    let (a, f2, h2) = (app.clone(), finals.clone(), hypo.clone());
    rec.HypothesisGenerated(&TypedEventHandler::new(move |_, args: windows::core::Ref<windows::Media::SpeechRecognition::SpeechRecognitionHypothesisGeneratedEventArgs>| {
        if let Some(args) = args.as_ref() {
            let t = args.Hypothesis()?.Text()?.to_string();
            if let Ok(mut h) = h2.lock() {
                h.clone_from(&t);
            }
            let done = f2.lock().map(|f| f.join(" ")).unwrap_or_default();
            let _ = a.emit("dict-text", json!({"text": format!("{done} {t}").trim(), "final": false}));
        }
        Ok(())
    }))
    .map_err(e)?;
    let session = rec.ContinuousRecognitionSession().map_err(e)?;
    let (a, f2, h2) = (app.clone(), finals.clone(), hypo.clone());
    session
        .ResultGenerated(&TypedEventHandler::new(move |_, args: windows::core::Ref<windows::Media::SpeechRecognition::SpeechContinuousRecognitionResultGeneratedEventArgs>| {
            if let Some(args) = args.as_ref() {
                let t = args.Result()?.Text()?.to_string();
                if !t.trim().is_empty() {
                    if let Ok(mut f) = f2.lock() {
                        f.push(t.trim().to_string());
                        let _ = a.emit("dict-text", json!({"text": f.join(" "), "final": true}));
                    }
                }
                if let Ok(mut h) = h2.lock() {
                    h.clear();
                }
            }
            Ok(())
        }))
        .map_err(e)?;
    Ok(WinRec { _rec: rec, session, finals, hypo })
}

impl WinRec {
    fn begin(&self) -> Result<(), String> {
        if let Ok(mut f) = self.finals.lock() {
            f.clear();
        }
        if let Ok(mut h) = self.hypo.lock() {
            h.clear();
        }
        let e = |x: windows::core::Error| format!("0x{:08X} {}", x.code().0 as u32, x.message());
        self.session.StartAsync().map_err(e)?.get().map_err(e)
    }
    fn end(&self) -> String {
        if let Ok(op) = self.session.StopAsync() {
            let _ = op.get();
        }
        // the last result arrives just after the session stops
        std::thread::sleep(Duration::from_millis(150));
        let f = self.finals.lock().map(|f| f.join(" ")).unwrap_or_default();
        if f.trim().is_empty() {
            self.hypo.lock().map(|h| h.trim().to_string()).unwrap_or_default()
        } else {
            f
        }
    }
    fn abort(&self) {
        if let Ok(op) = self.session.CancelAsync() {
            let _ = op.get();
        }
    }
}

fn no_engine() -> Problem {
    problem(
        "Dikte için konuşma motoru yok: Windows'ta konuşma tanıma dil paketi yüklü değil, Whisper da kurulmamış. Ayarlar ▸ Dikte'den çevrimdışı Whisper'ı tek tıkla kurabilirsin.",
        "There is no speech engine for dictation: Windows has no speech recognition language installed and Whisper is not installed. Install offline Whisper in one click from Settings ▸ Dictation.",
        "settings:voice",
    )
}

fn no_whisper() -> Problem {
    problem("Whisper henüz kurulu değil. Ayarlar ▸ Dikte'den kurabilirsin.", "Whisper is not installed yet. Install it from Settings ▸ Dictation.", "settings:voice")
}

fn no_win_lang(want: &str) -> Problem {
    let (tr_name, en_name) = if want == "tr" { ("Türkçe", "Turkish") } else { ("İngilizce", "English") };
    problem(
        &format!("Windows konuşma tanıma {tr_name} dikte edemiyor (bu dil için konuşma paketi yok). Ayarlar ▸ Dikte'den çevrimdışı Whisper'ı kur ya da Windows'a bir konuşma dili ekle."),
        &format!("Windows speech recognition cannot take dictation in {en_name} here (no speech pack for it). Install offline Whisper from Settings ▸ Dictation, or add a speech language to Windows."),
        "settings:voice",
    )
}

/// Turns a Windows speech error into what to do about it. Matched on the HRESULT, since the
/// message text comes in the Windows display language.
fn speech_problem(raw: &str) -> Problem {
    let l = raw.fold();
    if l.contains("0x80045509") {
        return problem(
            "Windows konuşma tanıma için Ayarlar ▸ Gizlilik ve güvenlik ▸ Konuşma ▸ Çevrimiçi konuşma tanıma açık olmalı. Tamamen yerel çalışan Whisper'ı Ayarlar ▸ Dikte'den kurabilirsin.",
            "Windows speech recognition needs Settings ▸ Privacy & security ▸ Speech ▸ Online speech recognition. For fully offline dictation install Whisper from Settings ▸ Dictation.",
            "ms-settings:privacy-speech",
        );
    }
    if l.contains("0x800455bc") || l.contains("0x80070490") || l.contains("topiclanguagenotsupported") {
        return no_win_lang(dict_lang());
    }
    if l.contains("0x80070005") || l.contains("0x80045510") {
        return mic_problem("access denied");
    }
    problem(&format!("Windows konuşma tanıma başlamadı: {raw}"), &format!("Windows speech recognition did not start: {raw}"), "settings:voice")
}

/// What can listen on this PC now, for Settings ▸ Dictation.
#[derive(Serialize)]
pub struct Status {
    /// Windows dictation languages ("en-US", …).
    windows: Vec<String>,
    whisper: bool,
    /// The microphone dictation records from.
    mic: Option<String>,
    /// Every microphone, for the picker.
    mics: Vec<Mic>,
    /// The engine dictation will use with the current settings ("" when none can).
    engine: &'static str,
    /// The language it will listen for ("tr" / "en").
    lang: &'static str,
    /// Why it cannot run, when it cannot.
    problem: Option<String>,
}

pub fn status() -> Status {
    let windows = win_languages();
    let whisper = crate::components::whisper().is_some();
    let picked = pick_engine(&windows, whisper);
    Status { mic: mic_name(), mics: mics(), engine: picked.as_ref().map(|e| e.0).unwrap_or(""), lang: dict_lang(), problem: picked.err().map(|p| p.text), windows, whisper }
}

/* ---------- Whisper ---------- */

/// The final text: from the warm server when it is up (it usually is, it started with the
/// recording), otherwise from whisper-cli.
fn whisper(samples: &[f32]) -> Result<String, String> {
    if let Some(r) = transcribe(samples, false, Duration::from_secs(4)) {
        match r {
            Ok(t) => return Ok(clean_whisper(&t)),
            Err(e) => crate::logs::write("foolmoon", &format!("{e}; trying whisper-cli")),
        }
    }
    whisper_cli(samples)
}

/// What was said in a recording of somebody (meet.rs); "" when it was no speech.
pub fn words(samples: &[f32]) -> Result<String, String> {
    crate::whisper::warm();
    whisper(samples)
}

/// A short piece of what somebody else says, for the captions of a call: quick, or not at all.
pub fn caption(samples: &[f32]) -> Option<String> {
    // (over silence Whisper writes a word of its own)
    if samples.iter().map(|x| x * x).sum::<f32>() < 0.000_004 * samples.len() as f32 {
        return None;
    }
    crate::whisper::warm();
    let t = clean_whisper(&transcribe(samples, true, Duration::from_secs(6))?.ok()?);
    (!t.is_empty()).then_some(t)
}

/// The same for what the PC plays, in whatever language that is: neither the dictation's own language nor its word book count.
pub fn subtitle(samples: &[f32]) -> Option<String> {
    crate::whisper::warm();
    // (the first piece waits until the model is loaded)
    let t = clean_whisper(&crate::whisper::transcribe_with(samples, "auto", true, Duration::from_secs(20), "")?.ok()?);
    t.contains(char::is_alphabetic).then_some(t)
}

/// A piece of a video (inside.rs), in whatever language it is; "" when it was no speech. It may take its time.
pub fn heard(samples: &[f32]) -> Result<String, String> {
    crate::whisper::warm();
    let t = clean_whisper(&crate::whisper::transcribe_with(samples, "auto", false, Duration::from_secs(60), "").ok_or("whisper")??);
    Ok(if t.contains(char::is_alphabetic) { t } else { String::new() })
}

fn whisper_cli(samples: &[f32]) -> Result<String, String> {
    let (exe, model) = crate::components::whisper().ok_or("whisper not installed")?;
    let file = std::env::temp_dir().join(format!("foolmoon-dictation-{}.wav", std::process::id()));
    std::fs::write(&file, wav(samples)).map_err(|e| e.to_string())?;
    let threads = std::thread::available_parallelism().map(|n| n.get().clamp(2, 8)).unwrap_or(4).to_string();
    let hint = crate::dictpolish::prompt(&crate::settings::stored().dict_words);
    let run = |lang: &str| {
        let mut cmd = std::process::Command::new(&exe);
        cmd.args(["-nt", "-np", "-t", &threads, "-l", lang]);
        if !hint.is_empty() {
            cmd.arg("--prompt").arg(&hint);
        }
        let out = cmd
            .arg("-m")
            .arg(&model)
            .arg("-f")
            .arg(&file)
            .current_dir(exe.parent().unwrap_or(std::path::Path::new(".")))
            .creation_flags(0x0800_0000)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| e.to_string())?;
        crate::engine::tie_to_app(&out);
        // one that hangs is ended: a minute, and five times as long as was spoken
        let limit = Duration::from_secs(60) + Duration::from_secs_f32(samples.len() as f32 / RATE as f32 * 5.0);
        let pid = out.id();
        let (done, wait) = channel::<()>();
        let late = std::thread::spawn(move || {
            let over = wait.recv_timeout(limit) == Err(std::sync::mpsc::RecvTimeoutError::Timeout);
            if over {
                crate::engine::kill_tree(pid);
            }
            over
        });
        let out = out.wait_with_output().map_err(|e| e.to_string());
        let _ = done.send(());
        if late.join().unwrap_or(false) {
            return Err(crate::tools::t("Whisper zamanında bitiremedi. Daha küçük bir model seçmeyi dene.", "Whisper did not finish in time. Try a smaller model."));
        }
        let out = out?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            return Err(format!("whisper: {}", err.lines().last().unwrap_or("failed")));
        }
        Ok(clean_whisper(&String::from_utf8_lossy(&out.stdout)))
    };
    let lang = whisper_lang();
    let out = match run(lang) {
        Ok(t) if lang == "auto" && !ours(&t) => run(dict_lang()),
        r => r,
    };
    let _ = std::fs::remove_file(&file);
    out
}

/// Whisper's text without its markers ("[BLANK_AUDIO]", "(music)") and the stock lines it makes
/// up from silence, which come from subtitle files it was trained on. It also likes to put a
/// whole sentence in quotes, as if it were a line of dialogue; nobody dictates those. Nor the
/// loops it falls into (unloop).
pub(crate) fn clean_whisper(out: &str) -> String {
    unloop(&made_up_out(out))
}

/// Whisper caught in a loop writes the same word or phrase again and again ("bunu yap bunu yap
/// bunu yap"), most of all over a piece of speech cut off in the middle of a word. A phrase three
/// times in a row, or a word four times, is said once; fewer stay, as people do say "yavaş yavaş"
/// or "no no no". Digits and number words are left alone: a phone number repeats them.
pub(crate) fn unloop(text: &str) -> String {
    const NUMBERS: &[&str] = &["sifir", "bir", "iki", "uc", "dort", "bes", "alti", "yedi", "sekiz", "dokuz", "zero", "oh", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine"];
    let words: Vec<&str> = text.split_whitespace().collect();
    let keys: Vec<String> = words.iter().map(|w| w.fold().chars().filter(|c| c.is_alphanumeric()).collect()).collect();
    let mut out: Vec<&str> = Vec::with_capacity(words.len());
    let mut i = 0;
    while i < words.len() {
        let mut skip = 0;
        for n in 1..=8.min((words.len() - i) / 3) {
            let unit = &keys[i..i + n];
            if unit.iter().any(String::is_empty) || (n == 1 && (unit[0].chars().all(|c| c.is_ascii_digit()) || NUMBERS.contains(&unit[0].as_str()))) {
                continue;
            }
            let mut reps = 1;
            while i + (reps + 1) * n <= words.len() && keys[i + reps * n..i + (reps + 1) * n] == *unit {
                reps += 1;
            }
            if reps >= if n == 1 { 4 } else { 3 } {
                skip = (reps - 1) * n;
                out.extend(&words[i..i + n]);
                i += n;
                break;
            }
        }
        if skip > 0 {
            i += skip;
            continue;
        }
        out.push(words[i]);
        i += 1;
    }
    out.join(" ")
}

/// Whisper's text without its markers and the lines it makes up (see clean_whisper).
fn made_up_out(out: &str) -> String {
    const MADE_UP: &[&str] = &["altyazı m.k.", "altyazı m.k", "izlediğiniz için teşekkürler", "thanks for watching", "thank you for watching", "abone olmayı unutmayın"];
    let text = out
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !(l.starts_with('[') && l.ends_with(']')) && !(l.starts_with('(') && l.ends_with(')')))
        .filter(|l| !MADE_UP.iter().any(|m| l.fold().trim_matches(|c: char| !c.is_alphanumeric()) == m.fold().trim_end_matches('.')))
        .collect::<Vec<_>>()
        .join(" ");
    let quote = |c: char| matches!(c, '"' | '“' | '”' | '«' | '»');
    if text.starts_with(quote) && text.ends_with(quote) && text.chars().filter(|c| quote(*c)).count() == 2 {
        return text.trim_matches(quote).trim().to_string();
    }
    text
}

/* ---------- the worker ---------- */

/// Picks the engine for the current settings: the chosen one if it can run, otherwise Whisper
/// when installed, otherwise Windows when it has a language for this. Also returns the Windows
/// language tag to use.
fn pick_engine(win_langs: &[String], has_whisper: bool) -> Result<(&'static str, Option<String>), Problem> {
    let want = dict_lang();
    // with Automatic, Windows speaks the other language when it has none for the likely one
    // (it has no Turkish at all)
    let auto = whisper_lang() == "auto";
    let win = win_lang_for(win_langs, want).or_else(|| auto.then(|| win_lang_for(win_langs, if want == "tr" { "en" } else { "tr" })).flatten());
    match crate::settings::stored().dict_engine.as_str() {
        "whisper" if has_whisper => Ok(("whisper", None)),
        "whisper" => Err(no_whisper()),
        "windows" => win.map(|t| ("windows", Some(t))).ok_or_else(|| no_win_lang(want)),
        _ if has_whisper => Ok(("whisper", None)),
        _ => match win {
            Some(t) => Ok(("windows", Some(t))),
            None if win_langs.is_empty() => Err(no_engine()),
            None => Err(no_win_lang(want)),
        },
    }
}

fn worker(app: AppHandle, rx: Receiver<Ev>) {
    // The Windows recognizer is slow to build, so it is kept, together with its language.
    let mut win: Option<(WinRec, String)> = None;
    // Asking Windows for its languages takes a moment; once a minute is plenty.
    let mut langs: Option<(Instant, Vec<String>)> = None;
    loop {
        let ev = match rx.recv_timeout(Duration::from_secs(60)) {
            Ok(ev) => ev,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                crate::whisper::reap();
                continue;
            }
            Err(_) => return,
        };
        let (hands, to_agent, follow) = match ev {
            Ev::Start { agent } => (false, agent, false),
            Ev::Hands => (true, true, false),
            Ev::Follow => (true, true, true),
            _ => continue,
        };
        if to_agent {
            // what is said next may need no model: what understands it is read in while it is spoken
            crate::meaning::wake();
            crate::mind::wake();
        }
        TAKE.store(true, Ordering::Release);
        if !hands {
            HELD_TAKE.store(true, Ordering::Release);
        }
        let _take = TakeDone;
        // the conversation is over when nothing more is said
        let talk_end = || {
            if follow {
                let _ = app.emit("talk-end", ());
            }
        };
        crate::wake::pause();
        let started = Instant::now();
        // where the words are meant for
        let front = crate::fg::front_now();
        crate::fg::remember(0);
        // Say right away when nothing can listen, instead of drawing a waveform that leads nowhere.
        let fail = |p: Problem, eng: &str| {
            emit_problem(&app, eng, &p);
            if !hands {
                drain_until_stop(&rx);
            }
            crate::wake::resume();
        };
        let has_whisper = crate::components::whisper().is_some();
        // (not asked when Whisper listens: the first word would be over by the time the microphone is open)
        let by_whisper = has_whisper && crate::settings::stored().dict_engine != "windows";
        if !by_whisper && langs.as_ref().is_none_or(|(t, _)| t.elapsed() > Duration::from_secs(60)) {
            langs = Some((Instant::now(), win_languages()));
        }
        let (mut eng, tag) = match pick_engine(langs.as_ref().map(|l| l.1.as_slice()).unwrap_or_default(), has_whisper) {
            Ok(e) => e,
            Err(p) => {
                fail(p, "");
                continue;
            }
        };
        let rec = match record() {
            Ok(r) => Some(r),
            Err(p) if eng == "whisper" => {
                fail(p, eng);
                continue;
            }
            Err(_) => None, // Windows speech opens the mic on its own; only the waveform is lost
        };
        if let (true, Some(tag)) = (eng == "windows", tag) {
            if win.as_ref().is_some_and(|(_, t)| *t != tag) {
                win = None;
            }
            let started_ok = match &win {
                Some((w, _)) => w.begin(),
                None => win_recognizer(&app, &tag).and_then(|w| {
                    w.begin()?;
                    win = Some((w, tag));
                    Ok(())
                }),
            };
            if let Err(e) = started_ok {
                win = None;
                // Whisper can take over for this recording when it is there.
                if has_whisper && rec.is_some() {
                    eng = "whisper";
                } else {
                    fail(speech_problem(&e), eng);
                    continue;
                }
            }
        }
        // Words while the key is held: Windows sends its own guesses; for Whisper the warm
        // server goes over the recording so far whenever another half second has come in.
        let live = eng == "whisper" && rec.is_some() && crate::whisper::server_installed();
        if live {
            crate::whisper::warm();
        }
        let (ptx, prx) = channel::<String>();
        let in_flight = Arc::new(AtomicBool::new(false));
        let (mut fed, mut asked, mut whole) = (0usize, Instant::now(), None::<Instant>);
        crate::early::begin();
        emit_state(&app, "listening", hands || to_agent, eng, "");
        if hands {
            crate::myvoice::soon();
        }
        // Stream the level to the notch until the key comes back up, or, hands-free, until the
        // speaker pauses.
        let has_level = rec.is_some();
        let mut heard: Option<Instant> = None;
        let mut room = Room::default();
        let pause = Duration::from_millis(pause_ms(crate::settings::stored().vad_ms));
        let stop = loop {
            match rx.recv_timeout(Duration::from_millis(50)) {
                Ok(Ev::Stop { agent }) => break Some(agent || hands || to_agent),
                Ok(Ev::Cancel) => break None,
                Ok(Ev::Start { .. } | Ev::Hands | Ev::Follow) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    let lv = f32::from_bits(LEVEL.swap(0, Ordering::Relaxed));
                    let _ = app.emit("dict-level", lv);
                    // more is not recorded: what was said until now is taken rather than the rest lost
                    if !hands && started.elapsed() > Duration::from_secs(MAX_SECS as u64) {
                        break Some(to_agent);
                    }
                    if let (true, Some(r)) = (live, &rec) {
                        while let Ok(t) = prx.try_recv() {
                            whole = crate::early::complete(&t).then_some(asked);
                            let _ = app.emit("dict-text", json!({"text": t, "final": false}));
                        }
                        let n = r.samples.lock().map(|s| s.len()).unwrap_or(0);
                        let rate = r.rate as usize;
                        if !in_flight.load(Ordering::Acquire) && n >= rate * 4 / 5 && n >= fed + rate / 2 && crate::whisper::ready() {
                            (fed, asked) = (n, Instant::now());
                            // Whisper hears 30 s at a time; a longer take shows its latest part.
                            let from = n.saturating_sub(rate * 28);
                            let snap = r.samples.lock().map(|s| s[from..n].to_vec()).unwrap_or_default();
                            let (tx, busy) = (ptx.clone(), in_flight.clone());
                            busy.store(true, Ordering::Release);
                            std::thread::spawn(move || {
                                struct Done(Arc<AtomicBool>);
                                impl Drop for Done {
                                    fn drop(&mut self) {
                                        self.0.store(false, Ordering::Release);
                                    }
                                }
                                let _done = Done(busy);
                                let s = resample(&snap, rate as u32);
                                if peak_rms(&s) >= 0.008 {
                                    if let Some(Ok(t)) = transcribe(&s, true, Duration::ZERO) {
                                        let t = clean_whisper(&t);
                                        // (what is said without a key may be anybody's)
                                        if from == 0 && (to_agent || hands && crate::myvoice::mine(&s)) {
                                            crate::early::hear(&t);
                                        }
                                        if !t.is_empty() {
                                            let _ = tx.send(if from > 0 { format!("… {t}") } else { t });
                                        }
                                    }
                                }
                            });
                        }
                    }
                    if hands {
                        if room.speech(lv) {
                            heard = Some(Instant::now());
                        }
                        let t = started.elapsed();
                        // (a quick request read whole after its last word waits for nothing more)
                        let quiet = heard.map(|h| h.elapsed() > if whole.is_some_and(|w| w > h) { pause.min(crate::early::SHORT) } else { pause }).unwrap_or(t > Duration::from_secs(6));
                        if (has_level && quiet) || t > Duration::from_secs(if has_level { 90 } else { 7 }) + pause.saturating_sub(Duration::from_millis(1200)) {
                            if follow && heard.is_none() && has_level {
                                break None;
                            }
                            break Some(heard.is_some() || !has_level);
                        }
                    }
                }
                Err(_) => return,
            }
        };
        let samples = rec.map(|r| {
            let raw = r.samples.lock().map(|s| s.clone()).unwrap_or_default();
            resample(&raw, r.rate)
        });
        let windows = eng == "windows";
        let Some(agent) = stop.filter(|_| started.elapsed() > Duration::from_millis(350)) else {
            crate::early::begin();
            if let (true, Some((w, _))) = (windows, &win) {
                w.abort();
            }
            emit_state(&app, "idle", false, eng, "");
            talk_end();
            crate::wake::resume();
            continue;
        };
        emit_state(&app, "transcribing", agent, eng, "");
        // what is said without a key may be anybody's; whoever holds the key is here
        let mine = !hands || crate::myvoice::mine(samples.as_deref().unwrap_or_default());
        let text = if windows {
            Ok(win.as_ref().map(|(w, _)| w.end()).unwrap_or_default())
        } else {
            let s = samples.unwrap_or_default();
            // Nothing above room noise: no point asking Whisper, which invents text from silence.
            if peak_rms(&s) < 0.008 {
                Ok(String::new())
            } else {
                // only the words: the quiet before and after them is where Whisper makes things up
                whisper(crate::dictpolish::trim_silence(&s, RATE))
            }
        };
        match text {
            Ok(t) if !mine && !t.trim().is_empty() => {
                crate::logs::write("foolmoon", "voice: not the voice that is answered");
                emit_problem(&app, eng, &problem("Sesini tanıyamadım. Bir daha söyle ya da tuşu basılı tut.", "That did not sound like you. Say it again, or hold the key.", ""));
                talk_end();
            }
            Ok(t) if !crate::dictpolish::polish(t.trim()).trim().is_empty() => {
                let t = crate::dictpolish::polish(t.trim()).trim().to_string();
                crate::dictpolish::remember(&t, agent, eng);
                emit_state(&app, "done", agent, eng, &t);
                if agent {
                    // after a lone wake word (hands-free, not a conversation) it is a one-off
                    crate::yesno::hand_over(&app, json!({"agent": crate::live::agent(), "text": t, "voice": true, "wake": hands && !follow}), !follow);
                } else if !crate::launcher_dictated(&app, &t) {
                    typed(&app, t, eng, front);
                }
            }
            Ok(_) if follow => {
                emit_state(&app, "idle", false, eng, "");
                talk_end();
            }
            Ok(_) => {
                let p = problem("Ses duyulmadı. Tuşu basılı tutarken konuş.", "Nothing was heard. Speak while you hold the key.", "");
                emit_problem(&app, eng, &p);
            }
            Err(e) => emit_problem(&app, eng, &Problem { text: e, action: "settings:voice" }),
        }
        crate::wake::resume();
    }
}

/// How loud it is here without anybody speaking: speech has gaps, a fan or a sensitive microphone has none. With one fixed threshold
/// such a room was "speech" all the time, and what was said without a key was only taken after 15 seconds.
#[derive(Default)]
pub(crate) struct Room(std::collections::VecDeque<f32>);
impl Room {
    /// The level of the last 50 ms (0..1): is somebody speaking?
    pub(crate) fn speech(&mut self, lv: f32) -> bool {
        self.0.push_back(lv);
        if self.0.len() > 60 {
            self.0.pop_front();
        }
        // the first moment tells nothing yet
        let quiet = if self.0.len() < 10 { 0.0 } else { self.0.iter().copied().fold(f32::MAX, f32::min) };
        lv > (quiet * 1.8).clamp(0.09, 0.8)
    }
}

/// Dictated words on their way into the app in front, written the way that was asked for (style.rs).
fn typed(app: &AppHandle, said: String, eng: &str, front: windows::Win32::Foundation::HWND) {
    crate::trophies::did("say", 1);
    // the words go where they were meant for, not where the user went meanwhile
    let there = || {
        if crate::fg::front_now() == front || front.is_invalid() {
            return true;
        }
        crate::fg::activate(front);
        std::thread::sleep(Duration::from_millis(180));
        crate::fg::front_now() == front
    };
    let lost = |text: &str| {
        let kept = crate::snippets::set_clipboard(text);
        let (tr, en) = if kept { ("Yazacağın pencere artık yok; söylediğin panoda.", "The window you were writing in is gone; what you said is on the clipboard.") } else { ("Yazacağın pencere artık yok.", "The window you were writing in is gone.") };
        emit_problem(app, eng, &Problem { text: crate::tools::t(tr, en), action: "" });
    };
    if !crate::style::wanted(&said) {
        return if there() { crate::snippets::type_plain(&said) } else { lost(&said) };
    }
    emit_state(app, "transcribing", false, eng, &said);
    let (text, failed) = crate::style::dictated(said);
    if !there() {
        return lost(&text);
    }
    if failed.is_some() {
        crate::snippets::type_plain(&text);
    } else {
        crate::dictpolish::remember(&text, false, "moon");
        // (pasted whole: typed line by line, Enter would send it in a chat)
        if !crate::snippets::paste(&text) {
            crate::snippets::type_plain(&text);
        }
    }
    match failed {
        Some(e) => emit_problem(app, eng, &Problem { text: crate::tools::t(&format!("Olduğu gibi yazıldı, düzenlenemedi: {e}"), &format!("Typed as you said it, it could not be reworked: {e}")), action: "settings:moon" }),
        None => emit_state(app, "done", false, eng, &text),
    }
}

fn drain_until_stop(rx: &Receiver<Ev>) {
    while let Ok(ev) = rx.recv() {
        if matches!(ev, Ev::Stop { .. } | Ev::Cancel) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_noisy_room_is_not_speech() {
        let mut r = Room::default();
        // a fan and a sensitive microphone, for four seconds
        assert_eq!((0..80).filter(|i| r.speech(0.2 + 0.02 * (i % 3) as f32)).count(), 9);
        // somebody speaks over it, with the gaps speech has
        assert!((0..60).filter(|i| r.speech(if i % 6 == 0 { 0.22 } else { 0.7 })).count() > 45);
        assert!(!r.speech(0.21));
        // a quiet room: as before
        let mut q = Room::default();
        assert!(!(0..40).any(|_| q.speech(0.03)));
        assert!(q.speech(0.12));
    }
    #[test]
    fn wav_header() {
        let w = wav(&[0.0, 0.5, -0.5]);
        assert_eq!(&w[..4], b"RIFF");
        assert_eq!(w.len(), 44 + 6);
    }
    #[test]
    fn resamples_48k() {
        let src = vec![0.0f32; 48_000];
        assert_eq!(resample(&src, 48_000).len(), 16_000);
    }
    #[test]
    fn whisper_text_without_markers_or_made_up_lines() {
        assert_eq!(clean_whisper("[BLANK_AUDIO]\n"), "");
        assert_eq!(clean_whisper(" Altyazı M.K.\n"), "");
        assert_eq!(clean_whisper(" Merhaba dünya.\n (müzik)\n Nasılsın?\n"), "Merhaba dünya. Nasılsın?");
        assert_eq!(clean_whisper(" \"Bu bir deneme.\"\n"), "Bu bir deneme.");
        assert_eq!(clean_whisper(" Ona \"tamam\" dedim, \"yarın\" dedi.\n"), "Ona \"tamam\" dedim, \"yarın\" dedi.");
    }

    #[test]
    fn a_loop_whisper_falls_into_is_said_once() {
        assert_eq!(clean_whisper(" Toplantıyı yarına al. Toplantıyı yarına al. Toplantıyı yarına al. Toplantıyı yarına al.\n"), "Toplantıyı yarına al.");
        assert_eq!(unloop("bunu yap bunu yap bunu yap ve gönder"), "bunu yap ve gönder");
        assert_eq!(unloop("ve ve ve ve ve ve sonra"), "ve sonra");
        assert_eq!(unloop("Tamam, tamam. Tamam! tamam"), "Tamam,");
        // what people really say stays
        assert_eq!(unloop("yavaş yavaş gel"), "yavaş yavaş gel");
        assert_eq!(unloop("no no no, not that"), "no no no, not that");
        assert_eq!(unloop("bunu yap bunu yap"), "bunu yap bunu yap");
        assert_eq!(unloop("numaram 0532 222 22 22 22 22"), "numaram 0532 222 22 22 22 22");
        assert_eq!(unloop("bir bir bir bir iki"), "bir bir bir bir iki");
        assert_eq!(unloop(""), "");
    }

    #[test]
    fn whisper_hearing_a_third_language_is_read_again() {
        assert!(ours("Bu feature'ı yarın test edelim, deadline cuma."));
        assert!(ours("Café'de buluşalım, naïve bir fikir"));
        assert!(ours("Şöyle: ÇĞİÖŞÜ çğıöşü âîû"));
        assert!(!ours("Mən sabah gələcəyəm"));
        assert!(!ours("Men ertir gaýdyp geljek, düşüňýärsiňmi"));
        assert!(!ours("Привет как дела"));
        assert!(!ours("こんにちは"));
        assert!(!ours("Oʻzbekiston"));
    }
    #[test]
    fn windows_language_match() {
        let langs = vec!["en-US".to_string(), "de-DE".to_string()];
        assert_eq!(win_lang_for(&langs, "en").as_deref(), Some("en-US"));
        assert_eq!(win_lang_for(&langs, "tr"), None);
    }
    #[test]
    fn silence_is_quiet() {
        assert!(peak_rms(&vec![0.001f32; 16_000]) < 0.008);
        let speech: Vec<f32> = (0..16_000).map(|i| (i as f32 * 0.05).sin() * 0.2).collect();
        assert!(peak_rms(&speech) > 0.05);
    }
}

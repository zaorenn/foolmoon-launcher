//! Spoken replies through the Windows speech engine (offline, no download).
//!
//! Synthesis runs with word-boundary metadata switched on, so every spoken word comes with its
//! start time and its position in the text. The notch uses that to light words up in sync,
//! like lyrics.

use crate::Lock;
use serde::Serialize;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use windows::core::{Interface, HSTRING};
use windows::Foundation::TypedEventHandler;
use windows::Media::Core::{MediaSource, SpeechCue};
use windows::Media::Playback::MediaPlayer;
use windows::Media::SpeechSynthesis::SpeechSynthesizer;
use windows::Win32::System::WinRT::{RoInitialize, RO_INIT_MULTITHREADED};

static SEQ: AtomicU64 = AtomicU64::new(1);
static PLAYER: Mutex<Option<MediaPlayer>> = Mutex::new(None);
/// The id of the sentence being played, 0 when nothing plays.
static PLAYING: AtomicU64 = AtomicU64::new(0);
/// Somebody may be speaking up: the voice goes on quietly until that is known (barge.rs).
static SOFT: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn soften(on: bool) {
    if SOFT.swap(on, Ordering::Relaxed) != on {
        if let Some(p) = PLAYER.guard().as_ref() {
            let _ = p.SetVolume(if on { 0.2 } else { 1. });
        }
    }
}

/// A reply is being read aloud right now (the wake word ignores the speakers meanwhile).
pub fn busy() -> bool {
    PLAYING.load(Ordering::Relaxed) != 0
}

#[derive(Serialize, Clone)]
pub struct Word {
    pub start_ms: i64,
    /// UTF-16 offsets into the spoken text (the same units JavaScript strings use).
    pub from: i32,
    pub to: i32,
}

#[derive(Serialize, Clone)]
pub struct TtsStart {
    pub id: u64,
    pub text: String,
    pub words: Vec<Word>,
}

#[derive(Serialize, Clone)]
pub struct Voice {
    pub name: String,
    pub lang: String,
}

fn init() {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
    }
}

pub fn voices() -> Vec<Voice> {
    init();
    let Ok(all) = SpeechSynthesizer::AllVoices() else { return vec![] };
    all.into_iter()
        .filter_map(|v| Some(Voice { name: v.DisplayName().ok()?.to_string(), lang: v.Language().ok()?.to_string() }))
        .collect()
}

pub fn stop() {
    PLAYING.store(0, Ordering::Relaxed);
    if let Some(p) = PLAYER.guard().take() {
        let _ = p.Pause();
    }
}

/// Pictographs and their joiners, which voices read out by name ("smiling face") or as noise.
fn is_emoji(c: char) -> bool {
    matches!(c as u32,
        0x1F000..=0x1FAFF   // emoticons, pictographs, flags, symbols
        | 0x2600..=0x27BF   // miscellaneous symbols, dingbats
        | 0x2B00..=0x2BFF   // stars, arrows
        | 0x2300..=0x23FF   // watches, hourglasses
        | 0xFE00..=0xFE0F   // variation selectors
        | 0x200D | 0x20E3   // joiner, keycap
        | 0xE0020..=0xE007F // tag characters
        | 0x3030 | 0x303D | 0x3297 | 0x3299 | 0x00A9 | 0x00AE | 0x2122)
}

/// The text as it should be read aloud: no emoji, no doubled spaces they leave behind.
pub fn speakable(text: &str) -> String {
    let kept: String = text.chars().filter(|&c| !is_emoji(c)).collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The two-letter language of a sentence. Turkish-only letters settle it; otherwise a few very
/// common words do; otherwise `hint` ("tr-TR", "en", "") decides.
pub fn lang_of(text: &str, hint: &str) -> String {
    let hint = hint.get(..2).unwrap_or(hint).to_lowercase();
    let words: Vec<String> = text.split(|c: char| !c.is_alphabetic() && c != '\'').filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
    let count = |list: &[&str]| words.iter().filter(|w| list.contains(&w.as_str())).count();
    let en = count(&["the", "and", "is", "are", "you", "your", "to", "of", "it", "i", "i'm", "it's", "this", "that", "what", "with", "for", "can", "have", "here", "there", "now", "done", "sure", "okay", "will", "was", "be", "on", "in", "a", "an", "my", "me", "we", "do", "not", "playing", "open"]);
    let tr = count(&["bir", "ve", "bu", "ne", "da", "de", "mi", "mu", "ben", "sen", "var", "yok", "evet", "hayir", "tamam", "ama", "icin", "gibi", "daha", "cok", "simdi", "acik", "oldu", "olur", "senin", "benim"]);
    if text.chars().any(|c| "ğĞıİşŞ".contains(c)) {
        // a Turkish name in an English sentence ("Now playing Şımarık") does not make it Turkish. Words that are Turkish as well do not count.
        let clear = count(&["the", "and", "is", "are", "you", "your", "to", "of", "it's", "i'm", "this", "that", "what", "with", "for", "have", "here", "there", "now", "will", "was", "by", "playing", "opened", "found"]);
        return if clear > tr && clear * 5 >= words.len() { "en" } else { "tr" }.into();
    }
    if en > tr && en > 0 {
        "en".into()
    } else if tr > en || (text.chars().any(|c| "çÇöÖüÜ".contains(c)) && (hint.is_empty() || hint == "tr")) {
        "tr".into()
    } else {
        hint
    }
}

/// What was translated last and into what: its sentences are read by a voice of that language, which cannot be told from the words alone.
static SAID_IN: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

pub fn is_in(text: &str, lang: &str) {
    *SAID_IN.guard() = Some((speakable(text), lang.to_string()));
}
fn known_lang(text: &str) -> Option<String> {
    SAID_IN.guard().as_ref().filter(|(s, _)| !text.is_empty() && s.contains(text)).map(|(_, l)| l.clone())
}

/// The language of the sentence before, and when it was asked for.
static LAST_IN: std::sync::Mutex<Option<(String, std::time::Instant)>> = std::sync::Mutex::new(None);

/// A sentence that does not tell its language ("Spotify, YouTube.") is in that of the one before it: another language is another
/// voice, in the middle of an answer.
fn in_answer(text: &str, before: Option<&str>, hint: &str) -> String {
    match (lang_of(text, ""), before) {
        (l, _) if !l.is_empty() => l,
        (_, Some(b)) => b.to_string(),
        _ => lang_of(text, hint),
    }
}

/// What a sentence will be spoken with: the cleaned text, its language, engine, voice and speed.
pub struct Plan {
    pub text: String,
    pub lang: String,
    pub engine: String,
    pub voice: String,
    pub speed: f64,
}

/// Works out how to speak `text`. The reply language from Settings, when set, is the language
/// hint; the voice is then matched to the sentence (a Turkish sentence is not read by an English
/// voice). `strict` keeps the engine asked for, for the tests in Settings.
pub fn plan(app: &AppHandle, text: &str, lang: &str, engine: Option<&str>, voice: Option<&str>, strict: bool) -> Plan {
    let text = speakable(text);
    let s = crate::settings::stored();
    let (set_engine, set_voice, speed) = s.speech();
    let lang = known_lang(&text).unwrap_or_else(|| {
        let hint = if s.reply_lang.is_empty() { lang } else { &s.reply_lang };
        let before = LAST_IN.guard().as_ref().filter(|(_, at)| at.elapsed() < std::time::Duration::from_secs(12)).map(|(l, _)| l.clone());
        in_answer(&text, before.as_deref(), hint)
    });
    *LAST_IN.guard() = Some((lang.clone(), std::time::Instant::now()));
    let chosen = engine.unwrap_or(&set_engine).to_string();
    let voice = voice.map(str::to_string).unwrap_or(set_voice);
    let (engine, voice) = if !strict {
        crate::voice::fit(app, &chosen, &voice, &lang)
    } else if voice.is_empty() {
        let v = crate::voice::fit_quiet(&chosen, "", &lang);
        (chosen, v)
    } else {
        (chosen, voice)
    };
    Plan { text, lang, engine, voice, speed }
}

/// Speaks `text` with the engine chosen in Settings (or `engine`/`voice` when given, for the
/// previews there). Never with another one: a reply in a stranger's voice is worse than one that is only written. An engine that
/// fails is asked once more, then the failure is the answer, in words.
pub fn say(app: &AppHandle, text: &str, lang: &str, engine: Option<&str>, voice: Option<&str>, strict: bool) -> Result<u64, String> {
    let Plan { text, lang, engine, voice, speed } = plan(app, text, lang, engine, voice, strict);
    if text.is_empty() {
        return Err("nothing to say".into());
    }
    // heard while it is still being made; one that was made before, or does not begin to speak, goes the way below
    if engine == "pocket" && !crate::voice::coming(&engine, &text, &voice, &lang, speed) {
        match play_live(app, &text, &voice, crate::voice::pocket_lang(&lang)) {
            Ok(id) => return Ok(id),
            Err(e) => crate::logs::write("foolmoon", &format!("the voice did not begin to speak: {e}")),
        }
    }
    if engine != "windows" {
        match crate::voice::synth(&engine, &text, &voice, &lang, speed) {
            Ok((wav, ms)) => return play_file(app, &text, &wav, ms).map_err(|e| e.to_string()),
            Err(e) if strict => return Err(e),
            Err(first) => {
                // (an engine that went away meanwhile is started again by this)
                let again = if crate::voice::installed(&engine) { crate::voice::synth(&engine, &text, &voice, &lang, speed) } else { Err(first) };
                return match again {
                    Ok((wav, ms)) => play_file(app, &text, &wav, ms).map_err(|e| e.to_string()),
                    Err(e) => {
                        crate::logs::write("foolmoon", &format!("the voice {engine} did not speak: {e}"));
                        // (a language model still on its way says so itself)
                        if engine == "pocket" && crate::voice::installed("pocket") && !crate::pocket::ready(&lang) {
                            return Err(e);
                        }
                        Err(crate::tools::t("Seçtiğin ses şu an çalışmadı, yanıtı yazıyla gösteriyorum. Ayarlar ▸ Ses'ten deneyebilirsin.", "The voice you chose did not work just now, so the answer is only written. Try it in Settings ▸ Voice."))
                    }
                };
            }
        }
    }
    let win_voice = if engine == "windows" && !voice.is_empty() { Some(voice.as_str()) } else { None };
    speak(app, &text, &lang, win_voice, speed, 1.0).map_err(|e| e.to_string())
}

/// Starts making the next sentence while the current one plays.
pub fn prepare(app: &AppHandle, text: &str, lang: &str) {
    let p = plan(app, text, lang, None, None, false);
    if !p.text.is_empty() {
        crate::voice::prepare(&p.engine, &p.text, &p.voice, &p.lang, p.speed);
    }
}

/// Result of a speech self-test: whether the engine made audio, and how fast.
#[derive(Serialize)]
pub struct Check {
    pub engine: String,
    pub ok: bool,
    pub ms: u64,
    pub took_ms: u64,
    pub error: String,
}

/// Makes a short sentence with `engine` without playing it, to show in Settings whether the
/// engine really works on this PC.
pub fn check(engine: &str, lang: &str) -> Check {
    let t0 = std::time::Instant::now();
    let lang = lang.get(..2).unwrap_or("en").to_lowercase();
    if !crate::voice::installed(engine) {
        let error = if crate::tools::tr() { "Kurulu değil" } else { "Not installed" };
        return Check { engine: engine.into(), ok: false, ms: 0, took_ms: 0, error: error.into() };
    }
    let text = if lang == "tr" { "Merhaba, ses testi." } else { "Hello, this is a voice test." };
    let (_, voice, speed) = crate::settings::stored().speech();
    let r = if engine == "windows" {
        (|| -> windows::core::Result<u64> {
            init();
            let synth = SpeechSynthesizer::new()?;
            let stream = synth.SynthesizeTextToStreamAsync(&HSTRING::from(text))?.get()?;
            stream.Size()
        })()
        .map_err(|e| e.to_string())
        .and_then(|n| if n > 1000 { Ok(n / 32) } else { Err("no audio".into()) })
    } else {
        let voice = crate::voice::fit_quiet(engine, &voice, &lang);
        crate::voice::synth(engine, text, &voice, &lang, speed).map(|(p, ms)| {
            let _ = std::fs::remove_file(p);
            ms
        })
    };
    let took_ms = t0.elapsed().as_millis() as u64;
    match r {
        Ok(ms) => Check { engine: engine.into(), ok: true, ms, took_ms, error: String::new() },
        Err(e) => Check { engine: engine.into(), ok: false, ms: 0, took_ms, error: e },
    }
}

/// Spreads the words over the clip by length: neural engines give no word timings, and this
/// keeps the captions close enough to the voice.
fn estimate_words(text: &str, ms: u64) -> Vec<Word> {
    let mut spans = Vec::new();
    let mut pos = 0i32;
    let mut start: Option<i32> = None;
    for ch in text.chars() {
        let w = ch.len_utf16() as i32;
        if ch.is_whitespace() {
            if let Some(s) = start.take() {
                spans.push((s, pos));
            }
        } else if start.is_none() {
            start = Some(pos);
        }
        pos += w;
    }
    if let Some(s) = start {
        spans.push((s, pos));
    }
    // Weight: letters plus a little per word, and a pause after punctuation.
    let weights: Vec<f64> = spans
        .iter()
        .map(|&(a, b)| {
            let word: String = text.encode_utf16().skip(a as usize).take((b - a) as usize).map(|u| char::from_u32(u as u32).unwrap_or('a')).collect();
            let pause = if word.ends_with(['.', '!', '?', '…']) { 4.0 } else if word.ends_with([',', ';', ':']) { 2.0 } else { 0.0 };
            (b - a) as f64 + 2.0 + pause
        })
        .collect();
    let total: f64 = weights.iter().sum::<f64>().max(1.0);
    let speak_ms = ms as f64 * 0.94;
    let mut t = ms as f64 * 0.03;
    spans
        .into_iter()
        .zip(weights)
        .map(|((from, to), w)| {
            let word = Word { start_ms: t as i64, from, to };
            t += speak_ms * w / total;
            word
        })
        .collect()
}

/// A player for Moon's voice that stays out of Windows' media controls: otherwise every spoken
/// sentence shows up there as a song, and FoolMoon's one-player-at-a-time rule pauses the music
/// for it, or pauses the voice when the music goes on, leaving the notch "speaking" in silence.
fn quiet_player() -> windows::core::Result<MediaPlayer> {
    let player = MediaPlayer::new()?;
    player.CommandManager()?.SetIsEnabled(false)?;
    Ok(player)
}

/// Starts `player` as sentence `id`. Whatever happens to it, "speaking" ends: on a failed
/// start at once, and if no end ever comes, a while after the sentence should have finished.
fn begin(player: MediaPlayer, id: u64, ms: u64) -> windows::core::Result<u64> {
    PLAYING.store(id, Ordering::Relaxed);
    if SOFT.load(Ordering::Relaxed) {
        let _ = player.SetVolume(0.2);
    }
    if let Err(e) = player.Play() {
        let _ = PLAYING.compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
        return Err(e);
    }
    *PLAYER.guard() = Some(player);
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(ms.min(10 * 60_000) + 8000));
        let _ = PLAYING.compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
    });
    Ok(id)
}

fn play_file(app: &AppHandle, text: &str, wav: &std::path::Path, ms: u64) -> windows::core::Result<u64> {
    init();
    stop();
    let file = windows::Storage::StorageFile::GetFileFromPathAsync(&HSTRING::from(wav.as_os_str()))?.get()?;
    let source = MediaSource::CreateFromStorageFile(&file)?;
    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let player = quiet_player()?;
    player.SetSource(&source)?;
    let done = app.clone();
    let file = wav.to_path_buf();
    player.MediaEnded(&TypedEventHandler::new(move |_, _| {
        let _ = PLAYING.compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
        let _ = done.emit("tts-end", id);
        let _ = std::fs::remove_file(&file);
        Ok(())
    }))?;
    let fail = app.clone();
    player.MediaFailed(&TypedEventHandler::new(move |_, _| {
        let _ = PLAYING.compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
        let _ = fail.emit("tts-end", id);
        Ok(())
    }))?;
    let _ = app.emit("tts-start", TtsStart { id, text: text.to_string(), words: estimate_words(text, ms) });
    crate::barge::saying(text);
    begin(player, id, ms)
}

/// Sound on its way: what came so far, and whether that is all of it.
#[derive(Default)]
struct Coming {
    pcm: Vec<u8>,
    over: bool,
    err: Option<String>,
}

/// Plays a sentence while it is made: it is heard after a tenth of a second instead of when all of it is there.
fn play_live(app: &AppHandle, text: &str, voice: &str, lang: &str) -> Result<u64, String> {
    use std::sync::{Arc, Condvar};
    use std::time::Duration;
    init();
    let got: Arc<(Mutex<Coming>, Condvar)> = Arc::default();
    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let gone = Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let (got, gone, app) = (got.clone(), gone.clone(), app.clone());
        let (text, voice, lang) = (text.to_string(), voice.to_string(), lang.to_string());
        std::thread::spawn(move || {
            let r = crate::pocket::stream(&text, &voice, &lang, &mut |b| {
                got.0.guard().pcm.extend_from_slice(b);
                got.1.notify_all();
                !gone.load(Ordering::Relaxed)
            });
            let ms = {
                let mut g = got.0.guard();
                (g.over, g.err) = (true, r.err());
                g.pcm.len() as u64 / 48
            };
            got.1.notify_all();
            // now its length is known: the words follow it from here
            if PLAYING.load(Ordering::Relaxed) == id {
                let _ = app.emit("tts-start", TtsStart { id, words: estimate_words(&text, ms), text });
            }
        });
    }
    // it speaks, or it does not: half a second is enough to begin with, also while a game keeps the processor busy
    {
        let g = got.0.guard();
        let (g, _) = got.1.wait_timeout_while(g, Duration::from_secs(60), |g| !g.over && g.pcm.len() < 24_000).unwrap_or_else(|e| e.into_inner());
        if g.pcm.is_empty() {
            gone.store(true, Ordering::Relaxed);
            return Err(g.err.clone().unwrap_or_else(|| "no sound came".into()));
        }
    }
    stop();
    let started = (|| -> windows::core::Result<u64> {
        let source = live_source(got.clone())?;
        let player = quiet_player()?;
        player.SetSource(&MediaSource::CreateFromMediaStreamSource(&source)?)?;
        let ends = |app: AppHandle, gone: Arc<std::sync::atomic::AtomicBool>| {
            move || {
                gone.store(true, Ordering::Relaxed);
                let _ = PLAYING.compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
                let _ = app.emit("tts-end", id);
            }
        };
        let (done, fail) = (ends(app.clone(), gone.clone()), ends(app.clone(), gone.clone()));
        player.MediaEnded(&TypedEventHandler::new(move |_, _| {
            done();
            Ok(())
        }))?;
        player.MediaFailed(&TypedEventHandler::new(move |_, _| {
            fail();
            Ok(())
        }))?;
        // (about how long it will be, until all of it is there)
        let ms = text.chars().count() as u64 * 75 + 300;
        let _ = app.emit("tts-start", TtsStart { id, text: text.to_string(), words: estimate_words(text, ms) });
        crate::barge::saying(text);
        begin(player, id, ms * 2)
    })();
    started.map_err(|e| {
        gone.store(true, Ordering::Relaxed);
        e.to_string()
    })
}

/// What the player asks for its next piece of sound; it waits for one that is not made yet.
fn live_source(got: std::sync::Arc<(Mutex<Coming>, std::sync::Condvar)>) -> windows::core::Result<windows::Media::Core::MediaStreamSource> {
    use windows::Media::Core::{AudioStreamDescriptor, MediaStreamSample, MediaStreamSource, MediaStreamSourceSampleRequestedEventArgs};
    use windows::Media::MediaProperties::AudioEncodingProperties;
    use windows::Storage::Streams::DataWriter;
    /// 100 ms of it.
    const PIECE: usize = 4800;
    let kind = AudioEncodingProperties::CreatePcm(crate::pocket::RATE, 1, 16)?;
    let source = MediaStreamSource::CreateFromDescriptor(&AudioStreamDescriptor::Create(&kind)?)?;
    source.SetBufferTime(windows::Foundation::TimeSpan { Duration: 0 })?;
    let at = std::sync::atomic::AtomicUsize::new(0);
    source.SampleRequested(&TypedEventHandler::<MediaStreamSource, MediaStreamSourceSampleRequestedEventArgs>::new(move |_, args| {
        let Some(args) = args.as_ref() else { return Ok(()) };
        let from = at.load(Ordering::Relaxed);
        let g = got.0.guard();
        let (g, _) = got.1.wait_timeout_while(g, std::time::Duration::from_secs(20), |g| !g.over && g.pcm.len() < from + PIECE).unwrap_or_else(|e| e.into_inner());
        let to = (from + PIECE).min(g.pcm.len()) & !1;
        // no sample: that was the last one
        if to > from {
            let w = DataWriter::new()?;
            w.WriteBytes(&g.pcm[from..to])?;
            let s = MediaStreamSample::CreateFromBuffer(&w.DetachBuffer()?, windows::Foundation::TimeSpan { Duration: from as i64 * 10_000 / 48 })?;
            s.SetDuration(windows::Foundation::TimeSpan { Duration: (to - from) as i64 * 10_000 / 48 })?;
            args.Request()?.SetSample(&s)?;
            at.store(to, Ordering::Relaxed);
        }
        Ok(())
    }))?;
    Ok(source)
}

/// Speaks `text` in a Windows voice for `lang` ("tr", "en"). `voice` picks a voice by name when given.
pub fn speak(app: &AppHandle, text: &str, lang: &str, voice: Option<&str>, rate: f64, pitch: f64) -> windows::core::Result<u64> {
    init();
    stop();
    let synth = SpeechSynthesizer::new()?;
    let lang = lang.to_lowercase();
    let lang = lang.get(..2).unwrap_or(&lang);
    let all: Vec<_> = SpeechSynthesizer::AllVoices()?.into_iter().collect();
    let of_lang = |v: &windows::Media::SpeechSynthesis::VoiceInformation| v.Language().map(|l| l.to_string().to_lowercase().starts_with(lang)).unwrap_or(false);
    // The chosen voice when it speaks this language, else one that does.
    let pick = all.iter().find(|v| voice.is_some_and(|n| v.DisplayName().map(|d| d == n).unwrap_or(false)) && (lang.is_empty() || of_lang(v))).or_else(|| all.iter().find(|v| of_lang(v)));
    if let Some(v) = pick {
        synth.SetVoice(v)?;
    }
    let opts = synth.Options()?;
    opts.SetIncludeWordBoundaryMetadata(true)?;
    opts.SetSpeakingRate(rate.clamp(0.5, 3.0))?;
    opts.SetAudioPitch(pitch.clamp(0.0, 2.0))?;

    let stream = synth.SynthesizeTextToStreamAsync(&HSTRING::from(text))?.get()?;
    let mut words = Vec::new();
    for track in stream.TimedMetadataTracks()? {
        let id = track.Id().map(|s| s.to_string()).unwrap_or_default();
        if !id.is_empty() && id != "SpeechWord" {
            continue;
        }
        for cue in track.Cues()? {
            let Ok(sc) = cue.cast::<SpeechCue>() else { continue };
            let start_ms = sc.StartTime()?.Duration / 10_000;
            let from = sc.StartPositionInInput().and_then(|r| r.Value()).unwrap_or(0);
            let to = sc.EndPositionInInput().and_then(|r| r.Value()).unwrap_or(from);
            words.push(Word { start_ms, from, to: to + 1 });
        }
    }

    let id = SEQ.fetch_add(1, Ordering::Relaxed);
    let source = MediaSource::CreateFromStream(&stream, &stream.ContentType()?)?;
    let player = quiet_player()?;
    player.SetSource(&source)?;
    let done = app.clone();
    player.MediaEnded(&TypedEventHandler::new(move |_, _| {
        let _ = PLAYING.compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
        let _ = done.emit("tts-end", id);
        Ok(())
    }))?;
    // without this, a voice that failed to play left "speaking" on until the next sentence
    let fail = app.clone();
    player.MediaFailed(&TypedEventHandler::new(move |_, _| {
        let _ = PLAYING.compare_exchange(id, 0, Ordering::Relaxed, Ordering::Relaxed);
        let _ = fail.emit("tts-end", id);
        Ok(())
    }))?;
    let ms = words.last().map_or(0, |w| w.start_ms.max(0) as u64) + 2000;
    let _ = app.emit("tts-start", TtsStart { id, text: text.to_string(), words });
    crate::barge::saying(text);
    begin(player, id, ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn emoji_are_not_read() {
        assert_eq!(speakable("Tamam, açtım 🎵👍🏽 hadi bakalım! ✨"), "Tamam, açtım hadi bakalım!");
        assert_eq!(speakable("👨‍👩‍👧 1️⃣ ok"), "1 ok");
        assert_eq!(speakable("🙂"), "");
    }

    /// The voice on this PC, played without being heard while it is made: cargo test --lib live_voice_for_real -- --ignored --nocapture
    #[test]
    #[ignore]
    fn live_voice_for_real() {
        use std::sync::{mpsc::channel, Arc, Condvar};
        init();
        let voice = std::env::var("FM_VOICE").unwrap_or_default();
        crate::pocket::warm(&voice, "tr").unwrap();
        for text in ["İndirme bitti, dosya klasörde seni bekliyor.", "Tamam.", "Yarın öğleden sonra saat üçte toplantın var, on dakika önce haber veririm."] {
            let got: Arc<(Mutex<Coming>, Condvar)> = Arc::default();
            let (t0, g2, v) = (std::time::Instant::now(), got.clone(), voice.clone());
            let made = std::thread::spawn(move || {
                crate::pocket::stream(text, &v, "tr", &mut |b| {
                    g2.0.guard().pcm.extend_from_slice(b);
                    g2.1.notify_all();
                    true
                })
                .unwrap();
                g2.0.guard().over = true;
                g2.1.notify_all();
                t0.elapsed()
            });
            let player = quiet_player().unwrap();
            player.SetVolume(0.0).unwrap();
            let (say, hear) = channel();
            let s2 = say.clone();
            player.MediaEnded(&TypedEventHandler::new(move |_, _| { let _ = say.send(("ended", t0.elapsed())); Ok(()) })).unwrap();
            player.PlaybackSession().unwrap().PositionChanged(&TypedEventHandler::<windows::Media::Playback::MediaPlaybackSession, windows::core::IInspectable>::new(move |s, _| {
                if s.as_ref().and_then(|s| s.Position().ok()).is_some_and(|p| p.Duration > 0) { let _ = s2.send(("plays", t0.elapsed())); }
                Ok(())
            })).unwrap();
            player.SetSource(&MediaSource::CreateFromMediaStreamSource(&live_source(got.clone()).unwrap()).unwrap()).unwrap();
            player.Play().unwrap();
            let mut plays = None;
            let ended = loop {
                match hear.recv_timeout(std::time::Duration::from_secs(20)).expect("it ends by itself") {
                    ("ended", t) => break t,
                    (_, t) => { plays.get_or_insert(t); }
                }
            };
            println!("{text}: plays after {plays:?}, made after {:?}, ended after {ended:?}, {} ms of sound", made.join().unwrap(), got.0.guard().pcm.len() / 48);
        }
        crate::pocket::stop();
    }

    #[test]
    fn an_answer_does_not_change_its_voice_half_way() {
        assert_eq!(in_answer("Spotify, YouTube.", Some("tr"), "en"), "tr");
        assert_eq!(in_answer("Spotify, YouTube.", None, "en"), "en");
        assert_eq!(in_answer("The song is playing now.", Some("tr"), "tr"), "en");
        assert_eq!(in_answer("Şarkı çalıyor.", Some("en"), "en"), "tr");
    }

    #[test]
    fn tells_turkish_from_english() {
        assert_eq!(lang_of("Şarkıyı açtım.", "en-US"), "tr");
        assert_eq!(lang_of("Now playing Şımarık by Tarkan.", "en"), "en");
        assert_eq!(lang_of("Işıklar on dakika sonra kapanacak.", "en"), "tr");
        assert_eq!(lang_of("The Notion page Şirket planı is open.", "tr"), "en");
        assert_eq!(lang_of("Done, Spotify is playing now.", "tr-TR"), "en");
        assert_eq!(lang_of("Tamam, bu da oldu.", "en"), "tr");
        assert_eq!(lang_of("Spotify.", "tr-TR"), "tr");
        assert_eq!(lang_of("Spotify.", ""), "");
    }
}

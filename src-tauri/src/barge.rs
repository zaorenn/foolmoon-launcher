//! Cutting in on a spoken reply. While MoonAgent reads out the answer to something said to it,
//! the microphone stays open; when the user starts talking, the voice stops at once and what they
//! say becomes the next request ("dur" or "stop" on its own just stops it).
//!
//! The microphone hears the speakers too, so loudness alone would cut in on the reply itself.
//! Each stretch of speech goes to the warm Whisper server and is compared with what was just read
//! out: the reply's own words coming back are left alone, anything else is the user. With
//! headphones nothing comes back at all. While music plays, only a "stop" or the wake name cuts
//! in, since sung words are not the reply's either. The same holds outside a conversation: people
//! talking in the room are not talking to Moon unless they say its name.

use crate::Lock;
use serde_json::json;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::Emitter;

const RATE: usize = 16_000;
/// 30 ms of audio at 16 kHz.
const FRAME: usize = RATE * 30 / 1000;

/// The notch is reading out a reply that may be cut in on.
static ARMED: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

/// It listens for the user speaking up now.
pub fn running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}
/// The reply is part of a conversation (the user asked to keep talking), so anything they say
/// cuts in. Otherwise only a "stop" or the wake name does.
static TALK: AtomicBool = AtomicBool::new(false);
/// What was read out lately, as folded words, to tell the speakers from the user.
static SAID: Mutex<VecDeque<(Instant, Vec<String>)>> = Mutex::new(VecDeque::new());

/// A sentence is being read out.
pub fn saying(text: &str) {
    let mut s = SAID.guard();
    s.retain(|(t, _)| t.elapsed() < Duration::from_secs(40));
    s.push_back((Instant::now(), words(text)));
    while s.len() > 8 {
        s.pop_front();
    }
}

/// Starts or stops listening for the user over the reply being read out. `talk`: a conversation
/// is going on.
pub fn watch(on: bool, talk: bool) {
    if on && (crate::settings::stored().barge_off || crate::components::whisper().is_none()) {
        return;
    }
    if on {
        TALK.store(talk, Ordering::SeqCst);
    }
    ARMED.store(on, Ordering::SeqCst);
    if !on {
        return;
    }
    let Some(taken) = crate::Taken::take(&RUNNING) else { return };
    let _ = std::thread::Builder::new().name("foolmoon-barge".into()).spawn(move || {
        listen();
        drop(taken);
        // armed again just as this one was finishing
        if ARMED.load(Ordering::SeqCst) {
            watch(true, TALK.load(Ordering::SeqCst));
        }
    });
}

fn words(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '\'')).map(crate::wake::fold).filter(|w| !w.is_empty()).collect()
}

fn said_lately() -> Vec<String> {
    SAID.guard().iter().filter(|(t, _)| t.elapsed() < Duration::from_secs(40)).flat_map(|(_, w)| w.iter().cloned()).collect()
}

/// This word is one of the reply's own, as Whisper would write it back from the speakers.
fn echoed(w: &str, said: &[String]) -> bool {
    said.iter().any(|s| s == w || crate::wake::like(w, s) >= 0.75 || (w.chars().count() >= 4 && s.chars().count() >= 4 && w.chars().take(4).eq(s.chars().take(4))))
}

#[derive(Debug, PartialEq)]
enum Heard {
    Nothing,
    /// the reply itself, back from the speakers
    Echo,
    User,
}

/// `strict`: music is playing or no conversation is going on, so only a clear "stop" or the name
/// counts (sung words are not the reply's either, and people in the room may be talking to each
/// other).
fn classify(text: &str, said: &[String], strict: bool, names: &[String]) -> Heard {
    let w = words(text);
    if w.is_empty() {
        return Heard::Nothing;
    }
    if w.iter().filter(|x| echoed(x, said)).count() * 2 >= w.len() {
        return Heard::Echo;
    }
    if strict && !w.iter().any(|x| STOP.contains(&x.as_str())) && crate::wake::find(text, names).is_none() {
        return Heard::Nothing;
    }
    Heard::User
}

/// Words that ask the voice to stop.
const STOP: &[&str] = &["dur", "sus", "yeter", "kes", "bekle", "tamam", "stop", "wait", "enough", "shh", "hush", "quiet", "pause", "ok", "okay"];
/// Words that may come with them ("sus artık", "bir dakika", "hold on").
const WITH_STOP: &[&str] = &["artik", "sesini", "bi", "bir", "dakika", "lutfen", "hey", "moon", "hold", "on", "please", "now", "it", "be"];

/// Only a "stop", nothing to do after it.
fn just_stop(text: &str) -> bool {
    let w = words(text);
    !w.is_empty() && w.len() <= 4 && w.iter().any(|x| STOP.contains(&x.as_str())) && w.iter().all(|x| STOP.contains(&x.as_str()) || WITH_STOP.contains(&x.as_str()))
}

/// The request without the reply's own words that were caught at its start.
fn without_echo(text: &str, said: &[String]) -> String {
    let mut ends: Vec<(String, usize)> = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
        if c.is_alphanumeric() || c == '\'' {
            start.get_or_insert(i);
        } else if let Some(s) = start.take() {
            let f = crate::wake::fold(&text[s..i]);
            if !f.is_empty() {
                ends.push((f, i));
            }
        }
    }
    match ends.iter().position(|(w, _)| !echoed(w, said)) {
        Some(first) if first > 0 => text[ends[first - 1].1..].trim_start_matches(|c: char| !c.is_alphanumeric()).trim().to_string(),
        _ => text.trim().to_string(),
    }
}

fn rms(f: &[f32]) -> f32 {
    (f.iter().map(|s| s * s).sum::<f32>() / f.len().max(1) as f32).sqrt()
}

fn app() -> Option<tauri::AppHandle> {
    crate::moon::app().cloned()
}

fn dict_state(app: &tauri::AppHandle, state: &str, text: &str) {
    let _ = app.emit("dict-state", json!({"state": state, "agent": true, "engine": "whisper", "text": text, "action": ""}));
}

/// Listens while armed. When the voice has been quiet for a while (the answer is still being
/// worked on, or the notch went away without saying so) the microphone is let go until the next
/// sentence starts.
fn listen() {
    let mut first = true;
    while ARMED.load(Ordering::SeqCst) {
        if first || crate::tts::busy() {
            first = false;
            let over = hear();
            crate::tts::soften(false);
            if over {
                return;
            }
            // the microphone would not open, or it went quiet: not straight back in a tight loop
            std::thread::sleep(Duration::from_millis(400));
        } else {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Tells from the loudness alone that somebody besides the speakers may have begun to speak, a tenth of a second after they did; what
/// they say is read after that. With headphones, or when nothing of the reply comes back, any voice is somebody; otherwise one
/// clearly louder than the reply was.
#[derive(Default)]
struct Ear {
    /// How loud the reply comes back, once its own words were heard.
    back: f32,
    /// Quiet frames while the reply was being read out.
    quiet: u32,
    loud: u32,
}
impl Ear {
    fn echo(&mut self, level: f32) {
        self.back = if self.back > 0. { self.back * 0.7 + level * 0.3 } else { level };
        self.quiet = 0;
    }
    fn up(&mut self, level: f32, thr: f32, busy: bool) -> bool {
        if !busy {
            self.loud = 0;
            return false;
        }
        let needs = if self.back > 0. { self.back * 2.2 } else { thr };
        if level <= thr {
            self.quiet = self.quiet.saturating_add(1);
        }
        self.loud = if level > needs.max(thr) { self.loud + 1 } else { 0 };
        // (a second of the reply went by unheard: it does not come back here)
        self.loud == 4 && (self.back > 0. || self.quiet > 33)
    }
}

/// A voice detector cuts out what is heard; each piece (at most 1.2 s, so someone talking on does
/// not wait for a pause) is transcribed and checked. True when the user took over.
fn hear() -> bool {
    let Ok(rec) = crate::dictation::listen_mic() else { return false };
    crate::whisper::warm();
    let lang = crate::dictation::lang_now();
    let names = crate::wake::names();
    let mut spoke = Instant::now();
    let mut pending: Vec<f32> = Vec::new();
    let mut pre: VecDeque<f32> = VecDeque::with_capacity(RATE / 3);
    let mut seg: Vec<f32> = Vec::new();
    // the piece being heard was already read once, before it was whole
    let mut peeked = false;
    // the piece before, while the voice ran on without a pause: the user may have begun in it
    let mut prev: Vec<f32> = Vec::new();
    let (mut speaking, mut above, mut below) = (false, 0u32, 0u32);
    let mut floor = 0.004f32;
    let mut looked = Instant::now().checked_sub(Duration::from_secs(2)).unwrap_or_else(Instant::now);
    let mut held = false;
    let mut ear = Ear::default();
    while ARMED.load(Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(30));
        let raw = rec.take();
        if crate::tts::busy() {
            spoke = Instant::now();
        } else if spoke.elapsed() > Duration::from_secs(15) {
            return false;
        }
        // a game or a film fills the screen: its sound and the voice chat are not for us
        if looked.elapsed() >= Duration::from_secs(1) {
            looked = Instant::now();
            held = crate::notch::fullscreen_in_front() && !crate::settings::stored().wake_in_games;
        }
        if held {
            crate::tts::soften(false);
            (speaking, above) = (false, 0);
            seg.clear();
            pending.clear();
            continue;
        }
        pending.extend(crate::dictation::to_16k(&raw, rec.rate));
        while pending.len() >= FRAME {
            let f: Vec<f32> = pending.drain(..FRAME).collect();
            let level = rms(&f);
            if ear.up(level, (floor * 3.2).max(0.012), crate::tts::busy()) {
                crate::tts::soften(true);
            }
            let thr = (floor * 3.2).max(0.012);
            if !speaking {
                floor = if level < floor * 2.0 { floor * 0.97 + level * 0.03 } else { floor * 0.999 + level * 0.001 };
                pre.extend(f.iter().copied());
                while pre.len() > RATE * 3 / 10 {
                    pre.pop_front();
                }
                above = if level > thr { above + 1 } else { 0 };
                if above >= 4 {
                    (speaking, below) = (true, 0);
                    crate::myvoice::soon();
                    seg = pre.drain(..).collect();
                    prev.clear();
                }
                continue;
            }
            seg.extend_from_slice(&f);
            below = if level < thr * 0.7 { below + 1 } else { 0 };
            let ended = below >= 12;
            // the first half second already tells, when there is enough in it; if not, it is read again with what follows
            let early = !ended && prev.is_empty() && !peeked && seg.len() >= RATE * 6 / 10;
            if !ended && !early && seg.len() < RATE * 6 / 5 {
                continue;
            }
            peeked = early;
            if ended {
                (speaking, above) = (false, 0);
            }
            let piece = if early { seg.clone() } else { std::mem::take(&mut seg) };
            if piece.len() < RATE * 3 / 10 {
                crate::tts::soften(false);
                continue;
            }
            let Some(Ok(text)) = crate::whisper::transcribe_with(&piece, lang, true, Duration::from_secs(2), "") else {
                crate::tts::soften(false);
                continue;
            };
            let text = crate::dictation::clean_whisper(&text);
            let strict = !TALK.load(Ordering::SeqCst) || crate::media::now().is_some_and(|m| m.playing);
            // ("stop" is for everybody: a short word says little about a voice, and nothing is lost by it)
            let heard = classify(&text, &said_lately(), strict, &names);
            if heard == Heard::User && (!early || words(&text).len() > 1 || just_stop(&text)) && (just_stop(&text) || crate::myvoice::mine(&piece)) {
                let mut start = std::mem::take(&mut prev);
                start.extend(piece);
                start.append(&mut pending);
                take_over(&rec, start, thr);
                return true;
            }
            if early {
                continue;
            }
            if heard == Heard::Echo {
                ear.echo(rms(&piece));
            }
            crate::tts::soften(false);
            prev = if ended { Vec::new() } else { piece };
        }
    }
    false
}

fn along(sound: Vec<f32>, said: Vec<String>, tx: std::sync::mpsc::Sender<bool>) {
    let voice = sound.clone();
    crate::wake::along(sound, String::new(), tx, move |t| {
        let t = without_echo(t, &said);
        // (somebody else's words are neither shown nor done)
        crate::myvoice::mine(&voice).then(|| crate::wake::find(&t, &crate::wake::names()).filter(|r| !r.is_empty()).unwrap_or(t))
    });
}

/// The user is speaking: the voice stops, the rest of what they say is recorded up to their
/// pause, and it goes to MoonAgent like any spoken request.
fn take_over(rec: &crate::dictation::Recording, mut audio: Vec<f32>, thr: f32) {
    ARMED.store(false, Ordering::SeqCst);
    crate::tts::stop();
    crate::tts::soften(false);
    let Some(app) = app() else { return };
    crate::wake::pause();
    let _ = app.emit("barge-in", json!({"stop": false}));
    crate::early::begin();
    dict_state(&app, "listening", "");
    let (tx, rx) = std::sync::mpsc::channel::<bool>();
    let (mut reading, mut fed, mut whole, mut asked) = (false, 0, false, Instant::now());
    let pause = Duration::from_millis(crate::dictation::pause_ms(crate::settings::stored().vad_ms));
    let t0 = Instant::now();
    let mut heard = Instant::now();
    while heard.elapsed() < (if whole && asked > heard { pause.min(crate::early::SHORT) } else { pause }) && t0.elapsed() < Duration::from_secs(20) && audio.len() < RATE * 28 {
        std::thread::sleep(Duration::from_millis(50));
        let s = crate::dictation::to_16k(&rec.take(), rec.rate);
        let loud = s.chunks(FRAME).map(rms).fold(0f32, f32::max);
        let _ = app.emit("dict-level", (loud * 6.0).min(1.0));
        if loud > thr {
            heard = Instant::now();
        }
        audio.extend(s);
        // the words so far, and what is finished of them, as after the wake word
        if let Ok(w) = rx.try_recv() {
            (reading, whole) = (false, w);
        }
        if !reading && audio.len() >= fed + RATE / 2 {
            (reading, fed, asked) = (true, audio.len(), Instant::now());
            let (so_far, said) = (audio.clone(), said_lately());
            along(so_far, said, tx.clone());
        }
    }
    dict_state(&app, "transcribing", "");
    let text = crate::whisper::transcribe_with(&audio, crate::dictation::lang_now(), false, Duration::from_secs(8), "").and_then(Result::ok).map(|t| crate::dictation::clean_whisper(&t)).unwrap_or_default();
    let text = without_echo(&text, &said_lately());
    // "Hey Moon, ..." said out of habit
    let named = crate::wake::find(&text, &crate::wake::names()).filter(|r| !r.is_empty());
    let called = named.is_some();
    let text = named.unwrap_or(text);
    if text.is_empty() || (!just_stop(&text) && !crate::myvoice::mine(&audio)) {
        dict_state(&app, "idle", "");
    } else if just_stop(&text) && !(called && crate::yesno::answers(&text)) {
        dict_state(&app, "done", &text);
        let _ = app.emit("barge-in", json!({"stop": true}));
    } else {
        dict_state(&app, "done", &text);
        // outside a conversation it took the name to cut in: a one-off, like the wake word
        crate::yesno::hand_over(&app, json!({"agent": crate::live::agent(), "text": text, "voice": true, "wake": !TALK.load(Ordering::SeqCst)}), called);
    }
    crate::wake::resume();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(t: &str) -> Vec<String> {
        words(t)
    }

    #[test]
    fn the_reply_coming_back_is_not_the_user() {
        let s = said("Tamam, Tarkan'ın Şımarık şarkısını açıyorum, birazdan başlayacak.");
        let names = vec!["Moon".to_string()];
        assert_eq!(classify("Tarkanın şımarık şarkısını açıyorum", &s, false, &names), Heard::Echo);
        assert_eq!(classify("birazdan başlayacak", &s, false, &names), Heard::Echo);
        assert_eq!(classify("hayır onu değil başka bir şey çal", &s, false, &names), Heard::User);
        assert_eq!(classify("dur", &s, false, &names), Heard::User);
        assert_eq!(classify("", &s, false, &names), Heard::Nothing);
    }

    #[test]
    fn a_voice_over_the_reply_is_heard_at_once() {
        let thr = 0.012;
        // headphones: a second of the reply without a sound, then somebody speaks
        let mut e = Ear::default();
        assert!((0..40).all(|_| !e.up(0.003, thr, true)));
        assert_eq!((0..6).map(|_| e.up(0.05, thr, true)).collect::<Vec<_>>(), [false, false, false, true, false, false]);
        // speakers: the reply itself is nobody, somebody clearly louder is
        let mut e = Ear::default();
        assert!((0..60).all(|_| !e.up(0.04, thr, true)));
        e.echo(0.04);
        assert!((0..60).all(|_| !e.up(0.06, thr, true)));
        assert!((0..4).any(|_| e.up(0.12, thr, true)));
        // nothing is being read out
        assert!((0..60).all(|_| !e.up(0.2, thr, false)));
    }

    #[test]
    fn over_music_only_a_stop_or_the_name_cuts_in() {
        let s = said("Hava bugün güneşli.");
        let names = vec!["Moon".to_string()];
        assert_eq!(classify("baby baby baby oh", &s, true, &names), Heard::Nothing);
        assert_eq!(classify("dur bir dakika", &s, true, &names), Heard::User);
        assert_eq!(classify("hey moon başka şarkı aç", &s, true, &names), Heard::User);
    }

    #[test]
    fn a_stop_alone_is_told_from_a_request() {
        assert!(just_stop("Dur."));
        assert!(just_stop("Sus artık!"));
        assert!(just_stop("Okay, stop."));
        assert!(just_stop("bir dakika bekle"));
        assert!(!just_stop("Dur, Spotify'ı aç."));
        assert!(!just_stop("bir dakika"));
        assert!(!just_stop("tamam şimdi hava durumunu söyle"));
    }

    #[test]
    fn the_replys_words_at_the_start_are_dropped() {
        let s = said("Yarın İstanbul'da hava yağmurlu olacak.");
        assert_eq!(without_echo("hava yağmurlu olacak. Peki Ankara'da?", &s), "Peki Ankara'da?");
        assert_eq!(without_echo("Peki Ankara'da?", &s), "Peki Ankara'da?");
        assert_eq!(without_echo("yağmurlu olacak", &s), "yağmurlu olacak");
    }
}

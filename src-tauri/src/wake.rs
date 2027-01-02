//! The wake word: "Hey Moon", the name MoonAgent was given, or a word the user picked.
//!
//! Whisper listens. A light voice detector on the chosen microphone cuts out each thing said, and
//! only those short pieces go to the warm Whisper server; the wake word is then looked for at the
//! start of the text, loosely, since Whisper writes "Hey Moon" as "Hey Mun" or "Heymun" too.
//! With the small listener (32 MB) the pieces go to that first, on the processor, and the big model wakes only for the name. This
//! needs no Windows speech language (Windows has none for Turkish) and works with any name.
//!
//! When the wake word comes with a request in the same breath ("Hey Moon, open Spotify"), the
//! request goes straight to MoonAgent; on its own it starts hands-free dictation for the next
//! sentence. While dictation runs or a reply is being spoken, the listener steps aside.
//!
//! Without Whisper, a Windows phrase-list recognizer listens for "Hey Moon" where Windows has a
//! speech language.

use crate::text::Fold;
use crate::Lock;
use serde::Serialize;
use serde_json::json;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::Emitter;
use windows::core::HSTRING;
use windows::Foundation::TypedEventHandler;
use windows::Media::SpeechRecognition::{SpeechContinuousRecognitionResultGeneratedEventArgs, SpeechContinuousRecognitionSession, SpeechRecognitionConfidence, SpeechRecognitionListConstraint, SpeechRecognitionResultStatus, SpeechRecognizer};
use windows_collections::IIterable;

/// The wake word is on in Settings.
static ON: AtomicBool = AtomicBool::new(false);
/// Bumped to stop the running listener; each listener runs while the number is still its own.
static GEN: AtomicU64 = AtomicU64::new(0);
static RUNNING: AtomicBool = AtomicBool::new(false);
/// It rests while a game is open.
static GAME: AtomicBool = AtomicBool::new(false);
/// Settings ▸ Dictation is testing the wake word: say what was heard instead of acting on it.
static TEST: AtomicBool = AtomicBool::new(false);
/// The user is teaching FoolMoon their voice (myvoice.rs): the sentences begin with the name, and are no request.
static TAUGHT: AtomicBool = AtomicBool::new(false);
/// Why the listener is not listening, for Settings ("" while it listens).
static PROBLEM: Mutex<String> = Mutex::new(String::new());

const RATE: usize = 16_000;
/// 30 ms frames for the voice detector.
const FRAME: usize = RATE * 30 / 1000;

fn app() -> Option<tauri::AppHandle> {
    crate::moon::app().cloned()
}

// ---------------------------------------------------------------------------------------------
// Finding the wake word in what was said

/// Lowercase, Turkish letters folded, "oo" read as "u" (Whisper spells Moon both ways).
pub(crate) fn fold(word: &str) -> String {
    let w: String = word
        .fold()
        .chars()
        .map(|c| match c {
            'ı' | 'î' | 'ì' | 'í' => 'i',
            'ş' => 's',
            'ğ' => 'g',
            'ü' | 'û' | 'ú' | 'ù' => 'u',
            'ö' | 'ô' | 'ó' | 'ò' => 'o',
            'ç' => 'c',
            'â' | 'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            c => c,
        })
        .filter(|c| c.is_alphanumeric())
        .collect();
    w.replace("oo", "u").replace("ou", "u")
}

/// Edit distance as a likeness from 0 to 1.
pub(crate) fn like(a: &str, b: &str) -> f32 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != cb)).min(row[j] + 1).min(row[j + 1] + 1);
            prev = cur;
        }
    }
    1.0 - row[b.len()] as f32 / a.len().max(b.len()) as f32
}

const GREETINGS: [&str; 12] = ["hey", "hei", "hay", "hi", "ey", "ok", "okay", "okey", "hello", "selam", "merhaba", "heyy"];

/// The names that wake MoonAgent: Moon, the name it was given, and the user's own wake words.
pub fn names() -> Vec<String> {
    let s = crate::settings::stored();
    let mut v = vec!["Moon".to_string()];
    let name = s.agent_name.trim();
    if !name.is_empty() && !name.eq_ignore_ascii_case("moon") && !name.eq_ignore_ascii_case("moonagent") {
        v.push(name.to_string());
    }
    v.extend(s.wake_phrase.split([',', ';', '\n']).map(str::trim).filter(|w| !w.is_empty()).map(str::to_string));
    v
}

/// Looks for a wake name at the start of `text`. Returns what was said after it (possibly
/// empty), or None. Up to two greeting words may come first ("hey", "okay"). The built-in
/// "Moon" needs a greeting in front, being a short sound that turns up in other words; a name the
/// user chose wakes on its own.
pub fn find(text: &str, names: &[String]) -> Option<String> {
    // words with where they end in the original text
    let mut words: Vec<(String, usize)> = Vec::new();
    let mut start: Option<usize> = None;
    for (i, c) in text.char_indices().chain(std::iter::once((text.len(), ' '))) {
        if c.is_alphanumeric() || c == '\'' {
            start.get_or_insert(i);
        } else if let Some(s) = start.take() {
            let f = fold(&text[s..i]);
            if !f.is_empty() {
                words.push((f, i));
            }
        }
    }
    let rest = |end: usize| text[end..].trim_start_matches(|c: char| !c.is_alphanumeric()).trim().to_string();
    for (k, name) in names.iter().enumerate() {
        let parts: Vec<String> = name.split_whitespace().map(fold).filter(|p| !p.is_empty()).collect();
        if parts.is_empty() {
            continue;
        }
        let want = parts.concat();
        let need_greeting = k == 0;
        // A short name allows no slip at three letters ("hey man" is not "hey mun") and one at
        // four; longer names allow a quarter of their letters.
        let close = |got: &str| like(got, &want) >= 0.75;
        for lead in 0..=2usize.min(words.len()) {
            if !words[..lead].iter().all(|(w, _)| GREETINGS.contains(&w.as_str())) {
                break;
            }
            let greeted = lead > 0;
            // the name as one word or as its parts, also run together with the greeting ("heymun")
            for n in [parts.len(), 1] {
                if lead + n > words.len() {
                    continue;
                }
                let got: String = words[lead..lead + n].iter().map(|(w, _)| w.as_str()).collect();
                if close(&got) && (greeted || !need_greeting) {
                    return Some(rest(words[lead + n - 1].1));
                }
                if n == 1 && !greeted {
                    if let Some(g) = GREETINGS.iter().find(|g| got.starts_with(**g) && got.len() > g.len()) {
                        if close(&got[g.len()..]) {
                            return Some(rest(words[lead].1));
                        }
                    }
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------------------------
// Acting on it

/// What was heard, for the test in Settings.
#[derive(Serialize, Clone)]
struct Heard {
    text: String,
    woke: bool,
    rest: String,
    /// Said by whoever may be answered (myvoice.rs).
    mine: bool,
}

/// Words that are a whole request on their own after the name, besides the quick commands
/// (`intent`): stopping and asking for help.
const ONE_WORD: &[&str] = &["dur", "durdur", "sus", "yeter", "kes", "iptal", "vazgec", "yardim", "stop", "cancel", "help"];

/// What was said after the name is a request: two words or more, or one that is a command on its
/// own ("sonraki", "pause", "dur"). Any other lone word, often one Whisper made up out of a breath,
/// starts hands-free dictation for the request instead.
fn is_request(rest: &str) -> bool {
    let words: Vec<&str> = rest.split_whitespace().collect();
    match words.as_slice() {
        [] => false,
        [one] => ONE_WORD.contains(&fold(one).as_str()) || crate::intent::parse(rest).is_some(),
        _ => true,
    }
}

/// The wake word was heard: hand the request over, or listen for one.
fn woke(rest: String) {
    let Some(app) = app() else { return };
    let _ = app.emit("wake", ());
    // "Hey Moon, look at my screen": Moon Live, a conversation in which MoonAgent sees the screen;
    // a question said with it is asked at once
    if let Some(after) = wants_live(&rest) {
        if after.split_whitespace().count() >= 2 {
            crate::live::set(true);
            let _ = app.emit("talk-start", ());
            let _ = app.emit("agent-ask", json!({"agent": crate::moon::ID, "text": rest, "voice": true}));
        } else {
            crate::live::start(&app);
        }
        return;
    }
    // "Hey Moon, let's talk": a conversation, listening again after every answer
    if wants_talk(&rest) {
        let _ = app.emit("talk-start", ());
        std::thread::spawn(|| {
            pause();
            crate::dictation::send(crate::dictation::Ev::Follow);
        });
        return;
    }
    // a request with it ("Hey Moon, open Spotify", "Hey Moon, next") goes straight in. It is a
    // one-off ("wake"): answered, and then nothing listens on unless the user asked for that.
    if is_request(&rest) || crate::yesno::answers(&rest) {
        crate::yesno::hand_over(&app, json!({"agent": crate::live::agent(), "text": rest, "voice": true, "wake": true}), true);
    } else {
        std::thread::spawn(|| {
            pause();
            crate::dictation::send(crate::dictation::Ev::Hands);
        });
    }
}

/// "Look at my screen" and the like, after the wake word: Moon Live. Gives what was said after it
/// ("Hey Moon, look at my screen, why does this fail?"), which may be nothing.
fn wants_live(rest: &str) -> Option<String> {
    const ASKS: &[&str] = &["ekranıma bak", "ekranımı gör", "ekranımı izle", "ekranıma göz at", "moon live", "canlı mod", "look at my screen", "see my screen", "watch my screen", "look at the screen", "go live"];
    let words: Vec<&str> = rest.split_whitespace().collect();
    let folded: Vec<String> = words.iter().map(|w| fold(w)).collect();
    ASKS.iter().find_map(|p| {
        let p: Vec<String> = p.split_whitespace().map(fold).collect();
        (folded.len() >= p.len() && folded[..p.len()] == p[..]).then(|| words[p.len()..].join(" "))
    })
}

/// "Let's talk" and the like, after the wake word.
fn wants_talk(rest: &str) -> bool {
    let r: String = rest.split_whitespace().map(fold).collect::<Vec<_>>().join(" ");
    ["sohbet edelim", "sohbet modu", "konusalim", "biraz konusalim", "lets talk", "let s talk", "lets chat", "let s chat", "conversation mode", "talk to me"].iter().any(|p| r.starts_with(p))
}

/// What follows the wake word, with the name said again taken off ("Hey Moon, hey Moon, open
/// Spotify"). None when there is nothing but the name over and over, or the name alone filled a
/// long stretch: that is Whisper writing out its prompt over music or noise ("Hey Moon. Hey
/// Moon. Hey Moon."), not someone speaking.
fn real_request(rest: &str, names: &[String], secs: f32) -> Option<String> {
    let (mut rest, mut said) = (rest.to_string(), 1);
    while let Some(next) = find(&rest, names) {
        said += 1;
        rest = next;
    }
    if rest.trim().is_empty() && (said >= 3 || secs > 4.0) {
        return None;
    }
    Some(rest)
}

/// Whisper writes its prompt out over music, a fan or a knock, and the prompt holds the names. So a
/// name it found is looked for once more in `plain`, the same sound read without the prompt:
/// `claimed` is what the first reading took for the name, greeting and all. Without the prompt a
/// name is spelled roughly ("Eğmün", "Heylon"), so it only has to be near; made up out of nothing
/// it is a stock line ("Altyazı M.K.", "you") or no words at all.
fn really_said(claimed: &str, plain: &str) -> bool {
    let joined = |s: &str| s.split(|c: char| !(c.is_alphanumeric() || c == '\'')).map(fold).collect::<String>();
    let want = joined(claimed);
    let got: Vec<char> = joined(&crate::dictation::clean_whisper(plain)).chars().collect();
    let len = want.chars().count();
    (len.saturating_sub(2).max(1)..=len + 2).filter(|n| *n <= got.len()).any(|n| like(&got[..n].iter().collect::<String>(), &want) >= 0.4)
}

/// How much of a piece is read first: the name comes at its start, after at most two greetings.
const HEAD: usize = RATE * 5 / 2;

/// One thing said: transcribe it and look for the wake word. Returns what followed the name when
/// it was there (never during a test, which only reports what was heard). `began`: when it was begun, for a card that waits for a
/// yes or a no, which needs no name.
fn check(samples: &[f32], began: Instant) -> Option<String> {
    let app = app()?;
    let test = TEST.load(Ordering::Relaxed);
    // Somebody else, when only one voice is answered: not even read. Whoever says the name says it at the start.
    let mine = crate::myvoice::mine(&samples[..samples.len().min(HEAD)]);
    if !mine && !test {
        return None;
    }
    let names = names();
    // a prompt with the names helps Whisper spell them
    let prompt = format!("Hey {}.", names.join(", "));
    let lang = crate::dictation::lang_now();
    let read = |s: &[f32]| match crate::whisper::transcribe_with(s, lang, true, Duration::from_secs(8), &prompt) {
        Some(Ok(t)) => Some(t.trim().to_string()).filter(|t| !t.is_empty()),
        _ => None,
    };
    // The start of a long piece tells whether the name is in it; only then is the whole read. Talk
    // that is not for FoolMoon (a call, people in the room) costs a third as much that way. The
    // test in Settings shows everything that was heard.
    let head = &samples[..samples.len().min(HEAD)];
    // The small listener hears everything first; the big model wakes for what may be the name. A waiting card's yes or no, and the
    // test, are for the big one.
    if !test && crate::whisper::ear_there() && !crate::yesno::asking() {
        if let Some(Ok(t)) = crate::whisper::ear(head, lang, &prompt) {
            find(&t, &names)?;
        }
        crate::whisper::warm();
    }
    let mut text = read(if test { samples } else { head })?;
    let mut found = find(&text, &names);
    if found.is_some() && !test && head.len() < samples.len() {
        if let Some((whole, rest)) = read(samples).and_then(|w| find(&w, &names).map(|r| (w, r))) {
            (text, found) = (whole, Some(rest));
        }
    }
    // (no answer to the second reading is no reason to miss a name)
    if let Some(rest) = &found {
        let claimed = text[..text.len().saturating_sub(rest.len())].to_string();
        let plain = crate::whisper::transcribe_with(head, lang, true, Duration::from_secs(4), "").and_then(Result::ok);
        if plain.is_some_and(|p| !really_said(&claimed, &p)) {
            found = None;
            // what Whisper made up is no answer to a waiting card either
            if !test {
                return None;
            }
        }
    }
    let found = found.and_then(|rest| real_request(&rest, &names, samples.len() as f32 / RATE as f32));
    if test {
        let _ = app.emit("wake-heard", Heard { text, woke: found.is_some() && mine, rest: found.unwrap_or_default(), mine });
        return None;
    }
    if found.is_none() && samples.len() <= HEAD {
        let again = || crate::whisper::transcribe_with(samples, lang, false, Duration::from_secs(4), "").and_then(Result::ok);
        crate::yesno::overheard(&app, &text, began, again);
    }
    // the wake word is off, and this listens for a card's answer only
    found.filter(|rest| ON.load(Ordering::Relaxed) || crate::yesno::answers(rest))
}

/// What was said so far is read while the rest is being said: the words go to the notch, and what is finished of them is done
/// (early.rs). `own` is the request in the words, if there is one. `tx` hears when it is read, and whether it may be all of it.
pub(crate) fn along(sound: Vec<f32>, prompt: String, tx: std::sync::mpsc::Sender<bool>, own: impl FnOnce(&str) -> Option<String> + Send + 'static) {
    std::thread::spawn(move || {
        let t = crate::whisper::transcribe_with(&sound, crate::dictation::lang_now(), true, Duration::from_secs(4), &prompt).and_then(Result::ok);
        let said = t.and_then(|t| own(&crate::dictation::clean_whisper(&t))).filter(|t| !t.is_empty());
        if let Some(t) = &said {
            crate::moon::emit("dict-text", json!({"text": t, "final": false}));
            crate::early::hear(t);
        }
        let _ = tx.send(said.is_some_and(|t| crate::early::complete(&t)));
    });
}

/// The wake word was heard, but the short pause that ended the piece may only have been a breath
/// after the name or in the middle of the request. Listening goes on on the same microphone, with
/// nothing dropped (also not what came in while Whisper read the piece), until the user pauses as
/// long as Settings ▸ Dictation says; then the whole thing is read again. `quiet` is how long it
/// had already been quiet when the piece ended.
fn rest_of(rec: &crate::dictation::Recording, mut audio: Vec<f32>, mut more: Vec<f32>, rest: String, thr: f32, quiet: Duration) -> String {
    let Some(app) = app() else { return rest };
    let state = |state: &str, text: &str| {
        let _ = app.emit("dict-state", json!({"state": state, "agent": true, "engine": "whisper", "text": text, "action": ""}));
    };
    crate::early::begin();
    state("listening", "");
    let names = names();
    let prompt = format!("Hey {}.", names.join(", "));
    let lang = crate::dictation::lang_now();
    // the words so far, while the rest is being said
    let (tx, rx) = std::sync::mpsc::channel::<bool>();
    let (mut reading, mut fed, mut whole, mut asked) = (false, audio.len() + more.len(), false, Instant::now());
    let pause = Duration::from_millis(crate::dictation::pause_ms(crate::settings::stored().vad_ms));
    let t0 = Instant::now();
    let loud = |s: &[f32]| s.chunks(FRAME).map(rms).fold(0f32, f32::max);
    let mut spoke = loud(&more) > thr;
    let mut heard = if spoke { Instant::now() } else { Instant::now().checked_sub(quiet).unwrap_or_else(Instant::now) };
    loop {
        let s = crate::dictation::to_16k(&rec.take(), rec.rate);
        let l = loud(&s);
        let _ = app.emit("dict-level", (l * 6.0).min(1.0));
        if l > thr {
            (heard, spoke) = (Instant::now(), true);
        }
        more.extend(s);
        if let Ok(w) = rx.try_recv() {
            // (read after the last word, or there may be more to it)
            (reading, whole) = (false, w && asked > heard);
        }
        let n = audio.len() + more.len();
        if spoke && !reading && n >= fed + RATE / 2 && n < RATE * 28 {
            (reading, fed, asked) = (true, n, Instant::now());
            let names = names.clone();
            along([&audio[..], &more[..]].concat(), prompt.clone(), tx.clone(), move |t| find(t, &names));
        }
        if heard.elapsed() >= if whole && asked > heard { pause.min(crate::early::SHORT) } else { pause } || t0.elapsed() >= Duration::from_secs(20) {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // a lone name goes on to hands-free dictation, which shows its own listening
    let request = is_request;
    if !spoke {
        // the piece had all of it
        if request(&rest) {
            state("done", &rest);
        }
        return rest;
    }
    state("transcribing", "");
    let read = |s: &[f32]| crate::whisper::transcribe_with(s, lang, false, Duration::from_secs(8), &prompt).and_then(Result::ok).map(|t| crate::dictation::clean_whisper(&t)).unwrap_or_default();
    audio.extend_from_slice(&more);
    let whole = read(&audio);
    let text = match find(&whole, &names) {
        Some(r) => r,
        // the longer read lost the name: keep what the piece had and add what came after
        None => format!("{rest} {}", read(&more)).trim().to_string(),
    };
    if request(&text) {
        state("done", &text);
    }
    text
}

fn rms(f: &[f32]) -> f32 {
    (f.iter().map(|s| s * s).sum::<f32>() / f.len().max(1) as f32).sqrt()
}

/// How many quiet 30 ms frames end a piece for the wake listener: the hands-free pause from
/// Settings, shortened because a request after the name comes in one breath (480 ms by default).
fn end_frames(vad_ms: u32) -> u32 {
    (crate::dictation::pause_ms(vad_ms) as u32 * 2 / 5 / 30).max(10)
}

/// The Whisper listener. A microphone that is missing, unplugged or taken over by another app is
/// opened again every few seconds, so the wake word comes back by itself; meanwhile Settings says
/// why it doesn't listen.
fn listen(gen: u64) {
    while GEN.load(Ordering::SeqCst) == gen {
        match crate::dictation::listen_mic() {
            Ok(rec) => {
                PROBLEM.guard().clear();
                listen_on(&rec, gen);
            }
            Err(e) => *PROBLEM.guard() = e,
        }
        let t0 = Instant::now();
        while GEN.load(Ordering::SeqCst) == gen && t0.elapsed() < Duration::from_secs(5) {
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    // whoever stopped this listener has already cleared RUNNING, or started the next one
}

/// Loads what listens now: the small model when it is here, and the big one for a card that waits, for the test, or when there is no small one.
fn ready() {
    let small = crate::whisper::ear_there();
    if small {
        crate::whisper::ear_warm();
    }
    if !small || TEST.load(Ordering::Relaxed) || crate::yesno::asking() {
        crate::whisper::warm();
    }
}

/// One opening of the microphone: a voice detector cuts what is said into pieces and checks each
/// one. Ends when the listener is stopped, or when the microphone has sent nothing for five
/// seconds (a working one sends its silence too).
fn listen_on(rec: &crate::dictation::Recording, gen: u64) {
    ready();
    let mut fed = Instant::now();
    let mut pending: Vec<f32> = Vec::new();
    let mut pre: VecDeque<f32> = VecDeque::with_capacity(RATE / 3);
    let mut seg: Vec<f32> = Vec::new();
    let (mut speaking, mut above, mut below) = (false, 0u32, 0u32);
    let mut floor = 0.004f32;
    let mut quiet_until = Instant::now();
    let mut looked = Instant::now().checked_sub(Duration::from_secs(2)).unwrap_or_else(Instant::now);
    let mut end = end_frames(0);
    let mut began = Instant::now();
    while GEN.load(Ordering::SeqCst) == gen {
        std::thread::sleep(Duration::from_millis(30));
        let raw = rec.take();
        if !raw.is_empty() {
            fed = Instant::now();
        } else if fed.elapsed() > Duration::from_secs(5) {
            *PROBLEM.guard() = if crate::tools::tr() { "Mikrofondan ses gelmiyor (çıkarılmış ya da başka bir uygulama almış olabilir); yeniden açılıyor." } else { "No sound comes from the microphone (unplugged, or taken by another app); opening it again." }.into();
            crate::logs::write("foolmoon", "wake: the microphone went quiet; opening it again");
            return;
        }
        // A game or a video fills the screen: its sound and the voice chat are not for us.
        if looked.elapsed() >= Duration::from_secs(1) {
            looked = Instant::now();
            // it was only for a card, and that is answered or has waited long enough
            if !wanted() {
                let _ = GEN.compare_exchange(gen, gen + 1, Ordering::SeqCst, Ordering::SeqCst).map(|_| RUNNING.store(false, Ordering::SeqCst));
                return;
            }
            let st = crate::settings::stored();
            end = end_frames(st.vad_ms);
            let game = !st.wake_in_games && crate::notch::game_open();
            if game {
                quiet_until = Instant::now() + Duration::from_millis(1200);
            }
            // Whisper need not stay on the graphics card for it meanwhile, and is there again when the game is gone
            if GAME.swap(game, Ordering::SeqCst) && !game {
                std::thread::spawn(ready);
            } else if crate::yesno::asking() || TEST.load(Ordering::Relaxed) {
                crate::whisper::warm();
            }
        }
        // the assistant's own voice from the speakers is not a request
        if crate::tts::busy() {
            quiet_until = Instant::now() + Duration::from_millis(400);
        }
        if Instant::now() < quiet_until {
            speaking = false;
            seg.clear();
            pending.clear();
            continue;
        }
        pending.extend(crate::dictation::to_16k(&raw, rec.rate));
        while pending.len() >= FRAME {
            let f: Vec<f32> = pending.drain(..FRAME).collect();
            let level = rms(&f);
            let thr = (floor * 3.2).max(0.009);
            if !speaking {
                // the room's noise floor follows quiet stretches quickly and loud ones slowly
                floor = if level < floor * 2.0 { floor * 0.97 + level * 0.03 } else { floor * 0.999 + level * 0.001 };
                pre.extend(f.iter().copied());
                while pre.len() > RATE * 3 / 10 {
                    pre.pop_front();
                }
                above = if level > thr { above + 1 } else { 0 };
                if above >= 3 {
                    speaking = true;
                    crate::myvoice::soon();
                    began = Instant::now().checked_sub(Duration::from_millis(100)).unwrap_or_else(Instant::now);
                    below = 0;
                    seg = pre.drain(..).collect();
                }
            } else {
                seg.extend_from_slice(&f);
                below = if level < thr * 0.7 { below + 1 } else { 0 };
                // a short pause ends it; a long stream is cut at 8 s
                if below >= end || seg.len() >= RATE * 8 {
                    speaking = false;
                    above = 0;
                    let s = std::mem::take(&mut seg);
                    if s.len() >= RATE * 35 / 100 {
                        let quiet = Duration::from_millis(if below >= end { end as u64 * 30 } else { 0 });
                        // (stopped while this was being read: it is not for FoolMoon)
                        if let Some(rest) = check(&s, began).filter(|_| GEN.load(Ordering::SeqCst) == gen) {
                            let after = std::mem::take(&mut pending);
                            woke(rest_of(rec, s, after, rest, thr, quiet));
                        }
                        // otherwise what came in while Whisper worked was noise
                        let _ = rec.take();
                        pending.clear();
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Windows phrase list, when there is no Whisper

struct WinListener {
    _rec: SpeechRecognizer,
    session: SpeechContinuousRecognitionSession,
}

static WIN: Mutex<Option<WinListener>> = Mutex::new(None);

fn win_build() -> Result<WinListener, String> {
    unsafe {
        let _ = windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_MULTITHREADED);
    }
    let e = |x: windows::core::Error| x.message().to_string();
    if SpeechRecognizer::SupportedGrammarLanguages().map(|l| l.Size().unwrap_or(0)).unwrap_or(0) == 0 {
        return Err(if crate::tools::tr() { "Whisper’ı kur (Ayarlar ▸ Bileşenler): Windows’ta bu bilgisayar için konuşma tanıma dili yok." } else { "Install Whisper (Settings ▸ Components): Windows has no speech recognition language on this PC." }.into());
    }
    let rec = SpeechRecognizer::new().map_err(e)?;
    let mut phrases: Vec<String> = vec!["hey moon".into(), "hey mun".into(), "hi moon".into(), "okay moon".into()];
    for n in names().into_iter().skip(1) {
        phrases.push(n.to_lowercase());
        phrases.push(format!("hey {}", n.to_lowercase()));
    }
    let words: Vec<HSTRING> = phrases.iter().map(|p| HSTRING::from(p.as_str())).collect();
    let list: IIterable<HSTRING> = words.into();
    let c = SpeechRecognitionListConstraint::CreateWithTag(&list, &HSTRING::from("wake")).map_err(e)?;
    rec.Constraints().map_err(e)?.Append(&c).map_err(e)?;
    let compiled = rec.CompileConstraintsAsync().map_err(e)?.get().map_err(e)?;
    if compiled.Status().map_err(e)? != SpeechRecognitionResultStatus::Success {
        return Err(format!("{:?}", compiled.Status().map_err(e)?));
    }
    let session = rec.ContinuousRecognitionSession().map_err(e)?;
    let _ = session.SetAutoStopSilenceTimeout(windows::Foundation::TimeSpan { Duration: 24 * 3600 * 10_000_000 });
    session
        .ResultGenerated(&TypedEventHandler::new(move |_, args: windows::core::Ref<SpeechContinuousRecognitionResultGeneratedEventArgs>| {
            if let Some(args) = args.as_ref() {
                let r = args.Result()?;
                let conf = r.Confidence()?;
                if r.Status()? == SpeechRecognitionResultStatus::Success && (conf == SpeechRecognitionConfidence::High || conf == SpeechRecognitionConfidence::Medium) {
                    if TEST.load(Ordering::Relaxed) {
                        if let Some(app) = app() {
                            let _ = app.emit("wake-heard", Heard { text: r.Text()?.to_string(), woke: true, rest: String::new(), mine: true });
                        }
                    } else {
                        woke(String::new());
                    }
                }
            }
            Ok(())
        }))
        .map_err(e)?;
    // The session ends by itself on audio problems; start it again so the wake word keeps working.
    session
        .Completed(&TypedEventHandler::new(|_, _| {
            std::thread::spawn(|| {
                std::thread::sleep(Duration::from_secs(1));
                if RUNNING.swap(false, Ordering::SeqCst) {
                    WIN.guard().take();
                    resume();
                }
            });
            Ok(())
        }))
        .map_err(e)?;
    Ok(WinListener { _rec: rec, session })
}

fn win_start() -> Result<(), String> {
    if crate::myvoice::on() {
        return Err(if crate::tools::tr() { "Yalnız senin sesine cevap vermesi için Whisper gerekli (Ayarlar ▸ Bileşenler)." } else { "Answering only your voice needs Whisper (Settings ▸ Components)." }.into());
    }
    let mut g = WIN.guard();
    if g.is_none() {
        *g = Some(win_build()?);
    }
    let l = g.as_ref().ok_or("no listener")?;
    l.session.StartAsync().and_then(|op| op.get()).map_err(|e| {
        let m = e.message().to_string();
        *g = None;
        m
    })
}

// ---------------------------------------------------------------------------------------------
// Switching on and off

/// Turns the listener on or off (Settings ▸ Dictation).
pub fn enable(on: bool) {
    ON.store(on, Ordering::Relaxed);
    crate::tray::show_wake(on);
    std::thread::spawn(move || if on { restart() } else { pause() });
}

/// Switches the wake word on or off from wherever it is at hand (the notch, the tray, the pet, a
/// shortcut) and keeps the choice. Returns whether it now listens.
pub fn toggle() -> bool {
    let mut s = crate::settings::get();
    s.wake_word = !s.wake_word;
    let on = s.wake_word;
    crate::settings::set(s);
    on
}

/// Starts over, for a change of microphone, name or wake words.
pub fn restart() {
    pause();
    WIN.guard().take();
    resume();
}

/// Stops listening for a while (dictation is using the microphone).
pub fn pause() {
    GEN.fetch_add(1, Ordering::SeqCst);
    if RUNNING.swap(false, Ordering::SeqCst) {
        if let Some(l) = WIN.guard().as_ref() {
            if let Ok(op) = l.session.CancelAsync() {
                let _ = op.get();
            }
        }
    }
}

/// The voice is being taught, or no more: until then nothing starts to listen for the name, whoever asks.
pub fn teaching(on: bool) {
    TAUGHT.store(on, Ordering::SeqCst);
    if on { pause() } else { resume() }
}

/// Something is to be listened for: the wake word, its test in Settings, or the answer to a card asked for by voice (that only with
/// Whisper: the Windows listener knows the name alone).
fn wanted() -> bool {
    !TAUGHT.load(Ordering::SeqCst) && (ON.load(Ordering::Relaxed) || TEST.load(Ordering::Relaxed) || (crate::yesno::wants_ears() && crate::components::whisper().is_some()))
}

/// Whether a "yes" said without the name reaches a card that waits. `aloud`: the card was asked for by voice.
pub fn can_overhear(aloud: bool) -> bool {
    (ON.load(Ordering::Relaxed) || aloud) && crate::components::whisper().is_some() && PROBLEM.guard().is_empty()
}

/// Listens again, if there is something to listen for.
pub fn resume() {
    if !wanted() || RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    if crate::components::whisper().is_some() {
        let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = std::thread::Builder::new().name("foolmoon-wake".into()).spawn(move || crate::steady("wake word", || listen(gen)));
    } else if let Err(e) = win_start() {
        *PROBLEM.guard() = e;
        RUNNING.store(false, Ordering::SeqCst);
    } else {
        PROBLEM.guard().clear();
    }
}

/// The Whisper server stays loaded while the wake word listens, so the first words are not lost
/// to a model loading. Not while the microphone is missing.
pub fn listening() -> bool {
    RUNNING.load(Ordering::SeqCst) && !GAME.load(Ordering::SeqCst) && crate::components::whisper().is_some() && PROBLEM.guard().is_empty()
}

#[derive(Serialize)]
pub struct Status {
    pub on: bool,
    pub listening: bool,
    /// "whisper", "windows" or "" when nothing can listen.
    pub engine: &'static str,
    /// The small listener is here, so Whisper waits off the graphics card.
    pub small: bool,
    pub names: Vec<String>,
    pub problem: String,
}

pub fn status() -> Status {
    let engine = if crate::components::whisper().is_some() { "whisper" } else if PROBLEM.guard().is_empty() { "windows" } else { "" };
    let problem = PROBLEM.guard().clone();
    Status { on: ON.load(Ordering::Relaxed), listening: RUNNING.load(Ordering::SeqCst) && problem.is_empty(), engine, small: crate::whisper::ear_there(), names: names(), problem }
}

/// Settings tests the wake word: while on, everything heard is reported ("wake-heard") instead
/// of being acted on, even when the wake word itself is switched off.
pub fn test(on: bool) {
    TEST.store(on, Ordering::Relaxed);
    std::thread::spawn(move || {
        if on {
            restart();
        } else if !ON.load(Ordering::Relaxed) {
            pause();
        }
    });
}

pub fn start() {
    if crate::settings::stored().wake_word {
        enable(true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// FM_EAR: a folder of 16 kHz mono WAV files; those whose name ends in 00 to 07 greet it by name (06 only names it, which does not count). Needs Whisper in the trial's own folder.
    #[test]
    fn nothing_listens_for_the_name_while_the_voice_is_taught() {
        let was = ON.swap(true, Ordering::SeqCst);
        assert!(wanted());
        TAUGHT.store(true, Ordering::SeqCst);
        // whoever asks for it: dictation that ended, a card that waits, a changed setting
        resume();
        assert!(!wanted() && !RUNNING.load(Ordering::SeqCst));
        TAUGHT.store(false, Ordering::SeqCst);
        assert!(wanted());
        ON.store(was, Ordering::SeqCst);
    }

    #[test]
    #[ignore]
    fn the_small_listener_lets_the_name_through() {
        assert!(crate::whisper::ear_there());
        crate::whisper::ear_warm();
        let (names, mut n) = (vec!["Moon".to_string()], [[0u32; 2]; 2]);
        for p in std::fs::read_dir(std::env::var_os("FM_EAR").unwrap()).unwrap().flatten().map(|e| e.path()) {
            let b = std::fs::read(&p).unwrap();
            let at = b.windows(4).position(|w| w == b"data").unwrap() + 8;
            let s: Vec<f32> = b[at..].as_chunks::<2>().0.iter().map(|x| f32::from(i16::from_le_bytes(*x)) / 32768.0).collect();
            let stem = p.file_stem().unwrap().to_string_lossy().into_owned();
            let nr = stem[stem.len() - 2..].parse::<u32>().unwrap();
            let named = nr < 8 && nr != 6;
            let t = crate::whisper::ear(&s[..s.len().min(HEAD)], "tr", "Hey Moon.").unwrap().unwrap();
            let found = find(&t, &names).is_some();
            n[usize::from(named)][usize::from(found)] += 1;
            if named != found {
                println!("{stem}: {t}");
            }
        }
        crate::whisper::stop();
        println!("the name: {} of {}; others let through: {} of {}", n[1][1], n[1][0] + n[1][1], n[0][1], n[0][0] + n[0][1]);
        assert_eq!(n[1][0], 0);
    }

    /// With the names in its prompt Whisper reads one of them into music and silence; read again without them, it does not.
    #[test]
    fn a_name_whisper_was_told_of_must_be_heard_without_the_telling() {
        for (claimed, plain) in [("Uyan Mehtap.", "Altyazı M.K."), ("Uyan Mehtap.", "you"), ("Uyan Mehtap.", ""), ("Hey Moon.", "Thank you.")] {
            assert!(!really_said(claimed, plain), "{claimed} / {plain}");
        }
        for (claimed, plain) in [("Uyan Mehtap", "Uyan Mehtab, müziği aç"), ("Hey Moon.", "Eğmün"), ("Hey Moon.", "Hey Mun, what time is it?"), ("Uyan Mehtap", "Oyan, Mehtap.")] {
            assert!(really_said(claimed, plain), "{claimed} / {plain}");
        }
    }

    #[test]
    fn look_at_my_screen_starts_moon_live() {
        assert_eq!(wants_live("ekranıma bak").as_deref(), Some(""));
        assert_eq!(wants_live("Ekranima bak, bu hata ne?").as_deref(), Some("bu hata ne?"));
        assert_eq!(wants_live("look at my screen why does this fail").as_deref(), Some("why does this fail"));
        assert_eq!(wants_live("Moon Live").as_deref(), Some(""));
        // the words have to come first, and whole
        assert_eq!(wants_live("open the screen settings"), None);
        assert_eq!(wants_live("ekran parlaklığını artır"), None);
        assert_eq!(wants_live("bak"), None);
    }

    fn n(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn hears_hey_moon_however_whisper_spells_it() {
        let names = n(&["Moon"]);
        for t in ["Hey Moon.", "Hey, Mun!", "hey mun", "Heymun", "Okay Moon", "Ey Mun.", "Hey moon, Spotify'ı aç."] {
            assert!(find(t, &names).is_some(), "{t}");
        }
        assert_eq!(find("Hey Moon, Spotify'ı aç.", &names).as_deref(), Some("Spotify'ı aç."));
        assert_eq!(find("Hey Mun", &names).as_deref(), Some(""));
    }

    #[test]
    fn a_command_of_one_word_is_a_request_and_a_stray_word_is_not() {
        for one in ["sonraki", "Pause.", "durdur", "Dur!", "next", "duraklat", "yardım", "vazgeç"] {
            assert!(is_request(one), "{one}");
        }
        for stray in ["", "you", "evet", "Moon", "hmm"] {
            assert!(!is_request(stray), "{stray:?}");
        }
        assert!(is_request("Spotify'ı aç"));
    }

    #[test]
    fn moon_alone_or_mid_sentence_does_not_wake() {
        let names = n(&["Moon"]);
        for t in ["Moon", "Bugün hava çok güzel.", "Bir film izledim, adı Moon.", "Muhteşem bir gün", "Hey, nasılsın?", "Hey man, drop here.", "Hey mom!", "Okay man, let's go", "Hey men"] {
            assert!(find(t, &names).is_none(), "{t}");
        }
    }

    #[test]
    fn the_name_over_and_over_is_not_a_request() {
        let names = n(&["Moon"]);
        let rest = |t: &str, secs: f32| find(t, &names).and_then(|r| real_request(&r, &names, secs));
        assert_eq!(rest("Hey Moon. Hey Moon. Hey Moon. Hey Moon. Hey Moon. Hey Moon.", 8.0), None);
        assert_eq!(rest("Hey Moon.", 8.0), None);
        assert_eq!(rest("Hey Moon.", 1.2).as_deref(), Some(""));
        assert_eq!(rest("Hey Moon, hey Moon.", 2.0).as_deref(), Some(""));
        assert_eq!(rest("Hey Moon, hey Moon, müziği durdur.", 3.0).as_deref(), Some("müziği durdur."));
        assert_eq!(rest("Hey Moon, müziği durdur.", 8.0).as_deref(), Some("müziği durdur."));
    }

    #[test]
    fn a_given_name_or_wake_word_wakes_alone() {
        let names = n(&["Moon", "Jarvis", "Pamuk"]);
        assert_eq!(find("Jarvis, saat kaç?", &names).as_deref(), Some("saat kaç?"));
        assert_eq!(find("Hey Jarvis.", &names).as_deref(), Some(""));
        assert_eq!(find("Carvis müziği durdur", &names).as_deref(), Some("müziği durdur"));
        assert_eq!(find("Pamuk!", &names).as_deref(), Some(""));
        assert!(find("Bugün Jarvis'i izledim", &names).is_none());
    }
}

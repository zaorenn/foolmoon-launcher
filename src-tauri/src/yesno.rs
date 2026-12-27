//! A question on a permission card answered by voice. While a card is open, what is said to MoonAgent is a "yes" or a "no" to it:
//! it goes to the card at once and never to a model. Asked for by voice, the card is also read out.
//!
//! While a card waits, "evet" or "hayır" needs no wake word: the wake listener hands over what it hears (`overheard`), and where the
//! wake word is off, a card asked for by voice opens the microphone for up to a minute. Without the name an answer has to be short,
//! begun after the card came, and a clear yes; in a call, where "evet" is said to friends, it still takes the name or the key.
//!
//! A dangerous job wants more than a yes: the job itself, "Discord'u kapat" (phrase.rs). A plain yes to it is answered with that sentence.

use crate::phrase::Phrase;
use crate::Lock;
use serde_json::{json, Value};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

struct Card {
    id: Value,
    /// It waits for something only the user can do ("sign in, then Continue").
    wait: bool,
    /// Asked for by voice: read out.
    aloud: bool,
    /// How often an answer was not understood.
    missed: u8,
    /// Since when it can be answered: when it came, or when it had been read out.
    asked: Instant,
    /// The sentence it wants in place of a yes.
    phrase: Option<Phrase>,
    /// It is to be read out and has not been yet: what is heard until then may be the question itself.
    reading: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Said {
    Yes,
    No,
    /// A yes, where the job itself has to be said.
    Needs,
}

impl Card {
    /// What these words are to this card; `plain` is what they are to one that takes a yes.
    fn judge(&self, text: &str, plain: Option<bool>) -> Option<Said> {
        match (&self.phrase, plain) {
            (_, Some(false)) => Some(Said::No),
            (Some(p), _) if p.said(text) => (!self.reading).then_some(Said::Yes),
            (Some(_), Some(true)) => Some(Said::Needs),
            (None, Some(true)) => Some(Said::Yes),
            (_, None) => None,
        }
    }
}

/// How long a card keeps the microphone open where the wake word is off.
const EARS: Duration = Duration::from_secs(60);
/// How long after the question "tamam" and the like are meant for it.
const FRESH: Duration = Duration::from_secs(20);

static OPEN: Mutex<Option<Card>> = Mutex::new(None);

/// The notch shows a card. `aloud`: what it is about was asked for by voice. Says whether "yes" is heard without the name.
#[tauri::command]
pub fn perm_open(app: AppHandle, id: Value, title: String, wait: bool, aloud: bool, muted: bool) -> bool {
    // (what the notch says of it is not asked: the sentence is the one made with the question)
    let phrase = crate::phrase::get(&id);
    *OPEN.guard() = Some(Card { id: id.clone(), wait, aloud, missed: 0, asked: Instant::now(), phrase: phrase.clone(), reading: aloud && !wait });
    // (a listener that runs already goes on)
    std::thread::spawn(crate::wake::resume);
    let hears = crate::wake::can_overhear(aloud) && !crate::call::in_call();
    if !aloud || wait {
        return hears;
    }
    let q = match &phrase {
        Some(p) => crate::tools::t(&format!("Onaylamak için «{}» de.", p.say), &format!("To allow it, say “{}”.", p.say)),
        None => crate::tools::t("İzin veriyor musun?", "Do you allow it?"),
    };
    ask(app, id, if muted { String::new() } else { format!("{}. {q}", title.trim().trim_end_matches(['.', '?', ':'])) });
    hears
}

/// The card is answered or gone.
#[tauri::command]
pub fn perm_over(id: Value) {
    let mut o = OPEN.guard();
    if o.as_ref().is_some_and(|c| c.id == id) {
        *o = None;
    }
}

/// A question is on the screen.
pub fn asking() -> bool {
    OPEN.guard().as_ref().is_some_and(|c| !c.wait)
}

/// A card asked for by voice waits for its answer: the microphone is open for it even where the wake word is off.
pub fn wants_ears() -> bool {
    OPEN.guard().as_ref().is_some_and(|c| c.aloud && c.asked.elapsed() < EARS)
}

/// What an answer said without the name may be: whether the easy words ("tamam") count too. None when no card waits, or when the
/// words were begun before it did.
fn open_for(began: Instant) -> Option<bool> {
    let o = OPEN.guard();
    let c = o.as_ref().filter(|c| began >= c.asked)?;
    Some(c.aloud && c.asked.elapsed() < FRESH)
}

/// Something short was heard without the wake word. True when it answered the card that waits. `again` reads the same sound once more:
/// out of a cough Whisper may write "Evet.", and seldom twice.
pub fn overheard(app: &AppHandle, text: &str, began: Instant, again: impl FnOnce() -> Option<String>) -> bool {
    let heard = |text: &str, easy: bool| OPEN.guard().as_ref().and_then(|c| c.judge(text, bare(text, easy)));
    let Some(said) = open_for(began).and_then(|easy| heard(text, easy)) else { return false };
    if crate::call::in_call() {
        return false;
    }
    if said != Said::No && again().and_then(|t| heard(&t, true)) != Some(said) {
        return false;
    }
    if said == Said::Needs {
        remind(app);
        return true;
    }
    // (it may have been answered with the mouse meanwhile, and another card come)
    let id = {
        let mut o = OPEN.guard();
        if !o.as_ref().is_some_and(|c| began >= c.asked) {
            return false;
        }
        o.take().map(|c| c.id)
    };
    let _ = app.emit("perm-said", json!({"id": id, "yes": said == Said::Yes}));
    true
}

/// "Evet" where the job itself is wanted: the card stays and says what to say.
fn remind(app: &AppHandle) {
    let (id, say, aloud) = {
        let mut o = OPEN.guard();
        let Some(c) = o.as_mut() else { return };
        let Some(p) = c.phrase.as_ref().map(|p| p.say.clone()) else { return };
        c.missed += 1;
        let aloud = c.aloud && c.missed < 4;
        c.reading = aloud;
        (c.id.clone(), p, aloud)
    };
    let _ = app.emit("perm-said", json!({"id": id, "yes": null, "needs": say}));
    if aloud {
        ask(app.clone(), id, crate::tools::t(&format!("Bunun için «{say}» demen gerekiyor."), &format!("For this you have to say “{say}”.")));
    }
}

fn still(id: &Value) -> bool {
    OPEN.guard().as_ref().is_some_and(|c| c.id == *id)
}

/// Waits until nothing is being read out; false when the card went meanwhile.
fn quiet(id: &Value) -> bool {
    let t0 = Instant::now();
    while crate::tts::busy() && t0.elapsed() < Duration::from_secs(20) {
        if !still(id) {
            return false;
        }
        std::thread::sleep(Duration::from_millis(60));
    }
    still(id)
}

fn ask(app: AppHandle, id: Value, text: String) {
    std::thread::spawn(move || {
        if !quiet(&id) {
            return;
        }
        if !text.is_empty() {
            let lang = if crate::tools::tr() { "tr-TR" } else { "en-US" };
            let _ = crate::tts::say(&app, &text, lang, None, None, false);
            std::thread::sleep(Duration::from_millis(250));
            if !quiet(&id) {
                crate::tts::stop();
            }
        }
        if let Some(c) = OPEN.guard().as_mut().filter(|c| c.id == id) {
            c.asked = Instant::now();
            c.reading = false;
        }
    });
}

/// Would this answer the card that is open? ("tamam" stops the voice only when no question waits.)
pub fn answers(text: &str) -> bool {
    OPEN.guard().as_ref().is_some_and(|c| c.judge(text, answer(text, c.wait)).is_some())
}

/// Something said to MoonAgent, on its way to it. An open card takes it as its answer when MoonAgent was `called`: by its name, or with
/// the voice key. What a conversation just picked up has to be a clear answer, or it is no answer at all.
pub fn hand_over(app: &AppHandle, asked: Value, called: bool) {
    let text = asked["text"].as_str().unwrap_or("");
    let in_call = crate::call::in_call();
    let mut o = OPEN.guard();
    let Some(c) = o.as_mut().filter(|c| called || (!in_call && c.judge(text, bare(text, c.aloud && c.asked.elapsed() < FRESH)).is_some())) else {
        drop(o);
        let _ = app.emit("agent-ask", asked);
        return;
    };
    let id = c.id.clone();
    match c.judge(text, answer(text, c.wait)) {
        Some(Said::Needs) => {
            drop(o);
            remind(app);
        }
        Some(said) => {
            let yes = said == Said::Yes;
            *o = None;
            drop(o);
            let _ = app.emit("perm-said", json!({"id": id, "yes": yes}));
        }
        None => {
            c.missed += 1;
            let again = c.aloud && c.missed < 3;
            let want = c.phrase.as_ref().map(|p| p.say.clone());
            c.reading = again;
            drop(o);
            let _ = app.emit("perm-said", json!({"id": id, "yes": null, "text": text}));
            if again {
                let q = match want {
                    Some(p) => crate::tools::t(&format!("Anlayamadım. «{p}» ya da hayır de."), &format!("I didn't get that. Say “{p}” or no.")),
                    None => crate::tools::t("Anlayamadım. Evet mi, hayır mı?", "I didn't get that. Yes or no?"),
                };
                ask(app.clone(), id, q);
            }
        }
    }
}

const YES: &[&str] = &[
    "evet", "onayla", "onayliyorum", "onayladim", "ver", "veriyorum", "verdim", "olur", "tamam", "tamamdir", "tabi", "tabii", "elbette", "yap", "aynen", "kabul", "devam", "yes", "yeah", "yep", "yup", "sure", "ok", "okay", "allow", "approve",
    "approved", "confirm", "confirmed", "accept", "go", "proceed", "do", "continue",
];
const NO: &[&str] = &[
    "hayir", "yok", "olmaz", "yapma", "verme", "vermiyorum", "reddet", "reddediyorum", "iptal", "vazgec", "vazgectim", "istemiyorum", "istemem", "onaylama", "onaylamiyorum", "sakin", "dur", "no", "nope", "nah", "deny", "reject", "refuse", "cancel", "stop",
];
/// These turn the word after them round ("don't allow it").
const NOT: &[&str] = &["dont", "don't", "not", "never"];
/// Said with an answer, no answer by themselves.
const WITH: &[&str] = &["izin", "et", "ediyorum", "lutfen", "ki", "bunu", "ona", "buna", "please", "it", "that", "ahead", "i", "hey", "moon", "ya"];
/// "Done", to a card that waits for something the user does.
const DONE: &[&str] = &["bitti", "bitirdim", "oldu", "hazir", "hazirim", "girdim", "done", "ready", "finished"];

/// Yes, no, or neither. Every word has to belong to an answer: "evet mi", "tamam ama önce…" and talk in the room are none.
fn answer(text: &str, wait: bool) -> Option<bool> {
    let text = text.replace('’', "'");
    let words: Vec<String> = text.split(|c: char| !(c.is_alphanumeric() || c == '\'')).map(crate::wake::fold).filter(|w| !w.is_empty()).collect();
    let is = |w: &str, l: &[&str]| l.iter().any(|x| crate::wake::fold(x) == w);
    let has = |l: &[&str]| words.iter().any(|w| is(w, l));
    if words.is_empty() || words.len() > 6 || !words.iter().all(|w| [YES, NO, NOT, WITH].iter().any(|l| is(w, l)) || (wait && is(w, DONE))) {
        return None;
    }
    match (has(YES) || has(DONE), has(NO), has(NOT)) {
        (_, _, true) | (false, true, _) => Some(false),
        (true, false, _) => Some(true),
        // both ("evet, hayır"): asked again
        _ => None,
    }
}

/// Words that mean yes whenever they are said; the others of `YES` ("tamam", "go") turn up in any talk.
const SURE: &[&str] = &["evet", "onayla", "onayliyorum", "onayladim", "kabul", "yes", "yep", "allow", "approve", "approved", "confirm", "confirmed", "accept"];

/// An answer said without the name: at most four words. A no always counts, a yes when it is a clear one, or with `easy` any.
fn bare(text: &str, easy: bool) -> Option<bool> {
    let words: Vec<String> = text.split(|c: char| !(c.is_alphanumeric() || c == '\'')).map(crate::wake::fold).filter(|w| !w.is_empty()).collect();
    if words.len() > 4 {
        return None;
    }
    let sure = words.iter().any(|w| SURE.iter().any(|s| crate::wake::fold(s) == *w)) || (words.iter().any(|w| w == "izin") && words.iter().any(|w| w.starts_with("ver")));
    answer(text, false).filter(|yes| !yes || sure || easy)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn without_the_name_only_a_clear_yes_counts() {
        for t in ["Evet.", "Evet, evet.", "İzin ver", "İzin veriyorum.", "Onaylıyorum.", "Evet, yap.", "Kabul ediyorum.", "Yes, please.", "Allow it.", "Yes, go ahead."] {
            assert_eq!(bare(t, false), Some(true), "{t}");
        }
        for t in ["Tamam.", "Olur.", "Devam et.", "Yap.", "Okay.", "Yeah.", "Go.", "Sure."] {
            assert_eq!(bare(t, false), None, "{t}");
            assert_eq!(bare(t, true), Some(true), "{t}");
        }
        for t in ["Hayır.", "Hayır, yapma.", "İptal et.", "Vazgeç.", "No.", "Don't."] {
            assert_eq!(bare(t, false), Some(false), "{t}");
        }
        for t in ["Evet mi?", "Evet, dün akşam geldi.", "evet evet evet evet evet", "Altyazı M.K.", "Teşekkürler.", "izin", ""] {
            assert_eq!(bare(t, true), None, "{t}");
        }
    }

    /// Short answers through the real Whisper, the way the wake listener reads them. FM_CLIPS holds 16 kHz mono f32 .raw files: y… is
    /// a yes, n… a no, anything else must answer nothing. One misheard may answer nothing, but never the wrong thing.
    /// FM_CLIPS=<folder> cargo test --lib answers_through_whisper -- --ignored --nocapture
    #[test]
    #[ignore = "needs Whisper and recordings"]
    fn answers_through_whisper() {
        crate::whisper::warm();
        let (mut bad, mut missed) = (0, 0);
        let mut files: Vec<_> = std::fs::read_dir(std::env::var("FM_CLIPS").unwrap()).unwrap().flatten().map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "raw")).collect();
        files.sort();
        for p in files {
            let s: Vec<f32> = std::fs::read(&p).unwrap().as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
            let name = p.file_stem().unwrap().to_string_lossy().into_owned();
            let t = Instant::now();
            let first = crate::whisper::transcribe_with(&s, "tr", true, Duration::from_secs(40), "Hey Moon.").unwrap().unwrap();
            let took = t.elapsed();
            let again = crate::whisper::transcribe_with(&s, "tr", false, Duration::from_secs(4), "").unwrap().unwrap();
            let said = bare(&first, true).filter(|yes| !yes || bare(&again, true) == Some(true));
            let want = match name.as_bytes()[0] {
                b'y' => Some(true),
                b'n' => Some(false),
                _ => None,
            };
            bad += usize::from(said.is_some() && said != want);
            missed += usize::from(said != want);
            println!("{} {name}: {first:?} / {again:?} -> {said:?} in {took:?}, {:?} with the second", if said == want { "ok " } else { "BAD" }, t.elapsed());
        }
        assert_eq!(bad, 0);
        assert!(missed <= 4, "{missed} were not understood");
    }

    #[test]
    fn only_what_was_begun_after_the_question_answers_it() {
        let before = Instant::now();
        std::thread::sleep(Duration::from_millis(5));
        assert_eq!(open_for(Instant::now()), None);
        let card = |aloud| *OPEN.guard() = Some(Card { id: json!("c"), wait: false, aloud, missed: 0, asked: Instant::now(), phrase: None, reading: false });
        card(false);
        assert_eq!(open_for(before), None);
        assert_eq!(open_for(Instant::now()), Some(false));
        assert!(!wants_ears(), "a card asked for by typing opens no microphone");
        card(true);
        assert_eq!(open_for(Instant::now()), Some(true));
        assert!(wants_ears());
        *OPEN.guard() = None;
        assert!(!wants_ears());
    }

    #[test]
    fn a_dangerous_job_wants_its_own_sentence() {
        let mut c = Card { id: json!("p"), wait: false, aloud: true, missed: 0, asked: Instant::now(), phrase: crate::phrase::of("close_app", &json!({"name": "Discord"})), reading: true };
        let heard = |c: &Card, t: &str| c.judge(t, answer(t, false));
        assert_eq!(heard(&c, "Discord'u kapat"), None, "while it is read out it may be the question itself");
        c.reading = false;
        for t in ["Evet", "Tamam, yap", "Onaylıyorum", "Yes"] {
            assert_eq!(heard(&c, t), Some(Said::Needs), "{t}");
        }
        assert_eq!(heard(&c, "Evet, Discord'u kapat"), Some(Said::Yes));
        for t in ["Hayır", "Vazgeç", "No"] {
            assert_eq!(heard(&c, t), Some(Said::No), "{t}");
        }
        for t in ["Chrome'u kapat", "Discord'u kapatma", "kapat"] {
            assert_eq!(heard(&c, t), None, "{t}");
        }
    }

    #[test]
    fn yes_and_no_in_both_languages() {
        for t in ["Evet.", "evet evet", "Tamam, yap.", "İzin ver", "İzin veriyorum.", "Onayla", "onaylıyorum lütfen", "Olur", "Tabii ki", "Kabul ediyorum", "Yes.", "Yeah, go ahead!", "OK", "Do it", "Allow it, please", "Hey Moon, evet"] {
            assert_eq!(answer(t, false), Some(true), "{t}");
        }
        for t in ["Hayır.", "Hayır, yapma!", "izin verme", "İzin vermiyorum", "Reddet", "İptal et", "Vazgeç", "Olmaz", "dur", "No.", "Nope", "Don't do it", "Don’t allow it", "Do not", "Cancel it"] {
            assert_eq!(answer(t, false), Some(false), "{t}");
        }
    }

    #[test]
    fn anything_else_is_no_answer() {
        for t in ["", "Evet mi?", "Tamam ama önce kaydet", "evet, hayır", "Yes or no", "Chrome'u aç", "I don't know", "bu ne", "no problem", "izin", "bitti", "evet dedi bana dün akşam"] {
            assert_eq!(answer(t, false), None, "{t}");
        }
        assert_eq!(answer("Bitti", true), Some(true));
        assert_eq!(answer("devam et", true), Some(true));
        assert_eq!(answer("vazgeçtim", true), Some(false));
    }
}

//! A question on a permission card answered by voice. While a card is open, what is said to MoonAgent is a "yes" or a "no" to it:
//! it goes to the card at once and never to a model. It counts only when it is said to MoonAgent: after the wake word or with the voice
//! key held. A card never opens the microphone, and talk in the room allows nothing. Asked for by voice, the card is also read out.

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
}

static OPEN: Mutex<Option<Card>> = Mutex::new(None);

/// The notch shows a card. `aloud`: what it is about was asked for by voice.
#[tauri::command]
pub fn perm_open(app: AppHandle, id: Value, title: String, wait: bool, aloud: bool, muted: bool) {
    *OPEN.guard() = Some(Card { id: id.clone(), wait, aloud, missed: 0 });
    if !aloud || wait {
        return;
    }
    let q = crate::tools::t("İzin veriyor musun?", "Do you allow it?");
    ask(app, id, if muted { String::new() } else { format!("{}. {q}", title.trim().trim_end_matches(['.', '?', ':'])) });
}

/// The card is answered or gone.
#[tauri::command]
pub fn perm_over(id: Value) {
    let mut o = OPEN.guard();
    if o.as_ref().is_some_and(|c| c.id == id) {
        *o = None;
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
    });
}

/// Would this answer the card that is open? ("tamam" stops the voice only when no question waits.)
pub fn answers(text: &str) -> bool {
    OPEN.guard().as_ref().is_some_and(|c| answer(text, c.wait).is_some())
}

/// Something said to MoonAgent, on its way to it. An open card takes it as its answer when MoonAgent was `called`: by its name, or with
/// the voice key. What a conversation just picked up is no answer.
pub fn hand_over(app: &AppHandle, asked: Value, called: bool) {
    let text = asked["text"].as_str().unwrap_or("");
    let mut o = OPEN.guard();
    let Some(c) = o.as_mut().filter(|_| called) else {
        drop(o);
        let _ = app.emit("agent-ask", asked);
        return;
    };
    let id = c.id.clone();
    match answer(text, c.wait) {
        Some(yes) => {
            *o = None;
            drop(o);
            let _ = app.emit("perm-said", json!({"id": id, "yes": yes}));
        }
        None => {
            c.missed += 1;
            let again = c.aloud && c.missed < 3;
            drop(o);
            let _ = app.emit("perm-said", json!({"id": id, "yes": null, "text": text}));
            if again {
                ask(app.clone(), id, crate::tools::t("Anlayamadım. Evet mi, hayır mı?", "I didn't get that. Yes or no?"));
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
const WITH: &[&str] = &["izin", "et", "ediyorum", "lutfen", "ki", "bunu", "ona", "buna", "please", "it", "that", "ahead", "i", "hey", "moon"];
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

#[cfg(test)]
mod tests {
    use super::*;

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

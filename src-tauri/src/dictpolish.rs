//! What happens to dictation around the speech engine, the same for Windows and Whisper:
//! - the silence before and after the words is cut off the recording, so Whisper starts sooner
//!   and does not make text up out of a quiet tail;
//! - the sounds people make while they think ("ııı", "eee", "hmm", "um") are left out;
//! - the user's own words (Settings ▸ Dictation ▸ Word book: names, brands, terms) are spelled
//!   their way, even when the engine heard them a letter off; Whisper is also told to expect them;
//! - what was dictated is kept in a short history on this PC, to copy again or to look back at.

use crate::text::Fold;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

/* ---------- silence ---------- */

/// The recording without the quiet before the first word and after the last, keeping a little
/// air (a quarter second) on each side so no sound is clipped. A recording with nothing above
/// the room's noise comes back as it was.
pub fn trim_silence(s: &[f32], rate: u32) -> &[f32] {
    let win = (rate / 50).max(1) as usize; // 20 ms
    if s.len() < win * 4 {
        return s;
    }
    let rms: Vec<f32> = s.chunks(win).map(|c| (c.iter().map(|x| x * x).sum::<f32>() / c.len() as f32).sqrt()).collect();
    // the room: the quietest tenth of the recording
    let mut sorted = rms.clone();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let floor = sorted[sorted.len() / 10];
    let loud = sorted[sorted.len() - 1 - sorted.len() / 20];
    if loud < 0.01 || loud < floor * 3.0 {
        return s;
    }
    let gate = (floor * 3.0).max(loud * 0.08).max(0.006);
    let first = rms.iter().position(|&r| r > gate).unwrap_or(0);
    let last = rms.iter().rposition(|&r| r > gate).unwrap_or(rms.len() - 1);
    let pad = 12; // 240 ms
    let a = first.saturating_sub(pad) * win;
    let b = ((last + 1 + pad) * win).min(s.len());
    if b <= a { s } else { &s[a..b] }
}

/* ---------- thinking sounds ---------- */

/// Whether a word is only a sound made while thinking. "e" and "eh" stay: in Turkish they are
/// words ("e, ne oldu?", "eh işte").
fn filler(word: &str) -> bool {
    let w: String = word.chars().filter(|c| c.is_alphabetic()).flat_map(char::to_lowercase).collect();
    if w.is_empty() {
        return false;
    }
    let all = |set: &[char]| w.chars().all(|c| set.contains(&c));
    let n = w.chars().count();
    (all(&['ı']) && n >= 2)
        || (all(&['e']) && n >= 3)
        // "ıh", "ımm"; not "ıhı", which is a yes
        || (w.starts_with('ı') && !w.ends_with('ı') && all(&['ı', 'h', 'm']) && n >= 2)
        || (w.starts_with('h') && all(&['h', 'm']) && w.contains('m') && n >= 3)
        || (all(&['m']) && n >= 2)
        || (all(&['ö', 'h']) && w.starts_with('ö') && n >= 2)
        || matches!(w.as_str(), "um" | "umm" | "uh" | "uhh" | "uhm" | "erm" | "hmm" | "mhm")
}

/// The text without thinking sounds, and without the commas they leave behind.
pub fn drop_fillers(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for w in text.split_whitespace() {
        if filler(w) {
            // the filler's own punctuation joins the word before it: "yani ııı." → "yani."
            let tail: String = w.chars().rev().take_while(|c| matches!(c, '.' | '?' | '!')).collect();
            if let (Some(prev), false) = (out.last_mut(), tail.is_empty()) {
                let p = prev.trim_end_matches(',').to_string();
                *prev = p + &tail.chars().rev().collect::<String>();
            }
            continue;
        }
        out.push(w.to_string());
    }
    let mut s = out.join(" ");
    // a filler at the start leaves the sentence starting small: "ııı bugün" → "Bugün"
    if text.split_whitespace().next().is_some_and(filler) {
        let mut c = s.chars();
        if let Some(f) = c.next() {
            s = f.to_uppercase().chain(c).collect();
        }
    }
    s.trim_start_matches([',', ' ']).to_string()
}

/* ---------- the word book ---------- */

fn key(w: &str) -> String {
    w.fold().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// How many letters apart two words are (insert, delete, change).
pub(crate) fn apart(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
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
    row[b.len()]
}

/// The text with the user's words spelled their way. A phrase of the book is found in the text
/// with its words joined or apart ("fool moon", "foolmoon" → "FoolMoon"), ignoring case, accents
/// and punctuation, and with one letter off in words of five letters or more (two from nine).
/// Suffixes stay: "foolmoonu" → "FoolMoon'u" is too much to guess, so a word with more after it is
/// only fixed when it is exactly the book's word plus a Turkish ending after an apostrophe.
pub fn spell(text: &str, book: &[String]) -> String {
    let book: Vec<(&str, String)> = book.iter().map(|w| w.trim()).filter(|w| !w.is_empty()).map(|w| (w, key(w))).filter(|(_, k)| k.chars().count() >= 2).collect();
    if book.is_empty() {
        return text.to_string();
    }
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut out: Vec<String> = Vec::with_capacity(words.len());
    let mut i = 0;
    'next: while i < words.len() {
        // longest stretch first: up to three spoken words for one book entry
        for n in (1..=3.min(words.len() - i)).rev() {
            let span = &words[i..i + n];
            let last = span[n - 1];
            // what follows the word itself: punctuation, or an ending after an apostrophe
            let (core_last, rest) = match last.find(['\'', '’']) {
                Some(p) if n >= 1 => (&last[..p], &last[p..]),
                _ => {
                    let end = last.trim_end_matches(|c: char| !c.is_alphanumeric());
                    (end, &last[end.len()..])
                }
            };
            let lead: String = span[0].chars().take_while(|c| !c.is_alphanumeric()).collect();
            let mut joined = span[..n - 1].iter().map(|w| key(w)).collect::<String>();
            joined.push_str(&key(core_last));
            if joined.is_empty() {
                continue;
            }
            for (spelt, k) in &book {
                let len = k.chars().count();
                let slack = if len >= 9 { 2 } else if len >= 5 { 1 } else { 0 };
                // more spoken words than the entry has parts is a stretch too far
                if n > spelt.split_whitespace().count().max(1) + 1 {
                    continue;
                }
                if joined == *k || (slack > 0 && joined.chars().count().abs_diff(len) <= slack && apart(&joined, k) <= slack) {
                    out.push(format!("{lead}{spelt}{rest}"));
                    i += n;
                    continue 'next;
                }
            }
        }
        out.push(words[i].to_string());
        i += 1;
    }
    out.join(" ")
}

/// The book as a hint for Whisper: it spells words it was told to expect the same way.
pub fn prompt(book: &[String]) -> String {
    let words: Vec<&str> = book.iter().map(|w| w.trim()).filter(|w| !w.is_empty()).take(60).collect();
    if words.is_empty() { String::new() } else { words.join(", ") + "." }
}

/// Everything above, in order, on the engine's text.
pub fn polish(text: &str) -> String {
    let s = crate::settings::stored();
    let t = if s.dict_fillers_keep { text.to_string() } else { drop_fillers(text) };
    spell(&t, &s.dict_words)
}

/* ---------- history ---------- */

const KEEP: usize = 50;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Said {
    /// Seconds since 1970.
    pub at: u64,
    pub text: String,
    /// "type" (typed into an app) or "agent" (asked MoonAgent).
    pub to: String,
    pub engine: String,
}

static LOCK: Mutex<()> = Mutex::new(());

fn file() -> PathBuf {
    crate::store::dir().join("dictated.json")
}

pub fn history() -> Vec<Said> {
    crate::store::read::<Vec<Said>>(&file()).unwrap_or_default()
}

fn save(list: &[Said]) {
    if let Ok(b) = serde_json::to_vec(list) {
        let _ = crate::store::write(&file(), &b);
    }
}

/// Keeps what was just dictated, newest first, unless the user turned history off.
pub fn remember(text: &str, agent: bool, engine: &str) {
    if crate::settings::stored().dict_history_off || text.trim().is_empty() {
        return;
    }
    let _g = LOCK.lock();
    let mut list = history();
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    list.insert(0, Said { at, text: text.to_string(), to: if agent { "agent" } else { "type" }.into(), engine: engine.into() });
    list.truncate(KEEP);
    save(&list);
}

/// Forgets one entry (by its time and text) or, with none given, all of them.
pub fn forget(at: Option<u64>, text: Option<&str>) {
    let _g = LOCK.lock();
    match (at, text) {
        (Some(at), Some(t)) => {
            let mut list = history();
            list.retain(|s| !(s.at == at && s.text == t));
            save(&list);
        }
        _ => {
            let _ = std::fs::remove_file(file());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silence_is_cut_but_the_words_keep_some_air() {
        let rate = 16_000;
        let mut s = vec![0.001f32; rate as usize]; // 1 s of room
        s.extend((0..rate / 2).map(|i| 0.3 * ((i as f32) * 0.05).sin())); // 0.5 s of voice
        s.extend(vec![0.001f32; rate as usize * 2]); // 2 s of room
        let t = trim_silence(&s, rate);
        assert!(t.len() < s.len() / 2, "{} of {}", t.len(), s.len());
        assert!(t.len() >= rate as usize / 2 + 2 * 3200 - 640, "{}", t.len());
        let quiet = vec![0.001f32; rate as usize];
        assert_eq!(trim_silence(&quiet, rate).len(), quiet.len());
    }

    #[test]
    fn thinking_sounds_go_and_real_words_stay() {
        assert_eq!(drop_fillers("ııı bugün eee toplantı var"), "Bugün toplantı var");
        assert_eq!(drop_fillers("yani, hmm, yarın gelirim ııı."), "yani, yarın gelirim.");
        assert_eq!(drop_fillers("um I think uh it works"), "I think it works");
        assert_eq!(drop_fillers("e, ne oldu? eh işte"), "e, ne oldu? eh işte");
        assert_eq!(drop_fillers("ee peki"), "ee peki");
        assert_eq!(drop_fillers("ıhı tamam ımm olur"), "ıhı tamam olur");
        assert_eq!(drop_fillers("emre ile hemen"), "emre ile hemen");
    }

    #[test]
    fn the_word_book_spells_names_its_way() {
        let book = vec!["FoolMoon".to_string(), "zaorenn".to_string(), "MoonBrowser".to_string(), "Kubernetes".to_string()];
        assert_eq!(spell("fool moon açılsın", &book), "FoolMoon açılsın");
        assert_eq!(spell("foolmoon'u aç.", &book), "FoolMoon'u aç.");
        assert_eq!(spell("Moon browser'da ara", &book), "MoonBrowser'da ara");
        assert_eq!(spell("kubernetis kur", &book), "Kubernetes kur");
        assert_eq!(spell("zaoren hesabı", &book), "zaorenn hesabı");
        // short words are only taken as they are, and unrelated ones are left alone
        assert_eq!(spell("bu bir ay", &["AI".to_string()]), "bu bir ay");
        assert_eq!(spell("full moon tonight", &book), "full moon tonight");
    }

    #[test]
    fn the_prompt_lists_the_book() {
        assert_eq!(prompt(&["FoolMoon".into(), " ".into(), "zaorenn".into()]), "FoolMoon, zaorenn.");
        assert_eq!(prompt(&[]), "");
    }
}

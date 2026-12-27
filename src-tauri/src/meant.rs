//! Understood wrongly once, not twice. When something was done on the spot and the user says it was not what they wanted ("hayır, onu
//! demedim", "no, I meant the timer"), the wrong thing is taken back, the right one is done, and the two sentences are kept
//! together. The same words, or nearly the same, are then taken the way they were meant. The pairs are part of MoonAgent's memory
//! (memory.rs): sealed on this PC, listed in Settings under Learned, and removed there one by one.

use crate::intent::norm;
use crate::Lock;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A correction belongs to what was said just before it.
const SOON: Duration = Duration::from_secs(4 * 60);
/// How alike two sentences have to be to count as said the same way.
const ALIKE: f32 = 0.7;

struct Last {
    /// The words that were understood wrongly, the first time.
    text: String,
    /// What was typed or said when it was done: a correction of a correction takes back that one.
    request: String,
    /// Done on the spot, without a model.
    quick: bool,
    /// It was wrong, and the user was asked what they wanted.
    asked: bool,
    at: Instant,
}

static LAST: Mutex<Option<Last>> = Mutex::new(None);

#[derive(Debug, PartialEq)]
pub enum Step {
    /// Nothing learned about it: as it is said.
    AsSaid,
    /// `said` was understood wrongly and this is what it meant.
    Fix { said: String, meant: String, request: String },
    /// `said` was understood wrongly, but what was right was not said.
    Ask { said: String, request: String },
    /// Said before in the same words, and meant this.
    Known(String),
    /// Said before in nearly these words, and meant what this sentence asks for.
    Near { said: String, meant: String },
}

/// What was said, and whether it was done on the spot: what a correction right after it is about. `request` is what it was said with,
/// itself a correction perhaps.
pub fn done(text: &str, request: &str, quick: bool) {
    *LAST.guard() = Some(Last { text: text.to_string(), request: request.to_string(), quick, asked: false, at: Instant::now() });
}

/// The user was asked what they wanted instead of `text`.
pub fn asked(text: &str) {
    *LAST.guard() = Some(Last { text: text.to_string(), request: String::new(), quick: true, asked: true, at: Instant::now() });
}

/// How `text` is to be taken. `doable`: is a sentence something that can be done on the spot?
pub fn take(text: &str, doable: impl Fn(&str) -> bool) -> Step {
    let last = LAST.guard().take().filter(|l| l.at.elapsed() < SOON);
    if let Some(l) = last {
        let c = correction(text).or_else(|| crate::intent::took_back(text).map(|rest| Correction { rest, sure: false }).filter(|_| l.quick));
        if l.asked {
            // the answer to "what did you want?", with or without another "no"
            let meant = c.map_or(text.trim().to_string(), |c| c.rest);
            return if meant.is_empty() || gave_up(text) { Step::AsSaid } else { Step::Fix { said: l.text, meant, request: l.request } };
        }
        match c {
            Some(c) if c.rest.is_empty() && l.quick => return Step::Ask { said: l.text, request: l.request },
            Some(c) if !c.rest.is_empty() && same(&c.rest, &l.text) => {}
            Some(c) if !c.rest.is_empty() && (c.sure || (l.quick && doable(&c.rest))) => return Step::Fix { said: l.text, meant: c.rest, request: l.request },
            _ => {}
        }
    }
    known(text)
}

fn known(text: &str) -> Step {
    let all = crate::memory::meant();
    if let Some((_, m)) = all.iter().find(|(s, _)| same(s, text)) {
        return Step::Known(m.clone());
    }
    let t = plain(text);
    let best = all.iter().filter(|(s, _)| words(s) >= 3 && words(text) >= 3).map(|p| (alike(&plain(&p.0), &t), p)).filter(|(a, _)| *a >= ALIKE).max_by(|a, b| a.0.total_cmp(&b.0));
    best.map_or(Step::AsSaid, |(_, (s, m))| Step::Near { said: s.clone(), meant: m.clone() })
}

/// For a model: what the user meant when they said something like this before.
pub fn note(text: &str) -> Option<String> {
    match known(text) {
        Step::Known(meant) => Some(format!("the user said these words before and meant: \"{meant}\"; take them that way")),
        Step::Near { said, meant } => Some(format!("the user once said \"{said}\", was understood wrongly, and meant: \"{meant}\"")),
        _ => None,
    }
}

fn words(s: &str) -> usize {
    s.split_whitespace().count()
}

/// The words without the marks and small talk around them.
fn plain(s: &str) -> String {
    const AIR: &[&str] = &["ya", "bi", "bir", "lutfen", "hey", "moon", "please", "sey", "hadi", "su", "sunu", "the", "a", "kanka", "abi"];
    norm(s).split(|c: char| !(c.is_alphanumeric() || c == '%')).filter(|w| !w.is_empty() && !AIR.contains(w)).collect::<Vec<_>>().join(" ")
}

fn same(a: &str, b: &str) -> bool {
    let (a, b) = (plain(a), plain(b));
    !a.is_empty() && a == b
}

/// How many groups of three letters two sentences share, from 0 to 1.
pub fn alike(a: &str, b: &str) -> f32 {
    let cut = |s: &str| {
        let c: Vec<char> = format!(" {s} ").chars().collect();
        let mut v: Vec<[char; 3]> = c.windows(3).map(|w| [w[0], w[1], w[2]]).collect();
        v.sort_unstable();
        v
    };
    let (a, b) = (cut(a), cut(b));
    let (mut i, mut j, mut both) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
            std::cmp::Ordering::Equal => (i, j, both) = (i + 1, j + 1, both + 1),
        }
    }
    if a.is_empty() || b.is_empty() { 0.0 } else { 2.0 * both as f32 / (a.len() + b.len()) as f32 }
}

struct Correction {
    /// What is said to be right, in the user's words; empty when they only say it was wrong.
    rest: String,
    /// It can be nothing but a correction ("demek istedim"), not a plain "no" that may answer something else.
    sure: bool,
}

/// Openings that say "that was wrong"; true for those that mean nothing else.
const LEADS: &[(&str, bool)] = &[
    ("yanlis anladin", true), ("yanlis anladin beni", true), ("beni yanlis anladin", true), ("onu demedim", true), ("oyle demedim", true), ("bunu demedim", true), ("onu istemedim", true), ("bunu istemedim", true),
    ("onu demek istemedim", true), ("oyle demek istemedim", true), ("onu soylemedim", true), ("oyle degil", true), ("o degil", true), ("yanlis oldu", true), ("hayir", false), ("yok", false), ("yanlis", false),
    ("that's not what i meant", true), ("thats not what i meant", true), ("that is not what i meant", true), ("not what i meant", true), ("that's not what i said", true), ("i didn't mean that", true), ("i didn't say that", true),
    ("you misunderstood", true), ("you misunderstood me", true), ("not that", true), ("that's wrong", true), ("i meant", true), ("i said", true), ("no", false), ("wrong", false), ("nope", false),
];
/// Endings of a sentence that says what was meant.
const TAILS: &[&str] = &["demek istedim", "demek istemistim", "demek istiyorum", "demek istiyordum", "demistim", "diyorum sana", "is what i meant", "is what i said"];
/// Between the opening and the right thing.
const AIR: &[&str] = &["ya", "be", "ben", "sana", "aslinda", "yani", "sey", "moon", "actually", "well", "but", "ama", "to", "o"];

fn correction(text: &str) -> Option<Correction> {
    // each word in plain letters, and where it stands
    let mut at: Vec<(String, usize, usize)> = Vec::new();
    let mut from = None;
    for (i, c) in text.char_indices().chain([(text.len(), ' ')]) {
        if c.is_alphanumeric() || c == '\'' || c == '’' {
            from.get_or_insert(i);
        } else if let Some(a) = from.take() {
            at.push((norm(&text[a..i]).replace('’', "'"), a, i));
        }
    }
    let is = |ws: &[(String, usize, usize)], l: &str| ws.iter().map(|w| w.0.as_str()).eq(l.split(' '));
    let (mut a, mut b, mut sure, mut any) = (0, at.len(), false, false);
    loop {
        // the longest opening first
        let hit = LEADS.iter().map(|(l, s)| (words(l), l, s)).filter(|(n, l, _)| a + n <= b && is(&at[a..a + n], l)).max_by_key(|h| h.0);
        if let Some((n, _, s)) = hit {
            (a, sure, any) = (a + n, sure || *s, true);
        } else if a < b && any && AIR.contains(&at[a].0.as_str()) {
            a += 1;
        } else {
            break;
        }
    }
    if let Some(n) = TAILS.iter().map(|t| (words(t), t)).find(|(n, t)| a + n <= b && is(&at[b - n..b], t)).map(|(n, _)| n) {
        (b, sure, any) = (b - n, true, true);
    }
    any.then(|| Correction { rest: if a < b { text[at[a].1..at[b - 1].2].to_string() } else { String::new() }, sure })
}

fn gave_up(text: &str) -> bool {
    matches!(plain(text).as_str(), "bosver" | "bos ver" | "vazgectim" | "vazgec" | "hic" | "hicbir sey" | "yok" | "tamam" | "neyse" | "never mind" | "nevermind" | "nothing" | "forget it" | "cancel" | "iptal")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fix(t: &str) -> Option<(String, bool)> {
        correction(t).map(|c| (c.rest, c.sure))
    }

    #[test]
    fn a_correction_is_told_from_the_rest() {
        for (t, want, sure) in [
            ("Hayır, müziği durdur demek istedim.", "müziği durdur", true),
            ("onu demedim, sesi kıs", "sesi kıs", true),
            ("Yanlış anladın beni ya, Işık'ı ara", "Işık'ı ara", true),
            ("hayır pili sordum", "pili sordum", false),
            ("No, I meant the weather in Ankara", "the weather in Ankara", true),
            ("that's not what I meant", "", true),
            ("Hayır", "", false),
            ("yok ya, öyle değil", "", true),
        ] {
            assert_eq!(fix(t), Some((want.to_string(), sure)), "{t}");
        }
        for t in ["sesi kıs", "nokta com aç", "bir şey yok mu", "note this down", "yokuş aşağı şarkısını çal", ""] {
            assert_eq!(fix(t), None, "{t}");
        }
    }

    #[test]
    fn nearly_the_same_words_count_and_the_opposite_does_not() {
        let a = |x: &str, y: &str| alike(&plain(x), &plain(y));
        assert!(a("batarya kaç yüzde kalmış", "ya batarya kac yuzde kalmis acaba") >= ALIKE);
        assert!(a("şu an ne kadar yüzde kaldı bizim pilde", "şu an ne kadar kaldı bizim pilde") >= ALIKE);
        assert!(a("oturma odasını temizle", "evin planını çıkar") < ALIKE);
        assert!(same("Hey Moon, sesi KIS!", "sesi kıs lütfen"));
        assert!(!same("sesi kıs", "sesi aç"));
    }

    #[test]
    fn one_correction_is_enough() {
        let _g = crate::memory::PROMPT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _t = crate::memory::try_out("meant");
        let can = |t: &str| t.contains("sesi") || t.contains("pil");
        let said = "bizimkinin canı ne alemde";
        assert_eq!(take(said, can), Step::AsSaid);
        done(said, said, true);
        // only that it was wrong: asked, and the next sentence is the answer
        assert_eq!(take("hayır", can), Step::Ask { said: said.into(), request: said.into() });
        asked(said);
        assert_eq!(take("pil kaç diyorum sana", can), Step::Fix { said: said.into(), meant: "pil kaç".into(), request: String::new() });
        crate::memory::learn_meant(said, "pil kaç");
        assert_eq!(take("Bizimkinin canı ne alemde?", can), Step::Known("pil kaç".into()));
        assert_eq!(take("bizimkinin canı ne alemde şimdi", can), Step::Near { said: said.into(), meant: "pil kaç".into() });
        assert!(note(said).unwrap().contains("pil kaç"));
        // a second thought replaces the first
        done(said, said, true);
        assert_eq!(take("hayır, sesi kıs", can), Step::Fix { said: said.into(), meant: "sesi kıs".into(), request: said.into() });
        crate::memory::learn_meant(said, "sesi kıs");
        assert_eq!(crate::memory::meant().len(), 1);
        assert_eq!(take(said, can), Step::Known("sesi kıs".into()));
        // a "no" that answers a model's question, thanks, and giving up teach nothing
        done("hava nasıl", "hava nasıl", false);
        assert_eq!(take("hayır", can), Step::AsSaid);
        done("sesi kıs", "sesi kıs", true);
        assert_eq!(take("yok sağ ol", can), Step::AsSaid);
        asked("sesi kıs");
        assert_eq!(take("boş ver", can), Step::AsSaid);
        done("saat kaç", "saat kaç", true);
        assert_eq!(take("hayır saat kaç", can), Step::AsSaid);
    }
}

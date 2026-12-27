//! The sentence a dangerous job waits for. "Evet" is said a hundred times a day, and Whisper hears it in a cough: a job that closes,
//! deletes, sends or runs something is allowed by voice only with the job itself, "Discord'u kapat". The program makes the sentence
//! from the tool and what it is for; a model's own words are never used. Compared by fixed rules, asked of no model.

use crate::intent::norm;
use crate::Lock;
use serde_json::Value;
use std::sync::Mutex;

#[derive(Clone, Debug, PartialEq)]
pub struct Phrase {
    /// As it is shown and read out.
    pub say: String,
    /// What cannot be taken back: with the mouse the button is held down for it.
    pub hold: bool,
    verbs: &'static [&'static str],
    /// One word out of each has to be said, with an ending at most.
    target: Vec<Vec<String>>,
    /// Words that may stand with it.
    with: &'static [&'static str],
}

/// Words that change nothing about what is asked for.
const AIR: &[&str] = &["evet", "tamam", "lutfen", "hey", "moon", "simdi", "hemen", "yes", "ok", "okay", "please", "now", "the", "a", "my", "it"];

const CLOSE: &[&str] = &["kapat", "kapatabilirsin", "close", "quit"];
const DELETE: &[&str] = &["sil", "silebilirsin", "delete", "remove"];
const SEND: &[&str] = &["gonder", "gonderebilirsin", "yolla", "send"];
const RUN: &[&str] = &["calistir", "calistirabilirsin", "run", "execute"];

fn vowel(c: char) -> bool {
    "aeıioöuü".contains(c)
}

/// The vowel the last syllable is said with, as well as the spelling tells: "Chrome" as krom, "Steam" as stim.
fn last_vowel(word: &str) -> (char, bool) {
    let w: Vec<char> = word.chars().flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric()).collect();
    if let Some(d) = w.last().and_then(|c| c.to_digit(10)) {
        // sıfır, bir, iki, üç, dört, beş, altı, yedi, sekiz, dokuz
        return [('ı', false), ('i', false), ('i', true), ('ü', false), ('ü', false), ('e', false), ('ı', true), ('i', true), ('i', false), ('u', false)][d as usize];
    }
    let mut w: Vec<char> = w.into_iter().map(|c| if c == 'y' { 'i' } else { c }).collect();
    // a silent e: Chrome, Edge, YouTube
    if w.len() > 3 && w.ends_with(&['e']) && !vowel(w[w.len() - 2]) && w[..w.len() - 2].iter().any(|c| vowel(*c)) && word.is_ascii() {
        w.pop();
        return (last(&w), false);
    }
    let open = w.last().is_some_and(|c| vowel(*c));
    (last(&w), open)
}

fn last(w: &[char]) -> char {
    let Some(i) = w.iter().rposition(|c| vowel(*c)) else { return 'e' };
    match (i.checked_sub(1).map(|k| w[k]), w[i]) {
        // Steam, Teams, Outlook
        (Some('e'), 'a' | 'e') => 'i',
        (_, c) => c,
    }
}

/// "Discord'u", "Spotify'ı", "Ece'yi": the thing something is done to.
fn whom(name: &str) -> String {
    let (v, open) = last_vowel(name);
    let end = match v {
        'a' | 'ı' => 'ı',
        'o' | 'u' => 'u',
        'ö' | 'ü' => 'ü',
        _ => 'i',
    };
    format!("{name}'{}{end}", if open { "y" } else { "" })
}

/// "Ece'ye", "Burak'a": the one it goes to.
fn towards(name: &str) -> String {
    let (v, open) = last_vowel(name);
    format!("{name}'{}{}", if open { "y" } else { "" }, if "aıou".contains(v) { 'a' } else { 'e' })
}

fn words(s: &str) -> Vec<String> {
    s.split(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’'))
        .map(|w| norm(w.split(['\'', '’']).next().unwrap_or_default()))
        .filter(|w| !w.is_empty())
        .collect()
}

/// A name that can be said as it is written: at most three words, letters and a number at the end.
fn sayable(name: &str) -> bool {
    let w = words(name);
    !w.is_empty() && w.len() <= 3 && name.chars().count() <= 28 && name.chars().all(|c| c.is_alphanumeric() || c == ' ') && w.iter().any(|w| w.chars().any(char::is_alphabetic))
}

/// The sentence for this job, or none: "yes" is enough for it.
pub fn of(tool: &str, a: &Value) -> Option<Phrase> {
    let s = |k: &str| a[k].as_str().unwrap_or("").trim();
    let tr = crate::tools::tr();
    let named = |name: &str| words(name).into_iter().map(|w| vec![w]).collect::<Vec<_>>();
    let one = |l: &[&str]| vec![l.iter().map(|w| w.to_string()).collect::<Vec<_>>()];
    let make = |tr_say: String, en_say: String, verbs, target, with, hold| Some(Phrase { say: if tr { tr_say } else { en_say }, hold, verbs, target, with });
    match tool {
        "close_app" => {
            let name = s("name");
            const WITH: &[&str] = &["uygulamasini", "uygulamayi", "programini", "programi", "penceresini", "app", "window"];
            if sayable(name) {
                make(format!("{} kapat", whom(name)), format!("close {name}"), CLOSE, named(name), WITH, false)
            } else {
                make("uygulamayı kapat".into(), "close the app".into(), CLOSE, one(&["uygulama", "program", "pencere", "app", "window"]), &[], false)
            }
        }
        "delete_path" => {
            let p = std::path::Path::new(s("path"));
            let stem = p.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            const WITH: &[&str] = &["dosyasini", "dosyayi", "klasorunu", "klasoru", "file", "folder"];
            if sayable(&stem) {
                make(format!("{} sil", whom(&stem)), format!("delete {stem}"), DELETE, named(&stem), WITH, false)
            } else if p.extension().is_none() {
                make("klasörü sil".into(), "delete the folder".into(), DELETE, one(&["klasor", "folder"]), &[], false)
            } else {
                make("dosyayı sil".into(), "delete the file".into(), DELETE, one(&["dosya", "file"]), &[], false)
            }
        }
        "empty_recycle_bin" => make("çöp kutusunu boşalt".into(), "empty the recycle bin".into(), &["bosalt", "bosaltabilirsin", "empty"], one(&["cop", "donusum", "bin", "trash"]), &["geri", "kutusunu", "kutusu", "recycle"], true),
        "system_power" => match s("action") {
            "shutdown" => {
                if tr {
                    make("bilgisayarı kapat".into(), String::new(), CLOSE, one(&["bilgisayar", "computer", "pc"]), &[], true)
                } else {
                    make(String::new(), "shut down the computer".into(), &["shut", "shutdown", "kapat"], one(&["computer", "pc", "bilgisayar"]), &["down"], true)
                }
            }
            "restart" => {
                if tr {
                    make("yeniden başlat".into(), String::new(), &["baslat", "baslatabilirsin", "restart"], one(&["yeniden", "computer", "pc"]), &["bilgisayari"], true)
                } else {
                    make(String::new(), "restart the computer".into(), &["restart", "reboot", "baslat"], one(&["computer", "pc", "yeniden"]), &["bilgisayari"], true)
                }
            }
            "sign-out" => make("oturumu kapat".into(), "sign out of windows".into(), &["kapat", "sign"], one(&["oturum", "out"]), &["of", "windows", "windowsu"], false),
            _ => None,
        },
        "send_message" => {
            let to = Some(s("chat")).filter(|c| !c.is_empty()).unwrap_or(s("to"));
            const WITH: &[&str] = &["mesaji", "mesaj", "bunu", "to", "this", "message"];
            if sayable(to) {
                make(format!("{} gönder", towards(to)), format!("send it to {to}"), SEND, named(to), WITH, false)
            } else {
                make("mesajı gönder".into(), "send the message".into(), SEND, one(&["mesaj", "message"]), &["bunu", "this"], false)
            }
        }
        "run_powershell" => make("komutu çalıştır".into(), "run the command".into(), RUN, one(&["komut", "command"]), &["bu", "this"], true),
        _ => None,
    }
}

/// The same word, with an ending on it or one letter heard wrong.
fn same(want: &str, said: &str) -> bool {
    if want == said {
        return true;
    }
    let long = want.chars().count();
    if long >= 3 && said.strip_prefix(want).is_some_and(|end| end.chars().count() <= 5 && end.chars().all(char::is_alphabetic)) {
        return true;
    }
    long >= 5 && said.chars().count().abs_diff(long) <= 1 && crate::dictpolish::apart(want, said) <= 1
}

impl Phrase {
    /// Whether these words are the job itself: its verb and what it is for, and nothing that asks, denies or tells.
    pub fn said(&self, text: &str) -> bool {
        if text.contains('?') {
            return false;
        }
        let w = words(text);
        if w.is_empty() || w.len() > 9 {
            return false;
        }
        let verb = |x: &String| self.verbs.contains(&x.as_str());
        let aimed = |x: &String| self.target.iter().flatten().any(|t| same(t, x));
        let mut verbs = 0;
        for x in &w {
            // (a thing may be called what an order is called: "sil.txt")
            if verb(x) {
                verbs += 1;
            } else if !aimed(x) && !self.with.contains(&x.as_str()) && !AIR.contains(&x.as_str()) {
                return false;
            }
        }
        verbs >= 1 && self.target.iter().all(|any| any.iter().any(|t| w.iter().any(|x| same(t, x) && (verbs > 1 || !verb(x)))))
    }
}

/// The sentences of the questions that wait, by the question's number. The notch is told them and is not asked for them.
static WAITING: Mutex<Vec<(String, Phrase)>> = Mutex::new(Vec::new());

pub fn put(id: &str, p: Phrase) {
    WAITING.guard().push((id.to_string(), p));
}
pub fn get(id: &Value) -> Option<Phrase> {
    let id = id.as_str()?;
    WAITING.guard().iter().find(|w| w.0 == id).map(|w| w.1.clone())
}
pub fn over(id: &str) {
    WAITING.guard().retain(|w| w.0 != id);
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_name_gets_the_ending_it_is_said_with() {
        for (name, a, e) in [
            ("Discord", "Discord'u", "Discord'a"), ("Chrome", "Chrome'u", "Chrome'a"), ("Steam", "Steam'i", "Steam'e"), ("Ece", "Ece'yi", "Ece'ye"), ("Burak", "Burak'ı", "Burak'a"), ("YouTube", "YouTube'u", "YouTube'a"),
            ("Edge", "Edge'i", "Edge'e"), ("Ayşe", "Ayşe'yi", "Ayşe'ye"), ("After Effects 2026", "After Effects 2026'yı", "After Effects 2026'ya"), ("Teams", "Teams'i", "Teams'e"), ("Gül", "Gül'ü", "Gül'e"),
        ] {
            assert_eq!((whom(name).as_str(), towards(name).as_str()), (a, e));
        }
    }

    #[test]
    fn only_the_job_itself_allows_it() {
        let p = of("close_app", &json!({"name": "Discord"})).unwrap();
        for t in ["Discord'u kapat", "Discord’u kapat.", "discordu kapat", "Discord kapat", "Evet, Discord'u kapat.", "hey moon discord'u kapat lütfen", "Discort'u kapat", "close Discord", "Yes, close Discord please", "Discord uygulamasını kapat"] {
            assert!(p.said(t), "{t}");
        }
        for t in [
            "evet", "tamam", "onayla", "kapat", "Discord", "Chrome'u kapat", "Discord'u kapatma", "Discord'u kapatayım mı", "Discord'u kapat mı?", "Discord'u kapattım", "Discord'u ve Chrome'u kapat", "Discord PTB'yi kapat", "don't close Discord",
            "dün Discord'u kapat dedim", "Discord'u aç", "Discord'u sil", "",
        ] {
            assert!(!p.said(t), "{t}");
        }
        let ptb = of("close_app", &json!({"name": "Discord PTB"})).unwrap();
        assert!(ptb.said("Discord PTB'yi kapat") && !ptb.said("Discord'u kapat"));
    }

    #[test]
    fn every_dangerous_job_has_its_sentence_and_the_rest_none() {
        let say = |tool: &str, a: Value| of(tool, &a);
        for (tool, a, yes, no, hold) in [
            ("delete_path", json!({"path": r"D:\belgeler\fatura.pdf"}), "faturayı sil", "dosyayı sil", false),
            ("delete_path", json!({"path": r"D:\x\IMG_2026-12_a(3).jpg"}), "dosyayı sil", "sil", false),
            ("delete_path", json!({"path": r"D:\x\evet.txt"}), "evet'i sil", "evet", false),
            ("delete_path", json!({"path": r"D:\x\sil.txt"}), "sil'i sil", "sil", false),
            ("empty_recycle_bin", json!({}), "geri dönüşüm kutusunu boşalt", "boşalt", true),
            ("empty_recycle_bin", json!({}), "empty the recycle bin", "empty", true),
            ("system_power", json!({"action": "shutdown"}), "bilgisayarı kapat", "kapat", true),
            ("system_power", json!({"action": "restart"}), "yeniden başlat", "başlat", true),
            ("send_message", json!({"app": "WhatsApp", "chat": "Ece", "text": "x"}), "Ece'ye gönder", "Efe'ye gönder", false),
            ("run_powershell", json!({"command": "dir"}), "komutu çalıştır", "çalıştır", true),
            ("close_app", json!({"name": ""}), "uygulamayı kapat", "kapat", false),
        ] {
            let p = say(tool, a.clone()).unwrap();
            assert!(p.said(yes), "{tool} {a}: {yes}");
            assert!(p.said(&p.say), "{tool}: its own sentence {}", p.say);
            assert!(!p.said(no), "{tool} {a}: {no}");
            assert_eq!(p.hold, hold, "{tool}");
        }
        for (tool, a) in [("open_app", json!({"name": "Discord"})), ("system_power", json!({"action": "sleep"})), ("write_text", json!({"path": "a"})), ("media", json!({}))] {
            assert_eq!(say(tool, a), None, "{tool}");
        }
    }
}

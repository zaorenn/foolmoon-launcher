//! The pet's own words: what it says by itself and what it answers when it is spoken to, written by a model on this PC. Off until the
//! user turns it on (Settings ▸ Appearance ▸ Pet), and part of Luna like the rest of the companion.
//!
//! - Only a model that runs on this PC is asked, never a service, whatever MoonAgent uses. It is given what the user wrote about the
//!   pet, the pet's name and temper, and the last things the two said; nothing of MoonAgent's memory, no window and no file.
//! - It can do nothing: what comes back is shown as text.
//! - A handful of lines is written once a day and then only read, so the model is not loaded for every word.
//! - All of it is in `petmind.json`, sealed (`vault`), on this PC alone.

use crate::Lock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use tauri::{AppHandle, Manager};

/// The longest that fits over the pet, and how many lines a day.
const LINE: usize = 90;
const ANSWER: usize = 220;
const LINES: usize = 12;
/// What is remembered of what was said, in pairs.
const TALK: usize = 20;
const ABOUT: usize = 600;

#[derive(Serialize, Deserialize, Default, Clone)]
struct Data {
    #[serde(default)]
    on: bool,
    /// Who the pet is and what it is to know, in the user's own words.
    #[serde(default)]
    about: String,
    /// The day, the pet and the language the lines were written for.
    #[serde(default)]
    made_for: String,
    #[serde(default)]
    lines: Vec<String>,
    #[serde(default)]
    talk: Vec<(String, String)>,
}

/// The pet as its page knows it.
#[derive(Deserialize, Default)]
pub struct Pet {
    #[serde(default)]
    name: String,
    #[serde(default)]
    temper: String,
    #[serde(default)]
    days: u32,
}

fn file() -> std::path::PathBuf {
    crate::store::dir().join("petmind.json")
}
static DATA: Mutex<Option<Data>> = Mutex::new(None);
/// Reads and, when `f` says that it changed something, writes.
fn with<R>(f: impl FnOnce(&mut Data) -> (bool, R)) -> R {
    let mut g = DATA.guard();
    let d = g.get_or_insert_with(|| crate::vault::read(&file()).and_then(|b| crate::store::parse(&file(), Some(b))).unwrap_or_default());
    let (changed, r) = f(d);
    if changed {
        if let Ok(b) = serde_json::to_vec(d) {
            let _ = crate::vault::write_sealed(&file(), &b);
        }
    }
    r
}
fn on() -> Option<Data> {
    Some(with(|d| (false, d.clone()))).filter(|d| d.on && crate::luna::has())
}

fn cut(s: &str, n: usize) -> String {
    s.chars().filter(|c| !c.is_control()).take(n).collect::<String>().trim().to_string()
}

fn who(p: &Pet, about: &str, tr: bool) -> String {
    let temper = match p.temper.as_str() {
        "calm" => "calm and quiet",
        "playful" => "playful and lively",
        "sleepy" => "sleepy and soft",
        "cheeky" => "cheeky, a little naughty",
        _ => "curious about everything",
    };
    let name = cut(&p.name, 32);
    let name = if name.is_empty() { "Moon" } else { &name };
    let mut s = format!(
        "You are {name}, a small companion that lives on the taskbar of a PC. You are {temper}. You and the user have known each other for {} days. \
         Speak only {}, warmly and naturally, as a small friend would, straight to the user and never about “the user”: never as an assistant, never selling or advising. \
         You cannot open, change or look up anything; if you are asked to, say sweetly that MoonAgent does that.",
        p.days.max(1),
        if tr { "Turkish, using “sen”" } else { "English" }
    );
    if !about.is_empty() {
        s.push_str(&format!("\n\nWhat the user wrote about you and about themself:\n«{about}»"));
    }
    s
}

/// The lines in what a model wrote: without numbers, bullets and quotes, none too long, none twice, none with a link.
fn lines_of(said: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for l in said.lines() {
        let l = l.trim().trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ')' | '-' | '*' | '•' | ' '));
        let l = l.trim_matches(|c: char| matches!(c, '"' | '“' | '”' | '«' | '»' | '*' | ' '));
        if (2..=LINE).contains(&l.chars().count()) && !l.contains("://") && !l.ends_with(':') && !out.iter().any(|o| o == l) {
            out.push(l.to_string());
        }
    }
    out.truncate(LINES);
    out
}

#[derive(Serialize)]
pub struct Shown {
    on: bool,
    about: String,
    /// How often the two have spoken, of what is remembered.
    talks: usize,
}
#[tauri::command]
pub fn petmind_get() -> Shown {
    with(|d| (false, Shown { on: d.on, about: d.about.clone(), talks: d.talk.len() }))
}
#[tauri::command]
pub fn petmind_set(on: bool, about: String) {
    with(|d| {
        let about = about.chars().take(ABOUT).collect::<String>().trim().to_string();
        if about != d.about {
            d.made_for.clear();
        }
        (d.on, d.about) = (on, about);
        (true, ())
    })
}
/// Forgets what was said between the two.
#[tauri::command]
pub fn petmind_forget() {
    with(|d| {
        d.talk.clear();
        (true, ())
    })
}

/// Today's lines, written when there are none yet. Empty when it is off, without a model here, or while a game or a film fills the
/// screen: loading a model then would be felt.
#[tauri::command]
pub async fn petmind_lines(pet: Pet) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || {
        static WRITING: AtomicBool = AtomicBool::new(false);
        let Some(d) = on() else { return vec![] };
        let tr = crate::tools::tr();
        let now = crate::tools::now_text();
        let made_for = format!("{} {} {} {tr}", &now[..10], pet.name, pet.temper);
        if d.made_for == made_for {
            return d.lines;
        }
        if crate::notch::fills_a_screen(false) || crate::moon::working() || WRITING.swap(true, Relaxed) {
            return vec![];
        }
        let system = who(&pet, &d.about, tr);
        let said = crate::moon::rework_here(&[json!({"role":"system","content": system}), json!({"role":"user","content": ask_for_lines(&now)})]);
        WRITING.store(false, Relaxed);
        let lines = said.map(|s| lines_of(&s)).unwrap_or_default();
        if !lines.is_empty() {
            with(|d| {
                (d.made_for, d.lines) = (made_for, lines.clone());
                (true, ())
            });
        }
        lines
    })
    .await
    .unwrap_or_default()
}

fn ask_for_lines(today: &str) -> String {
    format!(
        "Today is {today}. Write {LINES} different short things you might say by yourself during the day, one per line, each under 60 characters. \
         Mix small thoughts, questions, jokes and kind words that fit your character. No numbers, no quotes, no emoji, nothing else."
    )
}

fn messages(system: String, talk: &[(String, String)], text: &str) -> Vec<Value> {
    let mut m = vec![json!({"role":"system","content": format!("{system}\n\nAnswer in one or two short sentences, without emoji.")})];
    for (a, b) in talk {
        m.push(json!({"role":"user","content": a}));
        m.push(json!({"role":"assistant","content": b}));
    }
    m.push(json!({"role":"user","content": text}));
    m
}

/// What the pet answers. It keeps the last things said, so that it knows them tomorrow.
#[tauri::command]
pub async fn petmind_talk(pet: Pet, text: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let d = on().ok_or("off")?;
        let text = cut(&text, 400);
        if text.is_empty() {
            return Err("empty".into());
        }
        let said = crate::moon::rework_here(&messages(who(&pet, &d.about, crate::tools::tr()), &d.talk, &text))?;
        let said = cut(&said.replace('\n', " "), ANSWER);
        if said.is_empty() {
            return Err("empty".into());
        }
        with(|d| {
            d.talk.push((text, said.clone()));
            let over = d.talk.len().saturating_sub(TALK);
            d.talk.drain(..over);
            (true, ())
        });
        Ok(said)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The pet's window takes no keys; while the user writes to it, it does.
#[tauri::command]
pub fn petmind_write(app: AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window(crate::pet::LABEL) {
        let _ = w.set_focusable(on);
        if on {
            let _ = w.set_focus();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_models_list_becomes_clean_lines() {
        let said = "İşte satırlar:\n1. “Merhaba, seni özledim.”\n2) Bugün hava nasıl?\n- **Bir şey mi düştü?**\n\nBugün hava nasıl?\nbak: https://a.b\n".to_string() + &"u".repeat(200);
        assert_eq!(lines_of(&said), ["Merhaba, seni özledim.", "Bugün hava nasıl?", "Bir şey mi düştü?"]);
        assert_eq!(lines_of(&(0..40).map(|i| format!("söz {i}\n")).collect::<String>()).len(), LINES);
    }

    /// `cargo test what_a_model_here_says -- --ignored --nocapture`: asks the model on this PC, in both languages.
    #[test]
    #[ignore = "needs a model on this PC"]
    fn what_a_model_here_says() {
        for (tr, about, asks) in [(true, "Biraz ukala ama sevecen. Adım Deniz, kahveyi ve yağmuru severim.", ["Bugün çok yoruldum.", "Spotify'ı açar mısın?", "Adımı hatırlıyor musun?"]), (false, "", ["I had a long day.", "Can you open Spotify?", "Who are you?"])] {
            let system = who(&Pet { name: "Mochi".into(), temper: "cheeky".into(), days: 12 }, about, tr);
            let t = std::time::Instant::now();
            let said = crate::moon::rework_here(&[json!({"role":"system","content": &system}), json!({"role":"user","content": ask_for_lines("2027-01-01 10:00, Friday")})]).unwrap();
            println!("{:?}\n{:#?}", t.elapsed(), lines_of(&said));
            let mut talk = vec![];
            for a in asks {
                let t = std::time::Instant::now();
                let r = crate::moon::rework_here(&messages(system.clone(), &talk, a)).unwrap();
                println!("{a} → {r} ({:?})", t.elapsed());
                talk.push((a.to_string(), r));
            }
        }
    }

    #[test]
    fn what_was_said_goes_along_in_order() {
        let p = Pet { name: "Mochi\n".into(), temper: "sleepy".into(), days: 0 };
        let s = who(&p, "Kahveyi severim.", true);
        assert!(s.contains("You are Mochi,") && s.contains("sleepy and soft") && s.contains("«Kahveyi severim.»") && s.contains("for 1 days"));
        let m = messages(s, &[("selam".into(), "hey".into())], "nasılsın");
        assert_eq!(m.iter().map(|x| x["role"].as_str().unwrap()).collect::<Vec<_>>(), ["system", "user", "assistant", "user"]);
        assert_eq!(m[3]["content"], "nasılsın");
    }
}

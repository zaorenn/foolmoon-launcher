//! What is meant, chosen from a short list by the model that is loaded anyway, with one letter and how sure it is of it. Said the way
//! people talk ("kulaklarım patladı, biraz alçalt"), a request misses the quick rules (intent.rs); asked this way it takes a tenth of
//! a second instead of a whole turn. Only when the model is sure, what is missing is there in the user's own words and it is a small
//! thing, it is done here, the way the quick rules do it, permissions and all. Anything else goes the long way, with the choice as a hint.

use crate::intent::{norm, num_word, Intent};
use crate::Lock;
use serde_json::{json, Value};
use std::sync::Mutex;

/// (how the long way calls it, what the model reads). An empty name: nothing to call. What can be done in two ways is two choices: asked
/// for "up", "down" or "mute" after the choice, a 4B answered "mute" to all three.
const OPTIONS: &[(&str, &str)] = &[
    ("open_app", "open or start a program or game"), ("close_app", "close a program"), ("open_url", "open a website"), ("search_web", "look something up on the internet"),
    ("media", "make the sound louder"), ("media", "make the sound quieter"), ("media", "set the volume to a number"), ("media", "mute the sound completely"),
    ("media", "hold, pause or stop what is playing"), ("media", "let what was paused play on"), ("media", "skip to the next song"), ("play_music", "play a song, artist or kind of music"), ("timer", "start a countdown"),
    ("alarm", "remind of something at a time, or an alarm"), ("note_add", "write down a note"), ("todo_add", "add to the to-do or shopping list"), ("find_files", "find a file on this PC"),
    ("delete_path", "delete files"), ("move_path", "move or rename files"), ("weather", "the weather"), ("send_message", "send somebody a message"),
    ("messages_recent", "read messages that came"), ("system_power", "shut down, restart, sleep or lock the PC"), ("dark_mode", "dark or light appearance"), ("window_layout", "arrange windows on the screen"),
    ("", "take a picture of the screen"), ("pc_slow", "find out why the PC is slow or hot"), ("", "open a settings page"), ("", "only talk, a question to answer, more than one thing, or nothing here fits"),
];
const LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghij";
/// On 96 sentences in Turkish, English and both, no small thing chosen with at least this much was the wrong one, with any of four models.
const SURE: f64 = 0.9;
const MOST: usize = 160;

/// What was chosen last, and for which words: the long way is told.
static LAST: Mutex<Option<(String, &'static str)>> = Mutex::new(None);

/// The tool chosen for these words, when they went the long way.
pub fn chosen(text: &str) -> Option<String> {
    LAST.guard().as_ref().filter(|(t, _)| t == text).map(|(_, k)| k.to_string())
}

/// The letter with the greatest part of the probability, from the reply's first token.
fn read(reply: &Value) -> Option<(usize, f64)> {
    let mut p = vec![0f64; OPTIONS.len()];
    for t in reply["choices"][0]["logprobs"]["content"][0]["top_logprobs"].as_array()? {
        let (word, lp) = (t["token"].as_str().unwrap_or("").trim(), t["logprob"].as_f64().unwrap_or(f64::NEG_INFINITY));
        if let ([b], true) = (word.as_bytes(), word.len() == 1) {
            if let Some(x) = LETTERS.iter().position(|l| l == b).and_then(|i| p.get_mut(i)) {
                *x += lp.exp();
            }
        }
    }
    let all: f64 = p.iter().sum();
    let (i, best) = p.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1))?;
    (all > 0.0).then(|| (i, best / all))
}

/// A choice that says all there is to say.
fn plain(what: &str) -> Option<Intent> {
    Some(Intent::Media(match what {
        "make the sound louder" => "volume-up",
        "make the sound quieter" => "volume-down",
        "mute the sound completely" => "mute",
        "hold, pause or stop what is playing" => "pause",
        "let what was paused play on" => "play",
        "skip to the next song" => "next",
        _ => return None,
    }))
}
/// What a small thing needs, as a JSON schema; None: not a small thing.
fn needs(kind: &str) -> Option<Value> {
    let s = json!({"type": "string"});
    let n = json!({"type": "integer"});
    let (props, req): (Value, &[&str]) = match kind {
        "open_app" => (json!({"name": s}), &["name"]),
        "media" => (json!({"percent": n}), &["percent"]),
        "play_music" => (json!({"query": s}), &["query"]),
        "timer" => (json!({"hours": n, "minutes": n, "seconds": n}), &["hours", "minutes", "seconds"]),
        "note_add" | "todo_add" => (json!({"text": s}), &["text"]),
        "weather" => (json!({"city": s, "day": {"enum": ["today", "tomorrow", "other"]}}), &["city", "day"]),
        "dark_mode" => (json!({"mode": {"enum": ["dark", "light"]}}), &["mode"]),
        _ => return None,
    };
    Some(json!({"type": "object", "properties": props, "required": req, "additionalProperties": false}))
}

/// Is every word of `part` the user's own, give or take an ending?
pub(crate) fn theirs(part: &str, text: &str) -> bool {
    let words = |s: &str| norm(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let said = words(text);
    let mine = words(part);
    let stem = |w: &str| w.chars().take((w.chars().count().max(4) - 1).min(5)).collect::<String>();
    !mine.is_empty() && mine.iter().all(|w| said.iter().any(|s| s == w || (w.chars().count() > 3 && s.starts_with(&stem(w)))))
}
/// Was this number said, in digits or in words?
fn counted(n: u64, text: &str) -> bool {
    norm(text).split(|c: char| !c.is_alphanumeric()).any(|w| w.parse::<u64>().ok().or_else(|| num_word(w).map(|x| x as u64)) == Some(n) || w.trim_end_matches(|c: char| c.is_alphabetic()).parse::<u64>() == Ok(n))
}

/// The quick thing these arguments make of a choice, when nothing in them is the model's own idea.
fn deed(kind: &str, a: &Value, text: &str) -> Option<Intent> {
    let s = |k: &str| a[k].as_str().unwrap_or("").trim().to_string();
    let own = |k: &str| Some(s(k)).filter(|v| theirs(v, text));
    Some(match kind {
        "open_app" => Intent::OpenApp(vec![own("name")?]),
        "media" => Intent::Volume(a["percent"].as_u64().filter(|p| *p <= 100 && counted(*p, text))? as u32),
        // (a whole sentence is no name of a song)
        "play_music" => Intent::ToolWith("play_music", vec![("query", own("query").filter(|q| q.split_whitespace().count() <= 4 && norm(q) != norm(text))?)]),
        "timer" => {
            let part = |k: &str, by: u64| a[k].as_u64().filter(|n| *n == 0 || (*n < 1000 && counted(*n, text))).map(|n| n * by);
            let secs = part("hours", 3600)? + part("minutes", 60)? + part("seconds", 1)?;
            Intent::Timer { secs: Some(secs).filter(|s| *s > 0)?, label: String::new() }
        }
        "note_add" => Intent::Note(own("text")?),
        "todo_add" => Intent::Todo(own("text")?),
        "weather" => Intent::Weather { place: if s("city").is_empty() { String::new() } else { own("city")? }, tomorrow: match s("day").as_str() { "today" => false, "tomorrow" => true, _ => return None } },
        "dark_mode" => Intent::ToolWith("dark_mode", vec![("mode", s("mode"))]),
        _ => return None,
    })
}

fn system() -> String {
    let list: Vec<String> = OPTIONS.iter().enumerate().map(|(i, (n, d))| format!("{}. {}{d}", LETTERS[i] as char, if n.is_empty() { String::new() } else { format!("{n}: ") })).collect();
    format!("The user talks to a PC assistant in Turkish, English or a mix of both. Pick the one action that does what is asked. Answer with its letter only.\n{}", list.join("\n"))
}

/// `ask` sends a request to the model and brings its reply.
fn choose(text: &str, ask: &dyn Fn(Value) -> Option<Value>) -> Option<Intent> {
    let said = |system: &str| json!([{"role": "system", "content": system}, {"role": "user", "content": text}]);
    let letters = std::str::from_utf8(&LETTERS[..OPTIONS.len()]).unwrap_or_default();
    let r = ask(json!({"messages": said(&system()), "max_tokens": 1, "temperature": 0, "logprobs": true, "top_logprobs": 20, "chat_template_kwargs": {"enable_thinking": false}, "grammar": format!("root ::= [{letters}]")}))?;
    let (i, p) = read(&r)?;
    let (kind, what) = OPTIONS[i];
    if p < SURE || kind.is_empty() {
        return None;
    }
    *LAST.guard() = Some((text.to_string(), kind));
    if let Some(i) = plain(what) {
        return Some(i);
    }
    let schema = needs(kind)?;
    let fill = format!("Fill in the fields of \"{what}\" from what the user says. Use the user's own words, names without Turkish endings; leave a text empty and a number 0 when it was not said. {}JSON only.", if schema.to_string().contains("integer") { "A number said in words is written in digits (yedi is 7, forty is 40). " } else { "" });
    // (what comes back broken is asked for once more)
    let args = (0..2).find_map(|_| {
        let r = ask(json!({"messages": said(&fill), "max_tokens": 120, "temperature": 0, "chat_template_kwargs": {"enable_thinking": false}, "response_format": {"type": "json_schema", "json_schema": {"name": "a", "schema": schema}}}))?;
        serde_json::from_str::<Value>(r["choices"][0]["message"]["content"].as_str()?).ok().filter(Value::is_object)
    })?;
    deed(kind, &args, text)
}

/// Done on the spot with the choice of the model that is loaded; None: it goes the long way.
pub fn quick(text: &str) -> Option<(String, Result<String, String>)> {
    LAST.guard().take();
    let text = text.trim();
    if text.chars().count() > MOST || text.contains('\n') || crate::tools::site::open_now().is_some() || crate::live::sees() {
        return None;
    }
    let (base, model) = crate::moon::chosen_here()?;
    let i = choose(text, &|mut body| {
        body["model"] = json!(model);
        crate::moon::ask_plainly(&base, &body)
    })?;
    crate::intent::act_on(i, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `kind`: a tool, or the words of a choice.
    fn letter(kind: &str, p: f64) -> Value {
        let i = OPTIONS.iter().position(|o| o.0 == kind || o.1 == kind).unwrap();
        json!({"choices": [{"logprobs": {"content": [{"top_logprobs": [{"token": (LETTERS[i] as char).to_string(), "logprob": p.ln()}, {"token": (LETTERS[OPTIONS.len() - 1] as char).to_string(), "logprob": (1.0 - p).ln()}]}]}}]})
    }
    fn says(kind: &'static str, p: f64, args: &'static str) -> impl Fn(Value) -> Option<Value> {
        move |b| Some(if b["logprobs"] == true { letter(kind, p) } else { json!({"choices": [{"message": {"content": args}}]}) })
    }

    #[test]
    fn a_sure_choice_with_the_users_own_words_is_done() {
        assert_eq!(choose("çok loud oldu, biraz kıs", &says("make the sound quieter", 0.97, "{}")), Some(Intent::Media("volume-down")));
        assert_eq!(choose("pasta yedi minute'ta pişecek, count down yap", &says("timer", 0.99, r#"{"hours":0,"minutes":7,"seconds":0}"#)), Some(Intent::Timer { secs: 420, label: String::new() }));
        assert_eq!(choose("canım Sezen Aksu çekti", &says("play_music", 0.95, r#"{"query":"Sezen Aksu"}"#)), Some(Intent::ToolWith("play_music", vec![("query", "Sezen Aksu".into())])));
    }

    #[test]
    fn what_is_unsure_made_up_or_no_small_thing_goes_the_long_way() {
        // not sure
        assert_eq!(choose("biraz kıs", &says("make the sound quieter", 0.8, "{}")), None);
        assert_eq!(chosen("biraz kıs"), None);
        // a number and a name nobody said
        assert_eq!(choose("sesi ayarla", &says("set the volume to a number", 0.99, r#"{"percent":40}"#)), None);
        assert_eq!(choose("ses kırk olsun", &says("set the volume to a number", 0.99, r#"{"percent":40}"#)), Some(Intent::Volume(40)));
        assert_eq!(choose("put on something to listen to while I study", &says("play_music", 0.99, r#"{"query":"put on something to listen to while I study"}"#)), None);
        assert_eq!(choose("bir şeyler çal", &says("play_music", 0.99, r#"{"query":"Tarkan"}"#)), None);
        // never done here, whatever the model says; the long way, which asks first, hears of it
        assert_eq!(choose("eski kurulumlardan kurtul", &says("delete_path", 1.0, r#"{"path":"C:\\"}"#)), None);
        assert_eq!(chosen("eski kurulumlardan kurtul").as_deref(), Some("delete_path"));
        for k in ["close_app", "delete_path", "move_path", "send_message", "system_power"] {
            assert!(needs(k).is_none(), "{k}");
        }
        // broken twice
        assert_eq!(choose("Photoshop'u getir", &says("open_app", 0.99, "{")), None);
    }

    #[test]
    fn the_hints_are_tools_there_are() {
        let all = crate::tools::schema();
        let names: Vec<&str> = all.as_array().unwrap().iter().filter_map(|t| t["function"]["name"].as_str()).collect();
        for (k, _) in OPTIONS.iter().filter(|o| !o.0.is_empty()) {
            assert!(names.contains(k), "{k}");
        }
        assert!(OPTIONS.len() <= LETTERS.len());
    }

    /// FM_SAYS: a file with a tool, what the deed has to hold and a sentence on each line, with tabs between; FM_MODEL runs in the trial's own folder. What is done on the spot, what
    /// of it is wrong, and how long it takes.
    #[test]
    #[ignore]
    fn a_real_model_chooses() {
        let id = std::env::var("FM_MODEL").unwrap();
        let mut s = crate::settings::stored();
        (s.moon_provider, s.moon_model) = (crate::engine::provider().unwrap().kind, id.clone());
        s.engine_fast = std::env::var_os("FM_FAST").is_some();
        s.models_dir = std::env::var("FM_MODELS").unwrap_or_default();
        crate::settings::put(s);
        crate::engine::ensure(&id).unwrap();
        let t = std::time::Instant::now();
        assert_eq!(crate::moon::chosen_here(), Some((crate::engine::BASE.to_string(), id.clone())));
        println!("found in {} ms", t.elapsed().as_millis());
        let (mut done, mut wrong, mut all, mut took) = (0, 0, 0, Vec::new());
        for l in std::fs::read_to_string(std::env::var("FM_SAYS").unwrap()).unwrap().lines() {
            let [want, holds, text] = l.split('\t').collect::<Vec<_>>()[..] else { continue };
            let t = std::time::Instant::now();
            LAST.guard().take();
            let i = choose(text, &|mut b| {
                b["model"] = json!(id);
                crate::moon::ask_plainly(crate::engine::BASE, &b)
            });
            took.push(t.elapsed().as_millis());
            all += 1;
            let kind = chosen(text);
            let ok = kind.as_deref() == Some(want) && norm(&format!("{i:?}")).contains(holds);
            if i.is_some() {
                done += 1;
                wrong += usize::from(!ok);
            }
            println!("{}\t{want}\t{kind:?}\t{i:?}\t{text}", if i.is_some() && !ok { "WRONG" } else if i.is_some() { "done" } else { "long" });
        }
        took.sort_unstable();
        println!("{done}/{all} done on the spot, {wrong} wrong, median {} ms, longest {} ms", took[took.len() / 2], took.last().unwrap());
        crate::engine::stop();
    }
}

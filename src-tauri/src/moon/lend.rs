//! The model MoonAgent thinks with, lent to MoonBrowser's own agent over a pipe (foolmoon_core::pipe: this user's programs only, on this
//! PC). The browser sends words and gets words back; it never sees a key or an address, and it is told whether the model is in the house,
//! so that a page is not sent out of it unawares. Nothing here can run a tool.
//!
//! One line of JSON each way: `{"do":"who"}`, `{"do":"think","messages":[…],"here":bool}` → `{"id":n}`, `{"do":"get","id":n}` until it is
//! done. A model takes its time and a pipe does not wait for it: so it is asked for again and again.

use super::*;
use std::time::Instant;

pub const PIPE: &str = r"\\.\pipe\FoolMoon.Launcher.Mind";
/// Thoughts at once, how long one that nobody fetched is kept, and how much may be sent for one.
const HANDS: usize = 2;
const KEPT: Duration = Duration::from_secs(120);
const MOST: usize = 200_000;

enum Thought {
    Busy,
    Done(Result<String, String>, Instant),
}
static THOUGHTS: Mutex<Option<HashMap<u64, Thought>>> = Mutex::new(None);
static NEXT: AtomicU64 = AtomicU64::new(1);

/// What was sent as messages, or None when it is anything else than words between two.
fn messages(v: &Value) -> Option<Vec<Value>> {
    let list = v.as_array().filter(|l| !l.is_empty() && l.len() <= 64)?;
    let mut n = 0;
    let out = list
        .iter()
        .map(|m| {
            let (role, text) = (m["role"].as_str()?, m["content"].as_str()?);
            n += text.len();
            matches!(role, "system" | "user" | "assistant").then(|| json!({ "role": role, "content": text }))
        })
        .collect::<Option<Vec<_>>>()?;
    (n <= MOST).then_some(out)
}

fn think(messages: Vec<Value>, here: bool) -> Result<String, String> {
    let providers = whole_list(detect());
    let (base, model) = pick(&providers).ok_or_else(|| none_reason(&providers))?;
    // the browser was told the model is in the house; another one was chosen since
    if here && crate::servers::hosted(&base) {
        return Err(crate::tools::t("Seçili model artık bu bilgisayarda değil. Yeniden dene.", "The model in use is no longer on this PC. Try again."));
    }
    let own = base == crate::engine::BASE;
    if own {
        crate::engine::ensure(&model)?;
    }
    let r = complete_plain(&base, &model, &messages, false);
    if own {
        crate::engine::touch();
    }
    r
}

fn answer(line: &str, think: fn(Vec<Value>, bool) -> Result<String, String>) -> Value {
    let v: Value = serde_json::from_str(line).unwrap_or(Value::Null);
    let id = v["id"].as_u64().unwrap_or(0);
    let mut g = THOUGHTS.guard();
    let all = g.get_or_insert_with(HashMap::new);
    all.retain(|_, t| !matches!(t, Thought::Done(_, at) if at.elapsed() > KEPT));
    match v["do"].as_str() {
        Some("think") => {
            let Some(said) = messages(&v["messages"]) else { return json!({ "error": "not messages" }) };
            if all.values().filter(|t| matches!(t, Thought::Busy)).count() >= HANDS {
                return json!({ "error": crate::tools::t("Model şu an meşgul. Birazdan yeniden dene.", "The model is busy. Try again in a moment.") });
            }
            let (id, here) = (NEXT.fetch_add(1, Ordering::Relaxed), v["here"] == true);
            all.insert(id, Thought::Busy);
            let ran = std::thread::Builder::new().name("moon-lend".into()).spawn(move || {
                let r = std::panic::catch_unwind(|| think(said, here)).unwrap_or_else(|_| Err("the model could not be asked".into()));
                THOUGHTS.guard().get_or_insert_with(HashMap::new).insert(id, Thought::Done(r, Instant::now()));
            });
            if ran.is_err() {
                all.remove(&id);
                return json!({ "error": "no thread" });
            }
            json!({ "id": id })
        }
        Some("get") => match all.get(&id) {
            Some(Thought::Busy) => json!({ "done": false }),
            Some(Thought::Done(..)) => match all.remove(&id) {
                Some(Thought::Done(Ok(t), _)) => json!({ "done": true, "text": t }),
                Some(Thought::Done(Err(e), _)) => json!({ "done": true, "error": e }),
                _ => json!({ "error": "unknown" }),
            },
            None => json!({ "error": "unknown" }),
        },
        _ => json!({ "error": "unknown" }),
    }
}

fn who() -> Value {
    let providers = detect();
    let m = pick(&providers);
    json!({
        "ready": m.is_some(),
        "name": m.as_ref().map(|m| m.1.clone()).unwrap_or_default(),
        "here": m.as_ref().is_none_or(|m| !crate::servers::hosted(&m.0)),
        "why": if m.is_none() { none_reason(&providers) } else { String::new() },
        "luna": crate::luna::has(),
    })
}

static SERVER: Mutex<Option<foolmoon_core::pipe::Server>> = Mutex::new(None);
/// Starts answering (threads that sleep in Windows until the browser asks).
pub fn serve() {
    let reply = |line: &str| if line.trim() == r#"{"do":"who"}"# { who() } else { answer(line, think) }.to_string();
    match foolmoon_core::pipe::serve(PIPE, 2, reply) {
        Ok(s) => *SERVER.guard() = Some(s),
        Err(e) => crate::logs::write("foolmoon", &format!("the model is not lent to MoonBrowser: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_words_are_taken() {
        assert_eq!(messages(&json!([{"role": "user", "content": "a", "tool_calls": [1]}])), Some(vec![json!({"role": "user", "content": "a"})]));
        for v in [json!([]), json!("a"), json!([{"role": "tool", "content": "a"}]), json!([{"role": "user", "content": [{"type": "image_url"}]}]), json!([{"role": "user", "content": "a".repeat(MOST + 1)}])] {
            assert_eq!(messages(&v), None);
        }
    }

    #[test]
    fn a_thought_is_fetched_once_it_is_done_and_only_once() {
        let echo: fn(Vec<Value>, bool) -> Result<String, String> = |m, here| if here { Ok(m[0]["content"].as_str().unwrap_or("").to_uppercase()) } else { Err("out".into()) };
        let ask = |v: Value| answer(&v.to_string(), echo);
        let fetch = |id: &Value| {
            for _ in 0..200 {
                let v = ask(json!({"do": "get", "id": id}));
                if v["done"] == true {
                    return v;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            panic!("never done");
        };
        let a = ask(json!({"do": "think", "here": true, "messages": [{"role": "user", "content": "ay"}]}));
        assert_eq!(fetch(&a["id"])["text"], "AY");
        assert_eq!(ask(json!({"do": "get", "id": a["id"]}))["error"], "unknown");
        let b = ask(json!({"do": "think", "messages": [{"role": "user", "content": "ay"}]}));
        assert_eq!(fetch(&b["id"])["error"], "out");
        for v in ["", "null", "{}", r#"{"do":"run"}"#, r#"{"do":"think"}"#] {
            assert!(answer(v, echo)["error"].is_string(), "{v}");
        }
    }
}

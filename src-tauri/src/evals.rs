//! How well MoonAgent understands what people say: a set of everyday commands (evals/agent.jsonl,
//! mostly Turkish) and what each should lead to.
//!
//! Two kinds of case. "quick" ones are done without a model (intent.rs) and are checked by
//! `cargo test` on every build, so they cannot quietly break. The rest name the tool the model
//! should reach for, and the arguments that matter; those are scored against a real model with
//!
//! ```text
//! FoolMoon.exe --eval evals\agent.jsonl [--model qwen3-8b] [--out report.json] [--min 0.8]
//! ```
//!
//! which sends each one with MoonAgent's real instructions and tools, looks at the first tool
//! calls the model makes, and runs none of them. It writes a JSON report and a short summary.

use serde_json::{json, Value};
use std::time::Instant;

#[derive(Debug, Clone)]
pub struct Case {
    pub id: String,
    pub say: String,
    pub quick: Option<String>,
    /// Tools any one of which is right; `None` in the list means "no tool" is right too. An empty
    /// list with `quick` unset means no tool at all is expected.
    pub tools: Vec<Option<String>>,
    pub args: Vec<(String, String)>,
    pub never: Vec<String>,
}

pub fn parse(text: &str) -> Result<Vec<Case>, String> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()) {
        let v: Value = serde_json::from_str(line).map_err(|e| format!("line {}: {e}", i + 1))?;
        let str_of = |k: &str| v[k].as_str().map(str::to_string);
        let id = str_of("id").ok_or(format!("line {}: no id", i + 1))?;
        let say = str_of("say").ok_or(format!("{id}: nothing to say"))?;
        let tools = match &v["tool"] {
            Value::String(s) => vec![Some(s.clone())],
            Value::Array(a) => a.iter().map(|t| t.as_str().map(str::to_string)).collect(),
            _ => Vec::new(),
        };
        let args = v["args"].as_object().map(|o| o.iter().map(|(k, x)| (k.clone(), x.as_str().unwrap_or_default().to_string())).collect()).unwrap_or_default();
        let never = v["never"].as_array().map(|a| a.iter().filter_map(|t| t.as_str().map(str::to_string)).collect()).unwrap_or_default();
        out.push(Case { id, say, quick: str_of("quick"), tools, args, never });
    }
    Ok(out)
}

/// What the quick path makes of a sentence, as the dataset names it; None when it goes to the model.
pub fn quick_label(text: &str) -> Option<&'static str> {
    use crate::intent::Intent;
    if crate::undo::is_request(text) {
        return Some("undo");
    }
    Some(match crate::intent::parse(text)? {
        Intent::Timer { .. } => "timer",
        Intent::Alarm { .. } => "alarm",
        Intent::ListTimers => "list",
        Intent::Cancel { .. } => "cancel",
        Intent::Note(_) => "note",
        Intent::Style(_) => "style",
        Intent::Todo(_) => "todo",
        Intent::Reply(_) => "reply",
        Intent::Media(a) => a,
        Intent::Volume(_) => "set-volume",
        Intent::OpenUrl(_) => "open_url",
        Intent::OpenApp(_) => "open_app",
        Intent::Settings(_) => "open_settings",
        Intent::NowPlaying => "now",
        Intent::PageNow => "page",
        Intent::Tool(name, _) => name,
        Intent::Own(_) => "own",
        Intent::Clock(_) => "clock",
        Intent::Battery => "battery",
        Intent::Device(..) => "device",
        Intent::Day => "day",
        Intent::Hush { .. } => "hush",
        Intent::Desk { .. } => "desk",
        Intent::Friend(_) => "friend",
        Intent::Awake(_) => "awake",
        Intent::Wait(_) => "wait",
        Intent::Waits => "waits",
        Intent::Code { .. } => "code",
        Intent::Weather { .. } => "weather",
        Intent::Calc { .. } => "calc",
        Intent::CloseApp(_) => "close_app",
        Intent::ToolWith(name, _) | Intent::Plain(name, _) => name,
        Intent::WinSettings(_) => "win_settings",
        Intent::Keys(_) => "keys",
        Intent::Convert { .. } => "convert",
        Intent::TimeIn { .. } => "clock",
        Intent::PcStat(_) => "pc_stat",
        Intent::Coin | Intent::Dice(_) | Intent::Pick(..) => "chance",
        Intent::Folder(_) => "open_path",
        Intent::LastDownload(_) => "last_download",
        Intent::DateOn(_) => "clock",
        Intent::Stopwatch(_) => "stopwatch",
        Intent::Directions(_) => "directions",
        Intent::Nearby(_) => "nearby",
        Intent::OpenVideo { .. } | Intent::Grab(_) => "download_media",
    })
}

fn arg_matches(want: &str, got: &Value) -> bool {
    let got = match got {
        Value::String(s) => s.clone(),
        Value::Null => return false,
        other => other.to_string(),
    };
    let fold = |s: &str| crate::text::fold(s);
    match want.strip_prefix('~') {
        Some(alts) => alts.split('|').any(|a| fold(&got).contains(&fold(a))),
        None => fold(&got) == fold(want),
    }
}

/// Did the model do the right thing? `calls` are the tools it called first, with arguments.
pub fn score(c: &Case, calls: &[(String, Value)]) -> Result<(), String> {
    if let Some(bad) = calls.iter().find(|(n, _)| c.never.contains(n)) {
        return Err(format!("called {} (must not)", bad.0));
    }
    if c.tools.is_empty() {
        return match calls.first() {
            None => Ok(()),
            Some((n, _)) => Err(format!("called {n}, expected an answer with no tool")),
        };
    }
    if calls.is_empty() {
        return if c.tools.contains(&None) { Ok(()) } else { Err(format!("no tool called, expected {}", names(c))) };
    }
    let right: Vec<&(String, Value)> = calls.iter().filter(|(n, _)| c.tools.iter().flatten().any(|t| t == n)).collect();
    if right.is_empty() {
        return Err(format!("called {}, expected {}", calls.iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", "), names(c)));
    }
    // the arguments are checked on whichever right call has them (alternatives name them differently)
    for (k, want) in &c.args {
        let has_key = right.iter().any(|(_, a)| !a[k].is_null());
        if has_key && !right.iter().any(|(_, a)| arg_matches(want, &a[k])) {
            let got = right.iter().map(|(_, a)| a[k].to_string()).collect::<Vec<_>>().join(" / ");
            return Err(format!("{k} = {got}, expected {want}"));
        }
        if !has_key && right.len() == 1 && c.tools.len() == 1 {
            return Err(format!("{k} missing, expected {want}"));
        }
    }
    Ok(())
}

fn names(c: &Case) -> String {
    c.tools.iter().map(|t| t.as_deref().unwrap_or("no tool")).collect::<Vec<_>>().join(" or ")
}

fn arg(name: &str) -> Option<String> {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if let Some(v) = a.strip_prefix(&format!("{name}=")) {
            return Some(v.to_string());
        }
        if a == name {
            return args.next();
        }
    }
    None
}

/// `--eval <file>`: runs the set and returns the exit code; None when the flag is not there.
pub fn from_args() -> Option<i32> {
    let file = arg("--eval")?;
    Some(match run(&file, arg("--model").as_deref(), arg("--out"), arg("--min").and_then(|m| m.parse().ok()).unwrap_or(0.0)) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("eval: {e}");
            2
        }
    })
}

fn run(file: &str, model: Option<&str>, out: Option<String>, min: f64) -> Result<i32, String> {
    let cases = parse(&std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?)?;
    let picked = if cases.iter().any(|c| c.quick.is_none()) { crate::moon::eval_model(model) } else { None };
    let mut rows = Vec::new();
    let (mut quick_bad, mut model_ok, mut model_n) = (0, 0, 0);
    for c in &cases {
        let t0 = Instant::now();
        let (ok, why, calls, said) = if let Some(want) = &c.quick {
            let got = quick_label(&c.say);
            let ok = got == Some(want.as_str());
            quick_bad += usize::from(!ok);
            (ok, if ok { String::new() } else { format!("quick path gave {got:?}, expected {want}") }, Vec::new(), String::new())
        } else if let Some((base, m)) = &picked {
            model_n += 1;
            match crate::moon::eval_turn(base, m, &c.say) {
                Ok((said, calls)) => {
                    let r = score(c, &calls);
                    model_ok += usize::from(r.is_ok());
                    (r.is_ok(), r.err().unwrap_or_default(), calls, said)
                }
                Err(e) => (false, format!("model error: {e}"), Vec::new(), String::new()),
            }
        } else {
            (false, "skipped: no model is running".into(), Vec::new(), String::new())
        };
        // what the model said instead tells a refusal or a question apart from a miss
        let why = if ok || said.trim().is_empty() { why } else { format!("{why}; said: {}", said.trim().replace('\n', " ").chars().take(160).collect::<String>()) };
        println!("{} {:<18} {}{}", if ok { "ok  " } else { "FAIL" }, c.id, c.say, if why.is_empty() { String::new() } else { format!("  — {why}") });
        rows.push(json!({"id": c.id, "say": c.say, "ok": ok, "why": why, "said": said, "ms": t0.elapsed().as_millis() as u64,
            "calls": calls.iter().map(|(n, a)| json!({"tool": n, "args": a})).collect::<Vec<_>>()}));
    }
    let rate = if model_n > 0 { model_ok as f64 / model_n as f64 } else { 1.0 };
    let summary = format!(
        "quick path: {}/{} right\nmodel{}: {model_ok}/{model_n} right ({:.0}%)",
        cases.iter().filter(|c| c.quick.is_some()).count() - quick_bad,
        cases.iter().filter(|c| c.quick.is_some()).count(),
        picked.as_ref().map(|(b, m)| format!(" ({m} at {b})")).unwrap_or_else(|| " (none running)".into()),
        rate * 100.0
    );
    println!("\n{summary}");
    let out = out.unwrap_or_else(|| format!("{}.report.json", file.trim_end_matches(".jsonl")));
    let report = json!({"model": picked.map(|(_, m)| m), "summary": summary, "rate": rate, "cases": rows});
    std::fs::write(&out, serde_json::to_string_pretty(&report).unwrap_or_default()).map_err(|e| format!("{out}: {e}"))?;
    Ok(if quick_bad > 0 || rate < min { 1 } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SET: &str = include_str!("../../evals/agent.jsonl");

    fn case(line: &str) -> Case {
        parse(line).unwrap().remove(0)
    }

    #[test]
    fn every_quick_case_is_done_without_a_model() {
        let cases = parse(SET).unwrap();
        assert!(cases.len() >= 100, "the set keeps at least a hundred commands ({})", cases.len());
        let bad: Vec<String> = cases.iter().filter_map(|c| c.quick.as_ref().filter(|q| quick_label(&c.say) != Some(q.as_str())).map(|q| format!("{}: \"{}\" gave {:?}, expected {q}", c.id, c.say, quick_label(&c.say)))).collect();
        assert!(bad.is_empty(), "{}", bad.join("\n"));
        // and a case meant for the model must really reach it
        let stolen: Vec<String> = cases.iter().filter(|c| c.quick.is_none()).filter_map(|c| quick_label(&c.say).map(|q| format!("{}: \"{}\" is taken by the quick path as {q}", c.id, c.say))).collect();
        assert!(stolen.is_empty(), "{}", stolen.join("\n"));
    }

    #[test]
    fn the_set_names_real_tools_and_arguments() {
        let schema = crate::tools::schema();
        let tools: std::collections::HashMap<String, Value> = schema.as_array().unwrap().iter().map(|t| (t["function"]["name"].as_str().unwrap_or_default().to_string(), t["function"]["parameters"]["properties"].clone())).collect();
        let mut ids = std::collections::HashSet::new();
        for c in parse(SET).unwrap() {
            assert!(ids.insert(c.id.clone()), "{} appears twice", c.id);
            for t in c.tools.iter().flatten().chain(&c.never) {
                assert!(tools.contains_key(t), "{}: there is no tool {t}", c.id);
            }
            for (k, _) in &c.args {
                assert!(c.tools.iter().flatten().any(|t| !tools[t][k].is_null()), "{}: none of its tools takes {k}", c.id);
            }
        }
    }

    /// What is made of every line of a file without a model, to see what is left for one: FOOLMOON_ASKS is the file, FOOLMOON_OUT where it goes.
    #[test]
    #[ignore]
    fn what_is_done_without_a_model() {
        let asks = std::fs::read_to_string(std::env::var("FOOLMOON_ASKS").unwrap()).unwrap();
        let out: Vec<String> = asks.lines().filter(|l| !l.trim().is_empty()).map(|l| {
            let quick = if crate::undo::is_request(l) { Some("undo".to_string()) } else { crate::intent::parse(l).map(|i| format!("{i:?}")) };
            json!({"say": l, "quick": quick}).to_string()
        }).collect();
        std::fs::write(std::env::var("FOOLMOON_OUT").unwrap(), out.join("\n")).unwrap();
    }

    #[test]
    fn scoring() {
        let music = case(r#"{"id":"m","say":"Tarkan çal","tool":"play_music","args":{"query":"~tarkan"},"never":["youtube_play"]}"#);
        assert!(score(&music, &[("play_music".into(), json!({"query": "TARKAN şımarık"}))]).is_ok());
        assert!(score(&music, &[("play_music".into(), json!({"query": "lofi"}))]).unwrap_err().contains("query"));
        assert!(score(&music, &[("play_music".into(), json!({}))]).unwrap_err().contains("missing"));
        assert!(score(&music, &[("youtube_play".into(), json!({"query": "tarkan"}))]).unwrap_err().contains("must not"));
        assert!(score(&music, &[]).unwrap_err().contains("no tool"));
        assert!(score(&music, &[("web_search".into(), json!({}))]).unwrap_err().contains("expected play_music"));

        let either = case(r#"{"id":"e","say":"x","tool":["youtube_play","open_url"],"args":{"query":"~kedi|cat"}}"#);
        assert!(score(&either, &[("open_url".into(), json!({"url": "https://youtube.com/results?search_query=kedi"}))]).is_ok(), "an alternative without that argument is fine");
        assert!(score(&either, &[("youtube_play".into(), json!({"query": "cat videos"}))]).is_ok());

        let chat = case(r#"{"id":"c","say":"merhaba","tool":null}"#);
        assert!(score(&chat, &[]).is_ok());
        assert!(score(&chat, &[("play_music".into(), json!({}))]).is_err());

        let maybe = case(r#"{"id":"s","say":"x","tool":["open_settings",null],"args":{"page":"keys"}}"#);
        assert!(score(&maybe, &[]).is_ok());
        assert!(score(&maybe, &[("open_settings".into(), json!({"page": "keys"}))]).is_ok());
        assert!(score(&maybe, &[("open_settings".into(), json!({"page": "look"}))]).is_err());
    }
}

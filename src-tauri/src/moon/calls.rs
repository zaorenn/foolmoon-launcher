//! Reading what the model asked for: tool calls in the API’s form or written into the text, and
//! which tools a request needs.

use super::*;

/// A tool call as a short line for the note above: its name and arguments, cut to a sentence.
pub(super) fn call_text(name: &str, args: &Value) -> String {
    let a = args.to_string();
    let a: String = if a.chars().count() > 160 { a.chars().take(159).collect::<String>() + "…" } else { a };
    format!("{name} {a}")
}

#[derive(Default, Clone)]
pub(super) struct Call {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) args: String,
}

/// Where a piece of streamed reply goes: said, thought, or a tool call written out as text.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Lane {
    Say,
    Think,
    Call,
}

/// Sends what is in `pending` down the right lane, switching on inline <think>…</think> blocks
/// (Qwen, DeepSeek) and <tool_call>…</tool_call> written as text. A possible tag cut in half
/// stays in `pending` for the next chunk. The end of a written call is marked by an empty
/// `Lane::Call` piece.
pub(super) fn route(pending: &mut String, lane: &mut Lane, out: &mut impl FnMut(Lane, &str)) {
    const OPEN: [(&str, Lane); 2] = [("<think>", Lane::Think), ("<tool_call>", Lane::Call)];
    loop {
        let hit = match *lane {
            Lane::Say => OPEN.iter().filter_map(|&(t, l)| pending.find(t).map(|i| (i, t, l))).min_by_key(|h| h.0),
            Lane::Think => pending.find("</think>").map(|i| (i, "</think>", Lane::Say)),
            Lane::Call => pending.find("</tool_call>").map(|i| (i, "</tool_call>", Lane::Say)),
        };
        if let Some((i, tag, next)) = hit {
            if i > 0 {
                out(*lane, &pending[..i]);
            }
            if *lane == Lane::Call {
                out(Lane::Call, "");
            }
            *pending = pending[i + tag.len()..].to_string();
            *lane = next;
            continue;
        }
        let tags: &[&str] = match *lane {
            Lane::Say => &["<think>", "<tool_call>"],
            Lane::Think => &["</think>"],
            Lane::Call => &["</tool_call>"],
        };
        let keep = tags.iter().map(|t| (1..t.len()).rev().find(|&n| pending.ends_with(&t[..n])).unwrap_or(0)).max().unwrap_or(0);
        let cut = pending.len() - keep;
        if cut > 0 {
            out(*lane, &pending[..cut]);
        }
        *pending = pending[cut..].to_string();
        return;
    }
}

/// A tool call written as text: the JSON form ({"name": …, "arguments": {…}}) or the XML one
/// (<function=name><parameter=key>value</parameter></function>).
pub(super) fn written_call(block: &str) -> Option<(String, Value)> {
    let b = block.trim();
    // "} … {" has the closing brace first: no JSON in it
    if let Some((i, j)) = b.find('{').zip(b.rfind('}')).filter(|&(i, j)| i < j) {
        if let Ok(v) = serde_json::from_str::<Value>(&b[i..=j]) {
            let f = if v["function"].is_object() { &v["function"] } else { &v };
            let name = f["name"].as_str()?.trim().to_string();
            let args = match f.get("arguments").or(f.get("parameters")) {
                Some(Value::String(s)) => parse_args(s),
                Some(a @ Value::Object(_)) => a.clone(),
                _ => json!({}),
            };
            return (!name.is_empty()).then_some((name, args));
        }
    }
    let rest = &b[b.find("<function=")? + "<function=".len()..];
    let end = rest.find('>')?;
    let name = rest[..end].trim().to_string();
    let mut args = serde_json::Map::new();
    let mut body = &rest[end + 1..];
    while let Some(i) = body.find("<parameter=") {
        let p = &body[i + "<parameter=".len()..];
        let Some(e) = p.find('>') else { break };
        let v = &p[e + 1..];
        let stop = v.find("</parameter>").unwrap_or(v.len());
        let raw = v[..stop].trim();
        // lists, objects and yes/no keep their type; the tools read numbers from text anyway
        let val = match serde_json::from_str::<Value>(raw) {
            Ok(x @ (Value::Array(_) | Value::Object(_) | Value::Bool(_))) => x,
            _ => Value::String(raw.to_string()),
        };
        args.insert(p[..e].trim().to_string(), val);
        body = &v[stop..];
    }
    (!name.is_empty()).then_some((name, Value::Object(args)))
}

/// Calls written out as code, one to a line ("media(action=pause)", "timer(duration='1m',
/// label='Mola')"): Gemma 4 E4B in LM Studio answered so once in some hundred commands, and the
/// line was shown instead of run. Only a reply that is nothing but such lines, each naming one of
/// `tools`, counts; anything else is an answer.
pub(super) fn code_calls(text: &str, tools: &[&str]) -> Option<Vec<(String, Value)>> {
    let mut out = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("```")) {
        let line = line.trim_end_matches(';');
        let (name, rest) = line.split_once('(')?;
        let name = name.trim();
        let inner = rest.strip_suffix(')')?;
        if !tools.contains(&name) {
            return None;
        }
        let mut args = serde_json::Map::new();
        for part in split_outside_quotes(inner).into_iter().map(str::trim).filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=')?;
            let (k, v) = (k.trim(), v.trim());
            if k.is_empty() || !k.chars().all(|c| c.is_alphanumeric() || c == '_') {
                return None;
            }
            let quoted = v.len() >= 2 && ((v.starts_with('\'') && v.ends_with('\'')) || (v.starts_with('"') && v.ends_with('"')));
            let val = if quoted {
                Value::String(v[1..v.len() - 1].to_string())
            } else {
                match serde_json::from_str::<Value>(v) {
                    Ok(x @ (Value::Number(_) | Value::Bool(_))) => x,
                    _ if v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("false") => Value::Bool(v.eq_ignore_ascii_case("true")),
                    _ => Value::String(v.to_string()),
                }
            };
            args.insert(k.to_string(), val);
        }
        out.push((name.to_string(), Value::Object(args)));
    }
    (!out.is_empty()).then_some(out)
}

/// `a='x, y', b=2` split at the commas that are not inside quotes.
fn split_outside_quotes(s: &str) -> Vec<&str> {
    let (mut parts, mut start, mut quote) = (Vec::new(), 0, None);
    for (i, c) in s.char_indices() {
        match (quote, c) {
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), c) if c == q => quote = None,
            (None, ',') => {
                parts.push(&s[start..i]);
                start = i + 1;
            }
            _ => {}
        }
    }
    parts.push(&s[start..]);
    parts
}

/// Streams one completion. Returns (text, tool calls).
/// A tool call's arguments as the model streamed them, made whole. Small models sometimes stop
/// mid-object ("{" or {"q": "x"), and a chat template that has to read them back fails the next
/// request; a missing end is put back, anything else becomes {}.
pub(super) fn parse_args(s: &str) -> Value {
    let s = s.trim();
    if s.is_empty() {
        return json!({});
    }
    [s.to_string(), format!("{s}}}"), format!("{s}\"}}")].iter().find_map(|t| serde_json::from_str::<Value>(t).ok().filter(Value::is_object)).unwrap_or_else(|| json!({}))
}

/// The messages with every tool call's arguments made valid JSON (older history included).
pub(super) fn clean_calls(messages: &[Value]) -> Vec<Value> {
    messages
        .iter()
        .map(|m| {
            let mut m = m.clone();
            // the cards kept with an answer, and who gave it, are for the windows, not the model
            if let Some(o) = m.as_object_mut() {
                for k in ["blocks", "by", "model"] {
                    o.remove(k);
                }
            }
            for c in m["tool_calls"].as_array_mut().into_iter().flatten() {
                let a = &c["function"]["arguments"];
                let fixed = parse_args(a.as_str().unwrap_or(&a.to_string())).to_string();
                c["function"]["arguments"] = Value::String(fixed);
            }
            m
        })
        .collect()
}

/// Tokens a request takes, roughly: about three characters a token for Turkish, English and JSON
/// alike, plus room for the answer. A screenshot counts as the ~1,500 tokens a model reads it as,
/// not as the hundreds of thousands of characters of its base64 text: counting those made one
/// look at the screen reload the model with a 100K context.
pub(super) fn need_of(body: &Value) -> u64 {
    fn walk(v: &Value, chars: &mut u64, images: &mut u64) {
        match v {
            Value::String(s) => *chars += s.len() as u64 + 2,
            Value::Array(a) => a.iter().for_each(|x| walk(x, chars, images)),
            Value::Object(o) if o.get("type").and_then(Value::as_str) == Some("image_url") => *images += 1,
            Value::Object(o) => o.iter().for_each(|(k, x)| {
                *chars += k.len() as u64 + 4;
                walk(x, chars, images)
            }),
            _ => *chars += 4,
        }
    }
    let (mut chars, mut images) = (0, 0);
    walk(body, &mut chars, &mut images);
    chars / 3 + images * 1500 + 3072
}

const SHORTENED: &str = "… [shortened: the rest did not fit in the model's memory]";

/// What a turn sends, shortened until `need` of it is within `budget` tokens, for a model whose
/// context cannot grow (FoolMoon's own engine runs at a set size, and a long task of several web
/// pages outgrew it halfway). In this order: the results of the turn's own steps are cut short,
/// oldest first, keeping the last two whole; the conversation before this question goes, oldest
/// first; every result but the newest is cut shorter still. The instructions, the question and
/// the newest result always go as they are.
pub(super) fn fit(msgs: &[Value], budget: u64, need: impl Fn(&[Value]) -> u64) -> Vec<Value> {
    let mut m = msgs.to_vec();
    let long = |v: &Value, keep: usize| v["content"].as_str().is_some_and(|s| s.chars().count() > keep + SHORTENED.chars().count());
    let cut = |v: &mut Value, keep: usize| {
        let short: String = v["content"].as_str().unwrap_or_default().chars().take(keep).collect();
        v["content"] = json!(format!("{short}{SHORTENED}"));
    };
    while need(&m) > budget {
        let results: Vec<usize> = (0..m.len()).filter(|&i| m[i]["role"] == "tool").collect();
        if let Some(&i) = results.iter().take(results.len().saturating_sub(2)).find(|&&i| long(&m[i], 600)) {
            cut(&mut m[i], 600);
            continue;
        }
        // the question is the last one asked before the turn's first step
        let first_step = m.iter().position(|x| x["role"] == "tool" || x["tool_calls"].is_array()).unwrap_or(m.len());
        let question = m[..first_step].iter().rposition(|x| x["role"] == "user").unwrap_or(0);
        if question > 1 && m[0]["role"] == "system" {
            // a question and its answer go together, so the conversation still starts at one
            let n = if question > 2 && m[2]["role"] != "user" { 2 } else { 1 };
            m.drain(1..1 + n);
            continue;
        }
        if let Some(&i) = results.iter().take(results.len().saturating_sub(1)).find(|&&i| long(&m[i], 1500)) {
            cut(&mut m[i], 1500);
            continue;
        }
        break;
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn() -> Vec<Value> {
        let page = |c: char| c.to_string().repeat(6000);
        let call = |id: &str| json!({"role": "assistant", "content": "", "tool_calls": [{"id": id, "type": "function", "function": {"name": "web_fetch", "arguments": "{}"}}]});
        vec![
            json!({"role": "system", "content": "s".repeat(3000)}),
            json!({"role": "user", "content": "first question"}),
            json!({"role": "assistant", "content": "first answer"}),
            json!({"role": "user", "content": "second question"}),
            json!({"role": "assistant", "content": "second answer"}),
            json!({"role": "user", "content": "compare these four pages"}),
            call("a"),
            json!({"role": "tool", "tool_call_id": "a", "content": page('a')}),
            call("b"),
            json!({"role": "tool", "tool_call_id": "b", "content": page('b')}),
            call("c"),
            json!({"role": "tool", "tool_call_id": "c", "content": page('c')}),
            call("d"),
            json!({"role": "tool", "tool_call_id": "d", "content": page('d')}),
        ]
    }

    fn chars(m: &[Value]) -> u64 {
        m.iter().map(|x| x["content"].as_str().map_or(0, |s| s.chars().count() as u64)).sum()
    }

    fn result(m: &[Value], id: &str) -> usize {
        m.iter().find(|x| x["tool_call_id"] == id).map_or(0, |x| x["content"].as_str().unwrap().chars().count())
    }

    /// A long task outgrowing a context that cannot grow is shortened step by step, the oldest
    /// first, and what the model needs most always goes whole.
    #[test]
    fn a_turn_too_long_for_the_model_is_shortened_oldest_first() {
        let m = turn();
        let all = chars(&m);
        assert_eq!(fit(&m, all, chars), m, "what fits goes as it is");

        // the two oldest page results are cut first; the last two and the conversation stay
        let m1 = fit(&m, all - 8000, chars);
        assert!(result(&m1, "a") < 700 && result(&m1, "b") < 700 && result(&m1, "c") == 6000 && result(&m1, "d") == 6000);
        assert!(m1[7]["content"].as_str().unwrap().ends_with(SHORTENED));
        assert_eq!(m1.len(), m.len());

        // then the conversation before the question, a question and its answer at a time
        let m2 = fit(&m, chars(&m1) - 20, chars);
        assert_eq!(m2[1]["content"], "second question");
        assert_eq!(m2[2]["content"], "second answer");
        let m3 = fit(&m, chars(&m1) - 40, chars);
        assert_eq!(m3[1]["content"], "compare these four pages");

        // then every result but the newest
        let m4 = fit(&m, chars(&m3) - 2000, chars);
        assert!(result(&m4, "c") < 1600 && result(&m4, "d") == 6000);

        // the instructions, the question and the newest result go whole even when nothing fits
        let m5 = fit(&m, 10, chars);
        assert_eq!(m5[0], m[0]);
        assert_eq!(m5[1]["content"], "compare these four pages");
        assert_eq!(result(&m5, "d"), 6000);
        // every step's call stays with its result
        assert_eq!(m5.iter().filter(|x| x["tool_calls"].is_array()).count(), 4);
        assert_eq!(m5.iter().filter(|x| x["role"] == "tool").count(), 4);
    }
}


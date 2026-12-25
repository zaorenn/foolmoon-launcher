//! Ollama's own door. Its OpenAI-style one takes no context size, so a request through it runs in
//! the context Ollama picks: 4K tokens on a graphics card with less than 24 GB, where MoonAgent's
//! instructions and tools alone do not fit, and what does not fit is cut without a word. Nor does
//! loading the model first help: a model loaded with a longer context is loaded again at 4K by the
//! next request through the OpenAI-style door. So every chat request to Ollama goes through
//! /api/chat, with the context it needs, and the answer is read back in OpenAI's shape.

use super::*;

#[cfg(test)]
pub(super) static TEST_SERVERS: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn root(base: &str) -> &str {
    base.trim_end_matches('/').trim_end_matches("/v1")
}

/// Whether the model server at `base` is Ollama: on its own port, or (asked once) one that says
/// its Ollama version. Never a hosted service, whose models run at their full context.
pub(super) fn is_ollama(base: &str) -> bool {
    if crate::servers::hosted(base) || base == crate::engine::BASE {
        return false;
    }
    let root = root(base);
    if root.ends_with(":11434") {
        return true;
    }
    !root.ends_with(":1234") && says_ollama(base, root)
}

#[cfg(test)]
fn says_ollama(base: &str, _root: &str) -> bool {
    TEST_SERVERS.guard().iter().any(|b| b == base)
}

#[cfg(not(test))]
fn says_ollama(_base: &str, root: &str) -> bool {
    static SEEN: Mutex<Vec<(String, bool)>> = Mutex::new(Vec::new());
    if let Some((_, b)) = SEEN.guard().iter().find(|(r, _)| r == root) {
        return *b;
    }
    // a server that did not answer is asked again next time
    let Ok(mut r) = quick().get(&format!("{root}/api/version")).call() else { return false };
    let b = r.status().as_u16() == 200 && r.body_mut().read_json::<Value>().is_ok_and(|v| v["version"].is_string());
    let mut seen = SEEN.guard();
    if seen.len() >= 16 {
        seen.remove(0);
    }
    seen.push((root.to_string(), b));
    b
}

/// "llama3.2" and "llama3.2:latest" are the same model to Ollama.
fn same_model(a: &str, b: &str) -> bool {
    let full = |m: &str| if m.rsplit('/').next().is_some_and(|n| n.contains(':')) { m.to_string() } else { format!("{m}:latest") };
    full(a) == full(b)
}

/// The longest context `model` was made for, or 0 when Ollama does not say. Asked once a model.
fn longest(root: &str, model: &str) -> u64 {
    static KNOWN: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());
    let key = format!("{root} {model}");
    if let Some((_, n)) = KNOWN.guard().iter().find(|(k, _)| *k == key) {
        return *n;
    }
    let Some(v) = quick().post(&format!("{root}/api/show")).send_json(json!({"model": model})).ok().filter(|r| r.status().as_u16() == 200).and_then(|mut r| r.body_mut().read_json::<Value>().ok()) else { return 0 };
    let info = &v["model_info"];
    let n = info["general.architecture"].as_str().and_then(|a| info[format!("{a}.context_length")].as_u64()).unwrap_or(0);
    let mut known = KNOWN.guard();
    if known.len() >= 32 {
        known.remove(0);
    }
    known.push((key, n));
    n
}

/// The context to send with a request that needs `need` tokens: what the model is loaded with
/// already when that holds the request (asking for less would load it again, a pause of seconds),
/// otherwise the size MoonAgent loads LM Studio's models with (see context_for).
fn context(base: &str, model: &str, need: u64) -> u64 {
    let root = root(base);
    let fixed = crate::settings::stored().moon_ctx as u64;
    let want = context_for(need, longest(root, model), fixed, crate::models::pc().vram_mb);
    let loaded = get_json(&format!("{root}/api/ps"))
        .and_then(|v| v["models"].as_array()?.iter().find(|m| [&m["name"], &m["model"]].iter().any(|n| n.as_str().is_some_and(|n| same_model(n, model))))?["context_length"].as_u64())
        .filter(|c| *c > 0);
    match loaded {
        Some(c) if c >= need && (fixed == 0 || c == want) => c,
        _ => want,
    }
}

/// A chat request in OpenAI's shape as Ollama's /api/chat takes it.
pub(super) fn native_body(body: &Value, num_ctx: u64) -> Value {
    let msgs = body["messages"].as_array().map(Vec::as_slice).unwrap_or_default();
    let called = |id: &str| msgs.iter().rev().flat_map(|m| m["tool_calls"].as_array().into_iter().flatten()).find(|c| c["id"] == id).and_then(|c| c["function"]["name"].as_str());
    let messages: Vec<Value> = msgs
        .iter()
        .map(|m| {
            let role = m["role"].as_str().unwrap_or("user");
            let mut n = json!({"role": role, "content": ""});
            match &m["content"] {
                Value::String(s) => n["content"] = json!(s),
                Value::Array(parts) => {
                    let text: Vec<&str> = parts.iter().filter(|p| p["type"] == "text").filter_map(|p| p["text"].as_str()).collect();
                    n["content"] = json!(text.join("\n"));
                    // a picture goes as its base64 alone
                    let images: Vec<&str> = parts.iter().filter(|p| p["type"] == "image_url").filter_map(|p| p["image_url"]["url"].as_str().or(p["image_url"].as_str())).filter_map(|u| u.split_once(";base64,").map(|(_, b)| b)).collect();
                    if !images.is_empty() {
                        n["images"] = json!(images);
                    }
                }
                _ => {}
            }
            if let Some(calls) = m["tool_calls"].as_array() {
                n["tool_calls"] = calls
                    .iter()
                    .map(|c| {
                        // arguments as an object, not the JSON text of one
                        let args = match &c["function"]["arguments"] {
                            Value::String(s) => serde_json::from_str::<Value>(s).ok().filter(Value::is_object).unwrap_or_else(|| json!({})),
                            v if v.is_object() => v.clone(),
                            _ => json!({}),
                        };
                        let mut call = json!({"function": {"name": c["function"]["name"], "arguments": args}});
                        if let Some(id) = c["id"].as_str() {
                            call["id"] = json!(id);
                        }
                        call
                    })
                    .collect();
            }
            if role == "tool" {
                let id = m["tool_call_id"].as_str().unwrap_or_default();
                if !id.is_empty() {
                    n["tool_call_id"] = json!(id);
                }
                // the chat templates name the tool that answered
                if let Some(name) = m["name"].as_str().or_else(|| called(id)) {
                    n["tool_name"] = json!(name);
                }
            }
            n
        })
        .collect();
    let mut options = json!({"num_ctx": num_ctx});
    for (from, to) in [("temperature", "temperature"), ("top_p", "top_p"), ("presence_penalty", "presence_penalty"), ("frequency_penalty", "frequency_penalty"), ("seed", "seed"), ("max_tokens", "num_predict")] {
        if let Some(v) = body.get(from).filter(|v| !v.is_null()) {
            options[to] = v.clone();
        }
    }
    match &body["stop"] {
        Value::String(s) => options["stop"] = json!([s]),
        Value::Array(a) => options["stop"] = json!(a),
        _ => {}
    }
    // OpenAI's default; Ollama's own is to stream
    let mut out = json!({"model": body["model"], "messages": messages, "stream": body["stream"].as_bool().unwrap_or(false), "options": options});
    if body["tools"].as_array().is_some_and(|t| !t.is_empty()) {
        out["tools"] = body["tools"].clone();
    }
    // asked not to think; otherwise the model's own default, as through the other door
    if body["reasoning_effort"] == "none" || body["chat_template_kwargs"]["enable_thinking"] == false {
        out["think"] = json!(false);
    }
    if let Some(k) = body.get("keep_alive") {
        out["keep_alive"] = k.clone();
    }
    out
}

/// One piece of Ollama's stream, or its whole reply, in OpenAI's shape: None for anything else.
pub(super) fn piece(v: &Value) -> Option<Value> {
    if v.get("choices").is_some() || (v.get("message").is_none() && v.get("done").is_none()) {
        return None;
    }
    let m = &v["message"];
    let text = m["content"].as_str().unwrap_or_default();
    let mut delta = json!({"content": text});
    if let Some(t) = m["thinking"].as_str().filter(|t| !t.is_empty()) {
        delta["reasoning"] = json!(t);
    }
    if let Some(calls) = m["tool_calls"].as_array().filter(|c| !c.is_empty()) {
        let calls: Vec<Value> = calls
            .iter()
            .map(|c| {
                let mut call = json!({"function": {"name": c["function"]["name"], "arguments": c["function"]["arguments"]}});
                if let Some(id) = c["id"].as_str().filter(|id| !id.is_empty()) {
                    call["id"] = json!(id);
                }
                call
            })
            .collect();
        delta["tool_calls"] = json!(calls);
    }
    let mut out = json!({"choices": [{"delta": delta, "message": {"content": text}}]});
    if v["done"] == true {
        out["choices"][0]["finish_reason"] = json!(v["done_reason"].as_str().unwrap_or("stop"));
        // eval_duration is in nanoseconds
        if let (Some(n), Some(ns)) = (v["eval_count"].as_f64(), v["eval_duration"].as_f64()) {
            if n > 0.0 && ns > 0.0 {
                out["timings"] = json!({"predicted_per_second": n / (ns / 1e9)});
            }
        }
    }
    Some(out)
}

/// A finished reply read back in OpenAI's shape, whichever door it came through.
pub(super) fn reply(v: Value) -> Value {
    piece(&v).unwrap_or(v)
}

/// Sends a chat request in OpenAI's shape to `base`: as it is, or to Ollama through its own door
/// with the context the request needs.
pub(super) fn post_chat(base: &str, body: &Value, total: Duration) -> Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    let agent = crate::servers::agent_for(base, total);
    // some models of a server on this PC run at its maker's
    if crate::veil::closed() && body["model"].as_str().is_some_and(|m| m.ends_with("cloud")) {
        return Err(ureq::Error::Other(crate::veil::words().into()));
    }
    if is_ollama(base) {
        let ctx = context(base, body["model"].as_str().unwrap_or_default(), need_of(body));
        return crate::servers::authed(agent.post(&format!("{}/api/chat", root(base))), base).send_json(native_body(body, ctx));
    }
    crate::servers::authed(agent.post(&format!("{base}/chat/completions")), base).send_json(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_goes_through_ollamas_own_door_as_it_takes_it() {
        let body = json!({
            "model": "qwen3:8b", "stream": true, "temperature": 0.6, "presence_penalty": 0.3, "max_tokens": 1, "reasoning_effort": "none",
            "tools": [{"type": "function", "function": {"name": "open_app", "parameters": {"type": "object"}}}],
            "messages": [
                {"role": "system", "content": "You are Moon."},
                {"role": "user", "content": [{"type": "text", "text": "what is this?"}, {"type": "image_url", "image_url": {"url": "data:image/png;base64,iVBORw0K"}}]},
                {"role": "assistant", "content": null, "tool_calls": [{"id": "call_1", "type": "function", "function": {"name": "open_app", "arguments": "{\"name\":\"Notepad\"}"}}]},
                {"role": "tool", "tool_call_id": "call_1", "content": "opened"},
            ],
        });
        let n = native_body(&body, 24_576);
        assert_eq!(n["model"], "qwen3:8b");
        assert_eq!(n["stream"], true);
        assert_eq!(n["options"], json!({"num_ctx": 24_576, "temperature": 0.6, "presence_penalty": 0.3, "num_predict": 1}));
        assert_eq!(n["think"], false);
        assert_eq!(n["tools"][0]["function"]["name"], "open_app");
        let m = &n["messages"];
        assert_eq!(m[0], json!({"role": "system", "content": "You are Moon."}));
        assert_eq!(m[1], json!({"role": "user", "content": "what is this?", "images": ["iVBORw0K"]}));
        assert_eq!(m[2]["tool_calls"], json!([{"id": "call_1", "function": {"name": "open_app", "arguments": {"name": "Notepad"}}}]));
        assert_eq!(m[2]["content"], "");
        assert_eq!(m[3], json!({"role": "tool", "content": "opened", "tool_call_id": "call_1", "tool_name": "open_app"}));
        // not streamed unless asked, as OpenAI's door; thinking left to the model unless turned off
        let plain = native_body(&json!({"model": "m", "messages": []}), 16_384);
        assert_eq!(plain["stream"], false);
        assert!(plain.get("think").is_none() && plain.get("tools").is_none());
        // a call whose arguments are not JSON goes with none rather than failing the request
        let bad = native_body(&json!({"model": "m", "messages": [{"role": "assistant", "content": "", "tool_calls": [{"function": {"name": "x", "arguments": "{oops"}}]}]}), 4096);
        assert_eq!(bad["messages"][0]["tool_calls"][0]["function"]["arguments"], json!({}));
    }

    #[test]
    fn ollamas_answer_is_read_back_in_openais_shape() {
        let p = piece(&json!({"model": "qwen3:8b", "message": {"role": "assistant", "content": "Mer", "thinking": "hmm"}, "done": false})).unwrap();
        assert_eq!(p["choices"][0]["delta"], json!({"content": "Mer", "reasoning": "hmm"}));
        assert!(p["choices"][0].get("finish_reason").is_none());
        let c = piece(&json!({"message": {"role": "assistant", "content": "", "tool_calls": [{"function": {"name": "open_app", "arguments": {"name": "Notepad"}}}, {"id": "t2", "function": {"name": "web_search", "arguments": {}}}]}, "done": false})).unwrap();
        assert_eq!(c["choices"][0]["delta"]["tool_calls"], json!([{"function": {"name": "open_app", "arguments": {"name": "Notepad"}}}, {"id": "t2", "function": {"name": "web_search", "arguments": {}}}]));
        let end = piece(&json!({"message": {"role": "assistant", "content": ""}, "done": true, "done_reason": "length", "eval_count": 120, "eval_duration": 2_000_000_000u64})).unwrap();
        assert_eq!(end["choices"][0]["finish_reason"], "length");
        assert_eq!(end["timings"]["predicted_per_second"], 60.0);
        // a whole reply, not streamed
        assert_eq!(reply(json!({"message": {"role": "assistant", "content": "Merhaba"}, "done": true}))["choices"][0]["message"]["content"], "Merhaba");
        // OpenAI's own shape, and anything else, is left alone
        let openai = json!({"choices": [{"message": {"content": "hi"}}]});
        assert_eq!(reply(openai.clone()), openai);
        assert!(piece(&json!({"error": "boom"})).is_none());
    }

    #[test]
    fn ollama_is_known_by_its_port_and_never_as_a_hosted_service() {
        assert!(is_ollama("http://127.0.0.1:11434/v1") && is_ollama("http://192.168.1.20:11434/v1/"));
        assert!(!is_ollama("http://127.0.0.1:1234/v1") && !is_ollama(crate::engine::BASE) && !is_ollama("https://ollama.com/v1"));
        assert!(same_model("llama3.2", "llama3.2:latest") && same_model("hf.co/x/y:Q4", "hf.co/x/y:Q4") && !same_model("qwen3:8b", "qwen3:4b"));
    }
}

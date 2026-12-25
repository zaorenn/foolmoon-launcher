//! Seeing the screen: whether the model can look at pictures, and describing the screen with one
//! that can.

use super::*;

/// Whether a model takes images: Ollama and LM Studio both say so; otherwise judge by its name.
pub fn can_see(base: &str, model: &str) -> bool {
    if base == crate::engine::BASE {
        return crate::engine::sees(model);
    }
    let key = format!("{base}|{model}");
    if let Some(v) = VISION.guard().as_ref().and_then(|m| m.get(&key)) {
        return *v;
    }
    let root = base.trim_end_matches("/v1");
    let told = if base.starts_with("https://") {
        None
    } else if root.ends_with(":11434") {
        quick().post(&format!("{root}/api/show")).send_json(json!({"model": model})).ok().and_then(|mut r| r.body_mut().read_json::<Value>().ok()).and_then(|v| v["capabilities"].as_array().map(|c| c.iter().any(|x| x == "vision")))
    } else {
        get_json(&format!("{root}/api/v0/models/{model}")).and_then(|v| v["type"].as_str().map(|t| t == "vlm"))
    };
    let v = told.unwrap_or_else(|| sees_by_name(model));
    // Kept for what a server said, and for a hosted service, which never says. A server on this PC
    // that did not answer (still starting, busy loading) is asked again next turn: its "no" by name
    // would have stood until FoolMoon closed and kept the screenshots from a model that sees.
    if told.is_some() || base.starts_with("https://") {
        VISION.guard().get_or_insert_with(HashMap::new).insert(key, v);
    }
    v
}

/// Whether a model takes images, judged by its name: for hosted services and servers that don't
/// say. OpenAI's o1, o3 and o4-mini see; their o1-mini and o3-mini don't.
fn sees_by_name(model: &str) -> bool {
    let l = model.fold();
    let id = l.rsplit('/').next().unwrap_or(&l);
    let reasoning = ["o1", "o3", "o4"].iter().any(|p| id.starts_with(p)) && !["o1-mini", "o3-mini"].iter().any(|p| id.starts_with(p));
    reasoning
        || [
            "-vl", "vl:", "vision", "llava", "gemma3", "gemma-3", "gemma4", "gemma-4", "qwen3.5", "qwen3.6", "holo", "ui-tars", "minicpm-v", "moondream", "mistral-small", "mistral-medium", "pixtral", "llama4", "llama-4", "kimi-vl", "glm-4.5v", "glm-4.6v",
            "internvl", "gpt-4o", "gpt-4.1", "gpt-5", "claude", "gemini", "grok-4",
        ]
        .iter()
        .any(|n| l.contains(n))
}

/// The model of this turn sees the screenshots itself.
/// The turn's model runs on this PC or in the home: what it is shown does not go to the internet.
pub fn at_home() -> bool {
    let (base, _) = TURN_MODEL.guard().clone();
    !crate::servers::hosted(&base)
}
/// The same of the model that describes the screen, when one is chosen.
fn eyes_at_home() -> bool {
    let want = crate::settings::stored().vision_model;
    want.is_empty() || cfg!(test) || detect().into_iter().find(|p| p.running && p.models.iter().any(|m| m == &want)).is_none_or(|p| !crate::servers::hosted(&p.base))
}
/// Whether a picture of the screen, or its text, would leave the home.
pub fn screen_leaves() -> bool {
    !at_home() || !eyes_at_home()
}

pub fn sees() -> bool {
    SEES.load(Ordering::Relaxed)
}

/// Whether the vision model on `vision_base` may look for the turn's model on `agent_base`.
/// Two models on this PC are kept side by side only with Settings' "several models at once"; one
/// on a hosted service or another computer takes no memory here. FoolMoon's engine holds one
/// model at a time, so its model is not asked while it holds another (MoonAgent's): every look
/// would load the two again, each taking seconds.
fn may_describe(vision_base: &str, want: &str, agent: (&str, &str), many: bool, engine_holds: Option<&str>) -> bool {
    if (vision_base, want) == agent {
        return true;
    }
    let both_here = crate::servers::on_this_pc(vision_base) && crate::servers::on_this_pc(agent.0);
    if both_here && !many {
        return false;
    }
    !(vision_base == crate::engine::BASE && engine_holds.is_some_and(|m| m != want))
}

/// Asks the vision model chosen in Settings to describe a screenshot: for a model that cannot see,
/// and to place controls more exactly for one that can.
pub fn describe_screen(image_url: &str, question: &str) -> Option<String> {
    let want = crate::settings::stored().vision_model;
    // tests never reach the PC's own models
    if want.is_empty() || cfg!(test) {
        return None;
    }
    let (agent_base, agent_model) = TURN_MODEL.guard().clone();
    // the turn's own model already has the picture
    if want == agent_model && sees() {
        return None;
    }
    let p = detect().into_iter().find(|p| p.running && p.models.iter().any(|m| m == &want))?;
    if !may_describe(&p.base, &want, (&agent_base, &agent_model), crate::settings::stored().many_models, crate::engine::loaded().as_deref()) {
        return None;
    }
    if p.base == crate::engine::BASE {
        crate::engine::ensure(&want).ok()?;
    }
    let ask = format!(
        "This is a screenshot of a Windows PC. Describe it for an assistant that will operate it with mouse and keyboard: \
         the app in front and what it shows, then every button, field, link, tab and menu that can be used, each with its centre as (x,y) \
         in thousandths of the image (0-1000 on both axes). Be precise and brief. {}",
        if question.is_empty() { String::new() } else { format!("The assistant is looking for: {question}") }
    );
    let mut body = json!({"model": want, "stream": false, "temperature": 0.1, "messages": [{"role":"user","content":[{"type":"text","text": ask},{"type":"image_url","image_url":{"url": image_url}}]}]});
    if let Some(o) = body.as_object_mut().filter(|_| !takes_temperature(&p.base, &want)) {
        o.remove("temperature");
    }
    // describing what is on screen needs no thinking, only eyes
    think(&mut body, &p.base, false);
    let send = |b: &Value| {
        let (base, b) = (p.base.clone(), b.clone());
        aside(move || post_chat(&base, &b, Duration::from_secs(120)))?.ok()
    };
    let mut r = send(&body)?;
    // a server that does not take a setting is asked once more without it
    if r.status().as_u16() == 400 {
        let said = r.body_mut().read_to_string().unwrap_or_default();
        if !unsample(&mut body, &p.base, &want, &said) {
            return None;
        }
        r = send(&body)?;
    }
    let v = reply(r.body_mut().read_json().ok()?);
    let text = v["choices"][0]["message"]["content"].as_str()?.to_string();
    // drop a reasoning block if the model wrote one inline
    let text = match text.rfind("</think>") { Some(i) => text[i + 8..].to_string(), None => text };
    Some(text.trim().to_string())
}

/// Keeps only the newest screenshot in the conversation, so the context stays small.
pub(super) fn drop_old_images(msgs: &mut [Value]) {
    for m in msgs.iter_mut() {
        if let Some(parts) = m["content"].as_array() {
            if parts.iter().any(|p| p["type"] == "image_url") {
                m["content"] = Value::String("[an earlier screenshot]".into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vision_model_looks_only_where_it_costs_no_reload() {
        let engine = crate::engine::BASE;
        let (lms, hosted) = ("http://127.0.0.1:1234/v1", "https://api.openai.com/v1");
        // a hosted vision model takes no memory here: one brain or not
        assert!(may_describe(hosted, "gpt-4o-mini", (lms, "qwen3-coder"), false, None));
        // two models on this PC need several allowed
        assert!(!may_describe(lms, "qwen3-vl-8b", (engine, "qwen3.5:9b"), false, Some("qwen3.5:9b")));
        assert!(may_describe(lms, "qwen3-vl-8b", (engine, "qwen3.5:9b"), true, Some("qwen3.5:9b")));
        // FoolMoon's engine holds one model: not swapped out from under MoonAgent on every look
        assert!(!may_describe(engine, "qwen3-vl:8b", (engine, "qwen3.5:9b"), true, Some("qwen3.5:9b")));
        assert!(may_describe(engine, "qwen3-vl:8b", (lms, "qwen3-coder"), true, None));
        assert!(may_describe(engine, "qwen3-vl:8b", (hosted, "gpt-5-mini"), false, None), "one model on this PC");
        // the turn's own model is never a second one
        assert!(may_describe(engine, "qwen3.5:9b", (engine, "qwen3.5:9b"), false, Some("qwen3.5:9b")));
    }

    #[test]
    fn a_server_that_did_not_answer_is_asked_again() {
        let held = |key: &str| VISION.guard().as_ref().is_some_and(|m| m.contains_key(key));
        // nothing listens on port 9 here: the server is down, as it is while it starts
        let down = "http://127.0.0.1:9/v1";
        assert!(!can_see(down, "some-model-7b"));
        assert!(!held(&format!("{down}|some-model-7b")), "a guess made while the server was down is not kept");
        // a hosted service never says, so the name is all there is, and it is kept
        let hosted = "https://api.example.com/v1";
        assert!(can_see(hosted, "gpt-4o-mini"));
        assert!(held(&format!("{hosted}|gpt-4o-mini")));
    }

    #[test]
    fn hosted_models_that_see_are_known_by_name() {
        for m in ["gpt-4o-mini", "gpt-5.1-mini", "o3", "openai/o4-mini", "claude-haiku-4-5-20251001", "anthropic/claude-sonnet-4.5", "gemini-2.5-flash", "meta-llama/llama-4-scout-17b-16e-instruct", "mistral-small-latest", "grok-4-fast-non-reasoning", "qwen2.5-vl-72b-instruct", "google/gemma-4-e4b", "gemma4:e4b", "z-ai/glm-4.6v"] {
            assert!(sees_by_name(m), "{m}");
        }
        for m in ["o3-mini", "o1-mini", "gpt-oss-120b", "deepseek-chat", "llama-3.3-70b-versatile", "kimi-k2-instruct", "qwen3-coder"] {
            assert!(!sees_by_name(m), "{m}");
        }
    }
}

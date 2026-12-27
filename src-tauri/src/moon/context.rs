//! Model memory: the context size a request needs, warming a model up, and keeping one model loaded
//! at a time.

use super::*;

/// The context to load a model with. The size chosen in Settings, when there is one (or more if
/// this request would not fit in it). On Automatic: room for the request and for the
/// conversation to grow, at least 32K (24K or 16K on cards with less memory, where a big
/// context spills into the much slower system memory), in 4K steps, and not much past what the
/// card holds unless the request needs it. Never past what the model supports.
pub(super) fn context_for(need: u64, max: u64, fixed: u64, vram_mb: u64) -> u64 {
    let step = |n: u64| n.div_ceil(4096) * 4096;
    let want = if fixed > 0 {
        // (past the size chosen there is room to grow: not loaded anew with every few sentences)
        if need > fixed { step(need * 5 / 4) } else { fixed }
    } else {
        let (floor, roof) = match vram_mb {
            v if v >= 20_000 => (32_768, 131_072),
            v if v >= 10_000 => (32_768, 65_536),
            v if v >= 6_000 => (24_576, 32_768),
            _ => (16_384, 32_768),
        };
        step(need * 3 / 2).max(floor).min(roof.max(step(need)))
    };
    if max > 0 { want.min(max) } else { want }
}

/// Whether a model that is loaded with `now` can stay as it is. `ours`: FoolMoon loaded it under the size Settings asks for now.
pub(super) fn stays(now: u64, need: u64, want: u64, fixed: u64, ours: bool) -> bool {
    now == want || (now >= need && (fixed == 0 || ours))
}

/// LM Studio loads a model on demand with a short context (often 4K or 8K tokens), and
/// MoonAgent's instructions and tools alone take about that much. A longer request is refused
/// ("exceeds the available context size") or cut without a word, and the model answers nonsense.
/// So the model is loaded here, before the request, with the context it needs: when it is not
/// loaded (also after LM Studio let it go after an idle hour, which a remembered size would
/// miss), when the request would not fit, or when Settings asks for another size.
/// One load at a time: a warm-up started while the user speaks and the request that follows it
/// wait for each other instead of loading twice.
pub(super) fn ensure_context(base: &str, model: &str, need: u64) {
    static LOADING: Mutex<()> = Mutex::new(());
    // what was loaded here last, and the size Settings asked for then
    static OURS: Mutex<Option<(String, u64)>> = Mutex::new(None);
    if !base.starts_with("http://127.0.0.1:1234/") {
        return;
    }
    // The load is shown as a step of the turn waiting for it. A warm-up runs outside any turn: a
    // step from it would show every window a turn that never ends.
    let shown = BUSY.load(Ordering::SeqCst);
    let tr = crate::tools::tr();
    let _one = match LOADING.try_lock() {
        Ok(g) => g,
        Err(std::sync::TryLockError::Poisoned(p)) => p.into_inner(),
        // a warm-up is loading it already: the turn waits for that, and says what it waits for
        Err(std::sync::TryLockError::WouldBlock) => {
            let id = format!("ctx_{}", SEQ.fetch_add(1, Ordering::Relaxed));
            if shown {
                tool_start(&id, if tr { "Model yükleniyor" } else { "Loading the model" }, "think", &json!({}));
            }
            let g = LOADING.guard();
            if shown {
                tool_done(&id, true, "");
            }
            g
        }
    };
    let root = base.trim_end_matches("/v1");
    let Some(info) = get_json(&format!("{root}/api/v0/models/{model}")) else { return };
    let loaded = (info["state"] == "loaded").then(|| info["loaded_context_length"].as_u64()).flatten();
    let fixed = crate::settings::stored().moon_ctx as u64;
    let want = context_for(need, info["max_context_length"].as_u64().unwrap_or(0), fixed, crate::models::pc().vram_mb);
    match loaded {
        Some(c) if stays(c, need, want, fixed, OURS.guard().as_ref().is_some_and(|o| o.0 == model && o.1 == fixed)) => return,
        _ => {}
    }
    let Some(lms) = lms_exe() else { return };
    let id = format!("ctx_{}", SEQ.fetch_add(1, Ordering::Relaxed));
    let title = match (loaded.is_some(), tr) {
        (true, true) => "Model daha uzun konuşmalar için hazırlanıyor",
        (true, false) => "Preparing the model for longer conversations",
        (false, true) => "Model yükleniyor",
        (false, false) => "Loading the model",
    };
    if shown {
        tool_start(&id, title, "think", &json!({"context": want}));
    }
    let before = crate::fg::front_now();
    let lms_run = |args: &[&str]| {
        use std::os::windows::process::CommandExt;
        let ok = std::process::Command::new(&lms).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).status().is_ok_and(|s| s.success());
        keep_behind("lmstudio", before);
        ok
    };
    if loaded.is_some() {
        lms_run(&["unload", model]);
    }
    let key = model.split(':').next().unwrap_or(model);
    let files = lms_size_mb(&lms, key).unwrap_or(crate::models::pc().vram_mb / 2);
    crate::res::room_for_model(files + overhead_mb(want));
    let (size, ttl) = (want.to_string(), crate::res::model_keep().map(|d| d.as_secs().to_string()));
    let mut args = vec!["load", key, "-c", &size, "--identifier", model, "-y"];
    if let Some(t) = &ttl {
        args.extend(["--ttl", t]);
    }
    let t0 = std::time::Instant::now();
    let ok = lms_run(&args);
    *OURS.guard() = Some((model.to_string(), fixed));
    crate::logs::write("foolmoon", &format!("moon: {model} loaded with {want} in {} ms ({}, {need} needed)", t0.elapsed().as_millis(), loaded.map_or("it was not loaded".into(), |c| format!("it had {c}"))));
    let now = get_json(&format!("{root}/api/v0/models/{model}")).and_then(|v| v["loaded_context_length"].as_u64()).unwrap_or(0);
    if shown {
        tool_done(&id, ok && now >= need, &format!("{now}"));
    }
}

/// What a model needs on the graphics card past its files: the context's memory and the working
/// space for a request, roughly (it depends on the model; this errs on the large side).
pub(crate) fn overhead_mb(context: u64) -> u64 {
    1536 + context / 32
}

/// What the model's files take, in MB, as LM Studio lists them; None when it does not say within
/// a few seconds.
fn lms_size_mb(lms: &std::path::Path, key: &str) -> Option<u64> {
    use std::os::windows::process::CommandExt;
    let mut child = std::process::Command::new(lms).args(["ls", key, "--json"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().ok()?;
    let mut out = child.stdout.take()?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut s = Vec::new();
        let _ = std::io::Read::read_to_end(&mut out, &mut s);
        let _ = tx.send(s);
    });
    let got = rx.recv_timeout(Duration::from_secs(5));
    let _ = child.kill();
    let _ = child.wait();
    size_in(&serde_json::from_slice(&got.ok()?).ok()?, key)
}

/// The size of `key` in what `lms ls --json` printed: one model or a list (of its variants, or of
/// every model, where only an entry with that key counts).
fn size_in(v: &Value, key: &str) -> Option<u64> {
    let list = v.as_array().cloned().unwrap_or_else(|| vec![v.clone()]);
    let mine: Vec<&Value> = list.iter().filter(|m| m["modelKey"] == key).collect();
    let pick = if mine.is_empty() && list.len() == 1 { list.iter().collect() } else { mine };
    pick.iter().filter_map(|m| m["sizeBytes"].as_u64()).max().map(|b| b >> 20)
}

/// Starts loading MoonAgent's model while the user is still speaking or typing, so the answer
/// does not wait the twenty seconds a cold model takes. Does nothing when it is ready already,
/// and at most once every half minute.
pub fn warm() {
    static LAST: Mutex<Option<std::time::Instant>> = Mutex::new(None);
    {
        let mut g = LAST.guard();
        if g.is_some_and(|t| t.elapsed() < Duration::from_secs(30)) || BUSY.load(Ordering::Relaxed) {
            return;
        }
        *g = Some(std::time::Instant::now());
    }
    std::thread::spawn(|| {
        // an agent comes first in the user's order: no model of ours is loaded for nothing
        if crate::settings::stored().moon_order.first().is_some_and(|w| w != order::PC && !crate::servers::is_custom(w)) {
            return;
        }
        // its server too, when it is not up yet: that is the longer half of the wait
        let mut providers = detect();
        if start_for_request(&providers) {
            providers = detect();
        }
        let Some((base, model)) = pick(&whole_list(providers)) else { return };
        if base == crate::engine::BASE {
            if !crate::engine::ready_for(&model) && crate::engine::ensure(&model).is_err() {
                return;
            }
        } else {
            one_brain(&base, &model);
            // what every request carries: the instructions and the tool list
            let body = json!({"messages": [{"role": "system", "content": system_prompt()}], "tools": crate::tools::schema()});
            ensure_context(&base, &model, need_of(&body) + 2048);
        }
        // and with the model up, what the next turn starts with is read ahead
        prefill(&base, &model);
    });
}

/// One brain at a time: unless Settings allows several, any other chat model LM Studio, Ollama or
/// FoolMoon's own engine holds is unloaded before `model` answers. Two models loaded side by side
/// fill the memory of most PCs and slow both down. Checked at most every half minute. A model on
/// a hosted service or another computer takes no memory here, so nothing is unloaded for it; nor
/// for the tests' stand-in servers, which must leave the PC's own models alone.
pub(super) fn one_brain(base: &str, model: &str) {
    static LAST: Mutex<Option<(String, std::time::Instant)>> = Mutex::new(None);
    if cfg!(test) || !crate::servers::on_this_pc(base) || crate::settings::stored().many_models {
        return;
    }
    let key = format!("{base}|{model}");
    {
        let mut g = LAST.guard();
        if g.as_ref().is_some_and(|(k, t)| *k == key && t.elapsed() < Duration::from_secs(30)) {
            return;
        }
        *g = Some((key, std::time::Instant::now()));
    }
    for other in others_loaded(base, model) {
        match other {
            Loaded::Lms(id) => {
                if let Some(lms) = lms_exe() {
                    use std::os::windows::process::CommandExt;
                    let before = crate::fg::front_now();
                    let _ = std::process::Command::new(&lms).args(["unload", &id]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).status();
                    keep_behind("lmstudio", before);
                }
            }
            // Ollama lets a model go when asked to keep it for zero seconds
            Loaded::Ollama(id) => {
                let _ = quick().post("http://127.0.0.1:11434/api/generate").send_json(json!({"model": id, "keep_alive": 0}));
            }
            Loaded::Engine => crate::engine::stop(),
        }
    }
}

pub(super) enum Loaded {
    Lms(String),
    Ollama(String),
    Engine,
}

/// Chat models in memory right now other than `model` on `base`.
pub(super) fn others_loaded(base: &str, model: &str) -> Vec<Loaded> {
    let mut out = Vec::new();
    if let Some(list) = get_json("http://127.0.0.1:1234/api/v0/models") {
        for m in list["data"].as_array().into_iter().flatten() {
            let id = m["id"].as_str().unwrap_or("");
            let mine = base.starts_with("http://127.0.0.1:1234/") && id == model;
            if m["state"] == "loaded" && m["type"] != "embeddings" && !mine && is_chat_model(id) {
                out.push(Loaded::Lms(id.to_string()));
            }
        }
    }
    if let Some(ps) = get_json("http://127.0.0.1:11434/api/ps") {
        for m in ps["models"].as_array().into_iter().flatten() {
            let id = m["name"].as_str().unwrap_or("");
            let mine = base.starts_with("http://127.0.0.1:11434/") && id == model;
            if !mine && ollama_chat(m) {
                out.push(Loaded::Ollama(id.to_string()));
            }
        }
    }
    if base != crate::engine::BASE && crate::engine::loaded().is_some() {
        out.push(Loaded::Engine);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_size_lm_studio_lists() {
        let one = json!({"modelKey": "qwen/qwen3.5-9b", "sizeBytes": 6_979_321_856u64});
        assert_eq!(size_in(&one, "qwen/qwen3.5-9b"), Some(6656));
        let all = json!([{"modelKey": "a", "sizeBytes": 1u64 << 30}, {"modelKey": "qwen/qwen3.5-9b", "sizeBytes": 5u64 << 30}]);
        assert_eq!(size_in(&all, "qwen/qwen3.5-9b"), Some(5120));
        assert_eq!(size_in(&all, "missing"), None, "another model's size is not taken for it");
        assert_eq!(size_in(&json!({"error": "no daemon"}), "x"), None);
    }
}

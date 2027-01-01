//! Finding the model servers on this PC (LM Studio, Ollama, llama.cpp, added addresses) and picking
//! the model to use.

use super::*;

#[derive(Serialize, Clone, Debug)]
pub struct Provider {
    pub kind: String, // "foolmoon" | "lmstudio" | "ollama" | "custom:<id>" (a server added by address)
    pub name: String,
    pub base: String, // OpenAI-compatible base URL, ".../v1"
    pub models: Vec<String>,
    pub running: bool,
    pub installed: bool,
}

pub(super) fn quick() -> ureq::Agent {
    ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(Duration::from_millis(1500))).http_status_as_error(false).build().into()
}

/// Something listens on the local port of `url`. Windows takes about two seconds to refuse a
/// connection to a closed local port, so this asks with a short timeout first: a listening
/// local server answers within a millisecond.
pub(super) fn listening(url: &str) -> bool {
    let port = url.split("://").nth(1).and_then(|r| r.split('/').next()).and_then(|h| h.rsplit_once(':')).and_then(|(_, p)| p.parse::<u16>().ok());
    match port {
        Some(p) => std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], p)), Duration::from_millis(250)).is_ok(),
        None => true,
    }
}

pub(super) fn get_json(url: &str) -> Option<Value> {
    if url.contains("127.0.0.1") && !listening(url) {
        return None;
    }
    let mut r = quick().get(url).call().ok()?;
    if r.status().as_u16() != 200 {
        return None;
    }
    r.body_mut().read_json::<Value>().ok()
}

pub(super) fn lms_exe() -> Option<std::path::PathBuf> {
    let p = std::path::PathBuf::from(std::env::var_os("USERPROFILE")?).join(".lmstudio").join("bin").join("lms.exe");
    p.exists().then_some(p)
}

pub(super) fn ollama_exe() -> Option<std::path::PathBuf> {
    let p = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Programs").join("Ollama").join("ollama.exe");
    if p.exists() {
        return Some(p);
    }
    crate::tools::which("ollama")
}

pub(super) fn spawn_quiet(exe: &std::path::Path, args: &[&str]) -> Option<std::process::Child> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new(exe).args(args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(NO_WINDOW).spawn().ok()
}

/// Runs a command line tool with no window and waits for it, at most `limit`.
fn run_quiet(exe: &std::path::Path, args: &[&str], limit: Duration) -> bool {
    let Some(mut child) = spawn_quiet(exe, args) else { return false };
    let t = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(s)) => return s.success(),
            Ok(None) if t.elapsed() < limit => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                return false;
            }
        }
    }
}

/// Whether a program's path is one of a server's.
type Theirs = fn(&str) -> bool;

/// Where each local server answers, and whether a path is one of its programs.
fn server_of(kind: &str) -> Option<(&'static str, Theirs)> {
    fn lm_studio(exe: &str) -> bool {
        let e = exe.fold();
        e.contains("lm studio") || e.contains("lmstudio") || e.contains("llmster")
    }
    fn ollama(exe: &str) -> bool {
        exe.fold().contains("ollama")
    }
    match kind {
        "lmstudio" => Some(("http://127.0.0.1:1234/v1/models", lm_studio)),
        "ollama" => Some(("http://127.0.0.1:11434/api/tags", ollama)),
        _ => None,
    }
}

/// After a command to a local server (loading or letting go of a model): a window of that
/// server's that came up in front meanwhile goes behind again (fg::put_away).
pub(super) fn keep_behind(kind: &str, before: windows::Win32::Foundation::HWND) {
    if let Some((_, theirs)) = server_of(kind) {
        crate::fg::put_away(before, theirs);
    }
}

/// Starts a local model server that is installed but not running. Its window, if it puts one up,
/// never takes the front from the app in use: LM Studio is started as its background service
/// (llmster), which has none, and a window that comes up anyway is minimised. Without `asked`
/// (the user pressed Start) each one is tried at most every two minutes, so one that does not come
/// up is not waited for on every request. True when it answers.
pub(super) fn start_server(kind: &str, asked: bool) -> bool {
    static TRIED: Mutex<Vec<(String, std::time::Instant)>> = Mutex::new(Vec::new());
    let Some((url, theirs)) = server_of(kind) else { return false };
    if cfg!(test) {
        return false;
    }
    // one start at a time: a request that comes while the server is being started for the words before it waits for that start
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.guard();
    // already up: a server that is busy loading a model can take longer to answer than a look
    // waits, and starting it again is what brought LM Studio's window up
    if listening(url) {
        return true;
    }
    {
        let mut tried = TRIED.guard();
        if !asked && tried.iter().any(|(k, t)| k == kind && t.elapsed() < Duration::from_secs(120)) {
            return false;
        }
        tried.retain(|(k, _)| k != kind);
        tried.push((kind.to_string(), std::time::Instant::now()));
    }
    let before = crate::fg::front_now();
    match kind {
        "lmstudio" => {
            let Some(lms) = lms_exe() else { return false };
            // the service first: `server start` alone opens LM Studio's window when nothing runs
            run_quiet(&lms, &["daemon", "up"], Duration::from_secs(20));
            crate::fg::put_away(before, theirs);
            run_quiet(&lms, &["server", "start"], Duration::from_secs(20));
        }
        _ => {
            let Some(exe) = ollama_exe() else { return false };
            // what FoolMoon started goes with FoolMoon
            if let Some(c) = spawn_quiet(&exe, &["serve"]) {
                crate::engine::tie_to_app(&c);
            }
        }
    }
    let mut up = false;
    for _ in 0..20 {
        crate::fg::put_away(before, theirs);
        if get_json(url).is_some() {
            up = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    // a window that comes up a moment after the server answers
    for _ in 0..10 {
        std::thread::sleep(Duration::from_millis(100));
        crate::fg::put_away(before, theirs);
    }
    up
}

/// When LM Studio was seen to come up; None when it was up before FoolMoon looked.
static UP: Mutex<(Option<bool>, Option<std::time::Instant>)> = Mutex::new((None, None));
fn seen(running: bool) {
    let mut g = UP.guard();
    if running && g.0 == Some(false) {
        g.1 = Some(std::time::Instant::now());
    }
    g.0 = Some(running);
}

/// LM Studio answers a quarter of a minute before it has read its own list of models. Asked in that time, the model chosen in
/// Settings seemed not to be there: another one was loaded in its place, thrown out again when the list was whole, and the right one
/// loaded after it. So for a while after LM Studio came up its list is waited for, before a model is picked.
pub(super) fn whole_list(mut providers: Vec<Provider>) -> Vec<Provider> {
    if cfg!(test) {
        return providers;
    }
    let s = crate::settings::stored();
    let mut last = std::time::Instant::now();
    loop {
        let up = UP.guard().1.map(|t| t.elapsed());
        if !waits(&s.moon_provider, &s.moon_model, &providers, up, last.elapsed()) || (BUSY.load(Ordering::Relaxed) && cancelled()) {
            return providers;
        }
        std::thread::sleep(Duration::from_millis(500));
        let now = detect();
        let models = |p: &[Provider]| p.iter().filter(|p| p.kind == "lmstudio").flat_map(|p| p.models.clone()).collect::<Vec<_>>();
        if models(&now) != models(&providers) {
            last = std::time::Instant::now();
        }
        providers = now;
    }
}
/// `up`: how long LM Studio has been up; `same`: how long its list has stayed as it is.
fn waits(kind: &str, model: &str, providers: &[Provider], up: Option<Duration>, same: Duration) -> bool {
    let Some(up) = up.filter(|_| matches!(kind, "" | "lmstudio") && providers.iter().any(|p| p.kind == "lmstudio" && p.running)) else { return false };
    if model.is_empty() {
        // any will do, but not one that is changed for a better one a moment later
        return up < Duration::from_secs(20) && same < Duration::from_secs(4) && kind == "lmstudio";
    }
    up < Duration::from_secs(40) && !providers.iter().any(|p| p.running && p.models.iter().any(|m| m == model))
}

/// Before a request: the local server it is going to use, started if it is installed but not
/// running. That is the one picked in Settings; with none picked, LM Studio or Ollama only when
/// no other model can answer. Nothing else is started: FoolMoon's own engine starts by itself
/// when its model is used, and a server nobody uses stays closed. True when one was started.
pub(super) fn start_for_request(providers: &[Provider]) -> bool {
    let chosen = crate::settings::stored().moon_provider;
    start_these(&chosen, providers, pick(providers).is_some())
}

/// The same for this choice.
pub(super) fn start_these(chosen: &str, providers: &[Provider], picked: bool) -> bool {
    let mut started = false;
    for k in to_start(chosen, providers, picked) {
        started |= start_server(k, false);
    }
    started
}

/// Which servers a request starts: the one chosen, or with none chosen LM Studio and Ollama only
/// when no model could be picked; of those, the ones installed and not running.
fn to_start(chosen: &str, providers: &[Provider], picked: bool) -> Vec<&'static str> {
    let kinds: &[&'static str] = match chosen {
        "lmstudio" => &["lmstudio"],
        "ollama" => &["ollama"],
        "" if !picked => &["lmstudio", "ollama"],
        _ => &[],
    };
    kinds.iter().copied().filter(|k| providers.iter().any(|p| p.kind == *k && p.installed && !p.running)).collect()
}

/// The user pressed Start on a server in Settings or on first run: that one, or every installed
/// one when none is named. Then the servers as they are now.
pub fn start(kind: &str) -> Vec<Provider> {
    for k in ["lmstudio", "ollama"] {
        if kind.is_empty() || kind == k {
            start_server(k, true);
        }
    }
    detect()
}

pub(super) fn is_chat_model(id: &str) -> bool {
    let l = id.fold();
    !(l.contains("embed") || l.contains("whisper") || l.contains("rerank"))
}

/// A model in Ollama's lists that can hold a conversation. Some that only turn text into vectors
/// do not say so in their names (bge-m3, all-minilm); Ollama gives their family, which is BERT's.
pub(super) fn ollama_chat(m: &Value) -> bool {
    let d = &m["details"];
    let bert = std::iter::once(&d["family"]).chain(d["families"].as_array().into_iter().flatten()).any(|f| f.as_str().is_some_and(|f| f.fold().contains("bert")));
    m["name"].as_str().is_some_and(is_chat_model) && !bert
}

/// Looks for local model servers; starts none (see start_server). FoolMoon's own engine comes
/// first once a model was downloaded with it; it starts on demand.
pub fn detect() -> Vec<Provider> {
    let mut out: Vec<Provider> = crate::engine::provider().into_iter().collect();
    // LM Studio
    let lms = lms_exe();
    let models = get_json("http://127.0.0.1:1234/v1/models");
    seen(models.is_some());
    if lms.is_some() || models.is_some() {
        let list = models.as_ref().and_then(|m| m["data"].as_array().cloned()).unwrap_or_default();
        out.push(Provider {
            kind: "lmstudio".into(),
            name: "LM Studio".into(),
            base: "http://127.0.0.1:1234/v1".into(),
            models: list.iter().filter_map(|m| m["id"].as_str().map(String::from)).filter(|m| is_chat_model(m)).collect(),
            running: models.is_some(),
            installed: true,
        });
    }
    // Ollama
    let oll = ollama_exe();
    let tags = get_json("http://127.0.0.1:11434/api/tags");
    if oll.is_some() || tags.is_some() {
        let list = tags.as_ref().and_then(|m| m["models"].as_array().cloned()).unwrap_or_default();
        out.push(Provider {
            kind: "ollama".into(),
            name: "Ollama".into(),
            base: "http://127.0.0.1:11434/v1".into(),
            models: list.iter().filter(|m| ollama_chat(m)).filter_map(|m| m["name"].as_str().map(String::from)).collect(),
            running: tags.is_some(),
            installed: true,
        });
    }
    out.extend(crate::servers::providers());
    out
}

/// Picks a model that handles tool calls well and fits ordinary PCs, unless the user chose one.
pub(super) fn pick(providers: &[Provider]) -> Option<(String, String)> {
    let s = crate::settings::stored();
    // the user's order, where its models are concerned
    if let Some(m) = s.moon_order.iter().find_map(|who| order::model_of(who, &s, providers)) {
        return Some(m);
    }
    pick_from(providers, &s.moon_provider, &s.moon_model)
}

/// The one chosen (`kind` and `model`, either empty for automatic), or the one that suits best.
pub(super) fn pick_from(providers: &[Provider], kind: &str, model: &str) -> Option<(String, String)> {
    if !model.is_empty() {
        if let Some(p) = providers.iter().find(|p| p.running && (kind.is_empty() || p.kind == kind) && p.models.iter().any(|m| m == model)) {
            return Some((p.base.clone(), model.to_string()));
        }
    }
    // a server added by address, chosen without a model: the one set for it, or its first
    if crate::servers::is_custom(kind) {
        if let Some(p) = providers.iter().find(|p| p.kind == kind && p.running && !p.models.is_empty()) {
            return Some((p.base.clone(), p.models[0].clone()));
        }
    }
    const PREF: &[&str] = &["qwen3.5-9b", "qwen3.5", "qwen3-8b", "qwen3", "qwen2.5", "llama3.1", "llama3.2", "gemma", "mistral", "phi"];
    // this PC's own servers first; one added by address only when none of them runs
    let (local, added): (Vec<&Provider>, Vec<&Provider>) = providers.iter().filter(|p| p.running && !p.models.is_empty()).partition(|p| !crate::servers::is_custom(&p.kind));
    // The model Settings suggests for this PC, when it is here. On a 24 GB card that is the 27B
    // one, which the list below passes over as too big for an ordinary PC.
    let best = crate::models::best("agent", &crate::models::pc()).id.fold();
    for p in &local {
        if let Some(m) = p.models.iter().find(|m| m.fold() == best) {
            return Some((p.base.clone(), m.clone()));
        }
    }
    for want in PREF {
        for p in &local {
            if let Some(m) = p.models.iter().find(|m| m.fold().contains(want) && !m.fold().contains("27b") && !m.fold().contains("r1")) {
                return Some((p.base.clone(), m.clone()));
            }
        }
    }
    // Otherwise a model its server says can call tools, then one it says nothing about. A model
    // it says cannot is taken only when there is nothing else: DeepSeek R1 8B, which LM Studio
    // lists without tool use, called a tool for 8 of 65 everyday commands and talked instead.
    let told: Vec<(&Provider, &String, Option<bool>)> = local.iter().flat_map(|p| p.models.iter().map(move |m| (*p, m, calls_tools(&p.base, m)))).collect();
    let chosen = told.iter().find(|t| t.2 == Some(true)).or_else(|| told.iter().find(|t| t.2.is_none()));
    if let Some((p, m, _)) = chosen {
        return Some((p.base.clone(), (*m).clone()));
    }
    local.first().or(added.first()).map(|p| (p.base.clone(), p.models[0].clone()))
}

/// Whether a server on this PC says a model can call tools. LM Studio lists "tool_use" for a
/// model that can and nothing for one that cannot; Ollama shows "tools" among what a model does.
/// None when the server does not say.
fn calls_tools(base: &str, model: &str) -> Option<bool> {
    let root = base.trim_end_matches("/v1");
    if root.ends_with(":11434") {
        let v = quick().post(&format!("{root}/api/show")).send_json(json!({"model": model})).ok().and_then(|mut r| r.body_mut().read_json::<Value>().ok())?;
        says_tools(&v, false)
    } else if root.ends_with(":1234") {
        says_tools(&get_json(&format!("{root}/api/v0/models/{model}"))?, true)
    } else {
        None
    }
}

/// What a model's details say about calling tools. `lm_studio`: no list at all means it cannot.
fn says_tools(v: &Value, lm_studio: bool) -> Option<bool> {
    match v["capabilities"].as_array() {
        Some(c) => Some(c.iter().any(|x| x == "tool_use" || x == "tools")),
        None => (lm_studio && v["id"].is_string()).then_some(false),
    }
}

/// Why no model could be picked, and where to fix it: the server chosen in Settings and what it
/// answered, when it is one added by address; otherwise that a model is still to be downloaded.
pub(super) fn none_reason(providers: &[Provider]) -> String {
    reason_for(providers, &crate::settings::stored().moon_provider, crate::servers::problem)
}

fn reason_for(providers: &[Provider], chosen: &str, problem: impl Fn(&str) -> String) -> String {
    let tr = crate::tools::tr();
    if let Some(p) = providers.iter().find(|p| crate::servers::is_custom(&p.kind) && p.kind == chosen) {
        let why = problem(chosen.trim_start_matches("custom:"));
        let why = if why.is_empty() { if tr { "model listesi boş".to_string() } else { "it lists no model".to_string() } } else { why };
        return if tr {
            format!("{} kullanılamadı: {why} Ayarlar ▸ MoonAgent'tan kontrol edebilirsin.", p.name)
        } else {
            format!("Couldn't use {}: {why} You can check it in Settings ▸ MoonAgent.", p.name)
        };
    }
    if providers.is_empty() {
        crate::tools::t(
            "Henüz bir model yok. Ayarlar ▸ MoonAgent’tan önerilen modeli tek tıkla indir; LM Studio ya da Ollama varsa onları da kendim bulurum.",
            "There is no model yet. Download the suggested one with one click in Settings ▸ MoonAgent; I also find LM Studio or Ollama on my own.",
        )
    } else {
        crate::tools::t(
            "LM Studio/Ollama bulundu ama indirilmiş bir sohbet modeli yok. Ayarlar ▸ MoonAgent’tan tek tıkla bir model indirebilirsin.",
            "LM Studio/Ollama found, but no chat model is downloaded. You can download one with one click in Settings ▸ MoonAgent.",
        )
    }
}

/// For the eval runner (evals.rs): the model a task would go to now, or the one named.
pub(crate) fn eval_model(want: Option<&str>) -> Option<(String, String)> {
    // only what already runs: an eval never starts a server or loads a model by itself
    let providers: Vec<Provider> = detect().into_iter().filter(|p| p.kind != crate::engine::KIND || listening(&format!("{}/models", p.base))).collect();
    match want {
        Some(w) => providers.iter().find(|p| p.running && p.models.iter().any(|m| m == w)).map(|p| (p.base.clone(), w.to_string())),
        None => pick(&providers),
    }
}

/// For the eval runner: the tools the model calls first for `text`, with MoonAgent's real
/// instructions and tools, asked again as a turn asks when the reply only says it is about to act.
/// Nothing is run and nothing is remembered.
pub(crate) fn eval_turn(base: &str, model: &str, text: &str) -> Result<(String, Vec<(String, Value)>), String> {
    crate::guard::new_turn();
    crate::guard::asked(text);
    let msgs = vec![json!({"role":"system","content": system_prompt()}), json!({"role":"user","content": format!("{}
{text}", context_note(text))})];
    let (mut said, mut calls) = complete(base, model, &msgs)?;
    let aim = crate::fixes::tool_for(text).filter(|t| t != "look_up" && crate::perms::refused(t).is_none());
    if strayed(aim.as_deref(), &calls) {
        let (s, c) = complete_with(base, model, &msgs, aim.as_deref().unwrap_or_default())?;
        if !c.is_empty() {
            (said, calls) = (s, c);
        }
    } else if calls.is_empty() && announces(&said) {
        (said, calls) = complete_calling(base, model, &msgs)?;
    }
    Ok((said, calls.into_iter().map(|c| (c.name.clone(), crate::tools::typed_args(&c.name, parse_args(&c.args)))).collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ollamas_models_that_only_make_vectors_are_not_offered_for_conversation() {
        let m = |name: &str, family: &str| json!({"name": name, "details": {"family": family, "families": [family]}});
        assert!(ollama_chat(&m("qwen3:8b", "qwen3")) && ollama_chat(&m("llama3.2:latest", "llama")) && ollama_chat(&json!({"name": "gemma4:e4b"})));
        assert!(!ollama_chat(&m("bge-m3:latest", "bert")) && !ollama_chat(&m("all-minilm:latest", "bert")) && !ollama_chat(&m("snowflake", "nomic-bert")));
        assert!(!ollama_chat(&m("nomic-embed-text:latest", "nomic-bert")) && !ollama_chat(&m("qwen3-embedding:8b", "qwen3")));
        assert!(!ollama_chat(&json!({"details": {}})));
    }

    /// LM Studio's list, two seconds after it came up, had gemma in it and not the model chosen in Settings.
    #[test]
    fn a_list_that_is_not_whole_yet_is_waited_for() {
        let with = |m: &[&str]| vec![Provider { models: m.iter().map(|m| m.to_string()).collect(), ..prov("lmstudio", "LM Studio", true) }];
        let s = |n: u64| Duration::from_secs(n);
        let (some, all) = (with(&["gemma-4-e4b-it"]), with(&["gemma-4-e4b-it", "qwen/qwen3.5-9b"]));
        assert!(waits("lmstudio", "qwen/qwen3.5-9b", &some, Some(s(2)), s(2)) && waits("", "qwen/qwen3.5-9b", &some, Some(s(14)), s(14)));
        assert!(!waits("lmstudio", "qwen/qwen3.5-9b", &all, Some(s(2)), s(0)));
        // deleted since: after a while something else answers, and on a server that was up all along at once
        assert!(!waits("lmstudio", "qwen/qwen3.5-9b", &some, Some(s(41)), s(41)) && !waits("lmstudio", "qwen/qwen3.5-9b", &some, None, s(0)));
        // none chosen: until the list stands still
        assert!(waits("lmstudio", "", &some, Some(s(2)), s(1)) && !waits("lmstudio", "", &some, Some(s(6)), s(5)));
        assert!(!waits("ollama", "x", &some, Some(s(2)), s(0)) && !waits("lmstudio", "x", &[prov("lmstudio", "", false)], Some(s(2)), s(0)));
    }

    #[test]
    fn only_what_runs_on_this_pc_is_here() {
        let at = |base: &str, m: &[&str]| Provider { base: base.into(), models: m.iter().map(|m| m.to_string()).collect(), ..prov("ollama", "Ollama", true) };
        let h = turns::here(vec![at("http://127.0.0.1:11434/v1", &["qwen3:8b", "gpt-oss:120b-cloud", "glm-5:cloud"]), at("https://api.example.com/v1", &["big"]), at("http://192.168.1.9:1234/v1", &["near"])]);
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].models, ["qwen3:8b"]);
    }

    fn prov(kind: &str, name: &str, running: bool) -> Provider {
        Provider { kind: kind.into(), name: name.into(), base: String::new(), models: vec![], running, installed: true }
    }

    /// A chosen service that cannot be used is named with what it answered, not taken for a
    /// missing download.
    #[test]
    fn the_chosen_service_says_why_it_cannot_be_used() {
        let list = [prov("lmstudio", "LM Studio", true), prov("custom:ab", "Anthropic", false)];
        let said = reason_for(&list, "custom:ab", |id| if id == "ab" { "The key was not accepted (401).".into() } else { String::new() });
        assert!(said.contains("Anthropic") && said.contains("(401)") && said.contains("MoonAgent"), "{said}");
        // another provider chosen, or none: the download advice as before
        assert!(reason_for(&list, "lmstudio", |_| String::new()).contains("LM Studio/Ollama"));
        assert!(reason_for(&[], "", |_| String::new()).contains("Settings ▸ MoonAgent") || reason_for(&[], "", |_| String::new()).contains("Ayarlar ▸ MoonAgent"));
    }

    /// A model's details say whether it calls tools, as LM Studio and Ollama write them.
    #[test]
    fn a_server_says_which_models_call_tools() {
        assert_eq!(says_tools(&json!({"id":"qwen/qwen3.5-9b","type":"vlm","capabilities":["tool_use"]}), true), Some(true));
        assert_eq!(says_tools(&json!({"id":"deepseek/deepseek-r1-0528-qwen3-8b","type":"llm","state":"loaded"}), true), Some(false));
        assert_eq!(says_tools(&json!({"capabilities":["completion","tools","vision"]}), false), Some(true));
        assert_eq!(says_tools(&json!({"capabilities":["completion"]}), false), Some(false));
        // an older Ollama that does not list them, or no answer worth reading
        assert_eq!(says_tools(&json!({"modelfile":"…"}), false), None);
        assert_eq!(says_tools(&json!({"error":"model not found"}), true), None);
    }

    #[test]
    fn a_request_starts_only_the_server_it_uses() {
        let both = [prov("lmstudio", "LM Studio", false), prov("ollama", "Ollama", false)];
        assert_eq!(to_start("lmstudio", &both, false), ["lmstudio"]);
        assert_eq!(to_start("ollama", &both, true), ["ollama"]);
        // FoolMoon's own engine, a hosted service or a server added by address starts no other
        for chosen in ["foolmoon", "openai", "custom:1"] {
            assert!(to_start(chosen, &both, false).is_empty(), "{chosen}");
        }
        // nothing chosen: only when no model can answer otherwise
        assert!(to_start("", &both, true).is_empty());
        assert_eq!(to_start("", &both, false), ["lmstudio", "ollama"]);
        // one already running, or not installed, is left alone
        assert!(to_start("lmstudio", &[prov("lmstudio", "LM Studio", true)], false).is_empty());
        assert!(to_start("lmstudio", &[prov("ollama", "Ollama", false)], false).is_empty());
        // and the tests never start one
        assert!(!start_server("lmstudio", true));
    }
}

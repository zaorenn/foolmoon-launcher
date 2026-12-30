//! Model servers the user adds by address: LM Studio or Ollama on another computer in the house,
//! or a hosted service with the user's own key (OpenAI, OpenRouter, NVIDIA, Groq, Gemini, Anthropic,
//! DeepSeek, Mistral, or anything else that speaks the OpenAI chat API).
//!
//! The list is kept in servers.json next to the settings. Keys are kept in Windows Credential
//! Manager under "FoolMoon/server/<id>", never in a file, and are only sent to the address they
//! were entered for.

use crate::Lock;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Default, Debug, PartialEq)]
#[serde(default)]
pub struct Server {
    pub id: String,
    pub name: String,
    /// OpenAI-compatible base URL, ending before "/chat/completions" (".../v1" for most).
    pub base: String,
    /// The model to use there; empty = the first one it lists.
    pub model: String,
}

/// What a server answered when its models were listed.
#[derive(Serialize, Clone, Default, Debug)]
pub struct Probe {
    pub ok: bool,
    pub models: Vec<String>,
    /// Why it could not be used, in words for the user ("" when ok).
    pub error: String,
}

const PREFIX: &str = "custom:";

/// The provider kind a server shows up as, next to "lmstudio" and "ollama".
pub fn kind(id: &str) -> String {
    format!("{PREFIX}{id}")
}

pub fn is_custom(kind: &str) -> bool {
    kind.starts_with(PREFIX)
}

static LIST: Mutex<Option<Vec<Server>>> = Mutex::new(None);

fn file() -> PathBuf {
    crate::store::dir().join("servers.json")
}

pub fn all() -> Vec<Server> {
    LIST.guard().get_or_insert_with(|| crate::store::read(&file()).unwrap_or_default()).clone()
}

fn store(list: Vec<Server>) -> Result<(), String> {
    let f = file();
    if let Some(dir) = f.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    crate::store::write(&f, &serde_json::to_vec_pretty(&list).unwrap_or_default()).map_err(|e| e.to_string())?;
    *LIST.guard() = Some(list);
    forget();
    Ok(())
}

fn t(tr: &str, en: &str) -> String {
    if crate::tools::tr() { tr.into() } else { en.into() }
}

/// The address as it should be called: a scheme added when missing ("192.168.1.20:1234"),
/// "/v1" added when there is no path, and a pasted ".../chat/completions" or "/models" taken off.
pub fn normalize(base: &str) -> String {
    let mut b = base.trim().trim_end_matches('/').to_string();
    for tail in ["/chat/completions", "/completions", "/models"] {
        if let Some(cut) = b.strip_suffix(tail) {
            b = cut.trim_end_matches('/').to_string();
        }
    }
    if !b.contains("://") {
        b = format!("{}://{b}", if private_host(host_of(&b)) { "http" } else { "https" });
    }
    let path = b.split("://").nth(1).and_then(|r| r.find('/').map(|i| &r[i..])).unwrap_or("");
    if path.is_empty() {
        b.push_str("/v1");
    }
    b
}

/// The host of an address with or without its scheme: "192.168.1.20" from
/// "http://192.168.1.20:1234/v1", "[::1]" from "[::1]:8080".
fn host_of(addr: &str) -> &str {
    let rest = addr.split_once("://").map_or(addr, |x| x.1);
    let rest = rest.split('/').next().unwrap_or("");
    let rest = rest.rsplit_once('@').map_or(rest, |x| x.1);
    if rest.starts_with('[') {
        return rest.find(']').map_or(rest, |i| &rest[..=i]);
    }
    rest.split(':').next().unwrap_or("")
}

/// A host on this PC or the home network, which plain http may reach: localhost, 127.*, 10.*,
/// 192.168.*, 172.16–31.*, 169.254.*, a ".local" name or a bare PC name. "172.217.x.x" and
/// "localhost.example.com" are on the internet and get https.
fn private_host(host: &str) -> bool {
    let h = host.to_ascii_lowercase();
    if h == "localhost" || h == "[::1]" || h.ends_with(".local") || (!h.contains('.') && !h.starts_with('[') && !h.is_empty()) {
        return true;
    }
    let Ok(ip) = h.parse::<std::net::Ipv4Addr>() else { return false };
    let o = ip.octets();
    ip.is_loopback() || o[0] == 10 || (o[0] == 192 && o[1] == 168) || (o[0] == 172 && (16..=31).contains(&o[1])) || (o[0] == 169 && o[1] == 254)
}

/// The address belongs to this computer.
pub fn on_this_pc(base: &str) -> bool {
    let host = host_of(base);
    host == "localhost" || host == "[::1]" || host.parse::<std::net::Ipv4Addr>().is_ok_and(|ip| ip.is_loopback())
}

/* ---------- keys ---------- */

fn target(id: &str) -> String {
    let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect();
    format!("FoolMoon/server/{id}")
}

/// The key saved for a server, if any.
pub fn key(id: &str) -> Option<String> {
    cred_read(&target(id))
}

/// Saves a server's key; an empty one removes it.
pub fn set_key(id: &str, key: &str) -> Result<(), String> {
    cred_write(&target(id), key)
}

/// A secret kept in Windows' Credential Manager under `target`, if there is one.
pub fn cred_read(target: &str) -> Option<String> {
    use windows::Win32::Security::Credentials::{CredFree, CredReadW, CREDENTIALW, CRED_TYPE_GENERIC};
    let mut p: *mut CREDENTIALW = std::ptr::null_mut();
    unsafe {
        CredReadW(&windows::core::HSTRING::from(target), CRED_TYPE_GENERIC, None, &mut p).ok()?;
        let c = &*p;
        // a credential saved empty by another tool has no blob at all
        if c.CredentialBlob.is_null() || c.CredentialBlobSize == 0 {
            CredFree(p as *const _);
            return None;
        }
        let bytes = std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec();
        CredFree(p as *const _);
        String::from_utf8(bytes).ok().filter(|k| !k.is_empty())
    }
}

/// Keeps a secret in Windows' Credential Manager; an empty one removes it.
pub fn cred_write(target: &str, key: &str) -> Result<(), String> {
    use windows::Win32::Security::Credentials::{CredDeleteW, CredWriteW, CREDENTIALW, CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC};
    let name = windows::core::HSTRING::from(target);
    if key.is_empty() {
        let _ = unsafe { CredDeleteW(&name, CRED_TYPE_GENERIC, None) };
        return Ok(());
    }
    let user = windows::core::HSTRING::from("FoolMoon");
    let blob = key.as_bytes();
    let cred = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: windows::core::PWSTR(name.as_ptr() as *mut _),
        UserName: windows::core::PWSTR(user.as_ptr() as *mut _),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_ptr() as *mut u8,
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&cred, 0) }.map_err(|e| e.message().to_string())
}

/// The key to send with a request to `base`, when it is one of the user's servers.
pub fn key_for(base: &str) -> Option<String> {
    if base == crate::engine::BASE {
        return Some(crate::engine::key().to_string());
    }
    all().into_iter().filter(|s| s.base == base).find_map(|s| key(&s.id))
}

/// A request to `base` with the user's key for it, if it has one.
pub fn authed<B>(req: ureq::RequestBuilder<B>, base: &str) -> ureq::RequestBuilder<B> {
    match key_for(base) {
        Some(k) => req.header("Authorization", &format!("Bearer {k}")),
        None => req,
    }
}

/// A connection to `base`: this computer answers at once; another one, or a service on the
/// internet, gets a few seconds to connect.
pub fn agent_for(base: &str, total: Duration) -> ureq::Agent {
    let connect = if on_this_pc(base) { Duration::from_millis(900) } else { Duration::from_secs(5) };
    ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_connect(Some(connect)).timeout_global(Some(total)).http_status_as_error(false).build().into()
}

/* ---------- models ---------- */

/// Chat models only: services list their speech, image and embedding models too.
fn is_chat(id: &str) -> bool {
    let l = id.to_lowercase();
    !["embed", "whisper", "rerank", "tts", "dall-e", "moderation", "audio", "realtime", "transcribe", "image", "imagen", "veo", "davinci", "babbage", "aqa", "nvclip", "retriever", "guard", "-pii", "detector", "calibration", "riva-", "starcoder"].iter().any(|w| l.contains(w))
}

/// What a service's error answer says, without its JSON around it: OpenAI's, Anthropic's and
/// Gemini's shapes, or the start of the text when it is not JSON.
fn service_says(body: &str) -> String {
    let all: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    // Gemini wraps its error in a list
    let v = if all.is_array() { &all[0] } else { &all };
    let said = [&v["error"]["message"], &v["error"], &v["message"], &v["detail"]].into_iter().find_map(|x| x.as_str().map(str::to_string));
    said.unwrap_or_else(|| body.chars().take(200).collect()).trim().to_string()
}

/// A failed model list in words: a refused key (Gemini answers a bad one with 400), a used-up
/// quota, or what the service said.
fn probe_error(code: u16, body: &str) -> String {
    let said = service_says(body);
    let low = said.to_lowercase();
    let key = matches!(code, 401 | 403) || (code == 400 && (low.contains("api key") || low.contains("api_key") || low.contains("authentication")));
    let tail = if said.is_empty() { String::new() } else { format!(" {said}") };
    if key {
        t(&format!("Anahtar kabul edilmedi ({code}).{tail}"), &format!("The key was not accepted ({code}).{tail}"))
    } else if code == 429 {
        t(&format!("Servis şu an istekleri sınırlıyor ya da kota doldu (429).{tail}"), &format!("The service is limiting requests or the quota is used up (429).{tail}"))
    } else {
        format!("HTTP {code}:{tail}")
    }
}

/// A request MoonAgent sent that the model server turned down, in words: a refused key or a
/// used-up quota say where to look; anything else gives what the server said, not its JSON.
pub fn chat_error(code: u16, body: &str) -> String {
    let said = service_says(body);
    let tail = if said.is_empty() { String::new() } else { format!(": {said}") };
    let low = said.to_lowercase();
    if matches!(code, 401 | 403) || (code == 400 && (low.contains("api key") || low.contains("api_key") || low.contains("authentication"))) {
        t(&format!("Model servisi anahtarı kabul etmedi ({code}){tail}. Ayarlar ▸ MoonAgent'ta, «Başka bir bilgisayar ya da kendi API anahtarın» bölümünden anahtarı kontrol et."), &format!("The model service didn't accept the key ({code}){tail}. Check it in Settings ▸ MoonAgent, under “Another computer, or your own API key”."))
    } else if code == 429 && low.contains("free-models-per-day") {
        t("OpenRouter'ın ücretsiz modeller için günlük sınırı doldu; yarın yeniden açılır. Beklemeden devam etmek için Ayarlar ▸ MoonAgent'ta başka bir model seç.", "OpenRouter's daily limit for free models is used up; it opens again tomorrow. To go on now, pick another model in Settings ▸ MoonAgent.")
    } else if code == 429 {
        t(&format!("Model servisi şu an istekleri sınırlıyor ya da kota doldu (429){tail}. Biraz sonra yeniden dene."), &format!("The model service is limiting requests or the quota is used up (429){tail}. Try again in a little while."))
    } else {
        t(&format!("Model sunucusu bir hata döndürdü (HTTP {code}){tail}"), &format!("The model server answered with an error (HTTP {code}){tail}"))
    }
}

/// Whether `base` is on the internet rather than this PC or the home network.
pub fn hosted(base: &str) -> bool {
    base.trim().to_ascii_lowercase().starts_with("https://") && !on_this_pc(base)
}

/// Where a service whose model list answers without a key checks the key itself: OpenRouter lists
/// its models for anyone, so a wrong key looked fine until the first message was turned down.
fn key_check(base: &str) -> Option<String> {
    base.contains("openrouter.ai").then(|| format!("{base}/key"))
}

/// Whether the key opens the service, where neither the list nor a page of its own says so: NVIDIA gives its list to anyone. A message
/// with nothing in it is turned down for the key before it is for being empty, so nothing is used up.
fn key_refused(base: &str, key: &str) -> Option<String> {
    if !base.contains("integrate.api.nvidia.com") {
        return None;
    }
    let body = serde_json::json!({ "model": "z-ai/glm-5.3-flash", "messages": [], "max_tokens": 1 });
    let mut r = agent_for(base, Duration::from_secs(8)).post(&format!("{base}/chat/completions")).header("Authorization", &format!("Bearer {key}")).send_json(&body).ok()?;
    let code = r.status().as_u16();
    matches!(code, 401 | 403).then(|| probe_error(code, &r.body_mut().read_to_string().unwrap_or_default()))
}

/// Whether a listed model can call tools, where the service says so (OpenRouter does): without them MoonAgent can only talk.
fn uses_tools(m: &Value) -> bool {
    m["supported_parameters"].as_array().is_none_or(|p| p.iter().any(|x| x == "tools"))
}

/// OpenRouter's mark for a model that costs nothing.
pub fn costs_nothing(model: &str) -> bool {
    model.ends_with(":free") || model == FREE
}

/// OpenRouter's own pick among the free models that can do what the request needs.
const FREE: &str = "openrouter/free";

/// What to ask instead when a free model is full or gone: another free one, never one that costs.
pub fn stand_in(base: &str, model: &str, code: u16) -> Option<&'static str> {
    (base.contains("openrouter.ai") && model.ends_with(":free") && matches!(code, 404 | 429 | 502 | 503)).then_some(FREE)
}

/// Lists the models at `base` and says plainly what went wrong if it could not.
pub fn probe(base: &str, key: Option<&str>) -> Probe {
    let base = normalize(base);
    let mut req = agent_for(&base, Duration::from_secs(8)).get(&format!("{base}/models"));
    if let Some(k) = key.filter(|k| !k.is_empty()) {
        req = req.header("Authorization", &format!("Bearer {k}"));
        // Anthropic's own model list asks for its header and version beside the OpenAI-style one
        if base.contains("api.anthropic.com") {
            req = req.header("x-api-key", k).header("anthropic-version", "2023-06-01");
        }
    }
    let mut r = match req.call() {
        Ok(r) => r,
        Err(e) => {
            let lan = !base.starts_with("https://");
            let why = if lan {
                t(
                    &format!("Bağlanılamadı ({e}). Diğer bilgisayarda sunucu açık mı, ağda paylaşılıyor mu (LM Studio: Developer ▸ Serve on Local Network; Ollama: OLLAMA_HOST=0.0.0.0) ve güvenlik duvarı izin veriyor mu?"),
                    &format!("Could not connect ({e}). Is the server running on the other computer, shared on the network (LM Studio: Developer ▸ Serve on Local Network; Ollama: OLLAMA_HOST=0.0.0.0), and allowed through its firewall?"),
                )
            } else {
                t(&format!("Bağlanılamadı: {e}"), &format!("Could not connect: {e}"))
            };
            return Probe { ok: false, models: vec![], error: why };
        }
    };
    let code = r.status().as_u16();
    match code {
        200 => {
            let v: Value = r.body_mut().read_json().unwrap_or(Value::Null);
            let list = v["data"].as_array().or(v["models"].as_array()).cloned().unwrap_or_default();
            let mut models: Vec<String> = list.iter().filter(|m| uses_tools(m)).filter_map(|m| m["id"].as_str().or(m["name"].as_str()).map(|s| s.trim_start_matches("models/").to_string())).filter(|m| is_chat(m)).collect();
            models.sort();
            // what costs nothing first, so it is not lost among hundreds
            models.sort_by_key(|m| !costs_nothing(m));
            let nvidia = base.contains("integrate.api.nvidia.com");
            if key_check(&base).is_some() || nvidia {
                let Some(k) = key.filter(|k| !k.is_empty()) else {
                    return Probe { ok: false, models: vec![], error: t("Bu servis bir API anahtarı istiyor.", "This service needs an API key.") };
                };
                if let Some(error) = key_refused(&base, k) {
                    return Probe { ok: false, models: vec![], error };
                }
                // only a refusal counts: a key check that can't be reached leaves the list as it is
                if let Some(Ok(mut r)) = key_check(&base).map(|url| agent_for(&base, Duration::from_secs(8)).get(&url).header("Authorization", &format!("Bearer {k}")).call()) {
                    let code = r.status().as_u16();
                    if matches!(code, 401 | 403) {
                        let body = r.body_mut().read_to_string().unwrap_or_default();
                        return Probe { ok: false, models: vec![], error: probe_error(code, &body) };
                    }
                }
            }
            Probe { ok: true, models, error: String::new() }
        }
        // some services have no model list; the model is then typed in by hand
        404 | 405 => Probe { ok: true, models: vec![], error: t("Bu adres model listesi vermiyor; model adını elle yaz.", "This address gives no model list; type the model's name.") },
        _ => {
            let body = r.body_mut().read_to_string().unwrap_or_default();
            Probe { ok: false, models: vec![], error: probe_error(code, &body) }
        }
    }
}

static CACHE: Mutex<Option<HashMap<String, (Instant, Probe)>>> = Mutex::new(None);

/// A server's models, asked at most once a minute (each turn looks for models).
fn cached(s: &Server) -> Probe {
    let key_id = format!("{}|{}", s.id, s.base);
    if let Some((at, p)) = CACHE.guard().as_ref().and_then(|m| m.get(&key_id)) {
        if at.elapsed() < Duration::from_secs(60) {
            return p.clone();
        }
    }
    let p = probe(&s.base, key(&s.id).as_deref());
    CACHE.guard().get_or_insert_with(HashMap::new).insert(key_id, (Instant::now(), p.clone()));
    p
}

/// Forgets what servers answered, after one was added, changed or removed.
pub fn forget() {
    CACHE.guard().take();
}

/// The user's servers as providers. One whose model list is missing is still usable with the
/// model typed in for it.
pub fn providers() -> Vec<crate::moon::Provider> {
    all()
        .into_iter()
        .filter(|s| !s.base.is_empty())
        .map(|s| {
            let p = cached(&s);
            let mut models = p.models.clone();
            if !s.model.is_empty() {
                models.retain(|m| m != &s.model);
                models.insert(0, s.model.clone());
            }
            crate::moon::Provider {
                kind: kind(&s.id),
                name: if s.name.trim().is_empty() { host(&s.base) } else { s.name.clone() },
                base: s.base.clone(),
                running: p.ok && !models.is_empty(),
                installed: true,
                models,
            }
        })
        .collect()
}

/// Why a server cannot be used right now ("" when it can), for Settings.
pub fn problem(id: &str) -> String {
    all().into_iter().find(|s| s.id == id).map(|s| cached(&s).error).unwrap_or_default()
}

fn host(base: &str) -> String {
    base.split("://").nth(1).and_then(|r| r.split('/').next()).unwrap_or(base).to_string()
}

/* ---------- adding and removing ---------- */

/// Adds or changes a server. `key`: None keeps the saved one, "" removes it.
pub fn save(mut s: Server, key: Option<String>) -> Result<Server, String> {
    s.base = normalize(&s.base);
    if s.base.len() < 12 {
        return Err(t("Bir adres yaz, örneğin 192.168.1.20:1234.", "Enter an address, for example 192.168.1.20:1234."));
    }
    s.name = s.name.trim().to_string();
    s.model = s.model.trim().to_string();
    if s.id.is_empty() {
        s.id = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0));
    }
    if let Some(k) = key {
        set_key(&s.id, k.trim())?;
    }
    let mut list = all();
    // one entry for an address: with two, whose key goes out would be a guess
    if let Some(x) = list.iter().find(|x| x.base == s.base && x.id != s.id) {
        return Err(t(&format!("Bu adres zaten ekli: {}. Onu düzenle.", x.name), &format!("That address is already added: {}. Edit that one.", x.name)));
    }
    match list.iter_mut().find(|x| x.id == s.id) {
        Some(x) => *x = s.clone(),
        None => list.push(s.clone()),
    }
    store(list)?;
    Ok(s)
}

pub fn remove(id: &str) {
    let _ = set_key(id, "");
    let mut list = all();
    list.retain(|s| s.id != id);
    let _ = store(list);
    let mut st = crate::settings::get();
    let had = st.moon_order.len();
    st.moon_order.retain(|w| *w != kind(id));
    if st.moon_provider == kind(id) {
        st.moon_provider.clear();
        st.moon_model.clear();
        crate::settings::set(st);
    } else if st.moon_order.len() != had {
        crate::settings::set(st);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_refused_key_reads_the_same_whichever_service_refused_it() {
        let refused = |code: u16| t(&format!("Anahtar kabul edilmedi ({code})."), &format!("The key was not accepted ({code})."));
        // Gemini answers a bad key with 400, Anthropic and OpenAI with 401
        let gemini = r#"{"error":{"code":400,"message":"Please pass a valid API key","status":"INVALID_ARGUMENT"}}"#;
        assert_eq!(probe_error(400, gemini), format!("{} Please pass a valid API key", refused(400)));
        let anthropic = r#"{"type":"error","error":{"type":"authentication_error","message":"invalid x-api-key"}}"#;
        assert_eq!(probe_error(401, anthropic), format!("{} invalid x-api-key", refused(401)));
        let quota = probe_error(429, r#"{"error":{"message":"You exceeded your current quota"}}"#);
        assert!(quota.contains("(429). You exceeded") && !quota.contains('{'), "{quota}");
        // any other answer says what the service said, not its JSON
        assert_eq!(probe_error(500, r#"{"detail":"upstream down"}"#), "HTTP 500: upstream down");
        assert_eq!(probe_error(502, "Bad Gateway"), "HTTP 502: Bad Gateway");
        assert_eq!(service_says(r#"[{"error":{"code":400,"message":"Penalty is not enabled","status":"INVALID_ARGUMENT"}}]"#), "Penalty is not enabled");
        assert_eq!(probe_error(400, r#"{"error":"model is required"}"#), "HTTP 400: model is required");
        // the same refusal during a conversation says where the key is set
        let during = chat_error(400, gemini);
        assert!(during.contains("(400): Please pass a valid API key") && during.contains("MoonAgent"), "{during}");
        assert!(!chat_error(500, r#"{"error":{"message":"overloaded"}}"#).contains('{'));
        assert!(hosted("https://api.openai.com/v1") && !hosted("http://192.168.1.20:1234/v1") && !hosted("https://localhost:8443/v1"));
    }

    #[test]
    fn addresses_are_made_whole() {
        assert_eq!(normalize("192.168.1.20:1234"), "http://192.168.1.20:1234/v1");
        assert_eq!(normalize(" http://192.168.1.20:11434/ "), "http://192.168.1.20:11434/v1");
        assert_eq!(normalize("desktop-pc:1234"), "http://desktop-pc:1234/v1");
        // public addresses that only look local get https, so a key never goes out in the clear
        assert_eq!(normalize("172.217.3.4:8080"), "https://172.217.3.4:8080/v1");
        assert_eq!(normalize("localhost.example.com"), "https://localhost.example.com/v1");
        assert_eq!(normalize("172.20.0.5:1234"), "http://172.20.0.5:1234/v1");
        assert!(on_this_pc("http://[::1]:1234/v1") && on_this_pc("http://127.0.0.1:1234") && !on_this_pc("http://localhost.example.com"));
        assert_eq!(normalize("https://api.openai.com"), "https://api.openai.com/v1");
        assert_eq!(normalize("api.groq.com/openai/v1"), "https://api.groq.com/openai/v1");
        assert_eq!(normalize("https://openrouter.ai/api/v1/chat/completions"), "https://openrouter.ai/api/v1");
        assert_eq!(normalize("https://generativelanguage.googleapis.com/v1beta/openai/"), "https://generativelanguage.googleapis.com/v1beta/openai");
    }

    #[test]
    fn only_chat_models_are_listed() {
        assert!(is_chat("gpt-4.1-mini") && is_chat("qwen/qwen3-8b") && is_chat("claude-sonnet-4-5"));
        assert!(!is_chat("text-embedding-3-small") && !is_chat("whisper-1") && !is_chat("gpt-4o-mini-tts") && !is_chat("dall-e-3"));
        assert!(is_chat("qwen/qwen4-35b-a3b") && !is_chat("nvidia/llama-3.2-nemoretriever-1b-vlm-embed-v1") && !is_chat("nvidia/llama-3.1-nemotron-safety-guard-8b-v3"));
    }

    #[test]
    fn this_pc_is_told_from_others() {
        assert!(on_this_pc("http://127.0.0.1:1234/v1") && on_this_pc("http://localhost:11434/v1"));
        assert!(!on_this_pc("http://192.168.1.20:1234/v1") && !on_this_pc("https://api.openai.com/v1"));
    }

    /// Writes to Credential Manager, so only where nobody is working.
    #[test]
    fn keys_round_trip_through_credential_manager() {
        if !crate::procs::desktop_tests() {
            return;
        }
        let id = format!("test-{}", std::process::id());
        set_key(&id, "sk-test-123").unwrap();
        assert_eq!(key(&id).as_deref(), Some("sk-test-123"));
        let saved = LIST.guard().replace(vec![Server { id: id.clone(), base: "http://10.0.0.9:1234/v1".into(), ..Default::default() }]);
        assert_eq!(key_for("http://10.0.0.9:1234/v1").as_deref(), Some("sk-test-123"));
        assert_eq!(key_for("http://127.0.0.1:1234/v1"), None);
        *LIST.guard() = saved;
        set_key(&id, "").unwrap();
        assert_eq!(key(&id), None);
    }

    #[test]
    fn a_service_with_an_open_model_list_has_its_key_checked() {
        assert_eq!(key_check("https://openrouter.ai/api/v1").as_deref(), Some("https://openrouter.ai/api/v1/key"));
        for base in ["https://api.openai.com/v1", "https://api.anthropic.com/v1", "http://192.168.1.5:1234/v1"] {
            assert!(key_check(base).is_none(), "{base} refuses a wrong key itself");
        }
    }

    /// Run by hand: `cargo test real_services_turn_down_a_made_up_key -- --ignored --nocapture`.
    /// Asks each hosted service Settings offers for its models with a key that cannot be anyone's,
    /// so the words a refused key gets are checked against what each service really answers.
    #[test]
    #[ignore]
    fn real_services_turn_down_a_made_up_key() {
        let services = [
            ("OpenAI", "https://api.openai.com/v1"),
            ("OpenRouter", "https://openrouter.ai/api/v1"),
            ("Groq", "https://api.groq.com/openai/v1"),
            ("Gemini", "https://generativelanguage.googleapis.com/v1beta/openai"),
            ("Anthropic", "https://api.anthropic.com/v1"),
            ("xAI", "https://api.x.ai/v1"),
            ("DeepSeek", "https://api.deepseek.com/v1"),
            ("Mistral", "https://api.mistral.ai/v1"),
        ];
        let mut wrong = Vec::new();
        for (name, base) in services {
            let p = probe(base, Some("sk-made-up-0000000000000000000000000000"));
            let refused = p.error.contains("not accepted") || p.error.contains("kabul edilmedi");
            println!("{name}: ok={} refused={refused} | {}", p.ok, p.error.chars().take(140).collect::<String>());
            if !refused {
                wrong.push(name);
            }
        }
        assert!(wrong.is_empty(), "not read as a refused key: {wrong:?}");
    }

    /// Run by hand with the test above: a message sent with a made-up key reads as a refused key
    /// at every service, in the words MoonAgent says it with.
    #[test]
    #[ignore]
    fn real_services_turn_down_a_message_with_a_made_up_key() {
        let services = [
            ("OpenAI", "https://api.openai.com/v1", "gpt-5-mini"),
            ("OpenRouter", "https://openrouter.ai/api/v1", "openai/gpt-5-mini"),
            ("Groq", "https://api.groq.com/openai/v1", "llama-3.3-70b-versatile"),
            ("Gemini", "https://generativelanguage.googleapis.com/v1beta/openai", "gemini-2.5-flash"),
            ("Anthropic", "https://api.anthropic.com/v1", "claude-sonnet-4-5"),
            ("xAI", "https://api.x.ai/v1", "grok-4"),
            ("DeepSeek", "https://api.deepseek.com/v1", "deepseek-chat"),
            ("Mistral", "https://api.mistral.ai/v1", "mistral-medium-latest"),
            ("NVIDIA", "https://integrate.api.nvidia.com/v1", "z-ai/glm-5.3-flash"),
        ];
        let mut wrong = Vec::new();
        for (name, base, model) in services {
            let body = serde_json::json!({"model": model, "messages": [{"role": "user", "content": "hi"}], "max_tokens": 1});
            let mut r = agent_for(base, Duration::from_secs(15)).post(&format!("{base}/chat/completions")).header("Authorization", "Bearer sk-made-up-0000000000000000000000000000").send_json(&body).expect(name);
            let code = r.status().as_u16();
            let said = chat_error(code, &r.body_mut().read_to_string().unwrap_or_default());
            let refused = said.contains("didn't accept the key") || said.contains("anahtarı kabul etmedi");
            println!("{name}: {code} refused={refused} | {}", said.chars().take(120).collect::<String>());
            if !refused {
                wrong.push(name);
            }
        }
        assert!(wrong.is_empty(), "not read as a refused key: {wrong:?}");
    }
}

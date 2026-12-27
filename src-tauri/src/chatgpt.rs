//! The user's own ChatGPT account, to talk and nothing else: OpenAI's "Sign in with ChatGPT" for programs that run on the user's PC.
//!
//! - The user signs in on OpenAI's page, in their own browser. FoolMoon sees no password; it gets tokens for what was agreed to, kept
//!   sealed on this PC (chatgpt.dat) and sent to OpenAI alone.
//! - What is said counts against the user's own plan. By OpenAI's rules this is open to everybody and never part of what is paid for.
//! - Only what the user says in this chat is sent, and what was said before in it: no tools, no screen, nothing said to MoonAgent.

use crate::cloud_way::{word, Came, Door};
use crate::moon::cancelled;
use crate::tools::{enc, t};
use crate::{packs, servers, vault, Lock};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::Digest;
use std::io::{BufRead, BufReader, Read};
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

const ISSUER: &str = "https://auth.openai.com";
const API: &str = "https://api.openai.com/v1";
/// Stands in for this PC's own name until it is given one, the first time.
const FIRST: &str = "dynamic_agent_client";
const PLAN: &str = "chatgpt.tokens.use.direct";
const SCOPE: &str = "openid profile email offline_access resource.invoke chatgpt.tokens.use.direct";
/// So much of the conversation goes along, in characters.
const LOOK_BACK: usize = 40_000;

#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// This PC, by a number that says nothing about it.
    host: String,
    /// The name this PC was given for the account; stays after signing out, so that coming back is the same connection.
    client: String,
    sub: String,
    email: String,
    id_token: String,
    access: String,
    refresh: String,
    /// The access token works until then (seconds since 1970).
    until: u64,
    model: String,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
/// One at a time: a refresh token works once.
static TURN: Mutex<()> = Mutex::new(());
/// What the user gave along with a message, while FoolMoon runs: (the conversation, [the message, what came with it]).
static GIVEN: Mutex<(String, Vec<(String, Vec<Value>)>)> = Mutex::new((String::new(), Vec::new()));
/// The largest picture and the longest text it is given.
const PICTURE: u64 = 12 << 20;
const TEXT: usize = 200_000;

fn file() -> PathBuf {
    crate::store::dir().join("chatgpt.dat")
}
fn now() -> u64 {
    crate::chats::now_ms() / 1000
}
fn kept() -> Kept {
    KEPT.guard().get_or_insert_with(|| vault::read(&file()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()).clone()
}
fn keep(k: Kept) -> Result<(), String> {
    vault::write_sealed(&file(), &serde_json::to_vec(&k).unwrap_or_default()).map_err(|e| e.to_string())?;
    *KEPT.guard() = Some(k);
    Ok(())
}
/// Signed in here, by this way.
pub fn connected() -> bool {
    !kept().refresh.is_empty()
}

/* ---------- signing in ---------- */

fn uuid() -> String {
    let mut b = crate::cloud::random::<16>();
    b[6] = b[6] & 0x0f | 0x40;
    b[8] = b[8] & 0x3f | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("urn:uuid:{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

fn form(of: &[(&str, &str)]) -> String {
    of.iter().map(|(k, v)| format!("{k}={}", enc(v))).collect::<Vec<_>>().join("&")
}

/// The page to open: a first sign-in asks for a name for this PC, a later one brings the name it has.
fn page(door: &Door, nonce: &str, k: &Kept) -> String {
    let (back, challenge) = (door.back(), door.challenge());
    let mut q = vec![("response_type", "code"), ("redirect_uri", &back), ("scope", SCOPE), ("resource", API), ("state", &door.state), ("nonce", nonce), ("code_challenge_method", "S256"), ("code_challenge", &challenge), ("ext_agent_host_id", &k.host)];
    if k.client.is_empty() {
        q.extend([("client_id", FIRST), ("agent_name_hint", "FoolMoon")]);
    } else {
        q.push(("client_id", &k.client));
        if !k.id_token.is_empty() {
            q.push(("id_token_hint", &k.id_token));
        }
        if !k.email.is_empty() {
            q.push(("login_hint", &k.email));
        }
    }
    format!("{ISSUER}/api/accounts/authorize?{}", form(&q))
}

fn unreachable(e: impl std::fmt::Display) -> String {
    t(&format!("OpenAI'a ulaşılamadı: {e}"), &format!("Could not reach OpenAI: {e}"))
}

/// Asks for tokens. The error is OpenAI's own word for it.
fn tokens(issuer: &str, of: &[(&str, &str)]) -> Result<Value, (u16, String)> {
    let mut r = servers::agent_for(issuer, Duration::from_secs(25))
        .post(&format!("{issuer}/api/accounts/oauth/token"))
        .header("content-type", "application/x-www-form-urlencoded")
        .send(form(of))
        .map_err(|e| (0, unreachable(e)))?;
    let (code, v) = (r.status().as_u16(), r.body_mut().read_json::<Value>().unwrap_or(Value::Null));
    if code == 200 && v["access_token"].is_string() {
        return Ok(v);
    }
    let e = &v["error"];
    let why = e.as_str().or(e["code"].as_str()).unwrap_or("").to_string();
    // what OpenAI says of it, for the log; nothing that was sent is written down
    let mut said = v["error_description"].as_str().or(e["message"].as_str()).unwrap_or("").to_string();
    for (_, x) in of.iter().filter(|(_, x)| x.len() > 20) {
        said = said.replace(x, "…");
    }
    crate::logs::write("foolmoon", &format!("chatgpt: no token ({code} {why}): {}", said.chars().take(200).collect::<String>()));
    Err((code, why))
}

/// Whether `sig` under `text` was made with the key (n, e): RSA and SHA-256, by Windows' own hand.
fn signed(text: &str, sig: &[u8], n: &[u8], e: &[u8]) -> bool {
    use windows::Win32::Security::Cryptography::*;
    let mut blob = Vec::new();
    for x in [BCRYPT_RSAPUBLIC_MAGIC.0, n.len() as u32 * 8, e.len() as u32, n.len() as u32, 0, 0] {
        blob.extend_from_slice(&x.to_le_bytes());
    }
    blob.extend_from_slice(e);
    blob.extend_from_slice(n);
    let hash = sha2::Sha256::digest(text.as_bytes());
    let how = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
    let mut key = BCRYPT_KEY_HANDLE::default();
    unsafe {
        if BCryptImportKeyPair(BCRYPT_RSA_ALG_HANDLE, None, BCRYPT_RSAPUBLIC_BLOB, &mut key, &blob, 0).is_err() {
            return false;
        }
        let ok = BCryptVerifySignature(key, Some(&how as *const _ as *const _), &hash, sig, BCRYPT_PAD_PKCS1).is_ok();
        let _ = BCryptDestroyKey(key);
        ok
    }
}

/// Who signed in, once the token proves to be OpenAI's, for this PC, for this very sign-in and still good.
fn who(token: &str, keys: &Value, client: &str, nonce: &str, now: u64) -> Option<(String, String)> {
    let (text, sig) = token.rsplit_once('.')?;
    let (head, body) = text.split_once('.')?;
    let part = |s: &str| serde_json::from_slice::<Value>(&packs::b64url_decode(s)?).ok();
    let (head, body) = (part(head)?, part(body)?);
    if head["alg"] != "RS256" {
        return None;
    }
    let key = keys["keys"].as_array()?.iter().find(|k| k["kid"] == head["kid"] && k["kty"] == "RSA")?;
    let num = |k: &str| packs::b64url_decode(key[k].as_str()?);
    if !signed(text, &packs::b64url_decode(sig)?, &num("n")?, &num("e")?) {
        return None;
    }
    let aud = &body["aud"];
    let ours = aud == client || aud.as_array().is_some_and(|a| a.iter().any(|x| x == client));
    (body["iss"] == ISSUER && ours && body["nonce"] == nonce && body["exp"].as_u64()? > now).then_some(())?;
    Some((body["sub"].as_str().filter(|s| !s.is_empty())?.to_string(), body["email"].as_str().unwrap_or("").to_string()))
}

fn take(k: &mut Kept, v: &Value) {
    let s = |f: &str| v[f].as_str().unwrap_or("").to_string();
    k.access = s("access_token");
    k.until = now() + v["expires_in"].as_u64().unwrap_or(3600);
    if v["refresh_token"].is_string() {
        k.refresh = s("refresh_token");
    }
}

fn failed(why: &str) -> String {
    t(&format!("ChatGPT'ye bağlanılamadı. {why}"), &format!("Could not connect to ChatGPT. {why}"))
}
enum Asked {
    Got(Value),
    GivenUp,
    TooLate,
    NotTaken(String),
}
/// Once through the browser: the page, the code it comes back with, and the tokens for it. `k` has this PC's name afterwards.
fn through(issuer: &str, k: &mut Kept, nonce: &mut String, open: &dyn Fn(&str) -> Result<(), String>) -> Result<Asked, String> {
    let door = Door::at("/auth/callback").map_err(|e| e.to_string())?;
    *nonce = word();
    open(&page(&door, nonce, k))?;
    let code = match door.wait(crate::tools::tr()) {
        Came::Code(c) => c,
        Came::No(_) => return Err(t(&format!("ChatGPT sayfasında izin verilmedi. {}", NO_PLAN.0), &format!("It was not allowed on ChatGPT's page. {}", NO_PLAN.1))),
        Came::GivenUp => return Ok(Asked::GivenUp),
        Came::TooLate => return Ok(Asked::TooLate),
    };
    let given = door.issued.borrow().clone();
    k.client = named(&k.client, &given).ok_or_else(|| failed(&t("Kayıt tamamlanmadı, yeniden dene.", "Signing up was not finished, try again.")))?;
    match tokens(issuer, &[("grant_type", "authorization_code"), ("client_id", &k.client), ("code", &code), ("code_verifier", &door.secret), ("redirect_uri", &door.back()), ("resource", API)]) {
        Ok(v) => Ok(Asked::Got(v)),
        Err((0, why)) => Err(why),
        Err((c, why)) if why == "invalid_grant" => Ok(Asked::NotTaken(format!("{why} ({c})"))),
        Err((c, why)) => Err(failed(&format!("{why} ({c})"))),
    }
}
/// OpenAI's page itself says when a plan has no part in this; nothing on this side can change that.
const NO_PLAN: (&str, &str) = (
    "Sayfada “A required permission is unavailable” yazıyorsa OpenAI bu hesabın planında buna izin vermiyor.",
    "If the page says “A required permission is unavailable”, OpenAI does not allow this on the account's plan.",
);
/// What there is to do when OpenAI does not finish the sign-in; its own page says no without coming back here.
fn refused(why: &str) -> String {
    let why = if why.is_empty() { String::new() } else { format!(" [{why}]") };
    failed(&t(
        &format!("OpenAI girişi tamamlamadı. {} Yazmıyorsa yeniden dene; sayfa iki kez açılırsa ikisinde de aynı hesabı ve aynı çalışma alanını seç.{why}", NO_PLAN.0),
        &format!("OpenAI did not finish the sign-in. {} If it does not, try again; if the page opens twice, choose the same account and the same workspace both times.{why}", NO_PLAN.1),
    ))
}
/// OpenAI's rule: a code that is not taken is thrown away, and it is asked again, once, under the name this PC was just given. That
/// name belongs to the account and workspace chosen on the first page: with another one, the second page refuses. None: it was given up.
fn asks(issuer: &str, k: &mut Kept, nonce: &mut String, open: &dyn Fn(&str) -> Result<(), String>) -> Result<Option<Value>, String> {
    for last in [false, true] {
        match through(issuer, k, nonce, open)? {
            Asked::Got(v) => return Ok(Some(v)),
            Asked::GivenUp if !last => return Ok(None),
            Asked::TooLate if !last => return Err(t("Tarayıcıdan yanıt gelmedi. Yeniden dene.", "Nothing came back from the browser. Try again.")),
            Asked::NotTaken(_) if !last => {}
            Asked::NotTaken(why) => return Err(refused(&why)),
            Asked::GivenUp | Asked::TooLate => return Err(refused("")),
        }
    }
    Ok(None)
}
/// The name to go on with: the one that came with the code the first time, afterwards always the same one.
fn named(had: &str, given: &str) -> Option<String> {
    match (had, given) {
        ("", "" | FIRST) => None,
        ("", g) => Some(g.into()),
        (h, g) => (g.is_empty() || g == h).then(|| h.into()),
    }
}

/// Opens the browser, waits for it to come back, and is signed in. Some(true): for the first time with this account.
fn sign_in(other: bool) -> Result<Option<bool>, String> {
    crate::veil::shut()?;
    let mut k = kept();
    if k.host.is_empty() {
        k.host = uuid();
        keep(k.clone())?;
    }
    if other {
        k = Kept { host: k.host, ..Default::default() };
    }
    let first = k.sub.is_empty();
    if first {
        // a name from a sign-in that never finished is tied to what was chosen then, and would shut every other account out for good
        k.client.clear();
    }
    let mut nonce = String::new();
    let round = std::cell::Cell::new(0);
    let open = |url: &str| {
        if round.replace(round.get() + 1) > 0 {
            crate::moon::emit("chatgpt-again", Value::Null);
        }
        crate::shell::open_web(url)
    };
    let Some(v) = asks(ISSUER, &mut k, &mut nonce, &open)? else { return Ok(None) };
    let keys: Value = servers::agent_for(ISSUER, Duration::from_secs(15)).get(&format!("{ISSUER}/.well-known/jwks.json")).call().map_err(unreachable)?.body_mut().read_json().unwrap_or(Value::Null);
    let id = v["id_token"].as_str().unwrap_or("");
    let Some((sub, email)) = who(id, &keys, &k.client, &nonce, now()) else {
        return Err(failed(&t("Gelen yanıtın OpenAI'dan geldiği doğrulanamadı.", "The answer could not be proved to be OpenAI's.")));
    };
    if !first && !k.sub.is_empty() && k.sub != sub {
        return Err(failed(&t("Başka bir hesapla giriş yaptın. «Başka hesap» ile bağlan.", "You signed in with another account. Use “Another account”.")));
    }
    if !v["scope"].as_str().unwrap_or("").split(' ').any(|s| s == PLAN) {
        return Err(failed(&t("ChatGPT planını kullanma izni verilmedi.", "Using your ChatGPT plan was not allowed.")));
    }
    take(&mut k, &v);
    if k.refresh.is_empty() {
        return Err(failed(""));
    }
    (k.sub, k.email, k.id_token) = (sub, email, id.to_string());
    keep(k)?;
    *GIVEN.guard() = Default::default();
    Ok(Some(first))
}

/// These say that the sign-in is over; anything else may pass.
fn over(why: &str) -> bool {
    matches!(why, "invalid_grant" | "invalid_refresh_token" | "token_expired" | "refresh_token_expired" | "refresh_token_invalidated" | "refresh_token_reused")
}
fn again() -> String {
    t("ChatGPT oturumun kapanmış. Ayarlar ▸ MoonAgent'tan yeniden bağlan.", "Your ChatGPT sign-in has ended. Connect again in Settings ▸ MoonAgent.")
}

/// A token that works; a new one when the old is about to end, or when `anew`.
fn token(anew: bool) -> Result<String, String> {
    let _turn = TURN.guard();
    let mut k = kept();
    if k.refresh.is_empty() {
        return Err(again());
    }
    if !anew && k.until > now() + 120 {
        return Ok(k.access);
    }
    match tokens(ISSUER, &[("grant_type", "refresh_token"), ("client_id", &k.client), ("refresh_token", &k.refresh), ("resource", API)]) {
        Ok(v) => {
            take(&mut k, &v);
            let a = k.access.clone();
            keep(k)?;
            Ok(a)
        }
        Err((_, why)) if over(&why) => {
            (k.access, k.refresh, k.until) = Default::default();
            keep(k)?;
            Err(again())
        }
        Err((0, why)) => Err(why),
        Err((code, why)) => Err(unreachable(format!("{why} ({code})"))),
    }
}

/* ---------- talking ---------- */

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Model {
    slug: String,
    name: String,
}
fn listed(v: &Value) -> Vec<Model> {
    let of = |m: &Value| Some(Model { slug: m["slug"].as_str()?.into(), name: m["display_name"].as_str().or(m["slug"].as_str())?.into() });
    v["models"].as_array().into_iter().flatten().filter(|m| m["visibility"] == "list").filter_map(of).collect()
}
fn models(api: &str, token: &str) -> Result<Vec<Model>, Fail> {
    let mut r = servers::agent_for(api, Duration::from_secs(15)).get(&format!("{api}/models")).header("authorization", &format!("Bearer {token}")).call().map_err(|e| Fail { said: unreachable(e), ..Default::default() })?;
    if r.status().as_u16() != 200 {
        return Err(Fail::of(r.status().as_u16(), &r.body_mut().read_to_string().unwrap_or_default()));
    }
    Ok(listed(&r.body_mut().read_json().unwrap_or(Value::Null)))
}

#[derive(Default, Debug, PartialEq)]
struct Fail {
    status: u16,
    code: String,
    said: String,
}
impl Fail {
    fn of(status: u16, body: &str) -> Fail {
        let v: Value = serde_json::from_str(body).unwrap_or(Value::Null);
        Fail::from(status, if v["error"].is_object() { &v["error"] } else { &v })
    }
    fn from(status: u16, e: &Value) -> Fail {
        Fail { status, code: e["code"].as_str().unwrap_or("").into(), said: e["message"].as_str().or(e["detail"].as_str()).unwrap_or("").chars().take(300).collect() }
    }
    fn words(&self) -> String {
        match self.code.as_str() {
            "subscription_sharing_usage_limit_exceeded" => t("ChatGPT planının ya da FoolMoon'a ayırdığın payın sınırına geldin. ChatGPT ▸ Ayarlar ▸ Kullanım'dan bakabilirsin.", "You have reached the limit of your ChatGPT plan, or the one you set for FoolMoon. See ChatGPT ▸ Settings ▸ Usage."),
            "subscription_sharing_user_not_eligible" => t("Bu ChatGPT hesabının planı başka uygulamalarda kullanılamıyor.", "This ChatGPT account's plan cannot be used in other apps."),
            "subscription_sharing_usage_unavailable" | "subscription_sharing_user_unavailable" => t("ChatGPT şu an yanıt vermiyor. Biraz sonra yeniden dene.", "ChatGPT does not answer at the moment. Try again in a little while."),
            _ if self.status == 0 && !self.said.is_empty() => self.said.clone(),
            _ => {
                let more = [self.said.as_str(), self.code.as_str()].into_iter().find(|x| !x.is_empty()).map(|x| format!(": {x}")).unwrap_or_default();
                let n = if self.status > 0 { format!(" ({})", self.status) } else { String::new() };
                t(&format!("ChatGPT yanıt veremedi{n}{more}"), &format!("ChatGPT could not answer{n}{more}"))
            }
        }
    }
}

/// Reads the answer as it comes. It is whole only when OpenAI says so; `say` gives false when nobody listens any more.
fn hear(from: impl Read, mut say: impl FnMut(&str) -> bool) -> Result<(), Fail> {
    for line in BufReader::new(from).lines() {
        let line = line.map_err(|e| Fail { said: unreachable(e), ..Default::default() })?;
        let Some(v) = line.strip_prefix("data:").and_then(|d| serde_json::from_str::<Value>(d.trim()).ok()) else { continue };
        match v["type"].as_str().unwrap_or("") {
            "response.output_text.delta" | "response.refusal.delta" => {
                if !say(v["delta"].as_str().unwrap_or("")) {
                    return Ok(());
                }
            }
            "response.completed" => return Ok(()),
            // cut at its longest: what was said stands
            "response.incomplete" => return Ok(()),
            "response.failed" => return Err(Fail::from(0, &v["response"]["error"])).map_err(|f| Fail { said: if f.code.is_empty() { f.said } else { String::new() }, ..f }),
            "error" => return Err(Fail::from(0, if v["error"].is_object() { &v["error"] } else { &v })),
            _ => {}
        }
    }
    Err(Fail { said: t("Yanıt yarıda kesildi.", "The answer broke off."), ..Default::default() })
}

fn send(api: &str, token: &str, body: &Value, say: impl FnMut(&str) -> bool) -> Result<(), Fail> {
    let mut r = servers::agent_for(api, Duration::from_secs(300)).post(&format!("{api}/responses")).header("authorization", &format!("Bearer {token}")).header("accept", "text/event-stream").send_json(body).map_err(|e| Fail { said: unreachable(e), ..Default::default() })?;
    if r.status().as_u16() != 200 {
        return Err(Fail::of(r.status().as_u16(), &r.body_mut().read_to_string().unwrap_or_default()));
    }
    hear(r.body_mut().as_reader(), say)
}

/// What was said, as far back as fits, and the new message.
fn input(before: &[(bool, String)], text: &str, given: &[(String, Vec<Value>)]) -> Vec<Value> {
    let with = |s: &str| match given.iter().rev().find(|(t, _)| t == s) {
        Some((_, parts)) => json!(std::iter::once(json!({"type": "input_text", "text": s})).chain(parts.iter().cloned()).collect::<Vec<_>>()),
        None => json!(s),
    };
    let mut room = LOOK_BACK.saturating_sub(text.len());
    let fits = before.iter().rev().take_while(|(_, s)| { let ok = s.len() <= room; room = room.saturating_sub(s.len()); ok }).count();
    let mut out: Vec<Value> = before[before.len() - fits..].iter().map(|(me, s)| if *me { json!({"role": "user", "content": with(s)}) } else { json!({"role": "assistant", "content": s}) }).collect();
    out.push(json!({"role": "user", "content": with(text)}));
    out
}

fn b64(b: &[u8]) -> String {
    let mut s = crate::packs::b64url_encode(b).replace('-', "+").replace('_', "/");
    while !s.len().is_multiple_of(4) {
        s.push('=');
    }
    s
}

/// A file the user put into the chat, as OpenAI takes it: a picture as it is, anything else as the text in it.
fn part(path: &str) -> Result<Value, String> {
    let p = std::path::Path::new(path);
    let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
    let no = |tr: &str, en: &str| Err(format!("{name}: {}", t(tr, en)));
    let size = std::fs::metadata(p).map_err(|e| format!("{name}: {e}"))?;
    if !size.is_file() || size.len() > PICTURE {
        return no("12 MB'tan küçük bir dosya olmalı.", "it must be a file smaller than 12 MB.");
    }
    let bytes = std::fs::read(p).map_err(|e| format!("{name}: {e}"))?;
    let kind = match &bytes[..] {
        [0x89, b'P', b'N', b'G', ..] => "png",
        [0xFF, 0xD8, 0xFF, ..] => "jpeg",
        [b'G', b'I', b'F', b'8', ..] => "gif",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        _ => "",
    };
    if !kind.is_empty() {
        return Ok(json!({"type": "input_image", "image_url": format!("data:image/{kind};base64,{}", b64(&bytes))}));
    }
    let wide = bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]);
    if !wide && bytes.iter().take(8000).any(|b| *b == 0) || bytes.starts_with(b"%PDF") {
        return no("ChatGPT'ye yalnız resim ve düz yazı dosyası verilebiliyor.", "only pictures and plain text files can be given to ChatGPT.");
    }
    let text = crate::text::decode(&bytes, None);
    let cut: String = text.chars().take(TEXT).collect();
    let more = if cut.len() < text.len() { "\n[the rest was left out: too long]" } else { "" };
    Ok(json!({"type": "input_text", "text": format!("The file {name}:\n\n{cut}{more}")}))
}

fn tell(event: &str, more: Value) {
    let mut v = json!({"agent": crate::acp::CHAT});
    if let (Some(a), Value::Object(b)) = (v.as_object_mut(), more) {
        a.extend(b);
    }
    crate::moon::emit(event, v);
}

/// One message to ChatGPT; its words go to the windows as they come. How it ended, and the whole of what was said.
pub fn ask(text: &str, files: &[String]) -> Result<(String, String), String> {
    let here = crate::moon::outside::conversation();
    let before = crate::moon::outside::between(crate::acp::CHAT);
    let parts = files.iter().take(8).map(|f| part(f)).collect::<Result<Vec<_>, _>>()?;
    let given = {
        let mut g = GIVEN.guard();
        if g.0 != here {
            *g = (here, Vec::new());
        }
        if !parts.is_empty() {
            g.1.push((text.to_string(), parts));
        }
        g.1.clone()
    };
    let (tx, rx) = channel::<Result<String, Option<String>>>();
    let line = text.to_string();
    // (on a thread of its own: "stop" is heard while OpenAI thinks)
    std::thread::Builder::new()
        .name("chatgpt".into())
        .spawn(move || {
            let go = || -> Result<(), String> {
                let mut key = token(false)?;
                let mut model = kept().model;
                if model.is_empty() {
                    model = models(API, &key).map_err(|f| f.words())?.first().map(|m| m.slug.clone()).ok_or_else(|| t("Bu hesapta kullanılabilecek model yok.", "This account has no model to use."))?;
                }
                let body = json!({"model": model, "instructions": crate::moon::outside::preface(crate::acp::CHAT), "input": input(&before, &line, &given), "store": false, "stream": true});
                let mut r = send(API, &key, &body, |w| tx.send(Ok(w.to_string())).is_ok());
                if matches!(&r, Err(f) if f.status == 401) {
                    key = token(true)?;
                    r = send(API, &key, &body, |w| tx.send(Ok(w.to_string())).is_ok());
                }
                r.map_err(|f| f.words())
            };
            let _ = tx.send(Err(go().err()));
        })
        .map_err(|e| e.to_string())?;
    let mut said = String::new();
    let end = loop {
        match rx.recv_timeout(Duration::from_millis(60)) {
            Ok(Ok(w)) => {
                tell("acp-update", json!({"update": {"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": w}}}));
                said.push_str(&w);
            }
            Ok(Err(None)) => break "end_turn",
            Ok(Err(Some(why))) => return Err(why),
            Err(RecvTimeoutError::Timeout) if !cancelled() => continue,
            Err(RecvTimeoutError::Timeout) => break "cancelled",
            Err(RecvTimeoutError::Disconnected) => return Err(t("Yanıt yarıda kesildi.", "The answer broke off.")),
        }
        if cancelled() {
            break "cancelled";
        }
    };
    Ok((end.into(), said.trim().to_string()))
}

/* ---------- for Settings ---------- */

fn state() -> Value {
    let k = kept();
    json!({"on": !k.refresh.is_empty(), "email": k.email, "model": k.model})
}
async fn work<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn chatgpt_state() -> Value {
    state()
}
/// `other`: with another account than before. `null`: the wait was given up. `first`: the user is told once whose plan is used.
#[tauri::command]
pub async fn chatgpt_connect(app: AppHandle, other: bool) -> Result<Option<Value>, String> {
    let r = work(move || sign_in(other)).await;
    if !matches!(r, Ok(None)) {
        if let Some(w) = app.get_webview_window("settings") {
            let _ = w.set_focus();
        }
    }
    let Some(first) = r? else { return Ok(None) };
    let _ = app.emit("agents-changed", ());
    let mut s = state();
    s["first"] = json!(first);
    Ok(Some(s))
}
/// Signs out here, and tells OpenAI so. False: it could not be told, and the user can do it on ChatGPT's page.
#[tauri::command]
pub async fn chatgpt_leave(app: AppHandle) -> Result<bool, String> {
    let told = work(|| {
        let _turn = TURN.guard();
        let mut k = kept();
        let (refresh, client) = (std::mem::take(&mut k.refresh), k.client.clone());
        (k.access, k.id_token, k.until) = Default::default();
        keep(k)?;
        *GIVEN.guard() = Default::default();
        let ask = || servers::agent_for(ISSUER, Duration::from_secs(8)).post(&format!("{ISSUER}/api/accounts/oauth/revoke")).header("content-type", "application/x-www-form-urlencoded").send(form(&[("token", &refresh), ("token_type_hint", "refresh_token"), ("client_id", &client)])).is_ok_and(|r| r.status().is_success());
        Ok(refresh.is_empty() || ask() || ask())
    })
    .await?;
    let _ = app.emit("agents-changed", ());
    Ok(told)
}
#[tauri::command]
pub async fn chatgpt_models() -> Result<Vec<Model>, String> {
    work(|| models(API, &token(false)?).map_err(|f| f.words())).await
}
#[tauri::command]
pub fn chatgpt_model(model: String) -> Result<(), String> {
    let _turn = TURN.guard();
    keep(Kept { model, ..kept() })
}

#[cfg(test)]
mod tests {
    use super::*;

    const N: &str = "ibGGMfyIGJb_8HJ_DP3ZmSMSvvnOJ8KGcX8Q4XK2teO4PdENmeO79PO3gLl09QhA_rgOPyJuETDK3_1tf0YjdGs6W7f8ytJDeWLCsuFSXg_8Dewwapotl7lVSkB651kaAJ4cSrs7v74sm5Qx-iIkfVsieIPykasJSsTIIHo5F-Y6xfPDXARvIRmleZI2-eh0rHbgjkzQYeWNozux4j8d7H6s8xWH0nsfrWLJ105oQqcFMCw6pIxSUI1CvHSsuqJ7OUMFC0ab7AscilBZHIxroiNsPTyJITIHVF1wwyir2qDinWLgQDN0XOevjDTAaRznBRM1OtpgnhX-c4PLX-IzZw";
    const TOKEN: &str = "eyJhbGciOiJSUzI1NiIsImtpZCI6ImsxIiwidHlwIjoiSldUIn0.eyJpc3MiOiJodHRwczovL2F1dGgub3BlbmFpLmNvbSIsImF1ZCI6ImFwcF8xIiwic3ViIjoidTEiLCJlbWFpbCI6ImFAZXhhbXBsZS5jb20iLCJub25jZSI6Im4xIiwiZXhwIjoxODAwMDAwNjAwfQ.N-TG8HEKNhBWr922Dpvfod4qC3DvyNATt94RM7sReD9XJdAtG4PuLyKXxfSCgGTr9Ozf5mtDjc7StJ3Mbmdg1IoSd2CrZmhRY7YEPoc0DskuJAcJv82MSFdo0bnCLY7KTPc1-U4KTFEmDPG4Sl_KrdX6ZfQAVXk3H2avFp2GDTPmkzhAsarzq0TI-22ApXqTCEZeS6B1QuKoL9HXrjafBKoDmAaADSySU2B_nsBNiq9nqNaF3x8504011uu95zrwbhgXVaiM9hSLDK759y93WTC9PAnZzBzhhRjuYLA8jGThw4xP_YcpwzTyoB42l1PgNe3KGrIOnSzIb5BGstAOlg";

    #[test]
    fn only_openais_own_word_says_who_it_is() {
        let keys = json!({"keys": [{"kty": "RSA", "kid": "k0", "n": "AQAB", "e": "AQAB"}, {"kty": "RSA", "kid": "k1", "n": N, "e": "AQAB"}]});
        let ok = |tok: &str, client: &str, nonce: &str, at: u64| who(tok, &keys, client, nonce, at);
        assert_eq!(ok(TOKEN, "app_1", "n1", 1_800_000_000), Some(("u1".into(), "a@example.com".into())));
        // for another program, another sign-in, or too old
        assert!(ok(TOKEN, "app_2", "n1", 1_800_000_000).is_none() && ok(TOKEN, "app_1", "n2", 1_800_000_000).is_none() && ok(TOKEN, "app_1", "n1", 1_800_000_600).is_none());
        // changed on the way: other words under the same signature, or no signature asked for
        let (text, sig) = TOKEN.rsplit_once('.').unwrap();
        let (head, body) = text.split_once('.').unwrap();
        let other = packs::b64url_encode(String::from_utf8(packs::b64url_decode(body).unwrap()).unwrap().replace("u1", "u2").as_bytes());
        let none = packs::b64url_encode(br#"{"alg":"none","kid":"k1"}"#);
        for bad in [format!("{head}.{other}.{sig}"), format!("{none}.{body}."), format!("{text}."), String::new(), "a.b.c".into()] {
            assert!(ok(&bad, "app_1", "n1", 1_800_000_000).is_none(), "{bad}");
        }
    }

    #[test]
    fn the_first_sign_in_asks_for_a_name_and_a_later_one_brings_it() {
        let _turn = crate::cloud_way::turn();
        let door = Door::at("/auth/callback").unwrap();
        let mut k = Kept { host: uuid(), ..Default::default() };
        assert!(k.host.starts_with("urn:uuid:") && k.host.len() == 45 && k.host.as_bytes()[23] == b'4', "{}", k.host);
        let p = page(&door, "n", &k);
        assert!(p.contains("client_id=dynamic_agent_client&agent_name_hint=FoolMoon") && p.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A") && p.contains("%2Fauth%2Fcallback") && !p.contains(&door.secret), "{p}");
        (k.client, k.id_token) = ("oaiapp_1".into(), "tok".into());
        let p = page(&door, "n", &k);
        assert!(p.contains("client_id=oaiapp_1&id_token_hint=tok") && !p.contains("agent_name_hint"), "{p}");
    }

    /// A stand-in for OpenAI and for the browser: every code is looked at as the real one does, and the first `refused` are not taken.
    /// `shut`: the second page refuses and never comes back, and the user gives up.
    fn signing_in(refused: usize, shut: bool) -> (Result<Option<Value>, String>, Kept, Vec<String>) {
        use std::cell::RefCell;
        use std::collections::HashMap;
        use std::io::Write;
        use std::net::{TcpListener, TcpStream};
        let read = |q: &str| -> HashMap<String, String> { q.split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.into(), String::from_utf8(packs::percent_decode(&v.replace('+', " "))).unwrap())).collect() };
        let server = TcpListener::bind("127.0.0.1:0").unwrap();
        let issuer = format!("http://{}", server.local_addr().unwrap());
        let asked: std::sync::Arc<Mutex<Vec<HashMap<String, String>>>> = Default::default();
        let seen = asked.clone();
        let answers = std::thread::spawn(move || {
            for n in 0..if shut { 1 } else { (refused + 1).min(2) } {
                let (mut c, _) = server.accept().unwrap();
                let (mut b, mut buf) = (vec![], [0; 4096]);
                let body = loop {
                    let r = c.read(&mut buf).unwrap();
                    b.extend_from_slice(&buf[..r]);
                    let t = String::from_utf8_lossy(&b).into_owned();
                    let Some((head, body)) = t.split_once("\r\n\r\n") else { continue };
                    let len: usize = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse().unwrap())).unwrap();
                    if body.len() >= len {
                        break body.to_string();
                    }
                };
                let (got, page) = (read(&body), seen.guard()[n].clone());
                let right = got["code"] == format!("code-{n}-that-is-long-enough") && got["client_id"] == "oaiapp_7" && got["redirect_uri"] == page["redirect_uri"] && got["resource"] == page["resource"]
                    && packs::b64url_encode(&sha2::Sha256::digest(got["code_verifier"].as_bytes())) == page["code_challenge"];
                let (code, v) = if !right { (400, json!({"error": "invalid_request"})) } else if n < refused { (400, json!({"error": "invalid_grant", "error_description": "no"})) } else { (200, json!({"access_token": "a"})) };
                let v = v.to_string();
                write!(c, "HTTP/1.1 {code} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{v}", v.len()).unwrap();
            }
        });
        let names = RefCell::new(vec![]);
        let open = |url: &str| {
            let q = read(url.split_once('?').unwrap().1);
            names.borrow_mut().push(q["client_id"].clone());
            let n = asked.guard().len();
            let to = format!("/auth/callback?code=code-{n}-that-is-long-enough&state={}{}", q["state"], if n == 0 { "&client_id=oaiapp_7" } else { "" });
            let at = q["redirect_uri"].strip_prefix("http://").unwrap().split('/').next().unwrap().to_string();
            asked.guard().push(q);
            if shut && n == 1 {
                crate::cloud_way::give_up();
                return Ok(());
            }
            std::thread::spawn(move || {
                let mut c = TcpStream::connect(at).unwrap();
                write!(c, "GET {to} HTTP/1.1\r\nhost: x\r\n\r\n").unwrap();
                let _ = c.read_to_string(&mut String::new());
            });
            Ok(())
        };
        let mut k = Kept { host: "h".into(), ..Default::default() };
        let r = asks(&issuer, &mut k, &mut String::new(), &open);
        answers.join().unwrap();
        (r, k, names.into_inner())
    }
    #[test]
    fn a_code_that_is_not_taken_is_asked_for_once_more_under_the_name_that_was_given() {
        let _turn = crate::cloud_way::turn();
        let (r, k, names) = signing_in(0, false);
        assert!(r.unwrap().is_some() && k.client == "oaiapp_7" && names == [FIRST]);
        let (r, _, names) = signing_in(1, false);
        assert!(r.unwrap().is_some() && names == [FIRST, "oaiapp_7"]);
        // twice in vain, or shut out on the second page: what to do is said
        let (r, _, names) = signing_in(2, false);
        let said = r.unwrap_err();
        assert!(said.contains("invalid_grant (400)") && said.contains("A required permission is unavailable") && said.contains(&t("aynı hesabı", "the same account")) && names.len() == 2, "{said}");
        let (r, _, names) = signing_in(1, true);
        assert!(r.unwrap_err().contains(&t("aynı hesabı", "the same account")) && names.len() == 2);
        // names that cannot be
        assert!(named("", "").is_none() && named("", FIRST).is_none() && named("a", "b").is_none() && named("a", "").as_deref() == Some("a"));
    }

    #[test]
    fn an_answer_is_whole_only_when_openai_says_so() {
        let run = |s: &str| {
            let mut said = String::new();
            let r = hear(s.as_bytes(), |w| { said.push_str(w); true });
            (r, said)
        };
        let words = "event: response.output_text.delta\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"Mer\"}\n\ndata: {\"type\":\"response.output_text.delta\",\"delta\":\"haba\"}\n\n";
        assert_eq!(run(&format!("{words}data: {{\"type\":\"response.completed\"}}\n\n")), (Ok(()), "Merhaba".into()));
        let (r, said) = run(words);
        assert!(r.is_err() && said == "Merhaba");
        let (r, _) = run(r#"data: {"type":"response.failed","response":{"error":{"code":"subscription_sharing_usage_limit_exceeded","message":"x"}}}"#);
        let f = r.unwrap_err();
        assert!(f.code == "subscription_sharing_usage_limit_exceeded" && f.words().contains("ChatGPT ▸"), "{}", f.words());
        assert_eq!(Fail::of(403, r#"{"detail":"not in your region"}"#).words(), t("ChatGPT yanıt veremedi (403): not in your region", "ChatGPT could not answer (403): not in your region"));
    }

    #[test]
    fn a_file_is_given_as_a_picture_or_as_its_text() {
        assert_eq!((b64(b"a").as_str(), b64(&[0xFB, 0xFF, 0xFE]).as_str()), ("YQ==", "+//+"));
        let d = std::env::temp_dir().join(format!("fm-give-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let put = |n: &str, b: &[u8]| {
            let p = d.join(n);
            std::fs::write(&p, b).unwrap();
            part(&p.to_string_lossy())
        };
        assert!(put("a.png", b"\x89PNG\r\n").unwrap()["image_url"].as_str().unwrap().starts_with("data:image/png;base64,iVBO"));
        let v = put("liste.txt", "süt".as_bytes()).unwrap();
        assert!(v["type"] == "input_text" && v["text"].as_str().unwrap().contains("liste.txt") && v["text"].as_str().unwrap().ends_with("süt"));
        assert!(put("a.exe", b"MZ\0\0").unwrap_err().starts_with("a.exe:"));
        assert!(put("a.pdf", b"%PDF-1.7").is_err() && part(&d.to_string_lossy()).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_was_said_before_goes_along_as_far_as_it_fits() {
        let before = vec![(true, "a".repeat(LOOK_BACK)), (true, "soru".into()), (false, "yanıt".into())];
        let v = input(&before, "yeni", &[]);
        assert_eq!(v, [json!({"role": "user", "content": "soru"}), json!({"role": "assistant", "content": "yanıt"}), json!({"role": "user", "content": "yeni"})]);
        assert_eq!(input(&[], "x", &[]).len(), 1);
        // what came with a message goes again with it
        let v = input(&[(true, "bak".into()), (false, "gördüm".into())], "peki", &[("bak".into(), vec![json!({"type": "input_text", "text": "F"})])]);
        assert_eq!((v.len(), &v[0]["content"][0]["text"], &v[0]["content"][1]["text"], &v[2]["content"]), (3, &json!("bak"), &json!("F"), &json!("peki")));
        let m = listed(&json!({"models": [{"slug": "a", "display_name": "A", "visibility": "list"}, {"slug": "b", "visibility": "hide"}]}));
        assert_eq!(m, [Model { slug: "a".into(), name: "A".into() }]);
        assert!(over("invalid_grant") && !over("server_error"));
    }
}

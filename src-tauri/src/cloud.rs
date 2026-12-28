//! The FoolMoon account: a verified email address, a second step for signing in, and a backup that only its owner can open.
//!
//! - Somebody can also come in through an account they have elsewhere (`crate::cloud_way`). Then a password of the backup's own locks it.
//! - The password never leaves this PC. Two keys are made from it (Argon2id): one is sent as the password, the other locks the
//!   backup's own key. The recovery code locks the same key once more, for a forgotten password.
//! - The backup is sealed here (AES-256-GCM). What the server keeps is noise to whoever runs it.
//! - Only the publishable key is in the app. The secret key must never be in client code or a shipped program.
//! - The session and the keys are sealed on this PC with Windows' data protection (`crate::vault`).
//! - The server gives each person their own rows only, and with the second step on, only after it (cloud/schema.sql).

use crate::{backup, cloud_way, store, tools, vault, Lock};
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::Aes256Gcm;
use mooncall::look::{b64, unb64};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

#[path = "cloud_chats.rs"]
pub mod chats;
#[path = "cloud_letters.rs"]
pub mod letters;
#[path = "cloud_people.rs"]
pub mod people;
#[path = "cloud_store.rs"]
pub mod shop;
#[path = "cloud_sync.rs"]
pub mod sync;

/// Public client key (safe for desktop clients; protected by row-level access policies).
const PUBLISHABLE_KEY: &str = "sb_publishable_D6Cl-2i1ciEWPdMNAmquKA_q72RZdSr";
#[cfg(not(test))]
/// Given when the app is built; without it there are no accounts and nothing speaks of them.
const PROJECT_URL: &str = match option_env!("FOOLMOON_CLOUD_URL") {
    Some(u) => u,
    None => "",
};
#[cfg(not(test))]
fn base() -> String {
    PROJECT_URL.trim_end_matches('/').to_string()
}
/// A test has a server of its own.
#[cfg(test)]
static TEST_SERVER: Mutex<String> = Mutex::new(String::new());
#[cfg(test)]
fn base() -> String {
    TEST_SERVER.guard().clone()
}
/// How often it is looked whether there is something to back up.
const ROUND: Duration = Duration::from_secs(10 * 60);
/// A backup unfolds to no more than this.
const LARGEST: u64 = 16 * 1024 * 1024;

type Key = [u8; 32];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct State {
    access_token: String,
    refresh_token: String,
    expires_at: u64,
    user_id: String,
    email: String,
    name: String,
    email_verified: bool,
    /// Whose account opened this one (`cloud_way::WAYS`); empty for an email address and a password.
    way: String,
    /// The second step's id, when it is on.
    factor: String,
    /// Which PC this is. It outlives a sign-in.
    pc: String,
    /// Made from the password; opens `keys.pw`, or `keys.own` with a password of the backup's own.
    lock: String,
    /// The backup's own key. Empty while it could not be opened yet (a new password).
    key: String,
    keys: Value,
    /// The server's stamp on the backup this PC last wrote or took.
    seen: String,
    /// The server's stamp on the one that is there now; empty when there is none.
    there: String,
    /// What was in the last one written, to leave out rounds in which nothing changed.
    hash: String,
    pics: [String; 2],
    /// The backup has MoonCall in it, and it lives here.
    call: bool,
    home: bool,
    last_sync_ms: u64,
    /// The session is over; signing in again is needed.
    again: bool,
    /// The profile others can find.
    person: people::Person,
    /// The conversations that are kept there too.
    chats: chats::Chats,
    /// What other PCs change does not come here.
    sync_off: bool,
}

/// What a page may know.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    configured: bool,
    signed_in: bool,
    /// The password was right; the code of the second step is missing.
    step: bool,
    way: String,
    /// The backup's own password is missing: "make" one, or "open" the backup that is there with it.
    need: &'static str,
    email: String,
    name: String,
    second: bool,
    /// A backup is there which this password does not open.
    locked: bool,
    again: bool,
    has_code: bool,
    /// When the backup that is there was made (ISO), if there is one.
    backup: String,
    /// It is from another PC, or from before this sign-in.
    newer: bool,
    call: bool,
    call_here: bool,
    /// This PC has friends of its own in MoonCall.
    call_known: bool,
    last_sync_ms: u64,
    /// What is changed on another PC of this account comes here.
    sync: bool,
}

/// Everything here goes one after the other: a session's refresh token works once.
static TURN: Mutex<()> = Mutex::new(());
/// Signed in up to the second step, and the new password to set after it. Never on the disk.
static STEP: Mutex<Option<(State, Option<String>)>> = Mutex::new(None);
/// The second step that is being switched on.
static NEW_FACTOR: Mutex<String> = Mutex::new(String::new());
/// The windows' own choices, as a page last told them.
static PREFS: Mutex<Option<Map<String, Value>>> = Mutex::new(None);

fn state_path() -> PathBuf {
    store::dir().join("cloud.vault")
}
fn load() -> State {
    let mut st: State = vault::read(&state_path()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    if st.pc.is_empty() {
        st.pc = hex(&random::<8>());
    }
    st
}
fn save(st: &State) -> Result<(), String> {
    vault::write_sealed(&state_path(), &serde_json::to_vec(st).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}
fn out(st: &mut State) {
    *st = State { pc: std::mem::take(&mut st.pc), ..Default::default() };
    sync::set_same(None);
}
fn status(st: &State) -> Status {
    Status {
        configured: !base().is_empty(),
        signed_in: !st.user_id.is_empty(),
        step: STEP.guard().is_some(),
        way: st.way.clone(),
        need: match (st.user_id.is_empty() || !st.lock.is_empty(), st.key.is_empty()) {
            (true, _) => "",
            (_, true) => "open",
            _ => "make",
        },
        email: st.email.clone(),
        name: st.name.clone(),
        second: !st.factor.is_empty(),
        locked: !st.user_id.is_empty() && st.key.is_empty(),
        again: st.again,
        has_code: st.keys["code"].is_string(),
        backup: st.there.clone(),
        newer: !st.there.is_empty() && st.there != st.seen,
        call: st.call,
        call_here: st.home,
        call_known: crate::call::known(),
        last_sync_ms: st.last_sync_ms,
        sync: !st.sync_off,
    }
}

fn t(tr: &str, en: &str) -> String {
    (if tools::tr() { tr } else { en }).to_string()
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn closed() -> String {
    t("Önce yedeğinin kilidini aç.", "Unlock your backup first.")
}
fn key_of(s: &str) -> Option<Key> {
    (s.len() == 64 && s.is_ascii()).then_some(())?;
    let mut k = Key::default();
    for (i, b) in k.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(k)
}
pub(crate) fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    getrandom::fill(&mut b).expect("Windows gives random numbers");
    b
}

/// What is sent as the password, and the key that locks the backup's key.
fn from_password(email: &str, password: &str) -> Result<(String, Key), String> {
    let salt = blake3::derive_key("FoolMoon 2026 account salt", email.trim().to_lowercase().as_bytes());
    let mut master = Key::default();
    let params = argon2::Params::new(64 * 1024, 3, 1, Some(32)).map_err(|e| e.to_string())?;
    argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params).hash_password_into(password.as_bytes(), &salt[..16], &mut master).map_err(|e| e.to_string())?;
    // the letters in front only please a server that wants every kind of character
    Ok((format!("Fm1!{}", hex(&blake3::derive_key("FoolMoon 2026 account sign-in", &master))), blake3::derive_key("FoolMoon 2026 account backup", &master)))
}

/// The keys of the password that locks this account's backup. An account from elsewhere can change its email address, so there the
/// account's own id is what is mixed in.
fn password_of(st: &State, password: &str) -> Result<(String, Key), String> {
    from_password(if st.way.is_empty() { &st.email } else { &st.user_id }, password)
}
/// Where the backup's key lies, locked with that password. An account can have both.
fn slot(st: &State) -> &'static str {
    if st.way.is_empty() { "pw" } else { "own" }
}

fn seal(key: &Key, what: &str, plain: &[u8]) -> Vec<u8> {
    let nonce = random::<12>();
    let sealed = Aes256Gcm::new(key.into()).encrypt(&nonce.into(), Payload { msg: plain, aad: what.as_bytes() }).expect("it fits in memory");
    [&nonce[..], &sealed].concat()
}
fn unseal(key: &Key, what: &str, b: &[u8]) -> Option<Vec<u8>> {
    let (nonce, sealed) = b.split_at_checked(12)?;
    let nonce: [u8; 12] = nonce.try_into().ok()?;
    Aes256Gcm::new(key.into()).decrypt(&nonce.into(), Payload { msg: sealed, aad: what.as_bytes() }).ok()
}

/// Five groups of four, without letters that look like others: a hundred bits.
fn new_code() -> String {
    const ABC: &[u8; 32] = b"ABCDEFGHJKMNPQRSTVWXYZ0123456789";
    let c: Vec<u8> = random::<20>().iter().map(|b| ABC[(b % 32) as usize]).collect();
    c.chunks(4).map(|c| String::from_utf8_lossy(c).into_owned()).collect::<Vec<_>>().join("-")
}
/// The key the code gives, and what the server knows it by.
fn from_code(code: &str) -> (Key, String) {
    let plain: String = code.to_uppercase().chars().filter(char::is_ascii_alphanumeric).map(|c| match c { 'O' => '0', 'I' | 'L' => '1', c => c }).collect();
    (blake3::derive_key("FoolMoon 2026 recovery backup", plain.as_bytes()), hex(&blake3::derive_key("FoolMoon 2026 recovery second step", plain.as_bytes())))
}

fn box_up(st: &State, plain: &Value) -> Result<Value, String> {
    let key = key_of(&st.key).ok_or_else(closed)?;
    let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::best());
    z.write_all(plain.to_string().as_bytes()).map_err(|e| e.to_string())?;
    Ok(json!({"v": 1, "box": b64(&seal(&key, &format!("{} backup", st.user_id), &z.finish().map_err(|e| e.to_string())?))}))
}
fn open_up(st: &State, payload: &Value) -> Option<Value> {
    let z = unseal(&key_of(&st.key)?, &format!("{} backup", st.user_id), &unb64(payload["box"].as_str()?)?)?;
    let mut plain = vec![];
    flate2::read::DeflateDecoder::new(&z[..]).take(LARGEST).read_to_end(&mut plain).ok()?;
    serde_json::from_slice(&plain).ok()
}

/// Turns authentication and storage errors into friendly Turkish/English messages
/// without leaking backend provider names.
/// Words of the service's inside; a message with one of them is about the server, not the person.
const NOT_FOR_PEOPLE: [&str; 4] = ["postgrest", "gotrue", "schema", "database"];

pub fn friendly_error(status: u16, body: &str, tr: bool) -> String {
    let parsed: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let msg = parsed["msg"]
        .as_str()
        .or_else(|| parsed["error_description"].as_str())
        .or_else(|| parsed["message"].as_str())
        .or_else(|| parsed["error"].as_str())
        .unwrap_or("")
        .to_string();
    let low = msg.to_ascii_lowercase();
    let known: [(bool, &str, &str); 14] = [
        (low.contains("files left"), "Sunucudaki dosyaların tam silinemedi, hesabın duruyor. Biraz sonra yeniden dene.", "Your files on the server could not all be deleted, so your account is still there. Try again in a moment."),
        (low.contains("unverified email") || low.contains("error getting user email"), "O hesabın doğrulanmış bir e-posta adresi yok. Önce orada doğrula, sonra yeniden dene.", "That account has no verified email address. Verify it there first, then try again."),
        (low.contains("provider is not enabled") || low.contains("unsupported provider"), "Bu yolla giriş şu an kapalı.", "This way of signing in is off at the moment."),
        (low.contains("access_denied") || low.contains("denied"), "Girişe izin verilmedi.", "The sign-in was not allowed."),
        (low.contains("email not confirmed"), "E-posta adresin henüz doğrulanmamış. Gelen kutunu (ve spam klasörünü) kontrol edip kodu gir.", "Your email address is not verified yet. Check your inbox (and spam folder) and enter the code."),
        (low.contains("invalid login credentials"), "E-posta veya şifre hatalı.", "Invalid email or password."),
        (low.contains("totp") || low.contains("mfa challenge"), "Kod yanlış ya da süresi geçti. Uygulamadaki yeni kodu yaz.", "The code is wrong or over. Enter the one the app shows now."),
        (low.contains("row-level security") || low.contains("aal2") || low.contains("jwt") || low.contains("refresh token") || low.contains("session"), "Güvenliğin için yeniden giriş yapman gerekiyor.", "For your safety, please sign in again."),
        (low.contains("token has expired") || low.contains("otp") || (low.contains("invalid") && low.contains("token")), "Doğrulama kodu geçersiz veya süresi dolmuş. Yeni bir kod isteyebilirsin.", "Verification code is invalid or expired. Request a new code and try again."),
        (low.contains("not authorized") && low.contains("email"), "Bu adrese henüz e-posta gönderemiyoruz. Lütfen daha sonra tekrar dene.", "We cannot send email to this address yet. Please try again later."),
        (low.contains("different from the old password"), "Yeni şifre eskisinden farklı olmalı.", "The new password has to differ from the old one."),
        (low.contains("already registered") || low.contains("already exists"), "Bu e-posta adresiyle zaten bir hesap var. Giriş yapabilir veya şifreni sıfırlayabilirsin.", "An account with this email already exists. Try signing in or resetting your password."),
        (low.contains("rate limit") || status == 429, "Çok sık deneme yapıldı. Lütfen biraz bekleyip tekrar dene.", "Too many attempts. Please wait a moment and try again."),
        (low.contains("payload_size") || status == 413, "Yedek çok büyük oldu ve gönderilemedi.", "The backup is too large to be sent."),
    ];
    if let Some((_, t, e)) = known.iter().find(|k| k.0) {
        return (if tr { t } else { e }).to_string();
    }
    // (what the server says is in English: in Turkish it is said that it did not work, not in what words)
    if !tr && !msg.is_empty() && !NOT_FOR_PEOPLE.iter().any(|w| low.contains(w)) {
        msg
    } else if tr {
        format!("İşlem tamamlanamadı (hata {status}). Lütfen tekrar dene.")
    } else {
        format!("Something went wrong (error {status}). Please try again.")
    }
}


fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().middleware(crate::veil::gate).http_status_as_error(false).timeout_global(Some(Duration::from_secs(40))).timeout_connect(Some(Duration::from_secs(10))).build().new_agent()
}
fn wire(method: &str, path: &str, token: &str, kind: &str, body: Vec<u8>, prefer: &str) -> Result<(u16, Vec<u8>), String> {
    let base = base();
    if base.is_empty() {
        return Err(t("FoolMoon hesapları bu sürümde henüz açık değil.", "FoolMoon accounts are not open in this build yet."));
    }
    let mut r = ureq::http::Request::builder().method(method).uri(format!("{}{path}", base)).header("apikey", PUBLISHABLE_KEY).header("content-type", kind);
    if !token.is_empty() {
        r = r.header("authorization", format!("Bearer {token}"));
    }
    if !prefer.is_empty() {
        r = if kind == "application/json" { r.header("prefer", prefer) } else { r.header("x-upsert", prefer) };
    }
    let far = |_| t("İnternete ulaşılamadı. Bağlantını kontrol edip yeniden dene.", "The internet could not be reached. Check your connection and try again.");
    let mut resp = agent().run(r.body(body).map_err(|e| e.to_string())?).map_err(far)?;
    let b = resp.body_mut().with_config().limit(LARGEST).read_to_vec().map_err(far)?;
    Ok((resp.status().as_u16(), b))
}
fn ask(method: &str, path: &str, token: &str, body: &Value) -> Result<Value, String> {
    asks(method, path, token, body, "")
}
fn asks(method: &str, path: &str, token: &str, body: &Value, prefer: &str) -> Result<Value, String> {
    let body = if body.is_null() { vec![] } else { body.to_string().into_bytes() };
    let (status, b) = wire(method, path, token, "application/json", body, prefer)?;
    if status >= 400 {
        return Err(friendly_error(status, &String::from_utf8_lossy(&b), tools::tr()));
    }
    Ok(serde_json::from_slice(&b).unwrap_or(Value::Null))
}

fn enter(st: &mut State, v: &Value) {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_string();
    (st.access_token, st.refresh_token) = (s(&v["access_token"]), s(&v["refresh_token"]));
    st.expires_at = crate::chats::now_ms() / 1000 + v["expires_in"].as_u64().unwrap_or(3600);
    let u = &v["user"];
    if u["id"].is_string() {
        (st.user_id, st.email, st.name) = (s(&u["id"]), s(&u["email"]), name_in(&u["user_metadata"]));
        st.email_verified = u["email_confirmed_at"].is_string() || u["confirmed_at"].is_string();
        st.factor = u["factors"].as_array().into_iter().flatten().find(|f| f["status"] == "verified" && f["factor_type"] == "totp").map(|f| s(&f["id"])).unwrap_or_default();
    }
    st.again = false;
}
/// What somebody is called: the name given here, or the one from where they came.
fn name_in(m: &Value) -> String {
    [&m["display_name"], &m["custom_claims"]["global_name"], &m["full_name"], &m["name"], &m["user_name"]].iter().filter_map(|v| v.as_str()).map(str::trim).find(|v| !v.is_empty()).unwrap_or_default().chars().take(40).collect()
}
fn refresh(st: &mut State) -> Result<(), String> {
    let v = ask("POST", "/auth/v1/token?grant_type=refresh_token", "", &json!({"refresh_token": st.refresh_token}))?;
    enter(st, &v);
    Ok(())
}
/// A token that is good for another minute.
fn token(st: &mut State) -> Result<String, String> {
    if st.user_id.is_empty() {
        return Err(t("Önce hesabına giriş yap.", "Sign in to your account first."));
    }
    if st.expires_at <= crate::chats::now_ms() / 1000 + 60 {
        let r = wire("POST", "/auth/v1/token?grant_type=refresh_token", "", "application/json", json!({"refresh_token": st.refresh_token}).to_string().into_bytes(), "")?;
        if (400..500).contains(&r.0) && r.0 != 429 {
            return Err(over(st));
        }
        let v: Value = serde_json::from_slice(&r.1).ok().filter(|v: &Value| r.0 < 300 && v["access_token"].is_string()).ok_or_else(|| friendly_error(r.0, "", tools::tr()))?;
        enter(st, &v);
        save(st)?;
    }
    Ok(st.access_token.clone())
}
fn over(st: &mut State) -> String {
    st.again = true;
    let _ = save(st);
    t("Güvenliğin için yeniden giriş yapman gerekiyor.", "For your safety, please sign in again.")
}
/// The answer to the second step's code.
fn prove(token: &str, factor: &str, code: &str) -> Result<Value, String> {
    let code: String = code.chars().filter(char::is_ascii_digit).collect();
    if code.len() != 6 {
        return Err(t("Uygulamadaki 6 haneli kodu yaz.", "Enter the 6 digits the app shows."));
    }
    let c = ask("POST", &format!("/auth/v1/factors/{factor}/challenge"), token, &json!({}))?;
    ask("POST", &format!("/auth/v1/factors/{factor}/verify"), token, &json!({"challenge_id": c["id"], "code": code}))
}

struct Row {
    payload: Value,
    keys: Value,
    at: String,
}
fn row(st: &mut State) -> Result<Option<Row>, String> {
    let tok = token(st)?;
    let v = ask("GET", &format!("/rest/v1/user_backups?select=payload,keys,updated_at&user_id=eq.{}", st.user_id), &tok, &Value::Null)?;
    Ok(v.get(0).map(|r| Row { payload: r["payload"].clone(), keys: r["keys"].clone(), at: r["updated_at"].as_str().unwrap_or_default().into() }))
}
/// Writes what `body` names; the rest of the row stays. Returns the server's stamp.
fn write(st: &mut State, mut body: Value) -> Result<String, String> {
    let tok = token(st)?;
    body["user_id"] = json!(st.user_id);
    body["app_version"] = json!(env!("CARGO_PKG_VERSION"));
    let v = asks("POST", "/rest/v1/user_backups?on_conflict=user_id&select=updated_at", &tok, &body, "resolution=merge-duplicates,return=representation")?;
    v[0]["updated_at"].as_str().map(String::from).ok_or_else(|| over(st))
}

fn write_keys(st: &mut State) -> Result<String, String> {
    let body = json!({"keys": st.keys});
    write(st, body)
}

fn lock_with(st: &State, by: &Key, what: &str) -> Value {
    json!(b64(&seal(by, &format!("{} {what}", st.user_id), &key_of(&st.key).unwrap_or_default())))
}
fn unlock_with(st: &State, by: &Key, what: &str) -> Option<String> {
    unseal(by, &format!("{} {what}", st.user_id), &unb64(st.keys[what].as_str()?)?).map(|k| hex(&k)).filter(|k| k.len() == 64)
}
/// While the password is being changed the key lies there twice: locked with the old one, and with the new one as "next".
fn opened(st: &State, by: &Key) -> Option<String> {
    unlock_with(st, by, slot(st)).or_else(|| unlock_with(st, by, "next"))
}
/// A change of the password that was cut off after the password itself had changed is brought to its end.
fn tidy(st: &mut State) -> Result<(), String> {
    let Some(lock) = key_of(&st.lock).filter(|_| !st.key.is_empty()) else { return Ok(()) };
    if unlock_with(st, &lock, slot(st)).is_some() || unlock_with(st, &lock, "next").is_none() {
        return Ok(());
    }
    let mine = st.seen == st.there;
    lock_again(st, &lock);
    st.there = write_keys(st)?;
    if mine {
        st.seen = st.there.clone();
    }
    Ok(())
}
fn lock_again(st: &mut State, lock: &Key) {
    let slot = slot(st);
    st.keys[slot] = lock_with(st, lock, slot);
    if let Some(k) = st.keys.as_object_mut() {
        k.remove("next");
    }
}

/// Signed in all the way: is there a backup, and does it open?
fn arrive(st: &mut State) -> Result<(), String> {
    (st.key, st.seen, st.hash, st.pics) = Default::default();
    sync::set_same(None);
    match row(st)? {
        None => {
            (st.keys, st.there, st.call, st.home) = (json!({}), String::new(), false, false);
            st.key = hex(&random::<32>());
        }
        Some(r) => {
            (st.keys, st.there) = (r.keys, r.at);
            if let Some(k) = key_of(&st.lock).and_then(|l| opened(st, &l)) {
                st.key = k;
                look_in(st, &r.payload);
                // (it is open either way; the next time tries again)
                if let Err(e) = tidy(st) {
                    crate::logs::write("foolmoon", &format!("account keys: {e}"));
                }
            }
        }
    }
    save(st)
}
fn look_in(st: &mut State, payload: &Value) -> Option<Value> {
    let v = open_up(st, payload)?;
    st.call = v["call"].is_object();
    st.home = st.call && v["pc"] == st.pc.as_str();
    Some(v)
}

/// After the password: on to the second step, or in.
fn go_on(mut st: State, new_password: Option<String>) -> Result<Status, String> {
    if !st.factor.is_empty() {
        let s = status(&State::default());
        *STEP.guard() = Some((st, new_password));
        return Ok(Status { step: true, ..s });
    }
    if let Some(p) = new_password {
        ask("PUT", "/auth/v1/user", &st.access_token.clone(), &json!({"password": p}))?;
    }
    arrive(&mut st)?;
    Ok(status(&st))
}
fn sign_in(email: &str, password: &str) -> Result<Status, String> {
    *STEP.guard() = None;
    let mut st = load();
    let pw = from_password(email, password)?;
    let v = ask("POST", "/auth/v1/token?grant_type=password", "", &json!({"email": email.trim(), "password": pw.0}))?;
    out(&mut st);
    enter(&mut st, &v);
    if !st.email_verified {
        return Err(friendly_error(400, r#"{"msg":"Email not confirmed"}"#, tools::tr()));
    }
    st.lock = hex(&pw.1);
    go_on(st, None)
}

const SLOTS: [&str; 2] = ["pic", "back"];
fn pic_path(st: &State, i: usize) -> String {
    format!("/storage/v1/object/pictures/{}/{}", st.user_id, SLOTS[i])
}
fn send_pic(st: &mut State, i: usize, b: &[u8]) -> Result<(), String> {
    let (tok, key) = (token(st)?, key_of(&st.key).ok_or_else(closed)?);
    let (code, b) = wire("POST", &pic_path(st, i), &tok, "application/octet-stream", seal(&key, &format!("{} {}", st.user_id, SLOTS[i]), b), "true")?;
    if code >= 400 { Err(friendly_error(code, &String::from_utf8_lossy(&b), tools::tr())) } else { Ok(()) }
}
/// None when there is none. One that is there and could not be fetched is a failure: the picture would be lost for good otherwise.
fn take_pic(st: &mut State, i: usize, id: &str) -> Result<Option<(String, Vec<u8>)>, String> {
    if id.is_empty() {
        return Ok(None);
    }
    let (tok, key) = (token(st)?, key_of(&st.key).ok_or_else(closed)?);
    let (code, b) = wire("GET", &pic_path(st, i), &tok, "application/octet-stream", vec![], "")?;
    if code >= 300 {
        let said: Value = serde_json::from_slice(&b).unwrap_or_default();
        if code == 404 || said["statusCode"] == "404" || said["error"] == "not_found" {
            return Ok(None);
        }
        return Err(friendly_error(code, &said.to_string(), tools::tr()));
    }
    Ok(unseal(&key, &format!("{} {}", st.user_id, SLOTS[i]), &b).map(|b| (id.to_string(), b)))
}

/// Backs up. By itself (`auto`) only when something changed here and nobody else wrote in between. `prefs`: the windows' choices;
/// none keeps those of the backup before. `claim`: MoonCall lives here from now on.
fn push(st: &mut State, prefs: Option<&Map<String, Value>>, auto: bool, claim: bool) -> Result<(), String> {
    if st.key.is_empty() {
        return Err(t("Önce yedeğinin kilidini aç.", "Unlock your backup first."));
    }
    if st.lock.is_empty() {
        return Err(t("Önce yedeğin için bir şifre belirle.", "Set a password for your backup first."));
    }
    let before = row(st)?;
    if before.is_none() && !st.there.is_empty() {
        return Err(over(st)); // it was there, and this session is not shown it: the second step is on since
    }
    let mut old = Value::Null;
    if let Some(r) = before {
        let was_home = st.home;
        st.there = r.at;
        st.keys = r.keys;
        old = match look_in(st, &r.payload) {
            Some(v) => v,
            None => {
                // another PC began a new backup, with a new key: this one learns that key first. Written with the old key, nobody else could open it
                // any more, not even with the right password.
                let new = key_of(&st.lock).and_then(|l| opened(st, &l)).filter(|k| *k != st.key);
                st.key = new.unwrap_or_default();
                (st.pics, st.hash) = Default::default();
                chats::anew(st);
                let v = if st.key.is_empty() { None } else { look_in(st, &r.payload) };
                let Some(v) = v else {
                    st.key.clear();
                    st.lock.clear();
                    sync::set_same(None);
                    save(st)?;
                    return Err(t("Yedeğin başka bir bilgisayarda yeniden kuruldu. Buradan açmak için oradaki şifreni yaz.", "Your backup was made anew on another PC. Enter the password you set there to open it here."));
                };
                v
            }
        };
        // a backup an earlier version wrote with one key and kept under another: locked with the one that opens it
        if key_of(&st.lock).and_then(|l| unlock_with(st, &l, slot(st))).is_some_and(|k| k != st.key) {
            st.keys = json!({});
        }
        if was_home && !st.home && st.call && !claim {
            crate::call::move_out();
        }
        // (a PC that never had the same as the others is asked first: Settings offers it)
        if auto && st.there != st.seen && (st.sync_off || sync::same().is_none() || !old.is_object()) {
            return save(st);
        }
    }
    let same = sync::same();
    let mut new = backup::make(prefs.or(same.as_ref().unwrap_or(&old)["prefs"].as_object()).unwrap_or(&Map::new()));
    if let Some(o) = new.as_object_mut() {
        o.remove("made");
    }
    let mut brought = false;
    if auto && st.there != st.seen {
        new = sync::bring(&new, &old).unwrap_or(new);
        brought = true;
    }
    let mut pics = [None, None];
    let mut stays = Value::Null;
    if st.call && !st.home && !claim {
        (new["call"], new["pc"]) = (old["call"].clone(), old["pc"].clone());
        stays = old["stays"].clone();
    } else if let Some((call, p)) = crate::call::pack() {
        (new["call"], new["pc"]) = (call, json!(st.pc));
        pics = p;
        stays = st.chats.stay();
    }
    // the conversations that are to stay on one PC stay out of the backup on the next one too
    if stays.is_array() {
        new["stays"] = stays;
    }
    // (what was counted since is no reason to write a new one; a step that was reached is)
    let mut plain = new.clone();
    plain["trophies"] = new["trophies"]["got"].clone();
    let hash = blake3::hash(plain.to_string().as_bytes()).to_hex().to_string();
    // (it has what the others have, but for what belongs to one PC: writing it would only make them look again)
    let nothing_new = brought && new["call"] == old["call"] && new["stays"] == old["stays"] && new["trophies"]["got"] == old["trophies"]["got"] && sync::merge(&old, &old, &new) == old;
    if nothing_new {
        (st.seen, st.last_sync_ms) = (st.there.clone(), crate::chats::now_ms());
        st.hash = hash;
        sync::set_same(Some(&new));
        return save(st);
    }
    if auto && hash == st.hash {
        return save(st);
    }
    for (i, p) in pics.into_iter().enumerate() {
        if let Some((id, b)) = p.filter(|p| p.0 != st.pics[i]) {
            send_pic(st, i, &b)?;
            st.pics[i] = id;
        }
    }
    let mut body = json!({"payload": box_up(st, &new)?});
    if !st.keys[slot(st)].is_string() {
        if !st.keys.is_object() {
            st.keys = json!({});
        }
        let slot = slot(st);
        st.keys[slot] = lock_with(st, &key_of(&st.lock).ok_or_else(closed)?, slot);
        body["keys"] = st.keys.clone();
    }
    st.there = write(st, body)?;
    (st.seen, st.hash, st.last_sync_ms) = (st.there.clone(), hash, crate::chats::now_ms());
    st.call = new["call"].is_object();
    st.home = st.call && new["pc"] == st.pc.as_str();
    sync::set_same(Some(&new));
    save(st)
}

/// Takes the backup over to this PC, and MoonCall with it if wanted.
fn pull(st: &mut State, call: bool) -> Result<Value, String> {
    let none = || t("Henüz bir yedek yok.", "There is no backup yet.");
    let r = row(st)?.ok_or_else(none)?;
    (st.there, st.keys) = (r.at, r.keys);
    let mut v = look_in(st, &r.payload).ok_or_else(|| t("Yedeğin açılamadı.", "Your backup could not be opened."))?;
    let moves = call && st.call && !st.home;
    if moves {
        let mut pics = [None, None];
        for (i, p) in pics.iter_mut().enumerate() {
            *p = take_pic(st, i, v["call"]["look"][SLOTS[i]].as_str().unwrap_or_default())?;
        }
        st.chats.stay_too(&v["stays"]);
        let pages = chats::pull(st, |n, of| crate::moon::emit("cloud-chats", json!({"n": n, "of": of})))?;
        crate::call::move_in(&v["call"], pics, pages).map_err(|e| match e.as_str() {
            "busy" => t("Önce görüşmeyi bitir.", "End the call first."),
            _ => t("MoonCall bu bilgisayara alınamadı.", "MoonCall could not be moved to this PC."),
        })?;
    }
    if v["settings"].is_object() {
        v["settings"]["call"] = json!(crate::settings::stored().call);
    }
    let (prefs, n) = backup::restore(&v, tools::tr())?;
    crate::moon::emit("settings-changed", Value::Null);
    sync::set_same(Some(&v));
    (st.seen, st.last_sync_ms) = (st.there.clone(), crate::chats::now_ms());
    save(st)?;
    if moves {
        // said at once, so the PC it lived on lets go
        push(st, Some(&prefs), false, true)?;
    }
    Ok(json!({"prefs": prefs, "items": n, "status": status(st)}))
}

async fn work<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _turn = TURN.guard();
        let r = f();
        // (somebody may be in or out now, and Luna is an account's)
        crate::luna::wake();
        r
    })
    .await
    .map_err(|e| e.to_string())?
}
fn check(email: &str, password: &str) -> Result<(), String> {
    if email.contains('@') && password.chars().count() >= 8 { Ok(()) } else { Err(t("Geçerli bir e-posta ve en az 8 karakterli bir şifre gir.", "Enter a valid email and a password of at least 8 characters.")) }
}
fn long_enough(password: &str) -> Result<(), String> {
    if password.chars().count() >= 8 { Ok(()) } else { Err(t("Şifre en az 8 karakter olmalı.", "The password needs at least 8 characters.")) }
}
fn digits(s: &str) -> Result<String, String> {
    let c: String = s.chars().filter(char::is_ascii_digit).collect();
    if c.len() >= 6 { Ok(c) } else { Err(t("E-postana gelen kodu yaz.", "Enter the code from the email.")) }
}

/// Backs up by itself from here on.
pub fn start() {
    if base().is_empty() {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(45));
        loop {
            {
                let _turn = TURN.guard();
                let mut st = load();
                if !st.user_id.is_empty() && !st.key.is_empty() && !st.lock.is_empty() && !st.again {
                    let prefs = PREFS.guard().clone();
                    match push(&mut st, prefs.as_ref(), true, false) {
                        Ok(()) => chats::round(&mut st),
                        Err(e) => crate::logs::write("foolmoon", &format!("backup: {e}")),
                    }
                }
            }
            std::thread::sleep(ROUND);
        }
    });
}

/// The windows' choices as they are now; back come those another PC changed.
#[tauri::command]
pub fn cloud_prefs(prefs: Map<String, Value>) -> Map<String, Value> {
    sync::told(prefs)
}

#[tauri::command]
pub fn cloud_status() -> Status {
    status(&load())
}

#[tauri::command]
pub async fn cloud_signup(email: String, password: String, name: String) -> Result<(), String> {
    work(move || {
        check(&email, &password)?;
        let pw = from_password(&email, &password)?;
        let v = ask("POST", "/auth/v1/signup", "", &json!({"email": email.trim(), "password": pw.0, "data": {"display_name": name.trim()}}))?;
        // an address that already has an account is answered like a new one, with no way to sign in listed
        if v["identities"].as_array().is_some_and(|a| a.is_empty()) {
            return Err(friendly_error(422, r#"{"msg":"User already registered"}"#, tools::tr()));
        }
        Ok(())
    })
    .await
}

/// The code from the first email; then in, with the password.
#[tauri::command]
pub async fn cloud_verify_otp(email: String, token: String, password: String) -> Result<Status, String> {
    work(move || {
        check(&email, &password)?;
        ask("POST", "/auth/v1/verify", "", &json!({"type": "signup", "email": email.trim(), "token": digits(&token)?}))?;
        sign_in(&email, &password)
    })
    .await
}

#[tauri::command]
pub async fn cloud_resend(email: String) -> Result<(), String> {
    work(move || ask("POST", "/auth/v1/resend", "", &json!({"type": "signup", "email": email.trim()})).map(|_| ())).await
}

#[tauri::command]
pub async fn cloud_signin(email: String, password: String) -> Result<Status, String> {
    work(move || {
        check(&email, &password)?;
        sign_in(&email, &password)
    })
    .await
}

/// How one can come in, as the server has it switched on now: "email" and the names in `cloud_way::WAYS`.
#[tauri::command]
pub async fn cloud_ways() -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let v = ask("GET", "/auth/v1/settings", "", &Value::Null)?;
        Ok(cloud_way::WAYS.into_iter().chain(["email"]).filter(|w| v["external"][w] == true).map(String::from).collect())
    })
    .await
    .map_err(|e| e.to_string())?
}
/// Opens the browser, waits for it to come back, and is in. `null`: the wait was given up.
#[tauri::command]
pub async fn cloud_way(app: tauri::AppHandle, way: String) -> Result<Option<Status>, String> {
    use tauri::Manager;
    let r = tauri::async_runtime::spawn_blocking(move || {
        let Some((code, secret)) = from_browser(&way)? else { return Ok(None) };
        let _turn = TURN.guard();
        let r = come_in(&way, &code, &secret).map(Some);
        crate::luna::wake();
        r
    })
    .await
    .map_err(|e| e.to_string())?;
    if !matches!(r, Ok(None)) {
        if let Some(w) = app.get_webview_window("settings") {
            let _ = w.set_focus();
        }
    }
    r
}
/// The code the browser comes back with, and the secret it works with. None: the wait was given up.
fn from_browser(way: &str) -> Result<Option<(String, String)>, String> {
    let base = base();
    if base.is_empty() || !cloud_way::WAYS.contains(&way) {
        return Err(t("Bu yolla giriş şu an kapalı.", "This way of signing in is off at the moment."));
    }
    let door = cloud_way::Door::open().map_err(|e| e.to_string())?;
    crate::shell::open_web(&door.page(&base, way))?;
    match door.wait(tools::tr()) {
        cloud_way::Came::Code(code) => Ok(Some((code, door.secret))),
        cloud_way::Came::No(why) => Err(friendly_error(400, &json!({"msg": why}).to_string(), tools::tr())),
        cloud_way::Came::GivenUp => Ok(None),
        cloud_way::Came::TooLate => Err(t("Tarayıcıdan yanıt gelmedi. Yeniden dene.", "Nothing came back from the browser. Try again.")),
    }
}
#[tauri::command]
pub fn cloud_way_stop() {
    cloud_way::give_up();
}
fn come_in(way: &str, code: &str, secret: &str) -> Result<Status, String> {
    *STEP.guard() = None;
    let v = ask("POST", "/auth/v1/token?grant_type=pkce", "", &json!({"auth_code": code, "code_verifier": secret}))?;
    let mut st = load();
    out(&mut st);
    enter(&mut st, &v);
    if st.user_id.is_empty() || st.access_token.is_empty() {
        return Err(friendly_error(500, "", tools::tr()));
    }
    st.way = way.into();
    go_on(st, None)
}

/// The backup's own password, for whoever came in through an account from elsewhere: makes one, or opens the backup with it.
#[tauri::command]
pub async fn cloud_lock(password: String) -> Result<Status, String> {
    work(move || {
        long_enough(&password)?;
        let mut st = load();
        if st.user_id.is_empty() || !st.lock.is_empty() {
            return Ok(status(&st));
        }
        let lock = password_of(&st, &password)?.1;
        if st.key.is_empty() {
            let r = row(&mut st)?.ok_or_else(|| over(&mut st))?;
            (st.keys, st.there) = (r.keys, r.at);
            // an account that began with an email address and a password has its backup under that one
            let found = opened(&st, &lock).or_else(|| unlock_with(&st, &from_password(&st.email, &password).ok()?.1, "pw"));
            st.key = found.ok_or_else(|| t("Yedek şifresi yanlış.", "The backup password is wrong."))?;
            look_in(&mut st, &r.payload);
        }
        st.lock = hex(&lock);
        if !st.there.is_empty() && unlock_with(&st, &lock, "own").is_none() {
            let r = row(&mut st)?.ok_or_else(|| over(&mut st))?;
            st.keys = r.keys;
            lock_again(&mut st, &lock);
            st.there = write_keys(&mut st)?;
        }
        save(&st)?;
        Ok(status(&st))
    })
    .await
}

/// The second step, with the app's code or, for a lost phone, the recovery code (which switches it off).
#[tauri::command]
pub async fn cloud_step(code: String, lost: bool) -> Result<Status, String> {
    work(move || {
        let (mut st, new) = STEP.guard().clone().ok_or_else(|| t("Baştan giriş yap.", "Please sign in from the start."))?;
        if lost {
            if ask("POST", "/rest/v1/rpc/use_rescue", &st.access_token, &json!({"secret": from_code(&code).1}))? != json!(true) {
                return Err(t("Kurtarma kodu yanlış.", "The recovery code is wrong."));
            }
            refresh(&mut st)?;
            st.factor.clear();
        } else {
            let v = prove(&st.access_token, &st.factor, &code)?;
            enter(&mut st, &v);
        }
        *STEP.guard() = None;
        // past the second step now: what go_on() would stop for is done
        let factor = std::mem::take(&mut st.factor);
        go_on(st, new)?;
        let mut st = load();
        st.factor = factor;
        if lost && st.key.is_empty() {
            let _ = open_with_code(&mut st, &code);
        }
        // the code worked once and is no second step any more: a new one is made (Settings says so)
        if lost && !st.key.is_empty() && st.keys["code"].is_string() {
            if let Some(k) = st.keys.as_object_mut() {
                k.remove("code");
            }
            st.there = write_keys(&mut st)?;
        }
        save(&st)?;
        Ok(status(&st))
    })
    .await
}
#[tauri::command]
pub fn cloud_step_back() -> Status {
    *STEP.guard() = None;
    status(&load())
}

#[tauri::command]
pub async fn cloud_recover(email: String) -> Result<(), String> {
    work(move || ask("POST", "/auth/v1/recover", "", &json!({"email": email.trim()})).map(|_| ())).await
}

/// Keeps a freshly verified recovery session in memory so a rejected password or transient error
/// does not burn the user's single-use email code on retry.
static RECOVERY: Mutex<Option<(String, String, std::time::Instant, State)>> = Mutex::new(None);

/// Sets a new password with the code that was emailed, and signs in with it.
#[tauri::command]
pub async fn cloud_reset(email: String, token: String, password: String) -> Result<Status, String> {
    work(move || {
        check(&email, &password)?; // looked at before the code is used up: it works once
        let pw = from_password(&email, &password)?;
        let code = digits(&token)?;
        let mail = email.trim().to_lowercase();
        *STEP.guard() = None;
        let cached = {
            let mut g = RECOVERY.guard();
            match g.take() {
                Some((m, c, at, st)) if m == mail && c == code && at.elapsed() < Duration::from_secs(300) => Some(st),
                _ => None,
            }
        };
        let mut st = match cached {
            Some(st) => st,
            None => {
                let v = ask("POST", "/auth/v1/verify", "", &json!({"type": "recovery", "email": email.trim(), "token": &code}))?;
                let mut st = load();
                out(&mut st);
                enter(&mut st, &v);
                st
            }
        };
        let keep = st.clone();
        st.lock = hex(&pw.1);
        match go_on(st, Some(pw.0)) {
            Ok(status) => Ok(status),
            Err(e) => {
                *RECOVERY.guard() = Some((mail, code, std::time::Instant::now(), keep));
                Err(e)
            }
        }
    })
    .await
}

fn open_with_code(st: &mut State, code: &str) -> Result<(), String> {
    let r = row(st)?.ok_or_else(|| over(st))?;
    st.keys = r.keys;
    st.key = unlock_with(st, &from_code(code).0, "code").ok_or_else(|| t("Kurtarma kodu yanlış.", "The recovery code is wrong."))?;
    look_in(st, &r.payload);
    // with no password to lock it yet, one is asked for next
    if let Some(lock) = key_of(&st.lock) {
        let slot = slot(st);
        st.keys[slot] = lock_with(st, &lock, slot);
        st.there = write_keys(st)?;
    }
    save(st)
}
/// A backup made under an older password: with the recovery code it opens again.
#[tauri::command]
pub async fn cloud_unlock(code: String) -> Result<Status, String> {
    work(move || {
        let mut st = load();
        open_with_code(&mut st, &code)?;
        Ok(status(&st))
    })
    .await
}
/// Without the code either: the old backup goes, and this PC makes a new one.
#[tauri::command]
pub async fn cloud_fresh() -> Result<Status, String> {
    work(move || {
        let mut st = load();
        if !st.key.is_empty() {
            return Err(t("Yedeğin zaten açık.", "Your backup is open already."));
        }
        let tok = token(&mut st)?;
        ask("DELETE", &format!("/rest/v1/user_backups?user_id=eq.{}", st.user_id), &tok, &Value::Null)?;
        arrive(&mut st)?;
        if st.lock.is_empty() {
            return Ok(status(&st)); // a password for the new one comes first
        }
        let prefs = PREFS.guard().clone();
        push(&mut st, prefs.as_ref(), false, true)?;
        Ok(status(&st))
    })
    .await
}

/// A new recovery code; the one before stops working.
#[tauri::command]
pub async fn cloud_new_code() -> Result<Value, String> {
    work(move || {
        let mut st = load();
        if st.there.is_empty() {
            let prefs = PREFS.guard().clone();
            push(&mut st, prefs.as_ref(), false, false)?;
        }
        let r = row(&mut st)?.ok_or_else(|| over(&mut st))?;
        if st.key.is_empty() {
            return Err(t("Önce yedeğinin kilidini aç.", "Unlock your backup first."));
        }
        let mine = st.seen == r.at;
        st.keys = r.keys;
        let code = new_code();
        let (key, secret) = from_code(&code);
        // (both in one go: a connection lost in between leaves the old code as it was, or the new one whole)
        let locked = lock_with(&st, &key, "code");
        let at = people::rpc(&mut st, "new_rescue", json!({"secret": secret, "key_": locked}))?;
        st.there = at.as_str().map(String::from).ok_or_else(|| over(&mut st))?;
        st.keys["code"] = locked;
        if mine {
            st.seen = st.there.clone();
        }
        save(&st)?;
        Ok(json!({"code": code, "status": status(&st)}))
    })
    .await
}

/// What an authenticator app needs: the picture to scan (as an SVG path) and the same as text.
#[tauri::command]
pub async fn cloud_second_start() -> Result<Value, String> {
    work(move || {
        let mut st = load();
        let tok = token(&mut st)?;
        // one that was begun and not finished is in the way
        let me = ask("GET", "/auth/v1/user", &tok, &Value::Null)?;
        for f in me["factors"].as_array().into_iter().flatten().filter(|f| f["status"] != "verified") {
            let _ = ask("DELETE", &format!("/auth/v1/factors/{}", f["id"].as_str().unwrap_or_default()), &tok, &Value::Null);
        }
        let f = ask("POST", "/auth/v1/factors", &tok, &json!({"factor_type": "totp", "issuer": "FoolMoon", "friendly_name": format!("FoolMoon {}", hex(&random::<3>()))}))?;
        *NEW_FACTOR.guard() = f["id"].as_str().unwrap_or_default().into();
        let q = qrcode::QrCode::new(f["totp"]["uri"].as_str().unwrap_or_default()).map_err(|e| e.to_string())?;
        let n = q.width();
        let path: String = q.to_colors().iter().enumerate().filter(|(_, c)| **c == qrcode::Color::Dark).map(|(i, _)| format!("M{} {}h1v1h-1z", i % n, i / n)).collect();
        Ok(json!({"size": n, "path": path, "secret": f["totp"]["secret"]}))
    })
    .await
}
#[tauri::command]
pub async fn cloud_second_on(code: String) -> Result<Status, String> {
    work(move || {
        let mut st = load();
        let (tok, factor) = (token(&mut st)?, NEW_FACTOR.guard().clone());
        let v = prove(&tok, &factor, &code)?;
        enter(&mut st, &v);
        crate::trophies::did("lock", 1);
        st.factor = factor;
        save(&st)?;
        Ok(status(&st))
    })
    .await
}
#[tauri::command]
pub async fn cloud_second_off(code: String) -> Result<Status, String> {
    work(move || {
        let mut st = load();
        let tok = token(&mut st)?;
        let v = prove(&tok, &st.factor, &code)?;
        enter(&mut st, &v);
        ask("DELETE", &format!("/auth/v1/factors/{}", st.factor), &st.access_token, &Value::Null)?;
        st.factor.clear();
        let _ = refresh(&mut st);
        save(&st)?;
        Ok(status(&st))
    })
    .await
}

/// Is this the password as it is now? This PC may still know an older one, so the server or the backup is asked.
fn is_right(st: &mut State, password: &str) -> Result<bool, String> {
    let pw = password_of(st, password)?;
    if st.way.is_empty() {
        let (code, b) = wire("POST", "/auth/v1/token?grant_type=password", "", "application/json", json!({"email": st.email, "password": pw.0}).to_string().into_bytes(), "")?;
        let said = String::from_utf8_lossy(&b);
        if code >= 400 {
            return if said.to_ascii_lowercase().contains("invalid") { Ok(false) } else { Err(friendly_error(code, &said, tools::tr())) };
        }
        leave_again(&serde_json::from_str(&said).unwrap_or_default());
        st.lock = hex(&pw.1);
        return Ok(true);
    }
    match row(st)? {
        Some(r) => {
            st.keys = r.keys;
            let ok = opened(st, &pw.1).is_some();
            if ok {
                st.lock = hex(&pw.1);
            }
            Ok(ok)
        }
        None => Ok(hex(&pw.1) == st.lock),
    }
}
/// A session that was only made to see whether somebody is who they say.
fn leave_again(v: &Value) {
    if let Some(tok) = v["access_token"].as_str() {
        let _ = ask("POST", "/auth/v1/logout?scope=local", tok, &Value::Null);
    }
}

#[tauri::command]
pub async fn cloud_password(old: String, new: String) -> Result<Status, String> {
    work(move || {
        let mut st = load();
        long_enough(&new)?;
        if !is_right(&mut st, &old)? {
            return Err(t("Şu anki şifren yanlış.", "Your current password is wrong."));
        }
        let pw = password_of(&st, &new)?;
        // first the backup opens with both passwords, then the password changes, then the old lock goes: wherever this is cut off,
        // the password that is in force opens it
        if !st.there.is_empty() && !st.key.is_empty() {
            let r = row(&mut st)?.ok_or_else(|| over(&mut st))?;
            let mine = st.seen == r.at;
            st.keys = r.keys;
            if unlock_with(&st, &key_of(&st.lock).ok_or_else(closed)?, slot(&st)).is_none() {
                let old = key_of(&st.lock).ok_or_else(closed)?;
                lock_again(&mut st, &old);
            }
            st.keys["next"] = lock_with(&st, &pw.1, "next");
            st.there = write_keys(&mut st)?;
            if mine {
                st.seen = st.there.clone();
            }
            save(&st)?;
        }
        if st.way.is_empty() {
            let tok = token(&mut st)?;
            ask("PUT", "/auth/v1/user", &tok, &json!({"password": pw.0}))?;
        }
        st.lock = hex(&pw.1);
        save(&st)?;
        if let Err(e) = tidy(&mut st) {
            crate::logs::write("foolmoon", &format!("account keys: {e}"));
        }
        save(&st)?;
        Ok(status(&st))
    })
    .await
}

#[tauri::command]
pub async fn cloud_signout() -> Result<Status, String> {
    work(move || {
        let mut st = load();
        if !st.access_token.is_empty() {
            let _ = ask("POST", "/auth/v1/logout?scope=local", &st.access_token, &Value::Null);
        }
        out(&mut st);
        save(&st)?;
        Ok(status(&st))
    })
    .await
}

/// The account and everything it kept on the server. What is on this PC stays. Whoever has a password for the account gives it; the
/// others come in once more through their browser. `null`: that was given up.
#[tauri::command]
pub async fn cloud_delete(password: String) -> Result<Option<Status>, String> {
    let way = load().way;
    if way.is_empty() {
        return work(move || {
            let mut st = load();
            if !is_right(&mut st, &password)? {
                return Err(t("Şifren yanlış.", "Your password is wrong."));
            }
            wipe(st).map(Some)
        })
        .await;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let Some((code, secret)) = from_browser(&way)? else { return Ok(None) };
        let _turn = TURN.guard();
        wipe_after(&code, &secret).map(Some)
    })
    .await
    .map_err(|e| e.to_string())?
}
/// Deleted only when who came back from the browser is who is signed in here.
fn wipe_after(code: &str, secret: &str) -> Result<Status, String> {
    let v = ask("POST", "/auth/v1/token?grant_type=pkce", "", &json!({"auth_code": code, "code_verifier": secret}))?;
    leave_again(&v);
    let st = load();
    if st.user_id.is_empty() || v["user"]["id"] != st.user_id.as_str() {
        return Err(t("Tarayıcıda başka bir hesapla girdin. Hiçbir şey silinmedi.", "You came in with another account in the browser. Nothing was deleted."));
    }
    wipe(st)
}
/// First the files, then the account: the server does not let it go while files of it are left.
fn wipe(mut st: State) -> Result<Status, String> {
    let tok = token(&mut st)?;
    ask("DELETE", "/storage/v1/object/pictures", &tok, &json!({"prefixes": SLOTS.map(|s| format!("{}/{s}", st.user_id))}))?;
    chats::end(&mut st)?;
    people::rpc(&mut st, "delete_me", json!({}))?;
    out(&mut st);
    save(&st)?;
    Ok(status(&st))
}

#[tauri::command]
pub async fn cloud_push(prefs: Map<String, Value>) -> Result<Status, String> {
    work(move || {
        let mut st = load();
        push(&mut st, Some(&prefs), false, false)?;
        *PREFS.guard() = Some(prefs);
        Ok(status(&st))
    })
    .await
}
#[tauri::command]
pub async fn cloud_pull(call: bool) -> Result<Value, String> {
    work(move || pull(&mut load(), call)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn somebody() -> State {
        State { user_id: "u1".into(), key: hex(&random::<32>()), ..Default::default() }
    }

    #[test]
    fn the_password_gives_two_keys_and_is_neither() {
        let (sent, lock) = from_password(" Ay@Example.com", "moon and stars").unwrap();
        assert_eq!((sent.clone(), lock), from_password("ay@example.com ", "moon and stars").unwrap());
        assert!(sent.len() <= 72 && !sent.contains(&hex(&lock)) && !sent.contains("moon"));
        assert_ne!(sent, from_password("by@example.com", "moon and stars").unwrap().0);
        // it must stay the same for ever: another way of making it would lock everybody out
        assert_eq!(sent, "Fm1!1a63b7c215e508d3abdd5d24680a16bd28c2c58c599fed6dccccbacb4a68d2fd");
    }

    #[test]
    fn a_backup_opens_for_its_owner_only() {
        let a = somebody();
        let plain = json!({"foolmoon": "backup", "prefs": {"fm.look": "x".repeat(5000)}});
        let boxed = box_up(&a, &plain).unwrap();
        assert!(boxed.to_string().len() < 400 && !boxed.to_string().contains("foolmoon"));
        assert_eq!(open_up(&a, &boxed), Some(plain));
        assert_eq!(open_up(&somebody(), &boxed), None);
        // moved to somebody else's row it does not open either
        assert_eq!(open_up(&State { user_id: "u2".into(), ..a.clone() }, &boxed), None);
        assert_eq!(open_up(&a, &json!({"box": "AAAA"})), None);
    }

    #[test]
    fn the_recovery_code_opens_what_a_new_password_cannot() {
        let mut st = somebody();
        let code = new_code();
        assert_eq!((code.len(), code.matches('-').count()), (24, 4));
        st.keys["pw"] = lock_with(&st, &[1; 32], "pw");
        st.keys["code"] = lock_with(&st, &from_code(&code).0, "code");
        assert_eq!(unlock_with(&st, &[1; 32], "pw"), Some(st.key.clone()));
        assert_eq!(unlock_with(&st, &[2; 32], "pw"), None);
        // typed by hand: small letters, no lines, an O for a zero
        assert_eq!(unlock_with(&st, &from_code(&code.to_lowercase().replace('-', " ").replace('0', "o")).0, "code"), Some(st.key.clone()));
        assert_eq!(unlock_with(&st, &from_code(&new_code()).0, "code"), None);
        assert!(!st.keys.to_string().contains(&st.key) && from_code(&code).1 != hex(&from_code(&code).0));
    }

    #[test]
    fn a_page_is_told_no_secret() {
        let mut st = somebody();
        (st.access_token, st.refresh_token, st.lock, st.there) = ("tok-a".into(), "tok-r".into(), "lock".into(), "2026".into());
        let s = serde_json::to_string(&status(&st)).unwrap();
        assert!(s.contains("\"signedIn\":true") && s.contains("\"newer\":true") && !s.contains("tok-") && !s.contains(&st.key) && !s.contains("\"lock\""));
    }

    #[test]
    fn translates_errors_without_leaking_provider_name() {
        let cases = [(400, r#"{"msg":"Email not confirmed"}"#), (404, r#"{"message":"Could not find the table public.user_backups in the schema cache"}"#), (429, "{}"), (500, r#"{"message":"PostgREST internal error"}"#)];
        for (status, body) in cases {
            for tr in [true, false] {
                assert!(!friendly_error(status, body, tr).to_ascii_lowercase().contains("postgrest") && !friendly_error(status, body, tr).contains("schema"));
            }
        }
        let tr = |s: &str| friendly_error(400, &json!({"msg": s}).to_string(), true);
        assert!(tr("Email not confirmed").contains("doğrulanmamış"));
        assert!(tr("Token has expired or is invalid").contains("Doğrulama kodu"));
        assert!(tr("Invalid TOTP code entered").contains("uygulamadaki") || tr("Invalid TOTP code entered").contains("Uygulamadaki"));
        assert!(tr("new row violates row-level security policy").contains("yeniden giriş"));
        assert!(friendly_error(429, "{}", true).contains("Çok sık"));
        assert!(tr("Signups not allowed for this instance").contains("tamamlanamadı") && !tr("Signups not allowed for this instance").contains("Signups"));
        assert!(PUBLISHABLE_KEY.starts_with("sb_publishable_"));
    }

    /// A server that knows one account: it hands out sessions, asks for the second step and keeps one row, as the real one does.
    #[derive(Default)]
    struct Server {
        password: String,
        factor: bool,
        rescue: String,
        row: Option<Value>,
        n: u32,
        seen: String,
        pages: std::collections::BTreeMap<String, Vec<u8>>,
        letters: Vec<Value>,
        /// Something of it does not answer now.
        stuck: bool,
        gone: bool,
        asked_got: bool,
        got: bool,
    }
    impl Server {
        fn answer(&mut self, method: &str, path: &str, strong: bool, body: &str) -> (u16, Value) {
            self.seen += body;
            let b: Value = serde_json::from_str(body).unwrap_or_default();
            let factors = if self.factor { json!([{"id": "f1", "status": "verified", "factor_type": "totp"}]) } else { json!([]) };
            let session = |aal: &str| json!({"access_token": aal, "refresh_token": "r", "expires_in": 3600, "user": {"id": "u1", "email": "ay@example.com", "email_confirmed_at": "x", "factors": factors, "user_metadata": {"display_name": "Ay"}}});
            let open = strong || !self.factor;
            match (method, path.split('?').next().unwrap_or_default()) {
                ("POST", "/auth/v1/token") if path.contains("refresh") => (200, session("one")),
                ("POST", "/auth/v1/token") if path.contains("pkce") && b["auth_code"] == "good" && b["code_verifier"] == "secret" => (200, session("one")),
                ("POST", "/auth/v1/token") if path.contains("pkce") => (404, json!({"msg": "invalid flow state, no valid flow state found"})),
                ("GET", "/auth/v1/settings") => (200, json!({"external": {"google": true, "discord": true, "github": false, "email": false, "zoom": true}})),
                ("DELETE", "/rest/v1/user_backups") => {
                    self.row = None;
                    (200, Value::Null)
                }
                ("POST", "/auth/v1/token") if b["password"] == self.password.as_str() => (200, session("one")),
                ("POST", "/auth/v1/token") => (400, json!({"msg": "Invalid login credentials"})),
                ("POST", "/auth/v1/verify") => (200, session("one")),
                ("PUT", "/auth/v1/user") if self.stuck => (500, json!({"message": "away"})),
                ("PUT", "/auth/v1/user") if open => {
                    self.password = b["password"].as_str().unwrap().into();
                    (200, json!({}))
                }
                ("POST", "/auth/v1/factors/f1/challenge") => (200, json!({"id": "c1"})),
                ("POST", "/auth/v1/factors/f1/verify") if b["code"] == "123456" => (200, session("two")),
                ("POST", "/auth/v1/factors/f1/verify") => (422, json!({"msg": "Invalid TOTP code entered"})),
                ("POST", "/rest/v1/rpc/new_rescue") if open => {
                    self.rescue = b["secret"].as_str().unwrap().into();
                    self.n += 1;
                    let r = self.row.as_mut().unwrap();
                    (r["keys"]["code"], r["updated_at"]) = (b["key_"].clone(), json!(format!("t{}", self.n)));
                    (200, r["updated_at"].clone())
                }
                ("POST", "/auth/v1/logout") => (204, Value::Null),
                ("DELETE", "/storage/v1/object/pictures") if self.stuck => (500, json!({"message": "storage is away"})),
                ("DELETE", "/storage/v1/object/pictures") => (200, json!([])),
                ("POST", "/rest/v1/rpc/delete_me") if open && self.pages.is_empty() => {
                    (self.row, self.gone) = (None, true);
                    (204, Value::Null)
                }
                ("POST", "/rest/v1/rpc/delete_me") => (400, json!({"message": "files left"})),
                ("POST", "/rest/v1/rpc/use_rescue") => {
                    let ok = !self.rescue.is_empty() && b["secret"] == self.rescue.as_str();
                    self.factor &= !ok;
                    if ok {
                        self.rescue.clear();
                    }
                    (200, json!(ok))
                }
                ("POST", "/rest/v1/rpc/chats_there") => (200, json!(self.pages.iter().map(|(k, v)| (k.clone(), v.len())).collect::<std::collections::BTreeMap<_, _>>())),
                ("DELETE", "/storage/v1/object/chats") => {
                    for p in b["prefixes"].as_array().unwrap() {
                        self.pages.remove(p.as_str().unwrap().strip_prefix("u1/").unwrap());
                    }
                    (200, json!([]))
                }
                ("POST", "/rest/v1/rpc/luna_mine") if open => (200, json!({"forever": false, "left": 604_800, "used": 1, "owner": false})),
                ("POST", "/rest/v1/rpc/post_drop") if b["box_"] == "full" => (200, json!("full")),
                ("POST", "/rest/v1/rpc/post_drop") => {
                    self.letters.push(json!({"id": "l1", "word": "word-1", "body": b["body_"]}));
                    (200, json!("ok"))
                }
                ("POST", "/rest/v1/rpc/post_take") => (200, json!({"letters": self.letters, "more": false})),
                ("POST", "/rest/v1/rpc/post_done") => {
                    self.letters.retain(|l| !b["ids_"].as_array().unwrap().contains(&l["id"]));
                    (200, Value::Null)
                }
                ("POST", "/rest/v1/rpc/profile_mine" | "/rest/v1/rpc/profile_off") => (200, Value::Null),
                ("POST", "/rest/v1/rpc/profile_save") => (200, json!(if b["handle_"] == "elif" { "taken" } else { "ok" })),
                ("POST", "/rest/v1/rpc/friend_news") => (200, json!({"came": [{"id": "q1", "handle": "elif", "name": "Elif", "look": {"hue": 9}}], "yes": if self.got { json!([]) } else { json!([{"id": "y1", "invite": "MOON-x"}]) }})),
                // (the first time the answer is lost on its way)
                ("POST", "/rest/v1/rpc/friend_got") if !self.asked_got => {
                    self.asked_got = true;
                    (500, json!({"message": "away"}))
                }
                ("POST", "/rest/v1/rpc/friend_got") => {
                    self.got = b["ids_"] == json!(["y1"]);
                    (204, Value::Null)
                }
                ("GET", "/rest/v1/user_backups") => (200, json!(self.row.iter().filter(|_| open).collect::<Vec<_>>())),
                ("POST", "/rest/v1/user_backups") if open => {
                    self.n += 1;
                    let r = self.row.get_or_insert(json!({"keys": {}, "payload": {}}));
                    for (k, v) in b.as_object().unwrap() {
                        r[k] = v.clone();
                    }
                    r["updated_at"] = json!(format!("t{}", self.n));
                    (201, json!([{"updated_at": r["updated_at"]}]))
                }
                _ => (403, json!({"message": "new row violates row-level security policy"})),
            }
        }
    }
    fn serve() -> std::sync::Arc<Mutex<Server>> {
        use std::io::{BufRead, BufReader};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        *TEST_SERVER.guard() = format!("http://{}", l.local_addr().unwrap());
        let s = std::sync::Arc::new(Mutex::new(Server::default()));
        let on = s.clone();
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                let mut r = BufReader::new(c);
                let (mut first, mut len, mut strong) = (String::new(), 0, false);
                r.read_line(&mut first).unwrap();
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) < 3 {
                        break;
                    }
                    let h = h.to_ascii_lowercase();
                    len = h.strip_prefix("content-length:").map_or(len, |n| n.trim().parse().unwrap());
                    strong |= h.starts_with("authorization: bearer two");
                }
                let mut body = vec![0; len];
                r.read_exact(&mut body).unwrap();
                let mut p = first.split(' ');
                // a page of a conversation is bytes, not words
                if let Some(n) = first.split(' ').nth(1).and_then(|p| p.strip_prefix("/storage/v1/object/chats/u1/")) {
                    let mut s = on.guard();
                    if first.starts_with("POST") {
                        s.pages.insert(n.into(), body);
                        body = b"{}".to_vec();
                    } else {
                        body = s.pages[n].clone();
                    }
                    let _ = r.get_mut().write_all(&[format!("HTTP/1.1 200 X\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len()).into_bytes(), body].concat());
                    continue;
                }
                let (code, v) = on.guard().answer(p.next().unwrap(), p.next().unwrap(), strong, &String::from_utf8_lossy(&body));
                let v = v.to_string();
                let _ = write!(r.get_mut(), "HTTP/1.1 {code} X\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{v}", v.len());
            }
        });
        s
    }

    #[test]
    fn a_life_of_an_account() {
        const PW: &str = "moon and stars";
        let run = |f: std::pin::Pin<Box<dyn std::future::Future<Output = Result<Status, String>>>>| tauri::async_runtime::block_on(f);
        let server = serve();
        server.guard().password = from_password("ay@example.com", PW).unwrap().0;
        save(&State::default()).unwrap();
        assert!(sign_in("ay@example.com", "something else").unwrap_err().len() > 5);

        // the first PC: nothing there yet, so it makes one, and by itself only when something changed
        let s = sign_in("ay@example.com", PW).unwrap();
        assert!(s.signed_in && !s.locked && s.backup.is_empty());
        let prefs = json!({"fm.look": "the-look"}).as_object().unwrap().clone();
        let mut a = load();
        push(&mut a, Some(&prefs), false, false).unwrap();
        push(&mut a, Some(&prefs), true, false).unwrap();
        assert_eq!((server.guard().n, a.there.as_str(), status(&a).newer), (1, "t1", false));
        let code = tauri::async_runtime::block_on(cloud_new_code()).unwrap()["code"].as_str().unwrap().to_string();
        assert!(!status(&load()).newer && status(&load()).has_code);
        people::tests::a_profile_others_can_find(&mut load(), || server.guard().seen.clone());
        chats::tests::conversations_come_along(&mut load(), || server.guard().pages.clone().into_iter().collect());
        letters::tests::a_letter_goes_and_comes(&mut load());
        // Luna is asked for as this account, and the answer goes with its name
        let (who, v) = people::as_me("luna_mine", json!({})).unwrap();
        assert_eq!((who.as_str(), v["left"].as_u64(), people::account()), ("u1", Some(604_800), who.clone()));
        // nothing of it can be read on the server
        for secret in [PW, "the-look", code.as_str(), load().key.as_str(), load().lock.as_str()] {
            assert!(!server.guard().seen.contains(secret), "{secret}");
        }

        // a second PC: offered, not written over by itself
        let first = load();
        save(&State::default()).unwrap();
        let s = sign_in("ay@example.com", PW).unwrap();
        assert!(s.newer && !s.locked);
        let mut b = load();
        let n = server.guard().n;
        push(&mut b, None, true, false).unwrap();
        assert_eq!(server.guard().n, n);
        // by hand it is, with the choices of the one before; now the first PC holds back
        push(&mut b, None, false, false).unwrap();
        let payload = server.guard().row.clone().unwrap()["payload"].clone();
        assert_eq!(open_up(&b, &payload).unwrap()["prefs"]["fm.look"], "the-look");
        let mut a = first;
        // (that PC has nothing yet of what both had last)
        sync::set_same(None);
        push(&mut a, Some(&Map::new()), true, false).unwrap();
        assert!(status(&a).newer && server.guard().n == n + 1);

        // once both had the same, what one changes comes to the other by itself, and nobody writes what is there already
        save(&b).unwrap();
        let look = |v: &str| json!({"fm.look": v, "fm.widgets": "b's own"}).as_object().unwrap().clone();
        push(&mut b, Some(&look("the-look")), true, false).unwrap();
        let n = server.guard().n;
        let mut row = open_up(&b, &server.guard().row.clone().unwrap()["payload"]).unwrap();
        (row["prefs"]["fm.look"], row["prefs"]["fm.widgets"]) = (json!("from another PC"), json!("there"));
        let other = box_up(&b, &row).unwrap();
        write(&mut b, json!({"payload": other})).unwrap();
        push(&mut b, Some(&look("the-look")), true, false).unwrap();
        assert_eq!((server.guard().n, status(&b).newer), (n + 1, false));
        let comes = sync::told(look("the-look"));
        assert_eq!((comes.len(), comes["fm.look"].as_str()), (1, Some("from another PC")));
        let has = PREFS.guard().clone().unwrap();
        assert_eq!((has["fm.look"].as_str(), sync::told(look("x")).len()), (Some("from another PC"), 0));
        push(&mut b, Some(&look("mine again")), true, false).unwrap();
        assert_eq!(open_up(&b, &server.guard().row.clone().unwrap()["payload"]).unwrap()["prefs"]["fm.look"], "mine again");
        let payload = server.guard().row.clone().unwrap()["payload"].clone();

        // the second step: not in before it, not with a wrong code; a session from before it is over
        server.guard().factor = true;
        assert!(push(&mut b, None, false, false).is_err() && load().again);
        let s = sign_in("ay@example.com", PW).unwrap();
        assert!(s.step && !s.signed_in);
        assert!(run(Box::pin(cloud_step("000000".into(), false))).is_err());
        let s = run(Box::pin(cloud_step("123456".into(), false))).unwrap();
        assert!(s.signed_in && s.second && !s.step && !s.locked && !s.again);

        // a forgotten password and a lost phone at once: the recovery code does both
        let s = run(Box::pin(cloud_reset("ay@example.com".into(), "777777".into(), "a new password".into()))).unwrap();
        assert!(s.step && server.guard().password == from_password("ay@example.com", PW).unwrap().0);
        assert!(run(Box::pin(cloud_step(new_code(), true))).is_err());
        let s = run(Box::pin(cloud_step(code.to_lowercase(), true))).unwrap();
        assert!(s.signed_in && !s.second && !s.locked);
        assert!(!s.has_code && server.guard().rescue.is_empty(), "it works once");
        assert_eq!(server.guard().password, from_password("ay@example.com", "a new password").unwrap().0);
        let s = sign_in("ay@example.com", "a new password").unwrap();
        assert!(s.signed_in && !s.locked, "the new password opens the old backup from now on");
        assert_eq!(open_up(&load(), &payload).unwrap()["prefs"]["fm.look"], "mine again");
        // changed again, and the connection goes right before the password itself changes: the old one opens it as before
        server.guard().stuck = true;
        assert!(run(Box::pin(cloud_password("a new password".into(), "one more password".into()))).is_err());
        server.guard().stuck = false;
        let kept = server.guard().row.clone().unwrap()["keys"].clone();
        assert!(kept["next"].is_string() && !sign_in("ay@example.com", "a new password").unwrap().locked);
        // and right after it: the new one opens it, and what was left open is brought to its end
        server.guard().password = from_password("ay@example.com", "one more password").unwrap().0;
        assert!(run(Box::pin(cloud_password("a new password".into(), "x".repeat(9)))).is_err(), "the password this PC still knows is not the one in force");
        assert!(!sign_in("ay@example.com", "one more password").unwrap().locked);
        let kept = server.guard().row.clone().unwrap()["keys"].clone();
        assert!(kept["next"].is_null() && kept["pw"].is_string());
        // another PC of the same person, which only knows the one before
        let mut late = load();
        late.lock = "ab".repeat(32);
        save(&late).unwrap();
        run(Box::pin(cloud_password("one more password".into(), "a new password".into()))).unwrap();
        assert!(!sign_in("ay@example.com", "a new password").unwrap().locked && server.guard().row.clone().unwrap()["keys"]["next"].is_null());
        let code = tauri::async_runtime::block_on(cloud_new_code()).unwrap()["code"].as_str().unwrap().to_string();

        // the same person through an account elsewhere: the backup under the old password opens, and gets one of its own
        assert_eq!(tauri::async_runtime::block_on(cloud_ways()).unwrap(), ["google", "discord"]);
        assert!(come_in("google", "good", "guessed").is_err() && load().way.is_empty());
        let s = come_in("google", "good", "secret").unwrap();
        assert_eq!((s.signed_in, s.locked, s.need, s.way.as_str(), s.name.as_str()), (true, true, "open", "google", "Ay"));
        assert!(push(&mut load(), None, false, false).is_err());
        assert!(run(Box::pin(cloud_lock("not the password".into()))).is_err() && load().lock.is_empty());
        let s = run(Box::pin(cloud_lock("a new password".into()))).unwrap();
        assert!(s.signed_in && !s.locked && s.need.is_empty());
        assert_eq!(open_up(&load(), &payload).unwrap()["prefs"]["fm.look"], "mine again");
        let keys = server.guard().row.clone().unwrap()["keys"].clone();
        assert!(keys["pw"].is_string() && keys["own"].is_string() && keys["code"].is_string());
        // changed: only the backup's lock changes, the account's own password stays
        let before = server.guard().password.clone();
        run(Box::pin(cloud_password("a new password".into(), "third password".into()))).unwrap();
        assert_eq!(server.guard().password, before);
        come_in("google", "good", "secret").unwrap();
        assert!(!run(Box::pin(cloud_lock("third password".into()))).unwrap().locked);
        assert!(!sign_in("ay@example.com", "a new password").unwrap().locked, "the old way in still opens it");
        // forgotten: the recovery code opens it, then a new one is made
        come_in("google", "good", "secret").unwrap();
        let s = run(Box::pin(cloud_unlock(code.clone()))).unwrap();
        assert_eq!((s.locked, s.need), (false, "make"));
        run(Box::pin(cloud_lock("fourth password".into()))).unwrap();
        come_in("google", "good", "secret").unwrap();
        assert!(!run(Box::pin(cloud_lock("fourth password".into()))).unwrap().locked);
        // with no code either: the old one goes, and nothing is sent before there is a password
        come_in("google", "good", "secret").unwrap();
        let s = run(Box::pin(cloud_fresh())).unwrap();
        assert_eq!((s.need, s.backup.as_str(), server.guard().row.is_none()), ("make", "", true));
        run(Box::pin(cloud_lock("fifth password".into()))).unwrap();
        push(&mut load(), Some(&prefs), false, false).unwrap();
        // begun anew on another PC, with a new key: this one takes that key, or asks for the password; it never writes under the old one
        let old = load();
        let theirs = |lock: &str| {
            let mut s = State { key: hex(&random::<32>()), lock: lock.into(), ..old.clone() };
            s.keys = json!({});
            s.keys["own"] = lock_with(&s, &key_of(lock).unwrap(), "own");
            let body = json!({"payload": box_up(&s, &json!({"prefs": {"fm.look": "theirs"}})).unwrap(), "keys": s.keys});
            write(&mut s, body).unwrap();
            s
        };
        let new = theirs(&old.lock);
        let mut a = old.clone();
        push(&mut a, None, false, false).unwrap();
        assert_eq!(a.key, new.key);
        assert!(open_up(&new, &server.guard().row.clone().unwrap()["payload"]).is_some());
        let new = theirs(&"ab".repeat(32));
        let n = server.guard().n;
        assert!(push(&mut a, None, false, false).is_err() && a.key.is_empty() && status(&a).need == "open");
        assert_eq!(server.guard().n, n, "nothing was written");
        // what an earlier version left: sealed with one key, another one kept under the password
        let mut s = new.clone();
        s.keys["own"] = lock_with(&State { key: "cd".repeat(32), ..new.clone() }, &key_of(&new.lock).unwrap(), "own");
        write_keys(&mut s).unwrap();
        push(&mut new.clone(), None, false, false).unwrap();
        s.keys = server.guard().row.clone().unwrap()["keys"].clone();
        assert_eq!(unlock_with(&s, &key_of(&new.lock).unwrap(), "own"), Some(new.key.clone()));
        let mut back = old.clone();
        server.guard().row = None;
        push(&mut State { there: String::new(), seen: String::new(), keys: json!({}), ..back.clone() }, Some(&prefs), false, false).unwrap();
        back.there = super::row(&mut back).unwrap().unwrap().at;
        save(&back).unwrap();
        // the second step is asked for on this way too
        server.guard().factor = true;
        assert!(come_in("discord", "good", "secret").unwrap().step);
        let s = run(Box::pin(cloud_step("123456".into(), false))).unwrap();
        assert_eq!((s.signed_in, s.second, s.need, s.way.as_str()), (true, true, "open", "discord"));
        assert!(!run(Box::pin(cloud_lock("fifth password".into()))).unwrap().locked);
        // the account goes with its files, or not at all; and only for who comes back from the browser as the same person
        server.guard().pages.insert("0".repeat(32), vec![1]);
        assert!(wipe_after("bad", "secret").is_err());
        server.guard().stuck = true;
        assert!(wipe_after("good", "secret").is_err() && load().user_id == "u1" && !server.guard().gone);
        server.guard().stuck = false;
        let mut other = load();
        other.user_id = "u2".into();
        save(&other).unwrap();
        assert!(wipe_after("good", "secret").is_err() && !server.guard().gone);
        other.user_id = "u1".into();
        // (a backup that was never opened is no reason to keep somebody)
        (other.key, other.lock) = Default::default();
        save(&other).unwrap();
        assert!(!wipe_after("good", "secret").unwrap().signed_in && server.guard().gone && server.guard().pages.is_empty());
        for secret in ["a new password", "one more password", "third password", "fourth password", "fifth password"] {
            assert!(!server.guard().seen.contains(secret), "{secret}");
        }
        TEST_SERVER.guard().clear();
    }
}

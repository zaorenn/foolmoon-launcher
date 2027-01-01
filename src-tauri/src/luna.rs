//! Luna: what is only for its members, and the codes that open it.
//!
//! - A code opens it, a copy built to be worked on has it, and it is paid for, a month or a year at a time, where the payment gate answers. Paying happens on
//!   the page of the payment service (Polar), in the browser: no card number ever comes near FoolMoon, and what was paid the gate tells the
//!   account server itself. This PC only asks.
//! - Luna belongs to a FoolMoon account, and the server alone says whether it is open (cloud/schema.sql). A code becomes the first
//!   account's that uses it; nobody else can use it after that. Only the one account that makes FoolMoon can have codes made.
//! - What the server last said is kept here, sealed, so Luna stays open without the internet: for a month, or a year when it was bought, for the account that was asked.
//! - Once `PASS` names a key, that word is the payment gate's, signed for this account on this PC, and nothing unsigned opens Luna.
//!   (This keeps out a made-up file or a made-up server. A changed build is something no check on the PC can stop.)

use crate::{cloud::people, vault};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const DAY: u64 = 86_400;
/// Without a word from the server Luna stays open for so long; what was bought, to the end of its time, once it can no longer be given back.
const TRUST: u64 = 30 * DAY;
const TRUST_BOUGHT: u64 = 365 * DAY;
const START: &str = "LUNA-";
/// The public half of the key the gate signs with (hex). Empty until the gate stands: the account server's own answer is taken as it is.
const PASS: &str = match option_env!("FOOLMOON_PASS_KEY") {
    Some(k) => k,
    None => "",
};

/// What the server last said, and to whom.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    user: String,
    /// Open until then (seconds since 1970), by this PC's clock.
    until: u64,
    forever: bool,
    /// This account can have codes made.
    owner: bool,
    /// Used a code before.
    tried: bool,
    /// The free week is still there for it.
    trial: bool,
    /// Paid for, not opened by a code.
    paid: bool,
    /// Until then (seconds since 1970) what was paid can be had back, here in the app.
    back: u64,
    /// Open on as many PCs as one account may have, and not on this one.
    full: bool,
    /// Days of Luna in all, up to when the server was asked.
    days: u64,
    /// Bought in the first month it was sold.
    first: bool,
    /// When the server said so.
    asked: u64,
    /// The latest moment seen: a clock set back opens nothing again.
    seen: u64,
    /// The gate's word as it was signed, and its signature.
    word: String,
    sign: String,
}
impl Kept {
    /// What a word of the gate opens: only one signed with `key`, for this account on this PC.
    fn signed(word: &str, sign: &str, key: &str, user: &str, pc: &str) -> Option<Kept> {
        let (key, sig) = (crate::updater::unhex::<32>(key)?, crate::updater::unhex::<64>(sign)?);
        let key = ed25519_dalek::VerifyingKey::from_bytes(&key).ok()?;
        key.verify_strict(format!("FoolMoon Luna\n{word}").as_bytes(), &ed25519_dalek::Signature::from_bytes(&sig)).ok()?;
        let v: Value = serde_json::from_str(word).ok()?;
        let ours = !user.is_empty() && v["user"] == user && v["pc"] == pc;
        ours.then(|| Kept { word: word.into(), sign: sign.into(), ..Kept::said(user, &v, v["at"].as_u64().unwrap_or(0)) })
    }
    /// What was kept, as far as it is to be believed: with a key, the signed word and nothing written beside it.
    fn believed(self, key: &str, pc: impl Fn(&str) -> String) -> Kept {
        if key.is_empty() {
            return self;
        }
        let seen = self.seen;
        Kept::signed(&self.word, &self.sign, key, &self.user, &pc(&self.user)).map(|k| Kept { seen: seen.max(k.seen), ..k }).unwrap_or_default()
    }
    fn said(user: &str, v: &Value, now: u64) -> Kept {
        let left = v["left"].as_u64().unwrap_or(0);
        Kept { user: user.into(), until: if left > 0 { now + left } else { 0 }, forever: v["forever"] == true, owner: v["owner"] == true, tried: v["used"].as_u64().unwrap_or(0) > 0, trial: v["trial"] == true, paid: v["paid"] == true, back: v["back"].as_u64().filter(|b| *b > 0).map_or(0, |b| now + b), full: v["full"] == true, days: v["days"].as_u64().unwrap_or(0).min(36_500), first: v["first"] == true, asked: now, seen: now, ..Kept::default() }
    }
    /// Days of Luna up to `now`: what the server counted, and those gone by since while it was open.
    fn lived(&self, user: &str, now: u64) -> u64 {
        if user.is_empty() || self.user != user {
            return 0;
        }
        let end = if self.forever { now } else { now.min(self.until) };
        self.days + end.saturating_sub(self.asked) / DAY
    }
    /// Seconds left of what a code opened, for `user` at `now`.
    fn left(&self, user: &str, now: u64) -> u64 {
        if self.known(user, now) { self.until.saturating_sub(now.max(self.seen)) } else { 0 }
    }
    fn has(&self, user: &str, now: u64) -> bool {
        self.known(user, now) && self.forever || self.left(user, now) > 0
    }
    fn known(&self, user: &str, now: u64) -> bool {
        !user.is_empty() && self.user == user && now.max(self.seen) < self.asked + if (self.forever || self.paid) && self.back == 0 { TRUST_BOUGHT } else { TRUST }
    }
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

fn file() -> PathBuf {
    crate::store::dir().join("luna.dat")
}
fn now() -> u64 {
    crate::chats::now_ms() / 1000
}
fn with<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    let mut g = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let k = g.get_or_insert_with(|| vault::read(&file()).and_then(|b| serde_json::from_slice::<Kept>(&b).ok()).unwrap_or_default().believed(PASS, pc));
    let was = k.clone();
    let r = f(k);
    if *k != was {
        let _ = vault::write_sealed(&file(), &serde_json::to_vec(k).unwrap_or_default());
    }
    r
}

/// The twenty signs of a code. What a message did to it (spaces, line ends, small letters, an O for a 0) does no harm.
fn read(text: &str) -> Option<String> {
    let t: String = text.chars().filter(|c| c.is_alphanumeric()).collect::<String>().to_ascii_uppercase();
    let t = t.strip_prefix("LUNA")?;
    let s: String = t.chars().map(|c| match c { 'O' => '0', 'I' | 'L' => '1', c => c }).collect();
    (s.len() == 20 && s.chars().all(|c| "0123456789ABCDEFGHJKMNPQRSTVWXYZ".contains(c))).then_some(s)
}
/// As it is given away: in fours.
fn show(code: &str) -> String {
    START.to_string() + &code.as_bytes().chunks(4).map(String::from_utf8_lossy).collect::<Vec<_>>().join("-")
}

/// Asks the server what this account has.
fn ask() -> Result<(), String> {
    if !PASS.is_empty() {
        let user = people::account();
        let pc = pc(&user);
        let (code, v) = gate("/v1/pass", Some(json!({ "pc": pc })))?;
        let k = Kept::signed(v["word"].as_str().unwrap_or_default(), v["sign"].as_str().unwrap_or_default(), PASS, &user, &pc).ok_or_else(|| format!("no pass ({code})"))?;
        // (an older word, played again, does not take the place of a newer one)
        with(|was| if was.user != k.user || k.asked >= was.asked { *was = Kept { seen: k.seen.max(now()), ..k } });
        return Ok(());
    }
    let (user, v) = people::as_me("luna_mine", json!({}))?;
    with(|k| *k = Kept::said(&user, &v, now()));
    Ok(())
}

fn state() -> Value {
    let user = people::account();
    with(|k| {
        let t = now();
        // written once an hour at most: a clock set back by more than that is noticed
        if k.asked > 0 && t > k.seen + 3600 {
            k.seen = t;
        }
        let mine = !user.is_empty() && k.user == user;
        json!({ "has": cfg!(debug_assertions) || k.has(&user, t), "maker": mine && k.owner, "forever": mine && k.forever, "left": k.left(&user, t), "tried": mine && k.tried, "trial": mine && k.trial, "paid": mine && k.paid, "back": if mine && k.paid { k.back.saturating_sub(t) } else { 0 }, "full": mine && k.full, "days": k.lived(&user, t), "first": mine && k.first, "card": card(&user), "account": !user.is_empty(), "second": !user.is_empty() && people::second() })
    })
}

/// Luna is open here, for the account that is signed in.
pub fn has() -> bool {
    state()["has"] == true
}
/// This is the account of whoever makes FoolMoon.
pub fn maker() -> bool {
    state()["maker"] == true
}

#[tauri::command]
pub fn luna_state() -> Value {
    state()
}

/// A new code, for the maker to give away. The server makes it, and only for their account.
#[tauri::command]
pub async fn luna_code() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let t = crate::tools::t;
        let (_, v) = people::as_me("luna_make", json!({}))?;
        match v.as_str() {
            Some(c) if c.len() == 20 => Ok(show(c)),
            Some("often") => Err(t("Bugün çok kod ürettin. Yarın yeniden dene.", "You made many codes today. Try again tomorrow.")),
            _ => Err(t("Kodları yalnız FoolMoon'u yapan üretebilir.", "Only whoever makes FoolMoon can make codes.")),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn luna_use(app: AppHandle, code: String) -> Result<Value, String> {
    let got = tauri::async_runtime::spawn_blocking(move || {
        let t = crate::tools::t;
        let wrong = || t("Bu kod doğru görünmüyor. Baştan sona kopyalandığından emin ol.", "That code does not look right. Make sure all of it was copied.");
        let c = read(&code).ok_or_else(wrong)?;
        if people::account().is_empty() {
            return Err(t("Kod hesabına bağlanır: önce Ayarlar ▸ Hesap'tan giriş yap.", "The code is tied to your account: sign in first, in Settings ▸ Account."));
        }
        match people::as_me("luna_use", json!({ "code_": c }))?.1.as_str() {
            Some("ok") => {}
            Some("used") => return Err(t("Bu kod daha önce kullanıldı. Her kod tek kişiliktir.", "That code was used before. Each code is for one person.")),
            Some("other") => return Err(t("Bu kod başka bir hesap için üretildi.", "That code was made for another account.")),
            Some("late") => return Err(t("Bu kodun süresi geçmiş.", "That code is too old to be used.")),
            Some("often") => return Err(t("Çok sık denedin. Bir saat sonra yeniden dene.", "That was tried too often. Try again in an hour.")),
            _ => return Err(wrong()),
        }
        ask()?;
        Ok(state())
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.emit("luna", &got);
    crate::mind::luna_changed();
    Ok(got)
}

/* ---- the free week ---- */

/// The number the PC's maker gave it, out of what the board says of itself; none where the maker left it blank or gave every PC the same.
fn board(table: &[u8]) -> Option<&[u8]> {
    let mut at = table.get(8..)?;
    while at.len() > 4 && at[1] >= 4 {
        let len = at[1] as usize;
        if at[0] == 1 {
            let id = at.get(..len)?.get(8..24)?;
            return (id.iter().any(|b| *b != id[0]) && id != [0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0, 7, 0, 8, 0, 9]).then_some(id);
        }
        // its words come after it, and end with two empty bytes
        let words = at.get(len..)?;
        at = words.get(words.windows(2).position(|w| w == [0, 0])? + 2..)?;
    }
    None
}
/// The number of an account's own card, which its markings grow out of: eight digits of a hash, none of the account's own.
fn card(user: &str) -> String {
    if user.is_empty() {
        return String::new();
    }
    let mut h = crate::updater::Sha256::new();
    h.update(format!("FoolMoon card\n{user}").as_bytes());
    h.hex()[..8].into()
}
/// What a pass is made out to: this PC for this account, as a hash that says nothing of either and is another one for every account.
fn pc(user: &str) -> String {
    let mut h = crate::updater::Sha256::new();
    h.update(format!("FoolMoon pass\n{user}\n{}", crate::procs::reg(r"SOFTWARE\Microsoft\Cryptography", "MachineGuid")).as_bytes());
    h.hex()
}
/// What the server knows this PC by for the free week: hashes, of the board's number and of Windows' own. The numbers themselves are not sent.
fn marks() -> Vec<String> {
    use windows::Win32::System::SystemInformation::{GetSystemFirmwareTable, RSMB};
    let mut table = vec![0; unsafe { GetSystemFirmwareTable(RSMB, 0, None) } as usize];
    unsafe { GetSystemFirmwareTable(RSMB, 0, Some(&mut table)) };
    let windows = crate::procs::reg(r"SOFTWARE\Microsoft\Cryptography", "MachineGuid");
    let hash = |id: &[u8]| {
        let mut h = crate::updater::Sha256::new();
        h.update(b"FoolMoon free week\n");
        h.update(id);
        h.hex()
    };
    board(&table).into_iter().chain((!windows.is_empty()).then_some(windows.as_bytes())).map(hash).collect()
}

/// Opens Luna for a week, once: the server decides, by the account, its mail address, this PC and the network.
#[tauri::command]
pub async fn luna_try(app: AppHandle) -> Result<Value, String> {
    let got = tauri::async_runtime::spawn_blocking(|| {
        let t = crate::tools::t;
        if people::account().is_empty() {
            return Err(t("Deneme hesabına bağlanır: önce Ayarlar ▸ Hesap'tan giriş yap.", "The trial is tied to your account: sign in first, in Settings ▸ Account."));
        }
        match people::as_me("luna_try", json!({ "pcs_": marks() }))?.1.as_str() {
            Some("ok") => {}
            Some("had") => return Err(t("Ücretsiz deneme bu hesapta, e-postada ya da bilgisayarda daha önce kullanıldı.", "The free trial was used before, with this account, mail address or PC.")),
            Some("mail") => return Err(t("Önce e-posta adresini doğrula.", "Confirm your mail address first.")),
            Some("many") => return Err(t("Bu ağdan kısa sürede çok deneme açıldı. Bir hafta sonra yeniden dene.", "Many trials were started from this network. Try again in a week.")),
            Some("often") => return Err(t("Çok sık denedin. Bir saat sonra yeniden dene.", "That was tried too often. Try again in an hour.")),
            _ => return Err(t("Deneme şu an açılamıyor. Biraz sonra yeniden dene.", "The trial cannot be opened right now. Try again in a while.")),
        }
        ask()?;
        Ok(state())
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.emit("luna", &got);
    crate::mind::luna_changed();
    Ok(got)
}

/* ---- paying ---- */

/// Where the payment gate is; a build can be given another, or an empty one: then nothing is sold.
const GATE: &str = match option_env!("FOOLMOON_PAY_URL") {
    Some(u) => u,
    None => "https://luna-pay.foolmoon.workers.dev",
};
/// A page of the payment service, and nothing that only looks like one: whatever the gate says, no other address is opened.
fn pay_page(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    url.len() < 2000 && url.bytes().all(|b| b.is_ascii_graphic() && !b"\\\"'<>^`{|}".contains(&b)) && host.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.') && (host == "polar.sh" || host.ends_with(".polar.sh"))
}
/// A page made for one payment by the service for Turkey: an address with nothing in it but the page's own name.
fn lira_page(url: &str) -> bool {
    url.strip_prefix("https://www.paytr.com/link/").is_some_and(|n| !n.is_empty() && n.len() <= 40 && n.bytes().all(|b| b.is_ascii_alphanumeric()))
}
/// Asks the gate; `body` none only looks at what is sold and says nothing of who asks.
fn gate(path: &str, body: Option<Value>) -> Result<(u16, Value), String> {
    if !GATE.starts_with("https://") {
        return Ok((404, Value::Null));
    }
    let net: ureq::Agent = ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(Duration::from_secs(25))).timeout_connect(Some(Duration::from_secs(10))).max_redirects(0).max_redirects_will_error(false).http_status_as_error(false).build().into();
    let url = format!("{}{path}", GATE.trim_end_matches('/'));
    let mut r = match body {
        None => net.get(url).call(),
        Some(b) => net.post(url).header("authorization", format!("Bearer {}", people::pass()?)).send_json(b),
    }
    .map_err(crate::tools::unreached)?;
    Ok((r.status().as_u16(), r.body_mut().with_config().limit(1 << 16).read_json().unwrap_or(Value::Null)))
}

/// What is sold of what the gate offers. A gate that sells none of the plans there are now answers with what they will cost, to be
/// looked at only: the day it sells them they can be bought, in this version too. Pure.
fn on_sale(said: &Value) -> Value {
    let known: Vec<&Value> = said.as_array().into_iter().flatten().filter(|p| matches!(p["plan"].as_str(), Some("year" | "month" | "tr-year"))).collect();
    if !known.is_empty() {
        return json!(known);
    }
    json!([{ "plan": "year", "amount": 1000, "currency": "USD", "later": 1500, "soon": true }, { "plan": "month", "amount": 100, "currency": "USD", "later": 200, "soon": true }])
}

/// What Luna costs, or nothing when nobody answers. The price is the payment service's own.
#[tauri::command]
pub async fn luna_plans() -> Value {
    let got = tauri::async_runtime::spawn_blocking(|| gate("/v1/price", None)).await;
    match got {
        Ok(Ok((200, v))) if v["plans"].is_array() => on_sale(&v["plans"]),
        _ => json!([]),
    }
}

/// Opens the page where Luna is paid for (`plan`: "year" or "month", or "tr-year" in lira), or, with none, the one with the receipt.
#[tauri::command]
pub async fn luna_pay(app: AppHandle, plan: Option<String>) -> Result<(), String> {
    let t = crate::tools::t;
    if people::account().is_empty() {
        return Err(t("Luna hesabına bağlanır: önce Ayarlar ▸ Hesap'tan giriş yap.", "Luna is tied to your account: sign in first, in Settings ▸ Account."));
    }
    let buying = plan.is_some();
    let second = || t("Satın almak için iki adımlı giriş açık olmalı: Ayarlar ▸ Hesap'tan aç.", "Buying needs two-step sign-in: turn it on in Settings ▸ Account.");
    if buying && !people::second() {
        return Err(second());
    }
    let (code, v) = tauri::async_runtime::spawn_blocking(move || match plan {
        Some(p) => gate("/v1/buy", Some(json!({ "plan": p }))),
        None => gate("/v1/manage", Some(json!({}))),
    })
    .await
    .map_err(|e| e.to_string())??;
    let url = v["url"].as_str().unwrap_or_default();
    match code {
        200 if pay_page(url) || lira_page(url) => crate::cmd::launcher::open_target(url.into())?,
        409 => {
            follow(app);
            return Err(t("Luna zaten açık; ikinci kez ödeme alınmadı. Süresinin sonuna doğru uzatabilirsin.", "Luna is open already; nothing was charged again. You can keep it longer near its end."));
        }
        403 => return Err(second()),
        404 => return Err(t("Bu hesapta bir satın alma bulunamadı.", "No purchase was found on this account.")),
        _ => return Err(t("Ödeme sayfası şu an açılamıyor. Biraz sonra yeniden dene; para çekilmedi.", "The payment page cannot be opened right now. Try again in a while; nothing was charged.")),
    }
    if buying {
        follow(app);
    }
    Ok(())
}
/// Gives Luna back and the money with it: in the first 30 days, once for an account. The gate looks at the order itself; nothing is sent but who asks.
#[tauri::command]
pub async fn luna_refund(app: AppHandle) -> Result<Value, String> {
    let got = tauri::async_runtime::spawn_blocking(|| {
        let t = crate::tools::t;
        match gate("/v1/refund", Some(json!({})))?.0 {
            200 => {}
            403 => return Err(t("İade için iki adımlı giriş açık olmalı: Ayarlar ▸ Hesap'tan aç.", "A refund needs two-step sign-in: turn it on in Settings ▸ Account.")),
            404 => return Err(t("Bu hesapta bir satın alma bulunamadı.", "No purchase was found on this account.")),
            409 => return Err(t("Her hesap bir kez iade edebilir; bu hesapta daha önce iade yapılmış.", "Each account can have one refund, and this one had it.")),
            410 => return Err(t("İade süresi dolmuş: satın aldıktan sonraki ilk 30 gün içinde yapılabiliyordu.", "It is too late: refunds are for the first 30 days after buying.")),
            _ => return Err(t("İade şu an yapılamadı; Luna'n olduğu gibi duruyor. Biraz sonra yeniden dene.", "The refund could not be made right now; your Luna is as it was. Try again in a while.")),
        }
        ask()?;
        Ok(state())
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.emit("luna", &got);
    crate::mind::luna_changed();
    Ok(got)
}
/// After the payment page was opened: looks now and then whether it was paid, for a quarter of an hour, once at a time.
fn follow(app: AppHandle) {
    static ON: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::SeqCst;
    if ON.swap(true, SeqCst) {
        return;
    }
    let _ = std::thread::Builder::new().name("luna-pay".into()).spawn(move || {
        let had = with(|k| k.until);
        for i in 0..60 {
            // the gate's own word comes with the payment; asking it to look again is for when that got lost
            if i % 4 == 0 {
                let _ = gate("/v1/sync", Some(json!({})));
            }
            if ask().is_ok() && with(|k| k.paid && k.until > had + DAY) {
                let _ = app.emit("luna", &state());
                crate::mind::luna_changed();
                break;
            }
            std::thread::sleep(Duration::from_secs(15));
        }
        ON.store(false, SeqCst);
    });
}

static WATCH: OnceLock<std::thread::Thread> = OnceLock::new();
/// Somebody signed in or out: looked at again now.
pub fn wake() {
    if let Some(t) = WATCH.get() {
        t.unpark();
    }
}

/// Asks the server twice a day and when the account changes, and tells the windows when Luna opens or ends: to the minute when a trial runs out.
pub fn watch(app: AppHandle) {
    let _ = std::thread::Builder::new().name("luna".into()).spawn(move || {
        let _ = WATCH.set(std::thread::current());
        let mut was = state();
        // (a start of the PC has enough to do)
        std::thread::park_timeout(Duration::from_secs(20));
        loop {
            let user = people::account();
            let due = !user.is_empty() && with(|k| k.user != user || now() > k.asked + DAY / 2 || (k.until > 0 && now() > k.until && k.asked < k.until));
            if due {
                if let Err(e) = ask() {
                    crate::logs::write("foolmoon", &format!("luna: {e}"));
                }
            }
            let s = state();
            if ["has", "maker", "forever", "account", "trial", "paid", "full"].iter().any(|k| s[*k] != was[*k]) {
                was = s.clone();
                let _ = app.emit("luna", &s);
                crate::mind::luna_changed();
            }
            let left = s["left"].as_u64().unwrap_or(0);
            std::thread::park_timeout(Duration::from_secs(if left > 0 { left.min(1800) + 1 } else { 1800 }));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_is_read_as_people_copy_it() {
        let code = "0123456789ABCDEFGHJK";
        assert_eq!(show(code), "LUNA-0123-4567-89AB-CDEF-GHJK");
        for w in ["LUNA-0123-4567-89AB-CDEF-GHJK", "  luna 0123 4567\r\n89ab cdefghjk ", "LUNA-O1Z3-4567-89AB-CDEF-GHJK".replace('Z', "2").as_str(), "LUNA-0I23-4567-89AB-CDEF-GHJK"] {
            assert_eq!(read(w).as_deref(), Some(code), "{w}");
        }
        for w in ["", "LUNA-", "LUNA-0123", "0123-4567-89AB-CDEF-GHJK", "LUNA-0123-4567-89AB-CDEF-GHJKM", "LUNA-0123-4567-89AB-CDEF-GHJU", "LUNA-0123-4567-89AB-CDEF-GHJé"] {
            assert_eq!(read(w), None, "{w}");
        }
    }

    #[test]
    fn a_pc_is_known_by_its_own_number_and_not_by_one_many_share() {
        let id: Vec<u8> = (1..17).collect();
        let table = |id: &[u8]| [&[0u8; 8][..], &[0, 5, 0, 0, 9], b"Maker\0\0", &[1, 27, 1, 0, 1, 2, 3, 4], id, &[6, 1, 1], b"x\0\0"].concat();
        assert_eq!(board(&table(&id)), Some(&id[..]));
        for no in [[0; 16], [255; 16], [0, 2, 0, 3, 0, 4, 0, 5, 0, 6, 0, 7, 0, 8, 0, 9]] {
            assert_eq!(board(&table(&no)), None);
        }
        assert!(board(&[]).is_none() && board(&table(&id)[..30]).is_none());
        let m = marks();
        assert!((1..=2).contains(&m.len()) && m.iter().all(|x| x.len() == 64 && x.bytes().all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())) && m == marks());
    }

    #[test]
    fn only_a_word_signed_for_this_account_on_this_pc_opens_luna() {
        use ed25519_dalek::Signer;
        let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let ours = ed25519_dalek::SigningKey::from_bytes(&[7; 32]);
        let key = hex(ours.verifying_key().as_bytes());
        let t = 1_800_000_000;
        let word = json!({"user": "u1", "pc": "p1", "at": t, "left": 7 * DAY, "paid": true}).to_string();
        let sign = |k: &ed25519_dalek::SigningKey, s: &str| hex(&k.sign(s.as_bytes()).to_bytes());
        let good = sign(&ours, &format!("FoolMoon Luna\n{word}"));
        let k = Kept::signed(&word, &good, &key, "u1", "p1").unwrap();
        assert!(k.has("u1", t) && k.paid && !k.has("u1", t + 7 * DAY));
        // what can still be given back is not open for a year without a word
        let bought = Kept { until: t + 365 * DAY, ..k };
        let new = Kept { back: t + 20 * DAY, ..bought.clone() };
        assert!(new.has("u1", t + 29 * DAY) && !new.has("u1", t + 30 * DAY));
        assert!(bought.has("u1", t + 364 * DAY) && !bought.has("u1", t + 365 * DAY) );
        let other = sign(&ed25519_dalek::SigningKey::from_bytes(&[8; 32]), &format!("FoolMoon Luna\n{word}"));
        for (w, s, u, p) in [(word.as_str(), other.as_str(), "u1", "p1"), (&word, &sign(&ours, &word), "u1", "p1"), (&word.replace("604800", "904800"), &good, "u1", "p1"), (&word, &good, "u2", "p1"), (&word, &good, "u1", "p2"), (&word, "", "u1", "p1"), ("", "", "", "")] {
            assert!(Kept::signed(w, s, &key, u, p).is_none(), "{w} {u} {p}");
        }
        // a file somebody wrote themselves: whatever stands beside the word counts for nothing
        let made_up = Kept { user: "u1".into(), forever: true, asked: t, ..Kept::default() };
        assert!(!made_up.clone().believed(&key, |_| "p1".into()).has("u1", t) && made_up.clone().believed("", |_| "p1".into()).has("u1", t));
        let mixed = Kept { word, sign: good, until: t + 900 * DAY, seen: t + DAY, ..made_up }.believed(&key, |_| "p1".into());
        assert!(!mixed.forever && mixed.seen == t + DAY && mixed.left("u1", t) == 6 * DAY);
    }

    #[test]
    fn a_card_counts_the_days_it_was_open_and_is_one_s_own() {
        let t = 1_800_000_000;
        let k = Kept::said("u1", &json!({"left": 7 * DAY, "days": 40, "first": true, "paid": true}), t);
        assert!(k.first);
        // it goes on while it is open, and stands still afterwards
        assert_eq!([t, t + 3 * DAY, t + 7 * DAY, t + 90 * DAY].map(|now| k.lived("u1", now)), [40, 43, 47, 47]);
        assert_eq!((k.lived("u2", t), k.lived("", t), Kept::default().lived("", t)), (0, 0, 0));
        let k = Kept::said("u1", &json!({"forever": true, "days": 10}), t);
        assert_eq!(k.lived("u1", t + 5 * DAY), 15);
        assert!(card("u1").len() == 8 && card("u1") == card("u1") && card("u1") != card("u2") && card("").is_empty());
    }

    #[test]
    fn only_the_payment_service_is_opened() {
        let year = json!([{ "plan": "year", "amount": 1200, "currency": "USD" }]);
        assert_eq!(on_sale(&year), year);
        for old in [json!([]), json!([{ "plan": "once", "amount": 1000, "currency": "USD" }])] {
            assert!(on_sale(&old).as_array().is_some_and(|l| l.len() == 2 && l.iter().all(|p| p["soon"] == true)));
        }
        for u in ["https://polar.sh/checkout/x", "https://buy.polar.sh/polar_c_abc?x=1", "https://sandbox.polar.sh/a"] {
            assert!(pay_page(u), "{u}");
        }
        for u in ["", "http://polar.sh/x", "https://polar.sh.evil.com/x", "https://evilpolar.sh/", "https://polar.sh@evil.com/", "https://evil.com/?polar.sh", "https://evil.com#.polar.sh", "https://polar.sh:81/", "https://evil.com\\.polar.sh/", "https://polar.sh/a b", "https://polar.sh/\"&calc", "file:///c:/x.exe", "C:\\x.exe"] {
            assert!(!pay_page(u), "{u}");
        }
        assert!(lira_page("https://www.paytr.com/link/NB2Zlz3"));
        for u in ["https://www.paytr.com/link/", "https://www.paytr.com/odeme", "https://www.paytr.com/link/a?x=1", "https://www.paytr.com.evil.com/link/a", "http://www.paytr.com/link/a", "https://www.paytr.com/link/../a"] {
            assert!(!lira_page(u) && !pay_page(u), "{u}");
        }
    }

    #[test]
    fn it_is_open_for_the_account_that_was_asked_and_no_clock_brings_it_back() {
        let t = 1_800_000_000;
        let k = Kept::said("u1", &json!({"left": 7 * DAY, "used": 1}), t);
        assert_eq!((k.left("u1", t), k.left("u1", t + 6 * DAY), k.left("u1", t + 7 * DAY)), (7 * DAY, DAY, 0));
        assert!(k.tried && k.has("u1", t) && !k.has("u2", t) && !k.has("", t), "another account on this PC has nothing of it");
        // seen at its end, then the clock goes back
        assert!(!Kept { seen: t + 7 * DAY, ..k }.has("u1", t));
        // without an end, but not for ever without a word from the server
        let k = Kept::said("u1", &json!({"left": 0, "forever": true, "owner": true}), t);
        assert!(k.owner && k.has("u1", t + 364 * DAY) && !k.has("u1", t + 365 * DAY));
        // nothing, or nonsense, opens nothing
        for v in [json!({"left": 0, "forever": false}), Value::Null, json!("ok"), json!({"forever": "yes", "left": -5})] {
            assert!(!Kept::said("u1", &v, t).has("u1", t), "{v}");
        }
        assert!(!Kept::default().has("", 0));
    }
}

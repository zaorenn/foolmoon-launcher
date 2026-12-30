//! Ay Köprüsü in the notch. MoonFiles' Ferry speaks with the paired phone (and with other PCs) over the
//! home network, encrypted, and keeps what they say in the shared `phone.json`; FoolMoon reads it there:
//! the notifications come to the notch as messages do, and wait like them while a focus session runs;
//! only those newer than the last one shown, nothing on the first look (what came before FoolMoon
//! started is not news). What the notch says back (an answer, a button, "find my phone", a file) waits
//! in `phone-out.json`; Ferry takes it from there and writes into `phone.json` how it went.

use crate::inbox::Way;
use crate::messages::Message;
use crate::Lock;
use foolmoon_core::shared;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn notes(file: &Value) -> &[Value] {
    file.get("notes").and_then(Value::as_array).map(|a| a.as_slice()).unwrap_or_default()
}

/// The package an Android notification's key names ("0|com.whatsapp|1|…"). Pure.
fn package(key: &str) -> Option<&str> {
    key.split('|').nth(1).filter(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c)))
}

/// The notifications newer than `since`, oldest first, as the notch's messages and how each is answered. Pure.
pub fn news(file: &Value, since: u64) -> Vec<(Message, Way)> {
    let phone = file.get("name").and_then(Value::as_str).unwrap_or("Telefon");
    let mut out: Vec<(Message, Way)> = notes(file)
        .iter()
        .filter_map(|n| {
            let at = n.get("at")?.as_u64()?;
            if at <= since {
                return None;
            }
            let (peer, key) = (s(n, "peer"), s(n, "key"));
            // an older Ay Köprüsü sends no key: its notifications can only be read
            let answers = !peer.is_empty() && !key.is_empty();
            let m = Message {
                id: at,
                app: s(n, "app"),
                from: s(n, "title"),
                text: s(n, "body"),
                time: at,
                reply: answers && n["reply"] == true,
                buttons: if answers { n["actions"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() } else { vec![] },
                phone: Some(n.get("phone").and_then(Value::as_str).unwrap_or(phone).to_string()),
                icon: package(&key).map(|p| format!("phone:{p}")),
                kind: s(n, "kind"),
                ..Default::default()
            };
            Some((m, if answers { Way::Phone { peer, key } } else { Way::None }))
        })
        .collect();
    out.sort_by_key(|(m, _)| m.time);
    out
}

/// The (device, key) of every notification still on the phone. Pure.
fn there(file: &Value) -> HashSet<(String, String)> {
    notes(file).iter().map(|n| (s(n, "peer"), s(n, "key"))).filter(|(_, k)| !k.is_empty()).collect()
}

static SEEN: AtomicU64 = AtomicU64::new(0);
/// The answers of `phone.json`, for whoever waits for one.
static ANSWERS: Mutex<Vec<Value>> = Mutex::new(Vec::new());
static ANSWERED: Condvar = Condvar::new();

fn read() -> Option<Value> {
    shared::read(&shared::path("phone.json"))
}

/// What the bridge asks (a pairing, files offered) as the notch's messages, by the questions' keys. Pure.
fn asks(file: &Value) -> Vec<(String, Message)> {
    let list = file["ferry"]["asks"].as_array().map(|a| a.as_slice()).unwrap_or_default();
    list.iter()
        .filter(|a| !s(a, "key").is_empty())
        .map(|a| {
            let text = a["lines"].as_array().map(|l| l.iter().filter_map(Value::as_str).collect::<Vec<_>>().join("\n")).unwrap_or_default();
            let m = Message { app: "MoonFiles".into(), from: s(a, "title"), text, time: shared::now_ms(), buttons: vec![s(a, "no"), s(a, "yes")], kind: s(a, "kind"), code: a["code"].as_str().map(String::from), ..Default::default() };
            (s(a, "key"), m)
        })
        .collect()
}

/// Follows the file for as long as FoolMoon runs.
pub fn watch(app: AppHandle) {
    vouch();
    let first = read();
    SEEN.store(first.as_ref().map(|v| notes(v).iter().filter_map(|n| n.get("at")?.as_u64()).max().unwrap_or(0)).unwrap_or(0), Ordering::Relaxed);
    let mut before = first.as_ref().map(there).unwrap_or_default();
    if let Some(v) = &first {
        crate::afar::start(v);
    }
    let mut shown = first.map(|v| state_of(&v, ferry_runs(&v))).unwrap_or_default();
    crate::afar::phones(&shown);
    let mut asked: Vec<(String, u64)> = vec![];
    // Ferry leaves its questions to the notch while this program runs
    let _ = shared::update(&shared::path("phone-out.json"), |m| m.insert("listens".into(), std::process::id().into()) != Some(std::process::id().into()));
    match shared::watch(&["phone.json"], move |_| {
        let Some(v) = read() else { return };
        *ANSWERS.guard() = v.get("answers").and_then(Value::as_array).cloned().unwrap_or_default();
        ANSWERED.notify_all();
        let now = there(&v);
        for (peer, key) in before.difference(&now) {
            crate::inbox::gone(&app, peer, key);
        }
        before = now;
        for (mut m, way) in news(&v, SEEN.load(Ordering::Relaxed)) {
            SEEN.fetch_max(m.time, Ordering::Relaxed);
            // (a number of its own: a page's numbers are not exact above 2^53)
            m.id = crate::messages::next_id();
            crate::messages::notify(&app, m, way);
        }
        let open = asks(&v);
        asked.retain(|(key, id)| {
            let still = open.iter().any(|(k, _)| k == key);
            if !still {
                crate::inbox::over(&app, *id);
            }
            still
        });
        for (key, mut m) in open {
            if !asked.iter().any(|(k, _)| *k == key) {
                m.id = crate::messages::next_id();
                asked.push((key.clone(), m.id));
                crate::inbox::add(&app, m, Way::Ask(key), true);
            }
        }
        let state = state_of(&v, ferry_runs(&v));
        let may_steer = state["on"] == true && state["remote"] == true;
        crate::afar::said(&app, &v, may_steer);
        if state != shown {
            crate::afar::phones(&state);
            let _ = app.emit("phone", &state);
            shown = state;
        }
    }) {
        Ok(w) => std::mem::forget(w),
        Err(e) => crate::logs::write("foolmoon", &format!("the phone's notifications are not followed: {e}")),
    }
}

/// The bridge that wrote this still runs. Its number alone is not enough: after a crash Windows gives it to another program.
fn ferry_runs(v: &Value) -> bool {
    let pid = v["ferry"]["pid"].as_u64().and_then(|p| u32::try_from(p).ok()).filter(|p| *p > 0);
    pid.and_then(crate::procs::exe_path).is_some_and(|p| p.to_ascii_lowercase().ends_with("\\moonfiles.exe"))
}

/// The devices, their batteries, the bridge's own state and what the phone plays, for the notch and Settings. `runs`: the bridge does. Pure.
fn state_of(v: &Value, runs: bool) -> Value {
    let ferry = v.get("ferry").cloned().unwrap_or_default();
    let on = runs && ferry["on"] == true;
    let batteries = v.get("batteries").cloned().unwrap_or_default();
    let devices: Vec<Value> = v
        .get("devices")
        .and_then(Value::as_array)
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|d| {
            let id = s(d, "id");
            json!({ "id": id, "name": d["name"], "os": d["os"], "here": on && d["here"] == true, "battery": batteries.get(&id), "side": d.get("side") })
        })
        .collect();
    json!({
        "installed": foolmoon_core::apps::find("moonfiles").is_some(),
        "on": on,
        "problem": ferry["problem"],
        "name": ferry["name"],
        "link": if on { ferry["link"].clone() } else { Value::Null },
        "qr": if on { ferry["qr"].clone() } else { Value::Null },
        "asks": if on { ferry["asks"].clone() } else { Value::Null },
        "remote": ferry["remote"] == true,
        // (an older MoonFiles does not know of it: no switch is shown)
        "clips": ferry.get("clips"),
        "devices": devices,
        "beside": if on { v["beside"].clone() } else { Value::Null },
        "nearby": if on { v["nearby"].clone() } else { json!([]) },
        "media": if on { song(&v["media"]) } else { Value::Null },
    })
}

/// What the phone plays, its cover as an address the page can show. Pure.
fn song(m: &Value) -> Value {
    let mut m = m.clone();
    if m.is_object() {
        m["cover"] = m["cover"].as_str().and_then(picture).into();
    }
    m
}

/// The words this program left there in the last minute. Every program can write that file: Ferry asks here whether a word is ours
/// before it opens anything ([`vouch`]).
static SAID: Mutex<Vec<(u64, Value)>> = Mutex::new(Vec::new());

/// Answers Ferry's question, for as long as FoolMoon runs.
fn vouch() {
    static ANSWERS: Mutex<Option<foolmoon_core::pipe::Server>> = Mutex::new(None);
    match foolmoon_core::pipe::serve(&foolmoon_core::pipe::said_name(), 2, |line| if is_mine(line) { "yes" } else { "no" }.into()) {
        Ok(s) => *ANSWERS.guard() = Some(s),
        Err(e) => crate::logs::write("foolmoon", &format!("the bridge cannot ask whose words it is given: {e}")),
    }
}
fn is_mine(line: &str) -> bool {
    serde_json::from_str::<Value>(line).is_ok_and(|v| SAID.guard().iter().any(|(_, w)| *w == v))
}

/// Puts words into `phone-out.json` for Ferry; gives their id.
fn leave(peer: &str, mut what: Value) -> Result<String, String> {
    static N: AtomicU64 = AtomicU64::new(0);
    let now = shared::now_ms();
    let id = format!("{now}-{}", N.fetch_add(1, Ordering::Relaxed));
    what["id"] = id.as_str().into();
    what["peer"] = peer.into();
    what["at"] = now.into();
    {
        let mut mine = SAID.guard();
        mine.retain(|(at, _)| now.saturating_sub(*at) < 60_000);
        mine.push((now, what.clone()));
    }
    shared::update(&shared::path("phone-out.json"), |m| {
        let mut list: Vec<Value> = m.get("words").and_then(Value::as_array).cloned().unwrap_or_default();
        // (what nobody took for a minute is not wanted any more)
        list.retain(|w| now.saturating_sub(w["at"].as_u64().unwrap_or(0)) < 60_000);
        list.push(what);
        m.insert("words".into(), list.into());
        true
    })
    .map_err(|e| e.to_string())?;
    Ok(id)
}

/// Says it without waiting for how it went.
pub fn tell(peer: &str, what: Value) {
    let _ = leave(peer, what);
}

fn said(tr: &str, en: &str) -> String {
    if crate::tools::tr() { tr.into() } else { en.into() }
}

/// Ferry's reasons are for logs: these are the user's.
fn reason(e: &str) -> String {
    let has = |w: &str| e.contains(w);
    if has("not answer") || has("no answer") || has("timed out") || has("unknown") || has("no address") || e == "nobody" {
        said("Cihaz şu an ağda değil.", "The device is not on the network right now.")
    } else if e == "over" {
        said("Bu sorunun süresi doldu.", "This question is no longer open.")
    } else if e == "off" {
        said("Köprü kapalı. Ayarlar ▸ Cihazlar'dan açabilirsiniz.", "The bridge is off. Turn it on in Settings ▸ Devices.")
    } else {
        said(&format!("Olmadı: {e}"), &format!("It did not work: {e}"))
    }
}

/// Says it and waits until the device took it (a few seconds at most; a file as long as it takes to begin).
pub fn ask(peer: &str, what: Value) -> Result<(), String> {
    let running = read().and_then(|v| v["ferry"]["pid"].as_u64()).is_some_and(|p| crate::procs::alive(p as u32));
    if !running {
        start()?;
    }
    let files = what.get("files").is_some();
    let id = leave(peer, what)?;
    let until = Instant::now() + if files { Duration::from_secs(600) } else if running { Duration::from_secs(12) } else { Duration::from_secs(30) };
    let mut list = ANSWERS.guard();
    loop {
        if let Some(a) = list.iter().find(|a| a["id"] == id.as_str()) {
            return if a["ok"] == true { Ok(()) } else { Err(reason(a["error"].as_str().unwrap_or("?"))) };
        }
        let left = until.checked_duration_since(Instant::now()).ok_or_else(|| said("Cevap gelmedi.", "No answer came."))?;
        list = ANSWERED.wait_timeout(list, left).unwrap_or_else(|e| e.into_inner()).0;
    }
}

/// MoonFiles without a window, for its bridge.
fn start() -> Result<(), String> {
    crate::veil::shut()?;
    let exe = foolmoon_core::apps::find("moonfiles").map(|a| std::path::PathBuf::from(a.exe)).filter(|e| e.is_file()).ok_or_else(|| said("Köprü MoonFiles ile çalışır; önce onu kurun.", "The bridge works through MoonFiles; install it first."))?;
    std::process::Command::new(exe).arg("--background").spawn().map(|_| ()).map_err(|e| e.to_string())
}

/// The pictures of the phone's apps, as Ferry was sent them. Only what is a picture is handed on.
#[tauri::command]
pub fn phone_icons(pkgs: Vec<String>) -> std::collections::HashMap<String, String> {
    let all: Value = std::fs::read(shared::path("phone-icons.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    pkgs.into_iter().filter_map(|p| Some((picture(all.get(&p)?.get("data")?.as_str()?)?, p))).map(|(d, p)| (p, d)).collect()
}

/// A picture's base64 as an address the page can show: PNG, WebP or JPEG, nothing else. Pure.
fn picture(data: &str) -> Option<String> {
    let kind = if data.starts_with("iVBOR") { "png" } else if data.starts_with("UklGR") { "webp" } else if data.starts_with("/9j/") { "jpeg" } else { return None };
    data.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b)).then(|| format!("data:image/{kind};base64,{data}"))
}

#[tauri::command]
pub fn phone_state() -> Value {
    let v = read().unwrap_or_default();
    state_of(&v, ferry_runs(&v))
}

/// The user picks files for a device (`shell` is the window that asks); gives how many went.
#[tauri::command]
pub async fn phone_send(window: tauri::WebviewWindow, peer: String) -> Result<usize, String> {
    let owner = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    tauri::async_runtime::spawn_blocking(move || {
        let files = crate::dialog::pick_files(owner, &said("Gönderilecek dosyaları seçin", "Choose the files to send"));
        if files.is_empty() {
            return Ok(0);
        }
        ask(&peer, json!({ "files": files })).map(|_| files.len())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The notch and Settings ask Ferry for something: a word (`msg`), files (`files`) or a switch (`do`).
#[tauri::command]
pub async fn phone_ask(peer: Option<String>, what: Value) -> Result<(), String> {
    if !["msg", "files", "do"].iter().any(|k| what.get(*k).is_some()) {
        return Err("nothing to say".into());
    }
    tauri::async_runtime::spawn_blocking(move || ask(&peer.unwrap_or_default(), what)).await.map_err(|e| e.to_string())?
}

/// The device meant by "my phone" or "my other PC": the one that is here. Pure.
fn meant(state: &Value, pc: bool) -> Option<(String, String)> {
    let phone = |d: &&Value| matches!(s(d, "os").as_str(), "android" | "ios");
    let fit: Vec<&Value> = state["devices"].as_array()?.iter().filter(|d| phone(d) != pc).collect();
    let d = fit.iter().find(|d| d["here"] == true).or(fit.first())?;
    Some((s(d, "id"), s(d, "name")))
}

/// What can be asked of a device in words: "ring", "battery", "page" (the open page goes there), "clip" (what was copied last).
/// Gives what to say.
pub fn asked(what: &str, pc: bool) -> Result<String, String> {
    let st = phone_state();
    let Some((id, name)) = meant(&st, pc) else {
        return Err(if pc { said("Eşleştirilmiş başka bir bilgisayar yok. Ayarlar ▸ Cihazlar'dan ekleyebilirsiniz.", "No other PC is paired. You can add one in Settings ▸ Devices.") } else { said("Eşleştirilmiş bir telefon yok. Ayarlar ▸ Cihazlar'dan ekleyebilirsiniz.", "No phone is paired. You can add one in Settings ▸ Devices.") });
    };
    to_device(what, &id, &name, &st)
}
fn to_device(what: &str, id: &str, name: &str, st: &Value) -> Result<String, String> {
    match what {
        "ring" => ask(id, json!({ "msg": { "type": "ring", "on": true } })).map(|()| said(&format!("{name} çalıyor."), &format!("{name} is ringing."))),
        "battery" => {
            let b = st["devices"].as_array().and_then(|l| l.iter().find(|d| d["id"] == id)).map(|d| &d["battery"]).filter(|b| b["percent"].is_u64());
            let b = b.ok_or_else(|| said(&format!("{name} pilini henüz söylemedi."), &format!("{name} hasn't told its battery yet.")))?;
            let (p, c) = (b["percent"].as_u64().unwrap_or(0), b["charging"] == true);
            Ok(said(&format!("{name}: %{p}{}", if c { ", şarj oluyor" } else { "" }), &format!("{name}: {p}%{}", if c { ", charging" } else { "" })))
        }
        "page" => crate::page::send(id).map(|p| {
            let t = if p.title.is_empty() { crate::cards::host(&p.url) } else { p.title };
            said(&format!("{name} cihazında açıldı: {t}"), &format!("Opened on {name}: {t}"))
        }),
        "clip" => {
            let text = crate::clipboard::newest_text().filter(|t| t.len() <= 64 << 10).ok_or_else(|| said("Gönderilecek kopyalanmış bir metin yok.", "There is no copied text to send."))?;
            ask(id, json!({ "msg": { "type": "clip", "text": text } })).map(|()| said(&format!("Kopyalanan metin {name} panosunda."), &format!("The copied text is on {name}'s clipboard.")))
        }
        _ => Err("?".into()),
    }
}
/// The launcher's commands for one device.
#[tauri::command]
pub async fn device_do(what: String, id: String, name: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || to_device(&what, &id, &name, &phone_state())).await.map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_new_notifications_come_oldest_first_with_the_phones_name() {
        let f = json!({ "name": "Pixel", "notes": [
            { "peer": "p1", "phone": "Pixel 9", "key": "0|com.whatsapp|1|a|10", "app": "WhatsApp", "title": "Ada", "body": "geliyor musun?", "reply": true, "actions": ["Okundu"], "kind": "chat", "at": 30 },
            { "app": "Gmail", "title": "Fatura", "body": "", "at": 20 },
            { "app": "SMS", "title": "Kod", "body": "1234", "at": 10 },
        ] });
        let got = news(&f, 10);
        assert_eq!(got.iter().map(|(m, _)| (m.app.as_str(), m.from.as_str(), m.phone.as_deref(), m.time)).collect::<Vec<_>>(), [("Gmail", "Fatura", Some("Pixel"), 20), ("WhatsApp", "Ada", Some("Pixel 9"), 30)]);
        let (m, way) = &got[1];
        assert_eq!((m.reply, m.buttons.as_slice(), m.icon.as_deref()), (true, &["Okundu".to_string()][..], Some("phone:com.whatsapp")));
        assert_eq!(*way, Way::Phone { peer: "p1".into(), key: "0|com.whatsapp|1|a|10".into() });
        // from an older app: read only
        assert_eq!((got[0].0.reply, &got[0].1), (false, &Way::None));
        assert!(news(&f, 30).is_empty());
        assert!(news(&json!({}), 0).is_empty());
        assert_eq!(there(&f).len(), 1);
    }

    #[test]
    fn my_phone_is_the_one_that_is_here() {
        let d = |id: &str, os: &str, here: bool| json!({ "id": id, "name": id, "os": os, "here": here });
        let st = json!({ "devices": [d("old", "android", false), d("new", "android", true), d("lap", "windows", false)] });
        assert_eq!(meant(&st, false).unwrap().0, "new");
        // one that is away is still the one that is meant: the answer says it is not here
        assert_eq!(meant(&st, true).unwrap().0, "lap");
        assert_eq!(meant(&json!({ "devices": [d("old", "android", false)] }), true), None);
        assert_eq!(meant(&json!({}), false), None);
        let st = json!({ "devices": [{ "id": "a", "name": "Pixel", "battery": { "percent": 41, "charging": true } }, { "id": "b", "name": "Eski" }] });
        assert!(to_device("battery", "a", "Pixel", &st).unwrap().contains("41"));
        assert!(to_device("battery", "b", "Eski", &st).is_err());
    }

    #[test]
    fn a_key_names_its_app_and_nothing_else() {
        assert_eq!(package("0|com.whatsapp|1|null|10001"), Some("com.whatsapp"));
        assert_eq!(package("0|../x|1"), None);
        assert_eq!(package("x"), None);
    }

    #[test]
    fn a_device_is_here_only_while_the_bridge_runs() {
        let mut f = json!({ "ferry": { "on": true, "pid": std::process::id(), "link": "foolmoon://pair?a=1", "remote": true }, "batteries": { "p1": { "percent": 41, "charging": false } },
            "devices": [{ "id": "p1", "name": "Pixel", "os": "android", "here": true }], "nearby": [] });
        let st = state_of(&f, true);
        assert_eq!((&st["on"], &st["devices"][0]["here"], &st["devices"][0]["battery"]["percent"]), (&json!(true), &json!(true), &json!(41)));
        // another program has the number now, or nobody has
        assert!(!ferry_runs(&f));
        f["ferry"]["pid"] = json!(u32::MAX - 5);
        assert!(!ferry_runs(&f));
        let st = state_of(&f, false);
        assert_eq!((&st["on"], &st["devices"][0]["here"], &st["link"]), (&json!(false), &json!(false), &Value::Null));
    }
}

//! Moon from another room, over Ay Köprüsü (phone.rs).
//!
//! What goes to the phone: the song this PC plays (its buttons there are media keys here), a laptop's
//! battery, and, while nobody is at the PC, a timer that rang, a download that came, a friend's
//! MoonCall message, a call that was missed, a task MoonAgent finished and what it asks leave for.
//! What comes from it: a sentence for MoonAgent, and the answer to such a question. The bridge takes
//! those two only while the phone may steer this PC (Settings ▸ Devices), as its touchpad.

use crate::away::Kind;
use crate::Lock;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// Nobody touched the PC for this long: the phone is told too.
const AWAY_MS: u64 = 60_000;
/// A sentence older than this is not done any more.
const FRESH_MS: u64 = 60_000;

/// The paired phones that are here now, and when each last told of its battery.
static PHONES: Mutex<Vec<(String, u64)>> = Mutex::new(Vec::new());
/// The song and the battery as the phones were last told.
static SONG: Mutex<Value> = Mutex::new(Value::Null);
static POWER: Mutex<Option<(u8, bool)>> = Mutex::new(None);
/// The phone and its sentence that MoonAgent works on.
static ASKED: Mutex<Option<(String, String)>> = Mutex::new(None);
/// The questions the phones were shown: their keys there and the notch's own.
static ASKS: Mutex<Vec<(String, Value)>> = Mutex::new(Vec::new());
/// When the last sentence was said.
static SAID: AtomicU64 = AtomicU64::new(0);

fn any() -> bool {
    !PHONES.guard().is_empty()
}

fn away() -> bool {
    crate::away::idle_ms() >= AWAY_MS
}

fn say(tr: &str, en: &str) -> String {
    if crate::tools::tr() { tr.into() } else { en.into() }
}

/// At most `max` bytes of it, whole characters: the bridge refuses longer words. Pure.
fn cut(s: &str, max: usize) -> String {
    let s = s.trim();
    if s.len() <= max {
        return s.to_string();
    }
    let mut end = max - '…'.len_utf8();
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", s[..end].trim_end())
}

/// To one phone, or to all of them (`peer` empty).
fn tell(peer: &str, key: &str, kind: &str, title: &str, body: &str) {
    crate::phone::tell(peer, json!({ "msg": { "type": "tell", "key": key, "kind": kind, "title": cut(title, 400), "body": cut(body, 4000) } }));
}

/// The phones in the bridge's state. Pure.
fn here(state: &Value) -> Vec<(String, u64)> {
    let phone = |d: &&Value| d["here"] == true && matches!(d["os"].as_str(), Some("android" | "ios"));
    state["devices"].as_array().map(|l| l.iter().filter(phone).filter_map(|d| Some((d["id"].as_str()?.to_string(), d["battery"]["at"].as_u64().unwrap_or(0)))).collect()).unwrap_or_default()
}

/// One that has just come learns what plays and how full the battery is; and one whose app tells of its battery, for that is the
/// first thing it says after it started again.
pub fn phones(state: &Value) {
    let here = here(state);
    let new = {
        let mut p = PHONES.guard();
        let new = here.iter().any(|h| !p.contains(h));
        *p = here;
        new
    };
    if new {
        *SONG.guard() = Value::Null;
        *POWER.guard() = None;
        song();
        battery();
    }
}

/// What the notch keeps for the user's return is worth a word on the phone, except a message of an app the phone has itself. Pure.
fn news_of(kind: Kind, who: &str, app: &str, text: &str, tr: bool) -> Option<(&'static str, String, String)> {
    let s = |t: &str, e: &str| if tr { t.to_string() } else { e.to_string() };
    Some(match kind {
        Kind::Call => ("call", s(&format!("Cevapsız arama: {who}"), &format!("Missed call: {who}")), app.into()),
        Kind::Message if app == "MoonCall" => ("call", who.into(), text.into()),
        Kind::Timer if text == "alarm" => ("timer", s("Alarm çaldı", "The alarm rang"), who.into()),
        Kind::Timer if text == "wait" => ("timer", who.into(), s("Bunu bekliyordun", "You were waiting for it")),
        Kind::Timer => ("timer", s("Süre doldu", "Time is up"), who.into()),
        Kind::Download => ("download", s("İndirme bitti", "Download finished"), who.into()),
        Kind::Message | Kind::Agent => return None,
    })
}

pub fn news(kind: Kind, who: &str, app: &str, text: &str) {
    if !any() || !away() {
        return;
    }
    if let Some((k, title, body)) = news_of(kind, who, app, text, crate::tools::tr()) {
        tell("", "", k, &title, &body);
    }
}

/// The song as the phone shows it: its cover small enough for the bridge. Pure but for the picture's work.
fn song_word(t: Option<&crate::media::Track>, cover: Option<&str>) -> Value {
    let Some(t) = t.filter(|t| !t.title.trim().is_empty()) else { return json!({ "type": "media", "title": "", "artist": "", "playing": false }) };
    let bytes = cover.and_then(|c| c.split_once(";base64,")).and_then(|(_, b)| crate::packs::b64_decode(b));
    let small = bytes.and_then(|b| [320, 200, 120].iter().find_map(|px| {
        let j = crate::cards::shrink(&b, *px).ok()?;
        let j = crate::icons::data_url_as("", &j).split_off("data:;base64,".len());
        (j.len() <= 48 << 10).then_some(j)
    }));
    json!({ "type": "media", "title": cut(&t.title, 400), "artist": cut(&t.artist, 400), "playing": t.playing, "cover": small.unwrap_or_default() })
}

/// Something else plays, or it stopped. The cover comes a moment after the song: both go in one word.
pub fn song() {
    static TURN: AtomicU64 = AtomicU64::new(0);
    let turn = TURN.fetch_add(1, Ordering::Relaxed) + 1;
    if !any() {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(600));
        if TURN.load(Ordering::Relaxed) != turn {
            return;
        }
        let w = song_word(crate::media::now().as_ref(), crate::media::cover_now().as_deref());
        let mut last = SONG.guard();
        if *last != w {
            *last = w.clone();
            crate::phone::tell("", json!({ "msg": w }));
        }
    });
}

/// Whether the phone should hear of the battery again: plugged in or out, or five percent on. Pure.
fn worth(last: Option<(u8, bool)>, now: (u8, bool)) -> bool {
    last.is_none_or(|l| l.1 != now.1 || l.0 / 5 != now.0 / 5)
}

fn battery() {
    let Some((pct, plugged, _)) = crate::procs::power() else { return };
    let mut last = POWER.guard();
    if worth(*last, (pct, plugged)) {
        *last = Some((pct, plugged));
        crate::phone::tell("", json!({ "msg": { "type": "battery", "percent": pct, "charging": plugged } }));
    }
}

/// Now and then, from the notch's own thread.
pub fn tick(now: u64) {
    static LAST: AtomicU64 = AtomicU64::new(0);
    if now.saturating_sub(LAST.load(Ordering::Relaxed)) > 60_000 {
        LAST.store(now, Ordering::Relaxed);
        if any() {
            battery();
        }
    }
}

/// What the phones said that is newer than `since` and still fresh, oldest first. Pure.
fn said_since(file: &Value, since: u64, now: u64) -> Vec<Value> {
    let mut l: Vec<Value> = file["said"].as_array().map(|a| a.iter().filter(|s| s["at"].as_u64().is_some_and(|at| at > since && at + FRESH_MS > now)).cloned().collect()).unwrap_or_default();
    l.sort_by_key(|s| s["at"].as_u64());
    l
}

/// What was said before FoolMoon started is not done.
pub fn start(file: &Value) {
    SAID.store(file["said"].as_array().and_then(|a| a.iter().filter_map(|s| s["at"].as_u64()).max()).unwrap_or(0), Ordering::Relaxed);
}

/// A job that needs its own sentence is not done on a tap from a phone.
fn allow_remote_yes(id: &Value, yes: bool) -> bool {
    !yes || crate::phrase::get(id).is_none()
}

/// The phones' sentences and answers in `phone.json`, each done once.
/// `may_steer`: MoonFiles runs and steering from the phone is on; without it they are passed over.
pub fn said(app: &AppHandle, file: &Value, may_steer: bool) {
    let fresh = said_since(file, SAID.load(Ordering::Relaxed), crate::notes::now());
    for s in fresh {
        SAID.fetch_max(s["at"].as_u64().unwrap_or(0), Ordering::Relaxed);
        if !may_steer {
            continue;
        }
        let peer = s["peer"].as_str().unwrap_or_default().to_string();
        if let Some(text) = s["text"].as_str().map(str::trim).filter(|t| !t.is_empty()) {
            *ASKED.guard() = Some((peer, text.to_string()));
            let _ = app.emit("agent-ask", json!({ "agent": crate::live::agent(), "text": text, "afar": true }));
        } else if let Some(key) = s["key"].as_str() {
            let id = ASKS.guard().iter().find(|(k, _)| k == key).map(|(_, id)| id.clone());
            if let Some(id) = id {
                let yes = s["yes"] == true;
                if !allow_remote_yes(&id, yes) {
                    tell(&peer, "", "agent", &say("Bunu bilgisayardan onayla", "Allow this one at the PC"), &say("Geri alınamayan işler telefondan onaylanmaz.", "What cannot be undone is not allowed from a phone."));
                    continue;
                }
                let _ = app.emit("afar-allow", json!({ "id": id, "yes": yes }));
            }
        }
    }
}

/// MoonAgent is done with what it was asked: the phone that asked hears the answer; the others hear of it when nobody is at the PC.
pub fn answered(text: &str, answer: &str, failed: bool) {
    let from = {
        let mut a = ASKED.guard();
        if a.as_ref().is_some_and(|(_, t)| t == text) { a.take().map(|(p, _)| p) } else { None }
    };
    let title = if failed { say("Olmadı", "It did not work") } else { say("Moon bitirdi", "Moon is done") };
    match from {
        Some(peer) => tell(&peer, "", "answer", if failed { &title } else { text }, if answer.trim().is_empty() { &title } else { answer }),
        None if any() && away() => tell("", "", "agent", &title, &format!("{}\n{}", cut(text, 200), answer)),
        None => {}
    }
}

/// MoonAgent asks for leave in the notch: with the phone in hand instead, it can be answered there. `wait`: something only somebody at
/// the PC can do, so the phone is only told.
#[tauri::command]
pub fn afar_ask(id: Value, title: String, detail: Option<String>, wait: bool) {
    let theirs = ASKED.guard().is_some();
    if !any() || !(theirs || away()) {
        return;
    }
    let detail = detail.unwrap_or_default();
    if wait {
        return tell("", "", "agent", &say("Moon sizi bekliyor", "Moon is waiting for you"), &title);
    }
    static N: AtomicU64 = AtomicU64::new(0);
    // (a key of this run: an old question on a phone must never answer a new one)
    let key = format!("ask-{}-{}", crate::notes::now(), N.fetch_add(1, Ordering::Relaxed));
    let mut l = ASKS.guard();
    l.push((key.clone(), id));
    let over = l.len().saturating_sub(20);
    l.drain(..over);
    drop(l);
    tell("", &key, "ask", if title.trim().is_empty() { "MoonAgent" } else { &title }, &detail);
}

/// Answered, here or there, or not wanted any more: the phone's question goes.
#[tauri::command]
pub fn afar_over(id: Value) {
    let gone: Vec<String> = {
        let mut l = ASKS.guard();
        let g = l.iter().filter(|(_, i)| *i == id).map(|(k, _)| k.clone()).collect();
        l.retain(|(_, i)| *i != id);
        g
    };
    for key in gone {
        crate::phone::tell("", json!({ "msg": { "type": "gone", "key": key } }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_cut_at_a_whole_character() {
        assert_eq!(cut("  kısa ", 400), "kısa");
        let c = cut(&"ş".repeat(300), 400);
        assert!(c.len() <= 400 && c.ends_with("ş…"));
    }

    #[test]
    fn the_phone_hears_of_what_it_does_not_know_itself() {
        assert_eq!(news_of(Kind::Timer, "çay", "", "", true).unwrap(), ("timer", "Süre doldu".to_string(), "çay".to_string()));
        assert_eq!(news_of(Kind::Message, "Ada", "MoonCall", "geldin mi?", true).unwrap().1, "Ada");
        assert_eq!(news_of(Kind::Timer, "Blender kapandı", "", "wait", true).unwrap().1, "Blender kapandı");
        // the phone has WhatsApp itself
        assert!(news_of(Kind::Message, "Ada", "WhatsApp", "geldin mi?", true).is_none());
        assert!(news_of(Kind::Agent, "x", "MoonAgent", "", false).is_none());
    }

    #[test]
    fn what_was_said_is_done_once_and_only_while_it_is_fresh() {
        let f = json!({ "said": [{ "at": 100_300, "text": "b" }, { "at": 100_200, "text": "a" }, { "at": 20_000, "text": "old" }] });
        let l = said_since(&f, 0, 100_400);
        assert_eq!(l.iter().map(|s| s["text"].as_str().unwrap()).collect::<Vec<_>>(), ["a", "b"]);
        assert!(said_since(&f, 100_300, 100_400).is_empty());
        assert!(said_since(&json!({}), 0, 1).is_empty());
    }

    #[test]
    fn a_song_goes_with_a_small_cover() {
        let t = crate::media::Track { title: "Şarkı".into(), artist: "Biri".into(), playing: true, ..Default::default() };
        let mut png = std::io::Cursor::new(vec![]);
        image::RgbImage::from_fn(640, 640, |x, y| image::Rgb([(x * y) as u8, (x ^ y) as u8, y as u8])).write_to(&mut png, image::ImageFormat::Png).unwrap();
        let w = song_word(Some(&t), Some(&crate::icons::data_url_as("image/png", png.get_ref())));
        let c = w["cover"].as_str().unwrap();
        assert!(c.starts_with("/9j/") && c.len() <= 48 << 10, "{}", c.len());
        assert_eq!(song_word(None, None)["title"], "");
        assert_eq!(song_word(Some(&t), None)["cover"], "");
    }

    #[test]
    fn a_phone_is_new_when_it_comes_and_when_its_app_starts_again() {
        let st = |at: u64, there: bool| json!({ "devices": [{ "id": "p", "os": "android", "here": there, "battery": { "at": at } }, { "id": "pc", "os": "windows", "here": true }] });
        assert_eq!(here(&st(5, true)), [("p".to_string(), 5)]);
        assert_ne!(here(&st(6, true)), here(&st(5, true)));
        assert!(here(&st(5, false)).is_empty() && here(&json!({})).is_empty());
    }

    #[test]
    fn the_battery_is_told_every_five_percent_and_when_it_is_plugged_in() {
        assert!(worth(None, (80, false)) && worth(Some((80, false)), (79, false)) && worth(Some((80, false)), (80, true)));
        assert!(!worth(Some((84, false)), (81, false)));
    }

    #[test]
    fn dangerous_cards_cannot_be_auto_approved_remotely() {
        let id = json!("afar-test-danger-card");
        assert!(allow_remote_yes(&id, true));
        assert!(allow_remote_yes(&id, false));
        let p = crate::phrase::of("close_app", &json!({"name": "Discord"})).unwrap();
        crate::phrase::put("afar-test-danger-card", p);
        assert!(!allow_remote_yes(&id, true), "dangerous jobs must not auto-approve via remote boolean yes");
        assert!(allow_remote_yes(&id, false), "remote deny remains allowed");
        crate::phrase::over("afar-test-danger-card");
    }
}

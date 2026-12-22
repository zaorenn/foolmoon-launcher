//! Ay Köprüsü in the notch: the notifications of the paired phone (MoonFiles' Ferry keeps the newest in the shared `phone.json`)
//! come to the notch as messages do, and wait like them while a focus session runs. Only those newer than the last one shown;
//! nothing on the first look (what came before FoolMoon started is not news).

use crate::messages::Message;
use serde_json::Value;
use std::sync::atomic::{AtomicU64, Ordering};
use tauri::{AppHandle, Emitter};

/// The notifications newer than `since`, oldest first, as the notch's messages. Pure.
pub fn news(file: &Value, since: u64) -> Vec<Message> {
    let phone = file.get("name").and_then(Value::as_str).unwrap_or("Telefon");
    let mut out: Vec<Message> = file
        .get("notes")
        .and_then(Value::as_array)
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .filter_map(|n| {
            let at = n.get("at")?.as_u64()?;
            (at > since).then(|| Message {
                // (apart from the ids the PC's own notifications get)
                id: (1 << 62) | at,
                app: format!("{} · {phone}", n.get("app").and_then(Value::as_str).unwrap_or_default()),
                from: n.get("title").and_then(Value::as_str).unwrap_or_default().to_string(),
                text: n.get("body").and_then(Value::as_str).unwrap_or_default().to_string(),
                time: at,
                conv: None,
            })
        })
        .collect();
    out.sort_by_key(|m| m.time);
    out
}

static SEEN: AtomicU64 = AtomicU64::new(0);

fn read() -> Option<Value> {
    foolmoon_core::shared::read(&foolmoon_core::shared::path("phone.json"))
}

/// Follows the file for as long as FoolMoon runs.
pub fn watch(app: AppHandle) {
    let newest = |v: &Value| v.get("notes").and_then(Value::as_array).and_then(|a| a.iter().filter_map(|n| n.get("at")?.as_u64()).max()).unwrap_or(0);
    SEEN.store(read().as_ref().map(newest).unwrap_or(0), Ordering::Relaxed);
    match foolmoon_core::shared::watch(&["phone.json"], move |_| {
        let Some(v) = read() else { return };
        let since = SEEN.load(Ordering::Relaxed);
        let list = news(&v, since);
        if let Some(last) = list.last() {
            SEEN.store(last.time, Ordering::Relaxed);
        }
        for m in list {
            let _ = app.emit("message", m);
        }
    }) {
        Ok(w) => std::mem::forget(w),
        Err(e) => crate::logs::write("foolmoon", &format!("the phone's notifications are not followed: {e}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_the_new_notifications_come_oldest_first_with_the_phones_name() {
        let f = json!({ "name": "Pixel", "notes": [
            { "app": "WhatsApp", "title": "Ada", "body": "geliyor musun?", "at": 30 },
            { "app": "Gmail", "title": "Fatura", "body": "", "at": 20 },
            { "app": "SMS", "title": "Kod", "body": "1234", "at": 10 },
        ] });
        let got = news(&f, 10);
        assert_eq!(got.iter().map(|m| (m.app.as_str(), m.from.as_str(), m.time)).collect::<Vec<_>>(), [("Gmail · Pixel", "Fatura", 20), ("WhatsApp · Pixel", "Ada", 30)]);
        assert!(news(&f, 30).is_empty());
        assert!(news(&json!({}), 0).is_empty());
    }
}

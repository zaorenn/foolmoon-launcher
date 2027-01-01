//! The notch's notifications: the newest of this PC, of the paired phone and of MoonCall in one list,
//! and what can be done with each of them there: answered, its buttons pressed, opened, put away.
//!
//! A phone's are answered on the phone (MoonFiles' Ferry takes the words there, encrypted), a PC app's
//! through the app itself (toast.rs). One that offers neither cannot be answered here, only opened: nothing
//! is ever typed into another app for it. In memory only, the newest sixty, gone when FoolMoon closes.

use crate::messages::Message;
use crate::text::Fold;
use crate::Lock;
use std::collections::VecDeque;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};

/// How a notification is answered.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum Way {
    #[default]
    None,
    /// A MoonCall conversation.
    Call(String),
    /// On the phone `peer`, where it is called `key`.
    Phone { peer: String, key: String },
    /// A question of the bridge's own (a pairing, files offered), by its key: its two buttons say no and yes.
    Ask(String),
    /// One of our own apps, by its id: a click opens it.
    Family(String),
    /// A file given away and changed since (sent.rs).
    Sent,
    /// A day something is due on, read in a paper that was downloaded (dues.rs).
    Due,
    /// What an error window means (errors.rs).
    Error,
    /// Through the app that sent it.
    App(crate::toast::Way, crate::toast::Toast),
}

#[derive(Clone, Debug)]
struct Kept {
    m: Message,
    way: Way,
}

const KEEP: usize = 60;
/// The same words from the same chat within this time, on the phone and on the PC, are one message.
const TWIN: u64 = 90_000;

static LIST: Mutex<VecDeque<Kept>> = Mutex::new(VecDeque::new());

/// What adding a notification came to.
#[derive(Debug, PartialEq)]
enum Added {
    New,
    /// The same chat went on: its earlier words left the list.
    Instead(u64),
    /// It is there already, from the PC or from the phone.
    Twin,
}

/// Files `k`, newest first. Pure but for the list given.
fn put(list: &mut VecDeque<Kept>, k: Kept) -> Added {
    // the phone's and the PC's copy of one message: the one that can be answered more directly stays
    let chat = |m: &Message| crate::messages::chat_app(&m.app).map(str::to_string).unwrap_or_else(|| m.app.fold());
    if let Some(old) = list.iter_mut().find(|o| o.m.phone.is_some() != k.m.phone.is_some() && o.m.time.abs_diff(k.m.time) < TWIN && !k.m.text.is_empty() && o.m.text.trim() == k.m.text.trim() && o.m.from.fold() == k.m.from.fold() && chat(&o.m) == chat(&k.m)) {
        if rank(&k.way) > rank(&old.way) {
            old.way = k.way;
            (old.m.reply, old.m.buttons, old.m.open) = (k.m.reply, k.m.buttons, k.m.open);
        }
        return Added::Twin;
    }
    let same = match &k.way {
        Way::Phone { peer, key } if !key.is_empty() => list.iter().position(|o| matches!(&o.way, Way::Phone { peer: p, key: q } if p == peer && q == key)),
        _ => None,
    };
    let was = same.and_then(|i| list.remove(i)).map(|o| o.m.id);
    list.push_front(k);
    list.truncate(KEEP);
    was.map_or(Added::New, Added::Instead)
}

fn rank(w: &Way) -> u8 {
    match w {
        Way::None => 0,
        Way::Phone { .. } | Way::Ask(_) | Way::Sent | Way::Due | Way::Error | Way::Family(_) => 2,
        Way::App(..) => 3,
        Way::Call(_) => 4,
    }
}

/// A notification came. `show`: the notch shows it as a card too, unless the same words came a moment ago from the other device or
/// its sender is silenced.
pub fn add(app: &AppHandle, m: Message, way: Way, show: bool) {
    let added = put(&mut LIST.guard(), Kept { m: m.clone(), way });
    if show && added != Added::Twin {
        if let Added::Instead(old) = added {
            let _ = app.emit("message-gone", old);
        }
        if !m.quiet {
            let _ = app.emit("message", &m);
        }
    }
    changed(app);
}

/// The phone says it is gone: read there, or taken back.
pub fn gone(app: &AppHandle, peer: &str, key: &str) {
    let ids: Vec<u64> = {
        let mut l = LIST.guard();
        let ids = l.iter().filter(|k| matches!(&k.way, Way::Phone { peer: p, key: q } if p == peer && q == key)).map(|k| k.m.id).collect();
        l.retain(|k| !matches!(&k.way, Way::Phone { peer: p, key: q } if p == peer && q == key));
        ids
    };
    for id in &ids {
        let _ = app.emit("message-gone", id);
    }
    if !ids.is_empty() {
        changed(app);
    }
}

/// Reading Windows' notifications was turned off (or starts anew): the PC's own leave the list.
pub fn forget_pc() {
    LIST.guard().retain(|k| matches!(k.way, Way::Phone { .. } | Way::Call(_) | Way::Sent | Way::Due | Way::Error | Way::Family(_)));
    if let Some(app) = crate::moon::app() {
        changed(app);
    }
}

fn changed(app: &AppHandle) {
    let _ = app.emit("inbox", LIST.guard().len());
}

fn find(id: u64) -> Result<Kept, String> {
    LIST.guard().iter().find(|k| k.m.id == id).cloned().ok_or_else(|| said("Bu bildirim artık yok.", "This notification is gone."))
}

fn said(tr: &str, en: &str) -> String {
    if crate::tools::tr() { tr.into() } else { en.into() }
}

#[tauri::command]
pub fn inbox_list() -> Vec<Message> {
    LIST.guard().iter().map(|k| k.m.clone()).collect()
}

/// Who a name said aloud is, among those who wrote lately: an app, or somebody in it by the whole name or the first.
pub fn named(name: &str) -> Option<(String, String)> {
    let n = name.trim().fold();
    let l = LIST.guard();
    let app = l.iter().find(|k| k.m.app.fold() == n).map(|k| (k.m.app.clone(), String::new()));
    app.or_else(|| l.iter().find(|k| { let f = k.m.from.fold(); f == n || f.split_whitespace().next() == Some(n.as_str()) }).map(|k| (k.m.app.clone(), k.m.from.clone())))
}

/// The newest message somebody wrote since `after` (Unix ms) that can be answered from here.
pub fn newest(after: u64) -> Option<Message> {
    LIST.guard().iter().map(|k| &k.m).find(|m| m.time > after && m.reply && !m.from.is_empty()).cloned()
}

/// Sends the answer the user wrote in the notch.
#[tauri::command]
pub async fn inbox_reply(app: AppHandle, id: u64, text: String) -> Result<(), String> {
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err(said("Mesaj boş.", "The message is empty."));
    }
    let k = find(id)?;
    let words = text.clone();
    tauri::async_runtime::spawn_blocking(move || match &k.way {
        Way::Call(conv) => crate::call::reply(conv, &words).map(|_| ()),
        Way::Phone { peer, key } => crate::phone::ask(peer, serde_json::json!({ "msg": { "type": "reply", "key": key, "text": words } })),
        Way::App(way, t) => {
            let b = way.reply(t).ok_or_else(|| said("Bu bildirim cevap almıyor.", "This notification takes no answer."))?;
            let field = t.input.as_ref().map(|(i, _)| (i.as_str(), words.as_str()));
            crate::toast::press(way, &b.how, &b.args, field).map_err(|e| said(&format!("Uygulama cevabı almadı ({e})."), &format!("The app did not take the answer ({e}).")))
        }
        Way::None | Way::Ask(_) | Way::Sent | Way::Due | Way::Error | Way::Family(_) => Err(said("Bu bildirim cevap almıyor.", "This notification takes no answer.")),
    })
    .await
    .map_err(|e| e.to_string())??;
    if let Some(k) = LIST.guard().iter_mut().find(|k| k.m.id == id) {
        k.m.answered = Some(text);
    }
    changed(&app);
    Ok(())
}

/// Presses the notification's button number `index`, as listed in its `buttons`.
#[tauri::command]
pub async fn inbox_press(app: AppHandle, id: u64, index: usize) -> Result<(), String> {
    let (k, a) = (find(id)?, app.clone());
    tauri::async_runtime::spawn_blocking(move || match &k.way {
        Way::Due => crate::dues::press(&a, id, index),
        Way::Error => crate::errors::press(&a, id),
        Way::Phone { peer, key } => crate::phone::ask(peer, serde_json::json!({ "msg": { "type": "act", "key": key, "index": index } })),
        Way::Ask(key) => crate::phone::ask("", serde_json::json!({ "do": format!("{}:{key}", if index == 1 { "yes" } else { "no" }) })),
        Way::Sent => crate::sent::press(id, index),
        Way::App(way, t) => {
            let b = way.buttons(t).get(index).copied().cloned().ok_or("no such button")?;
            crate::toast::press(way, &b.how, &b.args, None)
        }
        _ => Err("no such button".into()),
    })
    .await
    .map_err(|e| e.to_string())??;
    drop_one(&app, id);
    Ok(())
}

/// What a click on it does: the app opens where the notification points.
#[tauri::command]
pub async fn inbox_open(app: AppHandle, id: u64) -> Result<(), String> {
    let k = find(id)?;
    let name = k.m.app.clone();
    tauri::async_runtime::spawn_blocking(move || match &k.way {
        Way::App(way, t) if way.opens(t) => crate::toast::press(way, &t.how, &t.launch, None),
        Way::Family(id) => crate::family::open(id),
        _ => crate::procs::focus(&name, crate::tools::tr()).map(|_| ()).or_else(|_| crate::tools::open_app_named(&name).map(|_| ())),
    })
    .await
    .map_err(|e| e.to_string())??;
    drop_one(&app, id);
    Ok(())
}

/// Puts one away; a phone's goes on the phone too.
#[tauri::command]
pub fn inbox_dismiss(app: AppHandle, id: u64) {
    if let Ok(Kept { way: Way::Phone { peer, key }, .. }) = find(id) {
        crate::phone::tell(&peer, serde_json::json!({ "msg": { "type": "dismiss", "key": key } }));
    }
    drop_one(&app, id);
}

/// Puts one off: it goes from the list and comes back at `at` (Unix ms), as a card.
#[tauri::command]
pub fn inbox_later(app: AppHandle, id: u64, at: u64) -> Result<(), String> {
    let k = find(id)?;
    crate::notices::put_off(&app, k.m, k.way, at);
    drop_one(&app, id);
    Ok(())
}

/// Empties the list. The phone keeps its own.
#[tauri::command]
pub fn inbox_clear(app: AppHandle) {
    LIST.guard().clear();
    changed(&app);
}

/// A question that is no longer asked: its card goes from the screen too.
pub fn over(app: &AppHandle, id: u64) {
    let _ = app.emit("message-gone", id);
    drop_one(app, id);
}

fn drop_one(app: &AppHandle, id: u64) {
    LIST.guard().retain(|k| k.m.id != id);
    changed(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(id: u64, app: &str, from: &str, text: &str, time: u64, phone: bool) -> Message {
        Message { id, app: app.into(), from: from.into(), text: text.into(), time, phone: phone.then(|| "Pixel".into()), reply: phone, ..Default::default() }
    }
    fn on_phone(key: &str) -> Way {
        Way::Phone { peer: "p".into(), key: key.into() }
    }

    #[test]
    fn a_message_on_the_phone_and_on_the_pc_is_one() {
        let mut l = VecDeque::new();
        assert_eq!(put(&mut l, Kept { m: m(1, "WhatsApp", "Ada", "geliyor musun?", 1_000, false), way: Way::None }), Added::New);
        assert_eq!(put(&mut l, Kept { m: m(2, "WhatsApp", "ada", "geliyor musun? ", 9_000, true), way: on_phone("k") }), Added::Twin);
        assert_eq!(l.len(), 1);
        // it can be answered on the phone now
        assert_eq!((l[0].m.id, l[0].m.reply, &l[0].way), (1, true, &on_phone("k")));
        // the same words much later, or from somebody else, are news
        assert_eq!(put(&mut l, Kept { m: m(3, "WhatsApp", "Ada", "geliyor musun?", 200_000, false), way: Way::None }), Added::New);
        assert_eq!(put(&mut l, Kept { m: m(4, "WhatsApp", "Can", "geliyor musun?", 200_000, true), way: on_phone("c") }), Added::New);
    }

    #[test]
    fn a_chat_that_goes_on_takes_its_own_place_and_the_oldest_leave() {
        let mut l = VecDeque::new();
        put(&mut l, Kept { m: m(1, "Signal", "Ada", "bir", 1, true), way: on_phone("k") });
        put(&mut l, Kept { m: m(2, "Signal", "Can", "x", 2, true), way: on_phone("z") });
        assert_eq!(put(&mut l, Kept { m: m(3, "Signal", "Ada", "iki", 3, true), way: on_phone("k") }), Added::Instead(1));
        assert_eq!(l.iter().map(|k| k.m.id).collect::<Vec<_>>(), [3, 2]);
        for n in 10..(10 + KEEP as u64 + 5) {
            put(&mut l, Kept { m: m(n, "Mail", "", &format!("{n}"), n * 1_000_000, false), way: Way::None });
        }
        assert_eq!((l.len(), l[0].m.id), (KEEP, 14 + KEEP as u64));
    }
}

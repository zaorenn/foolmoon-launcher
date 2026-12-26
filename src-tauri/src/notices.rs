//! Who may interrupt, who may not, and what is put off till later: the rules for the notch's notifications (inbox.rs).
//!
//! Quiet: an app's or one person's notifications wait in the list, without a card. Close: a person whose words come through a
//! focus session too. Later: a notification that goes from the list and comes back at its time, also after FoolMoon was closed.
//! All of it is kept on this PC only, sealed like the clipboard's history, and what is written there is only what the user chose.

use crate::inbox::Way;
use crate::messages::Message;
use crate::text::Fold;
use crate::Lock;
use serde::{Deserialize, Serialize};
use std::sync::{Condvar, Mutex};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// An app, or one person in it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Rule {
    pub app: String,
    /// Empty: everything from the app.
    pub from: String,
    /// Until then (Unix ms); 0 until it is taken back.
    pub until: u64,
}

/// What waits for its time.
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Later {
    pub at: u64,
    pub m: Message,
    /// Where it can still be answered after a restart: the phone and what the notification is called there.
    peer: String,
    key: String,
    #[serde(skip)]
    way: Way,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Rules {
    pub quiet: Vec<Rule>,
    pub close: Vec<Rule>,
    pub later: Vec<Later>,
}

const MOST: usize = 200;
const SOONEST: u64 = 30_000;
const LATEST: u64 = 31 * 86_400_000;

static RULES: Mutex<Option<Rules>> = Mutex::new(None);
static CHANGED: Condvar = Condvar::new();

fn file() -> std::path::PathBuf {
    crate::store::dir().join("notices.json")
}

/// A chat app has one name, whatever Windows or the phone calls it.
fn same_app(a: &str, b: &str) -> bool {
    match (crate::messages::chat_app(a), crate::messages::chat_app(b)) {
        (Some(x), Some(y)) => x == y,
        (None, None) => a.trim().fold() == b.trim().fold(),
        _ => false,
    }
}

impl Rule {
    fn names(&self, app: &str, from: &str) -> bool {
        same_app(&self.app, app) && self.from.trim().fold() == from.trim().fold()
    }
    fn covers(&self, m: &Message, now: u64) -> bool {
        (self.until == 0 || now < self.until) && same_app(&self.app, &m.app) && (self.from.trim().is_empty() || self.from.trim().fold() == m.from.trim().fold())
    }
}

impl Rules {
    /// Marks a notification as what the user made of its sender. One brought back by the user's own wish is not quiet.
    fn mark(&self, m: &mut Message, now: u64) {
        m.close = self.close.iter().any(|r| r.covers(m, now));
        // somebody close is heard even when the rest of the app is not; silenced by name they are not
        m.quiet = !m.later && self.quiet.iter().any(|r| r.covers(m, now) && !(m.close && r.from.trim().is_empty()));
    }
    fn set_quiet(&mut self, app: &str, from: &str, until: Option<u64>, now: u64) {
        self.quiet.retain(|r| !r.names(app, from) && (r.until == 0 || r.until > now));
        if let Some(until) = until {
            self.quiet.insert(0, Rule { app: app.trim().into(), from: from.trim().into(), until });
            self.quiet.truncate(MOST);
        }
    }
    fn set_close(&mut self, app: &str, from: &str, on: bool) {
        self.close.retain(|r| !r.names(app, from));
        if on && !from.trim().is_empty() {
            self.close.insert(0, Rule { app: app.trim().into(), from: from.trim().into(), until: 0 });
            self.close.truncate(MOST);
        }
    }
    /// Those whose time has come, taken out.
    fn due(&mut self, now: u64) -> Vec<Later> {
        let (due, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut self.later).into_iter().partition(|l| l.at <= now);
        self.later = rest;
        due
    }
}

fn read() -> Rules {
    let mut r: Rules = crate::vault::read(&file()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    for l in &mut r.later {
        // numbers start anew with every start of FoolMoon, and an app's own way in does not outlive it
        l.m.id = crate::messages::next_id();
        l.m.buttons.clear();
        l.m.reply = true;
        l.way = match &l.m.conv {
            Some(conv) => Way::Call(conv.clone()),
            None if !l.key.is_empty() => Way::Phone { peer: l.peer.clone(), key: l.key.clone() },
            None => {
                l.m.reply = false;
                Way::None
            }
        };
        if l.way == Way::None {
            crate::messages::by_keys(&mut l.m, &mut l.way);
        }
    }
    r
}

fn with<T>(f: impl FnOnce(&mut Rules) -> T) -> T {
    f(RULES.guard().get_or_insert_with(read))
}

/// Changes the rules, keeps them and says so.
fn change<T>(app: &AppHandle, f: impl FnOnce(&mut Rules) -> T) -> T {
    let (out, bytes) = with(|r| (f(r), serde_json::to_vec(r).unwrap_or_default()));
    let _ = crate::vault::write(&file(), &bytes);
    let _ = app.emit("notices", ());
    CHANGED.notify_all();
    out
}

pub fn resave() {
    let bytes = with(|r| serde_json::to_vec(r).unwrap_or_default());
    if file().exists() {
        let _ = crate::vault::write(&file(), &bytes);
    }
}

pub fn mark(m: &mut Message) {
    with(|r| r.mark(m, crate::notes::now()));
}

/// Brings back what was put off when its time comes.
pub fn start(app: AppHandle) {
    std::thread::Builder::new()
        .name("notices".into())
        .spawn(move || loop {
            let now = crate::notes::now();
            let due = with(|r| if r.later.iter().any(|l| l.at <= now) { r.due(now) } else { vec![] });
            if !due.is_empty() {
                change(&app, |_| ());
            }
            for l in due {
                back(&app, l, now);
            }
            let g = RULES.guard();
            let next = g.as_ref().and_then(|r| r.later.iter().map(|l| l.at).min());
            // nothing waits: it sleeps until something does. Else at most half a minute, since the PC may sleep meanwhile
            let _g = match next {
                None => CHANGED.wait(g).unwrap_or_else(|e| e.into_inner()),
                Some(at) => CHANGED.wait_timeout(g, Duration::from_millis(at.saturating_sub(now).clamp(50, 30_000))).unwrap_or_else(|e| e.into_inner()).0,
            };
        })
        .ok();
}

fn back(app: &AppHandle, mut l: Later, now: u64) {
    (l.m.time, l.m.later, l.m.answered) = (now, true, None);
    crate::inbox::add(app, l.m, l.way, true);
}

/// Puts a notification off till `at`.
pub fn put_off(app: &AppHandle, m: Message, way: Way, at: u64) {
    let now = crate::notes::now();
    let (peer, key) = match &way {
        Way::Phone { peer, key } => (peer.clone(), key.clone()),
        _ => Default::default(),
    };
    change(app, |r| {
        r.later.push(Later { at: at.clamp(now + SOONEST, now + LATEST), m, peer, key, way });
        r.later.sort_by_key(|l| l.at);
        r.later.truncate(MOST);
    });
}

/// Silences who was named for so many minutes (0: until taken back; a day: till midnight), or (None) takes it back. None when nobody
/// here goes by that name.
pub fn said(app: &AppHandle, names: &[String], minutes: Option<u64>, tr: bool) -> Option<String> {
    let now = crate::notes::now();
    let known = names.iter().find_map(|n| match crate::messages::chat_app(n) {
        Some(a) => Some((a.to_string(), String::new())),
        None => crate::inbox::named(n).or_else(|| with(|r| r.quiet.iter().chain(&r.close).find(|q| q.from.fold() == n.fold() || (q.from.is_empty() && q.app.fold() == n.fold())).map(|q| (q.app.clone(), q.from.clone())))),
    });
    let (a, from) = known?;
    let until = minutes.map(|m| match m {
        0 => 0,
        1440 => crate::intent::next_clock("00:00").unwrap_or(now + 86_400_000),
        m => now + m * 60_000,
    });
    change(app, |r| r.set_quiet(&a, &from, until, now));
    let who = if from.is_empty() { a } else { format!("{from} ({a})") };
    Some(match (until, tr) {
        (None, true) => format!("{who} yine duyulur."),
        (None, false) => format!("{who} is heard again."),
        (Some(0), true) => format!("{who} susturuldu. Bildirimleri listede durur; Ayarlar ▸ Bildirimler'den geri alabilirsin."),
        (Some(0), false) => format!("{who} is silenced. Its notifications wait in the list; take it back in Settings ▸ Notifications."),
        (Some(t), true) => format!("{who} susturuldu, {} saatine kadar.", crate::intent::local_text(t)),
        (Some(t), false) => format!("{who} is silenced until {}.", crate::intent::local_text(t)),
    })
}

/// Everything that was silenced, heard again.
pub fn all_heard(app: &AppHandle, tr: bool) -> String {
    let now = crate::notes::now();
    let all: Vec<(String, String)> = with(|r| r.quiet.iter().filter(|q| q.until == 0 || q.until > now).map(|q| (q.app.clone(), q.from.clone())).collect());
    if all.is_empty() {
        return if tr { "Susturulmuş bir bildirim yok." } else { "Nothing is silenced." }.into();
    }
    change(app, |r| all.iter().for_each(|(a, f)| r.set_quiet(a, f, None, now)));
    let who = all.iter().map(|(a, f)| if f.is_empty() { a.clone() } else { format!("{f} ({a})") }).collect::<Vec<_>>().join(", ");
    if tr { format!("Bildirimler yine duyulur: {who}.") } else { format!("Notifications are heard again: {who}.") }
}

#[derive(Serialize)]
pub struct Shown {
    quiet: Vec<Rule>,
    close: Vec<Rule>,
    later: Vec<Wait>,
}
#[derive(Serialize)]
struct Wait {
    at: u64,
    m: Message,
}

#[tauri::command]
pub fn notices() -> Shown {
    let now = crate::notes::now();
    with(|r| Shown {
        quiet: r.quiet.iter().filter(|q| q.until == 0 || q.until > now).cloned().collect(),
        close: r.close.clone(),
        later: r.later.iter().map(|l| Wait { at: l.at, m: l.m.clone() }).collect(),
    })
}

/// `until`: a time in Unix ms, 0 for always, nothing to be heard again.
#[tauri::command]
pub fn notices_quiet(app: AppHandle, name: String, from: String, until: Option<u64>) {
    change(&app, |r| r.set_quiet(&name, &from, until, crate::notes::now()));
}

#[tauri::command]
pub fn notices_close(app: AppHandle, name: String, from: String, on: bool) {
    change(&app, |r| r.set_close(&name, &from, on));
}

/// One that waits: brought back now, or forgotten.
#[tauri::command]
pub fn notices_later(app: AppHandle, id: u64, back_now: bool) {
    let l = change(&app, |r| r.later.iter().position(|l| l.m.id == id).map(|i| r.later.remove(i)));
    if let (Some(l), true) = (l, back_now) {
        back(&app, l, crate::notes::now());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(app: &str, from: &str) -> Message {
        Message { id: u64::MAX, app: app.into(), from: from.into(), text: "x".into(), ..Default::default() }
    }
    fn marked(r: &Rules, mut x: Message, now: u64) -> (bool, bool) {
        r.mark(&mut x, now);
        (x.quiet, x.close)
    }

    #[test]
    fn an_app_or_a_person_is_quiet_until_the_time_is_up() {
        let mut r = Rules::default();
        r.set_quiet("WhatsApp Desktop", "", Some(1_000), 0);
        r.set_quiet("Mail", "Haber", Some(0), 0);
        assert_eq!(marked(&r, m("WhatsApp", "Ada"), 999), (true, false));
        assert_eq!(marked(&r, m("WhatsApp", "Ada"), 1_000), (false, false));
        assert_eq!((marked(&r, m("Mail", "HABER"), 9_999).0, marked(&r, m("Mail", "İş"), 0).0), (true, false));
        // set again it is one rule, and what has run out leaves with it
        r.set_quiet("mail", "haber", Some(5_000), 2_000);
        assert_eq!(r.quiet, [Rule { app: "mail".into(), from: "haber".into(), until: 5_000 }]);
        r.set_quiet("Mail", "Haber", None, 2_000);
        assert!(r.quiet.is_empty());
    }

    #[test]
    fn somebody_close_is_heard_in_a_quiet_app_but_not_when_silenced_by_name() {
        let mut r = Rules::default();
        r.set_close("Telegram", "Ada", true);
        r.set_close("Telegram", "", true);
        assert_eq!(r.close.len(), 1);
        r.set_quiet("Telegram", "", Some(0), 0);
        assert_eq!(marked(&r, m("Telegram", "Ada"), 1), (false, true));
        assert_eq!(marked(&r, m("Telegram", "Can"), 1), (true, false));
        r.set_quiet("Telegram", "Ada", Some(0), 0);
        assert_eq!(marked(&r, m("Telegram", "Ada"), 1), (true, true));
        // what the user put off comes back in any case
        assert!(!marked(&r, Message { later: true, ..m("Telegram", "Can") }, 1).0);
    }

    #[test]
    fn what_is_put_off_comes_at_its_time_and_can_still_be_answered_after_a_restart() {
        let mut r = Rules::default();
        for (at, from) in [(100, "a"), (300, "c"), (200, "b")] {
            r.later.push(Later { at, m: m("WhatsApp", from), peer: "p".into(), key: "k".into(), way: Way::None });
        }
        assert_eq!(r.due(200).iter().map(|l| l.m.from.as_str()).collect::<Vec<_>>(), ["a", "b"]);
        assert_eq!(r.later.len(), 1);
        std::fs::create_dir_all(crate::store::dir()).unwrap();
        crate::vault::write(&file(), &serde_json::to_vec(&r).unwrap()).unwrap();
        let back = read();
        assert_eq!(back.later[0].way, Way::Phone { peer: "p".into(), key: "k".into() });
        assert!(back.later[0].m.reply && back.later[0].m.id != u64::MAX);
        let _ = std::fs::remove_file(file());
    }
}

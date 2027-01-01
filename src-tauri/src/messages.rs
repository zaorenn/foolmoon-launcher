//! Chat messages and notifications: notice incoming WhatsApp, Discord, Telegram… messages and
//! answer them; with the user's leave, keep every app's notifications for MoonAgent to read.
//!
//! Reading: when turned on in Settings, FoolMoon reads the notifications Windows keeps in its
//! notification centre (wpn.rs): every one, also those that came before FoolMoon started or
//! while Do Not Disturb held the popup back. Where that record cannot be read, it asks Windows'
//! notification listener, and where Windows does not hand that to a desktop app, it reads the
//! popup itself through UI Automation while it is on screen. Chat apps' messages are kept, and
//! every other app's notifications too once the user allows all of them; in memory only, the
//! newest 100, gone when FoolMoon closes or reading is turned off.
//!
//! Answering a notification never touches the keyboard: it goes through the app itself (toast.rs), the paired phone or not at all
//! (inbox.rs).
//!
//! Writing to somebody on request ("write to Ece on WhatsApp", MoonAgent only): there is no public API for sending as the user, so
//! FoolMoon does what the user would do with the keyboard: bring the app forward, open the chat with the app's own search shortcut
//! (Ctrl+F in WhatsApp, Ctrl+K in Discord), type the text and press Enter. MoonAgent always shows
//! the exact text and chat in the notch and waits for the user to allow it. If the window in front
//! changes on the way, it stops before sending anything.

use crate::text::Fold;
use crate::Lock;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_A, VK_CONTROL, VK_ESCAPE, VK_F, VK_K, VK_RETURN};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct Message {
    pub id: u64,
    pub app: String,
    pub from: String,
    pub text: String,
    /// Unix milliseconds.
    pub time: u64,
    /// The MoonCall conversation it belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conv: Option<String>,
    /// It takes a written answer from the notch.
    pub reply: bool,
    /// Its own buttons, as the app wrote them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub buttons: Vec<String>,
    /// A click on it opens the app where it points.
    pub open: bool,
    /// The phone it came from.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub phone: Option<String>,
    /// Whose icon it has: an app's id on this PC, or the phone app's package as `phone:<package>`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// "call" while the phone rings, "pair" for a device that wants to be paired, "offer" for files it offers.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub kind: String,
    /// The pairing's six digits, the same on both devices.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    /// What was answered from the notch.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answered: Option<String>,
    /// It waits in the list without a card: its app or its sender was silenced (notices.rs).
    pub quiet: bool,
    /// From somebody who may interrupt a focus session.
    pub close: bool,
    /// It was put off, and its time has come.
    pub later: bool,
}

pub fn next_id() -> u64 {
    SEQ.fetch_add(1, Ordering::Relaxed)
}

/// Chat apps whose notifications are kept: (name shown, words that identify it).
const CHAT_APPS: &[(&str, &[&str])] = &[
    ("WhatsApp", &["whatsapp"]),
    ("Discord", &["discord"]),
    ("Telegram", &["telegram"]),
    ("Signal", &["signal"]),
    ("Messenger", &["messenger"]),
    ("Instagram", &["instagram"]),
    ("Slack", &["slack"]),
    ("Teams", &["teams"]),
];

static INBOX: Mutex<VecDeque<Message>> = Mutex::new(VecDeque::new());
static SEEN: Mutex<VecDeque<(u64, Instant)>> = Mutex::new(VecDeque::new());
static ON: AtomicBool = AtomicBool::new(false);
/// Bumped on every switch on or off; a reader runs while the number is still its own, so turning
/// it off and on again quickly never leaves two reading.
static GEN: AtomicU64 = AtomicU64::new(0);
static SEQ: AtomicU64 = AtomicU64::new(1);
/// Reading from Windows' record, which has what came before FoolMoon started too.
static FROM_RECORD: AtomicBool = AtomicBool::new(false);
/// How many are kept.
const KEEP: usize = 100;

fn reading(gen: u64) -> bool {
    ON.load(Ordering::Relaxed) && GEN.load(Ordering::SeqCst) == gen
}

pub fn chat_app(name: &str) -> Option<&'static str> {
    let n = name.fold();
    CHAT_APPS.iter().find(|(_, keys)| keys.iter().any(|k| n.contains(k))).map(|(a, _)| *a)
}

fn hash(s: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// Files a message unless it was seen in the last ten minutes. Returns it when it is new.
fn file(app: &str, from: &str, text: &str) -> Option<Message> {
    file_at(app, from, text, crate::notes::now())
}

fn file_at(app: &str, from: &str, text: &str, time: u64) -> Option<Message> {
    let (from, text) = (from.trim(), text.trim());
    if text.is_empty() {
        return None;
    }
    let key = hash(&format!("{app}\u{1}{from}\u{1}{text}"));
    {
        let mut seen = SEEN.guard();
        seen.retain(|(_, t)| t.elapsed() < Duration::from_secs(600));
        if seen.iter().any(|(k, _)| *k == key) {
            return None;
        }
        seen.push_back((key, Instant::now()));
    }
    let m = Message { id: SEQ.fetch_add(1, Ordering::Relaxed), app: app.into(), from: from.into(), text: text.into(), time, ..Default::default() };
    let mut inbox = INBOX.guard();
    // in the order they arrived: what the record had from before comes in first, oldest first
    let at = inbox.iter().rposition(|x| x.time <= time).map_or(0, |i| i + 1);
    inbox.insert(at, m.clone());
    while inbox.len() > KEEP {
        inbox.pop_front();
    }
    Some(m)
}

/// Newest first; with `app`, only that app's (a chat app by any of its names, another by a part
/// of its name).
pub fn recent(app: Option<&str>) -> Vec<Message> {
    let want = app.map(|a| chat_app(a).map_or_else(|| a.trim().fold(), |c| c.fold())).filter(|w| !w.is_empty());
    INBOX.guard().iter().rev().filter(|m| want.as_ref().is_none_or(|w| m.app.fold().contains(w.as_str()))).cloned().collect()
}

/// What a notification is kept as: a chat app's message (app, chat, text), or, once the user
/// allowed all notifications, any other app's (app, title, text). None for one not kept: another
/// app's while only chat apps are read, FoolMoon's own, one without text.
fn keep(app: &str, texts: &[String], all: bool) -> Option<(String, String, String)> {
    if app.fold().contains("foolmoon") {
        return None;
    }
    if let Some(chat) = chat_app(app) {
        let mut lines = vec![chat.to_string()];
        lines.extend(texts.iter().cloned());
        return parse_toast(&lines);
    }
    if !all {
        return None;
    }
    match texts {
        [] => None,
        [only] => Some((app.to_string(), String::new(), only.clone())),
        [title, rest @ ..] => Some((app.to_string(), title.clone(), rest.join("\n"))),
    }
}

/// The one-time code a notification brings ("Doğrulama kodunuz: 482 913"), from any app: an e-mail, a browser, a text on the phone.
/// Stricter than what the notch finds in a chat, since a card comes up for it: an order's number or a discount is not one.
pub fn code_in(text: &str) -> Option<String> {
    use crate::text::loose;
    let low = loose(text);
    let has = |l: &[&str]| l.iter().any(|w| low.contains(w));
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let word = |w: &str| ["kod", "code", "passcode", "sifre", "parola", "password"].iter().any(|k| w.starts_with(k)) || matches!(w, "otp" | "pin" | "2fa");
    if !words.iter().any(|w| word(w)) || has(&["indirim", "kupon", "promo", "discount", "coupon", "voucher", "takip kod", "tracking", "posta kod", "postal code", "zip code", "hata kod", "error code", "siparis", "order", "fatura", "invoice"]) {
        return None;
    }
    if !has(&["dogrula", "onay", "giris", "guvenlik", "tek kullan", "verif", "secur", "login", "log in", "sign", "confirm", "one-time", "one time", "authent", "otp", "2fa", "passcode", "aktivasyon", "activat", "kodun", "kodu:", "your", "code:", "code is"]) {
        return None;
    }
    let c: Vec<char> = text.chars().collect();
    let digit = |i: usize| c.get(i).is_some_and(|x| x.is_ascii_digit());
    // where the words for it stand, to take the number nearest to one
    let mut at = Vec::new();
    let mut i = 0;
    while i < c.len() {
        let n = c[i..].iter().take_while(|x| x.is_alphanumeric()).count();
        if n > 0 && word(loose(&c[i..i + n].iter().collect::<String>()).as_str()) {
            at.push(i);
        }
        i += n.max(1);
    }
    let mut best: Option<(usize, String)> = None;
    let mut i = 0;
    while i < c.len() {
        let n = c[i..].iter().take_while(|x| x.is_ascii_digit()).count();
        if n == 0 {
            i += 1;
            continue;
        }
        let (from, mut to) = (i, i + n);
        // "482 913", "482-913"
        if n == 3 && matches!(c.get(to), Some(' ' | '-' | '\u{a0}')) && (1..=3).all(|k| digit(to + k)) && !digit(to + 4) {
            to += 4;
        }
        i = to;
        let code: String = c[from..to].iter().filter(|x| x.is_ascii_digit()).collect();
        let before = from.checked_sub(1).map(|b| c[b]);
        // a part of an amount, a time, a date, a telephone number or an address
        let part = matches!(before, Some('.' | ',' | '/' | '+' | '$' | '€' | '₺' | '*' | '#')) || before == Some(':') && from >= 2 && digit(from - 2) || matches!(before, Some('-' | ' ')) && from >= 2 && digit(from - 2);
        let after = c.get(to).copied();
        let goes_on = code.starts_with('0') && after == Some(' ') && digit(to + 1) || matches!(after, Some('.' | ',' | ':' | '/' | '-')) && digit(to + 1) || after.is_some_and(|x| x.is_alphanumeric());
        let rest = loose(c[to..].iter().take(9).collect::<String>().trim_start());
        let amount = ["tl", "₺", "$", "€", "usd", "eur", "gb", "mb", "dk", "dakika", "min", "saniye", "sec"].iter().any(|u| rest.starts_with(u));
        let year = code.len() == 4 && (code.starts_with("19") || code.starts_with("20"));
        if !(4..=8).contains(&code.len()) || part || goes_on || amount || year {
            continue;
        }
        let near = at.iter().map(|a| a.abs_diff(from)).min().unwrap_or(usize::MAX);
        if best.as_ref().is_none_or(|b| near < b.0) {
            best = Some((near, code));
        }
    }
    best.map(|b| b.1)
}

/// A notification read: kept if it should be, and a chat message that just came is shown in the
/// notch. One that was already there when reading began is kept quietly.
fn take(handle: &tauri::AppHandle, app: &str, texts: &[String], time: u64, fresh: bool, all: bool, from_app: Option<(&str, &crate::toast::Toast)>) {
    let code = if crate::settings::stored().no_codes { None } else { code_in(&texts.join("\n")) };
    let Some((a, from, text)) = keep(app, texts, all || code.is_some()) else { return };
    if let Some(mut m) = file_at(&a, &from, &text, time) {
        let mut way = crate::inbox::Way::None;
        if let Some((id, t)) = from_app {
            let w = crate::toast::way(id);
            m.icon = Some(id.into());
            m.reply = w.reply(t).is_some();
            m.buttons = w.buttons(t).iter().map(|b| b.label.clone()).collect();
            m.open = w.opens(t);
            if m.reply || m.open || !m.buttons.is_empty() {
                way = crate::inbox::Way::App(w, t.clone());
            }
        }
        // a chat's message that just came is a card in the notch, and so is a code; the rest wait in its list
        let show = fresh && (chat_app(&a).is_some() || code.is_some()) && crate::notes::now().saturating_sub(time) < 120_000;
        crate::notices::mark(&mut m);
        m.code = code;
        if show {
            crate::waits::wrote(&m.from);
        }
        if show && !m.quiet {
            note_away(&m);
        }
        crate::inbox::add(handle, m, way, show);
    }
}

pub fn recent_text(app: &str, tr: bool) -> String {
    let list = recent((!app.trim().is_empty()).then_some(app));
    if !ON.load(Ordering::Relaxed) {
        return if tr {
            "Mesaj okuma kapalı. Ayarlar ▸ Bildirimler'den açılabilir.".into()
        } else {
            "Reading messages is off. It can be turned on in Settings ▸ Notifications.".into()
        };
    }
    if list.is_empty() {
        let all = crate::settings::stored().msg_all;
        return match (FROM_RECORD.load(Ordering::Relaxed), all, tr) {
            (true, true, true) => "Bildirim merkezinde bildirim yok.".into(),
            (true, true, false) => "There are no notifications in the notification centre.".into(),
            (true, false, true) => "Bildirim merkezinde mesaj yok.".into(),
            (true, false, false) => "There are no messages in the notification centre.".into(),
            (false, _, true) => "FoolMoon açıldığından beri yeni mesaj bildirimi gelmedi.".into(),
            (false, _, false) => "No message notifications since FoolMoon started.".into(),
        };
    }
    list.iter()
        .take(15)
        .map(|m| format!("- [{}] {} ({}): {}", m.app, m.from, crate::intent::local_text(m.time), m.text))
        .collect::<Vec<_>>()
        .join("\n")
}

/* ---------- reading notifications ---------- */

/// Splits the lines of a toast into (app, sender, text).
pub fn parse_toast(lines: &[String]) -> Option<(String, String, String)> {
    let lines: Vec<&str> = lines.iter().map(|l| l.trim()).filter(|l| !l.is_empty()).collect();
    let (ai, app) = lines.iter().enumerate().find_map(|(i, l)| chat_app(l).map(|a| (i, a)))?;
    let rest: Vec<&str> = lines
        .iter()
        .enumerate()
        .filter(|(i, l)| *i != ai && !l.eq_ignore_ascii_case(app) && !is_chrome(l))
        .map(|(_, l)| *l)
        .collect();
    // a message of several lines comes as several lines; all of them are the message
    let (from, text) = match rest.as_slice() {
        [] => return None,
        // a friend who wrote just "now" or "close": the word right after the name, with the toast's own buttons still to come
        [only] => {
            let at = lines.iter().position(|l| l == only).unwrap_or(0);
            match lines.get(at + 1).filter(|w| lines.len() > at + 2 && ["now", "şimdi", "simdi", "close", "kapat", "okundu"].contains(&w.fold().as_str())) {
                Some(word) => (only.to_string(), word.to_string()),
                None => (String::new(), only.to_string()),
            }
        }
        [from, text @ ..] => (from.to_string(), text.join("\n")),
    };
    // WhatsApp groups: "Group: Person" or "Person @ Group" -> keep as the chat name.
    Some((app.to_string(), from, text))
}

/// Buttons and captions toasts carry that are not part of the message.
fn is_chrome(l: &str) -> bool {
    let l = l.fold();
    ["dismiss", "close", "kapat", "reply", "yanıtla", "yanitla", "mark as read", "okundu", "settings", "ayarlar", "new notification", "yeni bildirim", "notification", "bildirim", "now", "şimdi", "simdi"].iter().any(|c| l == *c)
        || l.starts_with("notification settings")
}

/// A MoonCall message, for the notch. It is not filed with the others: what friends write there is
/// not for MoonAgent.
pub fn from_call(app: &tauri::AppHandle, from: &str, text: &str, conv: &str) {
    notify(app, Message { id: next_id(), app: "MoonCall".into(), from: from.into(), text: text.into(), time: crate::notes::now(), conv: Some(conv.into()), reply: true, ..Default::default() }, crate::inbox::Way::Call(conv.into()));
}

/// A word from FoolMoon itself, shown as a message.
pub fn own(app: &tauri::AppHandle, title: &str, text: &str) {
    use tauri::Emitter;
    let _ = app.emit("message", Message { id: next_id(), app: "FoolMoon".into(), from: title.into(), text: text.into(), time: crate::notes::now(), ..Default::default() });
}

/// A message for the notch: a card, and in its list until it is put away.
pub fn notify(app: &tauri::AppHandle, mut m: Message, way: crate::inbox::Way) {
    crate::notices::mark(&mut m);
    crate::waits::wrote(&m.from);
    if !m.quiet {
        note_away(&m);
    }
    crate::inbox::add(app, m, way, true);
}

fn note_away(m: &Message) {
    crate::away::note(crate::away::Kind::Message, &m.from, &m.app, &m.text, m.conv.clone());
}

/// Windows' notification listener. Fails for desktop apps on many setups; then the UI Automation
/// reader below takes over.
fn listener_loop(app: &tauri::AppHandle, gen: u64) -> Result<(), String> {
    use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};
    use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds};
    let e = |x: windows::core::Error| x.message().to_string();
    let l = UserNotificationListener::Current().map_err(e)?;
    let mut status = l.GetAccessStatus().map_err(e)?;
    if status == UserNotificationListenerAccessStatus::Unspecified {
        status = l.RequestAccessAsync().map_err(e)?.get().map_err(e)?;
    }
    if status != UserNotificationListenerAccessStatus::Allowed {
        return Err(format!("{status:?}"));
    }
    let mut known: Vec<u32> = Vec::new();
    let mut first = true;
    while reading(gen) {
        let list = l.GetNotificationsAsync(NotificationKinds::Toast).map_err(e)?.get().map_err(e)?;
        let mut now_ids = Vec::new();
        for n in list {
            let Ok(id) = n.Id() else { continue };
            now_ids.push(id);
            if known.contains(&id) || first {
                continue;
            }
            let name = n.AppInfo().and_then(|a| a.DisplayInfo()).and_then(|d| d.DisplayName()).map(|s| s.to_string()).unwrap_or_default();
            let texts: Vec<String> = n
                .Notification()
                .and_then(|x| x.Visual())
                .and_then(|v| v.GetBinding(&KnownNotificationBindings::ToastGeneric()?))
                .and_then(|b| b.GetTextElements())
                .map(|t| t.into_iter().filter_map(|x| x.Text().ok()).map(|s| s.to_string()).collect())
                .unwrap_or_default();
            let id = n.AppInfo().and_then(|a| a.AppUserModelId()).map(|s| s.to_string()).unwrap_or_default();
            take(app, &name, &texts, crate::notes::now(), true, crate::settings::stored().msg_all, (!id.is_empty()).then_some((id.as_str(), &Default::default())));
        }
        known = now_ids;
        first = false;
        std::thread::sleep(Duration::from_millis(1500));
    }
    Ok(())
}

/// Windows' record of its notifications (wpn.rs). Fails only when it cannot be opened; a read
/// that fails now and then (Windows writing to it) is tried again.
fn record_loop(app: &tauri::AppHandle, gen: u64) -> Result<(), String> {
    const PAGE: i64 = 500;
    let db = crate::wpn::open(&crate::wpn::path().ok_or("no LOCALAPPDATA")?)?;
    let mut names: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut last = 0;
    let mut file_all = |batch: &[crate::wpn::Toast], last: &mut i64, fresh: bool| {
        let all = crate::settings::stored().msg_all;
        for t in batch {
            *last = (*last).max(t.id);
            let name = names.entry(t.app_id.clone()).or_insert_with(|| app_name(&t.app_id)).clone();
            take(app, &name, &t.texts, t.time, fresh, all, Some((&t.app_id, &t.acts)));
        }
    };
    // what the notification centre has already, page by page: kept, not announced
    loop {
        let page = db.toasts_after(last, PAGE)?;
        file_all(&page, &mut last, false);
        if (page.len() as i64) < PAGE || !reading(gen) {
            break;
        }
    }
    if reading(gen) {
        FROM_RECORD.store(true, Ordering::Relaxed);
    }
    let mut failures = 0;
    while reading(gen) {
        std::thread::sleep(Duration::from_millis(1000));
        let batch = match db.toasts_after(last, PAGE) {
            Ok(b) => {
                failures = 0;
                b
            }
            Err(e) => {
                failures += 1;
                if failures == 5 {
                    crate::logs::write("foolmoon", &format!("notification record: {e}"));
                }
                Vec::new()
            }
        };
        file_all(&batch, &mut last, true);
    }
    Ok(())
}

/// The name Windows' app list shows for an app id, or one made from the id.
fn app_name(id: &str) -> String {
    use tauri::Manager;
    let listed = crate::moon::app()
        .and_then(|h| h.try_state::<std::sync::Arc<crate::apps::Apps>>())
        .and_then(|apps| apps.list().into_iter().find(|a| a.id.eq_ignore_ascii_case(id)).map(|a| a.name));
    listed.unwrap_or_else(|| crate::wpn::name_from_id(id))
}

fn class_of(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = unsafe { GetClassNameW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

fn title_of(h: HWND) -> String {
    let mut buf = [0u16; 256];
    let n = unsafe { GetWindowTextW(h, &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// The toast popup, if one is on screen: a small shell CoreWindow called "New notification".
fn toast_window() -> Option<HWND> {
    unsafe extern "system" fn each(h: HWND, out: LPARAM) -> windows::core::BOOL {
        unsafe {
            if IsWindowVisible(h).as_bool() && class_of(h) == "Windows.UI.Core.CoreWindow" {
                let t = title_of(h).fold();
                let mut r = RECT::default();
                let _ = GetWindowRect(h, &mut r);
                let small = (r.right - r.left) < 700 && (r.bottom - r.top) < 600 && r.right > r.left;
                if small && (t.contains("notification") || t.contains("bildirim")) {
                    *(out.0 as *mut isize) = h.0 as isize;
                    return false.into();
                }
            }
            true.into()
        }
    }
    let mut found: isize = 0;
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut found as *mut isize as isize));
    }
    (found != 0).then_some(HWND(found as _))
}

/// Every name in the toast's UI Automation tree, top to bottom.
fn toast_lines(h: HWND) -> Result<Vec<String>, String> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation, TreeScope_Descendants};
    let e = |x: windows::core::Error| x.message().to_string();
    let _com = crate::com::Com::mta();
    unsafe {
        let ua: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(e)?;
        let root = ua.ElementFromHandle(h).map_err(e)?;
        let all = root.FindAll(TreeScope_Descendants, &ua.CreateTrueCondition().map_err(e)?).map_err(e)?;
        let mut out: Vec<String> = Vec::new();
        let names = std::iter::once(root.CurrentName()).chain((0..all.Length().map_err(e)?).map(|i| all.GetElement(i).and_then(|el| el.CurrentName())));
        for name in names.flatten() {
            // A toast's top element repeats all of its lines in one name; split it back up.
            for part in name.to_string().split(['\n', '\r']) {
                let p = part.trim().to_string();
                if !p.is_empty() && !out.contains(&p) {
                    out.push(p);
                }
            }
        }
        Ok(out)
    }
}

fn uia_loop(app: &tauri::AppHandle, gen: u64) {
    let mut last: Option<isize> = None;
    while reading(gen) {
        match toast_window() {
            Some(h) if last != Some(h.0 as isize) => {
                // Give the toast a moment to fill in.
                std::thread::sleep(Duration::from_millis(250));
                if let Ok(lines) = toast_lines(h) {
                    if let Some((a, from, text)) = parse_toast(&lines) {
                        if let Some(m) = file(&a, &from, &text) {
                            notify(app, m, crate::inbox::Way::None);
                        }
                        last = Some(h.0 as isize);
                    }
                }
            }
            Some(_) => {}
            None => last = None,
        }
        std::thread::sleep(Duration::from_millis(700));
    }
}

pub fn enable(on: bool) {
    if ON.swap(on, Ordering::SeqCst) == on {
        return;
    }
    let gen = GEN.fetch_add(1, Ordering::SeqCst) + 1;
    if !on {
        // let go of everything read; read again, it is all filed anew
        INBOX.guard().clear();
        SEEN.guard().clear();
        crate::inbox::forget_pc();
        FROM_RECORD.store(false, Ordering::Relaxed);
        return;
    }
    let Some(app) = crate::moon::app().cloned() else { return };
    std::thread::spawn(move || {
        let Err(e) = record_loop(&app, gen) else { return };
        if !reading(gen) {
            return;
        }
        crate::logs::write("foolmoon", &format!("notification record unavailable ({e}); asking the notification listener"));
        if let Err(e) = listener_loop(&app, gen) {
            if reading(gen) {
                crate::logs::write("foolmoon", &format!("notification listener unavailable ({e}); reading toasts instead"));
                uia_loop(&app, gen);
            }
        }
    });
}

pub fn start() {
    if crate::settings::stored().msg_watch {
        enable(true);
    }
}

/// All notifications were allowed or taken back: read again from the start, so what is in the
/// notification centre now is kept (or let go) at once.
pub fn reread() {
    if ON.load(Ordering::SeqCst) {
        enable(false);
        enable(true);
    }
}

/* ---------- answering ---------- */

fn key(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, wScan: 0, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, time: 0, dwExtraInfo: 0 } },
    }
}

fn press(keys: &[VIRTUAL_KEY]) {
    let mut v: Vec<INPUT> = keys.iter().map(|k| key(*k, false)).collect();
    v.extend(keys.iter().rev().map(|k| key(*k, true)));
    unsafe { SendInput(&v, std::mem::size_of::<INPUT>() as i32) };
}

fn front_exe() -> String {
    unsafe {
        let mut pid = 0u32;
        GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid));
        crate::procs::processes().into_iter().find(|p| p.pid == pid).map(|p| p.exe.fold()).unwrap_or_default()
    }
}

/// The chat Discord names in its window's title: "(2) Discord | @Ayşe", "#genel | Sunucu - Discord". Pure.
fn titled(title: &str) -> Vec<String> {
    let t = title.replace(" - ", " | ");
    t.split(" | ").map(|p| p.trim().trim_start_matches(|c: char| "•@#".contains(c) || c.is_whitespace()).trim().to_string()).filter(|p| {
        let f = p.fold();
        !f.is_empty() && f != "discord" && !(f.starts_with('(') && f.ends_with("discord"))
    }).collect()
}

/// Whether the chat that is open is `chat`: by the window's title in Discord, by the name of the box to write in elsewhere ("Type to
/// Ayşe"). A name that only stands somewhere in the window, in the list of chats, says nothing. None: it cannot be told.
fn shows_chat(app: &str, chat: &str) -> Option<bool> {
    let h = unsafe { GetForegroundWindow() };
    if app == "Discord" {
        let mut buf = [0u16; 512];
        let n = unsafe { GetWindowTextW(h, &mut buf) }.max(0) as usize;
        let parts = titled(&String::from_utf16_lossy(&buf[..n]));
        return if parts.is_empty() { None } else { Some(parts.iter().any(|p| has_word(&p.fold(), &chat.fold()))) };
    }
    let name = focused_name(h)?;
    has_word(&name.fold(), &chat.fold()).then_some(true)
}
/// The name of what the keys go to now, inside that window.
fn focused_name(h: HWND) -> Option<String> {
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Accessibility::{CUIAutomation, IUIAutomation};
    let _com = crate::com::Com::mta();
    unsafe {
        let ua: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        // (waking the window's tree: some apps build it only once somebody looks)
        let _ = ua.ElementFromHandle(h).ok()?;
        ua.GetFocusedElement().ok()?.CurrentName().ok().map(|n| n.to_string()).filter(|n| !n.trim().is_empty())
    }
}

/// `needle` in `hay`, starting where a word starts ("ali" in "Ali Kaya", not in "Halil").
fn has_word(hay: &str, needle: &str) -> bool {
    !needle.is_empty() && hay.match_indices(needle).any(|(i, _)| hay[..i].chars().next_back().is_none_or(|c| !c.is_alphanumeric()))
}

/// Opens `chat` in a chat app and sends `text`. The caller has already asked the user.
pub fn send(app_name: &str, chat: &str, text: &str, tr: bool) -> Result<String, String> {
    let t = |a: String, b: String| if tr { a } else { b };
    let app = chat_app(app_name).ok_or_else(|| t(format!("{app_name} desteklenmiyor; WhatsApp ya da Discord olabilir."), format!("{app_name} is not supported; WhatsApp or Discord work.")))?;
    let (chat, text) = (chat.trim(), text.replace(['\r', '\n'], " "));
    if chat.is_empty() || text.trim().is_empty() {
        return Err(t("Kişi ya da mesaj boş.".into(), "The chat or the message is empty.".into()));
    }
    let search = match app {
        "WhatsApp" => vec![VK_CONTROL, VK_F],
        "Discord" => vec![VK_CONTROL, VK_K],
        _ => return Err(t(format!("{app} ile mesaj göndermeyi henüz bilmiyorum; WhatsApp ve Discord çalışıyor."), format!("I can't send with {app} yet; WhatsApp and Discord work."))),
    };
    let id = app.fold();

    // Bring the app forward, starting it if needed.
    if crate::procs::focus(app, tr).is_err() {
        crate::tools::open_app_named(app)?;
        let start = Instant::now();
        while crate::procs::focus(app, tr).is_err() {
            if start.elapsed() > Duration::from_secs(20) {
                return Err(t(format!("{app} açılamadı."), format!("{app} did not open.")));
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        std::thread::sleep(Duration::from_millis(2500)); // let it load its chats
    }
    std::thread::sleep(Duration::from_millis(450));
    let still = || front_exe().contains(&id);
    let abort = || Err(t(format!("{app} öne gelmedi ya da başka bir pencereye geçildi; mesaj gönderilmedi."), format!("{app} did not stay in front; nothing was sent.")));
    if !still() {
        return abort();
    }

    // Open the chat with the app's own search.
    press(&[VK_ESCAPE]);
    std::thread::sleep(Duration::from_millis(150));
    press(&search);
    std::thread::sleep(Duration::from_millis(450));
    press(&[VK_CONTROL, VK_A]);
    crate::snippets::type_plain(chat);
    std::thread::sleep(Duration::from_millis(1300));
    if !still() {
        return abort();
    }
    press(&[VK_RETURN]);
    std::thread::sleep(Duration::from_millis(1000));
    if !still() {
        return abort();
    }
    // A search that found someone else, or nobody, must not get the message typed into whatever
    // chat was open before.
    let mut seen = shows_chat(app, chat);
    for _ in 0..4 {
        if seen == Some(true) {
            break;
        }
        std::thread::sleep(Duration::from_millis(400));
        seen = shows_chat(app, chat);
    }
    if seen.is_none() {
        // it cannot be told whose chat is open: the user, who sees it, says so before anything is typed
        let q = t(format!("{app} penceresinde {chat} sohbeti mi açık? Mesaj oraya yazılacak."), format!("Is {chat}'s chat open in {app}? The message will be typed there."));
        if !crate::moon::ask_permission("message-chat", &q, "execute", &serde_json::json!({"message": text.trim()})) {
            return Err(t("Mesaj gönderilmedi.".into(), "Nothing was sent.".into()));
        }
        if crate::procs::focus(app, tr).is_err() {
            return abort();
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    if seen == Some(false) {
        press(&[VK_ESCAPE]);
        return Err(t(format!("{app} içinde {chat} sohbeti açılmadı; mesaj gönderilmedi."), format!("{chat} did not open in {app}; nothing was sent.")));
    }
    if !still() {
        return abort();
    }

    // The message box has focus once a chat opens.
    crate::snippets::type_plain(text.trim());
    std::thread::sleep(Duration::from_millis(200));
    if !still() {
        return abort();
    }
    press(&[VK_RETURN]);
    Ok(t(format!("{app} üzerinden {chat} kişisine gönderildi: \"{}\"", text.trim()), format!("Sent to {chat} on {app}: \"{}\"", text.trim())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn l(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn reads_toast_lines() {
        assert_eq!(parse_toast(&l(&["WhatsApp", "Ayşe", "Akşam geliyor musun?"])), Some(("WhatsApp".into(), "Ayşe".into(), "Akşam geliyor musun?".into())));
        assert_eq!(parse_toast(&l(&["New notification", "Discord", "mert", "pushed the fix", "Dismiss"])), Some(("Discord".into(), "mert".into(), "pushed the fix".into())));
        assert_eq!(parse_toast(&l(&["Microsoft Edge", "Your download finished"])), None, "only chat apps");
        assert_eq!(parse_toast(&l(&["WhatsApp"])), None);
        assert_eq!(parse_toast(&l(&["New notification", "WhatsApp", "Ayşe", "Şimdi", "Dismiss"])), Some(("WhatsApp".into(), "Ayşe".into(), "Şimdi".into())));
        assert_eq!(parse_toast(&l(&["New notification", "WhatsApp", "Ayşe", "Dismiss"])), Some(("WhatsApp".into(), String::new(), "Ayşe".into())));
        // the toast reader gets a message of several lines as several lines
        assert_eq!(parse_toast(&l(&["New notification", "WhatsApp", "Ayşe", "Selam!", "Akşam geliyor musun?", "Dismiss"])), Some(("WhatsApp".into(), "Ayşe".into(), "Selam!\nAkşam geliyor musun?".into())));
    }

    #[test]
    fn a_one_time_code_is_told_from_other_numbers() {
        for (t, want) in [
            ("Doğrulama kodunuz: 482913. Kimseyle paylaşmayın.", "482913"), ("DOĞRULAMA KODU\n482 913", "482913"), ("G-120784 is your Google verification code.", "120784"), ("Your login code:55102", "55102"),
            ("Steam\nGiriş kodu 7741, 10 dakika geçerli", "7741"), ("Sign in to GitHub\nYour one-time code is 104-552.", "104552"), ("1250 TL işleminiz için tek kullanımlık şifreniz 7741", "7741"), ("Login'iniz için verification code'unuz 884201", "884201"),
        ] {
            assert_eq!(code_in(t).as_deref(), Some(want), "{t}");
        }
        for t in [
            "Siparişiniz onaylandı\nSipariş no 48213377", "%20 indirim kodu: 2045678", "Toplantı 10:00, oda 3045", "Şifreniz 12.03.2027'de değişti", "Your parking code of conduct", "Kod incelemesi: 4821 satır", "Güvenlik: şifren değişti, 0850 222 1234", "",
        ] {
            assert_eq!(code_in(t), None, "{t}");
        }
    }

    #[test]
    fn keeps_other_apps_only_when_all_are_allowed() {
        let lines = l(&["Toplantı 10:00", "Pazartesi, oda 3"]);
        assert_eq!(keep("Outlook", &lines, false), None, "only chat apps by default");
        assert_eq!(keep("Outlook", &lines, true), Some(("Outlook".into(), "Toplantı 10:00".into(), "Pazartesi, oda 3".into())));
        assert_eq!(keep("Outlook", &l(&["Yeni e-posta"]), true), Some(("Outlook".into(), String::new(), "Yeni e-posta".into())));
        assert_eq!(keep("Outlook", &[], true), None);
        // a chat app is a chat message either way, under its own name
        for all in [false, true] {
            assert_eq!(keep("WhatsAppDesktop", &l(&["Ayşe", "Selam", "Geliyor musun?"]), all), Some(("WhatsApp".into(), "Ayşe".into(), "Selam\nGeliyor musun?".into())));
        }
        assert_eq!(keep("FoolMoon", &lines, true), None, "never its own");
    }

    #[test]
    fn keeps_them_in_the_order_they_came() {
        file_at("Mail", "order-a", "x", 3_000).unwrap();
        file_at("Mail", "order-b", "x", 1_000).unwrap();
        file_at("Mail", "order-c", "x", 2_000).unwrap();
        let mine: Vec<String> = recent(Some("mail")).into_iter().map(|m| m.from).filter(|f| f.starts_with("order-")).collect();
        assert_eq!(mine, ["order-a", "order-c", "order-b"], "newest first");
    }

    #[test]
    fn discords_title_says_whose_chat_is_open() {
        assert_eq!(titled("(2) Discord | @Ayşe"), ["Ayşe"]);
        assert_eq!(titled("• Discord | #genel | Bizim Sunucu"), ["genel", "Bizim Sunucu"]);
        assert_eq!(titled("@mert - Discord"), ["mert"]);
        assert!(titled("Discord").is_empty());
    }

    #[test]
    fn finds_the_chat_as_a_word() {
        assert!(has_word("ali kaya", "ali"));
        assert!(has_word("sohbet: ayse", "ayse"));
        assert!(!has_word("halil", "ali"));
        assert!(!has_word("mert", ""));
    }

    #[test]
    fn keeps_each_message_once() {
        let a = file("WhatsApp", "Ali", "test 1").unwrap();
        assert!(file("WhatsApp", "Ali", "test 1").is_none());
        let b = file("Discord", "mert", "test 2").unwrap();
        assert!(b.id > a.id);
        assert_eq!(recent(Some("discord")).len(), 1);
        assert_eq!(recent(None)[0].text, "test 2");
    }

    #[test]
    fn reads_a_window_through_ui_automation() {
        if !crate::procs::desktop_tests() {
            return;
        }
        let _g = crate::procs::UI_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("fm-uia-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("WhatsApp test.txt");
        std::fs::write(&f, "hello from the test").unwrap();
        let mut child = std::process::Command::new("notepad.exe").arg(&f).spawn().unwrap();
        let mut lines = Vec::new();
        for _ in 0..40 {
            std::thread::sleep(Duration::from_millis(250));
            if let Some(w) = crate::procs::windows().into_iter().find(|w| w.title.contains("WhatsApp test")) {
                lines = toast_lines(HWND(w.hwnd as _)).unwrap();
                if lines.iter().any(|l| l.contains("WhatsApp test")) {
                    break;
                }
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::process::Command::new("taskkill").args(["/IM", "notepad.exe", "/F"]).output();
        let _ = std::fs::remove_dir_all(dir);
        println!("UI Automation lines: {lines:?}");
        assert!(lines.iter().any(|l| l.contains("WhatsApp test")), "window title read through UI Automation");
    }

    #[test]
    fn notification_listener_probe() {
        // Whether Windows lets an unpackaged app use the listener differs between setups; this
        // only records what this machine says. The toast reader covers the other case.
        use windows::UI::Notifications::Management::UserNotificationListener;
        let r = UserNotificationListener::Current().and_then(|l| l.GetAccessStatus());
        println!("notification listener: {r:?}");
    }

    #[test]
    fn refuses_unknown_apps_and_empty_text() {
        assert!(send("Notepad", "x", "hi", false).is_err());
        assert!(send("WhatsApp", "", "hi", false).is_err());
        assert!(send("WhatsApp", "Ali", "  ", false).is_err());
        assert!(send("Signal", "Ali", "hi", false).is_err());
    }
}

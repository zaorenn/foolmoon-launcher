//! MoonCall's conversations in the account: off until somebody wants them there. The PC MoonCall lives on puts them there, page by page
//! as they lie on its disk, sealed with the backup's own key under names that say nothing. Another PC gets them when MoonCall moves in.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// What each person has there, and the most one page may take (cloud/schema.sql has the same).
const ROOM: u64 = 25 * 1024 * 1024;
const PAGE: usize = 3 * 1024 * 1024 - 1024;
const PAGES: usize = 390;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Chats {
    on: bool,
    /// Conversations that stay on this PC only.
    out: BTreeSet<String>,
    /// How each page was when it was last sent.
    sent: BTreeMap<String, Sent>,
    at: u64,
    /// Older pages there was no room for.
    left: usize,
}
impl Chats {
    /// The conversations that stay on this PC, as the backup tells the next one. Null when there are none.
    pub(super) fn stay(&self) -> Value {
        if self.out.is_empty() { Value::Null } else { json!(self.out) }
    }
    pub(super) fn stay_too(&mut self, v: &Value) {
        self.out.extend(v.as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from));
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Sent {
    /// Its size and time on the disk, to leave out reading it again.
    mark: (u64, u64),
    size: u64,
}

/// The name of a page there: always the same for the same page, and nothing can be told from it.
fn name(key: &Key, page: &str) -> String {
    hex(&blake3::keyed_hash(key, page.as_bytes()).as_bytes()[..16])
}
fn path(st: &State, name: &str) -> String {
    format!("/storage/v1/object/chats/{}/{name}", st.user_id)
}
fn what(st: &State, name: &str) -> String {
    format!("{} chats {name}", st.user_id)
}

/// The key changed: nothing that was sent before opens any more.
pub(super) fn anew(st: &mut State) {
    st.chats.sent.clear();
}

fn there(st: &mut State) -> Result<BTreeMap<String, u64>, String> {
    let v = people::rpc(st, "chats_there", json!({}))?;
    Ok(v.as_object().into_iter().flatten().map(|(k, v)| (k.clone(), v.as_u64().unwrap_or(0))).collect())
}
fn drop_all(st: &mut State, names: impl Iterator<Item = String>) -> Result<(), String> {
    let names: Vec<String> = names.map(|n| format!("{}/{n}", st.user_id)).collect();
    for some in names.chunks(100) {
        let tok = token(st)?;
        ask("DELETE", "/storage/v1/object/chats", &tok, &json!({"prefixes": some}))?;
    }
    Ok(())
}

/// A page on the disk: "chat/<conversation>/<number>", with its size and time.
pub(crate) struct Page {
    pub name: String,
    pub mark: (u64, u64),
}

/// A page as it is sent. One that is too heavy goes without the pictures of its links, which are only a look at what the link itself still says.
fn wrapped(key: &Key, what: &str, page: &str, words: &[u8]) -> Result<Vec<u8>, String> {
    let small = |words: &str| {
        let mut z = flate2::write::DeflateEncoder::new(vec![], flate2::Compression::default());
        z.write_all(&serde_json::to_vec(&json!([page, words])).unwrap_or_default()).and_then(|()| z.finish()).map(|z| seal(key, what, &z)).map_err(|e| e.to_string())
    };
    let words = String::from_utf8_lossy(words);
    let b = small(&words)?;
    if b.len() <= PAGE {
        return Ok(b);
    }
    let Ok(mut v) = serde_json::from_str::<Value>(&words) else { return Ok(b) };
    for l in v.as_array_mut().into_iter().flatten().filter_map(|m| m.get_mut("link")?.as_object_mut()) {
        l.remove("pic");
    }
    small(&v.to_string())
}

/// Sends what changed. `read` gives a page's words; `pages`: the newest first; `gone`: the conversations the user took away.
/// Only what somebody took away or left out is deleted there. A page that is merely missing or unreadable here stays, as long as there is room.
pub(super) fn push(st: &mut State, pages: &[Page], gone: &[String], read: impl Fn(&str) -> Option<Vec<u8>>) -> Result<(), String> {
    if !st.chats.on || !st.home {
        return Ok(());
    }
    let key = key_of(&st.key).ok_or_else(closed)?;
    let there = there(st)?;
    let (mut keep, mut size, mut left, mut send) = (BTreeSet::new(), 0, 0, vec![]);
    let mut drop: BTreeSet<String> = gone.iter().chain(&st.chats.out).flat_map(|c| (0..2000).map(move |i| format!("chat/{c}/{i}"))).map(|p| name(&key, &p)).filter(|n| there.contains_key(n)).collect();
    for p in pages {
        if p.name.split('/').nth(1).is_some_and(|c| st.chats.out.contains(c)) {
            continue;
        }
        let n = name(&key, &p.name);
        let sent = st.chats.sent.get(&p.name).filter(|s| s.mark == p.mark && there.contains_key(&n)).map(|s| s.size);
        let (len, body) = match sent {
            Some(s) => (s, None),
            None => {
                match read(&p.name).map(|b| wrapped(&key, &what(st, &n), &p.name, &b)).transpose()?.filter(|b| b.len() <= PAGE) {
                    Some(b) => (b.len() as u64, Some(b)),
                    // it cannot be read now, or is too large: what is there stays
                    None => {
                        left += 1;
                        let Some(was) = there.get(&n) else { continue };
                        (*was, None)
                    }
                }
            }
        };
        if size + len > ROOM || keep.len() >= PAGES {
            left += 1;
            drop.insert(n);
            continue;
        }
        size += len;
        keep.insert(n.clone());
        if let Some(b) = body {
            send.push((p, n, b));
        }
    }
    for (n, len) in there.iter().filter(|(n, _)| !keep.contains(*n)) {
        if size + len > ROOM || keep.len() + send.len() >= PAGES {
            drop.insert(n.clone());
        } else if !drop.contains(n) {
            size += len;
        }
    }
    drop_all(st, drop.into_iter().filter(|n| !keep.contains(n) && there.contains_key(n)))?;
    st.chats.sent.retain(|p, _| keep.contains(&name(&key, p)));
    for (p, n, b) in send {
        let size = b.len() as u64;
        let tok = token(st)?;
        let (code, said) = wire("POST", &path(st, &n), &tok, "application/octet-stream", b, "true")?;
        if code >= 400 {
            save(st)?;
            return Err(friendly_error(code, &String::from_utf8_lossy(&said), tools::tr()));
        }
        st.chats.sent.insert(p.name.clone(), Sent { mark: p.mark, size });
    }
    (st.chats.left, st.chats.at) = (left, crate::chats::now_ms());
    save(st)
}

/// Everything that is there, as (page, words). What does not open is not this account's, and is passed over.
pub(super) fn pull(st: &mut State, seen: impl Fn(usize, usize)) -> Result<Vec<(String, Vec<u8>)>, String> {
    let key = key_of(&st.key).ok_or_else(closed)?;
    let names: Vec<String> = there(st)?.into_keys().collect();
    let mut out = vec![];
    for (i, n) in names.iter().enumerate() {
        let tok = token(st)?;
        let (code, b) = wire("GET", &path(st, n), &tok, "application/octet-stream", vec![], "")?;
        if code >= 300 {
            return Err(friendly_error(code, &String::from_utf8_lossy(&b), tools::tr()));
        }
        seen(i + 1, names.len());
        let Some(z) = unseal(&key, &what(st, n), &b) else { continue };
        let mut plain = vec![];
        let whole = flate2::read::DeflateDecoder::new(&z[..]).take(LARGEST * 2).read_to_end(&mut plain).is_ok();
        if let Some((p, words)) = whole.then(|| serde_json::from_slice::<(String, String)>(&plain).ok()).flatten().filter(|(p, _)| name(&key, p) == *n) {
            out.push((p, words.into_bytes()));
        }
    }
    // they go on being kept there from the PC they are on now
    st.chats.on = st.chats.on || !out.is_empty();
    Ok(out)
}

/// The round that goes by itself.
pub(super) fn round(st: &mut State) {
    if !st.chats.on || !st.home || people::quiet() {
        return;
    }
    let pages = crate::call::pages();
    if let Err(e) = push(st, &pages, &crate::call::gone(), crate::call::page_words) {
        crate::logs::write("foolmoon", &format!("conversations: {e}"));
    }
}

/// What the page shows: whether it is on, how much is there, and how much each conversation takes.
fn shown(st: &State) -> Value {
    let mut each: BTreeMap<&str, u64> = BTreeMap::new();
    for (p, s) in &st.chats.sent {
        *each.entry(p.split('/').nth(1).unwrap_or_default()).or_default() += s.size;
    }
    json!({"account": !st.user_id.is_empty() && !st.again && !st.key.is_empty() && !st.lock.is_empty(), "here": st.home || !st.call, "on": st.chats.on, "quiet": people::quiet(),
        "size": st.chats.sent.values().map(|s| s.size).sum::<u64>(), "room": ROOM, "at": st.chats.at, "left": st.chats.left, "each": each, "out": st.chats.out})
}

#[tauri::command]
pub async fn cloud_chats() -> Value {
    shown(&load())
}
/// On: they are sent now. Off: what is there is deleted there.
#[tauri::command]
pub async fn cloud_chats_set(on: bool) -> Result<Value, String> {
    work(move || {
        let mut st = load();
        if on {
            if people::quiet() {
                return Err(t("Gizlilik düzeyin bunu kapatıyor.", "Your privacy level keeps this off."));
            }
            if !st.home {
                // MoonCall is not in the backup yet: it goes there first, and lives here
                self::super::push(&mut st, PREFS.guard().clone().as_ref(), false, false)?;
            }
            if !st.home {
                return Err(t("MoonCall başka bir bilgisayarda duruyor. Önce onu Hesap sayfasından buraya al.", "MoonCall lives on another PC. Move it here on the Account page first."));
            }
            st.chats.on = true;
            save(&st)?;
            push(&mut st, &crate::call::pages(), &crate::call::gone(), crate::call::page_words)?;
        } else {
            let all = there(&mut st)?;
            drop_all(&mut st, all.into_keys())?;
            st.chats = Chats::default();
            save(&st)?;
        }
        Ok(shown(&st))
    })
    .await
}
/// Leaves one conversation out, or takes it in again.
#[tauri::command]
pub async fn cloud_chats_leave(conv: String, out: bool) -> Result<Value, String> {
    work(move || {
        let mut st = load();
        if out {
            st.chats.out.insert(conv);
        } else {
            st.chats.out.remove(&conv);
        }
        save(&st)?;
        push(&mut st, &crate::call::pages(), &crate::call::gone(), crate::call::page_words)?;
        Ok(shown(&st))
    })
    .await
}

/// Before the account goes: what is there goes with it.
pub(super) fn end(st: &mut State) -> Result<(), String> {
    let all = there(st)?;
    drop_all(st, all.into_keys())
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// Part of the account's own test, for there is one server for all of them.
    pub fn conversations_come_along(st: &mut State, there_now: impl Fn() -> Vec<(String, Vec<u8>)>) {
        let words = |p: &str| Some(format!("[\"secret words of {p}\"]").into_bytes());
        let page = |n: &str, at: u64| Page { name: format!("chat/{n}"), mark: (9, at) };
        let (a, b, c) = (page("elif/1", 5), page("elif/0", 1), page("can/0", 1));
        st.home = true;
        push(st, &[page("x/0", 1)], &[], words).unwrap();
        assert!(there_now().is_empty(), "nothing goes before it is switched on");
        st.chats.on = true;
        push(st, &[a, b, c], &[], words).unwrap();
        let all = there_now();
        assert_eq!((all.len(), st.chats.sent.len(), st.chats.left), (3, 3, 0));
        assert!(all.iter().all(|(n, b)| n.len() == 32 && !n.contains("elif") && !String::from_utf8_lossy(b).contains("secret")));
        // only what changed is read and sent; one that went here goes there
        let asked = std::cell::RefCell::new(vec![]);
        push(st, &[page("elif/1", 6), page("elif/0", 1)], &["can".into()], |p| { asked.borrow_mut().push(p.to_string()); words(p) }).unwrap();
        assert_eq!((asked.into_inner(), there_now().len()), (vec!["chat/elif/1".to_string()], 2));
        // a page that cannot be read here, and one that is not here any more, stay there
        push(st, &[page("elif/1", 7)], &[], |_| None).unwrap();
        assert_eq!(there_now().len(), 2);
        // too heavy: without the pictures of its links
        let heavy = |p: &str| {
            let mut b = vec![0; 40_000];
            blake3::Hasher::new().update(p.as_bytes()).finalize_xof().fill(&mut b);
            let pic = b64(&b);
            Some(json!((0..90).map(|i| json!({"id": i, "link": {"url": "https://example.com", "pic": pic.chars().rev().skip(i).collect::<String>() + &hex(&random::<20000>())}})).collect::<Vec<_>>()).to_string().into_bytes())
        };
        push(st, &[page("links/0", 1)], &[], heavy).unwrap();
        let got = pull(st, |_, _| {}).unwrap();
        let v: Value = serde_json::from_slice(&got.iter().find(|p| p.0 == "chat/links/0").unwrap().1).unwrap();
        assert_eq!((v[89]["link"]["url"].as_str(), &v[89]["link"]["pic"]), (Some("https://example.com"), &Value::Null));
        push(st, &[page("elif/1", 6), page("elif/0", 1)], &["links".into()], words).unwrap();
        // it opens with the account's own key only
        let mut got = pull(st, |_, _| {}).unwrap();
        got.sort();
        assert_eq!(got, [("chat/elif/0".into(), words("chat/elif/0").unwrap()), ("chat/elif/1".into(), words("chat/elif/1").unwrap())]);
        assert!(pull(&mut State { key: hex(&[7; 32]), ..st.clone() }, |_, _| {}).unwrap().is_empty());
        // what has no room stays out, the oldest first; and a conversation can be left out
        let big = |p: &str| {
            let mut b = vec![0; 2_000_000];
            blake3::Hasher::new().update(p.as_bytes()).finalize_xof().fill(&mut b);
            Some(b.into_iter().map(|x| b' ' + x % 90).collect::<Vec<u8>>())
        };
        let many: Vec<Page> = (0..16).map(|i| page(&format!("big/{i}"), 1)).collect();
        push(st, &many, &["elif".into()], big).unwrap();
        assert!(st.chats.left > 0 && there_now().iter().map(|p| p.1.len() as u64).sum::<u64>() <= ROOM);
        assert!(st.chats.sent.contains_key("chat/big/0") && !st.chats.sent.contains_key("chat/big/15"));
        st.chats.out.insert("big".into());
        push(st, &many, &["elif".into()], big).unwrap();
        assert!(there_now().is_empty());
        // the next PC is told that it is left out
        let mut next = Chats::default();
        assert!(next.stay().is_null());
        next.stay_too(&st.chats.stay());
        assert_eq!(next.stay(), json!(["big"]));
    }
}

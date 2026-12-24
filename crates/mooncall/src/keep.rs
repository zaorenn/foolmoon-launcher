//! A backup that outlives this PC, without anybody's server: sealed here with the personal key, kept by a few friends (each also
//! keeps theirs), or by a server of one's own, or both. Whoever has the key fetches it on another PC (back.rs), and nobody who
//! keeps it can read it. Nothing leaves before the key was written down: without it a backup is of no use.

use super::*;
use crate::boxes::{self, Boxes, Load, ROOM};
use crate::seal::{self, File, Head, Keys, List, Second};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How many friends keep it.
const WITH: usize = 5;
/// Those who were not here for so long are not counted on.
const LONG: u64 = 14 * 24 * 3600 * 1000;
/// How often it is looked whether something changed, and how long one keeper is left alone after a round.
const ROUND: Duration = Duration::from_secs(45);
/// The next look after a round that a broken line cut short.
const SOON: Duration = Duration::from_secs(6);
/// One who will not keep it is asked again after this.
const LATER: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct With {
    /// When it was brought up to date from this PC; 0: not yet.
    at: u64,
    sum: String,
    /// To be told to let go of it.
    over: bool,
}

/// What this PC knows about its own backup.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Mine {
    pub key: String,
    /// Written down, as its owner says.
    pub saved: bool,
    pub friends: bool,
    /// Friends may leave theirs here.
    pub hold: bool,
    pc: String,
    /// The second step's secret, in hex; empty without one.
    secret: String,
    second: Second,
    with: BTreeMap<String, With>,
    /// A server's code.
    server: String,
}
impl Default for Mine {
    fn default() -> Mine {
        Mine { key: String::new(), saved: false, friends: true, hold: true, pc: String::new(), secret: String::new(), second: Second::default(), with: BTreeMap::new(), server: String::new() }
    }
}
impl Mine {
    fn new() -> Mine {
        Mine { key: seal::new_key(), pc: hex(&random::<8>()), ..Default::default() }
    }
    /// As it goes along with an account: what belongs to this PC, or changes by itself, stays out.
    pub fn still(mut self) -> Mine {
        self = self.moved();
        self.pc.clear();
        self
    }
    /// On another PC now, with the same friends keeping it.
    pub fn moved(mut self) -> Mine {
        self.pc = hex(&random::<8>());
        self.with.retain(|_, w| !w.over);
        self.with.values_mut().for_each(|w| *w = With::default());
        self
    }
    fn secret(&self) -> Option<[u8; 32]> {
        unhex(&self.secret)
    }
    fn server(&self) -> Option<Code> {
        Code::read(&self.server)
    }
    /// For the new PC, inside the backup itself. The key is not: it is typed there.
    fn choices(&self) -> Value {
        json!({"friends": self.friends, "hold": self.hold, "server": self.server})
    }
    pub fn back(key: &str, second: Option<([u8; 32], Second)>, choices: &Value, with: &[String]) -> Mine {
        let (secret, second) = second.map_or_else(Default::default, |(k, s)| (hex(&k), s));
        Mine {
            key: key.trim().into(),
            saved: true,
            friends: choices["friends"].as_bool().unwrap_or(true),
            hold: choices["hold"].as_bool().unwrap_or(true),
            server: choices["server"].as_str().unwrap_or_default().into(),
            with: with.iter().map(|w| (w.clone(), With::default())).collect(),
            secret,
            second,
            ..Mine::new()
        }
    }
}

type Seen = (u64, Option<SystemTime>, File);

pub(crate) struct Keep {
    mine: Mutex<Mine>,
    pub boxes: Mutex<Boxes>,
    /// The pieces of files that did not change since, and the lock they were made with.
    seen: Mutex<(String, HashMap<String, Seen>)>,
    not: Mutex<HashMap<String, Instant>>,
    /// The second step while its code is being written down.
    new: Mutex<Option<([u8; 32], String)>>,
    /// Who said that another PC keeps its backup with them now.
    other: Mutex<String>,
    /// What the server said last, when it was no.
    server_bad: Mutex<String>,
    left: Mutex<usize>,
    /// One round at a time.
    turn: tokio::sync::Mutex<()>,
    wake: Notify,
    /// Those who may be back and are being looked for, or are here.
    looking: Mutex<HashMap<String, Instant>>,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Keep {
    pub fn open(disk: &Disk) -> Result<Keep, String> {
        let mine = match disk.load::<Mine>("keep.json").filter(|m| Keys::of(&m.key).is_some()) {
            Some(m) => m,
            None => {
                let m = Mine::new();
                if !disk.save("keep.json", &m) {
                    return Err("disk".into());
                }
                m
            }
        };
        Ok(Keep {
            mine: Mutex::new(mine),
            boxes: Mutex::new(Boxes::open(Disk { dir: disk.dir.join("kept"), ..disk.clone() }, ROOM)),
            seen: Default::default(),
            not: Default::default(),
            new: Default::default(),
            other: Default::default(),
            server_bad: Default::default(),
            left: Default::default(),
            turn: Default::default(),
            wake: Notify::new(),
            looking: Default::default(),
        })
    }
}

/// Whether a keeper said no, rather than the line breaking or something being written meanwhile.
fn refused(why: &str) -> bool {
    matches!(why, "no" | "room" | "bad" | "disk" | "other")
}

/// One state of everything, sealed. The pieces are made again when somebody needs them; only the first is kept.
struct Pack {
    sum: String,
    list: List,
    me: Vec<u8>,
    lock: [u8; 32],
}

impl Engine {
    // ---- the choices ----

    /// Changes them, saves, and brings the keepers up to date.
    fn keep_set(&self, f: impl FnOnce(&mut Mine)) {
        let now = {
            let mut m = held(&self.keep.mine);
            f(&mut m);
            m.clone()
        };
        self.disk.save("keep.json", &now);
        self.keep.wake.notify_one();
        self.changed();
    }
    pub fn keep_key(&self) -> String {
        held(&self.keep.mine).key.clone()
    }
    /// It was written down.
    pub fn keep_saved_key(&self) {
        self.keep_set(|m| m.saved = true);
    }
    /// The old one opens nothing any more as soon as the keepers have the new backup.
    pub fn keep_new_key(&self) -> String {
        self.keep_set(|m| {
            m.key = seal::new_key();
            m.saved = false;
            m.with.values_mut().for_each(|w| w.sum.clear());
        });
        self.keep_key()
    }
    pub fn keep_friends(&self, on: bool) {
        let server = held(&self.keep.mine).server().map(|c| hex(&c.id)).unwrap_or_default();
        self.keep_set(|m| {
            m.friends = on;
            m.with.iter_mut().filter(|w| *w.0 != server).for_each(|w| w.1.over = !on);
        });
    }
    /// Whether friends may leave theirs here. When not, what is here goes.
    pub fn keep_hold(&self, on: bool) {
        if !on {
            let mut b = held(&self.keep.boxes);
            let all: Vec<String> = b.all.keys().cloned().collect();
            all.iter().for_each(|o| b.drop_of(o));
        }
        self.keep_set(|m| m.hold = on);
    }
    /// A server of one's own, by its code; nothing for none.
    pub fn keep_server(&self, code: &str) -> Result<(), String> {
        let new = if code.trim().is_empty() { None } else { Some(Code::read(code).filter(|c| endpoint_of(&hex(&c.id)).is_some()).ok_or("code")?) };
        held(&self.keep.server_bad).clear();
        self.keep_set(|m| {
            if let Some(old) = m.server().map(|c| hex(&c.id)).filter(|o| new.as_ref().is_none_or(|n| hex(&n.id) != *o)) {
                // it is not told: its code is no longer here
                m.with.remove(&old);
            }
            m.server = if new.is_some() { code.trim().into() } else { String::new() };
        });
        Ok(())
    }
    /// The second step's code. It counts from `keep_second_on`, once it was written down.
    pub fn keep_second_new(&self) -> String {
        let code = seal::new_code();
        let secret = held(&self.keep.mine).secret().unwrap_or_else(random);
        *held(&self.keep.new) = Some((secret, code.clone()));
        code
    }
    pub fn keep_second_on(&self) -> Result<(), String> {
        let (secret, code) = held(&self.keep.new).take().ok_or("late")?;
        self.keep_set(|m| {
            m.secret = hex(&secret);
            m.second.code = seal::by_code(&secret, &code);
        });
        Ok(())
    }
    pub fn keep_second_off(&self) {
        self.keep_set(|m| {
            m.secret.clear();
            m.second = Second::default();
        });
    }
    /// A passkey opens it as well as the code does; one that is lost leaves the code.
    pub fn keep_passkey(&self, id: &str, name: &str, answer: &str) -> Result<(), String> {
        let secret = held(&self.keep.mine).secret().ok_or("late")?;
        let k = seal::by_passkey(&secret, id, name, answer).ok_or("passkey")?;
        self.keep_set(|m| {
            m.second.passkeys.retain(|p| p.id != k.id);
            m.second.passkeys.truncate(9);
            m.second.passkeys.push(k);
        });
        Ok(())
    }
    pub fn keep_passkey_off(&self, id: &str) {
        self.keep_set(|m| m.second.passkeys.retain(|p| p.id != id));
    }
    /// This PC is the one that counts, whatever another one left with the keepers.
    pub fn keep_here(&self) {
        held(&self.keep.other).clear();
        self.keep_set(|m| m.with.values_mut().for_each(|w| (w.at, w.sum) = (0, String::new())));
    }
    pub(crate) fn keep_unfriend(&self, id: &str) {
        held(&self.keep.boxes).drop_of(id);
        if held(&self.keep.mine).with.contains_key(id) {
            self.keep_set(|m| {
                m.with.remove(id);
            });
        }
    }

    pub(crate) fn keep_snapshot(&self) -> Value {
        let m = held(&self.keep.mine).clone();
        let kept: Vec<(String, u64, u64)> = held(&self.keep.boxes).all.iter().map(|(o, k)| (o.clone(), k.size(), k.at)).collect();
        let server = m.server().map(|c| hex(&c.id));
        let st = self.st();
        json!({
            "saved": m.saved, "friends": m.friends, "hold": m.hold,
            "second": (!m.secret.is_empty()).then(|| m.second.passkeys.iter().map(|p| json!({"id": p.id, "name": p.name})).collect::<Vec<_>>()),
            "with": m.with.iter().filter(|w| Some(w.0) != server.as_ref() && !w.1.over && w.1.at > 0).map(|w| json!({"id": w.0, "name": st.name_of(w.0), "at": w.1.at})).collect::<Vec<_>>(),
            "server": server.map(|s| json!({"at": m.with.get(&s).map_or(0, |w| w.at), "bad": *held(&self.keep.server_bad)})),
            "held": kept.iter().map(|k| json!({"id": k.0, "name": st.name_of(&k.0), "size": k.1, "at": k.2})).collect::<Vec<_>>(),
            "other": *held(&self.keep.other), "left": *held(&self.keep.left),
        })
    }

    // ---- making it ----

    /// Reads what is on the disk; only files that changed are sealed anew.
    fn pack_up(&self) -> Option<Pack> {
        self.flush_disk();
        let m = held(&self.keep.mine).clone();
        let keys = Keys::of(&m.key)?;
        let lock = keys.pieces(m.secret().as_ref());
        let (book, look, convs) = {
            let st = self.st();
            (carry::whole(&st.book), st.looks.me.clone(), st.chats.keys().cloned().collect::<Vec<_>>())
        };
        let me = seal::piece(&lock, json!({"key": hex(&self.key.to_bytes()), "book": book, "look": look, "keep": m.choices()}).to_string().as_bytes());
        let mut seen = held(&self.keep.seen);
        let by = hex(&blake3::hash(&lock).as_bytes()[..8]);
        if seen.0 != by {
            *seen = (by, HashMap::new());
        }
        let mut all: Vec<(String, PathBuf, u64, Option<SystemTime>)> = vec![];
        let mut add = |n: String, p: PathBuf| {
            if let Ok(d) = std::fs::metadata(&p) {
                all.push((n, p, d.len(), d.modified().ok()));
            }
        };
        for p in [&look.pic, &look.back].into_iter().filter(|p| !p.is_empty()) {
            add(format!("pic/{p}"), self.disk.dir.join(look::file(p)));
        }
        for c in convs {
            for e in std::fs::read_dir(self.disk.dir.join("chats").join(&c)).into_iter().flatten().flatten() {
                if let Some(n) = e.file_name().to_str().and_then(|n| n.strip_suffix(".json")).and_then(|n| n.parse::<u32>().ok()) {
                    add(format!("chat/{c}/{n}"), e.path());
                }
            }
        }
        // what was written last matters most when there is no room for all
        all.sort_by(|a, b| b.0.starts_with("pic/").cmp(&a.0.starts_with("pic/")).then(b.3.cmp(&a.3)).then(a.0.cmp(&b.0)));
        let mut files = vec![File { n: "me".into(), id: seal::name(&me), size: me.len() as u64 }];
        let (mut size, mut left) = (me.len() as u64, 0);
        for (n, p, len, at) in all {
            let was = seen.1.get(&n).filter(|s| s.0 == len && s.1 == at).map(|s| s.2.clone());
            let f = match was {
                Some(f) => f,
                None => {
                    let Some(b) = (self.disk.read)(&p) else { continue };
                    let b = seal::piece(&lock, &b);
                    let f = File { n: n.clone(), id: seal::name(&b), size: b.len() as u64 };
                    seen.1.insert(n, (len, at, f.clone()));
                    f
                }
            };
            if f.size > boxes::PIECE || size + f.size > ROOM || files.len() >= boxes::PIECES {
                left += 1;
                continue;
            }
            size += f.size;
            files.push(f);
        }
        *held(&self.keep.left) = left;
        let sum = blake3::hash(json!([files, m.key, m.second]).to_string().as_bytes()).to_hex().to_string();
        Some(Pack { sum, list: List { files, left, with: m.with.keys().cloned().collect() }, me, lock })
    }

    fn piece_of(&self, p: &Pack, id: &str) -> Option<Vec<u8>> {
        let f = p.list.files.iter().find(|f| f.id == id)?;
        let at = match f.n.split('/').collect::<Vec<_>>()[..] {
            ["me"] => return Some(p.me.clone()),
            ["pic", h] => look::file(h),
            ["chat", c, n] => format!("chats/{c}/{n}.json"),
            _ => return None,
        };
        let b = seal::piece(&p.lock, &(self.disk.read)(&self.disk.dir.join(at))?);
        // written to since the list was made: the next round has it
        (seal::name(&b) == id).then_some(b)
    }

    // ---- leaving it with others ----

    pub(crate) async fn keep_backed(self: Arc<Self>) {
        let mut wait = ROUND;
        loop {
            tokio::select! { _ = tokio::time::sleep(wait) => {}, _ = self.keep.wake.notified() => tokio::time::sleep(Duration::from_millis(300)).await, _ = self.over() => return }
            // a call needs the line for itself
            if self.st().call.is_none() {
                tokio::select! { all = self.keep_round() => wait = if all { ROUND } else { SOON }, _ = self.over() => return }
            }
        }
    }

    /// Brings everybody up to date who is here; false when a line broke or something was written meanwhile.
    pub async fn keep_round(self: &Arc<Self>) -> bool {
        let _turn = self.keep.turn.lock().await;
        let m = held(&self.keep.mine).clone();
        let here = |id: &String| { let st = self.st(); st.friend(id) && st.links.contains_key(id) };
        for id in m.with.iter().filter(|w| w.1.over).map(|w| w.0).filter(|w| here(w)) {
            if let Some(c) = self.keep_reach(self.places(id)).await {
                if boxes::take_away(&c).await.is_ok() {
                    held(&self.keep.mine).with.remove(id);
                }
                c.close(link::BYE, b"");
            }
        }
        if !m.saved || !(m.friends || m.server().is_some()) || !held(&self.keep.other).is_empty() {
            return true;
        }
        let e = self.clone();
        let Ok(Some(p)) = tokio::task::spawn_blocking(move || e.pack_up()).await else { return true };
        // the server first, then those who keep it already: they would know of another PC
        if let Some(c) = m.server() {
            let id = hex(&c.id);
            if m.with.get(&id).is_none_or(|w| w.sum != p.sum) {
                let to = { let st = self.st(); endpoint_of(&id).map(|e| link::ways(e, st.book.helpers, st.book.hide, &c.relay.iter().cloned().collect::<Vec<_>>(), &c.addrs.iter().map(|a| a.to_string()).collect::<Vec<_>>())) };
                let r = self.keep_leave(&id, to, &p, &hex(&c.secret)).await;
                *held(&self.keep.server_bad) = r.err().unwrap_or_default();
                self.changed();
            }
        }
        let mut again = false;
        if m.friends {
            let known: Vec<String> = m.with.iter().filter(|w| !w.1.over && here(w.0)).map(|w| w.0.clone()).collect();
            for id in known {
                if m.with[&id].sum != p.sum {
                    let r = self.keep_leave(&id, self.places(&id), &p, "").await;
                    again |= r.is_err_and(|e| !refused(&e));
                }
            }
            let friends: Vec<String> = { let st = self.st(); st.book.friends.iter().map(|f| f.id.clone()).filter(|f| st.friend(f) && st.links.contains_key(f)).collect() };
            for id in friends {
                let (full, has) = {
                    let m = held(&self.keep.mine);
                    let server = m.server().map(|c| hex(&c.id)).unwrap_or_default();
                    (m.with.iter().filter(|w| *w.0 != server && now().saturating_sub(w.1.at) < LONG).count() >= WITH, m.with.contains_key(&id))
                };
                let not = held(&self.keep.not).get(&id).is_some_and(|t| t.elapsed() < LATER);
                if full {
                    break;
                }
                if !has && !not && held(&self.keep.other).is_empty() {
                    match self.keep_leave(&id, self.places(&id), &p, "").await {
                        // only who said no is left alone for a while: a line that broke, or something written meanwhile, is over at once
                        Err(e) if refused(&e) => {
                            held(&self.keep.not).insert(id, Instant::now());
                        }
                        r => again |= r.is_err(),
                    }
                }
            }
        }
        let m = held(&self.keep.mine).clone();
        self.disk.save("keep.json", &m);
        !again
    }

    async fn keep_reach(&self, to: Option<iroh::EndpointAddr>) -> Option<Connection> {
        tokio::time::timeout(Duration::from_secs(20), self.ep.connect(to?, boxes::ALPN)).await.ok()?.ok()
    }

    async fn keep_leave(self: &Arc<Self>, id: &str, to: Option<iroh::EndpointAddr>, p: &Pack, pass: &str) -> Result<(), String> {
        if !held(&self.keep.other).is_empty() {
            return Err("other".into());
        }
        let (m, at) = (held(&self.keep.mine).clone(), now());
        let keys = Keys::of(&m.key).ok_or("key")?;
        let secret = m.secret();
        // sealed for what was packed: a choice made meanwhile has a round of its own
        if keys.pieces(secret.as_ref()) != p.lock {
            return Err("changed".into());
        }
        let head = Head::seal(&keys, at, secret.as_ref().map(|s| (s, &m.second)), &p.list);
        let mut parts: Vec<(String, u64)> = p.list.files.iter().map(|f| (f.id.clone(), f.size)).collect();
        parts.sort();
        parts.dedup();
        let conn = self.keep_reach(to).await.ok_or("away")?;
        let l = Load { pc: m.pc, mine: m.with.get(id).is_none_or(|w| w.at == 0), at, parts, head: look::b64(&head), pass: pass.into() };
        let r = tokio::time::timeout(Duration::from_secs(900), boxes::leave(&conn, &self.me, &keys.back, l, |id| self.piece_of(p, id))).await.unwrap_or(Err("slow".into()));
        conn.close(link::BYE, b"");
        match r {
            Ok(_) => {
                held(&self.keep.mine).with.insert(id.into(), With { at, sum: p.sum.clone(), over: false });
                self.changed();
                Ok(())
            }
            Err(why) => {
                if why == "other" {
                    let name = self.st().name_of(id);
                    *held(&self.keep.other) = if name.is_empty() { "?".into() } else { name };
                    self.changed();
                }
                Err(why)
            }
        }
    }

    // ---- keeping others' ----

    pub(crate) async fn visited(self: Arc<Self>, conn: Connection) {
        let peer = id_of(&conn.remote_id());
        let back = held(&self.keep.boxes).all.values().any(|k| k.back == peer);
        if !back && !self.st().friend(&peer) {
            conn.close(VarInt::from_u32(1), b"");
            return;
        }
        let name = self.st().book.name.clone();
        let may = |p: &str, _: &str| held(&self.keep.mine).hold && self.st().friend(p);
        tokio::select! { _ = boxes::serve(&conn, &self.keep.boxes, &name, may, || self.changed()) => {}, _ = conn.closed() => {}, _ = self.over() => {} }
        conn.close(link::BYE, b"");
    }

    /// A friend who is away may be at a new PC, with nothing but their key: they cannot know where we are, so we look for them.
    pub(crate) async fn keep_looking(self: Arc<Self>) {
        loop {
            tokio::select! { _ = tokio::time::sleep(Duration::from_secs(15)) => {}, _ = self.over() => return }
            let all: Vec<(String, String)> = held(&self.keep.boxes).all.iter().map(|(o, k)| (o.clone(), k.back.clone())).collect();
            for (owner, back) in all {
                let (due, relays, book) = {
                    let st = self.st();
                    let Some(f) = st.book.friends.iter().find(|f| f.id == owner && !f.blocked) else { continue };
                    let away = now().saturating_sub(f.seen) / 60_000;
                    // often on the first day, now and then for months
                    let wait = if away < 24 * 60 { 90 } else if away < 60 * 24 * 60 { 420 } else { 3600 };
                    (!st.links.contains_key(&owner) && held(&self.keep.looking).get(&back).is_none_or(|t| t.elapsed().as_secs() > wait), f.relay.clone(), (st.book.helpers, st.book.hide))
                };
                let Some(id) = endpoint_of(&back).filter(|_| due) else { continue };
                held(&self.keep.looking).insert(back.clone(), Instant::now());
                let e = self.clone();
                tokio::spawn(async move {
                    let to = link::ways(id, book.0, book.1, &relays.into_iter().collect::<Vec<_>>(), &[]);
                    if let Some(c) = e.keep_reach(Some(to)).await {
                        e.clone().visited(c).await;
                    }
                    held(&e.keep.looking).insert(back, Instant::now());
                });
            }
        }
    }
}

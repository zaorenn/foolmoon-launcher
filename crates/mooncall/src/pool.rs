//! The pool of a conversation: what its people put there for each other, files above all, but looks, widgets, links and notes
//! too. Every PC of the group keeps the list and tells the others what it knows, so it is there for someone who comes a week
//! later, whoever happens to be online. An entry is signed by who made it, so nobody can put words in another's mouth while
//! passing them on, and a file is taken from anyone who has it: its fingerprint says whether it is the right one.

use super::*;
use iroh::Signature;
use serde::{Deserialize, Serialize};

/// The most a pool holds, and the most of it from one person.
const MOST_ITEMS: usize = 500;
const MOST_EACH: usize = 200;
const MOST_GONE: usize = 1000;
/// A look or a widget as its code; a note, a link.
const CODE: usize = 64 * 1024;
/// How much of the list goes into one frame.
const CHUNK: usize = 120 * 1024;
/// Files that arrive at the same time.
const AT_ONCE: usize = 2;
const KINDS: &[&str] = &["file", "look", "widget", "link", "note"];

/// Who took an entry out: its maker, or the group's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Gone {
    pub by: String,
    pub at: u64,
    pub sign: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    /// The fingerprint of everything below, so the same entry cannot mean two things.
    pub id: String,
    pub by: String,
    pub at: u64,
    pub kind: String,
    pub name: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    #[serde(skip_serializing_if = "is_zero")]
    pub size: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub hash: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub code: String,
    pub sign: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gone: Option<Gone>,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// Where a file of the pool is on this PC, and that it is still the same one.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub path: String,
    pub size: u64,
    pub stamp: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pool {
    pub items: Vec<Item>,
    pub kept: HashMap<String, Kept>,
    /// Files the person here asked for and that are not here yet.
    pub wants: BTreeSet<String>,
    /// Entries up to this time have been looked at.
    pub seen: u64,
}

impl Pool {
    fn at(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }
    /// What this PC can hand out: here, and unchanged.
    fn has(&self, id: &str) -> Option<&Kept> {
        self.at(id).filter(|i| i.gone.is_none())?;
        self.kept.get(id).filter(|k| files::stamp(Path::new(&k.path)) == Some((k.size, k.stamp)))
    }
}

fn sum(i: &Item) -> String {
    let all = serde_json::to_vec(&(&i.by, i.at, &i.kind, &i.name, &i.about, i.size, &i.hash, &i.code)).unwrap_or_default();
    hex(&blake3::derive_key("FoolMoon MoonCall 2026 an entry of a pool", &all)[..16])
}

/// What is signed: the entry, in this conversation and no other, there or gone.
fn words(tag: &str, id: &str, gone: bool) -> Vec<u8> {
    format!("MoonCall pool\n{tag}\n{id}\n{}", if gone { "gone" } else { "here" }).into_bytes()
}

pub(crate) fn signed(by: &str, what: &[u8], sign: &str) -> bool {
    let (Some(key), Some(s)) = (endpoint_of(by), unhex::<64>(sign)) else { return false };
    key.verify(what, &Signature::from_bytes(&s)).is_ok()
}

/// An entry as it may be kept and shown, or None when something about it is wrong.
fn whole(tag: &str, i: &Item) -> bool {
    let tidy = |s: &str, max: usize| s.chars().count() <= max && wire::text(s) == s;
    let ok = KINDS.contains(&i.kind.as_str())
        && !i.name.is_empty()
        && tidy(&i.name, 160)
        && tidy(&i.about, 300)
        && match i.kind.as_str() {
            "file" => i.name == files::safe_name(&i.name) && i.code.is_empty() && i.size > 0 && i.size <= files::LARGEST && unhex::<32>(&i.hash).is_some(),
            "link" => i.size == 0 && i.hash.is_empty() && link_ok(&i.code),
            _ => i.size == 0 && i.hash.is_empty() && !i.code.is_empty() && i.code.len() <= CODE,
        };
    ok && i.gone.is_none() && sum(i) == i.id && signed(&i.by, &words(tag, &i.id, false), &i.sign)
}

pub fn link_ok(s: &str) -> bool {
    s.len() <= 2000 && (s.starts_with("https://") || s.starts_with("http://")) && s.len() > 10 && !s.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>'))
}

impl Engine {
    /// The conversation's name both sides sign: the group's id, or the two friends'.
    fn tag(&self, conv: &str) -> String {
        if conv.starts_with("g-") {
            conv.into()
        } else if self.me.as_str() < conv {
            format!("{}{conv}", self.me)
        } else {
            format!("{conv}{}", self.me)
        }
    }

    fn group_of(conv: &str) -> Option<String> {
        conv.starts_with("g-").then(|| conv.to_string())
    }

    fn sign(&self, what: &[u8]) -> String {
        hex(&self.key.sign(what).to_bytes())
    }

    /// Works on a conversation's pool; what changed is saved. Loaded when it is first needed.
    fn pool<R>(&self, conv: &str, f: impl FnOnce(&mut Pool) -> R) -> R {
        let mut all = self.pools.lock().unwrap_or_else(|e| e.into_inner());
        let p = all.entry(conv.into()).or_insert_with(|| if store::plain_id(conv) { self.disk.load(&format!("pools/{conv}.json")).unwrap_or_default() } else { Pool::default() });
        let was = p.clone();
        let r = f(p);
        if *p != was && store::plain_id(conv) {
            self.disk.save(&format!("pools/{conv}.json"), p);
        }
        r
    }

    fn pool_changed(&self, conv: &str) {
        self.tell(json!({"t": "pool", "conv": conv}));
    }

    /// Puts something into the pool. `what` is a path for a file, else the code, the address or the text.
    pub fn pool_add(self: &Arc<Self>, conv: &str, kind: &str, name: &str, about: &str, what: &str) -> Result<String, String> {
        if self.st().people(&self.me, conv).is_empty() && !conv.starts_with("g-") {
            return Err("nobody".into());
        }
        let mut i = Item { by: self.me.clone(), at: now(), kind: kind.into(), name: wire::text(name).chars().take(160).collect(), about: wire::text(about).chars().take(300).collect(), ..Default::default() };
        let mut kept = None;
        if kind == "file" {
            let p = Path::new(what);
            let (size, stamp) = files::stamp(p).ok_or("missing")?;
            if size == 0 {
                return Err("empty".into());
            }
            if size > files::LARGEST {
                return Err("large".into());
            }
            i.name = files::safe_name(p.file_name().and_then(|n| n.to_str()).unwrap_or("file"));
            i.size = size;
            let mut h = blake3::Hasher::new();
            h.update_reader(std::fs::File::open(p).map_err(|_| "missing")?).map_err(|_| "missing")?;
            i.hash = hex(h.finalize().as_bytes());
            kept = Some(Kept { path: what.into(), size, stamp });
        } else {
            i.code = if kind == "note" { wire::text(what) } else { what.trim().into() };
            if i.name.is_empty() {
                i.name = i.code.lines().next().unwrap_or_default().chars().take(80).collect();
            }
        }
        let tag = self.tag(conv);
        i.id = sum(&i);
        i.sign = self.sign(&words(&tag, &i.id, false));
        if !whole(&tag, &i) {
            return Err(if i.code.len() > CODE { "large" } else { "empty" }.into());
        }
        let id = i.id.clone();
        self.pool(conv, |p| {
            // the same file twice is one entry
            if kind == "file" && p.items.iter().any(|o| o.hash == i.hash && o.gone.is_none()) {
                return Err("already".to_string());
            }
            let live = p.items.iter().filter(|o| o.gone.is_none());
            if live.clone().count() >= MOST_ITEMS || live.filter(|o| o.by == i.by).count() >= MOST_EACH {
                return Err("many".into());
            }
            if let Some(k) = kept {
                p.kept.insert(i.id.clone(), k);
            }
            p.items.push(i.clone());
            Ok(())
        })?;
        self.pool_say(conv, vec![i]);
        self.pool_have(conv, None);
        self.pool_changed(conv);
        Ok(id)
    }

    /// Takes an entry out, one's own or, for the group's maker, anyone's. The files people have stay theirs.
    pub fn pool_remove(&self, conv: &str, id: &str) -> Result<(), String> {
        let owner = self.owner_of(conv);
        let sign = self.sign(&words(&self.tag(conv), id, true));
        let me = self.me.clone();
        let out = self.pool(conv, |p| {
            let i = p.items.iter_mut().find(|i| i.id == id && i.gone.is_none())?;
            if i.by != me && owner.as_ref() != Some(&me) {
                return None;
            }
            empty(i, Gone { by: me, at: now(), sign });
            let i = i.clone();
            p.kept.remove(id);
            p.wants.remove(id);
            Some(i)
        });
        let i = out.ok_or("owner")?;
        self.pool_say(conv, vec![i]);
        self.pool_changed(conv);
        Ok(())
    }

    fn owner_of(&self, conv: &str) -> Option<String> {
        self.st().book.rooms.iter().find(|r| r.group.id == conv).map(|r| r.group.owner.clone())
    }

    /// Everything looked at: nothing counts as new any more.
    pub fn pool_seen(&self, conv: &str) {
        self.pool(conv, |p| p.seen = p.items.iter().map(|i| i.at).max().unwrap_or(0).max(p.seen));
        self.changed();
    }

    pub(crate) fn pool_new(&self, conv: &str) -> (usize, usize) {
        let me = self.me.clone();
        self.pool(conv, |p| {
            let live = p.items.iter().filter(|i| i.gone.is_none());
            (live.clone().count(), live.filter(|i| i.at > p.seen && i.by != me).count())
        })
    }

    /// The pool as it is shown: newest first, with who can hand it out right now.
    pub fn pool_list(&self, conv: &str) -> Value {
        let (names, has, moving) = {
            let st = self.st();
            let people = st.people(&self.me, conv);
            let has: Vec<(String, String, HashSet<String>)> =
                people.iter().filter(|p| st.links.contains_key(*p)).map(|p| (p.clone(), st.name_of(p), st.have.get(p).and_then(|h| h.get(conv)).cloned().unwrap_or_default())).collect();
            let moving: HashMap<String, (u64, u64)> = st.moving.iter().filter(|(_, m)| m.pool.is_some() && m.part.is_some()).map(|((id, _), m)| (id.clone(), (m.at, m.size))).collect();
            let names: HashMap<String, (String, u16)> = st.book.rooms.iter().flat_map(|r| &r.group.members).map(|m| (m.id.clone(), (st.name_of(&m.id), m.hue))).chain(st.book.friends.iter().map(|f| (f.id.clone(), (st.name_of(&f.id), f.hue)))).chain([(self.me.clone(), (st.book.name.clone(), st.book.hue))]).collect();
            (names, has, moving)
        };
        let mine = self.owner_of(conv).as_deref() == Some(self.me.as_str());
        let mut out: Vec<Value> = self.pool(conv, |p| {
            p.items
                .iter()
                .filter(|i| i.gone.is_none())
                .map(|i| {
                    let (name, hue) = names.get(&i.by).cloned().unwrap_or_default();
                    let here = p.has(&i.id).map(|k| k.path.clone());
                    let go = moving.get(&i.id);
                    json!({
                        "id": i.id, "by": i.by, "who": name, "hue": hue, "at": i.at, "kind": i.kind, "name": i.name, "about": i.about, "size": i.size, "code": i.code,
                        "danger": i.kind == "file" && files::risky(&i.name), "mine": i.by == self.me, "canRemove": mine || i.by == self.me, "new": i.at > p.seen && i.by != self.me,
                        "path": here, "has": has.iter().filter(|h| h.2.contains(&i.id)).map(|h| h.1.clone()).collect::<Vec<_>>(),
                        "wanted": p.wants.contains(&i.id), "got": go.map(|g| g.0),
                    })
                })
                .collect()
        });
        out.sort_by_key(|v| std::cmp::Reverse(v["at"].as_u64()));
        json!(out)
    }

    /// Wants a file of the pool. It comes from whoever has it, now or when they are back.
    pub fn pool_take(self: &Arc<Self>, conv: &str, id: &str) -> Result<(), String> {
        self.pool(conv, |p| {
            let i = p.at(id).filter(|i| i.kind == "file" && i.gone.is_none()).ok_or("missing")?;
            if p.has(&i.id).is_some() {
                return Err("done".to_string());
            }
            p.wants.insert(id.into());
            Ok(())
        })?;
        self.pool_go();
        self.pool_changed(conv);
        Ok(())
    }

    /// Not wanted any more.
    pub fn pool_stop(self: &Arc<Self>, conv: &str, id: &str) {
        self.pool(conv, |p| p.wants.remove(id));
        let from: Vec<String> = self.st().moving.iter().filter(|((i, _), m)| i == id && m.pool.is_some() && m.part.is_some()).map(|((_, p), _)| p.clone()).collect();
        for p in from {
            self.file_end(&p, id);
            self.send(&p, Frame::Stop { id: id.into(), why: "stopped".into() });
        }
        if store::plain_id(id) {
            let _ = std::fs::remove_file(self.part(id));
        }
        self.pool_go();
        self.pool_changed(conv);
    }

    /// Starts what is wanted and somebody here has, a few at a time; the nearest one is asked first.
    pub(crate) fn pool_go(self: &Arc<Self>) {
        let convs: Vec<String> = {
            let st = self.st();
            st.book.friends.iter().map(|f| f.id.clone()).chain(st.book.rooms.iter().filter(|r| r.joined).map(|r| r.group.id.clone())).collect()
        };
        for conv in convs {
            let wants: Vec<(String, u64)> = self.pool(&conv, |p| p.wants.iter().filter_map(|w| p.at(w).map(|i| (i.id.clone(), i.size))).collect());
            for (id, size) in wants {
                let from = {
                    let st = self.st();
                    if st.moving.values().filter(|m| m.pool.is_some() && m.part.is_some()).count() >= AT_ONCE {
                        return;
                    }
                    if st.moving.iter().any(|((i, _), m)| *i == id && m.part.is_some()) {
                        continue;
                    }
                    let mut who: Vec<(u8, u64, String)> = st
                        .people(&self.me, &conv)
                        .into_iter()
                        .filter(|p| st.have.get(p).and_then(|h| h.get(&conv)).is_some_and(|h| h.contains(&id)))
                        .filter_map(|p| st.links.get(&p).map(|l| (match l.way { "home" => 0, "helped" => 2, _ => 1 }, l.ms, p)))
                        .filter(|w| w.0 < 2 || size <= files::LARGEST_HELPED)
                        .collect();
                    who.sort();
                    who.into_iter().next().map(|w| w.2)
                };
                if let Some(peer) = from {
                    self.pool_ask(&peer, &conv, &id, size);
                }
            }
        }
    }

    fn pool_ask(self: &Arc<Self>, peer: &str, conv: &str, id: &str, size: u64) {
        let part = self.part(id);
        let mut from = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if from > size {
            let _ = std::fs::remove_file(&part);
            from = 0;
        }
        let key = (id.to_string(), peer.to_string());
        self.st().moving.insert(key.clone(), Moving { peer: peer.into(), part: Some(part), at: from, size, stop: watch::channel(false).0, told: Instant::now(), pool: Some(conv.into()) });
        self.send(peer, Frame::Want { id: id.into(), group: Self::group_of(conv), from });
        // somebody who says they have it and then says nothing is not waited for
        let e = self.clone();
        tokio::spawn(async move {
            let mut last = from;
            loop {
                tokio::select! { _ = tokio::time::sleep(Duration::from_secs(20)) => {}, _ = e.over() => return }
                let at = e.st().moving.get(&key).map(|m| m.at);
                match at {
                    None => return,
                    Some(at) if at == last => {
                        e.file_end(&key.1, &key.0);
                        e.pool_not(&key.1, &key.0);
                        return;
                    }
                    Some(at) => last = at,
                }
            }
        });
    }

    /// This one does not have it after all: the next one is asked.
    pub(crate) fn pool_not(self: &Arc<Self>, peer: &str, id: &str) {
        let convs: Vec<String> = {
            let mut st = self.st();
            st.have.get_mut(peer).map(|h| h.iter_mut().filter_map(|(c, h)| h.remove(id).then(|| c.clone())).collect()).unwrap_or_default()
        };
        self.pool_go();
        for c in convs {
            self.pool_changed(&c);
        }
    }

    /// Somebody of the conversation wants a file this PC has.
    pub(crate) fn pool_asked(self: &Arc<Self>, peer: &str, id: String, group: Option<String>, from: u64) {
        let Some(conv) = self.st().conv(&self.me, peer, group.as_deref()) else { return };
        let k = self.pool(&conv, |p| p.has(&id).cloned());
        match k {
            Some(k) if from <= k.size => self.serve(peer, id, PathBuf::from(k.path), k.size, from, Some(conv)),
            _ => {
                self.send(peer, Frame::Stop { id, why: "missing".into() });
            }
        }
    }

    /// A file of the pool is all here: it gets its name when it is the one that was signed.
    pub(crate) fn pool_done(self: &Arc<Self>, peer: &str, conv: &str, id: &str, part: &Path, r: Result<blake3::Hash, String>) {
        let i = self.pool(conv, |p| p.at(id).cloned());
        let room = self.st().book.rooms.iter().find(|r| r.group.id == conv).map(|r| r.group.name.clone());
        let done = match (r, i) {
            (Ok(h), Some(i)) if hex(h.as_bytes()) == i.hash => {
                let dir = room.as_deref().map(|r| self.downloads.join(files::safe_name(r))).unwrap_or_else(|| self.downloads.clone());
                let _ = std::fs::create_dir_all(&dir);
                let to = files::free_name(&dir, &i.name);
                files::from_outside(part);
                std::fs::rename(part, &to).ok().and_then(|()| files::stamp(&to)).map(|(size, stamp)| (i.name, to, Kept { path: String::new(), size, stamp }))
            }
            (Ok(_), _) => {
                let _ = std::fs::remove_file(part);
                None
            }
            (Err(why), _) => {
                if why == "disk" {
                    self.pool(conv, |p| p.wants.remove(id));
                    self.tell(json!({"t": "pool-bad", "conv": conv, "why": "disk"}));
                }
                None
            }
        };
        match done {
            Some((name, to, mut k)) => {
                k.path = to.to_string_lossy().into_owned();
                self.pool(conv, |p| {
                    p.wants.remove(id);
                    p.kept.insert(id.into(), k);
                });
                self.pool_have(conv, None);
                self.tell(json!({"t": "file", "conv": conv, "id": id, "name": name, "path": to, "from": peer}));
                self.pool_go();
            }
            // what broke off goes on from the next one who has it
            None => self.pool_not(peer, id),
        }
        self.pool_changed(conv);
    }

    // ---- telling and hearing ----

    fn pool_say(&self, conv: &str, items: Vec<Item>) {
        let people = self.st().people(&self.me, conv);
        for p in people {
            self.pool_send(&p, conv, &items);
        }
    }

    fn pool_send(&self, peer: &str, conv: &str, items: &[Item]) {
        let (mut part, mut n) = (vec![], 0);
        for i in items {
            let len = i.code.len() + 700;
            if n + len > CHUNK && !part.is_empty() {
                self.send(peer, Frame::Pool { group: Self::group_of(conv), items: std::mem::take(&mut part) });
                n = 0;
            }
            n += len;
            part.push(i.clone());
        }
        if !part.is_empty() {
            self.send(peer, Frame::Pool { group: Self::group_of(conv), items: part });
        }
    }

    /// Tells what files this PC can hand out: one person who just came, or everybody.
    fn pool_have(&self, conv: &str, only: Option<&str>) {
        let ids: Vec<String> = self.pool(conv, |p| p.kept.keys().filter(|id| p.has(id).is_some()).cloned().collect());
        let people = match only {
            Some(p) => vec![p.to_string()],
            None => self.st().people(&self.me, conv),
        };
        for p in people {
            self.send(&p, Frame::Have { group: Self::group_of(conv), ids: ids.clone() });
        }
    }

    /// Someone came online. They hear everything this PC knows of each pool they share.
    pub(crate) fn pool_arrived(self: &Arc<Self>, peer: &str) {
        let convs = self.st().convs_with(&self.me, peer);
        for c in convs {
            let items = self.pool(&c, |p| p.items.clone());
            self.pool_send(peer, &c, &items);
            if !items.is_empty() {
                self.pool_have(&c, Some(peer));
            }
        }
    }

    pub(crate) fn pool_heard(self: &Arc<Self>, peer: &str, group: Option<String>, items: Vec<Item>) {
        let Some(conv) = self.st().conv(&self.me, peer, group.as_deref()) else { return };
        let tag = self.tag(&conv);
        let (people, owner) = {
            let st = self.st();
            let mut people = st.people(&self.me, &conv);
            people.push(self.me.clone());
            (people, st.book.rooms.iter().find(|r| r.group.id == conv).map(|r| r.group.owner.clone()))
        };
        // checked before the pool is held: signatures take a moment
        let good: Vec<Item> = items
            .into_iter()
            .take(MOST_ITEMS + MOST_GONE)
            .filter_map(|mut i| match i.gone.take() {
                Some(g) => {
                    let ok = store::plain_id(&i.id) && signed(&g.by, &words(&tag, &i.id, true), &g.sign);
                    empty(&mut i, g);
                    ok.then_some(i)
                }
                None => (people.contains(&i.by) && whole(&tag, &i)).then_some(i),
            })
            .collect();
        let may = |g: &Gone, by: &str| g.by == by || owner.as_deref() == Some(g.by.as_str());
        let me = self.me.clone();
        let (new, dropped) = self.pool(&conv, |p| {
            let (mut new, mut dropped) = (vec![], vec![]);
            for mut i in good {
                // a clock that runs ahead does not stay on top for ever
                let old = p.items.iter().position(|o| o.id == i.id);
                match (old, &i.gone) {
                    (Some(o), Some(g)) if p.items[o].gone.is_none() && may(g, &p.items[o].by) => {
                        i.by = p.items[o].by.clone();
                        p.kept.remove(&i.id);
                        p.wants.remove(&i.id);
                        dropped.push(i.clone());
                        p.items[o] = i;
                    }
                    (None, Some(_)) if p.items.iter().filter(|o| o.gone.is_some()).count() < MOST_GONE => {
                        dropped.push(i.clone());
                        p.items.push(i);
                    }
                    (Some(o), None) if p.items[o].gone.as_ref().is_some_and(|g| !may(g, &i.by)) => {
                        new.push(i.clone());
                        p.items[o] = i;
                    }
                    (None, None) => {
                        let live = p.items.iter().filter(|o| o.gone.is_none());
                        if live.clone().count() < MOST_ITEMS && live.filter(|o| o.by == i.by).count() < MOST_EACH {
                            new.push(i.clone());
                            p.items.push(i);
                        }
                    }
                    _ => {}
                }
            }
            (new, dropped)
        });
        for i in &dropped {
            let from: Vec<String> = self.st().moving.iter().filter(|((id, _), m)| *id == i.id && m.pool.is_some()).map(|((_, p), _)| p.clone()).collect();
            for p in from {
                self.file_end(&p, &i.id);
            }
        }
        if new.is_empty() && dropped.is_empty() {
            return;
        }
        // news travels on to those who are not connected to who made it
        let on: Vec<Item> = new.iter().chain(&dropped).cloned().collect();
        let others = self.st().people(&self.me, &conv);
        for p in others.iter().filter(|p| *p != peer) {
            self.pool_send(p, &conv, &on);
        }
        // one card for what somebody has just put there, none for a list that is caught up with
        let t = now();
        if let Some(i) = new.iter().rfind(|i| i.by != me && t.abs_diff(i.at) < 10 * 60 * 1000) {
            let (name, room, muted) = {
                let st = self.st();
                (st.name_of(&i.by), st.book.rooms.iter().find(|r| r.group.id == conv).map(|r| r.group.name.clone()), st.muted(&conv))
            };
            self.tell(json!({"t": "pool-new", "conv": conv, "name": name, "room": room, "muted": muted, "item": i.name, "kind": i.kind, "n": new.len()}));
        }
        self.pool_changed(&conv);
        self.changed();
        self.pool_go();
    }

    pub(crate) fn pool_has(self: &Arc<Self>, peer: &str, group: Option<String>, ids: Vec<String>) {
        let conv = {
            let mut st = self.st();
            let Some(conv) = st.conv(&self.me, peer, group.as_deref()) else { return };
            let ids: HashSet<String> = ids.into_iter().filter(|i| store::plain_id(i)).take(MOST_ITEMS).collect();
            st.have.entry(peer.into()).or_default().insert(conv.clone(), ids);
            conv
        };
        self.pool_go();
        self.pool_changed(&conv);
    }

    pub(crate) fn pool_forget(&self, conv: &str) {
        self.pools.lock().unwrap_or_else(|e| e.into_inner()).remove(conv);
        if store::plain_id(conv) {
            let _ = std::fs::remove_file(self.disk.dir.join("pools").join(format!("{conv}.json")));
        }
    }
}

/// What is left of an entry that was taken out: that it was there, and whose it was.
fn empty(i: &mut Item, g: Gone) {
    *i = Item { id: std::mem::take(&mut i.id), by: std::mem::take(&mut i.by), gone: Some(g), ..Default::default() };
}

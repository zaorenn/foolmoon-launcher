//! Back on a PC that knows nothing, with the personal key alone. This PC waits under the name the key gives; friends who keep the
//! backup look for that name by themselves, and somebody's invite code (or a server's code) leads to them at once. What they hand
//! over is checked and opened here.

use crate::boxes::{self, hear, raw, say, Answer, Ask};
use crate::keep::Mine;
use crate::look::{b64, fine, unb64, Look};
use crate::seal::{self, Head, Keys, List, Proof};
use crate::store::{plain_id, Book, Disk, Helpers, Message};
use crate::{carry, code::Code, endpoint, endpoint_of, hex, id_of, link, look, now, relay_mode, wire, Sink};
use iroh::endpoint::{Connection, RecvStream, SendStream};
use iroh::Endpoint;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::{watch, Notify};

const WAIT: Duration = Duration::from_secs(30);

/// Somebody who has it.
struct Found {
    name: String,
    head: Head,
    way: tokio::sync::Mutex<(SendStream, RecvStream)>,
    conn: Connection,
}

pub struct Back {
    key: String,
    keys: Keys,
    helpers: Helpers,
    ep: Endpoint,
    sink: Sink,
    found: Mutex<BTreeMap<String, Arc<Found>>>,
    codes: Mutex<Vec<Code>>,
    wake: Notify,
    over: watch::Sender<bool>,
}

/// Everything, opened and checked, ready to be put on the disk.
pub struct Restored {
    key: String,
    second: Option<([u8; 32], seal::Second)>,
    me: Value,
    list: List,
    files: Vec<(String, Vec<u8>)>,
}

fn held<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl Back {
    /// `own`: the helper server's address when it is one's own.
    pub async fn start(key: &str, helpers: Helpers, own: &str, sink: Sink) -> Result<Arc<Back>, String> {
        let keys = Keys::of(key).ok_or("key")?;
        let ep = endpoint(keys.back.clone(), vec![boxes::ALPN.to_vec()], relay_mode(&Book { helpers, own: own.into(), ..Default::default() }), false).bind().await.map_err(|e| e.to_string())?;
        let b = Arc::new(Back { key: key.trim().into(), keys, helpers, ep, sink, found: Default::default(), codes: Default::default(), wake: Notify::new(), over: watch::channel(false).0 });
        tokio::spawn(b.clone().accept());
        tokio::spawn(b.clone().dial());
        Ok(b)
    }
    pub async fn stop(&self) {
        let _ = self.over.send(true);
        let _ = tokio::time::timeout(Duration::from_secs(3), self.ep.close()).await;
    }
    async fn over(&self) {
        let _ = self.over.subscribe().wait_for(|o| *o).await;
    }

    /// Where to look: the code of a friend who keeps it, or of a server.
    pub fn code(&self, text: &str) -> Result<(), String> {
        let c = Code::read(text).filter(|c| endpoint_of(&hex(&c.id)).is_some()).ok_or("code")?;
        let mut all = held(&self.codes);
        all.retain(|o| o.id != c.id);
        if all.len() >= 10 {
            return Err("many".into());
        }
        all.push(c);
        drop(all);
        self.wake.notify_one();
        Ok(())
    }

    /// Who has it, the newest first.
    pub fn snapshot(&self) -> Value {
        let f = held(&self.found);
        let mut all: Vec<&Arc<Found>> = f.values().collect();
        all.sort_by_key(|f| std::cmp::Reverse(f.head.at));
        json!({
            "found": all.iter().map(|f| json!({"name": f.name, "at": f.head.at})).collect::<Vec<_>>(),
            "second": all.first().and_then(|f| f.head.second.as_ref()).map(|s| s.passkeys.iter().map(|p| json!({"id": p.id, "name": p.name})).collect::<Vec<_>>()),
            "codes": held(&self.codes).len(),
        })
    }

    async fn accept(self: Arc<Self>) {
        let room = Arc::new(tokio::sync::Semaphore::new(16));
        loop {
            let inc = tokio::select! { i = self.ep.accept() => i, _ = self.over() => return };
            let Some(inc) = inc else { return };
            let Ok(place) = room.clone().try_acquire_owned() else {
                inc.refuse();
                continue;
            };
            let b = self.clone();
            tokio::spawn(async move {
                if let Ok(c) = inc.accept() {
                    if let Ok(Ok(c)) = tokio::time::timeout(WAIT, c).await {
                        b.meet(c).await;
                    }
                }
                drop(place);
            });
        }
    }

    async fn dial(self: Arc<Self>) {
        loop {
            let to: Vec<Code> = { let f = held(&self.found); held(&self.codes).iter().filter(|c| !f.contains_key(&hex(&c.id))).cloned().collect() };
            for c in to {
                let Some(id) = endpoint_of(&hex(&c.id)) else { continue };
                let to = link::ways(id, self.helpers, false, &c.relay.into_iter().collect::<Vec<_>>(), &c.addrs.iter().map(|a| a.to_string()).collect::<Vec<_>>());
                let b = self.clone();
                tokio::spawn(async move {
                    if let Ok(Ok(c)) = tokio::time::timeout(WAIT, b.ep.connect(to, boxes::ALPN)).await {
                        b.meet(c).await;
                    }
                });
            }
            tokio::select! { _ = tokio::time::sleep(WAIT) => {}, _ = self.wake.notified() => {}, _ = self.over() => return }
        }
    }

    /// Whoever it is, they have it or they do not: only what the key opens counts.
    async fn meet(&self, conn: Connection) {
        let who = id_of(&conn.remote_id());
        let ask = async {
            let (mut tx, mut rx) = conn.open_bi().await.ok()?;
            say(&mut tx, &Ask::Get).await.ok()?;
            let Ok(Answer::Box { name, head }) = hear(&mut rx, WAIT).await else { return None };
            let head = Head::open(&self.keys, &unb64(&head)?)?;
            Some(Found { name: wire::name(&name), head, way: tokio::sync::Mutex::new((tx, rx)), conn: conn.clone() })
        };
        let Some(f) = ask.await else {
            conn.close(link::BYE, b"");
            return;
        };
        held(&self.found).insert(who.clone(), Arc::new(f));
        (self.sink)(json!({"t": "back"}));
        tokio::select! { _ = conn.closed() => {}, _ = self.over() => {} }
        {
            let mut f = held(&self.found);
            if f.get(&who).is_some_and(|f| f.conn.stable_id() == conn.stable_id()) {
                f.remove(&who);
            }
        }
        (self.sink)(json!({"t": "back"}));
    }

    async fn piece(from: &Found, id: &str) -> Result<Vec<u8>, String> {
        let mut w = from.way.lock().await;
        let (tx, rx) = &mut *w;
        say(tx, &Ask::Piece { id: id.into() }).await?;
        match hear(rx, WAIT).await? {
            Answer::Piece { size } if size <= boxes::PIECE => raw(rx, size).await.and_then(|b| if seal::name(&b) == id { Ok(b) } else { Err("bad".into()) }),
            _ => Err("nothing".into()),
        }
    }

    /// Fetches the newest one. When whoever has it goes away in between, the others are asked for what is missing.
    pub async fn fetch(&self, proof: &Proof) -> Result<Restored, String> {
        let mut from: Vec<Arc<Found>> = held(&self.found).values().cloned().collect();
        from.sort_by_key(|f| std::cmp::Reverse(f.head.at));
        let head = from.first().ok_or("nobody")?.head.clone();
        let second = match &head.second {
            Some(s) => Some((s.open(proof).ok_or("second")?, s.clone())),
            None => None,
        };
        let lock = second.as_ref().map(|s| s.0);
        let list = head.list(&self.keys, lock.as_ref()).ok_or("bad")?;
        let lock = self.keys.pieces(lock.as_ref());
        let (of, mut files) = (list.files.len(), vec![]);
        for (i, f) in list.files.iter().enumerate() {
            let mut got = None;
            for w in &from {
                if let Ok(b) = Self::piece(w, &f.id).await {
                    got = Some(b);
                    break;
                }
            }
            files.push((f.n.clone(), seal::open_piece(&lock, &got.ok_or("gone")?).ok_or("bad")?));
            (self.sink)(json!({"t": "back-at", "n": i + 1, "of": of}));
        }
        let me = files.iter().find(|f| f.0 == "me").and_then(|f| serde_json::from_slice(&f.1).ok()).ok_or("bad")?;
        Ok(Restored { key: self.key.clone(), second, me, list, files })
    }
}

impl Restored {
    /// Puts it on this disk, with the engine at rest. What was here is kept beside it under another name. The key of who one is
    /// goes last: until then nothing has happened. Returns how many messages came back.
    pub fn put(self, disk: &Disk) -> Result<usize, String> {
        let bad = || "bad".to_string();
        let key = self.me["key"].as_str().filter(|k| crate::unhex::<32>(k).is_some()).ok_or_else(bad)?;
        let book: Book = serde_json::from_value(self.me["book"].clone()).map_err(|_| bad())?;
        let mut look: Look = look::tidy(serde_json::from_value(self.me["look"].clone()).unwrap_or_default());
        let mut pages: Vec<(String, Vec<Message>)> = vec![];
        let mut pics = vec![];
        for (n, b) in &self.files {
            match n.split('/').collect::<Vec<_>>()[..] {
                ["chat", c, n] if plain_id(c) && n.parse::<u32>().is_ok_and(|x| x.to_string() == n) => pages.push((format!("chats/{c}/{n}.json"), serde_json::from_slice(b).map_err(|_| bad())?)),
                ["pic", h] => {
                    if let Some(b) = serde_json::from_slice::<String>(b).ok().and_then(|s| unb64(&s)).filter(|b| fine(b) && look::hash(b) == h) {
                        pics.push((h.to_string(), b));
                    }
                }
                _ => {}
            }
        }
        let save = |n: &str, v: &Value| if disk.save(n, v) { Ok(()) } else { Err("disk".to_string()) };
        const OWN: [&str; 4] = ["key", "book", "looks", "keep"];
        for f in OWN {
            if let Some(v) = disk.load::<Value>(&format!("{f}.json")) {
                save(&format!("{f}.old.json"), &v)?;
            }
        }
        let (chats, old) = (disk.dir.join("chats"), disk.dir.join(format!("chats.old-{}", now())));
        if chats.exists() {
            std::fs::rename(&chats, &old).map_err(|_| "disk")?;
        }
        let mut all = || -> Result<usize, String> {
            for id in [&mut look.pic, &mut look.back] {
                if !id.is_empty() && !pics.iter().any(|p| p.0 == *id && disk.save(&look::file(id), &b64(&p.1))) {
                    id.clear();
                }
            }
            let mut n = 0;
            for (at, p) in &pages {
                n += p.len();
                save(at, &json!(p))?;
            }
            save("looks.json", &json!({"me": look, "friends": {}}))?;
            save("book.json", &carry::whole(&book))?;
            save("keep.json", &json!(Mine::back(&self.key, self.second.clone(), &self.me["keep"], &self.list.with)))?;
            save("key.json", &json!(key))?;
            Ok(n)
        };
        let done = all();
        if done.is_err() {
            // as it was before
            for f in OWN {
                match disk.load::<Value>(&format!("{f}.old.json")) {
                    Some(v) => _ = disk.save(&format!("{f}.json"), &v),
                    None => _ = std::fs::remove_file(disk.dir.join(format!("{f}.json"))),
                }
            }
            if old.exists() {
                let _ = std::fs::rename(&chats, disk.dir.join(format!("chats.half-{}", now())));
                let _ = std::fs::rename(&old, &chats);
            }
        }
        done
    }
}

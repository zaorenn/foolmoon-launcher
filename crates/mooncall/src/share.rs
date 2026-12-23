//! A file on its way: asked for by the receiver, sent by the sender, followed by both.

use super::*;
use iroh::endpoint::RecvStream;
use store::{Message, Way};

impl Engine {
    fn file_msg(&self, peer: &str, id: &str) -> Option<(String, Message)> {
        let mut st = self.st();
        for c in st.convs_with(&self.me, peer) {
            if let Some(m) = st.chats.get_mut(&c).and_then(|c| c.find(&self.disk, id)) {
                return Some((c, m));
            }
        }
        None
    }

    pub(crate) fn part(&self, id: &str) -> PathBuf {
        // named by the message, so it is found again; the real name comes at the end
        self.downloads.join(format!("{id}.moonpart"))
    }

    /// The receiver said yes (or yes again, to one that broke off).
    pub fn take(&self, conv: &str, id: &str) -> Result<(), String> {
        let (m, helped) = {
            let mut st = self.st();
            let m = st.chats.get_mut(conv).and_then(|c| c.find(&self.disk, id)).ok_or("missing")?;
            let helped = st.links.get(&m.from).is_some_and(|l| l.way == "helped");
            (m, helped)
        };
        let f = m.file.as_ref().ok_or("missing")?;
        if m.from.is_empty() || f.way == Way::Done {
            return Err("done".into());
        }
        if f.size == 0 || f.size > files::LARGEST {
            return Err("large".into());
        }
        if helped && f.size > files::LARGEST_HELPED {
            return Err("helped".into());
        }
        self.edit(conv, id, |m| {
            if let Some(f) = &mut m.file {
                f.way = Way::Asked;
            }
        });
        self.file_ask(&m.from, id, f.size);
        Ok(())
    }

    /// Files that wait for something: offered by a friend, on their way, broken off or paused, and those that came in within a day.
    /// Newest first. What is told of them is enough to list and to steer them.
    pub fn transfers(&self, since: u64) -> Vec<Value> {
        let (st, day) = (self.st(), now().saturating_sub(86_400_000));
        let mut out: Vec<(u64, Value)> = Vec::new();
        for (conv, chat) in &st.chats {
            for m in chat.recent().filter(|m| !m.gone && m.at >= since) {
                let Some(f) = &m.file else { continue };
                let moves: Vec<_> = st.moving.iter().filter(|((id, _), _)| *id == m.id).map(|(_, x)| x.at).collect();
                let mine = m.from.is_empty();
                let shown = if mine { !moves.is_empty() } else { !moves.is_empty() || matches!(f.way, Way::Offered | Way::Asked | Way::Stopped | Way::Failed) || (f.way == Way::Done && m.at >= day) };
                if !shown {
                    continue;
                }
                // to several at once: as far as the one who has the least
                let at = moves.iter().copied().min().unwrap_or(if f.way == Way::Done { f.size } else { 0 });
                let who = if mine { m.to.iter().find(|t| st.moving.contains_key(&(m.id.clone(), (*t).clone()))).cloned().unwrap_or_default() } else { m.from.clone() };
                out.push((m.at, json!({"id": m.id, "conv": conv, "name": f.name, "size": f.size, "at": at, "way": f.way, "danger": f.danger, "out": mine, "moves": !moves.is_empty(), "who": st.name_of(&who), "path": f.path, "when": m.at})));
            }
        }
        out.sort_by_key(|x| std::cmp::Reverse(x.0));
        out.truncate(40);
        out.into_iter().map(|x| x.1).collect()
    }

    fn file_ask(&self, peer: &str, id: &str, size: u64) {
        let part = self.part(id);
        let mut from = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
        if from > size {
            let _ = std::fs::remove_file(&part);
            from = 0;
        }
        {
            let mut st = self.st();
            if !st.links.contains_key(peer) || st.moving.contains_key(&(id.into(), peer.into())) {
                return;
            }
            let m = Moving { peer: peer.into(), part: Some(part), at: from, size, stop: watch::channel(false).0, told: Instant::now(), pool: None };
            st.moving.insert((id.into(), peer.into()), m);
        }
        self.send(peer, Frame::Take { id: id.into(), from });
        self.changed();
    }

    /// Whatever this PC said yes to goes on when the sender is back.
    pub(crate) fn files_resume(&self, peer: &str) {
        let ask: Vec<(String, u64)> = {
            let st = self.st();
            st.convs_with(&self.me, peer)
                .iter()
                .filter_map(|c| st.chats.get(c))
                .flat_map(|c| c.recent())
                .filter(|m| m.from == peer && !m.gone)
                .filter_map(|m| m.file.as_ref().filter(|f| f.way == Way::Asked).map(|f| (m.id.clone(), f.size)))
                .collect()
        };
        for (id, size) in ask {
            self.file_ask(peer, &id, size);
        }
    }

    pub(crate) fn files_lost(&self, peer: &str) {
        self.st().moving.retain(|_, m| {
            if m.peer == peer {
                let _ = m.stop.send(true);
            }
            m.peer != peer
        });
    }

    /// The other side wants it: this PC offered it to them, and it is still the same file.
    pub(crate) fn file_asked(self: &Arc<Self>, peer: &str, id: String, from: u64) {
        let Some((_, m)) = self.file_msg(peer, &id) else { return };
        let offered = m.from.is_empty() && !m.gone && m.to.iter().any(|t| t == peer);
        let Some(f) = m.file.filter(|_| offered) else { return };
        let path = PathBuf::from(f.path.clone().unwrap_or_default());
        if files::stamp(&path) != Some((f.size, f.stamp.unwrap_or(0))) || from > f.size {
            self.send(peer, Frame::Stop { id, why: "missing".into() });
            return;
        }
        self.serve(peer, id, path, f.size, from, None);
    }

    /// Sends a file of this PC to someone who may have it.
    pub(crate) fn serve(self: &Arc<Self>, peer: &str, id: String, path: PathBuf, size: u64, from: u64, pool: Option<String>) {
        let (conn, stop) = {
            let mut st = self.st();
            let Some(conn) = st.links.get(peer).map(|l| l.conn.clone()) else { return };
            let stop = watch::channel(false).0;
            let quit = stop.subscribe();
            if let Some(old) = st.moving.insert((id.clone(), peer.into()), Moving { peer: peer.into(), part: None, at: from, size, stop, told: Instant::now(), pool }) {
                let _ = old.stop.send(true);
            }
            (conn, quit)
        };
        let (e, peer) = (self.clone(), peer.to_string());
        tokio::spawn(async move {
            let mut quit = stop;
            let sent = async {
                let mut out = conn.open_uni().await.map_err(|_| "stopped".to_string())?;
                // calls and messages first
                let _ = out.set_priority(-1);
                let head = serde_json::to_vec(&json!({"id": id, "from": from})).unwrap_or_default();
                out.write_all(&(head.len() as u32).to_le_bytes()).await.map_err(|_| "stopped")?;
                out.write_all(&head).await.map_err(|_| "stopped")?;
                files::send(&path, size, from, &mut out, |at| e.file_moved(&id, &peer, at)).await
            };
            let r = tokio::select! { r = sent => r, _ = quit.wait_for(|q| *q) => return };
            e.st().moving.remove(&(id.clone(), peer.clone()));
            if let Err(why) = r {
                e.send(&peer, Frame::Stop { id, why });
            }
            e.changed();
        });
        self.changed();
    }

    fn file_moved(&self, id: &str, peer: &str, at: u64) {
        let told = {
            let mut st = self.st();
            let Some(m) = st.moving.get_mut(&(id.into(), peer.into())) else { return };
            m.at = at;
            // a few times a second is enough for a bar
            let due = at == m.size || m.told.elapsed() > Duration::from_millis(200);
            if due {
                m.told = Instant::now();
            }
            due.then_some(m.size)
        };
        if let Some(size) = told {
            self.tell(json!({"t": "moved", "id": id, "peer": peer, "at": at, "size": size}));
        }
    }

    /// A stream with a file in it. Only one this PC asked this friend for.
    pub(crate) async fn file_in(self: Arc<Self>, peer: String, mut s: RecvStream) {
        let head = tokio::time::timeout(Duration::from_secs(10), async {
            let mut n = [0; 4];
            s.read_exact(&mut n).await.ok()?;
            let n = u32::from_le_bytes(n) as usize;
            if n > 300 {
                return None;
            }
            let mut b = vec![0; n];
            s.read_exact(&mut b).await.ok()?;
            let v: Value = serde_json::from_slice(&b).ok()?;
            Some((v["id"].as_str()?.to_string(), v["from"].as_u64()?))
        })
        .await;
        let Ok(Some((id, from))) = head else {
            let _ = s.stop(VarInt::from_u32(1));
            return;
        };
        let key = (id.clone(), peer.clone());
        let wanted = {
            let st = self.st();
            st.moving.get(&key).and_then(|m| Some((m.part.clone()?, m.size, m.at, m.stop.subscribe(), m.pool.clone())))
        };
        let Some((part, size, at, mut quit, pool)) = wanted.filter(|w| w.2 == from) else {
            let _ = s.stop(VarInt::from_u32(1));
            return;
        };
        let _ = std::fs::create_dir_all(&self.downloads);
        let r = tokio::select! {
            r = files::take(&part, size, at, &mut s, |n| self.file_moved(&id, &peer, n)) => r,
            _ = quit.wait_for(|q| *q) => { let _ = s.stop(VarInt::from_u32(1)); return }
        };
        self.st().moving.remove(&key);
        if let Some(conv) = pool {
            self.pool_done(&peer, &conv, &id, &part, r);
            return;
        }
        let Some((conv, m)) = self.file_msg(&peer, &id) else { return };
        let name = m.file.map(|f| f.name).unwrap_or_else(|| "file".into());
        let done = r.and_then(|_| {
            let to = files::free_name(&self.downloads, &name);
            // marked before it has its name, so it never stands there unmarked
            files::from_outside(&part);
            std::fs::rename(&part, &to).map_err(|_| "disk".to_string())?;
            Ok(to)
        });
        match done {
            Ok(to) => {
                self.edit(&conv, &id, |m| {
                    if let Some(f) = &mut m.file {
                        (f.way, f.path) = (Way::Done, Some(to.to_string_lossy().into_owned()));
                    }
                });
                self.send(&peer, Frame::Stop { id: id.clone(), why: "done".into() });
                self.tell(json!({"t": "file", "conv": conv, "id": id, "name": name, "path": to, "from": peer}));
            }
            Err(why) => {
                // a broken connection goes on by itself; anything else is for the person to see
                if why != "stopped" {
                    self.edit(&conv, &id, |m| {
                        if let Some(f) = &mut m.file {
                            f.way = Way::Failed;
                        }
                    });
                    self.send(&peer, Frame::Stop { id, why });
                }
            }
        }
        self.changed();
    }

    /// Ends what is moving for this message with this person, on this side.
    pub(crate) fn file_end(&self, peer: &str, id: &str) -> bool {
        let m = self.st().moving.remove(&(id.into(), peer.into()));
        if let Some(m) = &m {
            let _ = m.stop.send(true);
        }
        m.is_some()
    }

    /// The person here stops a file, or refuses one.
    pub fn file_cancel(&self, conv: &str, id: &str) {
        let m = {
            let mut st = self.st();
            st.chats.get_mut(conv).and_then(|c| c.find(&self.disk, id))
        };
        let Some(m) = m else { return };
        if m.from.is_empty() {
            for p in &m.to {
                if self.file_end(p, id) {
                    self.send(p, Frame::Stop { id: id.into(), why: "stopped".into() });
                }
            }
        } else {
            let moving = self.file_end(&m.from, id);
            // refused after it had begun: what came of it is not kept
            if !moving && m.file.as_ref().is_some_and(|f| f.way != Way::Asked && f.way != Way::Done) {
                let _ = std::fs::remove_file(self.part(id));
            }
            self.edit(conv, id, |m| {
                if let Some(f) = &mut m.file {
                    f.way = if moving || f.way == Way::Asked { Way::Stopped } else { Way::Refused };
                }
            });
            self.owe(&m.from, Frame::Stop { id: id.into(), why: if moving { "stopped".into() } else { "no".into() } });
        }
        self.changed();
    }

    pub(crate) fn file_stopped(self: &Arc<Self>, peer: &str, id: &str, why: &str) {
        let pool = self.st().moving.get(&(id.into(), peer.into())).is_some_and(|m| m.pool.is_some() && m.part.is_some());
        self.file_end(peer, id);
        if pool {
            return self.pool_not(peer, id);
        }
        let Some((conv, m)) = self.file_msg(peer, id) else { return };
        if m.from.is_empty() {
            if why == "done" {
                self.edit(&conv, id, |m| {
                    if let Some(f) = &mut m.file {
                        if !f.taken.iter().any(|t| t == peer) {
                            f.taken.push(peer.into());
                        }
                    }
                });
            } else if why == "no" {
                self.tell(json!({"t": "refused", "conv": conv, "id": id, "from": peer}));
            }
        } else if m.from == peer {
            self.edit(&conv, id, |m| {
                if let Some(f) = m.file.as_mut().filter(|f| f.way == Way::Asked) {
                    f.way = if why == "missing" || why == "changed" { Way::Failed } else { Way::Stopped };
                }
            });
        }
        self.changed();
    }
}

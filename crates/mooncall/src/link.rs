//! One connection to each friend who is online: who may have one, which of two is kept, and what
//! goes over it.

use super::*;
use iroh::endpoint::{RecvStream, SendStream};
use iroh::{EndpointAddr, TransportAddr};
use std::net::SocketAddr;
use wire::Hello;

/// Closing words: nothing here tells a stranger why.
pub(crate) const BYE: VarInt = VarInt::from_u32(0);
const NOBODY: VarInt = VarInt::from_u32(1);
const OTHER: VarInt = VarInt::from_u32(2);
const NOISE: VarInt = VarInt::from_u32(3);
/// How long the first words may take.
const FIRST: Duration = Duration::from_secs(12);
/// The longest first frame: a stranger may send this much and no more.
const HELLO: usize = 4096;
/// Messages sent without an answer yet.
const FLYING: usize = 100;
/// A message nobody confirmed is said again after this long, then after twice as long, and so on. The other PC keeps quiet about one for
/// a group while it has not heard yet that who wrote it is in there.
const AGAIN: Duration = Duration::from_secs(4);
fn stale(said: &(Instant, u32)) -> bool {
    said.0.elapsed() >= AGAIN * (1 << said.1.min(8))
}

/// How to look for somebody who was seen at these.
pub(crate) fn ways(id: EndpointId, helpers: Helpers, hide: bool, own: &str, relays: &[String], addrs: &[String]) -> EndpointAddr {
    let mut to: Vec<TransportAddr> = vec![];
    if !hide {
        to.extend(addrs.iter().filter_map(|a| a.parse::<SocketAddr>().ok()).map(TransportAddr::Ip));
    }
    if helpers != Helpers::Off {
        let own_url = own.trim().parse::<RelayUrl>().ok();
        let default_map = RelayMode::Default.relay_map();
        let default_urls: Vec<RelayUrl> = default_map.urls::<Vec<_>>();
        let filter_untrusted = hide || helpers == Helpers::Own;
        let allowed = |u: &RelayUrl| {
            if own_url.as_ref().is_some_and(|o| o == u) {
                return true;
            }
            if helpers == Helpers::Own {
                return false;
            }
            !filter_untrusted || default_urls.iter().any(|d| d == u)
        };
        to.extend(relays.iter().filter_map(|r| r.parse::<RelayUrl>().ok()).filter(allowed).map(TransportAddr::Relay));
        // a friend who moved is at one of the usual helpers; no list of who is where is asked
        if helpers == Helpers::Free {
            to.extend(default_urls.into_iter().map(TransportAddr::Relay));
        } else if let Some(u) = own_url {
            let addr = TransportAddr::Relay(u);
            if !to.contains(&addr) {
                to.push(addr);
            }
        }
    }
    EndpointAddr::from_parts(id, to)
}

/// What went out longer ago than this has arrived, or the connection would be known to be gone.
const LANDED: Duration = Duration::from_secs(45);

impl State {
    /// A connection is over: what may not have arrived waits for the next one, before what came after it.
    fn untold(&mut self, peer: &str, l: Live) {
        let again: Vec<Value> = l.told.into_iter().filter(|t| t.0.elapsed() < LANDED).map(|t| t.1).collect();
        if !again.is_empty() {
            self.book.owed.entry(peer.into()).or_default().splice(0..0, again);
        }
    }
}

impl Engine {
    pub(crate) async fn keep_accepting(self: Arc<Self>) {
        // strangers can only keep a few places busy, and only for seconds
        let room = Arc::new(tokio::sync::Semaphore::new(16));
        loop {
            let inc = tokio::select! { i = self.ep.accept() => i, _ = self.over() => return };
            let Some(inc) = inc else { return };
            let Ok(place) = room.clone().try_acquire_owned() else {
                inc.refuse();
                continue;
            };
            let e = self.clone();
            tokio::spawn(async move {
                let met = tokio::time::timeout(FIRST, async {
                    let conn = inc.accept().ok()?.await.ok()?;
                    e.let_in(conn).await
                })
                .await;
                drop(place);
                if let Ok(Some((conn, hello, tx, rx))) = met {
                    e.live(conn, hello, tx, rx, false).await;
                }
            });
        }
    }

    /// The first words with someone who came to us. None: they are nobody here.
    async fn let_in(&self, conn: Connection) -> Option<(Connection, Hello, SendStream, RecvStream)> {
        let peer = id_of(&conn.remote_id());
        let (mut tx, mut rx) = conn.accept_bi().await.ok()?;
        let hello = match wire::next(&mut rx, HELLO).await {
            Ok(Frame::Hello(h)) if h.v == 1 => h,
            _ => {
                conn.close(NOBODY, b"");
                return None;
            }
        };
        let Some(room) = self.welcome(&peer, &hello) else {
            conn.close(NOBODY, b"");
            return None;
        };
        wire::send(&mut tx, &Frame::Hello(Hello { room, ..self.hello(None) })).await.ok()?;
        Some((conn, hello, tx, rx))
    }

    /// Whether this one may come in: someone in the book, or with a code that still opens. With a
    /// group's code, the group they are in now.
    fn welcome(&self, peer: &str, hello: &Hello) -> Option<Option<wire::Door>> {
        let mut st = self.st();
        let t = now();
        st.book.invites.retain(|i| i.until > t);
        let blocked = st.book.friends.iter().any(|f| f.id == peer && f.blocked);
        let invited = hello.invite.as_deref().filter(|_| !blocked).and_then(|s| st.book.invites.iter().position(|i| same(&i.secret, s)));
        if let Some(at) = invited {
            st.book.invites.remove(at);
            if !st.friend(peer) && st.book.friends.len() < MOST {
                Self::befriend(&mut st, peer, hello);
                drop(st);
                self.met(peer);
                return Some(None);
            }
        }
        st.book.room_codes.retain(|c| c.until > t);
        let room = hello.invite.as_deref().filter(|_| !blocked).and_then(|s| st.book.room_codes.iter().find(|c| same(&c.secret, s))).map(|c| c.room.clone());
        if let Some(room) = room {
            drop(st);
            if let Some(door) = self.room_enter(peer, hello, &room) {
                return Some(Some(door));
            }
            st = self.st();
        }
        st.known(peer).then_some(None)
    }

    fn befriend(st: &mut State, peer: &str, hello: &Hello) {
        st.book.waiting.retain(|w| w.id != peer);
        st.book.friends.push(store::Friend { id: peer.into(), name: wire::name(&hello.name), hue: hello.hue % 360, added: now(), ..Default::default() });
    }

    fn met(&self, peer: &str) {
        {
            let mut st = self.st();
            let chat = Chat::open(&self.disk, peer);
            st.chats.insert(peer.into(), chat);
        }
        self.touch();
        let name = self.st().name_of(peer);
        self.tell(json!({"t": "friend", "id": peer, "name": name}));
        self.changed();
    }

    fn hello(&self, invite: Option<String>) -> Hello {
        let st = self.st();
        Hello { v: 1, boot: self.boot, name: st.book.name.clone(), hue: st.book.hue, relay: st.relay.clone(), addrs: st.addrs.clone(), invite, unseen: st.book.unseen, room: None }
    }

    // ---- reaching out ----

    /// Everyone this PC wants a connection to, and has none.
    fn wanted(&self) -> Vec<String> {
        let mut st = self.st();
        let t = now();
        st.book.waiting.retain(|w| w.until > t);
        let mut all: Vec<String> = st.book.friends.iter().filter(|f| !f.blocked).map(|f| f.id.clone()).collect();
        all.extend(st.book.waiting.iter().map(|w| w.id.clone()));
        for r in st.book.rooms.iter().filter(|r| r.joined) {
            all.extend(r.group.members.iter().filter(|m| m.joined && m.id != self.me && st.known(&m.id)).map(|m| m.id.clone()));
        }
        all.sort();
        all.dedup();
        all.retain(|p| !st.links.contains_key(p));
        all
    }

    pub(crate) async fn keep_dialling(self: Arc<Self>) {
        loop {
            let t = Instant::now();
            let mut sleep = Duration::from_secs(600);
            for p in self.wanted() {
                let due = {
                    let mut st = self.st();
                    let d = st.dial.entry(p.clone()).or_insert(Dial { next: t, wait: Duration::from_secs(4), busy: false });
                    if d.busy {
                        false
                    } else if d.next <= t {
                        d.busy = true;
                        true
                    } else {
                        sleep = sleep.min(d.next - t);
                        false
                    }
                };
                if due {
                    let e = self.clone();
                    tokio::spawn(async move { e.dial(p).await });
                }
            }
            tokio::select! { _ = tokio::time::sleep(sleep) => {}, _ = self.wake.notified() => {}, _ = self.over() => return }
        }
    }

    /// Everywhere a friend may be found.
    pub(crate) fn places(&self, peer: &str) -> Option<EndpointAddr> {
        let id = endpoint_of(peer)?;
        let st = self.st();
        let (mut relays, mut addrs) = (vec![], vec![]);
        for f in st.book.friends.iter().filter(|f| f.id == peer) {
            relays.extend(f.relay.clone());
            addrs.extend(f.addrs.clone());
        }
        for w in st.book.waiting.iter().filter(|w| w.id == peer) {
            relays.extend(w.relay.clone());
            addrs.extend(w.addrs.clone());
        }
        for m in st.book.rooms.iter().flat_map(|r| &r.group.members).filter(|m| m.id == peer) {
            relays.extend(m.relay.clone());
            addrs.extend(m.addrs.clone());
        }
        Some(ways(id, st.book.helpers, st.hidden(), &st.book.own, &relays, &addrs))
    }

    async fn dial(self: Arc<Self>, peer: String) {
        let ok = self.clone().reach(&peer).await;
        {
            let mut st = self.st();
            let owed = st.book.owed.contains_key(&peer);
            if let Some(d) = st.dial.get_mut(&peer) {
                d.busy = false;
                d.wait = if ok { Duration::from_secs(4) } else { (d.wait * 3).min(Duration::from_secs(if owed { 240 } else { 600 })) };
                d.next = Instant::now() + d.wait;
            }
        }
        self.wake.notify_one();
    }

    async fn reach(self: Arc<Self>, peer: &str) -> bool {
        let Some(to) = self.places(peer) else { return false };
        let secret = self.st().book.waiting.iter().find(|w| w.id == peer).map(|w| w.secret.clone());
        let met = tokio::time::timeout(Duration::from_secs(25), async {
            let conn = self.ep.connect(to, ALPN).await.ok()?;
            let (mut tx, mut rx) = conn.open_bi().await.ok()?;
            wire::send(&mut tx, &Frame::Hello(self.hello(secret.clone()))).await.ok()?;
            match wire::next(&mut rx, HELLO).await {
                Ok(Frame::Hello(h)) if h.v == 1 => Some((conn, h, tx, rx)),
                _ => None,
            }
        })
        .await;
        let Ok(Some((conn, hello, tx, rx))) = met else { return false };
        if secret.is_some() {
            let new = {
                let mut st = self.st();
                let still = st.book.waiting.iter().any(|w| w.id == peer);
                let door = hello.room.clone().filter(|_| still);
                let new = still && !st.friend(peer) && door.is_none();
                if new {
                    Self::befriend(&mut st, peer, &hello);
                }
                st.book.waiting.retain(|w| w.id != peer);
                if let Some(d) = door {
                    drop(st);
                    self.room_found(peer, &hello, d);
                }
                new
            };
            if new {
                self.met(peer);
            }
        }
        if !self.st().known(peer) {
            conn.close(NOBODY, b"");
            return false;
        }
        let e = self.clone();
        tokio::spawn(async move { e.live(conn, hello, tx, rx, true).await });
        true
    }

    // ---- while it lasts ----

    async fn live(self: Arc<Self>, conn: Connection, hello: Hello, mut tx: SendStream, mut rx: RecvStream, dialled: bool) {
        let peer = id_of(&conn.remote_id());
        let low = dialled == (self.me < peer);
        let (out, mut queue) = mpsc::channel::<Frame>(1024);
        {
            let mut st = self.st();
            if let Some(old) = st.links.get(&peer) {
                // two at once: both sides keep the same one, unless the old one is from before a restart
                if old.boot == hello.boot && old.low && !low && old.conn.close_reason().is_none() {
                    drop(st);
                    conn.close(OTHER, b"");
                    return;
                }
            }
            let live = Live { conn: conn.clone(), tx: out, low, boot: hello.boot, flying: HashMap::new(), told: vec![], way: "", ms: 0 };
            if let Some(old) = st.links.insert(peer.clone(), live) {
                old.conn.close(OTHER, b"");
                st.untold(&peer, old);
            }
            if let Some(f) = st.book.friends.iter_mut().find(|f| f.id == peer) {
                f.name = wire::name(&hello.name);
                f.hue = hello.hue % 360;
                if !hello.unseen {
                    f.seen = now();
                }
            }
            if hello.unseen {
                st.status.insert(peer.clone(), Status { unseen: true, ..Default::default() });
            }
        }
        self.placed(&peer, hello.relay, hello.addrs);
        self.look(&peer, &conn);
        self.touch();
        self.changed();

        let writer = tokio::spawn(async move {
            while let Some(f) = queue.recv().await {
                if wire::send(&mut tx, &f).await.is_err() {
                    return;
                }
            }
        });
        self.arrived(&peer);

        let words = async {
            // a friend's PC that floods this one is slowed down, not obeyed
            let (mut left, mut at) = (300f64, Instant::now());
            loop {
                let Ok(f) = wire::next(&mut rx, wire::LONGEST).await else { return };
                left = (left + at.elapsed().as_secs_f64() * 60.).min(300.) - 1.;
                at = Instant::now();
                if left < 0. {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                self.heard(&peer, f);
            }
        };
        let packets = async {
            while let Ok(d) = conn.read_datagram().await {
                let shim = self.media.lock().unwrap().get(&peer).cloned();
                if let Some(s) = shim {
                    if let Some(p) = s.unwrap(d) {
                        s.to_page(&p).await;
                    }
                }
            }
        };
        let streams = async {
            while let Ok(s) = conn.accept_uni().await {
                let (e, p) = (self.clone(), peer.clone());
                tokio::spawn(async move { e.file_in(p, s).await });
            }
        };
        let way = async {
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                if self.look(&peer, &conn) {
                    self.changed();
                }
                let again = self.st().links.get(&peer).is_some_and(|l| l.flying.values().any(stale));
                if again {
                    self.flush(&peer);
                }
            }
        };
        tokio::select! { _ = words => {}, _ = packets => {}, _ = streams => {}, _ = way => {}, _ = conn.closed() => {} }
        writer.abort();
        conn.close(NOISE, b"");

        let mine = {
            let mut st = self.st();
            let mine = st.links.get(&peer).is_some_and(|l| l.conn.stable_id() == conn.stable_id());
            if mine {
                if let Some(l) = st.links.remove(&peer) {
                    st.untold(&peer, l);
                }
                let unseen = st.unseen(&peer);
                if let Some(f) = st.book.friends.iter_mut().find(|f| f.id == peer && !unseen) {
                    f.seen = now();
                }
                st.dial.insert(peer.clone(), Dial { next: Instant::now() + Duration::from_millis(if low == dialled { 400 } else { 1500 }), wait: Duration::from_secs(4), busy: false });
            }
            mine
        };
        if mine {
            self.lost(&peer, false);
            self.pool_go();
            self.touch();
            self.wake.notify_one();
            self.changed();
        }
    }

    /// Remembers where a friend can be found next time.
    fn placed(&self, peer: &str, relay: Option<String>, addrs: Vec<String>) {
        let relay = relay.filter(|r| r.len() <= 200 && r.parse::<RelayUrl>().is_ok());
        let addrs: Vec<String> = addrs.into_iter().filter(|a| a.parse::<SocketAddr>().is_ok()).take(8).collect();
        let mut st = self.st();
        for f in st.book.friends.iter_mut().filter(|f| f.id == peer) {
            (f.relay, f.addrs) = (relay.clone(), addrs.clone());
        }
        for m in st.book.rooms.iter_mut().flat_map(|r| r.group.members.iter_mut()).filter(|m| m.id == peer) {
            (m.relay, m.addrs) = (relay.clone(), addrs.clone());
        }
    }

    /// Which way the connection takes now. True when that changed.
    fn look(&self, peer: &str, conn: &Connection) -> bool {
        let paths = conn.paths();
        let Some(p) = paths.iter().find(|p| p.is_selected()) else { return false };
        let near = |a: &SocketAddr| match a.ip() {
            std::net::IpAddr::V4(i) => i.is_private() || i.is_loopback() || i.is_link_local(),
            std::net::IpAddr::V6(i) => i.is_loopback() || (i.segments()[0] & 0xffc0) == 0xfe80 || (i.segments()[0] & 0xfe00) == 0xfc00,
        };
        let way = match p.remote_addr() {
            TransportAddr::Ip(a) if near(a) => "home",
            TransportAddr::Ip(_) => "direct",
            _ => "helped",
        };
        let ms = p.rtt().as_millis() as u64;
        let mut st = self.st();
        let Some(l) = st.links.get_mut(peer) else { return false };
        let new = l.way != way || l.ms.abs_diff(ms) > 15.max(l.ms / 3);
        if new {
            (l.way, l.ms) = (way, ms);
        }
        new
    }

    /// Someone came online: what waited for them goes out.
    fn arrived(self: &Arc<Self>, peer: &str) {
        let owed = {
            let mut st = self.st();
            st.book.owed.remove(peer).unwrap_or_default()
        };
        for f in owed.into_iter().filter_map(|v| serde_json::from_value(v).ok()) {
            self.owe(peer, f);
        }
        self.flush(peer);
        let on = self.st().post;
        self.send(peer, Frame::Post { on });
        self.files_resume(peer);
        self.status_say(Some(peer));
        self.look_say(Some(peer));
        self.pool_arrived(peer);
        self.rooms_arrived(peer);
        self.call_arrived(peer);
    }

    /// A connection ended, or was ended (`shut`).
    pub(crate) fn lost(&self, peer: &str, shut: bool) {
        self.files_lost(peer);
        {
            let mut st = self.st();
            st.status.remove(peer);
            st.have.remove(peer);
        }
        self.tell(json!({"t": "gone", "from": peer}));
        self.call_lost(peer, shut);
    }

    // ---- saying things ----

    /// Sends a frame to someone online. False when they are not.
    pub(crate) fn send(&self, peer: &str, f: Frame) -> bool {
        let conn = {
            let st = self.st();
            let Some(l) = st.links.get(peer) else { return false };
            match l.tx.try_send(f) {
                Ok(()) => return true,
                Err(_) => l.conn.clone(),
            }
        };
        // a thousand frames nobody takes: the way is dead, a new one will be found
        conn.close(NOISE, b"");
        false
    }

    /// Sends it now, or when they are online again.
    pub(crate) fn owe(&self, peer: &str, f: Frame) {
        let sent = self.send(peer, f.clone());
        let mut st = self.st();
        if let Some(l) = st.links.get_mut(peer).filter(|_| sent) {
            l.told.retain(|t| t.0.elapsed() < LANDED);
            l.told.extend(serde_json::to_value(f).ok().map(|f| (Instant::now(), f)));
            return;
        }
        let q = st.book.owed.entry(peer.into()).or_default();
        if q.len() < 500 {
            q.extend(serde_json::to_value(f).ok());
        }
        drop(st);
        self.touch();
    }

    /// Sends the messages this friend does not have yet, oldest first, some at a time.
    pub(crate) fn flush(&self, peer: &str) {
        let mut st = self.st();
        let Some(l) = st.links.get(peer) else { return };
        // (those that are overdue hold up no others)
        let mut room = FLYING.saturating_sub(l.flying.values().filter(|f| !stale(f)).count());
        let flying: HashSet<String> = l.flying.iter().filter(|(_, f)| !stale(f)).map(|(id, _)| id.clone()).collect();
        let mut out = vec![];
        for c in st.convs_with(&self.me, peer) {
            let group = (c != peer).then(|| c.clone());
            let Some(chat) = st.chats.get(&c) else { continue };
            for m in chat.recent().filter(|m| m.from.is_empty() && !m.gone && m.to.iter().any(|t| t == peer) && !m.got.iter().any(|g| g == peer) && !flying.contains(&m.id)) {
                if room == 0 {
                    break;
                }
                room -= 1;
                out.push(Frame::Say(talk::as_said(m, group.clone())));
            }
        }
        if let Some(l) = st.links.get_mut(peer) {
            for f in &out {
                if let Frame::Say(s) = f {
                    l.flying.entry(s.id.clone()).and_modify(|x| *x = (Instant::now(), x.1 + 1)).or_insert((Instant::now(), 0));
                }
            }
        }
        // Handed on before anybody else picks some: two that did it at once (a new connection and the old one) mixed up their order.
        let Some(l) = st.links.get(peer) else { return };
        let full = out.into_iter().any(|f| l.tx.try_send(f).is_err()).then(|| l.conn.clone());
        drop(st);
        if let Some(c) = full {
            c.close(NOISE, b"");
        }
    }

    // ---- hearing things ----

    pub(crate) fn heard(self: &Arc<Self>, peer: &str, f: Frame) {
        // it may have been blocked or taken out while this was on its way
        if !self.st().known(peer) && !matches!(f, Frame::GroupLeave { .. }) {
            return;
        }
        match f {
            Frame::Me { name, hue } => {
                let mut st = self.st();
                for f in st.book.friends.iter_mut().filter(|f| f.id == peer) {
                    (f.name, f.hue) = (wire::name(&name), hue % 360);
                }
                drop(st);
                self.touch();
                self.changed();
            }
            Frame::Where { relay, addrs } => {
                self.placed(peer, relay, addrs);
                self.touch();
            }
            Frame::Say(s) => self.said(peer, s),
            Frame::Edit { id, text, at } => self.reworded(peer, &id, &text, at),
            Frame::Fade { group, secs } => self.fades(peer, group, secs),
            Frame::Post { on } => self.takes_post(peer, on),
            Frame::Got { id } => self.got(peer, &id),
            Frame::Seen { id } => self.seen(peer, &id),
            Frame::React { id, emoji } => self.reacted(peer, &id, &emoji),
            Frame::Pin { id, on } => self.pinned(peer, &id, on),
            Frame::Gone { id } => self.taken_back(peer, &id),
            Frame::Typing { group } => {
                let conv = self.st().conv(&self.me, peer, group.as_deref());
                if let Some(conv) = conv {
                    self.tell(json!({"t": "typing", "conv": conv, "from": peer}));
                }
            }
            Frame::Take { id, from } => self.file_asked(peer, id, from),
            Frame::Stop { id, why } => self.file_stopped(peer, &id, &why),
            Frame::GroupInvite { group } => self.room_invited(peer, group),
            Frame::GroupNow { group } => self.room_now(peer, group),
            Frame::GroupJoin { id } => self.room_joined(peer, &id),
            Frame::GroupLeave { id } => self.room_left(peer, &id),
            Frame::GroupAct { id, act } => self.room_asked(peer, &id, act),
            Frame::Ring { call, group } => self.rung(peer, call, group),
            Frame::Join { call, here } => self.call_joined(peer, &call, here),
            Frame::Leave { call, why } => self.call_left(peer, &call, &why),
            Frame::Going { call, group } => self.call_goes(peer, &call, &group),
            Frame::Status { status } => self.status_heard(peer, status),
            Frame::Look { look } => self.look_heard(peer, look),
            Frame::PicWant { id } => self.pic_wanted(peer, &id),
            Frame::PicPart { id, last, data } => self.pic_part(peer, &id, &data, last),
            Frame::Nudge { kind } => self.nudged(peer, &kind),
            Frame::Hear { on } => self.hears(peer, on),
            Frame::Song { song } => self.sung(peer, song),
            Frame::Pool { group, items } => self.pool_heard(peer, group, items),
            Frame::Have { group, ids } => self.pool_has(peer, group, ids),
            Frame::Want { id, group, from } => self.pool_asked(peer, id, group, from),
            Frame::Rtc { call, data } => {
                let in_it = self.st().call.as_ref().is_some_and(|c| c.id == call && c.peers.contains(peer));
                if in_it {
                    self.tell(json!({"t": "rtc", "call": call, "from": peer, "data": wire::no_addresses(data)}));
                }
            }
            Frame::Hello(_) | Frame::Unknown => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hide_drops_untrusted_peer_relays_and_ips() {
        let id = iroh::SecretKey::from_bytes(&random::<32>()).public();
        let evil = "https://tracker.invalid/".to_string();
        let own = "https://relay.example.org/";
        let ip = "203.0.113.10:4433".to_string();
        let addr = ways(id, Helpers::Free, true, own, &[evil.clone(), own.to_string()], std::slice::from_ref(&ip));
        assert!(!addr.addrs.iter().any(|a| matches!(a, TransportAddr::Ip(_))));
        assert!(!addr.addrs.iter().any(|a| matches!(a, TransportAddr::Relay(u) if u.to_string().contains("tracker.invalid"))));
        assert!(addr.addrs.iter().any(|a| matches!(a, TransportAddr::Relay(u) if u.to_string().starts_with(own))));
        let own_only = ways(id, Helpers::Own, false, own, &[evil], &[]);
        assert!(!own_only.addrs.iter().any(|a| matches!(a, TransportAddr::Relay(u) if u.to_string().contains("tracker.invalid"))));
        assert!(own_only.addrs.iter().any(|a| matches!(a, TransportAddr::Relay(u) if u.to_string().starts_with(own))));
    }
}

//! Calls: ringing, joining, leaving, and the way for the page's sound and picture. There is one
//! call at a time. Everyone in it is connected to everyone else.

use super::*;
use media::Shim;

const RING: Duration = Duration::from_secs(40);
/// How long someone whose connection broke is waited for.
const BACK: Duration = Duration::from_secs(25);
/// The most in one call: everyone's sound and picture goes to everyone.
const MOST_IN: usize = 8;

impl State {
    /// Somebody is in a call of this group that this PC is not in.
    fn goes(&mut self, conv: &str, call: &str, who: &str) {
        let g = self.going.entry(conv.into()).or_insert_with(|| Going { call: call.into(), who: BTreeSet::new() });
        if g.call != call {
            *g = Going { call: call.into(), who: BTreeSet::new() };
        }
        g.who.insert(who.into());
    }

    /// They left it, or are gone. True when that was known of.
    fn left_going(&mut self, who: &str, call: Option<&str>) -> bool {
        let mut was = false;
        self.going.retain(|_, g| {
            if call.is_none_or(|c| c == g.call) {
                was |= g.who.remove(who);
            }
            !g.who.is_empty()
        });
        was
    }
}

impl Engine {
    pub fn call_start(self: &Arc<Self>, conv: &str) -> Result<String, String> {
        let (id, asked, group) = {
            let mut st = self.st();
            if st.call.is_some() || st.ringing.is_some() {
                return Err("busy".into());
            }
            let people = st.people(&self.me, conv);
            if people.is_empty() {
                return Err("nobody".into());
            }
            // one goes on there already: into that one, without ringing anybody
            if st.going.get(conv).is_some_and(|g| g.who.len() >= MOST_IN) {
                return Err("full".into());
            }
            if let Some(g) = st.going.remove(conv) {
                let peers: BTreeSet<String> = people.iter().filter(|p| g.who.contains(*p) && st.links.contains_key(*p)).cloned().collect();
                if !peers.is_empty() {
                    st.call = Some(Call { id: g.call.clone(), conv: conv.into(), peers, asked: BTreeSet::new(), open: false, since: 0, mine: false });
                    drop(st);
                    for p in people {
                        self.send(&p, Frame::Join { call: g.call.clone(), here: false });
                    }
                    self.call_now();
                    return Ok(g.call);
                }
            }
            let asked: BTreeSet<String> = people.into_iter().filter(|p| st.links.contains_key(p)).collect();
            if asked.is_empty() {
                return Err("offline".into());
            }
            let id = hex(&random::<16>());
            // in a big group nobody's PC rings: they see that somebody sits there, and come
            if asked.len() >= MOST_IN {
                st.call = Some(Call { id: id.clone(), conv: conv.into(), peers: BTreeSet::new(), asked: BTreeSet::new(), open: true, since: 0, mine: true });
                drop(st);
                for p in asked {
                    self.send(&p, Frame::Going { call: id.clone(), group: conv.into() });
                }
                self.call_now();
                return Ok(id);
            }
            st.call = Some(Call { id: id.clone(), conv: conv.into(), peers: BTreeSet::new(), asked: asked.clone(), open: false, since: 0, mine: true });
            let group = st.book.rooms.iter().any(|r| r.group.id == conv).then(|| conv.to_string());
            (id, asked, group)
        };
        for p in asked {
            self.send(&p, Frame::Ring { call: id.clone(), group: group.clone() });
        }
        let (e, call) = (self.clone(), id.clone());
        tokio::spawn(async move {
            tokio::select! { _ = tokio::time::sleep(RING) => {}, _ = e.over() => return }
            let (asked, goes_on) = {
                let mut st = e.st();
                let Some(c) = st.call.as_mut().filter(|c| c.id == call) else { return };
                (std::mem::take(&mut c.asked), !c.peers.is_empty())
            };
            for p in &asked {
                e.send(p, Frame::Leave { call: call.clone(), why: if goes_on { "late" } else { "over" }.into() });
            }
            if !asked.is_empty() {
                e.maybe_over("no-answer");
            }
        });
        self.call_now();
        Ok(id)
    }

    /// The page and the notch show the call as it is now.
    fn call_now(&self) {
        let v = {
            let st = self.st();
            json!({
                "t": "call",
                "call": st.call.as_ref().map(|c| json!({"id": c.id, "conv": c.conv, "peers": c.peers, "asked": c.asked, "since": c.since})),
                "ringing": st.ringing.as_ref().map(|r| json!({"id": r.id, "conv": r.conv, "from": r.from, "name": st.name_of(&r.from),
                    "hue": st.book.friends.iter().find(|f| f.id == r.from).map(|f| f.hue), "muted": st.muted(&r.conv),
                    "room": st.book.rooms.iter().find(|g| g.group.id == r.conv).map(|g| g.group.name.clone())})),
            })
        };
        self.tell(v);
        self.changed();
    }

    pub(crate) fn rung(self: &Arc<Self>, peer: &str, call: String, group: Option<String>) {
        if !store::plain_id(&call) {
            return;
        }
        enum Do {
            Nothing,
            Busy(String),
            Same(String),
            Ring,
        }
        let what = {
            let mut st = self.st();
            let Some(conv) = st.conv(&self.me, peer, group.as_deref()) else { return };
            if group.is_some() && st.call.as_ref().is_none_or(|c| c.conv != conv) {
                st.goes(&conv, &call, peer);
            }
            let rings = st.ringing.as_ref().map(|r| r.id.clone());
            match (&mut st.call, rings) {
                (Some(c), _) if c.id == call => Do::Nothing,
                // both rang at the same moment: that is an answer
                (Some(c), _) if c.conv == conv && c.mine && c.peers.is_empty() => {
                    let old = c.id.clone();
                    c.id = call.clone().min(old);
                    c.asked.remove(peer);
                    c.peers.insert(peer.into());
                    c.since = now();
                    Do::Same(c.id.clone())
                }
                (Some(_), _) => Do::Busy(conv),
                (None, Some(r)) if r != call => Do::Busy(conv),
                (None, None) => {
                    st.ringing = Some(Ringing { id: call.clone(), conv, from: peer.into() });
                    Do::Ring
                }
                _ => Do::Nothing,
            }
        };
        match what {
            Do::Nothing => {}
            Do::Busy(conv) => {
                self.send(peer, Frame::Leave { call, why: "busy".into() });
                self.note_call(&conv, peer, "missed", 0);
            }
            Do::Same(id) => {
                self.send(peer, Frame::Join { call: id, here: true });
                self.call_now();
            }
            Do::Ring => {
                self.call_now();
                let e = self.clone();
                tokio::spawn(async move {
                    // a little longer than the caller waits, for one whose goodbye got lost
                    tokio::select! { _ = tokio::time::sleep(RING + Duration::from_secs(5)) => {}, _ = e.over() => return }
                    e.ring_over(&call, "missed");
                });
            }
        }
    }

    fn ring_over(&self, call: &str, kind: &str) {
        let r = {
            let mut st = self.st();
            if st.ringing.as_ref().is_none_or(|r| r.id != call) {
                return;
            }
            st.ringing.take()
        };
        if let Some(r) = r {
            self.note_call(&r.conv, &r.from, kind, 0);
            self.call_now();
        }
    }

    pub fn call_answer(self: &Arc<Self>, yes: bool) -> Result<(), String> {
        let (r, people) = {
            let mut st = self.st();
            let r = st.ringing.take().ok_or("over")?;
            if yes {
                st.going.remove(&r.conv);
                st.call = Some(Call { id: r.id.clone(), conv: r.conv.clone(), peers: BTreeSet::from([r.from.clone()]), asked: BTreeSet::new(), open: false, since: now(), mine: false });
            }
            let people = st.people(&self.me, &r.conv);
            (r, people)
        };
        if yes {
            for p in people {
                self.send(&p, Frame::Join { call: r.id.clone(), here: false });
            }
        } else {
            self.send(&r.from, Frame::Leave { call: r.id.clone(), why: "no".into() });
            self.note_call(&r.conv, &r.from, "declined", 0);
        }
        self.call_now();
        Ok(())
    }

    pub(crate) fn call_joined(&self, peer: &str, call: &str, here: bool) {
        let mut other = None;
        let in_it = {
            let mut st = self.st();
            let people = st.call.as_ref().map(|c| c.conv.clone()).map(|c| st.people(&self.me, &c)).unwrap_or_default();
            match st.call.as_mut() {
                // after both rang at once, theirs may name the other of the two ids
                Some(c) if (c.id == call || (here && c.mine && c.peers.is_empty() && c.asked.contains(peer) && call < c.id.as_str())) && people.iter().any(|p| p == peer) && (c.peers.contains(peer) || c.peers.len() + 1 < MOST_IN) => {
                    c.id = call.into();
                    c.asked.remove(peer);
                    c.peers.insert(peer.into());
                    if c.since == 0 {
                        c.since = now();
                    }
                    true
                }
                _ => {
                    let conv = st.going.iter().find(|(_, g)| g.call == call).map(|(c, _)| c.clone());
                    if let Some(conv) = conv.filter(|c| st.people(&self.me, c).iter().any(|p| p == peer)) {
                        st.goes(&conv, call, peer);
                    }
                    if !here && st.ringing.as_ref().is_none_or(|r| r.id != call) {
                        other = Some(());
                    }
                    false
                }
            }
        };
        if in_it {
            if !here {
                self.send(peer, Frame::Join { call: call.into(), here: true });
            }
            self.call_now();
        } else if other.is_some() {
            self.send(peer, Frame::Leave { call: call.into(), why: "over".into() });
            self.changed();
        }
    }

    /// A member of a group says a call goes on there.
    pub(crate) fn call_goes(&self, peer: &str, call: &str, group: &str) {
        {
            let mut st = self.st();
            let Some(conv) = st.conv(&self.me, peer, Some(group)).filter(|_| store::plain_id(call)) else { return };
            if st.call.as_ref().is_some_and(|c| c.conv == conv) {
                return;
            }
            st.goes(&conv, call, peer);
        }
        self.changed();
    }

    pub(crate) fn call_left(&self, peer: &str, call: &str, why: &str) {
        // `late` ends the ringing only: who says it stays in the call
        if why != "late" && self.st().left_going(peer, Some(call)) {
            self.changed();
        }
        let was = {
            let mut st = self.st();
            match st.call.as_mut() {
                Some(c) if c.id == call => {
                    let was = c.asked.remove(peer);
                    c.peers.remove(peer) || was
                }
                _ => {
                    let gone = st.ringing.as_ref().is_some_and(|r| r.id == call && r.from == peer);
                    drop(st);
                    if gone {
                        self.ring_over(call, "missed");
                    }
                    return;
                }
            }
        };
        if was {
            self.media.lock().unwrap().remove(peer);
            self.maybe_over(match why {
                "busy" => "busy",
                "no" => "declined",
                _ => "no-answer",
            });
        }
    }

    /// Ends the call when nobody else is in it or still being asked.
    fn maybe_over(&self, why: &str) {
        let over = {
            let mut st = self.st();
            match &st.call {
                Some(c) if c.peers.is_empty() && c.asked.is_empty() && !c.open => st.call.take(),
                _ => None,
            }
        };
        if let Some(c) = over {
            // the last one in a group's call is gone from it too: the others stop showing it
            let group = {
                let st = self.st();
                if st.book.rooms.iter().any(|r| r.group.id == c.conv) { st.people(&self.me, &c.conv) } else { vec![] }
            };
            for p in group {
                self.send(&p, Frame::Leave { call: c.id.clone(), why: "left".into() });
            }
            self.call_end(c, why);
        } else {
            self.call_now();
        }
    }

    fn call_end(&self, c: Call, why: &str) {
        self.media.lock().unwrap().clear();
        if c.since > 0 {
            self.note_call(&c.conv, "", "talked", (now().saturating_sub(c.since)) / 1000);
        } else {
            self.note_call(&c.conv, "", why, 0);
        }
        self.tell(json!({"t": "call-over", "conv": c.conv, "why": if c.since > 0 { "talked" } else { why }}));
        self.call_now();
    }

    pub fn call_leave(&self) {
        let (c, people) = {
            let mut st = self.st();
            let Some(c) = st.call.take() else { return };
            let people = st.people(&self.me, &c.conv);
            // a group's call goes on without this PC, and can be come back to
            if !c.peers.is_empty() && st.book.rooms.iter().any(|r| r.group.id == c.conv) {
                st.going.insert(c.conv.clone(), Going { call: c.id.clone(), who: c.peers.clone() });
            }
            (c, people)
        };
        for p in people {
            self.send(&p, Frame::Leave { call: c.id.clone(), why: "left".into() });
        }
        self.call_end(c, "no-answer");
    }

    /// Someone in the call is back after their connection broke.
    pub(crate) fn call_arrived(&self, peer: &str) {
        let say = {
            let st = self.st();
            st.call.as_ref().and_then(|c| match c.peers.contains(peer) {
                true => Some(Frame::Join { call: c.id.clone(), here: false }),
                // one who comes online in the middle of a group's call
                false if c.conv != peer && (!c.peers.is_empty() || c.open) && st.people(&self.me, &c.conv).iter().any(|p| p == peer) => Some(Frame::Going { call: c.id.clone(), group: c.conv.clone() }),
                false => None,
            })
        };
        if let Some(f) = say {
            self.send(peer, f);
        }
    }

    pub(crate) fn call_lost(&self, peer: &str, shut: bool) {
        if self.st().left_going(peer, None) {
            self.changed();
        }
        let (call, ring) = {
            let st = self.st();
            (
                st.call.as_ref().filter(|c| c.peers.contains(peer) || c.asked.contains(peer)).map(|c| c.id.clone()),
                st.ringing.as_ref().filter(|r| r.from == peer).map(|r| r.id.clone()),
            )
        };
        if let Some(r) = ring {
            self.ring_over(&r, "missed");
        }
        let Some(call) = call else { return };
        if shut {
            self.call_left(peer, &call, "");
            return;
        }
        self.lost_later(peer, call);
    }

    fn lost_later(&self, peer: &str, call: String) {
        // told through the event, so nothing holds the engine for this
        self.tell(json!({"t": "call-wait", "peer": peer}));
        let mut st = self.st();
        st.gone.insert(peer.into(), (call, Instant::now() + BACK));
        drop(st);
        self.broken.notify_one();
    }

    /// Lets go of those in a call who did not come back in time.
    pub(crate) async fn keep_calls(self: Arc<Self>) {
        loop {
            // asleep until a connection in a call breaks
            let none = self.st().gone.is_empty();
            if none {
                tokio::select! { _ = self.broken.notified() => {}, _ = self.over() => return }
            }
            tokio::select! { _ = tokio::time::sleep(Duration::from_secs(1)) => {}, _ = self.over() => return }
            let late: Vec<(String, String)> = {
                let mut st = self.st();
                let t = Instant::now();
                let State { gone, links, .. } = &mut *st;
                gone.retain(|p, _| !links.contains_key(p));
                let late: Vec<_> = gone.iter().filter(|(_, (_, at))| *at <= t).map(|(p, (c, _))| (p.clone(), c.clone())).collect();
                late.iter().for_each(|(p, _)| {
                    gone.remove(p);
                });
                late
            };
            for (p, c) in late {
                self.call_left(&p, &c, "");
            }
        }
    }

    /// What the page wants the other page to know.
    pub fn rtc(&self, peer: &str, data: Value) -> Result<(), String> {
        let call = self.st().call.as_ref().filter(|c| c.peers.contains(peer)).map(|c| c.id.clone()).ok_or("over")?;
        if self.send(peer, Frame::Rtc { call, data: wire::no_addresses(data) }) { Ok(()) } else { Err("offline".into()) }
    }

    /// Opens the way for this peer's sound and picture and says where the page finds it.
    pub async fn media(self: &Arc<Self>, peer: &str) -> Result<(String, u16), String> {
        if !self.st().call.as_ref().is_some_and(|c| c.peers.contains(peer)) {
            return Err("over".into());
        }
        let ip = media::own_ip().ok_or("network")?;
        let shim = Shim::new(ip).await.map_err(|e| e.to_string())?;
        let at = shim.at();
        self.media.lock().unwrap().insert(peer.into(), shim.clone());
        let (e, peer) = (self.clone(), peer.to_string());
        tokio::spawn(async move {
            let weak = Arc::downgrade(&shim);
            drop(shim);
            // while the call has it; a new one for the same friend takes its place
            while let Some(s) = weak.upgrade() {
                let p = tokio::select! {
                    p = s.from_page() => match p { Ok(p) => p, Err(_) => return },
                    _ = tokio::time::sleep(Duration::from_secs(2)) => continue,
                    _ = e.over() => return,
                };
                let conn = e.st().links.get(&peer).map(|l| l.conn.clone());
                if let Some(c) = conn {
                    if let Some(room) = c.max_datagram_size() {
                        for d in s.wrap(&p, room) {
                            let _ = c.send_datagram(d);
                        }
                    }
                }
            }
        });
        Ok((at.ip().to_string(), at.port()))
    }
}

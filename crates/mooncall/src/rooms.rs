//! Groups. Whoever makes one decides who is in it and tells everyone; each member
//! says yes for themselves, and messages go from each PC straight to every other.

use super::*;
use wire::{Act, Channel, Group, Member};

/// The most people in a group: everyone's PC is connected to everyone's.
pub const ROOM: usize = 24;
/// The most channels beside the first.
pub const CHANNELS: usize = 20;
/// How long a group's code opens it.
const CODE: u64 = 7 * 24 * 3600 * 1000;

fn fits(g: &Group) -> bool {
    g.id.starts_with("g-") && g.id.len() == 34 && store::plain_id(&g.id) && (1..=ROOM).contains(&g.members.len()) && g.members.iter().all(|m| endpoint_of(&m.id).is_some())
}

fn tidy(mut g: Group) -> Group {
    g.name = wire::name(&g.name);
    for m in &mut g.members {
        m.name = wire::name(&m.name);
        m.hue %= 360;
        m.relay = m.relay.take().filter(|r| r.len() <= 200 && r.parse::<RelayUrl>().is_ok());
        m.addrs.retain(|a| a.parse::<std::net::SocketAddr>().is_ok());
        m.addrs.truncate(8);
    }
    let mut seen = HashSet::new();
    g.channels.retain(|c| c.id.len() == 9 && c.id.starts_with('c') && store::plain_id(&c.id) && seen.insert(c.id.clone()));
    g.channels.truncate(CHANNELS);
    g.channels.iter_mut().for_each(|c| c.name = wire::name(&c.name));
    g.mods.retain(|m| g.members.iter().any(|x| x.id == *m));
    g.mods.truncate(ROOM);
    g
}

impl Engine {
    fn as_member(&self, st: &State) -> Member {
        Member { id: self.me.clone(), name: st.book.name.clone(), hue: st.book.hue, relay: st.relay.clone(), addrs: st.addrs.clone(), joined: true }
    }

    pub fn room_new(&self, name: &str, friends: &[String]) -> Result<String, String> {
        let group = {
            let mut st = self.st();
            let mut members = vec![self.as_member(&st)];
            for id in friends {
                if let Some(f) = st.book.friends.iter().find(|f| f.id == *id && !f.blocked) {
                    if !members.iter().any(|m| m.id == f.id) {
                        members.push(Member { id: f.id.clone(), name: f.name.clone(), hue: f.hue, relay: f.relay.clone(), addrs: f.addrs.clone(), joined: false });
                    }
                }
            }
            if members.len() > ROOM || st.book.rooms.len() >= 50 {
                return Err("many".into());
            }
            let group = Group { id: format!("g-{}", hex(&random::<16>())), name: wire::name(name), owner: self.me.clone(), members, ..Default::default() };
            st.book.rooms.push(store::Room { group: group.clone(), joined: true, muted: false });
            let chat = Chat::open(&self.disk, &group.id);
            st.chats.insert(group.id.clone(), chat);
            group
        };
        for m in &group.members[1..] {
            self.owe(&m.id, Frame::GroupInvite { group: shared(&group) });
        }
        self.touch();
        self.changed();
        Ok(group.id)
    }

    /// A code that lets anyone who has it into this group for a week, or the one that already does.
    pub fn room_code(&self, id: &str, new: bool) -> Result<String, String> {
        let mut st = self.st();
        let t = now();
        st.book.room_codes.retain(|c| c.until > t && !(new && c.room == id));
        if !st.book.rooms.iter().any(|r| r.group.id == id && r.group.owner == self.me) {
            return Err("owner".into());
        }
        if let Some(c) = st.book.room_codes.iter().find(|c| c.room == id) {
            return Ok(c.code.clone());
        }
        let (secret, until) = (random::<16>(), t + CODE);
        self.where_now(&mut st);
        let code = self.code_for(&st, secret, until, true);
        st.book.room_codes.push(store::RoomCode { room: id.into(), secret: hex(&secret), code: code.clone(), until });
        drop(st);
        self.touch();
        self.changed();
        Ok(code)
    }

    /// The code opens nothing any more. Those who came with it stay.
    pub fn room_code_cancel(&self, id: &str) {
        self.st().book.room_codes.retain(|c| c.room != id);
        self.touch();
        self.changed();
    }

    /// Someone came with this group's code. What they are told of it; None when it is full or gone.
    pub(crate) fn room_enter(&self, peer: &str, hello: &wire::Hello, id: &str) -> Option<wire::Door> {
        let (group, new) = {
            let mut st = self.st();
            let me = self.me.clone();
            let r = st.book.rooms.iter_mut().find(|r| r.group.id == id && r.group.owner == me)?;
            let full = r.group.members.len() >= ROOM;
            let new = match r.group.members.iter_mut().find(|m| m.id == peer) {
                Some(m) => !std::mem::replace(&mut m.joined, true),
                None if full => return None,
                None => {
                    r.group.members.push(Member { id: peer.into(), name: wire::name(&hello.name), hue: hello.hue % 360, relay: None, addrs: vec![], joined: true });
                    true
                }
            };
            (r.group.clone(), new)
        };
        if new {
            let name = self.st().name_of(peer);
            self.tell(json!({"t": "room-in", "conv": id, "room": group.name, "name": name}));
            self.room_tell(&group);
        }
        Some(wire::Door { id: group.id, name: group.name })
    }

    /// This PC's code was a group's: it is in it now, and hears who else is.
    pub(crate) fn room_found(&self, owner: &str, hello: &wire::Hello, door: wire::Door) {
        {
            let mut st = self.st();
            let him = Member { id: owner.into(), name: wire::name(&hello.name), hue: hello.hue % 360, relay: None, addrs: vec![], joined: true };
            let group = tidy(Group { id: door.id.clone(), name: door.name, owner: owner.into(), members: vec![him, self.as_member(&st)], ..Default::default() });
            if !fits(&group) || st.book.rooms.len() >= 50 {
                return;
            }
            match st.book.rooms.iter_mut().find(|r| r.group.id == group.id) {
                Some(r) if r.group.owner == owner => r.joined = true,
                Some(_) => return,
                None => st.book.rooms.push(store::Room { group, joined: true, muted: false }),
            }
            let chat = Chat::open(&self.disk, &door.id);
            st.chats.insert(door.id.clone(), chat);
        }
        self.touch();
        self.tell(json!({"t": "room-open", "conv": door.id}));
        self.changed();
    }

    /// Its maker adds a friend, or takes someone out.
    pub fn room_member(&self, id: &str, who: &str, add: bool) -> Result<(), String> {
        let (group, out) = {
            let mut st = self.st();
            let friend = st.book.friends.iter().find(|f| f.id == who && !f.blocked).cloned();
            let me = self.me.clone();
            let Some(r) = st.book.rooms.iter_mut().find(|r| r.group.id == id && r.group.owner == me) else { return Err("owner".into()) };
            if add {
                let f = friend.ok_or("nobody")?;
                if r.group.members.len() >= ROOM {
                    return Err("many".into());
                }
                if !r.group.members.iter().any(|m| m.id == who) {
                    r.group.members.push(Member { id: f.id, name: f.name, hue: f.hue, relay: f.relay, addrs: f.addrs, joined: false });
                }
            } else if who != me {
                r.group.members.retain(|m| m.id != who);
                r.group.mods.retain(|m| m != who);
            }
            (r.group.clone(), !add)
        };
        if out {
            self.owe(who, Frame::GroupLeave { id: id.into() });
            self.drop_stranger(who);
        } else {
            self.owe(who, Frame::GroupInvite { group: shared(&group) });
        }
        self.room_tell(&group);
        Ok(())
    }

    /// Changes a group one looks after: here when it is one's own, else its owner's PC is asked to.
    pub fn room_act(&self, id: &str, act: Act) -> Result<(), String> {
        let owner = {
            let st = self.st();
            let r = st.room(id).filter(|r| r.joined).ok_or("owner")?;
            if !st.leads(&self.me, id) || matches!(act, Act::Mod { .. }) && r.group.owner != self.me {
                return Err("owner".into());
            }
            r.group.owner.clone()
        };
        if owner == self.me {
            return self.room_do(id, act);
        }
        self.owe(&owner, Frame::GroupAct { id: id.into(), act });
        Ok(())
    }

    pub(crate) fn room_asked(&self, peer: &str, id: &str, act: Act) {
        let may = {
            let st = self.st();
            let Some(g) = st.book.rooms.iter().map(|r| &r.group).find(|g| g.id == id) else { return };
            let of_theirs = matches!(&act, Act::Out { who } if g.owner == *who || g.mods.contains(who));
            g.owner == self.me && g.mods.iter().any(|m| m == peer) && !of_theirs && !matches!(act, Act::Mod { .. })
        };
        if may {
            let _ = self.room_do(id, act);
        }
    }

    fn room_do(&self, id: &str, act: Act) -> Result<(), String> {
        if let Act::Out { who } = act {
            return self.room_member(id, &who, false);
        }
        let group = {
            let mut st = self.st();
            let me = self.me.clone();
            let g = st.book.rooms.iter_mut().map(|r| &mut r.group).find(|g| g.id == id && g.owner == me).ok_or("owner")?;
            match act {
                Act::Name { name } => g.name = wire::name(&name),
                Act::Channel { id, name, quiet } if id.is_empty() => {
                    if g.channels.len() >= CHANNELS {
                        return Err("many".into());
                    }
                    g.channels.push(Channel { id: format!("c{}", hex(&random::<4>())), name: wire::name(&name), quiet });
                }
                Act::Channel { id, name, quiet } => {
                    let c = g.channels.iter_mut().find(|c| c.id == id).ok_or("missing")?;
                    (c.name, c.quiet) = (wire::name(&name), quiet);
                }
                Act::ChannelDrop { id } => g.channels.retain(|c| c.id != id),
                Act::Mod { who, on } => {
                    g.mods.retain(|m| *m != who);
                    if on && g.members.iter().any(|m| m.id == who && m.joined) && who != g.owner {
                        g.mods.push(who);
                    }
                }
                Act::Out { .. } => {}
            }
            g.clone()
        };
        self.channels_tend(id);
        self.room_tell(&group);
        Ok(())
    }

    /// The channels there are now have a conversation each, and those that are no more leave none behind.
    fn channels_tend(&self, id: &str) {
        let (over, call) = {
            let mut st = self.st();
            let now: Vec<String> = st.convs(true).into_iter().filter(|c| c != id && base(c) == id).collect();
            for c in &now {
                if !st.chats.contains_key(c) {
                    let chat = Chat::open(&self.disk, c);
                    st.chats.insert(c.clone(), chat);
                }
            }
            let over: Vec<String> = st.chats.keys().filter(|c| *c != id && base(c) == id && !now.contains(c)).cloned().collect();
            for c in &over {
                st.forget(c);
                st.going.remove(c);
            }
            let call = st.call.as_ref().is_some_and(|c| over.contains(&c.conv));
            (over, call)
        };
        if call {
            self.call_leave();
        }
        for c in over {
            self.forget(&c);
        }
    }

    fn room_tell(&self, group: &Group) {
        for m in group.members.iter().filter(|m| m.joined && m.id != self.me) {
            self.owe(&m.id, Frame::GroupNow { group: shared(group) });
        }
        self.touch();
        self.wake.notify_one();
        self.changed();
    }

    pub fn room_answer(&self, id: &str, yes: bool) {
        let owner = {
            let mut st = self.st();
            let me = self.as_member(&st);
            let Some(r) = st.book.rooms.iter_mut().find(|r| r.group.id == id) else { return };
            let owner = r.group.owner.clone();
            if yes {
                r.joined = true;
                for m in r.group.members.iter_mut().filter(|m| m.id == me.id) {
                    *m = me.clone();
                }
                let chat = Chat::open(&self.disk, id);
                st.chats.insert(id.into(), chat);
            } else {
                st.book.rooms.retain(|r| r.group.id != id);
            }
            owner
        };
        if yes {
            self.channels_tend(id);
        }
        self.owe(&owner, if yes { Frame::GroupJoin { id: id.into() } } else { Frame::GroupLeave { id: id.into() } });
        self.touch();
        self.wake.notify_one();
        self.changed();
    }

    /// Leaves a group. Its maker leaving ends it.
    pub fn room_leave(&self, id: &str) {
        if self.st().call.as_ref().is_some_and(|c| base(&c.conv) == id) {
            self.call_leave();
        }
        let members = {
            let mut st = self.st();
            let Some(at) = st.book.rooms.iter().position(|r| r.group.id == id) else { return };
            let r = st.book.rooms.remove(at);
            let all: Vec<String> = std::iter::once(id.to_string()).chain(r.group.channels.iter().map(|c| channel(id, &c.id))).collect();
            for c in &all {
                st.forget(c);
            }
            st.book.room_codes.retain(|c| c.room != id);
            (r.group.members, all)
        };
        let (members, all) = members;
        for m in members.iter().filter(|m| m.id != self.me) {
            self.owe(&m.id, Frame::GroupLeave { id: id.into() });
        }
        for m in members {
            self.drop_stranger(&m.id);
        }
        for c in all {
            self.forget(&c);
        }
        self.touch();
        self.changed();
    }

    /// Ends the connection to someone who was only here because of a group, once they were told.
    fn drop_stranger(&self, who: &str) {
        let link = {
            let mut st = self.st();
            if st.known(who) { None } else { st.links.remove(who) }
        };
        if let Some(l) = link {
            self.lost(who, true);
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(800)).await;
                l.conn.close(link::BYE, b"");
            });
        }
    }

    pub(crate) fn room_invited(&self, peer: &str, group: Group) {
        if group.owner != peer || !fits(&group) || !group.members.iter().any(|m| m.id == self.me) {
            return;
        }
        let group = tidy(group);
        let id = group.id.clone();
        let mut came = vec![];
        let (new, name, room) = {
            let mut st = self.st();
            // only a friend may ask
            if !st.friend(peer) {
                return;
            }
            let name = st.name_of(peer);
            let room = group.name.clone();
            if let Some(r) = st.book.rooms.iter_mut().find(|r| r.group.id == group.id) {
                if r.group.owner == peer {
                    // (it may come again when one has said yes already)
                    came = in_now(&r.group, &group, &self.me);
                    r.group = group;
                }
                (false, name, room)
            } else if st.book.rooms.len() < 50 {
                st.book.rooms.push(store::Room { group, joined: false, muted: false });
                (true, name, room)
            } else {
                return;
            }
        };
        self.touch();
        if new {
            self.tell(json!({"t": "room", "from": peer, "name": name, "room": room}));
        }
        self.came_in(&id, &came);
        self.changed();
    }

    pub(crate) fn room_now(&self, peer: &str, group: Group) {
        if group.owner != peer || !fits(&group) {
            return;
        }
        let group = tidy(group);
        let id = group.id.clone();
        // a list without this PC: it was taken out, the same as being told in the ordinary way
        if !group.members.iter().any(|m| m.id == self.me) {
            if self.st().book.rooms.iter().any(|r| r.group.id == id && r.group.owner == peer) {
                self.room_left(peer, &id);
            }
            return;
        }
        let (gone, new): (Vec<String>, Vec<String>) = {
            let mut st = self.st();
            let Some(r) = st.book.rooms.iter_mut().find(|r| r.group.id == group.id && r.group.owner == peer) else { return };
            let new = in_now(&r.group, &group, &self.me);
            let gone = r.group.members.iter().filter(|m| !group.members.iter().any(|n| n.id == m.id)).map(|m| m.id.clone()).collect();
            r.group = group;
            (gone, new)
        };
        for g in gone {
            self.drop_stranger(&g);
        }
        self.channels_tend(&id);
        self.came_in(&id, &new);
        self.touch();
        self.wake.notify_one();
        self.changed();
    }

    /// Those who came in at the same moment as this was written get it too: that they are in is only heard of now.
    fn came_in(&self, id: &str, new: &[String]) {
        const MOMENT: u64 = 120_000;
        if new.is_empty() {
            return;
        }
        let mine: Vec<(String, String)> = {
            let st = self.st();
            let Some(r) = st.room(id).filter(|r| r.joined) else { return };
            let convs = std::iter::once(id.to_string()).chain(r.group.channels.iter().map(|c| channel(id, &c.id)));
            let since = now().saturating_sub(MOMENT);
            convs.flat_map(|c| st.chats.get(&c).into_iter().flat_map(|x| x.recent()).filter(|m| m.from.is_empty() && !m.gone && m.call.is_none() && m.at >= since).map(|m| (c.clone(), m.id.clone())).collect::<Vec<_>>()).collect()
        };
        for (c, m) in &mine {
            self.also_to(c, m, new);
        }
        if !mine.is_empty() {
            new.iter().for_each(|p| self.flush(p));
        }
    }

    pub(crate) fn room_joined(&self, peer: &str, id: &str) {
        let group = {
            let mut st = self.st();
            let me = self.me.clone();
            let Some(r) = st.book.rooms.iter_mut().find(|r| r.group.id == id && r.group.owner == me) else { return };
            let Some(m) = r.group.members.iter_mut().find(|m| m.id == peer) else { return };
            m.joined = true;
            r.group.clone()
        };
        self.room_tell(&group);
        self.came_in(id, &[peer.to_string()]);
    }

    pub(crate) fn room_left(&self, peer: &str, id: &str) {
        let mut tell = None;
        {
            let mut st = self.st();
            let me = self.me.clone();
            let Some(at) = st.book.rooms.iter().position(|r| r.group.id == id) else { return };
            let r = &mut st.book.rooms[at];
            if r.group.owner == peer {
                // its maker ended it, or took this PC out: what was written stays readable
                if r.joined {
                    r.group.members.iter_mut().filter(|m| m.id != me).for_each(|m| m.joined = false);
                    r.group.members.retain(|m| m.id == me);
                } else {
                    st.book.rooms.remove(at);
                }
            } else {
                r.group.members.retain(|m| m.id != peer);
                r.group.mods.retain(|m| m != peer);
                if r.group.owner == me {
                    tell = Some(r.group.clone());
                }
            }
        }
        self.drop_stranger(peer);
        match tell {
            Some(g) => self.room_tell(&g),
            None => {
                self.touch();
                self.changed();
            }
        }
    }

    /// A friend is online: the groups this PC looks after are told again, in case they missed it.
    pub(crate) fn rooms_arrived(&self, peer: &str) {
        let frames: Vec<Frame> = {
            let st = self.st();
            st.book
                .rooms
                .iter()
                .filter(|r| r.group.owner == self.me)
                .filter_map(|r| {
                    let m = r.group.members.iter().find(|m| m.id == peer)?;
                    Some(if m.joined { Frame::GroupNow { group: shared(&r.group) } } else { Frame::GroupInvite { group: shared(&r.group) } })
                })
                .collect()
        };
        for f in frames {
            self.send(peer, f);
        }
    }
}

/// Who is in the group now and was not before.
fn in_now(was: &Group, is: &Group, me: &str) -> Vec<String> {
    is.members.iter().filter(|m| m.joined && m.id != me && !was.members.iter().any(|o| o.id == m.id && o.joined)).map(|m| m.id.clone()).collect()
}

/// The group as others are told of it: never redistribute raw member IPs to third parties, and share a relay URL only once they joined.
fn shared(g: &Group) -> Group {
    let mut g = g.clone();
    for m in &mut g.members {
        m.addrs.clear();
        if !m.joined {
            m.relay = None;
        }
    }
    g
}

#[cfg(test)]
mod tests {
    use super::*;

    fn person(id: &str, joined: bool) -> Member {
        Member { id: id.into(), name: "x".into(), hue: 0, relay: None, addrs: vec![], joined }
    }

    /// Nobody is online here: what matters is for whom a message was put down.
    #[tokio::test(flavor = "multi_thread")]
    async fn what_is_written_while_somebody_comes_in_is_for_them_too() {
        let dir = std::env::temp_dir().join(format!("mooncall-r-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("book.json"), r#"{"name":"Can","helpers":"off"}"#).unwrap();
        let disk = Disk { dir: dir.clone(), read: |p| std::fs::read(p).ok(), write: |p, b| std::fs::write(p, b) };
        let e = Engine::start(Config { hide: false, disk, downloads: dir.join("down"), name: "Can".into(), sink: Box::new(|_| {}) }).await.unwrap();
        let id = || hex(iroh::SecretKey::from_bytes(&random::<32>()).public().as_bytes());
        let (a, b, me) = (id(), id(), e.me.clone());
        e.st().book.friends.push(store::Friend { id: a.clone(), name: "Ada".into(), ..Default::default() });
        let side = Channel { id: "c0123abcd".into(), name: "side".into(), quiet: false };
        let group = |g: &str, i_am: bool, b_is: bool| Group { id: g.into(), name: "Moon crew".into(), owner: a.clone(), members: vec![person(&a, true), person(&me, i_am), person(&b, b_is)], channels: vec![side.clone()], ..Default::default() };
        let new = || {
            let g = format!("g-{}", hex(&random::<16>()));
            e.room_invited(&a, group(&g, false, false));
            e.room_answer(&g, true);
            g
        };
        let whom = |conv: &str, id: &str| e.page(conv, None).into_iter().find(|m| m.id == id).unwrap().to;

        // told in the ordinary way, in the first conversation and in a channel
        let g = new();
        let c = channel(&g, &side.id);
        let (m, n) = (e.say(&g, "early", None).unwrap(), e.say(&c, "early", None).unwrap());
        assert_eq!(m.to, std::slice::from_ref(&a));
        e.room_now(&a, group(&g, true, true));
        assert_eq!((whom(&g, &m.id), whom(&c, &n.id)), (vec![a.clone(), b.clone()], vec![a.clone(), b.clone()]));

        // told by the invitation, which came once more
        let g = new();
        let m = e.say(&g, "early", None).unwrap();
        e.room_invited(&a, group(&g, false, true));
        e.room_now(&a, group(&g, true, true));
        assert_eq!(whom(&g, &m.id), [a.clone(), b.clone()]);

        // told at the very moment it is written, a little earlier or later each time
        let g = new();
        for i in 0..1500u32 {
            e.room_now(&a, group(&g, true, false));
            let start = std::sync::Barrier::new(2);
            let m = std::thread::scope(|s| {
                let w = s.spawn(|| {
                    start.wait();
                    e.say(&g, "early", None).unwrap()
                });
                start.wait();
                let t = Instant::now();
                while t.elapsed() < Duration::from_nanos((i % 100 * 200) as u64) {
                    std::hint::spin_loop();
                }
                e.room_now(&a, group(&g, true, true));
                w.join().unwrap()
            });
            let to = e.st().chats.get_mut(&g).and_then(|c| c.find(&e.disk, &m.id)).unwrap().to;
            assert_eq!(to, [a.clone(), b.clone()], "round {i}");
        }
        // taken out by the owner: what was written stays readable, nobody else is listed, and it is no invitation
        let kicked = Group { id: g.clone(), name: "Moon crew".into(), owner: a.clone(), members: vec![person(&a, true), person(&b, true)], ..Default::default() };
        e.room_now(&a, kicked);
        let left = e.st().room(&g).map(|r| (r.joined, r.group.members.iter().map(|m| m.id.clone()).collect::<Vec<_>>())).unwrap();
        assert_eq!(left, (true, vec![me.clone()]));
        assert!(e.page(&g, None).iter().any(|m| m.text == "early"));
        // invalid relay/addrs in tidy are stripped
        let mut dirty = group(&g, true, true);
        dirty.members[0].relay = Some("not a relay url".into());
        dirty.members[0].addrs = vec!["127.0.0.1:4433".into(), "junk".into()];
        let clean = tidy(dirty);
        assert!(clean.members[0].relay.is_none());
        assert_eq!(clean.members[0].addrs, ["127.0.0.1:4433"]);
        // shared() strips raw IP addresses for both joined and unjoined members while keeping relay only for joined members
        let mut raw_group = group(&g, true, false);
        raw_group.members[0].relay = Some("https://relay.example.org/".into());
        raw_group.members[0].addrs = vec!["203.0.113.1:4433".into()];
        raw_group.members[2].relay = Some("https://relay2.example.org/".into());
        raw_group.members[2].addrs = vec!["198.51.100.2:4433".into()];
        let out = shared(&raw_group);
        assert!(out.members.iter().all(|m| m.addrs.is_empty()));
        assert_eq!(out.members[0].relay.as_deref(), Some("https://relay.example.org/"));
        assert!(out.members[2].relay.is_none());
        e.stop().await;
        let _ = std::fs::remove_dir_all(&dir);
    }
}

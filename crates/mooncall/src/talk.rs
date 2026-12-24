//! Messages: written, on their way, arrived, looked at, answered with a sign, taken back.

use super::*;
use store::{CallNote, FileInfo, Message, Way};

/// No more than this is kept above one conversation; the oldest goes.
const PINS: usize = 50;

impl Engine {
    fn put(&self, conv: &str, m: Message) {
        let mut st = self.st();
        let e = st.chats.remove(conv);
        let mut chat = e.unwrap_or_else(|| Chat::open(&self.disk, conv));
        // Asked here, with the conversation held: when both PCs call each other at once there are two connections for a moment, and a
        // message that came over both was put down twice.
        let new = !chat.has(&m.id);
        if new {
            chat.push(&self.disk, m.clone());
        }
        st.chats.insert(conv.into(), chat);
        if !new {
            return;
        }
        let (muted, name) = (st.muted(conv), if m.from.is_empty() { String::new() } else { st.name_of(&m.from) });
        let room = st.book.rooms.iter().find(|r| r.group.id == conv).map(|r| r.group.name.clone());
        drop(st);
        self.touch();
        self.tell(json!({"t": "msg", "conv": conv, "msg": m, "muted": muted, "name": name, "room": room}));
        self.changed();
    }

    /// Changes a message wherever it is and shows it anew. False when there is none.
    pub(crate) fn edit(&self, conv: &str, id: &str, f: impl FnOnce(&mut Message)) -> bool {
        let mut st = self.st();
        let Some(chat) = st.chats.get_mut(conv) else { return false };
        let (mut was, mut is) = (None, None);
        let found = chat.change(&self.disk, id, |m| {
            was = Some(m.clone());
            f(m);
            is = Some(m.clone());
        });
        drop(st);
        if was != is {
            self.touch();
            self.tell(json!({"t": "edit", "conv": conv, "msg": is}));
        }
        found
    }

    pub(crate) fn write(&self, conv: &str, text: String, re: Option<String>, file: Option<FileInfo>, gift: Option<side::Gift>) -> Result<Message, String> {
        let to = {
            let st = self.st();
            st.people(&self.me, conv)
        };
        if to.is_empty() {
            return Err("nobody".into());
        }
        let m = Message { id: new_id(), at: now(), text, re: re.filter(|r| store::plain_id(r)), file, gift, to: to.clone(), ..Default::default() };
        self.put(conv, m.clone());
        for p in to {
            self.flush(&p);
            // someone who is away may just have come online
            self.st().dial.remove(&p);
        }
        self.wake.notify_one();
        Ok(m)
    }

    pub fn say(&self, conv: &str, text: &str, re: Option<String>) -> Result<Message, String> {
        let text = wire::text(text);
        if text.is_empty() {
            return Err("empty".into());
        }
        self.write(conv, text, re, None, None)
    }

    /// Offers a file. It moves when they say yes.
    pub fn offer(&self, conv: &str, path: &str) -> Result<Message, String> {
        let p = std::path::Path::new(path);
        let (size, stamp) = files::stamp(p).ok_or("missing")?;
        if size > files::LARGEST {
            return Err("large".into());
        }
        if size == 0 {
            return Err("empty".into());
        }
        let name = files::safe_name(p.file_name().and_then(|n| n.to_str()).unwrap_or("file"));
        let danger = files::risky(&name);
        self.write(conv, String::new(), None, Some(FileInfo { name, size, path: Some(path.into()), danger, stamp: Some(stamp), ..Default::default() }), None)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn said(&self, peer: &str, id: String, group: Option<String>, at: u64, text: String, re: Option<String>, file: Option<wire::Offer>, gift: Option<side::Gift>) {
        let conv = self.st().conv(&self.me, peer, group.as_deref());
        let Some(conv) = conv else { return };
        if !store::plain_id(&id) {
            return;
        }
        let old = self.st().chats.get(&conv).is_some_and(|c| c.has(&id));
        if !old {
            let text = wire::text(&text);
            let file = file.map(|f| {
                let name = files::safe_name(&f.name);
                FileInfo { danger: files::risky(&name), name, size: f.size, way: if f.size == 0 || f.size > files::LARGEST { Way::Refused } else { Way::Offered }, ..Default::default() }
            });
            let gift = gift.filter(|g| !text.is_empty() && side::gift_ok(g)).map(|g| side::Gift { name: text.replace('\n', " ").chars().take(80).collect(), ..g });
            if text.is_empty() && file.is_none() {
                return;
            }
            // their clock may be wrong; a message is never from tomorrow, and never before the last one read
            let read = self.st().book.read.get(&conv).copied().unwrap_or(0);
            let at = at.min(now()).max(read + 1);
            self.put(&conv, Message { id: id.clone(), from: peer.into(), at, text, re: re.filter(|r| store::plain_id(r)), file, gift, ..Default::default() });
            // on this disk before the other PC lets go of it
            self.flush_disk();
        }
        self.send(peer, Frame::Got { id });
    }

    pub(crate) fn got(&self, peer: &str, id: &str) {
        let convs = {
            let mut st = self.st();
            if let Some(l) = st.links.get_mut(peer) {
                l.flying.remove(id);
            }
            st.convs_with(&self.me, peer)
        };
        for c in convs {
            if self.edit(&c, id, |m| {
                if m.from.is_empty() && m.to.iter().any(|t| t == peer) && !m.got.iter().any(|g| g == peer) {
                    m.got.push(peer.into());
                }
            }) {
                break;
            }
        }
        self.flush(peer);
    }

    /// Everything in this conversation has been looked at.
    pub fn read(&self, conv: &str) {
        let last = {
            let mut st = self.st();
            let Some(chat) = st.chats.get(conv) else { return };
            let was = st.book.read.get(conv).copied().unwrap_or(0);
            let theirs = chat.recent().rev().find(|m| !m.from.is_empty() && m.call.is_none()).map(|m| (m.from.clone(), m.id.clone(), m.at));
            let newest = chat.recent().next_back().map(|m| m.at).unwrap_or(0);
            if newest <= was {
                return;
            }
            st.book.read.insert(conv.into(), newest);
            theirs.filter(|(_, _, at)| *at > was)
        };
        if let Some((_, id, _)) = last {
            let people = self.st().people(&self.me, conv);
            for p in people {
                self.owe(&p, Frame::Seen { id: id.clone() });
            }
        }
        self.touch();
        self.changed();
    }

    /// `id` is the newest message they have seen, whoever wrote it: all of ours up to it are seen.
    pub(crate) fn seen(&self, peer: &str, id: &str) {
        let mut told = vec![];
        {
            let mut st = self.st();
            for c in st.convs_with(&self.me, peer) {
                let Some(chat) = st.chats.get_mut(&c) else { continue };
                if !chat.has(id) {
                    continue;
                }
                let at = chat.recent().find(|m| m.id == id).map(|m| m.at).unwrap_or(0);
                chat.recent_mut(|m| {
                    let new = m.from.is_empty() && m.at <= at && m.got.iter().any(|g| g == peer) && !m.seen.iter().any(|s| s == peer);
                    if new {
                        m.seen.push(peer.into());
                        told.push(json!({"t": "edit", "conv": c, "msg": m}));
                    }
                    new
                });
                break;
            }
        }
        for t in told {
            self.tell(t);
        }
        self.touch();
    }

    pub fn typing(&self, conv: &str) {
        let (people, group) = {
            let st = self.st();
            (st.people(&self.me, conv), st.book.rooms.iter().any(|r| r.group.id == conv).then(|| conv.to_string()))
        };
        for p in people {
            self.send(&p, Frame::Typing { group: group.clone() });
        }
    }

    pub fn react(&self, conv: &str, id: &str, emoji: &str) {
        let emoji = sign(emoji);
        let me = self.me.clone();
        if self.edit(conv, id, |m| {
            if emoji.is_empty() { m.react.remove(&me); } else { m.react.insert(me, emoji.clone()); }
        }) {
            let people = self.st().people(&self.me, conv);
            for p in people {
                self.owe(&p, Frame::React { id: id.into(), emoji: emoji.clone() });
            }
        }
    }

    pub(crate) fn reacted(&self, peer: &str, id: &str, emoji: &str) {
        let emoji = sign(emoji);
        let convs = self.st().convs_with(&self.me, peer);
        for c in convs {
            if self.edit(&c, id, |m| {
                if emoji.is_empty() { m.react.remove(peer); } else { m.react.insert(peer.into(), emoji.clone()); }
            }) {
                break;
            }
        }
    }

    /// Keeps a message above the conversation, for everybody in it.
    pub fn pin(&self, conv: &str, id: &str, on: bool) {
        if self.pin_here(conv, id, on) {
            let people = self.st().people(&self.me, conv);
            for p in people {
                self.owe(&p, Frame::Pin { id: id.into(), on });
            }
        }
    }

    pub(crate) fn pinned(&self, peer: &str, id: &str, on: bool) {
        let convs = self.st().convs_with(&self.me, peer);
        for c in convs {
            if self.pin_here(&c, id, on) {
                break;
            }
        }
    }

    fn pin_here(&self, conv: &str, id: &str, on: bool) -> bool {
        let mut is = false;
        if !self.edit(conv, id, |m| {
            m.pin = on && !m.gone && m.call.is_none();
            is = m.pin;
        }) {
            return false;
        }
        let over = {
            let mut st = self.st();
            let l = st.book.pins.entry(conv.into()).or_default();
            l.retain(|x| x != id);
            if is {
                l.push(id.into());
            }
            (l.len() > PINS).then(|| l.remove(0))
        };
        if let Some(o) = over {
            self.edit(conv, &o, |m| m.pin = false);
        }
        self.touch();
        true
    }

    /// What is kept above a conversation, the newest first.
    pub fn pins(&self, conv: &str) -> Vec<Message> {
        let mut st = self.st();
        let ids = st.book.pins.get(conv).cloned().unwrap_or_default();
        let Some(chat) = st.chats.get_mut(conv) else { return vec![] };
        ids.iter().rev().filter_map(|id| chat.find(&self.disk, id)).filter(|m| m.pin).collect()
    }

    /// Takes a message back: one's own everywhere, someone else's only here.
    pub fn take_back(&self, conv: &str, id: &str) {
        let (mut mine, mut has) = (false, vec![]);
        self.edit(conv, id, |m| {
            mine = m.from.is_empty();
            has = std::mem::take(&mut m.to);
            clear(m);
        });
        if mine {
            for p in has {
                self.file_end(&p, id);
                self.owe(&p, Frame::Gone { id: id.into() });
            }
        }
    }

    pub(crate) fn taken_back(&self, peer: &str, id: &str) {
        let convs = self.st().convs_with(&self.me, peer);
        for c in convs {
            if self.edit(&c, id, |m| {
                if m.from == peer {
                    clear(m);
                }
            }) {
                break;
            }
        }
    }

    pub fn page(&self, conv: &str, before: Option<&str>) -> Vec<Message> {
        let mut st = self.st();
        st.chats.get_mut(conv).map(|c| c.before(&self.disk, before, 60)).unwrap_or_default()
    }

    /// A line in the conversation about a call.
    pub(crate) fn note_call(&self, conv: &str, from: &str, kind: &str, secs: u64) {
        let known = self.st().chats.contains_key(conv);
        if known {
            self.put(conv, Message { id: new_id(), from: from.into(), at: now(), call: Some(CallNote { kind: kind.into(), secs }), ..Default::default() });
        }
    }
}

/// One emoji, or nothing.
pub(crate) fn sign(s: &str) -> String {
    let s: String = s.chars().take(12).collect();
    if s.chars().any(|c| c.is_ascii() || c.is_control()) { String::new() } else { s }
}

fn clear(m: &mut Message) {
    m.gone = true;
    m.text.clear();
    m.file = None;
    m.gift = None;
    m.re = None;
    m.react.clear();
    m.pin = false;
}

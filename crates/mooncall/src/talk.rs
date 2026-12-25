//! Messages: written, on their way, arrived, looked at, answered with a sign, written anew, taken back; those that go by
//! themselves, those that are sent later, and finding one again.

use super::*;
use store::{CallNote, FileInfo, Later, Message, Way};
use wire::Said;

/// No more than this is kept above one conversation; the oldest goes.
const PINS: usize = 50;
/// The longest a message that goes by itself may stay.
const FADE: u64 = 90 * 24 * 3600;
/// One that goes by itself and still waits for somebody waits this much longer.
const LATE: u64 = 7 * 24 * 3600 * 1000;
/// The most messages waiting for their time.
const LATER: usize = 100;
/// The picture beside an address.
const PIC: usize = 48 * 1024;

/// What of a message goes to the others.
pub(crate) fn as_said(m: &Message, group: Option<String>) -> Said {
    Said {
        id: m.id.clone(),
        group,
        at: m.at,
        text: m.text.clone(),
        re: m.re.clone(),
        file: m.file.as_ref().map(|f| wire::Offer { name: f.name.clone(), size: f.size }),
        gift: m.gift.clone(),
        fwd: m.fwd,
        fade: m.until.saturating_sub(m.at) / 1000,
        link: m.link.clone(),
    }
}

/// The words as they are looked for: `I` and `ı` are an `i`, and somebody without a Turkish keyboard finds `ş` with `s`.
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'I' | 'İ' | 'ı' => 'i',
            c => c,
        }.to_lowercase())
        .map(|c| match c {
            'ş' => 's', 'ğ' => 'g', 'ü' | 'û' => 'u', 'ö' => 'o', 'ç' => 'c', 'â' => 'a', 'î' => 'i',
            c => c,
        })
        .collect()
}

/// An address as its sender saw it, when it is one that stands in the message.
fn tidy_link(l: wire::Link, text: &str) -> Option<wire::Link> {
    let line = |s: &str, n: usize| wire::text(s).split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect::<String>();
    let web = l.url.starts_with("https://") || l.url.starts_with("http://");
    let title = line(&l.title, 140);
    let pic = if l.pic.len() <= PIC && look::unb64(&l.pic).is_some_and(|b| look::fine(&b)) { l.pic } else { String::new() };
    (web && l.url.len() <= 2000 && text.contains(&l.url) && !title.is_empty()).then(|| wire::Link { about: line(&l.about, 240), title, pic, url: l.url })
}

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
            if m.until > 0 {
                st.book.fading.push((conv.into(), m.id.clone(), m.until));
            }
        }
        st.chats.insert(conv.into(), chat);
        if !new {
            return;
        }
        let (muted, name) = (st.muted(conv), if m.from.is_empty() { String::new() } else { st.name_of(&m.from) });
        let room = st.room_name(conv);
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

    /// Sends what `m` says; who it is for and when is filled in here.
    pub(crate) fn write(&self, conv: &str, m: Message) -> Result<Message, String> {
        let (mut to, fade) = {
            let st = self.st();
            if !st.may_write(&self.me, conv) {
                return Err("quiet".into());
            }
            (st.people(&self.me, conv), st.book.fade.get(conv).copied().unwrap_or(0))
        };
        if to.is_empty() {
            return Err("nobody".into());
        }
        let at = now();
        let m = Message { id: new_id(), at, re: m.re.filter(|r| store::plain_id(r)), to: to.clone(), until: if fade > 0 { at + fade * 1000 } else { 0 }, ..m };
        self.put(conv, m.clone());
        // Who came into the group between the asking and the putting down was told of neither here nor in `came_in`, and never got it.
        let late: Vec<String> = self.st().people(&self.me, conv).into_iter().filter(|p| !to.contains(p)).collect();
        if !late.is_empty() {
            self.also_to(conv, &m.id, &late);
            to.extend(late);
        }
        for p in to {
            self.flush(&p);
            // someone who is away may just have come online
            self.st().dial.remove(&p);
        }
        self.wake.notify_one();
        Ok(m)
    }

    /// One's own message is for these as well.
    pub(crate) fn also_to(&self, conv: &str, id: &str, who: &[String]) {
        self.edit(conv, id, |m| who.iter().for_each(|p| if !m.to.contains(p) { m.to.push(p.clone()) }));
    }

    pub fn say(&self, conv: &str, text: &str, re: Option<String>) -> Result<Message, String> {
        self.say_with(conv, text, re, None)
    }
    /// With what an address in it leads to.
    pub fn say_with(&self, conv: &str, text: &str, re: Option<String>, link: Option<wire::Link>) -> Result<Message, String> {
        let text = wire::text(text);
        if text.is_empty() {
            return Err("empty".into());
        }
        self.write(conv, Message { link: link.and_then(|l| tidy_link(l, &text)), text, re, ..Default::default() })
    }

    /// Writes one's own message anew, for everybody who has it or will.
    pub fn reword(&self, conv: &str, id: &str, text: &str) -> Result<(), String> {
        let text = wire::text(text);
        if text.is_empty() {
            return Err("empty".into());
        }
        let (at, mut to) = (now(), None);
        self.edit(conv, id, |m| {
            if m.from.is_empty() && !m.gone && m.file.is_none() && m.gift.is_none() && m.call.is_none() {
                let same = m.text == text;
                to = Some(if same { vec![] } else { m.to.clone() });
                if !same {
                    m.link = m.link.take().filter(|l| text.contains(&l.url));
                    (m.text, m.edited) = (text.clone(), at);
                }
            }
        });
        for p in to.ok_or("owner")? {
            self.owe(&p, Frame::Edit { id: id.into(), text: text.clone(), at });
        }
        Ok(())
    }

    pub(crate) fn reworded(&self, peer: &str, id: &str, text: &str, at: u64) {
        let text = wire::text(text);
        if text.is_empty() {
            return;
        }
        let convs = self.st().convs_with(&self.me, peer);
        for c in convs {
            if self.edit(&c, id, |m| {
                if m.from == peer && !m.gone && at > m.edited && m.file.is_none() && m.gift.is_none() && m.call.is_none() {
                    m.link = m.link.take().filter(|l| text.contains(&l.url));
                    (m.text, m.edited) = (text.clone(), at);
                }
            }) {
                break;
            }
        }
    }

    /// Sends a message on to somebody else. Who wrote it first is not told.
    pub fn forward(&self, conv: &str, id: &str, to: &str) -> Result<Message, String> {
        let m = {
            let mut st = self.st();
            st.chats.get_mut(conv).and_then(|c| c.find(&self.disk, id)).filter(|m| !m.gone && m.call.is_none()).ok_or("missing")?
        };
        match m.file {
            Some(f) => {
                let path = f.path.filter(|p| std::path::Path::new(p).is_file()).ok_or("missing")?;
                self.offer_with(to, &path, true)
            }
            None => self.write(to, Message { text: m.text, gift: m.gift, link: m.link, fwd: true, ..Default::default() }),
        }
    }

    /// Finds messages with these words, the newest first; in one conversation, or in all of them.
    pub fn find(&self, conv: Option<&str>, words: &str, most: usize) -> Vec<Value> {
        let words: Vec<String> = fold(words).split_whitespace().map(String::from).collect();
        if words.is_empty() {
            return vec![];
        }
        let fits = |m: &Message| {
            if m.gone || m.call.is_some() {
                return false;
            }
            let t = fold(&format!("{} {}", m.text, m.file.as_ref().map_or("", |f| &f.name)));
            words.iter().all(|w| t.contains(w.as_str()))
        };
        let mut out: Vec<(String, Message)> = vec![];
        let mut read: Vec<(String, String)> = vec![];
        {
            let st = self.st();
            for (c, chat) in st.chats.iter().filter(|c| conv.is_none_or(|v| v == c.0)) {
                let (here, more) = chat.sift(fits);
                out.extend(here.into_iter().map(|m| (c.clone(), m.1)));
                read.extend(more.into_iter().map(|p| (c.clone(), p)));
            }
        }
        // the older pages, from the disk and not kept in memory: nobody waits for that but who asked
        for (c, p) in read {
            if conv.is_some() && out.len() >= most {
                break;
            }
            out.extend(self.disk.load::<Vec<Message>>(&p).unwrap_or_default().into_iter().rev().filter(|m| fits(m)).map(|m| (c.clone(), m)));
        }
        out.sort_by_key(|(_, m)| std::cmp::Reverse(m.at));
        out.truncate(most);
        out.into_iter().map(|(c, mut m)| { m.gift = m.gift.map(|g| side::Gift { code: String::new(), ..g }); if let Some(l) = &mut m.link { l.pic.clear(); } json!({"conv": c, "msg": m}) }).collect()
    }

    /// The conversation from an old message on, with some before it.
    pub fn since(&self, conv: &str, id: &str) -> Vec<Message> {
        self.st().chats.get_mut(conv).map(|c| c.since(&self.disk, id, 20)).unwrap_or_default()
    }

    // ---- those that go by themselves ----

    /// How long messages written from now on stay here, for everybody in it; 0: as long as one keeps them.
    pub fn set_fade(&self, conv: &str, secs: u64) -> Result<(), String> {
        let (people, group) = {
            let st = self.st();
            if st.room(conv).is_some() && !st.leads(&self.me, conv) {
                return Err("owner".into());
            }
            (st.people(&self.me, conv), st.room(conv).is_some().then(|| conv.to_string()))
        };
        let secs = secs.min(FADE);
        if self.fade_here(conv, "", secs) {
            for p in people {
                self.owe(&p, Frame::Fade { group: group.clone(), secs });
            }
        }
        Ok(())
    }

    pub(crate) fn fades(&self, peer: &str, group: Option<String>, secs: u64) {
        let conv = {
            let st = self.st();
            st.conv(&self.me, peer, group.as_deref()).filter(|c| group.is_none() || st.leads(peer, c))
        };
        if let Some(c) = conv {
            self.fade_here(&c, peer, secs.min(FADE));
        }
    }

    fn fade_here(&self, conv: &str, from: &str, secs: u64) -> bool {
        {
            let mut st = self.st();
            if st.book.fade.get(conv).copied().unwrap_or(0) == secs {
                return false;
            }
            if secs == 0 { st.book.fade.remove(conv) } else { st.book.fade.insert(conv.into(), secs) };
        }
        self.note_call(conv, from, "fade", secs);
        self.touch();
        true
    }

    // ---- those that are sent later ----

    pub fn later(&self, conv: &str, text: &str, at: u64, re: Option<String>) -> Result<(), String> {
        let text = wire::text(text);
        if text.is_empty() {
            return Err("empty".into());
        }
        if at <= now() {
            return Err("old".into());
        }
        {
            let mut st = self.st();
            if st.people(&self.me, conv).is_empty() {
                return Err("nobody".into());
            }
            if st.book.later.len() >= LATER {
                return Err("many".into());
            }
            st.book.later.push(Later { id: new_id(), conv: conv.into(), at, text, re });
            st.book.later.sort_by_key(|l| l.at);
        }
        self.touch();
        self.changed();
        Ok(())
    }

    /// Not to be sent any more; what it said is given back.
    pub fn later_drop(&self, id: &str) -> Option<Later> {
        let l = {
            let mut st = self.st();
            let at = st.book.later.iter().position(|l| l.id == id)?;
            st.book.later.remove(at)
        };
        self.touch();
        self.changed();
        Some(l)
    }

    /// What is due is done: messages go out, others go away. Asked now and then by the app.
    pub fn time_due(&self) {
        let t = now();
        let (send, gone) = {
            let mut st = self.st();
            let b = &mut st.book;
            if b.later.first().is_none_or(|l| l.at > t) && b.fading.iter().all(|f| f.2 > t) {
                return;
            }
            let n = b.later.iter().take_while(|l| l.at <= t).count();
            let send: Vec<Later> = b.later.drain(..n).collect();
            let (due, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut b.fading).into_iter().partition(|f| f.2 <= t);
            b.fading = stay;
            let mut gone: HashMap<String, Vec<String>> = HashMap::new();
            for (c, id, until) in due {
                let Some(m) = st.chats.get_mut(&c).and_then(|x| x.find(&self.disk, &id)) else { continue };
                // one that somebody does not have yet is not taken from them
                if m.from.is_empty() && m.to.iter().any(|p| !m.got.contains(p)) && until + LATE > t {
                    st.book.fading.push((c, id, (t + 3_600_000).min(until + LATE)));
                    continue;
                }
                if let Some(x) = st.chats.get_mut(&c) {
                    x.drop(&self.disk, &id);
                }
                if let Some(p) = st.book.pins.get_mut(&c) {
                    p.retain(|x| *x != id);
                }
                gone.entry(c).or_default().push(id);
            }
            (send, gone)
        };
        for l in send {
            if self.say(&l.conv, &l.text, l.re.clone()).is_err() {
                self.tell(json!({"t": "later-not", "conv": l.conv, "text": l.text}));
            }
        }
        for (c, ids) in gone {
            self.tell(json!({"t": "drop", "conv": c, "ids": ids}));
        }
        self.touch();
        self.changed();
    }

    /// Offers a file. It moves when they say yes.
    pub fn offer(&self, conv: &str, path: &str) -> Result<Message, String> {
        self.offer_with(conv, path, false)
    }
    fn offer_with(&self, conv: &str, path: &str, fwd: bool) -> Result<Message, String> {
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
        self.write(conv, Message { file: Some(FileInfo { name, size, path: Some(path.into()), danger, stamp: Some(stamp), ..Default::default() }), fwd, ..Default::default() })
    }

    pub(crate) fn said(&self, peer: &str, s: Said) {
        let Said { id, group, at, text, re, file, gift, fwd, fade, link } = s;
        let (conv, may) = {
            let st = self.st();
            let c = st.conv(&self.me, peer, group.as_deref());
            let may = c.as_ref().is_some_and(|c| st.may_write(peer, c));
            (c, may)
        };
        let Some(conv) = conv else { return };
        if !store::plain_id(&id) {
            return;
        }
        let old = self.st().chats.get(&conv).is_some_and(|c| c.has(&id));
        if !old && may {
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
            let until = if fade > 0 { now() + fade.min(FADE) * 1000 } else { 0 };
            let link = link.and_then(|l| tidy_link(l, &text));
            self.put(&conv, Message { id: id.clone(), from: peer.into(), at, text, re: re.filter(|r| store::plain_id(r)), file, gift, fwd, until, link, ..Default::default() });
            // on this disk before the other PC lets go of it
            self.flush_disk();
        }
        // (what came as a letter is answered with one)
        if !self.send(peer, Frame::Got { id: id.clone() }) {
            self.owe(peer, Frame::Got { id });
        }
    }

    pub(crate) fn got(&self, peer: &str, id: &str) {
        let convs = {
            let mut st = self.st();
            if let Some(l) = st.links.get_mut(peer) {
                l.flying.remove(id);
            }
            if let Some(p) = st.book.posted.get_mut(peer) {
                p.remove(id);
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
            theirs.filter(|(_, _, at)| *at > was && !st.book.unseen && !st.book.quiet_read)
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
            if st.book.quiet_read {
                return;
            }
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
            if st.book.unseen {
                return;
            }
            (st.people(&self.me, conv), st.room(conv).is_some().then(|| conv.to_string()))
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

    /// Takes a message back: one's own everywhere, someone else's only here; in a group one looks after, everybody's everywhere.
    pub fn take_back(&self, conv: &str, id: &str) {
        let (mut all, mut has) = {
            let st = self.st();
            (st.leads(&self.me, conv), st.people(&self.me, conv))
        };
        self.edit(conv, id, |m| {
            if m.from.is_empty() {
                all = true;
                has = std::mem::take(&mut m.to);
            }
            clear(m);
        });
        if all {
            for p in has {
                self.file_end(&p, id);
                self.owe(&p, Frame::Gone { id: id.into() });
            }
        }
    }

    pub(crate) fn taken_back(&self, peer: &str, id: &str) {
        let convs = self.st().convs_with(&self.me, peer);
        for c in convs {
            let leads = self.st().leads(peer, &c);
            if self.edit(&c, id, |m| {
                if m.from == peer || leads && m.call.is_none() {
                    m.to.clear();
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
    m.link = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_are_found_however_they_are_typed() {
        assert_eq!(fold("IŞIK İğne ÇÖL"), "isik igne col");
        assert_eq!(fold("Straße 12"), "straße 12");
    }

    #[test]
    fn an_address_shows_only_what_belongs_to_the_message() {
        let l = |url: &str| wire::Link { url: url.into(), title: " A\n b ".into(), about: "x".repeat(900), pic: "AAAA".into() };
        let t = tidy_link(l("https://a.b/c"), "see https://a.b/c now").unwrap();
        assert_eq!((t.title.as_str(), t.about.len(), t.pic.as_str()), ("A b", 240, ""));
        assert!(tidy_link(l("https://other"), "see https://a.b/c").is_none());
        assert!(tidy_link(l("javascript:1"), "javascript:1").is_none());
    }
}

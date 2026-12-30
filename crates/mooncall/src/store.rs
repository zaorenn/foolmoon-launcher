//! What MoonCall keeps: this PC's key, the people and groups in its book, and the conversations.
//! Everything goes through `Disk`, so the app it runs in seals it for the signed-in user. A
//! conversation is a row of files of a few hundred messages each: a new message rewrites one small
//! file, and an old page is read only when somebody scrolls up to it.

use crate::wire::Group;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub struct Disk {
    pub dir: PathBuf,
    pub read: fn(&Path) -> Option<Vec<u8>>,
    pub write: fn(&Path, &[u8]) -> std::io::Result<()>,
}

impl Disk {
    pub fn load<T: for<'a> Deserialize<'a>>(&self, name: &str) -> Option<T> {
        let at = self.dir.join(name);
        let b = (self.read)(&at)?;
        let v = serde_json::from_slice(&b).ok();
        if v.is_none() {
            // damaged: out of the way of the next save, not under it
            let to = at.with_extension(format!("broken-{}", crate::now()));
            let _ = std::fs::rename(&at, to);
        }
        v
    }
    /// It is there but could not be read: held by another program, or Windows did not open it.
    pub fn held(&self, name: &str) -> bool {
        self.load::<serde_json::Value>(name).is_none() && self.dir.join(name).exists()
    }
    pub fn save<T: Serialize>(&self, name: &str, what: &T) -> bool {
        let at = self.dir.join(name);
        if let Some(d) = at.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        serde_json::to_vec(what).is_ok_and(|b| (self.write)(&at, &b).is_ok())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Friend {
    pub id: String,
    pub name: String,
    /// The name this PC's user gave them, over their own.
    pub nick: String,
    pub hue: u16,
    pub relay: Option<String>,
    pub addrs: Vec<String>,
    pub added: u64,
    pub seen: u64,
    pub blocked: bool,
    pub muted: bool,
}

/// A code this PC gave out and nobody has used yet.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Invite {
    pub secret: String,
    pub code: String,
    pub until: u64,
    /// For one who asked by @name; not shown as a code to give away.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub answer: bool,
}

/// A code that opens a group for more than one person, until it is over or taken back.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RoomCode {
    pub room: String,
    pub secret: String,
    pub code: String,
    pub until: u64,
}

/// Someone else's code this PC is trying to use; they may be offline for now.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Waiting {
    pub id: String,
    pub secret: String,
    pub relay: Option<String>,
    pub addrs: Vec<String>,
    pub until: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Room {
    pub group: Group,
    /// Said yes here. Until then nobody in it but its maker may connect.
    pub joined: bool,
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Helpers {
    /// The free public helper servers, for finding each other and as the last way through.
    #[default]
    Free,
    /// The user's own.
    Own,
    /// None: only PCs that reach each other without help.
    Off,
}

fn default_hide() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub name: String,
    pub hue: u16,
    pub helpers: Helpers,
    pub own: String,
    /// Everything through a helper server, so friends never see this PC's address.
    #[serde(default = "default_hide")]
    pub hide: bool,
    pub friends: Vec<Friend>,
    pub rooms: Vec<Room>,
    pub invites: Vec<Invite>,
    pub waiting: Vec<Waiting>,
    /// What a friend who is away still has to be told (taken back, reacted to, left).
    pub owed: HashMap<String, Vec<serde_json::Value>>,
    /// The last message looked at in each conversation.
    pub read: HashMap<String, u64>,
    pub room_codes: Vec<RoomCode>,
    pub status: crate::wire::Status,
    /// What is kept above each conversation, the newest last.
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub pins: HashMap<String, Vec<String>>,
    /// Not shown as here to anybody.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unseen: bool,
    /// Friends are not told what was read here, nor is it shown what they read.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub quiet_read: bool,
    /// How many seconds messages stay, for conversations in which they go by themselves.
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub fade: HashMap<String, u64>,
    /// Those that will go, and when.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fading: Vec<(String, String, u64)>,
    /// Written now, to be sent later.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub later: Vec<Later>,
    /// Those who fetch letters from the account service.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub post: BTreeSet<String>,
    /// The messages that lie there for each of them already.
    #[serde(skip_serializing_if = "HashMap::is_empty")]
    pub posted: HashMap<String, BTreeSet<String>>,
}

impl Default for Book {
    fn default() -> Self {
        Self {
            name: String::new(),
            hue: 0,
            helpers: Helpers::default(),
            own: String::new(),
            hide: true,
            friends: Vec::new(),
            rooms: Vec::new(),
            invites: Vec::new(),
            waiting: Vec::new(),
            owed: HashMap::new(),
            read: HashMap::new(),
            room_codes: Vec::new(),
            status: crate::wire::Status::default(),
            pins: HashMap::new(),
            unseen: false,
            quiet_read: false,
            fade: HashMap::new(),
            fading: Vec::new(),
            later: Vec::new(),
            post: BTreeSet::new(),
            posted: HashMap::new(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Later {
    pub id: String,
    pub conv: String,
    pub at: u64,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub re: Option<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Way {
    #[default]
    Offered,
    /// Said yes; it starts as soon as the sender is there.
    Asked,
    Done,
    Refused,
    /// Broken off; what arrived is kept and it can go on.
    Stopped,
    Failed,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FileInfo {
    pub name: String,
    pub size: u64,
    /// Where it is on this PC: the sender's own file, or where it arrived.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    pub way: Way,
    /// A kind that can run or change something.
    pub danger: bool,
    /// Who has all of it (for the sender).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub taken: Vec<String>,
    /// The sender's file as it was offered: changed since then, it is not sent.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stamp: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CallNote {
    /// talked, missed, declined, busy, no-answer
    pub kind: String,
    pub secs: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Message {
    pub id: String,
    /// Empty for what was written here.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub from: String,
    pub at: u64,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub re: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<FileInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call: Option<CallNote>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gift: Option<crate::side::Gift>,
    /// For what was written here: who it is for, who has it and who looked at it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub to: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub got: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub seen: Vec<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub react: BTreeMap<String, String>,
    /// Kept above the conversation.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub pin: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub gone: bool,
    /// When it was written anew; 0: never.
    #[serde(skip_serializing_if = "none")]
    pub edited: u64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fwd: bool,
    /// When it goes by itself; 0: it stays.
    #[serde(skip_serializing_if = "none")]
    pub until: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<crate::wire::Link>,
}

fn none(n: &u64) -> bool {
    *n == 0
}

/// How many messages one file holds.
const PAGE: usize = 400;
/// And how much of what was given in them (voices, looks): a file is written whole whenever one of its messages changes.
const HEAVY: usize = 2 * 1024 * 1024;

pub struct Chat {
    dir: String,
    pages: BTreeMap<u32, Vec<Message>>,
    last: u32,
    dirty: BTreeSet<u32>,
    /// Pages that are there but could not be read: nothing new is written into them.
    lost: BTreeSet<u32>,
}

/// What a message weighs in its page: a link's picture counts as much as a gift.
fn weight(m: &Message) -> usize {
    m.text.len() + m.gift.as_ref().map_or(0, |g| g.code.len()) + m.link.as_ref().map_or(0, |l| l.pic.len() + l.about.len())
}

impl Chat {
    /// Opens a conversation with its newest pages, which hold whatever is still on its way: two of them, more when they are short.
    pub fn open(disk: &Disk, conv: &str) -> Chat {
        let dir = format!("chats/{conv}");
        let last = std::fs::read_dir(disk.dir.join(&dir))
            .map(|d| d.flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(".json")?.parse().ok()).max().unwrap_or(0))
            .unwrap_or(0);
        let mut c = Chat { dir, pages: BTreeMap::new(), last, dirty: BTreeSet::new(), lost: BTreeSet::new() };
        c.page(disk, last);
        let (mut n, mut held) = (last, 0);
        while n > 0 && held < PAGE {
            n -= 1;
            held += c.page(disk, n).len();
        }
        c
    }

    fn page(&mut self, disk: &Disk, n: u32) -> &mut Vec<Message> {
        let name = format!("{}/{n}.json", self.dir);
        let lost = &mut self.lost;
        self.pages.entry(n).or_insert_with(|| {
            let was = disk.dir.join(&name).exists();
            disk.load(&name).unwrap_or_else(|| {
                if was {
                    lost.insert(n);
                }
                vec![]
            })
        })
    }

    pub fn push(&mut self, disk: &Disk, m: Message) {
        let p = self.page(disk, self.last);
        if p.len() >= PAGE || p.iter().map(weight).sum::<usize>() + weight(&m) > HEAVY && !p.is_empty() || self.lost.contains(&self.last) {
            self.last += 1;
        }
        let n = self.last;
        self.page(disk, n).push(m);
        self.dirty.insert(n);
    }

    /// Changes one message, looking in older pages too. True when it was found.
    pub fn change(&mut self, disk: &Disk, id: &str, f: impl FnOnce(&mut Message)) -> bool {
        for n in (0..=self.last).rev() {
            if let Some(m) = self.page(disk, n).iter_mut().rev().find(|m| m.id == id) {
                let was = m.clone();
                f(m);
                if *m != was {
                    self.dirty.insert(n);
                }
                return true;
            }
        }
        false
    }

    /// Takes one out altogether. True when it was there.
    pub fn drop(&mut self, disk: &Disk, id: &str) -> bool {
        for n in (0..=self.last).rev() {
            let p = self.page(disk, n);
            if let Some(at) = p.iter().rposition(|m| m.id == id) {
                p.remove(at);
                self.dirty.insert(n);
                return true;
            }
        }
        false
    }

    /// Those `f` says yes to, the newest first: from the pages in memory, and which pages have to be read for the rest.
    pub fn sift(&self, f: impl Fn(&Message) -> bool) -> (Vec<(u32, Message)>, Vec<String>) {
        let here = self.pages.iter().flat_map(|(n, p)| p.iter().filter(|m| f(m)).map(|m| (*n, m.clone()))).rev().collect();
        (here, (0..=self.last).rev().filter(|n| !self.pages.contains_key(n)).map(|n| format!("{}/{n}.json", self.dir)).collect())
    }

    pub fn find(&mut self, disk: &Disk, id: &str) -> Option<Message> {
        let mut out = None;
        self.change(disk, id, |m| out = Some(m.clone()));
        out
    }

    /// Whether this message is already here. Only what is in memory is looked at: a repeat is
    /// always a recent one.
    pub fn has(&self, id: &str) -> bool {
        self.pages.values().rev().any(|p| p.iter().rev().any(|m| m.id == id))
    }

    /// Every message in memory, oldest first.
    pub fn recent(&self) -> impl DoubleEndedIterator<Item = &Message> {
        self.pages.values().flatten()
    }

    pub fn recent_mut(&mut self, mut f: impl FnMut(&mut Message) -> bool) {
        for (n, p) in self.pages.iter_mut() {
            for m in p.iter_mut() {
                if f(m) {
                    self.dirty.insert(*n);
                }
            }
        }
    }

    /// This one, up to `n` before it, and all that came after: how a conversation is shown from an old message on.
    pub fn since(&mut self, disk: &Disk, id: &str, n: usize) -> Vec<Message> {
        let mut out = vec![];
        for p in (0..=self.last).rev() {
            let page = self.page(disk, p).clone();
            let found = page.iter().any(|m| m.id == id);
            out.splice(0..0, page);
            if found {
                break;
            }
        }
        let Some(at) = out.iter().position(|m| m.id == id) else { return vec![] };
        let first = out[0].id.clone();
        if at < n {
            let more = self.before(disk, Some(&first), n - at);
            out.splice(0..0, more);
        } else {
            out.drain(..at - n);
        }
        out
    }

    /// Up to `n` messages before the one with this id (or the newest), oldest first.
    pub fn before(&mut self, disk: &Disk, id: Option<&str>, n: usize) -> Vec<Message> {
        let (mut out, mut found) = (Vec::new(), id.is_none());
        for p in (0..=self.last).rev() {
            for m in self.page(disk, p).iter().rev() {
                if found {
                    out.push(m.clone());
                    if out.len() >= n {
                        out.reverse();
                        return out;
                    }
                } else if Some(m.id.as_str()) == id {
                    found = true;
                }
            }
        }
        out.reverse();
        out
    }

    pub fn save(&mut self, disk: &Disk) {
        for n in std::mem::take(&mut self.dirty) {
            if let Some(p) = self.pages.get(&n) {
                if !disk.save(&format!("{}/{n}.json", self.dir), p) {
                    self.dirty.insert(n);
                }
            }
        }
    }

    pub fn dirty(&self) -> bool {
        !self.dirty.is_empty()
    }
}

/// Whether this may be a file name on disk: ids arrive from other PCs.
pub fn plain_id(s: &str) -> bool {
    (1..=80).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_lowercase() || b == b'-')
}

#[cfg(test)]
pub fn scratch(name: &str) -> Disk {
    let dir = std::env::temp_dir().join(format!("mooncall-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    Disk { dir, read: |p| std::fs::read(p).ok(), write: |p, b| std::fs::write(p, b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(i: usize) -> Message {
        Message { id: format!("m{i}"), at: i as u64, text: format!("no {i}"), ..Default::default() }
    }

    #[test]
    fn a_long_conversation_is_kept_in_pages_and_reads_back_whole() {
        let disk = scratch("pages");
        let mut c = Chat::open(&disk, "a");
        for i in 0..PAGE * 2 + 50 {
            c.push(&disk, m(i));
        }
        c.save(&disk);
        assert!(!c.dirty());
        let mut c = Chat::open(&disk, "a");
        assert_eq!(c.last, 2);
        assert_eq!(c.recent().count(), PAGE + 50, "only the newest pages are in memory");
        let newest = c.before(&disk, None, 30);
        assert_eq!((newest.len(), newest[29].id.as_str()), (30, "m849"));
        let older = c.before(&disk, Some("m405"), 10);
        assert_eq!((older[0].id.as_str(), older[9].id.as_str()), ("m395", "m404"));
        // an old one can still be taken back
        assert!(c.change(&disk, "m3", |m| m.gone = true));
        assert!(!c.change(&disk, "nobody", |_| unreachable!()));
        c.save(&disk);
        assert!(Chat::open(&disk, "a").find(&disk, "m3").unwrap().gone);
        let _ = std::fs::remove_dir_all(&disk.dir);
    }

    #[test]
    fn voices_make_short_pages_and_none_is_left_out() {
        let disk = scratch("heavy");
        let mut c = Chat::open(&disk, "a");
        for i in 0..60 {
            let gift = crate::side::Gift { kind: "voice".into(), name: "v".into(), code: "A".repeat(150_000) };
            c.push(&disk, Message { gift: Some(gift), ..m(i) });
        }
        c.save(&disk);
        let mut c = Chat::open(&disk, "a");
        assert_eq!(c.last, 4);
        assert_eq!(c.recent().count(), 60, "what still waits for a friend is in memory");
        assert_eq!(c.before(&disk, Some("m14"), 10)[0].id, "m4");
        let _ = std::fs::remove_dir_all(&disk.dir);
    }

    #[test]
    fn a_page_that_does_not_open_is_not_written_over() {
        let disk = scratch("lost");
        let m = |id: &str| Message { id: id.into(), ..Default::default() };
        let mut c = Chat::open(&disk, "a");
        c.push(&disk, m("old"));
        c.save(&disk);
        std::fs::write(disk.dir.join("chats/a/0.json"), "[{ half").unwrap();
        let mut c = Chat::open(&disk, "a");
        c.push(&disk, m("new"));
        c.save(&disk);
        assert!(!disk.dir.join("chats/a/0.json").exists() && disk.dir.join("chats/a/1.json").exists());
        let kept = std::fs::read_dir(disk.dir.join("chats/a")).unwrap().flatten().find(|e| e.file_name().to_string_lossy().starts_with("0.broken-")).unwrap();
        assert_eq!(std::fs::read(kept.path()).unwrap(), b"[{ half");
        // pictures of links fill a page as gifts do
        let link = crate::wire::Link { pic: "x".repeat(HEAVY / 4), ..Default::default() };
        for i in 0..9 {
            c.push(&disk, Message { link: Some(link.clone()), ..m(&format!("l{i}")) });
        }
        assert_eq!(c.last, 3);
        let _ = std::fs::remove_dir_all(&disk.dir);
    }

    #[test]
    fn book_hides_ip_by_default() {
        assert!(Book::default().hide);
        assert!(serde_json::from_str::<Book>("{}").unwrap().hide);
        assert!(!serde_json::from_str::<Book>(r#"{"hide":false}"#).unwrap().hide);
    }

    #[test]
    fn an_id_from_outside_is_never_a_path() {
        for bad in ["", "..", "a/b", "a\\b", "C:", "A", "con.x", &"a".repeat(81)] {
            assert!(!plain_id(bad), "{bad}");
        }
        assert!(plain_id("g-0123abcd"));
    }
}

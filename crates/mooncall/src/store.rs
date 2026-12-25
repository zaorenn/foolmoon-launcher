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
        serde_json::from_slice(&(self.read)(&self.dir.join(name))?).ok()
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

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Book {
    pub name: String,
    pub hue: u16,
    pub helpers: Helpers,
    pub own: String,
    /// Everything through a helper server, so friends never see this PC's address.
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
}

impl Chat {
    /// Opens a conversation with its newest pages, which hold whatever is still on its way: two of them, more when they are short.
    pub fn open(disk: &Disk, conv: &str) -> Chat {
        let dir = format!("chats/{conv}");
        let last = std::fs::read_dir(disk.dir.join(&dir))
            .map(|d| d.flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(".json")?.parse().ok()).max().unwrap_or(0))
            .unwrap_or(0);
        let mut c = Chat { dir, pages: BTreeMap::new(), last, dirty: BTreeSet::new() };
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
        self.pages.entry(n).or_insert_with(|| disk.load(&name).unwrap_or_default())
    }

    pub fn push(&mut self, disk: &Disk, m: Message) {
        let p = self.page(disk, self.last);
        if p.len() >= PAGE || p.iter().filter_map(|m| m.gift.as_ref()).map(|g| g.code.len()).sum::<usize>() >= HEAVY {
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
    fn an_id_from_outside_is_never_a_path() {
        for bad in ["", "..", "a/b", "a\\b", "C:", "A", "con.x", &"a".repeat(81)] {
            assert!(!plain_id(bad), "{bad}");
        }
        assert!(plain_id("g-0123abcd"));
    }
}

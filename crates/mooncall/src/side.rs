//! What makes friends feel near without a word: how they are, what they hear, a small push, and things given to each other.

use super::*;
use serde::{Deserialize, Serialize};
use wire::Status;

/// One push this often, both ways: it is a tap on the shoulder, not a hammer.
const PUSH: Duration = Duration::from_secs(4);
pub const PUSHES: &[&str] = &["poke", "wave", "heart", "coffee", "focus", "laugh"];

/// A look, a widget or an hour of quiet, sent like a message.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Gift {
    /// look, widget, focus, song, voice, poll
    pub kind: String,
    pub name: String,
    pub code: String,
}

/// What somebody hears and where in it they are, for a friend who listens along.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Song {
    /// The video on YouTube, when it is known.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    /// Its name, and who sings it.
    pub a: String,
    pub b: String,
    /// In milliseconds; 0 when it is not known how long it is.
    pub dur: u64,
    pub pos: u64,
    pub on: bool,
}

fn tidy_song(s: Song) -> Option<Song> {
    const DAY: u64 = 86_400_000;
    let line = |s: &str| wire::text(s).replace('\n', " ").chars().take(160).collect::<String>();
    let id = if s.id.len() == 11 && s.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') { s.id } else { String::new() };
    let s = Song { id, a: line(&s.a), b: line(&s.b), dur: s.dur.min(DAY), pos: s.pos.min(DAY), on: s.on };
    (!s.a.is_empty()).then_some(s)
}

pub(crate) fn gift_ok(g: &Gift) -> bool {
    let most = match g.kind.as_str() {
        "look" | "widget" | "focus" | "song" => 64 * 1024,
        // a minute of speech; the whole frame has to stay below wire::LONGEST
        "voice" => 180 * 1024,
        "poll" => 4 * 1024,
        _ => return false,
    };
    !g.code.is_empty() && g.code.len() <= most && g.code.bytes().all(|b| b.is_ascii_graphic())
}

pub(crate) fn tidy(s: Status) -> Status {
    let line = |s: &str, n: usize| wire::text(s).replace('\n', " ").chars().take(n).collect::<String>();
    Status {
        mood: talk::sign(&s.mood),
        line: line(&s.line, 80),
        until: s.until,
        unseen: s.unseen,
        doing: s.doing.filter(|d| matches!(d.kind.as_str(), "music" | "focus" | "play")).map(|d| wire::Doing { kind: d.kind, a: line(&d.a, 120), b: line(&d.b, 120), until: d.until }).filter(|d| d.kind == "focus" || !d.a.is_empty()),
    }
}

impl Engine {
    /// What friends see beside this PC's name. The words go by themselves after `until`; 0 keeps them.
    pub fn set_status(&self, mood: &str, line: &str, until: u64) {
        {
            let mut st = self.st();
            let doing = st.book.status.doing.take();
            st.book.status = tidy(Status { mood: mood.into(), line: line.into(), until, doing, unseen: false });
        }
        self.status_say(None);
        self.touch();
        self.changed();
    }

    /// What plays or that one is in a focus session, when its owner lets it be seen.
    pub fn set_doing(&self, doing: Option<wire::Doing>) {
        {
            let mut st = self.st();
            let new = tidy(Status { doing, ..Default::default() }).doing;
            if st.book.status.doing == new {
                return;
            }
            st.book.status.doing = new;
        }
        self.status_say(None);
        self.changed();
    }

    /// Here, and not shown so to anybody. What one writes and calls still goes out; that one types or has read something does not.
    pub fn set_unseen(&self, on: bool) {
        self.st().book.unseen = on;
        self.status_say(None);
        self.touch();
        self.changed();
    }

    /// Whether friends are told what was read here; off, what they read is not shown here either.
    pub fn set_quiet_read(&self, on: bool) {
        self.st().book.quiet_read = on;
        self.touch();
        self.changed();
    }

    /// Words that were for a while go when it is over. Asked now and then by the app.
    pub fn status_due(&self) {
        let due = {
            let st = self.st();
            st.book.status.until > 0 && st.book.status.until < now()
        };
        if due {
            self.status_say(None);
            self.touch();
            self.changed();
        }
    }

    pub(crate) fn status_say(&self, only: Option<&str>) {
        let (to, status) = {
            let mut st = self.st();
            if st.book.status.until > 0 && st.book.status.until < now() {
                st.book.status = Status { doing: st.book.status.doing.take(), ..Default::default() };
            }
            let to: Vec<String> = st.book.friends.iter().filter(|f| !f.blocked && only.is_none_or(|o| o == f.id) && st.links.contains_key(&f.id)).map(|f| f.id.clone()).collect();
            let to: Vec<(String, bool)> = to.into_iter().map(|p| (p, true)).chain(st.links.keys().filter(|p| only.is_none_or(|o| o == *p) && !st.friend(p)).map(|p| (p.clone(), false))).collect();
            (to, if st.book.unseen { Status { unseen: true, ..Default::default() } } else { st.book.status.clone() })
        };
        // to someone who just came, only when there is something to see
        if only.is_some() && status == Status::default() {
            return;
        }
        for (p, friend) in to {
            // somebody known from a group alone hears no more than that one is not to be seen
            let status = if friend { status.clone() } else { Status { unseen: status.unseen, ..Default::default() } };
            self.send(&p, Frame::Status { status });
        }
    }

    pub(crate) fn status_heard(&self, peer: &str, status: Status) {
        {
            let mut st = self.st();
            let mut new = tidy(status);
            if !st.friend(peer) {
                new = Status { unseen: new.unseen, ..Default::default() };
            }
            if new.unseen {
                // the last time they were seen is until now
                let was = st.unseen(peer);
                if let Some(f) = st.book.friends.iter_mut().find(|f| f.id == peer && !was) {
                    f.seen = now();
                }
                new = Status { unseen: true, ..Default::default() };
            }
            if st.status.get(peer) == Some(&new) {
                return;
            }
            st.status.insert(peer.into(), new);
        }
        self.changed();
    }

    /// A small push to a friend who is there.
    pub fn nudge(&self, to: &str, kind: &str) -> Result<(), String> {
        if !PUSHES.contains(&kind) {
            return Err("empty".into());
        }
        {
            let mut st = self.st();
            if !st.friend(to) || !st.links.contains_key(to) || st.unseen(to) {
                return Err("offline".into());
            }
            if st.pushed.get(to).is_some_and(|t| t.elapsed() < PUSH) {
                return Err("soon".into());
            }
            st.pushed.insert(to.into(), Instant::now());
        }
        self.send(to, Frame::Nudge { kind: kind.into() });
        Ok(())
    }

    pub(crate) fn nudged(&self, peer: &str, kind: &str) {
        let (name, hue, muted) = {
            let mut st = self.st();
            let key = format!("<{peer}");
            // a little less than the sender waits, so one that travelled fast still counts
            if !st.friend(peer) || !PUSHES.contains(&kind) || st.pushed.get(&key).is_some_and(|t| t.elapsed() < PUSH / 2) {
                return;
            }
            st.pushed.insert(key, Instant::now());
            (st.name_of(peer), st.book.friends.iter().find(|f| f.id == peer).map(|f| f.hue), st.muted(peer))
        };
        self.tell(json!({"t": "nudge", "from": peer, "name": name, "hue": hue, "kind": kind, "muted": muted}));
    }

    /// Asks a friend who is here to be told what they hear, or no longer.
    pub fn hear(&self, who: &str, on: bool) -> Result<(), String> {
        let here = {
            let st = self.st();
            st.friend(who) && st.links.contains_key(who)
        };
        if here && self.send(who, Frame::Hear { on }) { Ok(()) } else { Err("offline".into()) }
    }

    /// Tells one who listens along what plays here now; None sends them away.
    pub fn song(&self, to: &str, song: Option<Song>) -> bool {
        self.st().friend(to) && self.send(to, Frame::Song { song: song.and_then(tidy_song) })
    }

    /// The name and colour of a friend who is here.
    pub fn about(&self, who: &str) -> Option<(String, u16)> {
        let st = self.st();
        if !st.links.contains_key(who) {
            return None;
        }
        st.book.friends.iter().find(|f| f.id == who && !f.blocked).map(|f| (st.name_of(who), f.hue))
    }

    pub(crate) fn hears(&self, peer: &str, on: bool) {
        let Some((name, hue)) = self.about(peer) else { return };
        self.tell(json!({"t": "hear", "from": peer, "name": name, "hue": hue, "on": on}));
    }

    pub(crate) fn sung(&self, peer: &str, song: Option<Song>) {
        let late = {
            let st = self.st();
            if !st.friend(peer) {
                return;
            }
            // half of there and back: how old the word is when it comes
            st.links.get(peer).map_or(0, |l| l.ms / 2)
        };
        self.tell(json!({"t": "song", "from": peer, "song": song.and_then(tidy_song), "late": late}));
    }

    /// A look, a widget, an invitation to be quiet together. An older MoonCall shows its name.
    pub fn give(&self, conv: &str, gift: Gift) -> Result<store::Message, String> {
        let gift = Gift { name: wire::text(&gift.name).replace('\n', " ").chars().take(80).collect(), ..gift };
        if gift.name.is_empty() || !gift_ok(&gift) {
            return Err(if gift.code.len() > 180 * 1024 { "large" } else { "empty" }.into());
        }
        self.write(conv, store::Message { text: gift.name.clone(), gift: Some(gift), ..Default::default() })
    }
}

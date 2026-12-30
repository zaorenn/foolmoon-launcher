//! What two MoonCalls say to each other: small JSON frames on one stream, each with its length in
//! front. A frame that is too long or cannot be read ends the connection; one this version does not
//! know is skipped, so a newer MoonCall can still talk to it.

use iroh::endpoint::{RecvStream, SendStream};
use serde::{Deserialize, Serialize};

/// The longest frame: what a browser says about a call's sound and picture is a few kilobytes.
pub const LONGEST: usize = 256 * 1024;
/// The longest message a person can write.
pub const TEXT: usize = 4000;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Hello {
    pub v: u32,
    /// Another number each time the app starts: a new one means the old connection is gone.
    pub boot: u64,
    pub name: String,
    pub hue: u16,
    /// Where this PC can be reached next time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addrs: Vec<String>,
    /// The secret of an invite, in hex, when this is the first time.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub invite: Option<String>,
    /// They would rather not be seen as here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unseen: bool,
    /// The answer to a group's code: this is the group.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<Door>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Door {
    pub id: String,
    pub name: String,
}

/// What a friend shows beside their name: a sign, a line, and what they do right now if they let it be seen.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Status {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub mood: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub line: String,
    #[serde(skip_serializing_if = "none")]
    pub until: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doing: Option<Doing>,
    /// They would rather not be seen as here.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub unseen: bool,
}

/// `music` with title and artist, `focus` with when it ends, `play` with the game.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Doing {
    pub kind: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub a: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub b: String,
    #[serde(skip_serializing_if = "none")]
    pub until: u64,
}

fn none(n: &u64) -> bool {
    *n == 0
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Member {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub hue: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub relay: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub addrs: Vec<String>,
    /// They said yes to the group.
    #[serde(default)]
    pub joined: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Group {
    pub id: String,
    pub name: String,
    /// Who made it: only they change who is in it.
    pub owner: String,
    pub members: Vec<Member>,
    /// Rooms of their own beside the first one, which is the group itself.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub channels: Vec<Channel>,
    /// Those who help its owner look after it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mods: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Channel {
    pub id: String,
    pub name: String,
    /// Only those who look after the group write here.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub quiet: bool,
}

/// What somebody who looks after a group changes in it. Its owner's PC does it, so there is one group and not several.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "act", rename_all = "kebab-case")]
pub enum Act {
    Name { name: String },
    /// Without an id a new one.
    Channel { #[serde(default)] id: String, name: String, #[serde(default)] quiet: bool },
    ChannelDrop { id: String },
    Out { who: String },
    /// Its owner alone.
    Mod { who: String, on: bool },
}

/// A message as it travels.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Said {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    pub at: u64,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub re: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<Offer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gift: Option<crate::side::Gift>,
    /// Written somewhere else first.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fwd: bool,
    /// It goes by itself so many seconds after it came.
    #[serde(skip_serializing_if = "none")]
    pub fade: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<Link>,
}

/// What an address in a message leads to, as its sender's PC saw it: the one who reads asks nobody.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Link {
    pub url: String,
    pub title: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    /// A small picture, as base64.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pic: String,
}

/// A file as its sender describes it. Never a path.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Offer {
    pub name: String,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case")]
pub enum Frame {
    Hello(Hello),
    /// The name or colour changed.
    Me { name: String, hue: u16 },
    /// This PC is reached somewhere else now.
    Where { #[serde(default)] relay: Option<String>, #[serde(default)] addrs: Vec<String> },
    Say(Said),
    /// Written anew by who wrote it.
    Edit { id: String, text: String, at: u64 },
    /// How long messages of this conversation stay; 0: as long as one keeps them.
    Fade { #[serde(default, skip_serializing_if = "Option::is_none")] group: Option<String>, secs: u64 },
    /// Letters for this PC may be left with the account service while it is away, or no longer.
    Post { on: bool },
    /// The message is on the other PC's disk.
    Got { id: String },
    /// They have looked at everything up to this message.
    Seen { id: String },
    React { id: String, #[serde(default)] emoji: String },
    /// Kept above the conversation for everybody in it, or no longer.
    Pin { id: String, #[serde(default)] on: bool },
    /// Taken back by who wrote it.
    Gone { id: String },
    Typing { #[serde(default, skip_serializing_if = "Option::is_none")] group: Option<String> },
    /// The receiver said yes to a file and wants it from this byte on.
    Take { id: String, from: u64 },
    /// Either side ended a file. `why` is for the other side's screen.
    Stop { id: String, #[serde(default)] why: String },
    GroupInvite { group: Group },
    GroupJoin { id: String },
    GroupLeave { id: String },
    /// Somebody who looks after it asks its owner's PC to change it.
    GroupAct { id: String, act: Act },
    /// Who is in it now, from its owner.
    GroupNow { group: Group },
    Ring { call: String, #[serde(default, skip_serializing_if = "Option::is_none")] group: Option<String> },
    /// I am in this call. `here` answers someone else's, so it is not answered again.
    Join { call: String, #[serde(default)] here: bool },
    Leave { call: String, #[serde(default)] why: String },
    /// A call goes on in this group, for a member who is not in it: nothing rings.
    Going { call: String, group: String },
    Status { status: Status },
    /// The picture and the rest of what they chose to look like.
    Look { look: crate::look::Look },
    /// A picture of yours that I do not have, by its hash; and a piece of one, as base64.
    PicWant { id: String },
    PicPart { id: String, #[serde(default)] last: bool, data: String },
    /// A tap on the shoulder. One that comes while its receiver is away is not kept.
    Nudge { kind: String },
    /// I would like to hear what you hear, or no longer.
    Hear { on: bool },
    /// What plays here and where in it, for a friend who listens along. Without a song that is over.
    Song { #[serde(default, skip_serializing_if = "Option::is_none")] song: Option<crate::side::Song> },
    /// Entries of a conversation's pool this PC knows.
    Pool { #[serde(default, skip_serializing_if = "Option::is_none")] group: Option<String>, items: Vec<crate::pool::Item> },
    /// The pool's files this PC can hand out.
    Have { #[serde(default, skip_serializing_if = "Option::is_none")] group: Option<String>, ids: Vec<String> },
    /// One of them, from this byte on.
    Want { id: String, #[serde(default, skip_serializing_if = "Option::is_none")] group: Option<String>, from: u64 },
    /// What the browser parts of a call tell each other.
    Rtc { call: String, data: serde_json::Value },
    #[serde(other)]
    Unknown,
}

pub async fn send(to: &mut SendStream, frame: &Frame) -> Result<(), String> {
    let b = serde_json::to_vec(frame).map_err(|e| e.to_string())?;
    if b.len() > LONGEST {
        return Err("too long".into());
    }
    to.write_all(&(b.len() as u32).to_le_bytes()).await.map_err(|e| e.to_string())?;
    to.write_all(&b).await.map_err(|e| e.to_string())
}

pub async fn next(from: &mut RecvStream, longest: usize) -> Result<Frame, String> {
    let mut n = [0; 4];
    from.read_exact(&mut n).await.map_err(|e| e.to_string())?;
    let n = u32::from_le_bytes(n) as usize;
    if n > longest {
        return Err("too long".into());
    }
    let mut b = vec![0; n];
    from.read_exact(&mut b).await.map_err(|e| e.to_string())?;
    serde_json::from_slice(&b).map_err(|e| e.to_string())
}

/// A name someone else gave themselves, safe to show: one line, no invisible characters that turn
/// the text around it, not longer than fits.
pub fn name(s: &str) -> String {
    let s: String = s.chars().filter(|c| shown(*c)).collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s: String = s.chars().take(32).collect();
    let s = s.trim().to_string();
    if s.is_empty() { "?".into() } else { s }
}

/// A message as it may be shown and kept: line breaks stay, control and direction characters go.
pub fn text(s: &str) -> String {
    s.chars().filter(|c| shown(*c) || *c == '\n').take(TEXT).collect::<String>().trim().to_string()
}

fn shown(c: char) -> bool {
    !c.is_control() && !matches!(c, '\u{200b}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}')
}

/// The browser's words about a call without the addresses in them: a friend's PC is only ever
/// reached through the engine, and a made-up address would make the browser send packets to it.
pub fn no_addresses(mut data: serde_json::Value) -> serde_json::Value {
    fn clean_sdp_line(raw: &str) -> Option<String> {
        let low = raw.trim_start().to_ascii_lowercase();
        if low.starts_with("a=candidate") || low.starts_with("a=remote-candidates") || low.starts_with("a=end-of-candidates") || low.starts_with("a=ice-lite") {
            return None;
        }
        if low.starts_with("c=in ip4 ") || low.starts_with("c=in ip6 ") {
            return Some("c=IN IP4 0.0.0.0".into());
        }
        if low.starts_with("o=") && (low.contains(" in ip4 ") || low.contains(" in ip6 ")) {
            let parts: Vec<&str> = raw.split_whitespace().collect();
            if parts.len() >= 6 {
                return Some(format!("o=- {} {} IN IP4 0.0.0.0", parts[1], parts[2]));
            }
            return Some("o=- 0 0 IN IP4 0.0.0.0".into());
        }
        if low.starts_with("a=rtcp:") && (low.contains(" in ip4 ") || low.contains(" in ip6 ")) {
            let port = raw.split_whitespace().next().unwrap_or("a=rtcp:9");
            return Some(port.into());
        }
        Some(raw.into())
    }
    fn walk(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::String(s) if s.contains("v=0") || s.contains("a=") || s.contains("m=") || s.contains("c=IN ") || s.contains("o=") => {
                let kept: Vec<String> = s.split("\r\n").flat_map(|l| l.split('\n')).filter_map(clean_sdp_line).collect();
                *s = kept.join("\r\n");
            }
            serde_json::Value::Array(a) => a.iter_mut().for_each(walk),
            serde_json::Value::Object(o) => {
                o.retain(|k, _| k != "candidate" && k != "candidates");
                o.values_mut().for_each(walk);
            }
            _ => {}
        }
    }
    walk(&mut data);
    data
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_newer_apps_frame_is_skipped_not_a_mistake() {
        assert_eq!(serde_json::from_str::<Frame>(r#"{"t":"hologram","x":1}"#).unwrap(), Frame::Unknown);
        assert_eq!(serde_json::from_str::<Frame>(r#"{"t":"got","id":"a","more":2}"#).unwrap(), Frame::Got { id: "a".into() });
        let f = Frame::Say(Said { id: "1".into(), at: 5, text: "hi".into(), ..Default::default() });
        assert_eq!(serde_json::from_str::<Frame>(&serde_json::to_string(&f).unwrap()).unwrap(), f);
    }

    #[test]
    fn what_a_group_is_asked_there_and_back() {
        let f = Frame::GroupAct { id: "g-1".into(), act: Act::Channel { id: String::new(), name: "a".into(), quiet: true } };
        assert_eq!(serde_json::from_str::<Frame>(&serde_json::to_string(&f).unwrap()).unwrap(), f);
        // an older app's group has none of the new
        assert!(serde_json::from_str::<Group>(r#"{"id":"g","name":"n","owner":"o","members":[]}"#).unwrap().channels.is_empty());
    }

    #[test]
    fn names_and_words_are_safe_to_show() {
        assert_eq!(name("  Ayşe \u{202e}exe.\n Yıl\u{200b}maz "), "Ayşe exe. Yılmaz");
        assert_eq!(name("\u{202e}"), "?");
        assert_eq!(name(&"a".repeat(90)).len(), 32);
        assert_eq!(text(" a\r\n\tb\u{2066} "), "a\nb");
        assert_eq!(text(&"x".repeat(9000)).len(), TEXT);
    }

    #[test]
    fn no_address_of_a_call_gets_through() {
        let sdp = "v=0\r\no=alice 123 456 IN IP4 198.51.100.7\r\nc=IN IP6 2001:db8::1\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\na=rtcp:9 IN IP4 192.168.1.50\r\na=candidate:1 1 udp 1 203.0.113.9 53 typ host\r\n A=Candidate:2 1 udp 1 203.0.113.9 53 typ host\r\na=mid:0\r\n";
        let d = no_addresses(serde_json::json!({"type": "offer", "sdp": sdp, "candidate": "x", "more": [{"candidate": {"candidate": "y"}, "k": 1}]}));
        assert_eq!(d, serde_json::json!({"type": "offer", "sdp": "v=0\r\no=- 123 456 IN IP4 0.0.0.0\r\nc=IN IP4 0.0.0.0\r\nm=audio 9 UDP/TLS/RTP/SAVPF 111\r\na=rtcp:9\r\na=mid:0\r\n", "more": [{"k": 1}]}));
    }
}

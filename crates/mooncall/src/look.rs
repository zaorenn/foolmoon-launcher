//! What somebody chose to look like: a picture of their own (it may move), a second colour, what stands behind their name, a frame,
//! a few words.
//!
//! Kept in files of their own (sealed like the rest): a picture is larger than the whole book. Friends hear of a look when they come and
//! when it changes; a picture is named by its hash, fetched once in pieces, never during a call, and kept for when its owner is away.

use super::*;
use serde::{Deserialize, Serialize};

/// A moving picture as it is kept, in bytes. Small enough to be there soon and to cost no program its breath.
pub const PICTURE: usize = 3 * 1024 * 1024;
const PIECE: usize = 120_000;
pub const COVERS: &[&str] = &["fade", "stars", "waves", "rings", "dawn", "dusk", "grid", "silk", "dots", "peaks", "tide", "nebula", "eclipse", "own"];
pub const EDGES: &[&str] = &["line", "dash", "orbit", "aurora", "stars", "pulse", "petals", "crown", "ears", "flame", "halo", "gems", "tide", "phases", "comet", "constellation", "eclipse"];
/// What drifts over the card while somebody looks at it.
pub const EFFECTS: &[&str] = &["snow", "petals", "sparks", "fireflies", "bubbles", "rain", "hearts", "confetti", "aurora", "shooting", "moons", "lanterns", "stardust"];
/// How the name itself is written.
pub const INKS: &[&str] = &["two", "glow", "frost", "ember", "shine", "aurora", "eclipse"];
/// The most tags worn at once.
pub const TAGS: usize = 3;
/// Given by hand, not chosen: worn only by whom the server names.
pub const MAKER: &str = "maker";

/// A tag's name as it may be worn: a word, and the step it reached. Which words there are, the page that draws them knows.
pub fn tag(t: &str) -> bool {
    let (word, step) = t.split_once('.').unwrap_or((t, "1"));
    (2..=16).contains(&word.len()) && word.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') && matches!(step, "1" | "2" | "3")
}
/// An id as the public list of makers names it.
pub fn print_of(id: &str) -> String {
    blake3::hash(format!("foolmoon maker {id}").as_bytes()).to_hex().to_string()
}
/// A picture that did not come is asked for again after this long.
const AGAIN: Duration = Duration::from_secs(90);

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hue2: Option<u16>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub cover: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub edge: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub effect: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub ink: String,
    /// The tags beside the name, the first one everywhere the name stands.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    /// How far their moon has grown (achievements).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moon: Option<u8>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub about: String,
    /// The hash of their picture, and of the one behind their name.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pic: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub back: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Looks {
    pub me: Look,
    pub friends: HashMap<String, Look>,
    #[serde(skip)]
    pub new: bool,
    /// The pictures on this disk.
    #[serde(skip)]
    pub here: HashSet<String>,
    /// Those asked for: from whom, when, and what came so far.
    #[serde(skip)]
    pub coming: HashMap<String, (String, Instant, Vec<u8>)>,
    /// Which friend was given which picture lately.
    #[serde(skip)]
    pub given: HashMap<(String, String), Instant>,
}

impl Looks {
    fn wanted(&self) -> HashSet<&String> {
        self.friends.values().chain([&self.me]).flat_map(|l| [&l.pic, &l.back]).filter(|p| !p.is_empty()).collect()
    }
}

pub fn b64(b: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            out.push(if i <= c.len() { ABC[(n >> (18 - 6 * i)) as usize & 63] as char } else { '=' });
        }
    }
    out
}
pub fn unb64(s: &str) -> Option<Vec<u8>> {
    let s = s.trim_end_matches('=').as_bytes();
    let mut out = Vec::with_capacity(s.len() / 4 * 3 + 3);
    for c in s.chunks(4) {
        let mut n = 0u32;
        for i in 0..4 {
            let v = match c.get(i) {
                Some(x @ b'A'..=b'Z') => x - b'A',
                Some(x @ b'a'..=b'z') => x - b'a' + 26,
                Some(x @ b'0'..=b'9') => x - b'0' + 52,
                Some(b'+') => 62,
                Some(b'/') => 63,
                Some(_) => return None,
                None => 0,
            };
            n = n << 6 | v as u32;
        }
        if c.len() < 2 {
            return None;
        }
        out.extend_from_slice(&n.to_be_bytes()[1..c.len()]);
    }
    Some(out)
}
pub(crate) fn hash(b: &[u8]) -> String {
    blake3::hash(b).to_hex()[..32].to_string()
}
pub(crate) fn file(id: &str) -> String {
    format!("looks/{id}.json")
}

/// The width and height a JPEG or a GIF says it has; none for anything else. A few bytes that unfold into a picture of gigabytes are
/// not handed to a page.
fn measure(b: &[u8]) -> Option<(u32, u32)> {
    if b.starts_with(b"GIF8") {
        let at = |i: usize| b.get(i..i + 2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u32);
        return Some((at(6)?, at(8)?));
    }
    if !b.starts_with(&[0xff, 0xd8, 0xff]) {
        return None;
    }
    let mut i = 2;
    loop {
        let (mark, kind) = (*b.get(i)?, *b.get(i + 1)?);
        if mark != 0xff {
            return None;
        }
        if kind == 0xff {
            i += 1;
            continue;
        }
        let two = |i: usize| b.get(i..i + 2).map(|x| u16::from_be_bytes([x[0], x[1]]) as u32);
        if matches!(kind, 0xc0..=0xcf) && !matches!(kind, 0xc4 | 0xc8 | 0xcc) {
            return Some((two(i + 7)?, two(i + 5)?));
        }
        i += 2 + two(i + 2)? as usize;
    }
}
pub fn fine(b: &[u8]) -> bool {
    b.len() <= PICTURE && measure(b).is_some_and(|(w, h)| (1..=1024).contains(&w) && (1..=1024).contains(&h))
}

/// Somebody else's program made it: what is not known is left out.
pub fn tidy(l: Look) -> Look {
    let one = |s: String, of: &[&str]| if of.contains(&s.as_str()) { s } else { String::new() };
    let id = |s: String| if s.len() == 32 && s.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) { s } else { String::new() };
    let mut tags: Vec<String> = vec![];
    for t in l.tags {
        if tag(&t) && tags.len() < TAGS && !tags.contains(&t) {
            tags.push(t);
        }
    }
    Look { ink: one(l.ink, INKS), tags, moon: l.moon.filter(|m| *m < 8), hue2: l.hue2.map(|h| h % 360), cover: one(l.cover, COVERS), edge: one(l.edge, EDGES), effect: one(l.effect, EFFECTS), about: wire::text(&l.about).chars().take(190).collect(), pic: id(l.pic), back: id(l.back) }
}

/// For the overview: a picture is named once it is here, and the maker's tag is there for makers.
pub(crate) fn brief(l: &Look, here: &HashSet<String>, maker: bool) -> Value {
    let tags: Vec<&String> = l.tags.iter().filter(|t| maker || *t != MAKER).collect();
    let id = |p: &String| if here.contains(p) { p.clone() } else { String::new() };
    json!({"hue2": l.hue2, "cover": l.cover, "edge": l.edge, "effect": l.effect, "ink": l.ink, "tags": tags, "moon": l.moon, "about": l.about, "pic": id(&l.pic), "back": id(&l.back)})
}

impl Engine {
    /// Who may wear the maker's tag.
    pub fn set_makers(&self, prints: HashSet<String>) {
        if std::mem::replace(&mut self.st().makers, prints.clone()) != prints {
            self.changed();
        }
    }
    /// A friend says to wear the maker's tag.
    pub fn claims_maker(&self) -> bool {
        self.st().looks.friends.values().any(|l| l.tags.iter().any(|t| t == MAKER))
    }
    /// Signed with this PC's own key, and that key: for a code whoever made FoolMoon gives away (src-tauri/src/luna.rs). What is
    /// signed begins with words no message of MoonCall begins with.
    pub fn vouch(&self, what: &[u8]) -> ([u8; 32], [u8; 64]) {
        (*self.key.public().as_bytes(), self.key.sign(what).to_bytes())
    }
    /// The print of this PC's own id, for the server to give the tag to.
    pub fn my_print(&self) -> String {
        print_of(&self.me)
    }

    pub(crate) fn looks_open(disk: &Disk) -> Looks {
        let mut l: Looks = disk.load("looks.json").unwrap_or_default();
        l.here = std::fs::read_dir(disk.dir.join("looks")).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.strip_suffix(".json").map(String::from)).collect();
        l
    }

    /// Writes what changed and lets go of the pictures nobody wears any more.
    pub(crate) fn looks_save(&self, l: &mut Looks) {
        if !std::mem::take(&mut l.new) {
            return;
        }
        if !self.disk.save("looks.json", l) {
            l.new = true;
            return;
        }
        let gone: Vec<String> = { let w = l.wanted(); l.here.iter().filter(|p| !w.contains(p)).cloned().collect() };
        for p in gone {
            let _ = std::fs::remove_file(self.disk.dir.join(file(&p)));
            l.here.remove(&p);
        }
    }

    /// Puts a picture of this PC's own on the disk and gives its name back, for `set_look`.
    fn keep(&self, st: &mut State, b: &[u8]) -> Result<String, String> {
        if !fine(b) {
            return Err("picture".into());
        }
        let id = hash(b);
        if !st.looks.here.contains(&id) {
            if !self.disk.save(&file(&id), &b64(b)) {
                return Err("disk".into());
            }
            st.looks.here.insert(id.clone());
        }
        Ok(id)
    }

    /// `pic` and `back` (their bytes): none leaves the picture as it is, an empty one takes it away.
    pub fn set_look(&self, look: Look, pic: Option<Vec<u8>>, back: Option<Vec<u8>>) -> Result<(), String> {
        {
            let mut st = self.st();
            let mut new = tidy(look);
            (new.pic, new.back) = (st.looks.me.pic.clone(), st.looks.me.back.clone());
            for (b, to) in [(pic, &mut new.pic), (back, &mut new.back)] {
                if let Some(b) = b {
                    *to = if b.is_empty() { String::new() } else { self.keep(&mut st, &b)? };
                }
            }
            if st.looks.me == new {
                return Ok(());
            }
            (st.looks.me, st.looks.new) = (new, true);
        }
        self.look_say(None);
        self.touch();
        self.changed();
        Ok(())
    }

    /// A picture that is here, as base64.
    pub fn picture(&self, id: &str) -> Option<String> {
        self.st().looks.here.contains(id).then(|| self.disk.load::<String>(&file(id))).flatten()
    }

    /// To one who just came it is said even when there is nothing to it: it may have been taken away meanwhile.
    pub(crate) fn look_say(&self, only: Option<&str>) {
        let (to, look) = {
            let st = self.st();
            let to: Vec<String> = st.book.friends.iter().filter(|f| !f.blocked && only.is_none_or(|o| o == f.id) && st.links.contains_key(&f.id)).map(|f| f.id.clone()).collect();
            (to, st.looks.me.clone())
        };
        for p in to {
            self.send(&p, Frame::Look { look: look.clone() });
        }
    }

    pub(crate) fn look_heard(&self, peer: &str, look: Look) {
        {
            let mut st = self.st();
            if !st.friend(peer) {
                return;
            }
            let new = tidy(look);
            if st.looks.friends.get(peer).cloned().unwrap_or_default() != new {
                st.looks.friends.insert(peer.into(), new);
                st.looks.new = true;
            }
        }
        self.looks_due();
        self.touch();
        self.changed();
    }

    /// Asks for the pictures that are not here yet. A call needs the line for itself: they come after it. Asked now and then by the app.
    pub fn looks_due(&self) {
        let ask: Vec<(String, String)> = {
            let mut st = self.st();
            if st.call.is_some() {
                return;
            }
            st.looks.coming.retain(|_, c| c.1.elapsed() < AGAIN);
            let ask: Vec<(String, String)> = st.looks.friends.iter().filter(|(f, _)| st.links.contains_key(*f) && st.friend(f)).flat_map(|(f, l)| [&l.pic, &l.back].map(|p| (f.clone(), p.clone()))).filter(|(_, p)| !p.is_empty() && !st.looks.here.contains(p) && !st.looks.coming.contains_key(p)).collect();
            for (f, p) in &ask {
                st.looks.coming.insert(p.clone(), (f.clone(), Instant::now(), vec![]));
            }
            ask
        };
        for (f, id) in ask {
            self.send(&f, Frame::PicWant { id });
        }
    }

    /// A friend asks for one of this PC's own pictures.
    pub(crate) fn pic_wanted(&self, peer: &str, id: &str) {
        {
            let mut st = self.st();
            let mine = !id.is_empty() && (st.looks.me.pic == id || st.looks.me.back == id);
            let who = (peer.to_string(), id.to_string());
            if !mine || !st.friend(peer) || st.looks.given.get(&who).is_some_and(|t| t.elapsed() < AGAIN / 2) {
                return;
            }
            st.looks.given.insert(who, Instant::now());
        }
        let Some(b) = self.picture(id) else { return };
        let n = b.len().div_ceil(PIECE);
        for (i, part) in b.as_bytes().chunks(PIECE).enumerate() {
            self.send(peer, Frame::PicPart { id: id.into(), last: i + 1 == n, data: String::from_utf8_lossy(part).into_owned() });
        }
    }

    pub(crate) fn pic_part(&self, peer: &str, id: &str, data: &str, last: bool) {
        {
            let mut st = self.st();
            // only what was asked for, from whom it was asked
            let Some((from, _, got)) = st.looks.coming.get_mut(id) else { return };
            if from != peer {
                return;
            }
            got.extend_from_slice(data.as_bytes());
            if got.len() > PICTURE / 3 * 4 + 8 {
                *got = vec![];
                return;
            }
            if !last {
                return;
            }
            // (kept as asked for until `AGAIN` when it is not what it should be, so it is not fetched over and over)
            let text = String::from_utf8(std::mem::take(got)).unwrap_or_default();
            if !unb64(&text).is_some_and(|b| fine(&b) && hash(&b) == id) || !self.disk.save(&file(id), &text) {
                return;
            }
            st.looks.coming.remove(id);
            st.looks.here.insert(id.into());
        }
        self.changed();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_look_from_outside_is_only_what_is_known() {
        let l = tidy(Look { hue2: Some(725), cover: "url(x)".into(), edge: "orbit".into(), effect: "script".into(), about: "a\u{202e}b".repeat(200), pic: "../../x".into(), back: "ab".repeat(16), ..Look::default() });
        assert_eq!((l.hue2, l.cover.as_str(), l.edge.as_str(), l.pic.as_str(), l.back.len()), (Some(5), "", "orbit", "", 32));
        assert_eq!(l.about.chars().count(), 190);
        assert!(l.effect.is_empty());
        assert_eq!(tidy(Look { effect: "snow".into(), ..Look::default() }).effect, "snow");
        assert!(!l.about.contains('\u{202e}'));
    }

    #[test]
    fn tags_are_words_and_the_makers_is_not_for_everybody() {
        let of = |t: &[&str]| tidy(Look { tags: t.iter().map(|t| t.to_string()).collect(), ink: "x".into(), moon: Some(9), ..Look::default() });
        assert_eq!(of(&["clip.2", "clip.2", "<b>", "f-cat", "maker", "shot.1"]).tags, ["clip.2", "f-cat", "maker"]);
        assert!(!tag("clip.4") && !tag("Clip") && !tag("a") && tag("f-night-owl"));
        assert_eq!((of(&[]).ink.as_str(), of(&[]).moon), ("", None));
        let l = of(&["maker", "f-cat"]);
        assert_eq!(brief(&l, &HashSet::new(), false)["tags"], json!(["f-cat"]));
        assert_eq!(brief(&l, &HashSet::new(), true)["tags"], json!(["maker", "f-cat"]));
        assert!(serde_json::to_string(&tidy(Look::default())).unwrap().len() < 5, "nothing chosen, nothing said");
    }

    #[test]
    fn bytes_there_and_back() {
        for n in 0..70u8 {
            let b: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37)).collect();
            assert_eq!(unb64(&b64(&b)), Some(b));
        }
        assert_eq!((b64(b"Moon"), unb64("Mo<n")), ("TW9vbg==".into(), None));
    }

    #[test]
    fn a_picture_is_a_jpeg_or_a_gif_of_a_sane_size() {
        let gif = |w: u16, h: u16| [b"GIF89a".as_slice(), &w.to_le_bytes(), &h.to_le_bytes(), &[0; 3]].concat();
        assert!(fine(&gif(160, 160)));
        assert!(!fine(&gif(65535, 65535)));
        assert!(!fine(&gif(0, 10)));
        let jpeg = |w: u16, h: u16| [&[0xff, 0xd8, 0xff, 0xe0, 0, 4, 0, 0, 0xff, 0xc0, 0, 11, 8][..], &h.to_be_bytes(), &w.to_be_bytes(), &[1, 1, 0x11, 0]].concat();
        assert_eq!(measure(&jpeg(720, 270)), Some((720, 270)));
        assert!(!fine(&jpeg(9000, 100)));
        assert!(!fine(&[0xff, 0xd8, 0xff, 0xe0, 0, 0]));
        assert!(!fine(b"<svg xmlns"));
    }
}

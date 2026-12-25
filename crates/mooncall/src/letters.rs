//! Letters: what is owed to somebody who is away, sealed for them alone and left with the account service until they come.
//!
//! The box has no name on it: its address comes out of a secret only the two PCs can work out from their keys, and whoever
//! fetches from it has to know the word behind the address. The service sees that something lies there, how large it is, and
//! which account left and which fetched it; not what it says. Each letter is locked with a key of its own.
//!
//! The app carries them: this only writes, seals and opens.

use super::*;
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::Aes256Gcm;
use curve25519_dalek::MontgomeryPoint;
use sha2::Digest;

/// The largest letter, before it is sealed.
const LARGEST: usize = 48 * 1024;
/// A letter is as long as the next of these: how much was written is nobody's business.
const STEP: usize = 1024;
/// Somebody who is there gets it directly; so long that is waited for.
const SOON: u64 = 8_000;
/// The most boxes that are looked into.
const BOXES: usize = 400;

#[derive(Default)]
pub struct Letter {
    pub to: String,
    pub address: String,
    pub body: String,
    said: Vec<String>,
    owed: Vec<Value>,
}

/// The secret two PCs share, and the word and the address of the box for what goes to `to`.
fn shared(me: &SecretKey, other: &str) -> Option<[u8; 32]> {
    let them = ed25519_dalek::VerifyingKey::from_bytes(&unhex::<32>(other)?).ok()?.to_montgomery();
    let s = them.mul_clamped(mine(me)).to_bytes();
    (s != [0; 32]).then_some(s)
}
fn mine(me: &SecretKey) -> [u8; 32] {
    ed25519_dalek::SigningKey::from_bytes(&me.to_bytes()).to_scalar_bytes()
}
fn word(shared: &[u8; 32], to: &str) -> String {
    hex(&blake3::derive_key("FoolMoon MoonCall 2026 letter box", &[&shared[..], to.as_bytes()].concat()))
}
fn address(word: &str) -> String {
    hex(&sha2::Sha256::digest(word.as_bytes()))
}
fn lock(once: &[u8; 32], fresh: &[u8; 32], shared: &[u8; 32], to: &str) -> Aes256Gcm {
    let k: [u8; 32] = blake3::derive_key("FoolMoon MoonCall 2026 letter", &[&once[..], fresh, shared, to.as_bytes()].concat());
    Aes256Gcm::new(&k.into())
}

fn seal(shared: &[u8; 32], to: &str, plain: &[u8]) -> Option<String> {
    let mut plain = plain.to_vec();
    plain.resize(plain.len().next_multiple_of(STEP), b' ');
    let (secret, nonce) = (random::<32>(), random::<12>());
    let once = MontgomeryPoint::mul_base_clamped(secret).to_bytes();
    let fresh = ed25519_dalek::VerifyingKey::from_bytes(&unhex::<32>(to)?).ok()?.to_montgomery().mul_clamped(secret).to_bytes();
    let b = lock(&once, &fresh, shared, to).encrypt(&nonce.into(), Payload { msg: &plain, aad: &once }).ok()?;
    Some(look::b64(&[&once[..], &nonce, &b].concat()))
}
fn open(me: &SecretKey, id: &str, shared: &[u8; 32], body: &str) -> Option<Vec<u8>> {
    let b = look::unb64(body)?;
    let (once, rest) = b.split_at_checked(32)?;
    let (nonce, sealed) = rest.split_at_checked(12)?;
    let (once, nonce): ([u8; 32], [u8; 12]) = (once.try_into().ok()?, nonce.try_into().ok()?);
    let fresh = MontgomeryPoint(once).mul_clamped(mine(me)).to_bytes();
    lock(&once, &fresh, shared, id).decrypt(&nonce.into(), Payload { msg: sealed, aad: &once }).ok()
}

impl Engine {
    /// Whether the app carries letters for this PC now. Friends are told, so they only leave some for who fetches them.
    pub fn set_post(&self, on: bool) {
        let to: Vec<String> = {
            let mut st = self.st();
            if std::mem::replace(&mut st.post, on) == on {
                return;
            }
            st.links.keys().cloned().collect()
        };
        for p in to {
            self.send(&p, Frame::Post { on });
        }
        self.changed();
    }

    pub(crate) fn takes_post(&self, peer: &str, on: bool) {
        {
            let mut st = self.st();
            let new = if on { st.book.post.insert(peer.into()) } else { st.book.post.remove(peer) };
            if !new {
                return;
            }
        }
        self.touch();
        self.changed();
    }

    /// What can be left for those who are away.
    pub fn letters(&self) -> Vec<Letter> {
        let st = self.st();
        let t = now();
        let mut out = vec![];
        for p in st.book.post.iter().filter(|p| st.post && st.known(p) && !st.links.contains_key(*p)) {
            let Some(s) = shared(&self.key, p) else { continue };
            let there = st.book.posted.get(p);
            let owed = st.book.owed.get(p).into_iter().flatten().map(|v| (v.clone(), None));
            let mut said = vec![];
            for c in st.convs_with(&self.me, p) {
                let group = (c != *p).then(|| c.clone());
                let Some(chat) = st.chats.get(&c) else { continue };
                said.extend(chat.recent().filter(|m| m.from.is_empty() && !m.gone && m.at + SOON < t && m.to.contains(p) && !m.got.contains(p) && there.is_none_or(|b| !b.contains(&m.id))).filter_map(|m| {
                    Some((serde_json::to_value(Frame::Say(talk::as_said(m, group.clone()))).ok()?, Some(m.id.clone())))
                }));
            }
            // messages first: what is owed may be about one of them
            let mut one: (usize, Vec<Value>, Letter) = (0, vec![], Letter { to: p.clone(), address: address(&word(&s, p)), body: String::new(), said: vec![], owed: vec![] });
            let mut all = vec![];
            for (v, id) in said.into_iter().chain(owed) {
                let n = v.to_string().len();
                if n > LARGEST {
                    continue; // a voice, say: that waits until both are here
                }
                if one.0 + n > LARGEST {
                    let next = Letter { to: p.clone(), address: one.2.address.clone(), body: String::new(), said: vec![], owed: vec![] };
                    all.push(std::mem::replace(&mut one, (0, vec![], next)));
                }
                one.0 += n;
                match id {
                    Some(id) => one.2.said.push(id),
                    None => one.2.owed.push(v.clone()),
                }
                one.1.push(v);
            }
            all.push(one);
            for (_, frames, mut l) in all.into_iter().filter(|a| !a.1.is_empty()).take(8) {
                if let Some(b) = seal(&s, p, Value::Array(frames).to_string().as_bytes()) {
                    l.body = b;
                    out.push(l);
                }
            }
        }
        out
    }

    /// It lies there now.
    pub fn posted(&self, l: Letter) {
        {
            let mut st = self.st();
            if !l.said.is_empty() {
                st.book.posted.entry(l.to.clone()).or_default().extend(l.said);
            }
            if let Some(q) = st.book.owed.get_mut(&l.to) {
                for o in &l.owed {
                    if let Some(at) = q.iter().position(|v| v == o) {
                        q.remove(at);
                    }
                }
                if q.is_empty() {
                    st.book.owed.remove(&l.to);
                }
            }
        }
        self.touch();
        self.changed();
    }

    /// The words that open this PC's boxes, and whose letters lie in each.
    pub fn letter_words(&self) -> Vec<(String, String)> {
        let who: BTreeSet<String> = {
            let st = self.st();
            st.book.friends.iter().map(|f| f.id.clone()).chain(st.book.rooms.iter().filter(|r| r.joined).flat_map(|r| r.group.members.iter().map(|m| m.id.clone()))).filter(|p| *p != self.me && st.known(p)).collect()
        };
        who.into_iter().take(BOXES).filter_map(|p| Some((word(&shared(&self.key, &p)?, &self.me), p))).collect()
    }

    /// Reads a letter from this one. On the disk when it returns; false when it is none of theirs.
    pub fn letter_in(self: &Arc<Self>, from: &str, body: &str) -> bool {
        let Some(frames) = shared(&self.key, from).and_then(|s| open(&self.key, &self.me, &s, body)).and_then(|b| serde_json::from_slice::<Vec<Value>>(&b).ok()) else { return false };
        for f in frames.into_iter().filter_map(|v| serde_json::from_value::<Frame>(v).ok()) {
            // only what may wait: nothing rings or connects because of a letter
            let may = matches!(f, Frame::Say(_) | Frame::Got { .. } | Frame::Seen { .. } | Frame::React { .. } | Frame::Pin { .. } | Frame::Gone { .. } | Frame::Edit { .. } | Frame::Fade { .. }
                | Frame::GroupInvite { .. } | Frame::GroupJoin { .. } | Frame::GroupLeave { .. } | Frame::GroupNow { .. } | Frame::GroupAct { .. });
            if may {
                self.heard(from, f);
            }
        }
        self.flush_disk();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_of_them_find_the_box_and_only_one_opens_the_letter() {
        let k = || SecretKey::from_bytes(&random());
        let (a, b, c) = (k(), k(), k());
        let id = |k: &SecretKey| id_of(&k.public());
        let (ab, ba, ac) = (shared(&a, &id(&b)).unwrap(), shared(&b, &id(&a)).unwrap(), shared(&a, &id(&c)).unwrap());
        assert_eq!(ab, ba);
        assert_eq!(word(&ab, &id(&b)), word(&ba, &id(&b)));
        assert_ne!(word(&ab, &id(&b)), word(&ab, &id(&a)));
        assert_ne!(ab, ac);
        let l = seal(&ab, &id(&b), b"[1]").unwrap();
        assert_eq!(serde_json::from_slice::<Vec<u8>>(&open(&b, &id(&b), &ba, &l).unwrap()).unwrap(), [1]);
        assert_eq!(l.len(), seal(&ab, &id(&b), &[b'1'; 900]).unwrap().len(), "a short one is as long as a longer one");
        assert!(open(&c, &id(&c), &shared(&c, &id(&a)).unwrap(), &l).is_none());
        // not even who wrote it, from its own key and the box's secret alone
        assert!(open(&a, &id(&b), &ab, &l).is_none());
        let mut bad = look::unb64(&l).unwrap();
        bad[60] ^= 1;
        assert!(open(&b, &id(&b), &ba, &look::b64(&bad)).is_none());
        assert!(shared(&a, &"00".repeat(32)).is_none() && shared(&a, "x").is_none());
        assert_eq!(address("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    }
}

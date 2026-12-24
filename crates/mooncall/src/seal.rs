//! The personal key, and what is locked with it: the backup friends (or a server of one's own) keep for somebody whose PC may be
//! wiped one day. Whoever keeps it sees pieces of noise, how many there are and how large.
//!
//! * The key is made once and read back like a code. From it come two things: who one is when one comes back for the backup (never
//!   the same as who one is to friends), and the lock of the head.
//! * The head names the pieces. With a second step on, its list and all pieces are locked with a second secret as well, which is in
//!   the head only as locked by a code on paper or by a passkey. The personal key alone opens nothing then.
//! * A piece is named by its hash, and the same content gives the same piece, so only what changed is sent again.

use crate::code::{bytes, letters};
use crate::look::{b64, unb64};
use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::Aes256Gcm;
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};

type Key = [u8; 32];
/// Pieces grow in steps of this, so their size says little about what was written.
const STEP: usize = 4096;
/// What one piece may unfold to.
const LARGEST: u64 = 32 * 1024 * 1024;

/// A new personal key, as it is shown: 160 bits and a check, in letters that are hard to mix up.
pub fn new_key() -> String {
    write_key(&crate::random())
}
fn write_key(k: &[u8; 20]) -> String {
    let s = letters(&[&k[..], &blake3::hash(k).as_bytes()[..2]].concat());
    format!("MOONKEY-{}", s.as_bytes().chunks(4).map(|c| String::from_utf8_lossy(c)).collect::<Vec<_>>().join("-"))
}
/// None when it is not a whole, unspoiled key.
pub fn read_key(text: &str) -> Option<[u8; 20]> {
    let t = text.trim().to_ascii_uppercase();
    if t.len() > 200 {
        return None;
    }
    let b = bytes(t.split_once("KEY-").map_or(t.as_str(), |t| t.1))?;
    let (k, sum) = b.split_at_checked(20)?;
    (blake3::hash(k).as_bytes()[..2] == *sum).then(|| k.try_into().ok()).flatten()
}

/// What the personal key gives.
#[derive(Clone)]
pub struct Keys {
    /// Who one is when one comes back.
    pub back: iroh::SecretKey,
    head: Key,
}
impl Keys {
    pub fn of(text: &str) -> Option<Keys> {
        let k = read_key(text)?;
        Some(Keys { back: iroh::SecretKey::from_bytes(&blake3::derive_key("FoolMoon MoonCall 2026 who comes back for a backup", &k)), head: blake3::derive_key("FoolMoon MoonCall 2026 head of a backup", &k) })
    }
    pub fn back_id(&self) -> String {
        crate::id_of(&self.back.public())
    }
    /// The lock of the list and the pieces.
    pub fn pieces(&self, second: Option<&Key>) -> Key {
        blake3::derive_key("FoolMoon MoonCall 2026 pieces of a backup", &[&self.head[..], second.map_or(&[][..], |s| &s[..])].concat())
    }
}

fn lock(key: &Key, nonce: [u8; 12], what: &str, plain: &[u8]) -> Vec<u8> {
    let sealed = Aes256Gcm::new(key.into()).encrypt(&nonce.into(), Payload { msg: plain, aad: what.as_bytes() }).expect("it fits in memory");
    [&nonce[..], &sealed].concat()
}
fn unlock(key: &Key, what: &str, b: &[u8]) -> Option<Vec<u8>> {
    let (nonce, sealed) = b.split_at_checked(12)?;
    let nonce: [u8; 12] = nonce.try_into().ok()?;
    Aes256Gcm::new(key.into()).decrypt(&nonce.into(), Payload { msg: sealed, aad: what.as_bytes() }).ok()
}

/// The name a piece goes by.
pub fn name(piece: &[u8]) -> String {
    crate::hex(&blake3::hash(piece).as_bytes()[..20])
}
pub fn is_name(s: &str) -> bool {
    crate::unhex::<20>(s).is_some() && !s.bytes().any(|b| b.is_ascii_uppercase())
}

pub fn piece(key: &Key, plain: &[u8]) -> Vec<u8> {
    let mut z = flate2::write::DeflateEncoder::new(vec![0; 4], flate2::Compression::default());
    let _ = z.write_all(plain);
    let mut b = z.finish().unwrap_or_default();
    let n = (b.len() - 4) as u32;
    b[..4].copy_from_slice(&n.to_le_bytes());
    b.resize(b.len().next_multiple_of(STEP), 0);
    // made from the content with a key of its own: never the same for two contents, always the same for one
    let by = blake3::derive_key("FoolMoon MoonCall 2026 nonce of a piece", key);
    let nonce = blake3::keyed_hash(&by, &b).as_bytes()[..12].try_into().unwrap();
    lock(key, nonce, "piece", &b)
}
pub fn open_piece(key: &Key, b: &[u8]) -> Option<Vec<u8>> {
    let b = unlock(key, "piece", b)?;
    let (n, z) = b.split_at_checked(4)?;
    let z = z.get(..u32::from_le_bytes(n.try_into().ok()?) as usize)?;
    let mut out = vec![];
    flate2::read::DeflateDecoder::new(z).take(LARGEST).read_to_end(&mut out).ok()?;
    Some(out)
}

/// One file of the backup: which it is, and the piece it is in.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub n: String,
    pub id: String,
    pub size: u64,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct List {
    pub files: Vec<File>,
    /// Pages of old conversations there was no room for.
    pub left: usize,
    /// Who keeps it, so the new PC goes on with them.
    pub with: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Passkey {
    pub id: String,
    pub name: String,
    /// The second secret, locked by what the passkey answers.
    pub lock: String,
}
/// The second step as it may be written down: the secret itself is not in it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Second {
    /// The secret, locked by the code on paper.
    pub code: String,
    pub passkeys: Vec<Passkey>,
}

/// How somebody shows the second step.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Proof {
    pub code: String,
    /// A passkey's id and its answer (base64).
    pub passkey: String,
    pub answer: String,
}

/// Five groups of four: a hundred bits, so nobody tries them all.
pub fn new_code() -> String {
    letters(&crate::random::<13>()).as_bytes()[..20].chunks(4).map(|c| String::from_utf8_lossy(c)).collect::<Vec<_>>().join("-")
}
fn code_key(code: &str) -> Key {
    let plain: String = code.to_ascii_uppercase().chars().filter(char::is_ascii_alphanumeric).map(|c| match c { 'O' => '0', 'I' | 'L' => '1', 'U' => 'V', c => c }).collect();
    blake3::derive_key("FoolMoon MoonCall 2026 code of the second step", plain.as_bytes())
}
fn answer_key(answer: &str) -> Option<Key> {
    let b = unb64(answer).filter(|b| b.len() >= 32)?;
    Some(blake3::derive_key("FoolMoon MoonCall 2026 passkey of the second step", &b))
}
pub fn by_code(secret: &Key, code: &str) -> String {
    b64(&lock(&code_key(code), crate::random(), "code", secret))
}
pub fn by_passkey(secret: &Key, id: &str, name: &str, answer: &str) -> Option<Passkey> {
    let ok = (1..=1400).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    let lock = b64(&lock(&answer_key(answer)?, crate::random(), "passkey", secret));
    ok.then(|| Passkey { id: id.into(), name: crate::wire::name(name), lock })
}
impl Second {
    pub fn open(&self, p: &Proof) -> Option<Key> {
        let b = if p.passkey.is_empty() {
            unlock(&code_key(&p.code), "code", &unb64(&self.code)?)?
        } else {
            let k = self.passkeys.iter().find(|k| k.id == p.passkey)?;
            unlock(&answer_key(&p.answer)?, "passkey", &unb64(&k.lock)?)?
        };
        b.try_into().ok()
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Head {
    pub v: u32,
    pub at: u64,
    pub second: Option<Second>,
    list: String,
}
impl Head {
    pub fn seal(keys: &Keys, at: u64, second: Option<(&Key, &Second)>, list: &List) -> Vec<u8> {
        let list = b64(&lock(&keys.pieces(second.map(|s| s.0)), crate::random(), "list", &serde_json::to_vec(list).unwrap_or_default()));
        let h = Head { v: 1, at, second: second.map(|s| s.1.clone()), list };
        lock(&keys.head, crate::random(), "head", &serde_json::to_vec(&h).unwrap_or_default())
    }
    pub fn open(keys: &Keys, b: &[u8]) -> Option<Head> {
        serde_json::from_slice(&unlock(&keys.head, "head", b)?).ok()
    }
    pub fn list(&self, keys: &Keys, second: Option<&Key>) -> Option<List> {
        serde_json::from_slice(&unlock(&keys.pieces(second), "list", &unb64(&self.list)?)?).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_personal_key_reads_back_and_a_slip_is_noticed() {
        let k = new_key();
        assert_eq!(k.len(), 8 + 36 + 8, "{k}");
        let is = read_key(&k).unwrap();
        assert_eq!(read_key(&k.to_lowercase().replace('-', " ").replacen("moonkey ", "moonkey-", 1)), Some(is));
        assert_eq!(read_key(k.trim_start_matches("MOONKEY-")), Some(is));
        assert_eq!(write_key(&is), k);
        let mut bad: Vec<char> = k.chars().collect();
        bad[10] = if bad[10] == '7' { '8' } else { '7' };
        assert_eq!(read_key(&bad.into_iter().collect::<String>()), None);
        assert!(read_key("").is_none() && read_key("MOON-AAAA").is_none() && read_key(&k[..40]).is_none());
        assert!(crate::code::Code::read(&k).is_none(), "it is no invite");
    }

    #[test]
    fn keys_never_change() {
        // whoever wrote a key down opens an old backup with it for good
        let k = Keys::of(&write_key(&[7; 20])).unwrap();
        let all = format!("{} {}", k.back_id(), crate::hex(&k.pieces(Some(&[9; 32]))));
        assert_eq!(all, "9e498979a898449e13858d1fad321463c95ab01e16f5076c9fbb6e556a766dce 4d039899e803e62efdc891ef8b42df785e39fa1bc5a9e95c5bed00ba480b6142");
    }

    #[test]
    fn a_piece_is_the_same_for_the_same_and_opens_with_its_key_only() {
        let (a, b) = ([1; 32], [2; 32]);
        let p = piece(&a, b"hello there");
        assert_eq!(p, piece(&a, b"hello there"));
        assert_ne!(p[..12], piece(&a, b"hello therf")[..12]);
        assert_eq!(p.len(), 4096 + 12 + 16);
        assert!(!p.windows(5).any(|w| w == b"hello"));
        assert_eq!(open_piece(&a, &p).unwrap(), b"hello there");
        assert!(open_piece(&b, &p).is_none());
        let mut bad = p.clone();
        bad[40] ^= 1;
        assert!(open_piece(&a, &bad).is_none());
        assert!(is_name(&name(&p)) && !is_name("../x") && !is_name(&name(&p).to_uppercase()));
    }

    #[test]
    fn with_a_second_step_the_personal_key_alone_opens_nothing() {
        let keys = Keys::of(&new_key()).unwrap();
        let list = List { files: vec![File { n: "me".into(), id: "x".into(), size: 1 }], ..Default::default() };
        let plain = Head::open(&keys, &Head::seal(&keys, 5, None, &list)).unwrap();
        assert_eq!((plain.at, plain.list(&keys, None)), (5, Some(list.clone())));

        let (secret, code, answer) = ([3; 32], new_code(), b64(&[4; 32]));
        assert_eq!(code.len(), 24);
        let mut second = Second { code: by_code(&secret, &code), passkeys: vec![by_passkey(&secret, "abc_-9", "My phone", &answer).unwrap()] };
        assert!(by_passkey(&secret, "a b", "x", &answer).is_none() && by_passkey(&secret, "ab", "x", "AAAA").is_none());
        let sealed = Head::seal(&keys, 6, Some((&secret, &second)), &list);
        let h = Head::open(&keys, &sealed).unwrap();
        assert!(h.list(&keys, None).is_none());
        let s = h.second.clone().unwrap();
        let by = |p: Proof| s.open(&p).and_then(|k| h.list(&keys, Some(&k)));
        assert_eq!(by(Proof { code: code.to_lowercase().replace('-', " "), ..Default::default() }), Some(list.clone()));
        assert_eq!(by(Proof { passkey: "abc_-9".into(), answer: answer.clone(), ..Default::default() }), Some(list));
        assert_eq!(by(Proof { code: new_code(), ..Default::default() }), None);
        assert_eq!(by(Proof { passkey: "abc_-9".into(), answer: b64(&[5; 32]), ..Default::default() }), None);
        assert!(Head::open(&Keys::of(&new_key()).unwrap(), &sealed).is_none());
        // locks of one kind do not open as another
        second.code = second.passkeys[0].lock.clone();
        assert!(second.open(&Proof { code, ..Default::default() }).is_none());
    }
}

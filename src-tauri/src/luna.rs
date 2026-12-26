//! Luna: what is only for its members, and the codes that open it for a week.
//!
//! - Luna is not sold yet. Until it is, whoever makes FoolMoon has it, a copy built to be worked on, and whoever was given a code.
//! - A code is made by the maker alone: it is signed with the key of their MoonCall. The PC it is used on asks the server whose
//!   key the maker's is (the list the maker's tag goes by) and checks the signature by itself; nothing is sent about who uses which code.
//! - A code opens Luna for its days from the moment it is used, once on a PC, and has to be used within a month. No server counts
//!   how many PCs used one, so a code that is passed on works for the next person too.

use crate::{packs, vault};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const DAY: u64 = 86_400;
/// How long a trial is, and how long a code waits to be used.
const TRIAL: u8 = 7;
const WAITS: u64 = 30;
const START: &str = "LUNA-";
/// version, days, the last day it can be used on (since 1970), a number of its own
const HEAD: usize = 1 + 1 + 2 + 8;
/// … then the maker's key and the signature
const LONG: usize = HEAD + 32 + 64;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Kept {
    /// Open until then (seconds since 1970).
    until: u64,
    /// The codes used here.
    used: Vec<String>,
    /// The latest moment seen: a clock set back opens nothing again.
    seen: u64,
    /// This account made FoolMoon, as last known; MoonCall is not up yet when the windows first ask.
    maker: bool,
}

static KEPT: Mutex<Option<Kept>> = Mutex::new(None);

fn file() -> PathBuf {
    crate::store::dir().join("luna.dat")
}
fn now() -> u64 {
    crate::chats::now_ms() / 1000
}
fn with<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    let mut g = KEPT.lock().unwrap_or_else(|e| e.into_inner());
    let k = g.get_or_insert_with(|| vault::read(&file()).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
    let was = k.clone();
    let r = f(k);
    if *k != was {
        let _ = vault::write_sealed(&file(), &serde_json::to_vec(k).unwrap_or_default());
    }
    r
}

/// Seconds left of what a code opened.
fn left(k: &Kept, now: u64) -> u64 {
    k.until.saturating_sub(now.max(k.seen))
}

/* ---- the codes ---- */

/// What is signed: never the same bytes as anything else MoonCall signs.
fn words(head: &[u8]) -> Vec<u8> {
    [b"foolmoon luna code\n".as_slice(), head].concat()
}
fn write(days: u8, last: u16, own: [u8; 8], sign: impl FnOnce(&[u8]) -> ([u8; 32], [u8; 64])) -> String {
    let mut b = vec![1, days];
    b.extend(last.to_be_bytes());
    b.extend(own);
    let (key, sig) = sign(&words(&b));
    b.extend(key);
    b.extend(sig);
    format!("{START}{}", packs::b64url_encode(&b))
}
#[derive(Debug, PartialEq)]
struct Code {
    days: u8,
    last: u64,
    own: String,
    /// Whose key signed it, as MoonCall writes a key.
    by: String,
}
/// A code whose signature is right; `None` for anything else. Spaces and line ends from a message do no harm.
fn read(text: &str) -> Option<Code> {
    let t: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    let b = packs::b64url_decode(t.strip_prefix(START)?)?;
    if b.len() != LONG || b[0] != 1 || !(1..=31).contains(&b[1]) {
        return None;
    }
    let (head, rest) = b.split_at(HEAD);
    let key: [u8; 32] = rest[..32].try_into().ok()?;
    let sig: [u8; 64] = rest[32..].try_into().ok()?;
    ed25519_dalek::VerifyingKey::from_bytes(&key).ok()?.verify_strict(&words(head), &ed25519_dalek::Signature::from_bytes(&sig)).ok()?;
    let hex = |b: &[u8]| b.iter().map(|b| format!("{b:02x}")).collect::<String>();
    Some(Code { days: b[1], last: u16::from_be_bytes([b[2], b[3]]) as u64, own: hex(&b[4..HEAD]), by: hex(&key) })
}

#[derive(Debug, PartialEq)]
enum No {
    Used,
    Late,
}
fn take(k: &mut Kept, c: &Code, now: u64) -> Result<(), No> {
    let now = now.max(k.seen);
    if k.used.contains(&c.own) {
        return Err(No::Used);
    }
    if now / DAY > c.last {
        return Err(No::Late);
    }
    k.used.push(c.own.clone());
    k.seen = now;
    // one used while another still runs is added to it
    k.until = k.until.max(now) + c.days as u64 * DAY;
    Ok(())
}

/* ---- for the windows ---- */

fn state() -> Value {
    let maker = crate::cloud::people::am_maker();
    let up = crate::call::engine().is_some();
    with(|k| {
        let t = now();
        // written once an hour at most: a clock set back by more than that is noticed
        if t > k.seen + 3600 {
            k.seen = t;
        }
        // (without MoonCall it is not known, and stays what it was)
        if maker || (up && crate::cloud::people::knows_makers()) {
            k.maker = maker;
        }
        let left = left(k, t);
        json!({ "has": cfg!(debug_assertions) || k.maker || left > 0, "maker": k.maker, "left": left, "tried": !k.used.is_empty() })
    })
}

#[tauri::command]
pub fn luna_state() -> Value {
    state()
}

/// A new code, for the maker to give away.
#[tauri::command]
pub fn luna_code() -> Result<String, String> {
    let t = crate::tools::t;
    let e = crate::call::engine().ok_or_else(|| t("Kod üretmek için MoonCall açık olmalı.", "MoonCall has to be on to make a code."))?;
    if !crate::cloud::people::am_maker() {
        return Err(t("Kodları yalnız FoolMoon'u yapan üretebilir.", "Only whoever makes FoolMoon can make codes."));
    }
    let mut own = [0; 8];
    getrandom::fill(&mut own).map_err(|e| e.to_string())?;
    Ok(write(TRIAL, (now() / DAY + WAITS) as u16, own, |b| e.vouch(b)))
}

#[tauri::command]
pub async fn luna_use(app: AppHandle, code: String) -> Result<Value, String> {
    let got = tauri::async_runtime::spawn_blocking(move || {
        let t = crate::tools::t;
        let c = read(&code).ok_or_else(|| t("Bu kod doğru görünmüyor. Baştan sona kopyalandığından emin ol.", "That code does not look right. Make sure all of it was copied."))?;
        if !crate::cloud::people::is_maker(&c.by)? {
            return Err(t("Bu kod geçerli değil.", "That code is not valid."));
        }
        with(|k| take(k, &c, now())).map_err(|e| match e {
            No::Used => t("Bu kod bu bilgisayarda daha önce kullanıldı.", "That code was used on this PC before."),
            No::Late => t("Bu kodun süresi geçmiş.", "That code is too old to be used."),
        })?;
        Ok(state())
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.emit("luna", &got);
    Ok(got)
}

/// Tells the windows when Luna opens or ends: asked seldom, and to the minute when a trial runs out.
pub fn watch(app: AppHandle) {
    let _ = std::thread::Builder::new().name("luna".into()).spawn(move || {
        let mut was = state()["has"] == true;
        let mut n = 0;
        loop {
            let left = with(|k| left(k, now()));
            let soon = if n < 4 { 20 } else { 1800 };
            n += 1;
            std::thread::sleep(Duration::from_secs(if left > 0 { soon.min(left + 1) } else { soon }));
            let s = state();
            let has = s["has"] == true;
            if has != was {
                was = has;
                let _ = app.emit("luna", &s);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn made(days: u8, last: u16, own: u8) -> String {
        let key = SigningKey::from_bytes(&[7; 32]);
        write(days, last, [own; 8], |b| (key.verifying_key().to_bytes(), key.sign(b).to_bytes()))
    }

    #[test]
    fn a_code_says_who_made_it_and_nothing_in_it_can_be_changed() {
        let code = made(7, 20_000, 1);
        let c = read(&code).unwrap();
        assert_eq!((c.days, c.last, c.own.as_str()), (7, 20_000, "0101010101010101"));
        assert_eq!(c.by, SigningKey::from_bytes(&[7; 32]).verifying_key().to_bytes().iter().map(|b| format!("{b:02x}")).collect::<String>());
        assert_eq!(read(&format!("  {}\r\n {} ", &code[..40], &code[40..])), Some(c), "as it comes out of a message");
        // any one letter changed
        for i in START.len()..code.len() - 1 {
            let mut b = code.clone().into_bytes();
            b[i] = if b[i] == b'A' { b'B' } else { b'A' };
            assert_eq!(read(std::str::from_utf8(&b).unwrap()), None, "letter {i}");
        }
        for wrong in ["", "LUNA-", "luna", &code[..100], &made(0, 20_000, 1), &made(200, 20_000, 1)] {
            assert_eq!(read(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_week_from_its_use_once_and_no_clock_brings_it_back() {
        let (c, t) = (read(&made(7, 20_000, 1)).unwrap(), 19_990 * DAY + 500);
        let mut k = Kept::default();
        assert_eq!(left(&k, t), 0);
        assert_eq!(take(&mut k, &c, t), Ok(()));
        assert_eq!((left(&k, t), left(&k, t + 6 * DAY), left(&k, t + 7 * DAY)), (7 * DAY, DAY, 0));
        assert_eq!(take(&mut k, &c, t + 1), Err(No::Used));
        // seen at its end, then the clock goes back
        k.seen = t + 7 * DAY;
        assert_eq!(left(&k, t), 0);
        // another code while one runs is added; one that waited too long opens nothing
        let mut k = Kept::default();
        take(&mut k, &c, t).unwrap();
        take(&mut k, &read(&made(7, 20_000, 2)).unwrap(), t + DAY).unwrap();
        assert_eq!(left(&k, t + DAY), 13 * DAY);
        assert_eq!(take(&mut Kept::default(), &c, 20_001 * DAY), Err(No::Late));
        assert_eq!(take(&mut Kept::default(), &c, 20_000 * DAY + 80_000), Ok(()), "its last day counts");
    }
}

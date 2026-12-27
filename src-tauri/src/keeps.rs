//! What the user has kept here on purpose, beside the facts in memory.rs: pieces of the screen, habits, what was spent and birthdays.
//!
//! All of it stays on this PC, sealed for this Windows account (keeps.json, and the pictures in kept\). Nothing of it goes to a model:
//! it is said back by `intent/kept.rs`. What is taken out can be put back for a day.

use crate::{vault, Lock};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Mutex;

/// Taken out: gone for good after this long, in ms.
const LINGER: u64 = 24 * 3600 * 1000;
/// So many of the screen, and so much text of one.
const MOST_SEEN: usize = 300;
const MOST_TEXT: usize = 12_000;
const MOST_LINES: usize = 20_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum What {
    /// A window as it was: the picture is beside it, sealed.
    Seen { app: String, title: String, about: String, text: String },
    Did { habit: String, n: f64, unit: String },
    Spent { v: f64, cur: String, on: String },
    /// `year` is 0 when it was not said; `told`: the day (since 1970) it was last told of.
    Born { who: String, month: u32, day: u32, year: i64, told: i64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub id: u64,
    /// Unix milliseconds.
    pub at: u64,
    pub what: What,
    /// When it was taken out, 0 while it is there.
    #[serde(default)]
    pub gone: u64,
}

static ALL: Mutex<Option<Vec<Kept>>> = Mutex::new(None);
#[cfg(test)]
pub static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

fn dir() -> PathBuf {
    #[cfg(test)]
    return DIR.guard().clone().unwrap_or_else(|| std::env::temp_dir().join(format!("fm-keeps-{}", std::process::id())));
    #[cfg(not(test))]
    crate::store::dir()
}
fn file() -> PathBuf {
    dir().join("keeps.json")
}
fn picture_file(id: u64) -> PathBuf {
    dir().join("kept").join(format!("{id}.dat"))
}

/// `f` with everything there is. `save`: it may have changed something.
fn with<R>(save: bool, f: impl FnOnce(&mut Vec<Kept>) -> R) -> std::io::Result<R> {
    let mut all = ALL.guard();
    let v = all.get_or_insert_with(|| {
        let mut v: Vec<Kept> = crate::store::parse(&file(), vault::read(&file())).unwrap_or_default();
        let old = crate::notes::now().saturating_sub(LINGER);
        v.retain(|k| {
            let stays = k.gone == 0 || k.gone > old;
            if !stays {
                let _ = std::fs::remove_file(picture_file(k.id));
            }
            stays
        });
        v
    });
    if !save {
        return Ok(f(v));
    }
    let before = v.clone();
    let r = f(v);
    if *v != before {
        if let Err(e) = serde_json::to_vec(v).map_err(std::io::Error::other).and_then(|b| vault::write(&file(), &b)) {
            // what is not on the disk was not kept, and is not said to be
            *v = before;
            return Err(e);
        }
    }
    Ok(r)
}

/// Everything that is there, the oldest first.
pub fn all() -> Vec<Kept> {
    with(false, |v| v.iter().filter(|k| k.gone == 0).cloned().collect()).unwrap_or_default()
}

fn next(v: &[Kept]) -> u64 {
    v.iter().map(|k| k.id).max().unwrap_or(0) + 1
}

/// Keeps it; a second birthday of the same person takes the place of the first. Its number, for taking it back.
pub fn add(mut what: What) -> Result<u64, String> {
    if let What::Seen { text, .. } = &mut what {
        *text = text.chars().take(MOST_TEXT).collect();
    }
    with(true, |v| {
        let now = crate::notes::now();
        if let What::Born { who, .. } = &what {
            let same = crate::intent::norm(who);
            for k in v.iter_mut().filter(|k| k.gone == 0 && matches!(&k.what, What::Born { who, .. } if crate::intent::norm(who) == same)) {
                k.gone = now;
            }
        }
        let id = next(v);
        v.push(Kept { id, at: now, what, gone: 0 });
        // the oldest pictures make room
        let seen: Vec<u64> = v.iter().filter(|k| k.gone == 0 && matches!(k.what, What::Seen { .. })).map(|k| k.id).collect();
        let old = &seen[..seen.len().saturating_sub(MOST_SEEN)];
        v.iter_mut().filter(|k| old.contains(&k.id)).for_each(|k| k.gone = now);
        let over = v.len().saturating_sub(MOST_LINES);
        v.drain(..over);
        id
    })
    .map_err(|e| e.to_string())
}

/// The picture that belongs to `id`, sealed always: it is a piece of the screen.
pub fn put_picture(id: u64, png: &[u8]) -> Result<(), String> {
    let p = picture_file(id);
    std::fs::create_dir_all(p.parent().unwrap_or(&p)).and_then(|_| vault::write_sealed(&p, png)).map_err(|e| e.to_string())
}
pub fn picture(id: u64) -> Option<Vec<u8>> {
    vault::read(&picture_file(id))
}

/// Takes these out. They can be put back for a day.
pub fn take_out(ids: &[u64]) -> Result<(), String> {
    let now = crate::notes::now();
    with(true, |v| v.iter_mut().filter(|k| k.gone == 0 && ids.contains(&k.id)).for_each(|k| k.gone = now)).map_err(|e| e.to_string())
}
pub fn put_back(ids: &[u64]) -> Result<(), String> {
    with(true, |v| v.iter_mut().filter(|k| ids.contains(&k.id)).for_each(|k| k.gone = 0)).map_err(|e| e.to_string())
}

/// This birthday was told of on `day`.
pub fn told(id: u64, on: i64) {
    let _ = with(true, |v| {
        for k in v.iter_mut().filter(|k| k.id == id) {
            if let What::Born { told, .. } = &mut k.what {
                *told = on;
            }
        }
    });
}

/// Written anew the way Settings now says (sealed or plain).
pub fn resave() {
    let _ = with(false, |v| {
        if !v.is_empty() {
            let _ = serde_json::to_vec(v).map(|b| vault::write(&file(), &b));
        }
    });
}

#[cfg(test)]
pub static TURN: Mutex<()> = Mutex::new(());
/// An empty place of its own for one test.
#[cfg(test)]
pub fn fresh(name: &str) -> std::sync::MutexGuard<'static, ()> {
    let turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let d = std::env::temp_dir().join(format!("fm-keeps-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    *DIR.guard() = Some(d);
    *ALL.guard() = None;
    turn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_kept_is_there_after_a_restart_and_comes_back_when_it_was_taken_out() {
        let _t = fresh("store");
        let a = add(What::Did { habit: "su".into(), n: 2.0, unit: "bardak".into() }).unwrap();
        let b = add(What::Seen { app: "Chrome".into(), title: "Fatura".into(), about: String::new(), text: "x".repeat(MOST_TEXT + 5) }).unwrap();
        put_picture(b, b"png").unwrap();
        *ALL.guard() = None;
        let v = all();
        assert!(v.len() == 2 && v[0].id == a && matches!(&v[1].what, What::Seen { text, .. } if text.len() == MOST_TEXT));
        assert_eq!(picture(b).as_deref(), Some(&b"png"[..]));
        take_out(&[b]).unwrap();
        assert_eq!(all().len(), 1);
        put_back(&[b]).unwrap();
        assert_eq!((all().len(), picture(b).is_some()), (2, true));
        // a day later it is gone, and its picture with it
        take_out(&[b]).unwrap();
        with(true, |v| v[1].gone -= LINGER + 1000).unwrap();
        *ALL.guard() = None;
        assert_eq!((all().len(), picture(b)), (1, None));
    }

    #[test]
    fn a_birthday_told_again_takes_the_place_of_the_first() {
        let _t = fresh("born");
        let born = |who: &str, day| What::Born { who: who.into(), month: 3, day, year: 0, told: 0 };
        let a = add(born("Ayşe", 12)).unwrap();
        let b = add(born("ayşe", 13)).unwrap();
        assert_eq!(all().iter().map(|k| k.id).collect::<Vec<_>>(), [b]);
        // taken back: the first one stands again
        take_out(&[b]).unwrap();
        put_back(&[a]).unwrap();
        assert_eq!(all()[0].id, a);
    }
}

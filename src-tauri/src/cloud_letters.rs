//! Carries MoonCall's sealed letters (crates/mooncall/src/letters.rs): what was written to a friend whose PC is off waits on the server
//! until they fetch it. The server sees a box without a name and noise in it, never who wrote it or who it is for.

use super::*;
use std::collections::HashMap;
use std::time::Instant;

const FETCH: Duration = Duration::from_secs(4 * 60);
/// The server had enough for now, or it could not be reached.
const REST: Duration = Duration::from_secs(20 * 60);
/// So long is a box that was full, or took nothing, left alone. Asking it again and again would use up what one may send to the others.
const FULL: Duration = Duration::from_secs(6 * 3600);

/// Signed in, wanted, and the privacy level lets it.
fn wanted(st: &State) -> bool {
    !st.user_id.is_empty() && !st.again && !people::quiet() && !crate::settings::stored().call_post_off
}

/// Leaves what waits. False: enough for now.
fn leave(st: &mut State, letters: Vec<mooncall::letters::Letter>, full: &mut HashMap<String, Instant>, mut left: impl FnMut(mooncall::letters::Letter)) -> Result<bool, String> {
    for l in letters {
        if full.contains_key(&l.address) {
            continue;
        }
        match people::rpc(st, "post_drop", json!({"box_": l.address, "body_": l.body}))?.as_str() {
            Some("ok") => left(l),
            // (a full box: the friend was away for very long; it waits until both are here)
            Some("full" | "form") => _ = full.insert(l.address, Instant::now()),
            _ => return Ok(false),
        }
    }
    Ok(true)
}
/// Fetches what came. A letter is deleted there once `read` has it on this disk.
fn fetch(st: &mut State, words: &[(String, String)], read: impl Fn(&str, &str)) -> Result<(), String> {
    if words.is_empty() {
        return Ok(());
    }
    let all: Vec<&str> = words.iter().map(|w| w.0.as_str()).collect();
    for _ in 0..20 {
        let v = people::rpc(st, "post_take", json!({"words_": all}))?;
        let mut ids = vec![];
        for l in v["letters"].as_array().into_iter().flatten() {
            if let Some(w) = words.iter().find(|w| l["word"] == w.0.as_str()) {
                read(&w.1, l["body"].as_str().unwrap_or_default());
                ids.push(l["id"].clone());
            }
        }
        if ids.is_empty() {
            break;
        }
        people::rpc(st, "post_done", json!({"words_": all, "ids_": ids}))?;
        if v["more"] != true {
            break;
        }
    }
    Ok(())
}

pub fn start() {
    if base().is_empty() {
        return;
    }
    std::thread::spawn(|| {
        std::thread::sleep(Duration::from_secs(12));
        let (mut fetched, mut rests): (Option<Instant>, Option<Instant>) = (None, None);
        let mut full: HashMap<String, Instant> = HashMap::new();
        loop {
            if let Some(e) = crate::call::engine() {
                let mut st = load();
                let on = wanted(&st);
                e.set_post(on);
                let ready = on && rests.is_none_or(|r| r.elapsed() > REST);
                full.retain(|_, at| at.elapsed() < FULL);
                let mut letters = if ready { e.letters() } else { vec![] };
                letters.retain(|l| !full.contains_key(&l.address));
                let look = ready && fetched.is_none_or(|f| f.elapsed() > FETCH);
                if look || !letters.is_empty() {
                    let _turn = TURN.guard();
                    st = load();
                    let said = leave(&mut st, letters, &mut full, |l| e.posted(l)).and_then(|more| {
                        if look {
                            fetched = Some(Instant::now());
                            fetch(&mut st, &e.letter_words(), |from, body| _ = e.letter_in(from, body))?;
                        }
                        Ok(more)
                    });
                    rests = (said != Ok(true)).then(Instant::now);
                }
            } else {
                fetched = None;
            }
            std::thread::sleep(Duration::from_secs(10));
        }
    });
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use mooncall::letters::Letter;

    /// Part of the account's own test, for there is one server for all of them.
    pub fn a_letter_goes_and_comes(st: &mut State) {
        let l = |a: &str| {
            let mut l = Letter::default();
            (l.address, l.body) = (a.into(), "QUJD".into());
            l
        };
        let (mut left, mut full) = (vec![], HashMap::new());
        assert!(leave(st, vec![l("full"), l("box-1"), l("full")], &mut full, |l| left.push(l.address)).unwrap());
        assert_eq!((left, full.len()), (vec!["box-1".to_string()], 1));
        let got = std::cell::RefCell::new(vec![]);
        let words = [("word-1".to_string(), "ada".to_string())];
        fetch(st, &words, |from, body| got.borrow_mut().push((from.to_string(), body.to_string()))).unwrap();
        fetch(st, &words, |_, _| panic!("a letter comes once")).unwrap();
        assert_eq!(got.into_inner(), [("ada".to_string(), "QUJD".to_string())]);
    }
}

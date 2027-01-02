//! Done while it is still being said. "Chrome'u aç, sesi 30 yap ve…": what is already finished of a longer request is done at once, the
//! rest when the sentence ends. Only what hurts nobody if it was misheard is done early (an app, a site or a folder opened, the sound,
//! the music paused), and only once two readings in a row agree on it and more words have followed. What is put right in the same
//! breath ("sesi 50 yap, yok 30 yap") is put right. The same rules take a whole request apart that is a list of quick things.

use crate::intent::{norm, parse, Intent};
use crate::Lock;
use serde_json::json;
use std::sync::Mutex;
use std::time::{Duration, Instant};

#[derive(Default)]
struct Said {
    /// MoonAgent is the one spoken to; nobody else knows what was done early.
    moon: bool,
    /// The finished parts of the reading before.
    last: Vec<String>,
    did: Vec<String>,
    /// A part that could not be done early: it and what follows waits for the end.
    stuck: bool,
    at: Option<Instant>,
}
static SAID: Mutex<Option<Said>> = Mutex::new(None);
/// For the model, when the rest is its work.
static NOTE: Mutex<String> = Mutex::new(String::new());

/// Words that stand between two requests, folded as `norm` folds them.
const BETWEEN: &[&str] = &["ve", "sonra", "ardindan", "ayrica", "and", "then", "also", "plus"];
/// "açıp", "kapatıp": one request ends here and another follows.
const JOINED: &[(&str, &str)] = &[("acip", "aç"), ("kapatip", "kapat"), ("yapip", "yap"), ("baslatip", "başlat"), ("durdurup", "durdur"), ("kisip", "kıs"), ("calip", "çal"), ("getirip", "getir")];
/// What somebody says to put right what they just said.
const MEND: &[&str] = &["yok", "hayir", "pardon", "dur", "yani", "aslinda", "no", "wait", "sorry", "actually", "i mean", "oops"];

/// The requests in a sentence, each with where it starts.
fn split(text: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = Vec::new();
    let (mut from, mut words): (usize, Vec<&str>) = (0, Vec::new());
    let mut at = 0;
    let mut end = |words: &mut Vec<&str>, from: usize, last: Option<&str>| {
        let s = words.iter().copied().chain(last).collect::<Vec<_>>().join(" ");
        words.clear();
        if s.chars().any(char::is_alphanumeric) {
            out.push((from, s));
        }
    };
    for w in text.split_whitespace() {
        let i = at + text[at..].find(w).unwrap_or(0);
        at = i + w.len();
        let bare = w.trim_end_matches([',', '.', ';', '!', '?', '…']);
        let n = norm(bare);
        if words.is_empty() {
            from = i;
        }
        if BETWEEN.contains(&n.as_str()) {
            end(&mut words, from, None);
        } else if let Some((_, stem)) = JOINED.iter().find(|(j, _)| *j == n) {
            end(&mut words, from, Some(stem));
        } else {
            words.push(bare);
            if bare.len() < w.len() {
                end(&mut words, from, None);
            }
        }
    }
    end(&mut words, from, None);
    // "no, wait, …" belongs to what it puts right
    let mut i = 0;
    while i + 1 < out.len() {
        if put_right(&out[i].1).is_some_and(|r| r.is_empty()) {
            let (_, next) = out.remove(i + 1);
            out[i].1 = format!("{} {next}", out[i].1);
        } else {
            i += 1;
        }
    }
    out
}

/// What follows the words that put something right; None when it does not start with any.
fn put_right(said: &str) -> Option<String> {
    let mut w: Vec<&str> = said.split_whitespace().collect();
    let all = w.len();
    while let Some(n) = [2, 1].into_iter().find(|n| w.len() >= *n && MEND.contains(&norm(&w[..*n].join(" ")).trim_matches([',', '.', '!']))) {
        w.drain(..n);
    }
    (w.len() < all).then(|| w.join(" "))
}

/// What may be done before the sentence is over.
fn harmless(text: &str) -> Option<Intent> {
    let i = parse(text).filter(|_| !crate::intent::is_own(text))?;
    let tool = match &i {
        Intent::OpenApp(_) => "open_app",
        Intent::OpenUrl(_) => "open_url",
        Intent::Folder(_) => "open_path",
        Intent::Settings(_) | Intent::WinSettings(_) => "open_settings",
        Intent::Volume(_) | Intent::Media("pause" | "play" | "volume-up" | "volume-down" | "mute" | "unmute") => "media",
        _ => return None,
    };
    (crate::perms::mode(tool) == crate::perms::Mode::Auto).then_some(i)
}
/// What may stand in a list of quick things done one after the other.
fn quick(text: &str) -> Option<Intent> {
    harmless(text).or_else(|| parse(text).filter(|i| matches!(i, Intent::Timer { .. } | Intent::Media(_)) && !crate::intent::is_own(text)))
}
fn same(a: &str, b: &str) -> bool {
    norm(a) == norm(b) || parse(a).is_some_and(|x| parse(b) == Some(x))
}

/// What `said` turns `before` into, when it puts it right: "sesi 50 yap", "yok 30" is "sesi 30 yap".
fn mended(before: &str, said: &str) -> Option<String> {
    let rest = put_right(said)?;
    if quick(&rest).is_some() {
        return crate::intent::same_kind(&rest, before).then_some(rest);
    }
    let number = |s: &str| {
        let a = s.find(|c: char| c.is_ascii_digit())?;
        Some((a, a + s[a..].find(|c: char| !c.is_ascii_digit()).unwrap_or(s.len() - a)))
    };
    let ((a, b), (c, d)) = (number(before)?, number(&rest)?);
    // (a number with more words than a small one around it is about something else)
    (rest.split_whitespace().count() <= 3).then(|| format!("{}{}{}", &before[..a], &rest[c..d], &before[b..])).filter(|s| quick(s).is_some())
}

/// A request that is nothing but quick things, in order, with what was put right left out.
fn list(text: &str) -> Option<Vec<String>> {
    if parse(text).is_some() {
        return None;
    }
    let mut out: Vec<String> = Vec::new();
    let parts = split(text);
    for (_, p) in &parts {
        match out.last().and_then(|b| mended(b, p)) {
            Some(m) => *out.last_mut()? = m,
            None => {
                quick(p)?;
                out.push(p.clone());
            }
        }
    }
    (parts.len() > 1).then_some(out)
}

/// How long the quiet lasts after a request that is complete, instead of the whole pause from Settings.
pub const SHORT: Duration = Duration::from_millis(600);
/// Quick things and nothing else: nobody has to wait for more.
pub fn complete(text: &str) -> bool {
    quick(text).is_some() || list(text).is_some()
}

/// Somebody starts to speak to an assistant.
pub fn begin() {
    *SAID.guard() = Some(Said::default());
}
/// …and it is MoonAgent.
pub fn for_moon() {
    if let Some(s) = SAID.guard().as_mut() {
        s.moon = true;
    }
}

/// The words so far. What is finished in them, and was so in the reading before, is done.
pub fn hear(text: &str) {
    let mut g = SAID.guard();
    let Some(s) = g.as_mut().filter(|s| s.moon && !s.stuck) else { return };
    if crate::settings::stored().early_off || crate::moon::working() || crate::yesno::asking() || crate::live::sees() {
        return;
    }
    let mut parts: Vec<String> = split(text).into_iter().map(|p| p.1).collect();
    // the last one is still being said
    parts.pop();
    while let Some(p) = parts.get(s.did.len()).filter(|p| s.last.get(s.did.len()).is_some_and(|l| same(l, p))) {
        let Some(i) = harmless(p) else {
            s.stuck = true;
            break;
        };
        crate::undo::begin(p);
        if !matches!(crate::intent::act_on(i, p), Some((_, Ok(_)))) {
            s.stuck = true;
            break;
        }
        crate::meant::done(p, p, true);
        s.did.push(p.clone());
        s.at = Some(Instant::now());
        crate::moon::emit("dict-did", json!(s.did));
    }
    s.last = parts;
}

/// What is left of a request some of which was done while it was said. None: nothing was, all of it is to be done.
pub fn rest(text: &str) -> Option<String> {
    let s = SAID.guard().take().filter(|s| !s.did.is_empty() && s.at.is_some_and(|a| a.elapsed() < Duration::from_secs(45)))?;
    let parts = split(text);
    let last = s.did.last()?;
    if s.did.iter().enumerate().any(|(i, d)| !parts.get(i).is_some_and(|p| same(&p.1, d))) {
        // read whole it says something else: that counts
        crate::undo::undo_this(last);
        return None;
    }
    let left = &parts[s.did.len()..];
    let Some((from, next)) = left.first() else { return Some(String::new()) };
    let tail = left.get(1).map_or("", |(i, _)| &text[*i..]);
    if let Some(m) = mended(last, next) {
        crate::undo::undo_this(last);
        return Some(if tail.is_empty() { m } else { format!("{m}, {tail}") });
    }
    *NOTE.guard() = s.did.join("; ");
    Some(text[*from..].to_string())
}

/// For the model: what it must not do again.
pub fn note() -> Option<String> {
    let n = std::mem::take(&mut *NOTE.guard());
    (!n.is_empty()).then(|| format!("already done while the user was still speaking, do not do it again: {n}"))
}
pub fn forget_note() {
    NOTE.guard().clear();
}

/// A list of quick things done on the spot, one after the other.
pub fn all(text: &str) -> Option<(String, Result<String, String>)> {
    let parts = list(text)?;
    let (mut said, mut ok) = (Vec::new(), true);
    for p in &parts {
        match crate::intent::act_on(quick(p)?, p) {
            Some((_, r)) => {
                ok &= r.is_ok();
                said.push(r.unwrap_or_else(|e| e));
            }
            None => {
                ok = false;
                said.push(crate::tools::t(&format!("«{p}» olmadı."), &format!("“{p}” did not work.")));
            }
        }
    }
    let said = said.join(" ");
    Some((parts.join(" · "), if ok { Ok(said) } else { Err(said) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(t: &str) -> Vec<String> {
        split(t).into_iter().map(|p| p.1).collect()
    }

    #[test]
    fn a_sentence_is_taken_apart_in_both_languages_and_mixed() {
        assert_eq!(parts("Chrome'u aç, sesi 30 yap ve müziği durdur."), ["Chrome'u aç", "sesi 30 yap", "müziği durdur"]);
        assert_eq!(parts("open Chrome and then set the volume to 30"), ["open Chrome", "set the volume to 30"]);
        assert_eq!(parts("Chrome'u açıp volume'u 30 yap"), ["Chrome'u aç", "volume'u 30 yap"]);
        assert_eq!(parts("github.com'u aç"), ["github.com'u aç"]);
    }

    #[test]
    fn a_list_of_quick_things_needs_no_model() {
        for (t, want) in [
            ("sesi 30 yap ve müziği durdur", vec!["sesi 30 yap", "müziği durdur"]),
            ("set the volume to 30 and pause the music", vec!["set the volume to 30", "pause the music"]),
            ("YouTube'u aç ve volume 40", vec!["YouTube'u aç", "volume 40"]),
            ("sesi 50 yap, yok 30 yap", vec!["sesi 30 yap"]),
            ("volume 50, no wait, volume 30", vec!["volume 30"]),
            ("volume'u 50 yap, no wait, 30 yap ve YouTube'u aç", vec!["volume'u 30 yap", "YouTube'u aç"]),
            ("sesi 50 yap, pardon 30, sonra müziği durdur", vec!["sesi 30 yap", "müziği durdur"]),
        ] {
            assert_eq!(list(t), Some(want.into_iter().map(String::from).collect()), "{t}");
        }
        // one thing only, or something among it that a model or the user has a say in
        for t in ["sesi 30 yap", "Ahmet ve Ayşe'ye mesaj at", "rock ve metal çal", "sesi kıs ve bilgisayarı kapat", "not al: süt al, sesi kapat", "sesi kıs ve şu maili özetle", "open Chrome and delete my downloads"] {
            assert_eq!(list(t), None, "{t}");
        }
    }

    #[test]
    fn only_a_request_that_is_all_there_ends_sooner() {
        for t in ["sesi 30 yap", "open YouTube", "sesi 30 yap ve müziği durdur"] {
            assert!(complete(t), "{t}");
        }
        for t in ["", "sesi 30 yap ve", "Ahmet'e geliyorum yaz", "bana şu maili özetle", "Chrome'u aç ve bana"] {
            assert!(!complete(t), "{t}");
        }
    }

    #[test]
    fn what_was_done_early_is_not_done_again() {
        let did = |d: &[&str]| *SAID.guard() = Some(Said { moon: true, did: d.iter().map(|s| s.to_string()).collect(), at: Some(Instant::now()), ..Default::default() });
        did(&["Chrome'u aç"]);
        assert_eq!(rest("Chrome'u aç ve şu maili özetle, kısa olsun").as_deref(), Some("şu maili özetle, kısa olsun"));
        assert!(note().is_some_and(|n| n.contains("Chrome'u aç")) && note().is_none());
        did(&["sesi 50 yap"]);
        assert_eq!(rest("Sesi 50 yap, yok 30 yap, müziği durdur").as_deref(), Some("sesi 30 yap, müziği durdur"));
        did(&["sesi 50 yap"]);
        assert_eq!(rest("sesi 15 yap"), None);
        did(&["sesi 50 yap"]);
        assert_eq!(rest("sesi 50 yap").as_deref(), Some(""));
        assert_eq!(rest("sesi 50 yap"), None);
    }

    #[test]
    fn only_what_hurts_nobody_is_done_early() {
        for t in ["sesi kıs", "Chrome'u aç", "open YouTube", "github.com'u aç", "müziği durdur"] {
            assert!(harmless(t).is_some(), "{t}");
        }
        for t in ["Chrome'u kapat", "bilgisayarı kapat", "Ahmet'e geliyorum yaz", "çöpü boşalt", "10 dakika sayaç kur", "yanıtla: geliyorum"] {
            assert!(harmless(t).is_none(), "{t}");
        }
    }
}

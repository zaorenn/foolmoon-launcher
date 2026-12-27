//! MoonCall's friends by name, for what is said or typed to Moon: "Elif'i ara", "Elif'e geliyorum yaz", "listen with Elif".
//! Only a name that is in MoonCall counts; anyone else is the model's to understand.

use crate::call::{ask, Do};
use crate::intent::norm;
use crate::tools::{t, tr};
use tauri::AppHandle;

/// What is asked about a friend (or, for most of it, a group).
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    /// call, write, open, hear, hush (stop listening along), wave, poke, about
    pub what: &'static str,
    pub id: String,
    pub name: String,
    pub text: String,
}

#[cfg(not(test))]
fn names() -> Vec<(String, String)> {
    crate::call::names()
}
#[cfg(test)]
fn names() -> Vec<(String, String)> {
    [("1", "Elif"), ("2", "Can"), ("3", "Ada Su"), ("4", "Film Gecesi")].map(|(a, b)| (a.into(), b.into())).to_vec()
}

const TO: &[&str] = &["e", "a", "ye", "ya", "ne", "na"];
const WITH: &[&str] = &["le", "la", "yle", "yla"];
const WHOM: &[&str] = &["i", "u", "yi", "yu", "ni", "nu"];

/// Where a name stands in the sentence, how many words it takes, and the ending it has there.
fn find<'a>(w: &'a [String], name: &str) -> Option<(usize, usize, &'a str)> {
    let n: Vec<String> = norm(name).split_whitespace().map(String::from).collect();
    let (last, head) = n.split_last()?;
    (0..w.len().checked_sub(head.len())?).find_map(|i| {
        if !w[i..].iter().zip(head).all(|(a, b)| a == b) {
            return None;
        }
        let end = w.get(i + head.len())?.strip_prefix(last.as_str())?;
        let end = end.strip_prefix('\'').unwrap_or(end);
        (end.is_empty() || end == "s" || [TO, WITH, WHOM].iter().any(|l| l.contains(&end))).then_some((i, n.len(), end))
    })
}

/// The friend a name said on its own means: "Ada'yı", "ada su", "Ece'ye". (Their id, their name.)
pub fn who(said: &str) -> Option<(String, String)> {
    let w: Vec<String> = said.split_whitespace().map(|w| norm(w).replace(['’', '‘', '`'], "'").trim_matches([',', '.', ':', '!', '?', '"']).to_string()).collect();
    let mut hit: Vec<_> = names().into_iter().filter_map(|(id, name)| find(&w, &name).filter(|(i, n, _)| *i == 0 && *n == w.len()).map(|_| (id, name))).collect();
    hit.sort_by_key(|h| std::cmp::Reverse(h.1.len()));
    // two friends of one name: which is meant is not guessed
    let same = |a: &str, b: &str| norm(a) == norm(b);
    if hit.len() > 1 && same(&hit[0].1, &hit[1].1) { None } else { hit.into_iter().next() }
}

pub fn meant(text: &str) -> Option<Ask> {
    let raw: Vec<&str> = text.split_whitespace().collect();
    if raw.len() > 60 {
        return None;
    }
    let w: Vec<String> = raw.iter().map(|w| norm(w).replace(['’', '‘', '`'], "'").trim_matches([',', '.', ':', ';', '!', '?', '"', '“', '”']).to_string()).collect();
    if matches!(w.iter().map(String::as_str).collect::<Vec<_>>()[..], ["birlikte", "dinlemeyi", "birak" | "bitir" | "kapat"] | ["stop", "listening", "along" | "together"]) {
        return Some(Ask { what: "hush", id: String::new(), name: String::new(), text: String::new() });
    }
    let all = names();
    // the longest name first: "Ada Su" is not "Ada"
    let (id, name, at, n, end) = {
        let mut hit: Vec<_> = all.iter().filter_map(|(id, name)| find(&w, name).map(|(i, n, e)| (id.clone(), name.clone(), i, n, e))).collect();
        hit.sort_by_key(|h| std::cmp::Reverse(h.3));
        hit.into_iter().next()?
    };
    let before: Vec<&str> = w[..at].iter().map(String::as_str).filter(|x| !matches!(*x, "please" | "lutfen" | "hadi" | "moon")).collect();
    let after: Vec<&str> = w[at + n..].iter().map(String::as_str).filter(|x| !matches!(*x, "please" | "lutfen")).collect();
    let made = |what: &'static str, text: String| Some(Ask { what, id: id.clone(), name: name.clone(), text });
    let to = TO.contains(&end);
    // a name that ends in what may be an ending ("Ada" said to her: "Ada'ya") is still that name
    let simple = match (&before[..], &after[..]) {
        ([], ["ara" | "arasana"]) | ([], ["arar", "misin"]) if WHOM.contains(&end) => Some("call"),
        (["call" | "ring"], []) | (["call" | "ring"], ["on", "mooncall"]) => Some("call"),
        ([], ["dinle" | "dinleyelim"]) | ([], ["birlikte", "dinle" | "dinleyelim"]) if WITH.contains(&end) => Some("hear"),
        ([], ["ile", "dinle" | "dinleyelim"]) | ([], ["ile", "birlikte" | "beraber", "dinle" | "dinleyelim"]) => Some("hear"),
        (["listen", "with"] | ["listen", "along" | "together", "with"], []) => Some("hear"),
        ([], ["el", "salla"]) if to => Some("wave"),
        (["wave", "at" | "to"], []) => Some("wave"),
        ([], ["durt"]) if WHOM.contains(&end) => Some("poke"),
        (["poke" | "nudge"], []) => Some("poke"),
        ([], ["ne", "dinliyor" | "yapiyor"]) | ([], ["cevrimici" | "orada" | "burada", "mi"]) if end.is_empty() => Some("about"),
        (["what", "is"] | ["whats"] | ["what's"], ["listening", "to"] | ["doing"] | ["up", "to"]) | (["is"], ["online" | "here" | "around" | "there"]) => Some("about"),
        ([], ["yaz"] | ["mesaj", "yaz" | "at" | "gonder"]) if to => Some("open"),
        (["message" | "text"] | ["write", "to"], []) => Some("open"),
        _ => None,
    };
    if let Some(what) = simple {
        return made(what, String::new());
    }
    // what is to be written, as it was said: the words after the name, without the asking around them
    let rest = &raw[at + n..];
    let low = &w[at + n..];
    let cut = |from: usize, to: usize| {
        let s = rest.get(from..to)?.join(" ");
        let s = s.trim_matches(['"', '“', '”', ':', ',', ' ']).to_string();
        (!s.is_empty()).then_some(s)
    };
    let starts = |p: &[&str]| low.len() > p.len() && low.iter().zip(p).all(|(a, b)| a == b);
    let ends = |p: &[&str]| low.len() > p.len() && low[low.len() - p.len()..].iter().zip(p).all(|(a, b)| a == b);
    let said = if before.is_empty() && to {
        [&["mesaj", "yaz"][..], &["mesaj", "at"], &["mesaj", "gonder"], &["yaz"], &["de", "ki"], &["soyle"]]
            .iter()
            .find(|p| starts(p))
            .and_then(|p| cut(p.len(), low.len()))
            .or_else(|| [&["diye", "yaz"][..], &["diye", "mesaj", "at"], &["diye", "mesaj", "gonder"], &["yaz"], &["yazar", "misin"]].iter().find(|p| ends(p)).and_then(|p| cut(0, low.len() - p.len())))
    } else {
        match before[..] {
            ["tell" | "message" | "text"] | ["write" | "write", "to"] if end.is_empty() => cut(usize::from(low.first().is_some_and(|x| x == "that" || x == "saying")), low.len()),
            ["send"] if starts(&["a", "message"]) => cut(2 + usize::from(low.get(2).is_some_and(|x| x == "saying" || x == "that")), low.len()),
            _ => None,
        }
    };
    said.and_then(|s| made("write", s))
}

/// What it does, said beforehand.
pub fn says(a: &Ask) -> String {
    let n = &a.name;
    match a.what {
        "call" => t(&format!("MoonCall’dan arar: {n}"), &format!("Calls {n} on MoonCall")),
        "write" => t(&format!("{n} için yazar: “{}”", a.text), &format!("Writes to {n}: “{}”", a.text)),
        "open" => t(&format!("Konuşmayı açar: {n}"), &format!("Opens the conversation with {n}")),
        "hear" => t(&format!("{n} ne dinliyorsa burada da çalar"), &format!("Plays here what {n} is listening to")),
        "hush" => t("Birlikte dinlemeyi bırakır", "Stops listening along"),
        "wave" => t(&format!("El sallar: {n}"), &format!("Waves at {n}")),
        "poke" => t(&format!("Dürter: {n}"), &format!("Nudges {n}")),
        _ => t(&format!("{n} çevrimiçi mi, ne yapıyor, söyler"), &format!("Says whether {n} is online and what they are up to")),
    }
}

pub fn run(app: &AppHandle, a: &Ask) -> (String, Result<String, String>) {
    let n = &a.name;
    let nudge = |kind: &str| ask(Do::Nudge { to: a.id.clone(), kind: kind.into() });
    let done = match a.what {
        "call" => ask(Do::Start { conv: a.id.clone() }).map(|_| {
            let _ = crate::call::open(app, Some(a.id.clone()));
            t(&format!("Aranıyor: {n}."), &format!("Calling {n}."))
        }),
        "write" => {
            // a name or a word heard wrong must not go out by itself
            let title = format!("MoonCall → {n}: “{}”", a.text);
            if !crate::moon::ask_for("send_message", &format!("pal_{}", crate::notes::now()), &title, "execute", &serde_json::json!({"to": n, "text": a.text})) {
                return (n.clone(), Err(t("Gönderilmedi.", "Not sent.")));
            }
            ask(Do::Say { conv: a.id.clone(), text: a.text.clone(), re: None, link: None }).map(|_| t("Gönderdim.", "Sent."))
        }
        "open" => crate::call::open(app, Some(a.id.clone())).map(|_| t(&format!("Konuşma açıldı: {n}."), &format!("Here is the conversation with {n}."))),
        "hear" => ask(Do::Hear { who: a.id.clone(), on: true }).map(|_| t(&format!("{n} ile dinliyorsun."), &format!("Listening with {n}."))),
        "hush" => ask(Do::Hear { who: String::new(), on: false }).map(|_| t("Birlikte dinleme bitti.", "You are listening on your own again.")),
        "wave" => nudge("wave").map(|_| t(&format!("El salladım: {n}."), &format!("Waved at {n}."))),
        "poke" => nudge("poke").map(|_| t(&format!("Dürttüm: {n}."), &format!("Nudged {n}."))),
        _ => Ok(crate::call::about(&a.id, n)),
    };
    (if n.is_empty() { "MoonCall".into() } else { n.clone() }, done.map_err(|e| why(&e, n)))
}

fn why(e: &str, n: &str) -> String {
    match e {
        "off" => t("MoonCall kapalı.", "MoonCall is off."),
        "offline" => t(&format!("{n} şu an çevrimiçi değil."), &format!("{n} is not online right now.")),
        "nobody" => t("Bu konuşmada kimse yok.", "Nobody is in this conversation."),
        "busy" => t("Zaten bir aramadasın.", "You are in a call already."),
        "soon" => t("Az önce gönderdin, biraz bekle.", "You just sent one; wait a moment."),
        "hears-you" => t(&format!("{n} zaten seninle dinliyor."), &format!("{n} already listens with you.")),
        e if e.contains(' ') => e.into(),
        _ if tr() => "Olmadı, yeniden dene.".into(),
        _ => "That did not work. Try again.".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn got(s: &str) -> Option<(&'static str, String, String)> {
        meant(s).map(|a| (a.what, a.name, a.text))
    }
    fn is(s: &str, what: &str, name: &str, text: &str) {
        let g = got(s);
        assert!(g.as_ref().is_some_and(|g| (g.0, g.1.as_str(), g.2.as_str()) == (what, name, text)), "{s}: {g:?}");
    }

    #[test]
    fn friends_are_asked_for_as_people_do() {
        is("Elif'i ara", "call", "Elif", "");
        is("Can’ı arar mısın", "call", "Can", "");
        is("call Elif", "call", "Elif", "");
        is("Ada Su'yu ara", "call", "Ada Su", "");
        is("Elif ile dinle", "hear", "Elif", "");
        is("Elif'le birlikte dinleyelim", "hear", "Elif", "");
        is("listen along with Can", "hear", "Can", "");
        is("birlikte dinlemeyi bırak", "hush", "", "");
        is("Elif'e el salla", "wave", "Elif", "");
        is("nudge Elif please", "poke", "Elif", "");
        is("Elif ne dinliyor?", "about", "Elif", "");
        is("is Can online?", "about", "Can", "");
        is("Elif'e mesaj yaz", "open", "Elif", "");
    }

    #[test]
    fn a_message_goes_as_it_was_said() {
        is("Elif'e yaz: Geliyorum, 10 dakikaya!", "write", "Elif", "Geliyorum, 10 dakikaya!");
        is("Elif'e geç kalacağım diye yaz", "write", "Elif", "geç kalacağım");
        is("Can'a mesaj at yarın görüşelim mi", "write", "Can", "yarın görüşelim mi");
        is("Film Gecesi'ne bu akşam 9'da yaz", "write", "Film Gecesi", "bu akşam 9'da");
        is("tell Elif I'm on my way", "write", "Elif", "I'm on my way");
        is("message Can: See you at 8", "write", "Can", "See you at 8");
        is("send Elif a message saying hello there", "write", "Elif", "hello there");
    }

    #[test]
    fn anybody_else_is_left_to_the_model() {
        for s in ["Ahmet'i ara", "Google'da Elif ara", "canlı yayın aç", "canım sıkıldı", "Elif kim", "Elif'in doğum günü ne zaman", "Can", "tell me about Elif", "cana yakın ne demek", "Elif'i WhatsApp'tan ara", "write a poem about Elif"] {
            assert_eq!(got(s), None, "{s}");
        }
    }
}

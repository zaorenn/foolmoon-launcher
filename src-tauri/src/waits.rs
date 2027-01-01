//! The waiting pocket: something is waited for, and when it happens it is told, or something is done. "Blender kapanınca haber
//! ver", "indirme bitince bilgisayarı kapat", "Elif gelince haber ver", "bölüm bitince uyut", "tell me when the battery is at 80%".
//!
//! One thread looks every two seconds while something is waited for, and only at what is waited for; with nothing in the pocket
//! nothing runs. What the user asks for is done without another question, but the PC goes off only after a minute in which the
//! notch lets them stop it.

use crate::intent::norm;
use crate::tools::{t, tr};
use crate::Lock;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const LOOK: Duration = Duration::from_secs(2);
/// A program that worked hard is done when it has been quiet for this long.
const QUIET_MS: u64 = 20_000;
/// So long the PC can be kept from going off.
const LAST_CALL: u64 = 60;
const MOST: usize = 12;
/// Nothing is waited for longer than this.
const KEEP_MS: u64 = 7 * 24 * 3_600_000;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "on", rename_all = "lowercase")]
pub enum When {
    /// A program is closed: its windows are gone, or (one without any) it has ended.
    Closed { exe: String, name: String },
    /// A program that works hard has finished: a render, an export, a build.
    Quiet { exe: String, name: String },
    /// Every download that runs is done, MoonGet's and the browsers'.
    Download,
    /// What plays now is over: the film, the episode, the song.
    Song { title: String },
    /// A friend comes online in MoonCall.
    Friend { id: String, name: String },
    /// Somebody writes, in any app whose messages come here ("" is anybody).
    Message { who: String },
    /// The battery comes to this percent, from below (`up`) or from above.
    Battery { at: u8, up: bool },
    /// The internet is back.
    Net,
    /// The internet is gone.
    Offline,
    /// The paired phone is near again.
    Phone,
    /// A place on the screen changes, or `word` stands there (`snap/spot.rs`).
    Spot { hwnd: i64, at: [i32; 4], word: String },
    /// The clock: unix ms, and how much before it begins (the PC goes off at the minute that was said, after its last call).
    Time { at: u64, early: u64 },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(tag = "do", rename_all = "lowercase")]
pub enum Then {
    Tell,
    /// shutdown, restart, sleep, lock
    Power { act: String },
    /// A sentence that is understood without a model.
    Say { text: String },
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Wait {
    pub id: u64,
    pub when: When,
    pub then: Then,
    pub since: u64,
}

/// What a sentence asks to be waited for: the names in it are still words.
#[derive(Debug, Clone, PartialEq)]
pub struct Ask {
    pub what: What,
    pub then: Then,
}
#[derive(Debug, Clone, PartialEq)]
pub enum What {
    Closed(Vec<String>),
    /// No name: whatever works hardest now ("render bitince").
    Quiet(Vec<String>),
    Download,
    Song,
    Friend { id: String, name: String },
    Message(String),
    Battery { at: u8, up: Option<bool> },
    Net,
    Offline,
    Phone,
    /// A place that is still to be chosen: until it changes (""), or until this stands there.
    Spot(String),
    Time(u64),
}

/* ---------- what was said ---------- */

const TELL_TR: &[&str] = &["haber ver", "haber verir misin", "haber versene", "haber et", "haberim olsun", "soyle", "soyler misin", "bildir", "uyar", "uyarir misin", "hatirlat", "ses ver", "seslen"];
const TELL_EN: &[&str] = &["tell me", "let me know", "notify me", "remind me", "ping me", "alert me", "give me a shout", "say so"];
/// The word a Turkish event ends with, and what it says of the thing before it.
const ENDS: &[(&str, &[&str])] = &[
    ("closed", &["kapaninca", "kapandiginda", "kapandigi zaman", "kapatilinca", "cikinca"]),
    ("done", &["bitince", "bittiginde", "bittigi zaman", "tamamlaninca", "tamamlandiginda", "bitirince", "bitirdiginde", "sonlaninca", "durunca", "durdugunda", "sona erince"]),
    ("gone", &["gidince", "gittiginde", "kesilince", "kesildiginde", "kopunca", "koptugunda"]),
    ("down", &["inince", "indiginde", "indirilince", "indirildiginde"]),
    ("come", &["gelince", "geldiginde", "geldigi zaman", "cevrimici olunca", "cevrimici oldugunda", "aktif olunca", "aktif oldugunda", "baglaninca", "baglandiginda", "girince"]),
    ("write", &["yazinca", "yazdiginda", "yazdigi zaman", "mesaj atinca", "mesaj attiginda", "mesaj gonderince", "mesaj yazinca", "cevap verince", "cevap yazinca"]),
    ("at", &["olunca", "oldugunda", "dusunce", "dustugunde", "ulasinca", "ulastiginda", "gelince", "geldiginde"]),
    ("full", &["dolunca", "doldugunda"]),
    ("changed", &["degisince", "degistiginde", "degistigi zaman"]),
];
const PLACES: &[&str] = &[
    "burasi", "bura", "ekran", "ekranim", "ekranda bir sey", "ekranda bir yer", "ekranin bir yeri", "ekrandaki bir yer", "burada bir sey", "buradaki", "sayfa", "bu sayfa", "here", "this", "this place", "this spot", "the screen", "my screen", "screen", "something here",
    "something on the screen", "something on my screen", "a part of the screen", "part of the screen", "this page", "the page",
];
const WORK: &[&str] = &["render", "export", "disa aktarma", "derleme", "build", "isleme", "donusturme", "sikistirma", "kurulum", "yukleme", "hesaplama", "is"];
const LOADS: &[&str] = &["indirme", "indirmeler", "indirmem", "indirmelerim", "download", "downloads", "the download", "the downloads", "my download", "my downloads", "dosya", "oyun"];
const SONGS: &[&str] = &[
    "film", "filmim", "video", "bolum", "dizi", "sarki", "muzik", "calan", "calan sarki", "bu sarki", "bu bolum", "bu film", "bu video", "podcast", "the film", "the movie", "movie", "the video", "the episode", "episode", "this episode", "the song", "song",
    "this song", "this video", "this film", "this movie", "the music", "the podcast",
];
const NETS: &[&str] = &["internet", "the internet", "internet geri", "baglanti", "wifi", "wi fi", "wi-fi", "ag", "the connection", "the wifi", "the wi-fi"];
const PHONES: &[&str] = &["telefon", "telefonum", "my phone", "the phone"];
const BATTERY: &[&str] = &["pil", "sarj", "batarya", "bataryam", "pilim", "sarjim", "the battery", "battery", "my battery"];

pub fn meant(text: &str) -> Option<Ask> {
    let low = norm(text).replace(['’', '‘', '`'], "'").replace(['“', '”', '"', '!', '?'], " ");
    let low = low.split_whitespace().collect::<Vec<_>>().join(" ");
    let low = low.trim_matches(['.', ',', ' ']);
    if low.chars().count() > 160 {
        return None;
    }
    let low = low.strip_prefix("lutfen ").or_else(|| low.strip_prefix("please ")).unwrap_or(low);
    let Some((what, then, raw_then)) = turkish(low).or_else(|| english(low)) else { return timed(text) };
    let mut raw: Vec<&str> = text.split_whitespace().collect();
    if raw.first().is_some_and(|w| matches!(norm(w).as_str(), "lutfen" | "please")) {
        raw.remove(0);
    }
    // the names and texts keep their letters as they were typed
    let typed = |n: String| {
        let w: Vec<String> = norm(&n).split(' ').map(String::from).collect();
        let bare = |x: &str| x.split(['\'', '’', '‘', '`']).next().unwrap_or_default().trim_matches(|c: char| !c.is_alphanumeric()).to_string();
        raw.windows(w.len()).find(|r| r.iter().zip(&w).all(|(a, b)| norm(&bare(a)) == *b)).map_or(n, |r| r.iter().map(|x| bare(x)).collect::<Vec<_>>().join(" "))
    };
    let what = match what {
        What::Closed(n) => What::Closed(n.into_iter().map(typed).collect()),
        What::Quiet(n) => What::Quiet(n.into_iter().map(typed).collect()),
        What::Message(who) if !who.is_empty() => What::Message(titled(&typed(who))),
        What::Spot(word) if !word.is_empty() => What::Spot(typed(word)),
        w => w,
    };
    let then = then.or_else(|| {
        let n = raw_then.split_whitespace().count();
        let words = if low.ends_with(&raw_then) { raw.get(raw.len().checked_sub(n)?..)? } else { raw.get(..n)? };
        action(&words.join(" "))
    })?;
    Some(Ask { what, then })
}

/// "30 dakika sonra bilgisayarı kapat", "pause the music in 20 minutes", "23:30'da uyut". To be told at a time is a timer's or an alarm's.
fn timed(text: &str) -> Option<Ask> {
    use crate::intent::Intent as I;
    const TOLD: &[&str] = &["hatirlat", "uyandir", "haber", "alarm", "zamanlayici", "sayac", "remind", "wake", "timer", "tell", "notify"];
    let low = norm(text);
    if low.split_whitespace().any(|w| TOLD.iter().any(|x| w.starts_with(x))) {
        return None;
    }
    let (at, rest) = crate::intent::later(text)?;
    let then = action(&rest)?;
    let does = matches!(then, Then::Power { .. })
        || matches!(crate::intent::parse(&rest), Some(I::Media(_) | I::Volume(_) | I::OpenUrl(_) | I::OpenApp(_) | I::CloseApp(_) | I::Tool(..) | I::ToolWith(..) | I::Own(_) | I::Device(..) | I::Desk { .. } | I::Awake(_) | I::Keys(_)));
    does.then_some(Ask { what: What::Time(at), then })
}

/// "<thing> <ends> <what to do>".
fn turkish(low: &str) -> Option<(What, Option<Then>, String)> {
    let padded = format!(" {low} ");
    let (kind, at, end) = ENDS
        .iter()
        .flat_map(|(k, l)| l.iter().map(move |w| (*k, *w)))
        .filter_map(|(k, w)| padded.find(&format!(" {w} ")).map(|i| (k, i, i + w.len() + 1)))
        .min_by_key(|(k, i, e)| (*i, std::cmp::Reverse(*e), *k == "at"))?;
    let thing = padded[..at].trim();
    let rest = padded[end..].trim().trim_start_matches(',').trim();
    let rest = rest.strip_prefix("bana ").unwrap_or(rest);
    let what = thing_of(kind, thing)?;
    // "haber ver" is all there is to do; so is nothing at all after "olunca" said as a wish ("indirme bitince")
    let tell = TELL_TR.contains(&rest) || rest.strip_suffix(" lutfen").is_some_and(|r| TELL_TR.contains(&r));
    (tell || !rest.is_empty()).then(|| (what, tell.then_some(Then::Tell), rest.to_string()))
}

const ENDS_EN: &[(&str, &[&str])] = &[
    ("closed", &[" closes", " is closed", " quits", " exits", " has closed", " shuts"]),
    ("done", &[" finish", " finishes", " finishes working", " is done working", " stops working", " is finished", " are finished", " is done", " are done", " ends", " is over", " completes", " is complete", " are complete", " complete", " have finished", " has finished", " stops", " is all done", " are all done", " is completed", " are completed", " cuts out"]),
    ("down", &[" is downloaded", " has downloaded", " finishes downloading", " is done downloading"]),
    ("gone", &[" goes down", " is down", " goes out", " is gone", " drops", " goes offline"]),
    ("come", &[" comes online", " is online", " is back", " comes back", " is here", " connects", " gets online", " is back online", " comes on"]),
    ("write", &[" writes", " messages", " texts", " replies", " answers", " writes to"]),
    ("full", &[" is full", " is charged", " is fully charged"]),
    ("changed", &[" changes", " has changed"]),
];

/// "tell me when <thing> <ends>", "when <thing> <ends>, <what to do>", "<what to do> when <thing> <ends>".
fn english(low: &str) -> Option<(What, Option<Then>, String)> {
    let word = [" when ", " once ", " as soon as ", " after "].into_iter();
    let (event, act) = if let Some(r) = ["when ", "once ", "as soon as "].iter().find_map(|w| low.strip_prefix(w)) {
        // said aloud there is no comma: the event ends where the first "is done", "closes" or "80%" does
        let (e, a) = r.split_once(", ").or_else(|| {
            let ends = ENDS_EN.iter().flat_map(|(_, l)| l.iter().copied()).chain(["%", " percent"]);
            let (_, e) = ends.filter_map(|w| r.find(&format!("{w} ")).map(|i| (i, i + w.len()))).min_by_key(|(i, e)| (*i, std::cmp::Reverse(*e)))?;
            let a = r[e..].trim_start();
            Some((&r[..e], a.strip_prefix("me ").unwrap_or(a)))
        })?;
        (e.to_string(), a.strip_prefix("then ").unwrap_or(a).to_string())
    } else {
        let (a, e) = word.filter_map(|w| low.split_once(w)).min_by_key(|(a, _)| a.len())?;
        (e.to_string(), a.to_string())
    };
    let e = event.trim_end_matches('.').trim();
    let e = e.strip_suffix(" me").unwrap_or(e);
    // "the screen says done"
    let word = ["the screen says ", "my screen says ", "the page says ", "it says "].iter().find_map(|w| e.strip_prefix(w)).filter(|w| w.chars().count() >= 2);
    if let Some(w) = word {
        let tell = TELL_EN.contains(&act.as_str());
        return (tell || !act.is_empty()).then(|| (What::Spot(w.to_string()), tell.then_some(Then::Tell), act));
    }
    let hit = ENDS_EN.iter().flat_map(|(k, l)| l.iter().map(move |w| (*k, *w))).filter_map(|(k, w)| e.strip_suffix(w).map(|t| (k, t))).min_by_key(|(_, t)| t.len());
    let what = match hit {
        Some((k, t)) => thing_of(k, t.trim())?,
        None => {
            // "the battery is at 80%", "the battery reaches 80 percent"
            let (t, n) = [" is at ", " reaches ", " hits ", " gets to ", " drops to ", " falls to ", " is down to ", " is below "].iter().find_map(|w| e.split_once(w).map(|(t, n)| (t, (n, *w))))?;
            if !BATTERY.contains(&t) {
                return None;
            }
            let down = [" drops to ", " falls to ", " is down to ", " is below "].contains(&n.1);
            What::Battery { at: percent(n.0)?, up: if down { Some(false) } else { None } }
        }
    };
    let tell = TELL_EN.contains(&act.as_str());
    (tell || !act.is_empty()).then(|| (what, tell.then_some(Then::Tell), act))
}

/// "80", "yuzde 80", "%80", "80%", "80 percent", "80'e".
fn percent(s: &str) -> Option<u8> {
    // "ten percent", "yuzde ona", "on bese"
    if !s.chars().any(|c| c.is_ascii_digit()) {
        let w: Vec<&str> = s.split_whitespace().filter(|w| !matches!(*w, "yuzde" | "percent" | "the")).collect();
        let last = w.last()?;
        let stem = ["ye", "ya", "e", "a"].iter().filter_map(|e| last.strip_suffix(e)).chain([*last]).find_map(|l| crate::convert::count(&[&w[..w.len() - 1], &[l]].concat().join(" "), true));
        return stem.filter(|n| n.fract() == 0.0 && (1.0..=100.0).contains(n)).map(|n| n as u8);
    }
    let digits: String = s.chars().skip_while(|c| !c.is_ascii_digit()).take_while(char::is_ascii_digit).collect();
    let rest = s.replace(&digits, " ");
    let extra = rest.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).any(|w| !["yuzde", "percent", "e", "a", "ye", "ya", "ine", "ina", "in", "altina", "ustune"].contains(&w));
    digits.parse().ok().filter(|n| (1..=100).contains(n) && !extra)
}

fn thing_of(kind: &str, thing: &str) -> Option<What> {
    if thing.is_empty() || thing.split(' ').count() > 5 {
        return None;
    }
    let is = |l: &[&str]| l.contains(&thing);
    // "pil yuzde 80 olunca", "sarj 20'ye dusunce", "sarj dolunca"
    if let Some(b) = BATTERY.iter().find(|b| thing == **b || thing.strip_prefix(**b).is_some_and(|r| r.starts_with([' ', '\'']))) {
        return match kind {
            "full" => Some(What::Battery { at: 100, up: Some(true) }),
            "at" | "come" => percent(&thing[b.len()..]).map(|at| What::Battery { at, up: None }),
            _ => None,
        };
    }
    if thing.chars().any(|c| c.is_ascii_digit()) && kind != "closed" {
        return None; // "10 dakika bitince" is a timer's
    }
    match kind {
        "changed" => is(PLACES).then(|| What::Spot(String::new())),
        // "ekranda tamamlandı yazınca"
        "write" if ["ekranda ", "ekranimda ", "burada ", "sayfada "].iter().any(|p| thing.starts_with(p)) => thing.split_once(' ').map(|(_, w)| What::Spot(w.to_string())),
        "gone" if is(NETS) => Some(What::Offline),
        // ("when the file is down")
        "gone" if is(LOADS) || matches!(thing, "the file" | "my file") => Some(What::Download),
        "down" if matches!(thing, "the file" | "my file" | "it" | "the game") => Some(What::Download),
        "down" if is(LOADS) || thing.ends_with(" dosyasi") => Some(What::Download),
        "done" if is(LOADS) => Some(What::Download),
        "done" if is(SONGS) => Some(What::Song),
        "done" if is(WORK) || thing.strip_prefix("the ").is_some_and(|r| WORK.contains(&r)) || thing.strip_prefix("bu ").is_some_and(|r| WORK.contains(&r)) => Some(What::Quiet(vec![])),
        "done" => {
            // "the download in Steam is finished": Steam's own, which only Steam knows of
            if let Some((_, place)) = [" in ", " on "].iter().find_map(|w| thing.split_once(w)).filter(|(a, _)| LOADS.contains(a) || WORK.contains(&a.strip_prefix("the ").unwrap_or(a))) {
                return names(place).map(What::Quiet);
            }
            // "Blender'in isi bitince", "Premiere export'u bitince", "Blender is done"
            let t = thing.strip_suffix(" isi").or_else(|| thing.strip_suffix(" isini")).unwrap_or(thing);
            let t = WORK.iter().find_map(|w| t.strip_suffix(w).and_then(|r| r.strip_suffix(' '))).unwrap_or(t);
            names(t).map(What::Quiet)
        }
        "closed" => names(thing).map(What::Closed),
        "come" if is(NETS) => Some(What::Net),
        "come" if is(PHONES) => Some(What::Phone),
        "come" | "write" => {
            let who = whom(thing)?;
            if kind == "write" && ["biri", "birisi", "herhangi biri", "anyone", "someone", "somebody", "anybody"].contains(&who.as_str()) {
                return Some(What::Message(String::new()));
            }
            let friend = friends().into_iter().filter(|(_, n)| norm(n) == who).map(|(id, name)| What::Friend { id, name }).next();
            // whoever comes home is nobody this PC can see; only a friend's coming is noticed
            if kind == "come" { friend } else { Some(What::Message(match friend { Some(What::Friend { name, .. }) => name, _ => who })) }
        }
        _ => None,
    }
}

/// "blender'in" and "blender" are both Blender.
fn names(what: &str) -> Option<Vec<String>> {
    let what = what.strip_prefix("the ").unwrap_or(what);
    let what = [" uygulamasi", " programi", " app"].iter().find_map(|e| what.strip_suffix(e)).unwrap_or(what);
    let base = what.split_once('\'').map_or(what, |(a, _)| a).trim();
    (base.chars().count() >= 2 && base.split(' ').count() <= 3).then(|| vec![base.to_string()])
}

/// "elif'ten mesaj" and "elif bana" are about Elif.
fn whom(what: &str) -> Option<String> {
    let w = what.strip_suffix(" bana").unwrap_or(what).trim();
    let base = w.split_once('\'').map_or(w, |(a, _)| a).trim();
    (base.chars().count() >= 2 && base.split(' ').count() <= 3).then(|| base.to_string())
}

/// "elif" is written "Elif", "irem" is "İrem" where Turkish is spoken.
fn titled(s: &str) -> String {
    s.split(' ').map(|w| w.chars().next().map(|c| (if c == 'i' && tr() { "İ".to_string() } else { c.to_uppercase().collect::<String>() }) + &w[c.len_utf8()..]).unwrap_or_default()).collect::<Vec<_>>().join(" ")
}

#[cfg(not(test))]
fn friends() -> Vec<(String, String)> {
    crate::call::names()
}
#[cfg(test)]
fn friends() -> Vec<(String, String)> {
    vec![("1".into(), "Elif".into()), ("2".into(), "Ada Su".into())]
}

/// What is to be done, if it is something this PC does without a model and without an answer to read.
fn action(text: &str) -> Option<Then> {
    use crate::intent::Intent as I;
    // said after "when the downloads finish" it needs no "the computer" to be the computer
    let n = norm(text).replace(['\'', '’'], " ");
    let act = match n.split_whitespace().collect::<Vec<_>>().join(" ").trim_end_matches(" please").trim_end_matches(" lutfen") {
        "shut down" | "shutdown" | "power off" | "turn off" | "turn yourself off" | "pc yi kapat" | "pc kapat" | "pc kapansin" | "pc kendini kapatsin" | "bilgisayar kapansin" | "bilgisayar kendini kapatsin" => "shutdown",
        "restart" | "reboot" | "pc yi yeniden baslat" | "bilgisayar yeniden baslasin" => "restart",
        "sleep" | "go to sleep" | "pc yi uyut" | "bilgisayar uyusun" => "sleep",
        _ => "",
    };
    if !act.is_empty() {
        return Some(Then::Power { act: act.into() });
    }
    let Some(asked) = crate::intent::parse(text) else {
        // understood by Luna's model, now and when the time comes
        return crate::intent::by_luna(text).then(|| Then::Say { text: text.into() });
    };
    Some(match asked {
        I::Tool("system_power", [("action", a)]) if matches!(*a, "shutdown" | "restart" | "sleep" | "lock") => Then::Power { act: a.to_string() },
        I::Media(a) if a != "get-volume" => Then::Say { text: text.into() },
        I::Volume(_) | I::OpenUrl(_) | I::OpenApp(_) | I::Tool(..) | I::ToolWith(..) | I::Own(_) | I::Device(..) | I::Desk { .. } | I::Friend(_) | I::Awake(_) | I::CloseApp(_) | I::Keys(_) | I::Timer { .. } | I::Alarm { .. } | I::Folder(_) | I::Note(_)
        | I::Todo(_) | I::LastDownload(_) => Then::Say { text: text.into() },
        _ => return None,
    })
}

/* ---------- in words ---------- */

/// "Blender kapanınca".
pub fn said_when(w: &When) -> String {
    match w {
        When::Closed { name, .. } => t(&format!("{name} kapanınca"), &format!("When {name} closes")),
        When::Quiet { name, .. } => t(&format!("{name} işini bitirince"), &format!("When {name} is done working")),
        When::Download => t("İndirmeler bitince", "When the downloads are done"),
        When::Song { title } => t(&format!("“{title}” bitince"), &format!("When “{title}” is over")),
        When::Friend { name, .. } => t(&format!("{name} gelince"), &format!("When {name} comes online")),
        When::Message { who } if who.is_empty() => t("Biri yazınca", "When somebody writes"),
        When::Message { who } => t(&format!("{who} yazınca"), &format!("When {who} writes")),
        When::Battery { at: 100, up: true } => t("Pil dolunca", "When the battery is full"),
        When::Battery { at, up: true } => t(&format!("Pil %{at} olunca"), &format!("When the battery reaches {at}%")),
        When::Battery { at, .. } => t(&format!("Pil %{at} kalınca"), &format!("When the battery is down to {at}%")),
        When::Net => t("İnternet gelince", "When the internet is back"),
        When::Offline => t("İnternet gidince", "When the internet goes down"),
        When::Phone => t("Telefonun gelince", "When your phone is near"),
        When::Spot { word, .. } if word.is_empty() => t("Seçtiğin yer değişince", "When the place you chose changes"),
        When::Spot { word, .. } => t(&format!("Seçtiğin yerde “{word}” yazınca"), &format!("When the place you chose says “{word}”")),
        When::Time { at, .. } => match crate::intent::local_text(*at).rsplit_once(' ') {
            None => t(&format!("Saat {} olunca", crate::intent::local_text(*at)), &format!("At {}", crate::intent::local_text(*at))),
            Some((day, hm)) => t(&format!("{} {hm} olunca", titled(day)), &format!("{} at {hm}", titled(day))),
        },
    }
}
/// "haber ver".
pub fn said_then(a: &Then) -> String {
    match a {
        Then::Tell => t("haber ver", "tell me"),
        Then::Power { act } => match act.as_str() {
            "shutdown" => t("bilgisayarı kapat", "shut the PC down"),
            "restart" => t("bilgisayarı yeniden başlat", "restart the PC"),
            "sleep" => t("bilgisayarı uyut", "put the PC to sleep"),
            _ => t("bilgisayarı kilitle", "lock the PC"),
        },
        Then::Say { text } => text.clone(),
    }
}
/// What has happened: "Blender kapandı".
fn said_done(w: &When, more: &str) -> String {
    match w {
        When::Closed { name, .. } => t(&format!("{name} kapandı"), &format!("{name} has closed")),
        When::Quiet { name, .. } => t(&format!("{name} işini bitirdi"), &format!("{name} is done")),
        When::Download => t("İndirmeler bitti", "The downloads are done"),
        When::Song { title } => t(&format!("“{title}” bitti"), &format!("“{title}” is over")),
        When::Friend { name, .. } => t(&format!("{name} geldi"), &format!("{name} is online")),
        When::Message { .. } => t(&format!("{more} yazdı"), &format!("{more} has written")),
        When::Battery { at: 100, up: true } => t("Pil doldu", "The battery is full"),
        When::Battery { at, .. } => t(&format!("Pil %{at}"), &format!("The battery is at {at}%")),
        When::Net => t("İnternet geldi", "The internet is back"),
        When::Offline => t("İnternet gitti", "The internet is down"),
        When::Phone => t("Telefonun geldi", "Your phone is near"),
        When::Spot { .. } if !more.is_empty() => t("Gözlediğim pencere kapandı", "The window I watched was closed"),
        When::Spot { word, .. } if word.is_empty() => t("Gözlediğim yer değişti", "The place I watched has changed"),
        When::Spot { word, .. } => t(&format!("Ekranda “{word}” yazıyor"), &format!("The screen says “{word}”")),
        When::Time { at, early: 0 } => t(&format!("Saat {}", crate::intent::local_text(*at)), &format!("It's {}", crate::intent::local_text(*at))),
        When::Time { at, .. } => t(&format!("Saat {} oluyor", crate::intent::local_text(*at)), &format!("It's almost {}", crate::intent::local_text(*at))),
    }
}

/* ---------- the pocket ---------- */

/// What was seen of one wait since it was made.
#[derive(Default, Debug)]
struct Seen {
    /// The thing was there, or at work, at least once: only then can it be over.
    was: bool,
    /// Looks in a row at which it seemed over.
    gone: u8,
    /// When it last worked, and what it had worked until the last look (100 ns), at which moment.
    busy: u64,
    work: Option<(u64, u64)>,
    peak: f64,
    hard: u8,
    /// How the watched place looked at the first look.
    print: Vec<u8>,
}

struct Held {
    w: Wait,
    seen: Seen,
}

static APP: OnceLock<AppHandle> = OnceLock::new();
static ALL: Mutex<Vec<Held>> = Mutex::new(Vec::new());
static RUNS: AtomicBool = AtomicBool::new(false);
static SEQ: AtomicU64 = AtomicU64::new(1);
/// The wait whose last call (the PC goes off) runs; 0 when it was stopped.
static CALL: AtomicU64 = AtomicU64::new(0);

fn file() -> std::path::PathBuf {
    crate::store::dir().join("waits.json")
}

/// What may still happen after FoolMoon was closed and started again: a program or a download that was waited for is another by then.
fn lasts(w: &Wait, now: u64) -> bool {
    matches!(w.when, When::Friend { .. } | When::Message { .. } | When::Battery { .. } | When::Net | When::Offline | When::Phone | When::Time { .. }) && !stale(w, now)
        // (nobody expects the PC to go off days later, for something said before it was last started)
        && !matches!(&w.then, Then::Power { act } if act != "lock")
}

/// Too old to happen still: waited for a week, or a moment that went by while the PC slept (nobody wants it to go off as it is opened in the morning).
fn stale(w: &Wait, now: u64) -> bool {
    now > w.since + KEEP_MS || matches!(w.when, When::Time { at, .. } if now > at + 5 * 60_000)
}

pub fn init(app: AppHandle) {
    let _ = APP.set(app);
    let now = crate::notes::now();
    // the names of friends stand in it
    crate::vault::seal_old(&file());
    let kept: Vec<Wait> = crate::vault::read(&file()).and_then(|b| serde_json::from_slice::<Vec<Wait>>(&b).ok()).unwrap_or_default().into_iter().filter(|w| lasts(w, now)).collect();
    if kept.is_empty() {
        return;
    }
    let mut g = ALL.guard();
    for w in kept.into_iter().take(MOST) {
        g.push(Held { w: Wait { id: SEQ.fetch_add(1, Ordering::Relaxed), ..w }, seen: Seen::default() });
    }
    drop(g);
    go();
}

pub fn list() -> Vec<Wait> {
    ALL.guard().iter().map(|h| h.w.clone()).collect()
}

#[derive(Serialize, Clone)]
pub struct Shown {
    id: u64,
    when: String,
    then: String,
    kind: &'static str,
    since: u64,
}
fn kind(w: &When) -> &'static str {
    match w {
        When::Closed { .. } => "closed",
        When::Quiet { .. } => "quiet",
        When::Download => "download",
        When::Song { .. } => "song",
        When::Friend { .. } => "friend",
        When::Message { .. } => "message",
        When::Battery { .. } => "battery",
        When::Net | When::Offline => "net",
        When::Phone => "phone",
        When::Spot { .. } => "spot",
        When::Time { .. } => "time",
    }
}
fn shown() -> Vec<Shown> {
    list().iter().map(|w| Shown { id: w.id, when: said_when(&w.when), then: said_then(&w.then), kind: kind(&w.when), since: w.since }).collect()
}

fn changed() {
    let now = crate::notes::now();
    let keep: Vec<Wait> = list().into_iter().filter(|w| lasts(w, now)).collect();
    if keep.is_empty() && !file().exists() {
        // nothing to write
    } else if let Ok(b) = serde_json::to_vec_pretty(&keep) {
        let _ = crate::vault::write_sealed(&file(), &b);
    }
    if let Some(a) = APP.get() {
        let _ = a.emit("waits", shown());
    }
}

fn add(when: When, then: Then) -> Result<(), String> {
    {
        let mut g = ALL.guard();
        // asked for again, it is the same wait with the new thing to do
        g.retain(|h| h.w.when != when);
        if g.len() >= MOST {
            return Err(t("Cepte yer kalmadı; önce birini bırak.", "The pocket is full; let one go first."));
        }
        g.push(Held { w: Wait { id: SEQ.fetch_add(1, Ordering::Relaxed), when, then, since: crate::notes::now() }, seen: Seen::default() });
    }
    changed();
    go();
    Ok(())
}

fn drop_one(id: u64) -> bool {
    let n = {
        let mut g = ALL.guard();
        let n = g.len();
        g.retain(|h| h.w.id != id);
        n != g.len()
    };
    if n {
        changed();
    }
    n
}

/// The names in what was asked become the program, the song, the friend that is meant. None: this PC knows nothing of that name.
fn settle(w: What) -> Option<Result<When, String>> {
    let sure = |x| Some(Ok(x));
    match w {
        What::Closed(n) => match program(&n) {
            Some((exe, name)) => sure(When::Closed { exe, name }),
            None => known(&n).map(|n| Err(t(&format!("{n} açık değil."), &format!("{n} isn't open.")))),
        },
        What::Quiet(n) if n.is_empty() => Some(match hardest() {
            Some((exe, name)) => Ok(When::Quiet { exe, name }),
            None => Err(t("Şu an bilgisayarı yoran bir program yok. Adını söylersen onu beklerim.", "No program is working hard right now. Say its name and I'll wait for it.")),
        }),
        What::Quiet(n) => match program(&n) {
            Some((exe, name)) => sure(When::Quiet { exe, name }),
            None => known(&n).map(|n| Err(t(&format!("{n} açık değil."), &format!("{n} isn't open.")))),
        },
        What::Download => sure(When::Download),
        What::Song => Some(match crate::media::now() {
            Some(s) if !s.title.is_empty() => Ok(When::Song { title: s.title }),
            _ => Err(t("Şu an çalan bir şey yok.", "Nothing is playing right now.")),
        }),
        What::Friend { id, name } => {
            if crate::call::online(&id) {
                return Some(Err(t(&format!("{name} zaten çevrimiçi."), &format!("{name} is online already."))));
            }
            sure(When::Friend { id, name })
        }
        What::Message(who) => sure(When::Message { who }),
        What::Battery { at, up } => Some(match crate::procs::power() {
            None => Err(t("Bu bilgisayarda pil yok.", "This PC has no battery.")),
            Some((now, plugged, _)) => {
                let up = up.unwrap_or(if now == at { plugged } else { at > now });
                if now == at || (up && now > at) || (!up && now < at) {
                    Err(t(&format!("Pil şimdiden %{now}."), &format!("The battery is at {now}% already.")))
                } else {
                    Ok(When::Battery { at, up })
                }
            }
        }),
        What::Net if online() => Some(Err(t("İnternet zaten var.", "The internet is there already."))),
        What::Net => sure(When::Net),
        What::Offline if !online() => Some(Err(t("İnternet şu an zaten yok.", "The internet is down already."))),
        What::Offline => sure(When::Offline),
        What::Phone if near(&crate::phone::phone_state()) => Some(Err(t("Telefonun zaten yanında.", "Your phone is near already."))),
        What::Phone => sure(When::Phone),
        // `run` has the place chosen first
        What::Spot(_) => None,
        What::Time(at) => sure(When::Time { at, early: 0 }),
    }
}

/// The program meant, by its open windows first and then by what runs without one: its file's name and the name it is shown by.
fn program(names: &[String]) -> Option<(String, String)> {
    let file = |p: &str| p.rsplit(['\\', '/']).next().unwrap_or(p).to_lowercase();
    if let Some(w) = crate::procs::windows().into_iter().find(|w| names.iter().any(|n| crate::procs::is_app(n, &w.exe))) {
        return Some((file(&w.exe), crate::procs::app_name(&w.exe)));
    }
    let p = crate::procs::processes().into_iter().find(|p| names.iter().any(|n| crate::procs::is_app(n, &p.exe)))?;
    let stem = p.exe.rsplit_once('.').map_or(p.exe.as_str(), |(a, _)| a);
    Some((p.exe.to_lowercase(), stem.to_string()))
}

/// An installed app of that name, to say that it is not open.
fn known(names: &[String]) -> Option<String> {
    use tauri::Manager;
    let apps = APP.get()?.try_state::<std::sync::Arc<crate::apps::Apps>>()?;
    names.iter().find_map(|n| apps.named(n)).map(|a| a.name)
}

/// The program that works hardest right now, if one works hard at all: looked at over most of a second.
fn hardest() -> Option<(String, String)> {
    let before = works(None);
    let t0 = crate::notes::now();
    std::thread::sleep(Duration::from_millis(700));
    let after = works(None);
    let span = (crate::notes::now() - t0).max(1) as f64 * 10_000.0;
    let (exe, n) = after.into_iter().map(|(e, w)| (w.saturating_sub(*before.get(&e).unwrap_or(&w)) as f64 / span, e)).map(|(c, e)| (e, c)).max_by(|a, b| a.1.total_cmp(&b.1))?;
    if n < 0.5 {
        return None;
    }
    let name = crate::procs::windows().iter().find(|w| w.exe.to_lowercase().ends_with(&format!("\\{exe}"))).map(|w| crate::procs::app_name(&w.exe));
    let name = name.unwrap_or_else(|| exe.trim_end_matches(".exe").to_string());
    Some((exe, name))
}

/// How long every program has worked, in 100 ns, all of its processes together; only those in `only` when given.
fn works(only: Option<&HashSet<String>>) -> HashMap<String, u64> {
    let mut out: HashMap<String, u64> = HashMap::new();
    let me = std::process::id();
    for p in crate::procs::processes() {
        let e = p.exe.to_lowercase();
        if p.pid == me || p.pid < 8 || only.is_some_and(|o| !o.contains(&e)) || (only.is_none() && crate::procs::shielded(&e)) {
            continue;
        }
        if let Some(w) = crate::procs::worked(p.pid) {
            *out.entry(e).or_default() += w;
        }
    }
    out
}

fn online() -> bool {
    use windows::Win32::Networking::NetworkListManager::{INetworkListManager, NetworkListManager};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
    let _com = crate::com::Com::mta();
    unsafe { CoCreateInstance::<_, INetworkListManager>(&NetworkListManager, None, CLSCTX_ALL).and_then(|m| m.IsConnectedToInternet()) }.is_ok_and(|v| v.as_bool())
}

fn near(state: &serde_json::Value) -> bool {
    state["devices"].as_array().is_some_and(|l| l.iter().any(|d| d["here"] == true && matches!(d["os"].as_str(), Some("android" | "ios"))))
}

/// Unfinished files of the browsers in the Downloads folder, with their sizes.
fn halves() -> HashMap<String, u64> {
    let half = |n: &str| [".crdownload", ".part", ".opdownload", ".partial", ".aria2", ".!qb", ".fdmdownload"].iter().any(|e| n.ends_with(e));
    std::fs::read_dir(crate::tools::downloads()).into_iter().flatten().flatten().filter_map(|e| {
        let n = e.file_name().to_string_lossy().to_lowercase();
        // (asked of the file itself: what the folder says of an open file is old)
        half(&n).then(|| (n, std::fs::metadata(e.path()).map(|m| m.len()).unwrap_or(0)))
    }).collect()
}

/// Which downloads run: the unfinished files that have grown lately, and how many MoonGet has.
#[derive(Default)]
struct Loads {
    sizes: HashMap<String, (u64, u64)>,
}
impl Loads {
    fn look(&mut self, now: u64, halves: HashMap<String, u64>, moonget: usize) -> usize {
        self.sizes.retain(|n, _| halves.contains_key(n));
        for (n, size) in halves {
            // one met for the first time has not grown yet: it may be yesterday's, given up
            let e = self.sizes.entry(n).or_insert((size, 0));
            if e.0 != size {
                *e = (size, now);
            }
        }
        // one that ran and stands still is not done
        moonget + self.sizes.values().filter(|(_, grew)| *grew > 0).count()
    }
}
fn moonget(now: u64) -> usize {
    let v = crate::notch::notch_downloads().unwrap_or_default();
    // written again every five seconds while one runs: an old file was left by a MoonGet that is gone
    if v["at"].as_u64().is_some_and(|at| now.saturating_sub(at) < 20_000) { v["active"].as_u64().unwrap_or(0) as usize } else { 0 }
}

/// What one look found, only of what is waited for.
#[derive(Default)]
struct Look {
    now: u64,
    /// The programs that run, and those with a window.
    runs: HashSet<String>,
    windowed: HashSet<String>,
    work: HashMap<String, u64>,
    loads: usize,
    /// The song: its title, whether it plays, and whether it is at its end.
    song: Option<(String, bool)>,
    here: HashSet<String>,
    power: Option<(u8, bool)>,
    net: bool,
    phone: bool,
    /// The watched places that could be seen.
    spots: Vec<(When, crate::snap::spot::Saw)>,
}

fn look(all: &[When], loads: &mut Loads) -> Look {
    let has = |f: fn(&When) -> bool| all.iter().any(f);
    let mut l = Look { now: crate::notes::now(), ..Look::default() };
    if has(|w| matches!(w, When::Closed { .. } | When::Quiet { .. })) {
        l.runs = crate::procs::processes().into_iter().map(|p| p.exe.to_lowercase()).collect();
        l.windowed = crate::procs::windows().into_iter().map(|w| w.exe.rsplit('\\').next().unwrap_or_default().to_lowercase()).collect();
    }
    let hard: HashSet<String> = all.iter().filter_map(|w| if let When::Quiet { exe, .. } = w { Some(exe.clone()) } else { None }).collect();
    if !hard.is_empty() {
        l.work = works(Some(&hard));
    }
    if has(|w| matches!(w, When::Download)) {
        l.loads = loads.look(l.now, halves(), moonget(l.now));
    }
    if has(|w| matches!(w, When::Song { .. })) {
        l.song = crate::media::now().map(|s| {
            let pos = if s.playing { s.pos + l.now.saturating_sub(s.at) } else { s.pos };
            (s.title.clone(), s.dur > 0 && pos + 1500 >= s.dur)
        });
    }
    for w in all {
        if let When::Friend { id, .. } = w {
            if crate::call::online(id) {
                l.here.insert(id.clone());
            }
        }
    }
    if has(|w| matches!(w, When::Battery { .. })) {
        l.power = crate::procs::power().map(|(p, plugged, _)| (p, plugged));
    }
    l.net = has(|w| matches!(w, When::Net | When::Offline)) && online();
    l.phone = has(|w| matches!(w, When::Phone)) && near(&crate::phone::phone_state());
    l.spots = all.iter().filter_map(|w| if let When::Spot { hwnd, at, word } = w { Some((w.clone(), crate::snap::spot::look(*hwnd, *at, word)?)) } else { None }).collect();
    l
}

/// Whether it has happened. Pure, but for what it remembers in `s`.
fn over(w: &When, s: &mut Seen, l: &Look) -> bool {
    // (one look alone may fall between two windows, two songs, two files)
    let twice = |s: &mut Seen, gone: bool| {
        s.gone = if gone { s.gone.saturating_add(1) } else { 0 };
        s.gone >= 2
    };
    match w {
        When::Closed { exe, .. } => {
            let window = l.windowed.contains(exe);
            s.was |= window;
            // one that had a window is closed when that is gone, though it may go on in the tray
            let gone = if s.was { !window } else { !l.runs.contains(exe) };
            twice(s, gone)
        }
        When::Quiet { exe, .. } => {
            if !l.runs.contains(exe) {
                return twice(s, true);
            }
            s.gone = 0;
            let done = l.work.get(exe).copied().unwrap_or(0);
            let cores = s.work.filter(|(_, at)| l.now > *at).map(|(d, at)| done.saturating_sub(d) as f64 / ((l.now - at) as f64 * 10_000.0));
            s.work = Some((done, l.now));
            let Some(c) = cores else { return false };
            s.peak = s.peak.max(c);
            if c > (s.peak * 0.1).clamp(0.06, 0.25) {
                s.busy = l.now;
                // a moment's work (a window opened) is not the work that is waited for
                s.hard = s.hard.saturating_add(u8::from(c > 0.25));
                s.was |= s.hard >= 3;
            }
            s.was && l.now >= s.busy + QUIET_MS
        }
        When::Download => {
            s.was |= l.loads > 0;
            s.was && twice(s, l.loads == 0)
        }
        // paused is not over; another title, the end, or nothing at all is
        When::Song { title } => match &l.song {
            Some((now, end)) if now == title => {
                s.was = true;
                s.gone = 0;
                *end
            }
            _ => twice(s, true),
        },
        When::Friend { id, .. } => l.here.contains(id),
        When::Message { .. } => false, // told by the message itself
        When::Battery { at, up } => l.power.is_some_and(|(p, plugged)| if *up { p >= *at || (*at == 100 && plugged && p >= 99) } else { p <= *at }),
        When::Net => l.net,
        When::Offline => twice(s, !l.net),
        When::Phone => l.phone,
        When::Spot { word, .. } => {
            let Some((_, saw)) = l.spots.iter().find(|(x, _)| x == w) else { return false };
            if saw.gone {
                return true;
            }
            if !word.is_empty() {
                return saw.says;
            }
            // (a window that was made larger shows another part: it begins anew)
            if !crate::snap::spot::same_size(&s.print, &saw.print) {
                s.print.clone_from(&saw.print);
            }
            twice(s, crate::snap::spot::differs(&s.print, &saw.print))
        }
        When::Time { at, early } => l.now + early >= *at,
    }
}

fn go() {
    if RUNS.swap(true, Ordering::AcqRel) {
        return;
    }
    let _ = std::thread::Builder::new().name("foolmoon-waits".into()).spawn(|| crate::steady("waits", || {
        let mut loads = Loads::default();
        loop {
            let all: Vec<When> = ALL.guard().iter().map(|h| h.w.when.clone()).collect();
            if all.is_empty() {
                RUNS.store(false, Ordering::Release);
                // one added in between starts the next look itself, unless it saw this one still running
                if ALL.guard().is_empty() || RUNS.swap(true, Ordering::AcqRel) {
                    return;
                }
                continue;
            }
            let l = look(&all, &mut loads);
            let (mut due, mut old) = (Vec::new(), false);
            ALL.guard().retain_mut(|h| {
                if stale(&h.w, l.now) {
                    old = true;
                    return false;
                }
                let yes = over(&h.w.when, &mut h.seen, &l);
                if yes {
                    let gone = l.spots.iter().any(|(w, s)| s.gone && *w == h.w.when);
                    due.push((h.w.clone(), if gone { "gone" } else { "" }));
                }
                !yes
            });
            if old || !due.is_empty() {
                changed();
            }
            for (w, more) in due {
                // what was to follow the word does not follow the window being closed
                happened(if more.is_empty() { w } else { Wait { then: Then::Tell, ..w } }, more);
            }
            std::thread::sleep(LOOK);
        }
    }));
}

/// A message came: whoever waits for this person hears of it, also during a focus session.
pub fn wrote(from: &str) {
    if from.trim().is_empty() || ALL.guard().is_empty() {
        return;
    }
    let who = norm(from);
    let mut due = Vec::new();
    ALL.guard().retain(|h| {
        let yes = matches!(&h.w.when, When::Message { who: w } if w.is_empty() || same(&norm(w), &who));
        if yes {
            due.push(h.w.clone());
        }
        !yes
    });
    if due.is_empty() {
        return;
    }
    changed();
    for w in due {
        happened(w, from);
    }
}
/// "ada" is "Ada Su" and "Ada", not "Adalet".
fn same(want: &str, from: &str) -> bool {
    let (a, b): (Vec<&str>, Vec<&str>) = (want.split_whitespace().collect(), from.split_whitespace().collect());
    !a.is_empty() && b.windows(a.len()).any(|x| x == a)
}

#[derive(Serialize, Clone)]
struct Due {
    id: u64,
    kind: &'static str,
    title: String,
    text: String,
    /// The PC goes off in so many seconds, unless it is stopped.
    secs: u64,
    act: String,
}

fn happened(w: Wait, more: &str) {
    let Some(app) = APP.get().cloned() else { return };
    let title = said_done(&w.when, more);
    let due = |text: String, secs: u64, act: &str| Due { id: w.id, kind: kind(&w.when), title: title.clone(), text, secs, act: act.into() };
    crate::away::note(crate::away::Kind::Timer, &title, "", "wait", None);
    match &w.then {
        Then::Tell => {
            let _ = app.emit("wait-due", due(waited(w.since), 0, ""));
            speak(&app, &title);
        }
        Then::Power { act } if act == "lock" => {
            let _ = crate::system::power("lock");
        }
        Then::Power { act } => {
            CALL.store(w.id, Ordering::Release);
            let text = match act.as_str() {
                "shutdown" => t("Bilgisayar kapanacak", "The PC will shut down"),
                "restart" => t("Bilgisayar yeniden başlayacak", "The PC will restart"),
                _ => t("Bilgisayar uyuyacak", "The PC will go to sleep"),
            };
            let (id, act, card) = (w.id, act.clone(), due(text, LAST_CALL, act));
            std::thread::spawn(move || {
                // nobody is cut off in the middle of a call: the minute begins when it is over
                while crate::call::in_call() {
                    std::thread::sleep(LOOK);
                    if CALL.load(Ordering::Acquire) != id {
                        return;
                    }
                }
                let _ = app.emit("wait-due", card);
                speak(&app, &title);
                for _ in 0..LAST_CALL * 4 {
                    std::thread::sleep(Duration::from_millis(250));
                    if CALL.load(Ordering::Acquire) != id {
                        return;
                    }
                }
                off(id, &act);
            });
        }
        Then::Say { text } => {
            let _ = app.emit("wait-due", due(said_then(&w.then), 0, ""));
            let text = text.clone();
            std::thread::spawn(move || {
                let said = match crate::intent::handle(&text) {
                    Some((_, Ok(s))) | Some((_, Err(s))) => s,
                    None => t("Yapamadım.", "I couldn't do it."),
                };
                let _ = app.emit("wait-due", Due { id: w.id, kind: kind(&w.when), title, text: said, secs: 0, act: String::new() });
            });
        }
    }
}

fn off(id: u64, act: &str) {
    if CALL.compare_exchange(id, 0, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        if let Some(a) = APP.get() {
            let _ = a.emit("wait-off", id);
        }
        let _ = crate::system::power(act);
    }
}

fn speak(app: &AppHandle, text: &str) {
    if crate::system::focus_kind() == foolmoon_core::focus::Mode::Present || foolmoon_core::shared::flag("sounds") == Some(false) {
        return;
    }
    let (app, text) = (app.clone(), format!("{text}."));
    std::thread::spawn(move || {
        let _ = crate::tts::say(&app, &text, if tr() { "tr" } else { "en" }, None, None, false);
    });
}

/// "2 sa 5 dk bekledim".
fn waited(since: u64) -> String {
    let m = crate::notes::now().saturating_sub(since) / 60_000;
    let (h, m) = (m / 60, m % 60);
    match (h, m) {
        (0, 0) => t("Haber ver demiştin", "You asked to be told"),
        (0, m) => t(&format!("{m} dakika sürdü"), &format!("It took {m} min")),
        (h, m) => t(&format!("{h} saat {m} dakika sürdü"), &format!("It took {h} h {m} min")),
    }
}

/* ---------- asked for ---------- */

/// What it does, said beforehand.
pub fn says(a: &Ask) -> String {
    let when = match &a.what {
        What::Closed(n) => t(&format!("{} kapanınca", titled(&n[0])), &format!("When {} closes", titled(&n[0]))),
        What::Quiet(n) if n.is_empty() => t("Şu an en çok çalışan program işini bitirince", "When the program that works hardest now is done"),
        What::Quiet(n) => t(&format!("{} işini bitirince", titled(&n[0])), &format!("When {} is done working", titled(&n[0]))),
        What::Download => said_when(&When::Download),
        What::Song => t("Şu an çalan bitince", "When what plays now is over"),
        What::Friend { name, .. } => said_when(&When::Friend { id: String::new(), name: name.clone() }),
        What::Message(who) => said_when(&When::Message { who: who.clone() }),
        What::Battery { at, up } => said_when(&When::Battery { at: *at, up: up.unwrap_or(*at > 50) }),
        What::Net => said_when(&When::Net),
        What::Offline => said_when(&When::Offline),
        What::Phone => said_when(&When::Phone),
        What::Spot(word) => said_when(&When::Spot { hwnd: 0, at: [0; 4], word: word.clone() }),
        What::Time(at) => said_when(&When::Time { at: *at, early: 0 }),
    };
    format!("{when}: {}", said_then(&a.then))
}

/// None: a name this PC does not know, so the sentence is about something else.
pub fn run(a: Ask) -> Option<Result<String, String>> {
    if let Then::Power { .. } = &a.then {
        if crate::perms::mode("system_power") == crate::perms::Mode::Off {
            return Some(Err(crate::intent::off_note()));
        }
    }
    if let What::Spot(word) = a.what {
        let app = APP.get()?.clone();
        let then = a.then;
        let _ = std::thread::Builder::new().name("foolmoon-capture".into()).spawn(move || crate::snap::watch(&app, &word, then));
        return Some(Ok(t("Gözlememi istediğin yeri seç.", "Choose the place I should watch.")));
    }
    let when = match settle(a.what)? {
        Ok(When::Time { at, .. }) => When::Time { at, early: if matches!(&a.then, Then::Power { act } if act != "lock") { LAST_CALL * 1000 } else { 0 } },
        Ok(w) => w,
        Err(e) => return Some(Err(e)),
    };
    let said = format!("{}: {}.", said_when(&when), said_then(&a.then));
    let idle = when == When::Download && Loads::default().look(0, halves(), moonget(crate::notes::now())) == 0 && halves().is_empty();
    Some(add(when, a.then).map(|_| if idle { format!("{said} {}", t("Şu an inen bir şey görmüyorum; başlayınca beklerim.", "Nothing is downloading right now; I'll wait once something does.")) } else { said }))
}

/// A place that was chosen on the screen is watched from now on; what it says to that.
pub fn watch((hwnd, at): (i64, [i32; 4]), word: &str, then: Then) -> Result<String, String> {
    if at[2] < 8 || at[3] < 8 {
        return Err(t("Bu yer gözlemek için çok küçük.", "That place is too small to watch."));
    }
    if !word.is_empty() && crate::snap::spot::look(hwnd, at, word).is_some_and(|s| s.says) {
        return Err(t(&format!("Orada zaten “{word}” yazıyor."), &format!("It says “{word}” there already.")));
    }
    let when = When::Spot { hwnd, at, word: word.into() };
    let said = format!("{}: {}", said_when(&when), said_then(&then));
    add(when, then).map(|_| said)
}

pub fn list_text() -> String {
    let l = shown();
    if l.is_empty() {
        return t("Beklediğim bir şey yok.", "I'm not waiting for anything.");
    }
    l.iter().map(|w| format!("{}: {}.", w.when, w.then)).collect::<Vec<_>>().join(" ")
}

#[tauri::command]
pub fn waits_list() -> Vec<Shown> {
    shown()
}

#[tauri::command]
pub fn wait_drop(id: u64) -> bool {
    drop_one(id)
}

/// What a typed sentence would wait for, in words; None when it waits for nothing.
#[tauri::command]
pub async fn wait_meant(text: String) -> Option<String> {
    let a = meant(&text)?;
    let known_ = match &a.what {
        What::Closed(n) | What::Quiet(n) if !n.is_empty() => tauri::async_runtime::spawn_blocking({ let n = n.clone(); move || program(&n).is_some() || known(&n).is_some() }).await.unwrap_or(false),
        _ => true,
    };
    known_.then(|| says(&a))
}

#[tauri::command]
pub async fn wait_make(text: String) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || make(&text)).await.map_err(|e| e.to_string())?
}

/// The sentence ends in more than word of it, and the user did not say it like this themselves: what the model put together is asked about.
pub fn does_something(text: &str) -> bool {
    meant(text).is_some_and(|a| a.then != Then::Tell) && !crate::guard::said_so(text)
}
pub fn in_words(text: &str) -> Option<String> {
    meant(text).map(|a| says(&a))
}

/// A sentence that has to be about waiting: from the notch's box, or from the model.
pub fn make(text: &str) -> Result<String, String> {
    meant(text).and_then(run).unwrap_or_else(|| Err(t("Bunu anlayamadım. “Blender kapanınca haber ver” gibi yaz.", "I didn't get that. Try “tell me when Blender closes”.")))
}

/// Put together in the notch: the thing is known there already.
#[tauri::command]
pub async fn wait_add(when: When, then: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let then = match then.trim() {
            "" => Then::Tell,
            p @ ("shutdown" | "restart" | "sleep" | "lock") => Then::Power { act: p.into() },
            x => action(x).ok_or_else(|| t("Bunu modelsiz yapamıyorum. “Müziği durdur” gibi yaz.", "I can't do that without a model. Try “pause the music”."))?,
        };
        if matches!(then, Then::Power { .. }) && crate::perms::mode("system_power") == crate::perms::Mode::Off {
            return Err(crate::intent::off_note());
        }
        // the place is chosen on the screen now
        if let When::Spot { word, .. } = when {
            return run(Ask { what: What::Spot(word.trim().into()), then }).unwrap_or_else(|| Err(String::new())).map(|_| ());
        }
        add(when, then)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The last call before the PC goes off: `now` or stopped.
#[tauri::command]
pub fn wait_off(id: u64, act: String, now: bool) {
    if now {
        std::thread::spawn(move || off(id, &act));
    } else {
        let _ = CALL.compare_exchange(id, 0, Ordering::AcqRel, Ordering::Acquire);
    }
}

#[derive(Serialize)]
pub struct Program {
    exe: String,
    name: String,
}
#[derive(Serialize)]
pub struct Friend {
    id: String,
    name: String,
}
/// What could be waited for right now.
#[derive(Serialize)]
pub struct Choices {
    downloads: bool,
    song: Option<String>,
    programs: Vec<Program>,
    friends: Vec<Friend>,
    battery: Option<u8>,
    plugged: bool,
    net: bool,
    phone: bool,
}

#[tauri::command]
pub async fn wait_choices() -> Choices {
    tauri::async_runtime::spawn_blocking(|| {
        let mut programs: Vec<Program> = Vec::new();
        for w in crate::procs::windows() {
            let exe = w.exe.rsplit('\\').next().unwrap_or_default().to_lowercase();
            if !exe.is_empty() && !crate::procs::shielded(&exe) && !programs.iter().any(|p| p.exe == exe) {
                programs.push(Program { name: crate::procs::app_name(&w.exe), exe });
            }
        }
        programs.truncate(12);
        let power = crate::procs::power();
        let phone = crate::phone::phone_state();
        Choices {
            downloads: moonget(crate::notes::now()) > 0 || !halves().is_empty(),
            song: crate::media::now().map(|s| s.title).filter(|s| !s.is_empty()),
            programs,
            friends: crate::call::friends().into_iter().filter(|(id, _)| !crate::call::online(id)).map(|(id, name)| Friend { id, name }).take(12).collect(),
            battery: power.map(|p| p.0),
            plugged: power.is_some_and(|p| p.1),
            net: !online(),
            phone: !near(&phone) && phone["devices"].as_array().is_some_and(|l| l.iter().any(|d| matches!(d["os"].as_str(), Some("android" | "ios")))),
        }
    })
    .await
    .unwrap_or(Choices { downloads: false, song: None, programs: vec![], friends: vec![], battery: None, plugged: false, net: false, phone: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn what(s: &str) -> Option<What> {
        meant(s).map(|a| a.what)
    }
    fn power(a: &str) -> Then {
        Then::Power { act: a.into() }
    }

    #[test]
    fn what_is_waited_for() {
        let closed = |n: &str| Some(What::Closed(vec![n.into()]));
        let quiet = |n: &str| Some(What::Quiet(vec![n.into()]));
        for (s, w) in [
            ("Blender kapanınca haber ver", closed("Blender")),
            ("Blender kapandığında bana haber ver", closed("Blender")),
            ("tell me when Blender closes", closed("Blender")),
            ("let me know when Visual Studio Code is closed", closed("Visual Studio Code")),
            ("Blender'ın işi bitince haber ver", quiet("Blender")),
            ("tell me when Blender is done", quiet("Blender")),
            ("render bitince haber ver", Some(What::Quiet(vec![]))),
            ("tell me when the export is done", Some(What::Quiet(vec![]))),
            ("tell me when the download in Steam is finished", quiet("Steam")),
            ("indirme bitince haber ver", Some(What::Download)),
            ("dosya inince söyle", Some(What::Download)),
            ("notify me when the download finishes", Some(What::Download)),
            ("film bitince haber ver", Some(What::Song)),
            ("Elif gelince haber ver", Some(What::Friend { id: "1".into(), name: "Elif".into() })),
            ("Elif çevrimiçi olunca haber ver", Some(What::Friend { id: "1".into(), name: "Elif".into() })),
            ("tell me when Ada Su comes online", Some(What::Friend { id: "2".into(), name: "Ada Su".into() })),
            ("Mert yazınca haber ver", Some(What::Message("Mert".into()))),
            ("Elif bana yazınca haber ver", Some(What::Message("Elif".into()))),
            ("let me know when Mert texts me", Some(What::Message("Mert".into()))),
            ("biri yazınca haber ver", Some(What::Message(String::new()))),
            ("pil yüzde 80 olunca haber ver", Some(What::Battery { at: 80, up: None })),
            ("şarj %20'ye düşünce uyar", Some(What::Battery { at: 20, up: None })),
            ("şarj dolunca haber ver", Some(What::Battery { at: 100, up: Some(true) })),
            ("tell me when the battery is at 80%", Some(What::Battery { at: 80, up: None })),
            ("tell me when the battery drops to 15 percent", Some(What::Battery { at: 15, up: Some(false) })),
            ("internet gelince haber ver", Some(What::Net)),
            ("let me know when the internet is back", Some(What::Net)),
            ("telefonum bağlanınca haber ver", Some(What::Phone)),
        ] {
            assert_eq!(what(s), w, "{s}");
            assert_eq!(meant(s).unwrap().then, Then::Tell, "{s}");
        }
    }

    #[test]
    fn what_is_done_then() {
        for (s, w) in [
            ("indirme bitince bilgisayarı kapat", power("shutdown")),
            ("bölüm bitince bilgisayarı uyut", power("sleep")),
            ("shut down the computer when the download is done", power("shutdown")),
            ("shut down when downloads finish", power("shutdown")),
            ("indirmeler bitince PC'yi kapat", power("shutdown")),
            ("indirmeler bitince bilgisayar kapansın", power("shutdown")),
            ("go to sleep once the movie is over", power("sleep")),
            ("when the download finishes, lock the computer", power("lock")),
            ("when the download is done lock the computer", power("lock")),
            ("when Blender is done working then shut down the computer", power("shutdown")),
            ("when the battery is at 80 percent tell me", Then::Tell),
            ("when Mert writes me tell me", Then::Tell),
            ("Blender kapanınca müziği durdur", Then::Say { text: "müziği durdur".into() }),
            ("Elif gelince Spotify'ı aç", Then::Say { text: "Spotify'ı aç".into() }),
            ("open Spotify when Elif comes online", Then::Say { text: "open Spotify".into() }),
        ] {
            assert_eq!(meant(s).map(|a| a.then), Some(w), "{s}");
        }
    }

    #[test]
    fn something_is_done_at_a_time() {
        let now = crate::notes::now();
        for (s, mins, then) in [
            ("yarım saat sonra bilgisayarı kapat", 30, power("shutdown")),
            ("bilgisayarı 30 dakika sonra kapat", 30, power("shutdown")),
            ("bilgisayari 1 saat sonra uyut", 60, power("sleep")),
            ("shut down the computer in half an hour", 30, power("shutdown")),
            ("in 10 minutes lock the computer", 10, power("lock")),
            ("10 dakika sonra müziği durdur", 10, Then::Say { text: "müziği durdur".into() }),
            ("2 saat sonra Spotify'ı aç", 120, Then::Say { text: "Spotify'ı aç".into() }),
        ] {
            let a = meant(s).unwrap_or_else(|| panic!("{s}"));
            assert_eq!(a.then, then, "{s}");
            assert!(matches!(a.what, What::Time(at) if at.abs_diff(now + mins * 60_000) < 5_000), "{s}: {:?}", a.what);
        }
        for s in ["23:30'da müziği durdur", "gece yarısı bilgisayarı kapat", "akşam 8'de Spotify'ı aç", "pause the music at 23:30", "saat 11'de bilgisayarı uyut"] {
            assert!(matches!(meant(s), Some(Ask { what: What::Time(at), .. }) if at > now && at < now + 86_400_000), "{s}: {:?}", meant(s));
        }
        // a level, a question, a timer, something that comes every day
        for s in [
            "sesi 20'ye çek", "parlaklığı 10'a indir", "sesi 40 yap", "5 dakika sonra haber ver", "10 dakika sonra hatırlat", "yarın 7'de uyandır", "akşam 8'de ilacımı hatırlat", "her gün 8'de müziği aç", "2 saat sonra hava nasıl", "3 gün sonra ne günü", "müziği 10 saniye ileri sar",
            "remind me in 10 minutes", "set a timer for 5 minutes", "what time is it in Tokyo",
        ] {
            assert_eq!(meant(s), None, "{s}");
        }
        let w = |at| Wait { id: 1, when: When::Time { at, early: 0 }, then: Then::Tell, since: now };
        let mut s = Seen::default();
        assert!(!over(&When::Time { at: 100_000, early: 60_000 }, &mut s, &at(39_999)) && over(&When::Time { at: 100_000, early: 60_000 }, &mut s, &at(40_000)));
        assert!(lasts(&w(now + 1), now) && !stale(&w(now), now + 60_000) && stale(&w(now), now + 3_600_000), "slept through");
    }

    #[test]
    fn other_sentences_are_left_alone() {
        for s in [
            "eve gelince çamaşırları hatırlat", // nobody this PC can see comes
            "10 dakika bitince haber ver",
            "yarın 7'de uyandır",
            "when is the next train",
            "tell me when the war of independence was",
            "tell me when Atatürk was born",
            "yağmur yağınca ne yapmalıyım",
            "Blender kapanınca",
            "indirme bitince saat kaç",
            "hava düzelince haber ver",
            "Elif gelince ona ne diyeyim",
            "pil bitince ne olur",
        ] {
            assert_eq!(meant(s), None, "{s}");
        }
    }

    fn at(now: u64) -> Look {
        Look { now, ..Look::default() }
    }
    fn set(l: &[&str]) -> HashSet<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_program_is_closed_when_its_windows_are_gone() {
        let w = When::Closed { exe: "discord.exe".into(), name: "Discord".into() };
        let mut s = Seen::default();
        let open = || Look { runs: set(&["discord.exe"]), windowed: set(&["discord.exe"]), ..at(0) };
        let tray = || Look { runs: set(&["discord.exe"]), ..at(0) };
        assert!(!over(&w, &mut s, &open()));
        assert!(!over(&w, &mut s, &tray()), "between two windows");
        assert!(!over(&w, &mut s, &open()));
        assert!(!over(&w, &mut s, &tray()) && over(&w, &mut s, &tray()), "it lives on in the tray");
        // one without a window ends when it ends
        let (w, mut s) = (When::Closed { exe: "ffmpeg.exe".into(), name: "ffmpeg".into() }, Seen::default());
        let runs = Look { runs: set(&["ffmpeg.exe"]), ..at(0) };
        assert!(!over(&w, &mut s, &runs) && !over(&w, &mut s, &runs));
        assert!(!over(&w, &mut s, &at(0)) && over(&w, &mut s, &at(0)));
    }

    #[test]
    fn a_render_is_done_when_the_program_rests() {
        let w = When::Quiet { exe: "blender.exe".into(), name: "Blender".into() };
        let mut s = Seen::default();
        let (mut now, mut work) = (1_000u64, 0u64);
        // `cores` of work for so many looks; whether it was over at one of them
        let mut go = |cores: f64, looks: u32| {
            (0..looks).any(|_| {
                now += 2_000;
                work += (cores * 20_000_000.0) as u64;
                over(&w, &mut s, &Look { runs: set(&["blender.exe"]), work: HashMap::from([("blender.exe".to_string(), work)]), ..at(now) })
            })
        };
        assert!(!go(0.01, 60), "it has not begun");
        assert!(!go(2.0, 1), "a window opened");
        assert!(!go(0.01, 20));
        assert!(!go(9.0, 30), "it renders");
        assert!(!go(0.02, 8), "between two frames");
        assert!(!go(7.0, 5));
        assert!(!go(0.02, 9) && go(0.02, 3));
        // closed is done as well
        let mut s = Seen::default();
        assert!(!over(&w, &mut s, &at(0)) && over(&w, &mut s, &at(0)));
    }

    #[test]
    fn downloads_are_done_when_none_is_left() {
        let mut l = Loads::default();
        let half = |n: u64| HashMap::from([("film.mkv.crdownload".to_string(), n), ("old.zip.part".to_string(), 7)]);
        assert_eq!(l.look(1, half(10), 0), 0, "one met just now may be given up");
        assert_eq!(l.look(2, half(20), 0), 1);
        assert_eq!(l.look(45_002, half(20), 1), 2, "one that stands still is not done");
        assert_eq!(l.look(45_003, HashMap::from([("old.zip.part".to_string(), 7)]), 0), 0);
        let (w, mut s) = (When::Download, Seen::default());
        let load = |n| Look { loads: n, ..at(0) };
        assert!(!over(&w, &mut s, &load(0)) && !over(&w, &mut s, &load(0)) && !over(&w, &mut s, &load(0)), "none has begun");
        assert!(!over(&w, &mut s, &load(2)) && !over(&w, &mut s, &load(0)) && !over(&w, &mut s, &load(1)));
        assert!(!over(&w, &mut s, &load(0)) && over(&w, &mut s, &load(0)));
    }

    #[test]
    fn a_film_is_over_at_its_end_and_not_when_it_is_paused() {
        let (w, mut s) = (When::Song { title: "Dune".into() }, Seen::default());
        let song = |t: &str, end| Look { song: Some((t.into(), end)), ..at(0) };
        assert!(!over(&w, &mut s, &song("Dune", false)) && !over(&w, &mut s, &song("Dune", false)));
        assert!(!over(&w, &mut s, &at(0)) && !over(&w, &mut s, &song("Dune", false)), "the player blinked");
        assert!(over(&w, &mut s, &song("Dune", true)));
        assert!(!over(&w, &mut s, &song("Trailer", false)) && over(&w, &mut s, &song("Trailer", false)));
    }

    #[test]
    fn the_battery_and_who_comes() {
        let p = |n, plugged| Look { power: Some((n, plugged)), ..at(0) };
        let mut s = Seen::default();
        assert!(!over(&When::Battery { at: 80, up: true }, &mut s, &p(79, true)) && over(&When::Battery { at: 80, up: true }, &mut s, &p(80, true)));
        assert!(!over(&When::Battery { at: 20, up: false }, &mut s, &p(21, false)) && over(&When::Battery { at: 20, up: false }, &mut s, &p(19, false)));
        // many batteries never say a hundred
        assert!(over(&When::Battery { at: 100, up: true }, &mut s, &p(99, true)));
        assert!(over(&When::Friend { id: "1".into(), name: "Elif".into() }, &mut s, &Look { here: set(&["1"]), ..at(0) }));
        assert!(same("ada", "ada su") && same("ada su", "ada su") && !same("ada", "adalet") && !same("ada su", "ada"));
    }

    #[test]
    fn a_place_on_the_screen_is_watched() {
        for (s, word, then) in [
            ("ekranda Tamamlandı yazınca haber ver", "Tamamlandı", Then::Tell),
            ("ekranın bir yeri değişince haber ver", "", Then::Tell),
            ("burası değişince bilgisayarı kapat", "", Then::Power { act: "shutdown".into() }),
            ("tell me when the screen says Build finished", "Build finished", Then::Tell),
            ("tell me when this changes", "", Then::Tell),
        ] {
            assert_eq!(meant(s), Some(Ask { what: What::Spot(word.into()), then }), "{s}");
        }
        assert_eq!(meant("hava değişince haber ver"), None);

        use crate::snap::spot::Saw;
        let spot = |word: &str| When::Spot { hwnd: 7, at: [0, 0, 80, 80], word: word.into() };
        let see = |w: &When, saw: Saw| Look { spots: vec![(w.clone(), saw)], ..at(0) };
        let was = [[10, 10].to_vec(), vec![200; 100]].concat();
        let mut other = was.clone();
        other[20..40].fill(90);
        let (w, mut s) = (spot(""), Seen::default());
        let p = |print: &Vec<u8>| Saw { print: print.clone(), ..Saw::default() };
        assert!(!over(&w, &mut s, &see(&w, p(&was))) && !over(&w, &mut s, &see(&w, p(&was))));
        // one look may fall into a flicker, two do not; while it cannot be seen nothing is said
        assert!(!over(&w, &mut s, &see(&w, p(&other))) && !over(&w, &mut s, &at(0)) && over(&w, &mut s, &see(&w, p(&other))));
        let w = spot("bitti");
        assert!(!over(&w, &mut Seen::default(), &see(&w, p(&other))));
        assert!(over(&w, &mut Seen::default(), &see(&w, Saw { says: true, ..Saw::default() })));
        assert!(over(&w, &mut Seen::default(), &see(&w, Saw { gone: true, ..Saw::default() })));
        assert!(!lasts(&Wait { id: 1, when: w, then: Then::Tell, since: 1_000 }, 2_000), "the window is another one after a restart");
    }

    #[test]
    fn a_restart_keeps_only_what_may_still_come() {
        let w = |when| Wait { id: 1, when, then: Then::Tell, since: 1_000 };
        assert!(lasts(&w(When::Net), 2_000) && lasts(&w(When::Message { who: "Ada".into() }), 2_000));
        assert!(!lasts(&w(When::Download), 2_000) && !lasts(&w(When::Net), 2_000 + KEEP_MS));
        let j = serde_json::to_string(&w(When::Battery { at: 80, up: true })).unwrap();
        assert_eq!(serde_json::from_str::<Wait>(&j).unwrap(), w(When::Battery { at: 80, up: true }));
        // as the notch sends it
        assert_eq!(serde_json::from_str::<When>(r#"{"on":"closed","exe":"a.exe","name":"A"}"#).unwrap(), When::Closed { exe: "a.exe".into(), name: "A".into() });
    }

    #[test]
    #[ignore = "looks at this PC"]
    fn this_pc() {
        let t0 = std::time::Instant::now();
        println!("internet {} in {:?}", online(), t0.elapsed());
        println!("hardest {:?}", hardest());
        println!("halves {:?} moonget {}", halves(), moonget(crate::notes::now()));
        let all = [When::Closed { exe: "x.exe".into(), name: "X".into() }, When::Quiet { exe: "explorer.exe".into(), name: "E".into() }, When::Download, When::Net, When::Phone, When::Battery { at: 1, up: false }];
        let t0 = std::time::Instant::now();
        let l = look(&all, &mut Loads::default());
        println!("one look {:?}: {} run, {} with windows, work {:?}", t0.elapsed(), l.runs.len(), l.windowed.len(), l.work);
    }
}

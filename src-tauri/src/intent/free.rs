//! What was said in no way the rules of this file's parent know: the small model names the action (see `meaning`), and what
//! belongs to it (the time, the amount, the app, the words of a note) is read here from the sentence itself.

use super::*;
use crate::meaning::Meant;

/// An action that needs nothing but its name, as a sentence the rules know.
const AS_SAID: &[(&str, &str)] = &[
    ("battery", "pil kaç"),
    ("lock", "bilgisayarı kilitle"),
    ("minimize", "masaüstünü göster"),
    ("next", "sonraki şarkı"),
    ("now_playing", "ne çalıyor"),
    ("previous", "önceki şarkı"),
    ("restart", "bilgisayarı yeniden başlat"),
    ("screenshot", "ekran görüntüsü al"),
    ("shutdown", "bilgisayarı kapat"),
    ("sleep", "bilgisayarı uyut"),
    ("trash", "çöp kutusunu boşalt"),
];

/// What `text` asks for, by its meaning. None when it is no command, when the model is not sure, or when what belongs to the
/// command is not in the sentence: the chosen model takes it then.
pub(super) fn understood(text: &str) -> Option<Intent> {
    let n = text.split_whitespace().count();
    // a long text is something to talk about, not a command
    if n == 0 || n > 40 || text.contains('\n') || crate::moon::looking() {
        return None;
    }
    let m = crate::meaning::of(text)?;
    if n > 16 && !matches!(m.what.as_str(), "note" | "todo") || (two_asked(text) && !matches!(m.what.as_str(), "note" | "todo" | "play_music" | "web_search")) {
        return None;
    }
    intent_of(&m, text)
}

/// `text` taken as the kind of thing `like` asks for (see `meant`). Only when the model reads `text` as it read the sentence it
/// was wrong about: "sesi aç" is not "sesi kapat", however alike they look; the caller has seen to that they do look alike.
pub(super) fn like(text: &str, like: &str) -> Option<Intent> {
    let what = crate::meaning::of(like)?.what;
    let own = crate::meaning::guess(text)?;
    intent_of(&Meant { what, about: own.about, sure: 1.0 }, text)
}

/// Is `a` read as the same kind of thing as `b`, right or wrong?
pub(super) fn same_kind(a: &str, b: &str) -> bool {
    matches!((crate::meaning::guess(a), crate::meaning::guess(b)), (Some(x), Some(y)) if x.what == y.what)
}

/// "Spotify'ı aç ve sesi kıs", "müziği durdur sonra ...": more than one thing, which one action does not do.
fn two_asked(text: &str) -> bool {
    let t: Vec<String> = text.split_whitespace().map(|w| norm(w).trim_end_matches([',', '.']).to_string()).collect();
    const ENDS: &[&str] = &["ac", "kapat", "durdur", "cal", "kis", "yap", "baslat", "indir", "kilitle", "al", "kur", "it", "music", "off", "on", "down", "up"];
    t.iter().enumerate().any(|(i, w)| i > 0 && i + 1 < t.len() && (matches!(w.as_str(), "ve" | "and" | "then") || (w == "sonra" && ENDS.contains(&t[i - 1].as_str()))))
}

/// "Shut down when the film ends", "do not turn it off", "kapatma": not now, or not at all. What waits.rs did not understand must
/// not end the PC on the spot.
pub(super) fn later_or_not(low: &str) -> bool {
    low.split(|c: char| !c.is_alphanumeric()).any(|w| {
        matches!(w, "when" | "once" | "after" | "until" | "till" | "if" | "unless" | "before" | "while" | "later" | "tomorrow" | "tonight" | "not" | "never" | "dont" | "don" | "without" | "instead"
            | "sonra" | "zaman" | "eger" | "kadar" | "yarin" | "aksam" | "gece" | "sakin" | "degil" | "kapatma" | "kapatmayin" | "kapatmasin" | "kapanmasin" | "baslatma" | "baslatmasin" | "uyutma" | "uyumasin" | "uyuma")
            || w.len() > 5 && ["ince", "inca", "unca", "dugunda", "diginda", "diginde", "dugunde", "tiginda", "tiginde", "tugunda", "meden", "madan", "irsa", "erse", "arsa"].iter().any(|e| w.ends_with(e))
    })
}

pub(super) fn intent_of(m: &Meant, text: &str) -> Option<Intent> {
    let low = norm(text);
    let has = |l: &[&str]| l.iter().any(|w| low.contains(w));
    // what cannot be taken back is done only when the sentence itself names what it is done to: "evi temizle" is not the Recycle Bin
    let named = match m.what.as_str() {
        "trash" => has(&["cop", "geri donusum", "silinen", "sildik", "trash", "recycle", " bin", "deleted"]) && has(&["bosalt", "temizle", "sil", "at ", "kurtul", "empty", "clear", "clean", "delete", "purge", "wipe", "get rid", "dump"]),
        "shutdown" | "restart" | "sleep" if later_or_not(&low) => false,
        "shutdown" | "restart" => has(&["bilgisayar", "pc", "makine", "kasa", "sistem", "windows", "laptop", "computer", "machine", "system", "kendini", "yourself", "reboot", "restart", "shut down", "shutdown", "reset"]),
        // how bright the screen is, and what is on today in the world, are other questions
        "dark_mode" => !has(&["parlak", "bright", "lamba", "lamp", "isikla", "oda", "room", "house"]) || has(&["mod", "tema", "theme"]),
        "day_report" => !has(&["haber", "news", "etkinlik", "event", "izle", "watch", "skor", "score", "trafik", "traffic", "konser", "concert", "dunyada", "world", "sehrimde", "city"]),
        _ => true,
    };
    if !named {
        return None;
    }
    if let Some((_, s)) = AS_SAID.iter().find(|(k, _)| *k == m.what) {
        return parse(s);
    }
    Some(match m.what.as_str() {
        "mute" => Intent::Media("mute"),
        "unmute" => Intent::Media("unmute"),
        "pause" => Intent::Media("pause"),
        "play" => Intent::Media("play"),
        "volume_up" => Intent::Media("volume-up"),
        "volume_down" => Intent::Media("volume-down"),
        "volume_set" => Intent::Volume(percent(text)?),
        "time" => Intent::Clock(has(&["gun", "ayin", "ayda", "aydayiz", "tarih", "date", "day"]) && !has(&["saat", "time"])),
        "list_timers" => Intent::ListTimers,
        // (a name or a time in the sentence tells which one; see matching)
        "cancel_timer" => Intent::Cancel { which: format!("{text} {}", if has(&["uyandir", "kaldirma"]) { "alarm" } else if has(&["alarm", "timer", "reminder"]) { "" } else { "zamanlayıcı" }).trim().into() },
        "day_report" => Intent::Day,
        "pc_report" if has(&["yavas", "kasiyor", "takiliyor", "tikan", "slow", "lagg", "stutter", "freez", "donuyor"]) => Intent::PcStat("slow"),
        "pc_report" if has(&["disk", "depolama", "yer kaldi", "yer var"]) => Intent::PcStat("disk"),
        "pc_report" if low.split(|c: char| !c.is_alphanumeric()).any(|w| w == "ram" || w.starts_with("bellek") || w.starts_with("belleg") || w == "memory") => Intent::PcStat("ram"),
        "pc_report" if has(&["islemci", "cpu", "processor"]) => Intent::PcStat("cpu"),
        "pc_report" => Intent::Tool("system_info", &[]),
        "notes_read" => Intent::Tool("notes_read", &[]),
        "todos_read" => Intent::Tool("todos_list", &[]),
        "dark_mode" => {
            let light = !has(&["koyu", "karanl", "karar", "siyah", "gece", "dark"]) && has(&["acik", "aydinlik mod", "aydinliga", "gunduz", "light", "beyaz tema"]);
            Intent::Tool("dark_mode", if light { &[("mode", "light")] } else { &[("mode", "dark")] })
        }
        "download_video" => Intent::OpenVideo { audio: false },
        "download_audio" => Intent::OpenVideo { audio: true },
        "timer" => {
            let orig = tokens(&spelled(text));
            let (secs, used) = duration(&orig)?;
            Intent::Timer { secs, label: label(text, &orig, &used) }
        }
        "alarm" => {
            let orig = tokens(&clocked(text));
            let low: Vec<String> = orig.iter().map(|w| norm(w)).collect();
            if ["her", "every", "hergun", "daily"].iter().any(|w| low.iter().any(|x| x == w)) {
                return None;
            }
            match time_of_day(&low) {
                Some(At { day, weekday, h, m, twelve, used }) => {
                    // one gets up in the morning
                    let wake = ["uyandir", "kaldir", "kalk", "uyan", "wake", "get up"].iter().any(|w| norm(text).contains(w)) && (4..12).contains(&h);
                    Intent::Alarm { day, weekday, h, m, twelve: twelve && !wake, label: label(text, &orig, &used) }
                }
                None => {
                    let (secs, used) = duration(&low)?;
                    Intent::Timer { secs, label: label(text, &orig, &used) }
                }
            }
        }
        "weather" => {
            if has(&["hafta", "pazartesi", "sali", "carsamba", "persembe", "cuma", "pazar", "week", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "gelecek", "next"]) {
                return None;
            }
            let place = text
                .split_whitespace()
                .filter_map(|w| w.trim_end_matches([',', '?', '.', '!']).split_once(['\'', '’']))
                .find(|(_, e)| matches!(*e, "da" | "de" | "ta" | "te" | "ya" | "ye" | "a" | "e"))
                .map(|(p, _)| p.to_string())
                .unwrap_or_default();
            Intent::Weather { place, tomorrow: has(&["yarin", "tomorrow"]) }
        }
        "note" => Intent::Note(written_down(text, &m.about)?),
        "todo" => Intent::Todo(bare(&m.about)?),
        "open_app" => Intent::OpenApp(names_in(&m.about, text)),
        "close_app" => Intent::CloseApp(names_in(&m.about, text)),
        "play_music" => match bare(&m.about) {
            None => music(String::new(), None),
            Some(a) => match play_intent(&format!("{a} çal")) {
                Some(i @ Intent::ToolWith("play_music", _)) => i,
                _ => music(a, None),
            },
        },
        "youtube" => Intent::ToolWith("youtube_play", vec![("query", bare(&m.about)?)]),
        // a chosen model looks, reads and tells; without one the results are opened
        "web_search" if crate::cmd::agent::chosen() == crate::moon::ID && !crate::moon::has_model() => search("google", bare(&m.about)?),
        _ => return None,
    })
}

/// The words marked, without what clings to them: "bana Fas vizesi" is about "Fas vizesi".
pub(super) fn bare(about: &str) -> Option<String> {
    const BEFORE: &[&str] = &["bana", "bir", "bi", "sunu", "for", "the", "da", "de", "misin", "arat", "bak", "biraz", "some", "hakkinda", "icin", "kaybolmasin", "lutfen", "olsun"];
    const AFTER: &[&str] = &["arat", "ara", "lutfen", "hakkinda", "icin", "please", "diye", "bir", "sarkisini", "sarkisi"];
    let mut w: Vec<&str> = about.split_whitespace().collect();
    let clean = |x: &str| norm(x).trim_matches([',', '.', ':', '!', '?']).to_string();
    // (şu and su are one once folded, and one of them is water)
    while w.len() > 1 && (BEFORE.contains(&clean(w[0]).as_str()) || lower(w[0]) == "şu") {
        w.remove(0);
    }
    while w.len() > 1 && AFTER.contains(&clean(w[w.len() - 1]).as_str()) {
        w.pop();
    }
    let s = w.join(" ").trim_matches([',', ':', '"', ' ']).to_string();
    (!s.is_empty()).then_some(s)
}

/// The words of a note. What follows it in the sentence belongs to it too, unless it is the asking itself ("… bunu yaz"):
/// a note that says a word too many is better than one that lost its verb.
fn written_down(text: &str, about: &str) -> Option<String> {
    const ASKING: &[&str] = &[
        "bunu", "bunlari", "sunu", "yaz", "yazar", "yazsana", "yaziver", "not", "et", "al", "alir", "eder", "kaydet", "kaydeder", "misin", "musun", "diye", "olarak", "kalsin", "bir", "yere", "kenara", "lutfen", "unutma",
        "unutmayayim", "notu", "notlara", "notlarima", "ekle", "at", "please", "down", "write", "it", "yazin", "koseye", "aklimda", "olsun", "dus", "tut",
    ];
    let a = bare(about)?;
    let at = text.rfind(a.as_str())?;
    let rest = &text[at + a.len()..];
    let mut words: Vec<&str> = rest.split_whitespace().collect();
    // the asking is at the end; when it is not there, the whole rest is the note
    let asks = words.iter().rev().take_while(|w| ASKING.contains(&norm(w).trim_matches([',', '.', '!', '?', ':']))).count();
    // "not al … kapatmayı unutma": the asking came first, so the last word is the note's own
    let first = norm(&text[..at]);
    let asked = ["not", "yaz", "kaydet", "note", "write"].iter().any(|w| first.contains(w));
    if !asked {
        words.truncate(words.len() - asks);
    }
    let more = words.join(" ");
    Some(if more.is_empty() { a } else if rest.starts_with(char::is_whitespace) { format!("{a} {more}") } else { format!("{a}{more}") }.trim_matches([' ', ',', '.', ':']).to_string())
}

/// The names an app may be meant by, from the words marked: the most words first, then each on its own. Only an app or a game
/// that is there is opened.
pub(super) fn names_in(about: &str, text: &str) -> Vec<String> {
    let of = if about.trim().is_empty() { text } else { about };
    let low = norm(of).replace('’', "'");
    let w: Vec<&str> = low.split_whitespace().map(|x| x.trim_matches([',', '.', '!', '?', ':', '"'])).filter(|x| !x.is_empty()).collect();
    let mut out: Vec<String> = Vec::new();
    for len in (1..=w.len().min(4)).rev() {
        for part in w.windows(len) {
            // "Excel'de", "Discord'un": what follows the mark is an ending
            let joined = part.join(" ");
            let stem = match joined.rsplit_once('\'') {
                Some((s, e)) if !e.contains(' ') => s.replace('\'', ""),
                _ => joined.clone(),
            };
            for n in std::iter::once(stem.clone()).chain(ending_off(&stem)) {
                if n.chars().count() > 1 && !NOT_AN_APP.contains(&n.as_str()) && !out.contains(&n) {
                    out.push(n);
                }
            }
        }
    }
    out
}

/// A name written with its ending and no mark: "spotifyi", "not defterini", "tarayiciyi", "discorddan".
pub(super) fn ending_off(w: &str) -> Vec<String> {
    ["nin", "nun", "yla", "yle", "dan", "den", "tan", "ten", "ni", "nu", "yi", "yu", "ya", "ye", "la", "le", "da", "de", "in", "un", "i", "u", "a", "e"]
        .iter()
        .filter_map(|e| w.strip_suffix(e))
        .filter(|s| s.chars().count() >= 3)
        .map(str::to_string)
        .collect()
}

/// A number word with or without an ending: "yirmiye", "kırkta", "dörde", "7'ye".
fn numeral(w: &str) -> Option<u32> {
    let w = norm(w).replace('’', "'");
    let w = w.trim_matches([',', '.', '!', '?']);
    let (stem, cut) = w.split_once('\'').map_or((w, false), |(s, _)| (s, true));
    if let Ok(n) = stem.parse::<u32>() {
        return Some(n);
    }
    if cut {
        return None;
    }
    // "yüzde" says percent, not at a hundred
    if w == "yuzde" {
        return None;
    }
    let of = |s: &str| if s == "dord" { Some(4.0) } else { num_word(s).filter(|n| n.fract() == 0.0 && !matches!(s, "a" | "an")) };
    of(w).or_else(|| ["ye", "ya", "de", "da", "te", "ta", "den", "dan", "ten", "tan", "e", "a"].iter().filter_map(|e| w.strip_suffix(e)).find_map(of)).map(|n| n as u32)
}

/// The number that starts at `i`, of up to three words, and how many: "yetmiş beşe" is 75.
fn number_at(w: &[&str], i: usize) -> Option<(u32, usize)> {
    let first = numeral(w.get(i)?)?;
    let (mut n, mut k) = (first, 1);
    let whole = |x: &str| num_word(&norm(x)).is_some();
    while i + k < w.len() && whole(w[i + k - 1]) {
        match numeral(w[i + k]) {
            Some(m) if (m < 10 && n >= 10 && n % 10 == 0) || (n == 100 && m < 100) => n += m,
            _ => break,
        }
        k += 1;
    }
    Some((n, k))
}

/// The loudness asked for: "yetmiş beşe getir", "yarıya indir", "sonuna kadar".
pub(super) fn percent(text: &str) -> Option<u32> {
    let w: Vec<&str> = text.split_whitespace().collect();
    let low = norm(text);
    let said = |l: &[&str]| low.split(|c: char| !c.is_alphanumeric()).any(|x| l.contains(&x));
    if low.contains("dortte bir") || low.contains("ceyrek") {
        return Some(25);
    }
    if low.contains("ucte bir") {
        return Some(33);
    }
    (0..w.len())
        .filter(|&i| !matches!(norm(w[i]).as_str(), "bir" | "one" | "ona"))
        .find_map(|i| number_at(&w, i))
        .map(|(n, _)| n)
        // (whole words: "halftone" is no half, and "ortala" no middle)
        .or_else(|| said(&["yari", "yarisi", "yarisina", "yariya", "yarida", "yarim", "half", "halfway", "orta", "ortaya", "ortada", "ortasi", "ortasina", "middle"]).then_some(50))
        .or_else(|| (low.contains("en yuksek") || said(&["sonuna", "full", "fulle", "max", "maks", "maximum", "maksimum", "maksimuma", "tamamen"])).then_some(100))
        .filter(|n| *n <= 100)
}

/// "çeyrek saat", "yarım saate": as the rules for a length of time read them.
pub(super) fn spelled(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut w = text.split_whitespace().peekable();
    while let Some(x) = w.next() {
        let next = w.peek().map(|n| norm(n)).unwrap_or_default();
        if norm(x) == "ceyrek" && next.starts_with("saat") {
            w.next();
            out.push("15 dakika".into());
        } else {
            out.push(x.into());
        }
    }
    out.join(" ")
}

/// The sentence with its time of day in figures: "yedi kırkta", "dokuza çeyrek kala", "on bire", "onda".
pub(super) fn clocked(text: &str) -> String {
    let w: Vec<&str> = text.split_whitespace().collect();
    let is = |i: usize, l: &[&str]| w.get(i).is_some_and(|x| l.iter().any(|p| norm(x).starts_with(p)));
    let ended = |i: usize| w.get(i).is_some_and(|x| num_word(&norm(x).replace([',', '.'], "")).is_none());
    // a bare "bir" is "a", and a word like "ona" may be "to him": the ones that can only be a time come first
    let mut found: Option<(usize, usize, u32, u32, bool)> = None;
    let mut i = 0;
    while i < w.len() {
        let acc = norm(w[i]).trim_end_matches(['i', 'u', 'y']).to_string();
        let past = if w.get(i + 2).is_some_and(|x| norm(x).starts_with("gec")) { num_word(&acc).or_else(|| (acc == "dord").then_some(4.0)).map(|n| (n as u32, 1)) } else { None };
        let Some((h, k)) = number_at(&w, i).or(past) else {
            i += 1;
            continue;
        };
        let last = i + k - 1;
        if h > 23 || is(i + k, &["dakika", "saniye", "minute", "second", "tane", "gun", "kisi"]) || (is(i + k, &["saat"]) && !ended(last)) {
            i += k;
            continue;
        }
        let quarter = |j: usize| if is(j, &["ceyrek"]) { Some((15, 1)) } else { number_at(&w, j).filter(|(m, _)| (1..60).contains(m)) };
        let (mut m, mut len, mut hour) = (0, k, h);
        let mut sure = ended(last) || w[last].contains([':', '.']) || (i > 0 && norm(w[i - 1]) == "saat");
        if is(i + k, &["bucuk", "bucug"]) {
            (m, len, sure) = (30, k + 1, true);
        } else if let Some((q, n)) = quarter(i + k) {
            if is(i + k + n, &["kala", "var"]) {
                (hour, m, len, sure) = ((h + 23) % 24, 60 - q, k + n + 1, true);
            } else if is(i + k + n, &["gec"]) {
                (m, len, sure) = (q, k + n + 1, true);
            } else if !ended(last) && q >= 10 {
                (m, len, sure) = (q, k + n, true);
            }
        }
        let weak = matches!(norm(w[i]).as_str(), "ona" | "bir" | "bire" | "birde" | "on") && len == 1;
        let better = found.is_none_or(|(_, _, _, _, s)| !s);
        if better && (sure || found.is_none()) && !(matches!(norm(w[i]).as_str(), "bir") && len == 1 && !(i > 0 && norm(w[i - 1]) == "saat")) {
            found = Some((i, len, hour, m, sure && !weak));
        }
        i += len;
    }
    match found {
        // a time already in figures is read as it is
        Some((i, 1, ..)) if w[i].contains(':') => text.to_string(),
        Some((i, n, h, m, _)) => {
            let mut out: Vec<String> = w[..i].iter().map(|x| x.to_string()).collect();
            out.push(if m == 0 { format!("{h}'de") } else { format!("{h}:{m:02}'de") });
            out.extend(w[i + n..].iter().map(|x| x.to_string()));
            out.join(" ")
        }
        None => text.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(what: &str, about: &str) -> Meant {
        Meant { what: what.into(), about: about.into(), sure: 1.0 }
    }

    #[test]
    fn every_plain_action_is_a_sentence_the_rules_know() {
        for (what, s) in AS_SAID {
            assert!(parse(s).is_some(), "{what}: {s}");
        }
    }

    #[test]
    fn times_said_in_any_way() {
        let at = |s: &str| match intent_of(&m("alarm", ""), s) {
            Some(Intent::Alarm { day, h, m, .. }) => Some((day.unwrap_or(0), h, m)),
            _ => None,
        };
        for (s, want) in [
            ("sabah yedi kırkta beni kaldır", (0, 7, 40)),
            ("dokuza çeyrek kala uyandır", (0, 8, 45)),
            ("sekizi on geçe kaldır", (0, 8, 10)),
            ("yarın dokuz buçukta kaldırıver beni", (1, 9, 30)),
            ("akşam altıda Ayşe'yi arayacağım, hatırlatır mısın", (0, 18, 0)),
            ("saat birde ilacım var unutturma", (0, 1, 0)),
            ("öğlen birde ilaç içeceğim aklıma getir", (0, 13, 0)),
            ("saat onda çocukları alacağım, unutturma", (0, 10, 0)),
            ("yarın yedi buçuğa alarm", (1, 7, 30)),
            ("cumartesi on birde kuaför var, haber et", (0, 11, 0)),
            ("yarın uçağım var dörtte kaldır beni", (1, 4, 0)),
            ("sabaha 06:45'e kur", (0, 6, 45)),
            ("beni yarın on birde uyandırır mısın", (1, 11, 0)),
            ("altıya on kala dürt", (0, 5, 50)),
            ("get me up at eight", (0, 8, 0)),
        ] {
            assert_eq!(at(s), Some(want), "{s}");
        }
        assert_eq!(at("yarın erkenden kaldır beni"), None);
        assert_eq!(at("her sabah yedide kaldır"), None);
        assert!(matches!(intent_of(&m("alarm", ""), "on dakikaya uyandır"), Some(Intent::Timer { secs: 600, .. })));
    }

    #[test]
    fn lengths_and_amounts() {
        let secs = |s: &str| match intent_of(&m("timer", ""), s) {
            Some(Intent::Timer { secs, .. }) => secs,
            _ => 0,
        };
        for (s, want) in [
            ("makarna suyu kaynadı, sekiz dakika tutuver", 480),
            ("yarım saate kadar çıkmam lazım, dürtersin", 1800),
            ("çeyrek saat kestireceğim", 900),
            ("bir saat on dakika sonra beni uyar", 4200),
            ("bir buçuk saat sonra kalkmam lazım uyandır", 5400),
            ("doksan saniye say", 90),
            ("yumurtaları koydum, yedi dakikaya haber et", 420),
        ] {
            assert_eq!(secs(s), want, "{s}");
        }
        for (s, want) in [
            ("sesi yirmiye çek", Some(20)),
            ("ses yüzde altmış beş olsun", Some(65)),
            ("sesi yüzde seksen beşe getiriver", Some(85)),
            ("ses yüzde kırka insin", Some(40)),
            ("sesi yarıya çek", Some(50)),
            ("sesi sonuna kadar aç", Some(100)),
            ("ses yüz olsun", Some(100)),
            ("ses 33'te dursun", Some(33)),
            ("sesi dörtte bire getir", Some(25)),
            ("sesi ayarla", None),
            ("sesi yarısına indir", Some(50)),
            ("halftone yap", None),
            ("başlığı ortala", None),
            ("tam ekran yap, fullscreen", None),
            ("sesi 400 yap", None),
        ] {
            assert_eq!(percent(s), want, "{s}");
        }
    }

    /// Whatever the small model takes it for, a sentence about later or about not doing it never ends the PC now.
    #[test]
    fn the_pc_is_not_shut_down_for_later_or_not() {
        for s in ["shut down the computer when the render is through", "don't shut down the pc", "bilgisayarı sakın kapatma", "film bittiğinde bilgisayarı kapat", "yedek alınınca bilgisayarı kapat", "işim bitmeden bilgisayarı kapatma", "restart the pc after the update"] {
            for what in ["shutdown", "restart", "sleep"] {
                assert!(intent_of(&m(what, ""), s).is_none(), "{what}: {s}");
            }
        }
        for s in ["bilgisayarı kapatır mısın artık", "okay shut down the machine", "bilgisayarı kapatabilirsin"] {
            assert!(intent_of(&m("shutdown", ""), s).is_some(), "{s}");
        }
    }

    #[test]
    fn what_a_note_or_a_name_keeps() {
        let note = |s: &str, a: &str| written_down(s, a).unwrap_or_default();
        assert_eq!(note("defterime yaz ışıkları kapatmayı unutma", "ışıkları kapatmayı"), "ışıkları kapatmayı unutma");
        assert_eq!(note("garajın kumandası çekmecede, yaz bunu", "garajın kumandası çekmecede"), "garajın kumandası çekmecede");
        assert_eq!(note("şunu yaz da kaybolmasın, seri numarası 7741", "da kaybolmasın, seri numarası 7741"), "seri numarası 7741");
        assert_eq!(bare("bana Fas vizesi").as_deref(), Some("Fas vizesi"));
        assert_eq!(bare("bir arat, su kaplumbağası bakımı").as_deref(), Some("su kaplumbağası bakımı"));
        for (said, name) in [("Discord'u", "discord"), ("not defterini", "not defteri"), ("Excel'de tablo", "excel"), ("sesli sohbete gireceğim Discord'u", "discord"), ("spotifyi", "spotify"), ("Hollow Knight'a", "hollow knight")] {
            assert!(names_in(said, said).iter().any(|n| n == name), "{said}: {:?}", names_in(said, said));
        }
    }

    /// The whole way, as it goes for a sentence that was spoken: rules first, then the meaning.
    #[test]
    fn said_freely_and_done() {
        let of = |s: &str| parse(s).or_else(|| understood(s));
        let grab = |audio| Intent::Grab(crate::grab::Grab { what: crate::grab::What::Page, audio, open: false });
        for (s, want) in [
            ("oğlum uyudu, biraz kısık çalsın", Intent::Media("volume-down")),
            ("toplantı başlıyor, sessize al", Intent::Media("mute")),
            ("toplantım bitti, ses gelsin geri", Intent::Media("unmute")),
            ("kapı çalıyor, dursun müzik", Intent::Media("pause")),
            ("bu şarkı bitsin artık, sonrakine geç", Intent::Media("next")),
            ("müziği kapatır mısın", Intent::Media("pause")),
            ("sesi yüzde altmış beş yap", Intent::Volume(65)),
            ("açık sekmedeki videoyu indir", grab(false)),
            ("şu izlediğim videoyu bilgisayarıma indirir misin", grab(false)),
            ("bu videonun sadece müziğini indir", grab(true)),
            ("bugün bilgisayar başında ne yaptığımı rapor et", Intent::Day),
            ("C diskinde yer kaldı mı", Intent::PcStat("disk")),
            ("aman unutmayayım, garajın kumandası çekmecede, yaz bunu", Intent::Note("garajın kumandası çekmecede".into())),
            ("yarın şemsiyesiz çıksam ıslanır mıyım", Intent::Weather { place: String::new(), tomorrow: true }),
            ("gözlerim ağrıdı, ekranı koyuya al", Intent::Tool("dark_mode", &[("mode", "dark")])),
        ] {
            assert_eq!(of(s), Some(want), "{s}");
        }
        for s in ["dün akşam güzel bir video izledim", "Discord'da nasıl sunucu kurulur", "staj raporu nasıl yazılır", "Tarkan kaç yaşında", "Spotify'ı aç ve sesi yüzde otuz yap", "müziği durdur sonra Discord'u aç", "sesim kısıldı hasta oldum", "evi temizle", "burayı daha parlak yap", "bugün dünyada neler oluyor", "what's the news for today"] {
            assert_eq!(of(s), None, "{s}");
        }
    }

    /// Whatever the rules take from the exam before the model sees it has to be right too.
    #[test]
    fn the_rules_do_not_get_in_the_way() {
        let mut bad = Vec::new();
        for l in include_str!("../../../crates/moonmean/model/exam.txt").lines() {
            let Some((what, rest)) = l.split_once('|') else { continue };
            let s = rest.split(" => ").next().unwrap_or(rest);
            let Some(i) = parse(s) else { continue };
            let is = match &i {
                Intent::Note(_) => "note",
                Intent::Todo(_) => "todo",
                Intent::Timer { .. } => "timer",
                Intent::Alarm { .. } => "alarm",
                Intent::Volume(_) => "volume_set",
                Intent::Media(a) => ["pause", "play", "next", "previous", "mute", "unmute"].into_iter().find(|x| x == a).unwrap_or(if *a == "volume-up" { "volume_up" } else { "volume_down" }),
                Intent::OpenApp(_) => "open_app",
                Intent::CloseApp(_) => "close_app",
                _ => continue,
            };
            // (sound that comes back is turned up, "müziği aç" plays: both do what was asked)
            if is != what && !matches!((what, is), ("unmute", "volume_up") | ("play_music", "play" | "open_app") | ("youtube", "open_app")) {
                bad.push(format!("{s}: {is}, not {what}"));
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }
}

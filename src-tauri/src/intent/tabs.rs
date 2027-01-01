//! What is asked of the browser aloud: its tabs, and the page one is on. It is taken only when a browser is in front, or when the words
//! name the browser: an editor and a folder have tabs too. MoonBrowser is told over its pipe; any other browser by its own keys.

use super::norm;
use crate::tools::t;
use std::time::Duration;

/// Words that change nothing about what is asked.
const FILL: &[&str] = &[
    "moon", "lutfen", "bana", "benim", "su", "bu", "o", "bir", "simdi", "hemen", "biraz", "misin", "musun", "misiniz", "tarayicida", "tarayicidaki", "tarayicimda", "tarayicimdaki", "moonbrowserda", "moonbrowser'da",
    "browserda", "please", "the", "this", "my", "a", "an", "can", "could", "you", "me", "just", "now",
];
/// "açar mısın", "kapatsana": the plain word of it.
const PLAIN: &[(&str, &[&str])] = &[
    ("ac", &["acar", "acsana", "acabilir", "acin"]), ("kapat", &["kapatir", "kapatsana", "kapatabilir", "kapa"]), ("gec", &["gecer", "gecsene", "gecebilir"]), ("git", &["gider", "gitsene"]), ("don", &["doner", "donsene"]),
    ("yenile", &["yeniler", "yenilesene"]), ("kaydir", &["kaydirir", "kaydirsana"]), ("al", &["alir", "alsana"]), ("koy", &["koyar", "koysana"]), ("bul", &["bulur", "bulsana"]), ("ara", &["arar", "arasana"]),
    ("sar", &["sarar", "sarsana"]), ("buyut", &["buyutur", "buyutsene"]), ("kucult", &["kucultur", "kucultsene"]), ("yakinlastir", &["yakinlastirir"]), ("uzaklastir", &["uzaklastirir"]), ("uyut", &["uyutur"]),
    ("sabitle", &["sabitler"]), ("isaretle", &["isaretler"]), ("ekle", &["ekler"]), ("getir", &["getirir"]), ("ozetle", &["ozetler"]), ("cevir", &["cevirir"]), ("anlat", &["anlatir"]), ("gizle", &["gizler"]), ("goster", &["gosterir"]),
    ("hizlandir", &["hizlandirir"]), ("yavaslat", &["yavaslatir"]), ("tikla", &["tiklar"]), ("bas", &["basar"]), ("sec", &["secer"]), ("doldur", &["doldurur"]), ("yaz", &["yazar"]), ("oynat", &["oynatir"]),
];

/// What is said whole. "x|y" at a place: either of them.
const SAID: &[(&str, &str, &[&str])] = &[
    ("new", "", &["yeni sekme", "yeni sekme ac", "sekme ac", "new tab", "open new tab"]),
    ("reopen", "", &[
        "kapatilan|kapanan|kapattigim sekmeyi ac|getir", "kapatilan|kapanan|kapattigim sekmeyi geri ac|getir", "son kapatilan|kapanan|kapattigim sekmeyi ac|getir", "son kapatilan|kapanan|kapattigim sekmeyi geri ac|getir",
        "reopen tab", "reopen closed|last tab", "reopen last closed tab", "bring back closed|last tab", "open closed tab",
    ]),
    ("close", "", &["sekmeyi kapat", "acik sekmeyi kapat", "sayfayi kapat", "close tab|page", "close current tab"]),
    ("others", "", &["diger|oteki sekmeleri kapat", "diger butun|tum sekmeleri kapat", "butun|tum diger sekmeleri kapat", "bunun disindaki sekmeleri kapat", "close other tabs", "close all other tabs"]),
    ("next", "", &["sonraki sekme", "sonraki|sagdaki sekmeye gec|git", "next tab", "go|switch to next tab"]),
    ("prev", "", &["onceki sekme", "onceki|soldaki sekmeye gec|git|don", "previous tab", "go|switch to previous tab"]),
    ("back", "", &["geri don|git", "onceki sayfa", "onceki sayfaya don|git|gec", "go back", "previous page", "go back page", "go to previous page"]),
    ("forward", "", &["ileri git", "go forward"]),
    ("reload", "", &["yenile", "sayfayi|sekmeyi yenile", "sayfayi tekrar|yeniden yukle", "reload|refresh", "reload|refresh page|tab"]),
    ("down", "", &["asagi", "asagi kaydir|in", "sayfayi asagi kaydir", "scroll down", "page down"]),
    ("up", "", &["yukari", "yukari kaydir|cik", "sayfayi yukari kaydir", "scroll up", "page up"]),
    ("top", "", &["en basa|uste git|cik|don", "sayfanin basina|ustune git|cik|don", "sayfanin en basina|ustune git|cik|don", "scroll|go to top", "go|scroll to top of page"]),
    ("bottom", "", &["en alta|sona git|in", "sayfanin sonuna|altina git|in", "sayfanin en sonuna|altina git|in", "scroll|go to bottom", "go|scroll to bottom of page"]),
    ("zoom", "1", &["yakinlastir", "sayfayi buyut|yakinlastir", "zoom in"]),
    ("zoom", "-1", &["uzaklastir", "sayfayi kucult|uzaklastir", "zoom out"]),
    ("zoom", "0", &["yakinlastirmayi sifirla", "sayfayi normal boyuta getir|al", "reset zoom"]),
    ("mute", "on", &["sekmeyi sustur", "sekmeyi sessize al", "sekmenin sesini kapat|kis", "mute tab"]),
    ("mute", "off", &["sekmenin sesini ac", "sekmeyi sessizden cikar", "unmute tab"]),
    ("pin", "on", &["sekmeyi sabitle", "pin tab"]),
    ("pin", "off", &["sabitlemeyi kaldir", "sekmenin sabitlemesini kaldir", "unpin tab"]),
    ("star", "on", &["sayfayi isaretle", "yer isaretlerine ekle", "sayfayi yer isaretlerine|isaretlere|favorilere ekle", "bookmark page", "add page to bookmarks|favorites"]),
    ("star", "off", &["yer isaretini kaldir", "sayfayi yer isaretlerinden|favorilerden cikar|kaldir", "remove bookmark"]),
    ("calm", "", &["okuma gorunumu|modu", "okuma gorunumunu|modunu ac|kapat", "okuma gorunumune|moduna gec", "okuma gorunumunden|modundan cik", "reading|reader view|mode", "open|close reading|reader view|mode"]),
    ("full", "", &["tarayiciyi tam ekran yap", "tarayiciyi tam ekrandan cikar", "make browser full screen", "browser full screen"]),
    ("bar", "", &["kenar cubugunu ac|kapat|gizle|goster", "sekmeleri gizle|goster", "hide|show sidebar|tabs"]),
    ("library", "", &["yer isaretlerini|isaretlerimi ac|goster", "gecmisi|gecmisimi ac|goster", "tarayici gecmisini|gecmisimi ac|goster", "open|show bookmarks|history", "open|show browser|browsing history"]),
    ("settings", "", &["tarayici|tarayicinin|moonbrowser ayarlarini ac", "open browser|moonbrowser settings"]),
    ("sleep", "", &["sekmeleri uyut", "diger|oteki sekmeleri uyut", "arka plandaki sekmeleri uyut", "sleep other tabs", "put other tabs to sleep"]),
    ("alone", "", &["bolunmus|yan yana gorunumu kapat", "yan yana gorunumu kapat", "sekmeleri ayir", "close|exit split view"]),
    ("later", "tomorrow", &["sekmeyi|sayfayi yarin ac|getir|hatirlat", "sekmeyi|sayfayi yarina birak|ertele", "bring tab|page back tomorrow", "snooze tab until tomorrow"]),
    ("later", "in3", &["sekmeyi|sayfayi 3 saat sonra ac|getir|hatirlat", "bring tab|page back in 3 hours"]),
    ("later", "monday", &["sekmeyi|sayfayi pazartesi ac|getir|hatirlat", "sekmeyi|sayfayi pazartesiye birak|ertele", "bring tab|page back on monday"]),
    ("faster", "0.25", &["videoyu hizlandir", "speed up video", "speed video up"]),
    ("faster", "-0.25", &["videoyu yavaslat", "slow down video", "slow video down"]),
    ("speed", "1", &["normal hizda oynat", "videoyu normal hizda oynat", "videoyu normal hiza al", "play at normal speed", "normal speed"]),
    ("short", "1", &["sonraki short|shorts|shorts'a", "sonraki shorta|shortsa|shorts'a gec", "sonraki kisa video", "sonraki kisa videoya gec", "next short"]),
    ("short", "-1", &["onceki short|shorts", "onceki shorta|shortsa|shorts'a gec|don", "onceki kisa video", "onceki kisa videoya gec|don", "previous short"]),
];
/// What is handed to the agent of the browser as it was said: it sees the page as the user does, and asks before it sends or buys.
const TOLD: &[&str] = &[
    "sayfayi ozetle", "sayfayi cevir", "sayfayi turkceye|ingilizceye cevir", "sayfayi basitce anlat", "sayfanin onemli noktalarini cikar|soyle|yaz", "summarize|summarise page", "translate page", "translate page to|into english|turkish", "explain page simply",
];
const DEEDS: &[&str] = &["tikla", "bas", "sec", "doldur", "yaz"];
const DEEDS_EN: &[&str] = &["click", "press", "select", "choose", "fill", "type"];
const NUMBERS: &[(&str, &[&str])] = &[
    ("1", &["ilk", "birinci", "first"]), ("2", &["ikinci", "second"]), ("3", &["ucuncu", "third"]), ("4", &["dorduncu", "fourth"]), ("5", &["besinci", "fifth"]), ("6", &["altinci", "sixth"]), ("7", &["yedinci", "seventh"]),
    ("8", &["sekizinci", "eighth"]), ("9", &["dokuzuncu", "ninth"]), ("last", &["son", "sonuncu", "last"]),
];

fn fits(pattern: &str, w: &[&str]) -> bool {
    let p: Vec<&str> = pattern.split(' ').collect();
    p.len() == w.len() && p.iter().zip(w).all(|(p, w)| p.split('|').any(|p| p == *w))
}
/// "3.", "3'üncü", "üçüncü", "son": which one in the row.
fn number(w: &str) -> Option<String> {
    let d = w.split('\'').next().unwrap_or(w).trim_end_matches('.');
    if !d.is_empty() && d.len() < 3 && d.bytes().all(|b| b.is_ascii_digit()) && d != "0" {
        return Some(d.into());
    }
    NUMBERS.iter().find(|(_, l)| l.contains(&w)).map(|(n, _)| (*n).into())
}

/// The act and what it is done with; None for anything that is not plainly about a browser. Pure.
pub(super) fn asked(text: &str) -> Option<(&'static str, String)> {
    let text = super::called(text).unwrap_or_else(|| text.to_string());
    let text = text.trim();
    // (what is told to the browser's agent in so many words goes to it as it is)
    let low = norm(text);
    for p in ["tarayiciya soyle ", "tarayiciya soyle: ", "tarayicidaki moon'a sor ", "tell the browser to ", "ask the browser to "] {
        if low.starts_with(p) && low.chars().count() == text.chars().count() {
            let rest: String = text.chars().skip(p.chars().count()).collect();
            return (!rest.trim().is_empty()).then(|| ("ask", rest.trim().to_string()));
        }
    }
    // as it was said beside as it is compared; a full stop stays with a number ("3. sekme", "1.5")
    let both: Vec<(&str, String)> = text
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '.').trim_start_matches('.'))
        .map(|w| if w.trim_end_matches('.').chars().all(|c| c.is_ascii_digit()) { w } else { w.trim_end_matches('.') })
        .filter(|w| !w.is_empty())
        .map(|w| {
            let n = norm(w);
            let plain = PLAIN.iter().find(|(_, l)| l.contains(&n.as_str())).map(|(p, _)| p.to_string());
            (w, plain.unwrap_or(n))
        })
        .filter(|(_, n)| !FILL.contains(&n.as_str()))
        .collect();
    let w: Vec<&str> = both.iter().map(|x| x.1.as_str()).collect();
    let (n, last) = (w.len(), *w.last()?);
    if n > 14 {
        return None;
    }
    if let Some((word, arg, _)) = SAID.iter().find(|(_, _, l)| l.iter().any(|p| fits(p, &w))) {
        return Some((word, (*arg).into()));
    }
    if TOLD.iter().any(|p| fits(p, &w)) {
        return Some(("ask", text.into()));
    }
    let as_said = |from: usize, to: usize| both[from..to].iter().map(|x| x.0).collect::<Vec<_>>().join(" ");
    // "YouTube'un sekmesi": the name without what hangs on it
    let name = |from: usize, to: usize| both[from..to].iter().map(|x| x.0.split(['\'', '’']).next().unwrap_or(x.0)).collect::<Vec<_>>().join(" ");
    let of = |from: usize, to: usize| if to == from + 1 { number(w[from]).unwrap_or_else(|| name(from, to)) } else { name(from, to) };

    // "3. sekme", "YouTube sekmesine geç", "hava durumu sekmesini kapat", "haberler sekmesini yana koy"
    if let Some(i) = w.iter().position(|x| matches!(*x, "sekme" | "sekmeye" | "sekmeyi" | "sekmesi" | "sekmesine" | "sekmesini" | "tab")).filter(|i| *i > 0) {
        let rest = &w[i + 1..];
        let en = w[i] == "tab";
        let from = if en { if fits("go|switch to", &w[..2.min(n)]) { 2 } else if matches!(w[0], "close" | "open" | "put" | "show") { 1 } else { 0 } } else { 0 };
        if from < i {
            let what = of(from, i);
            let numbered = what == "last" || what.bytes().all(|b| b.is_ascii_digit());
            return match rest {
                [] if en && w[0] == "close" => Some(("close", what)),
                [] if (en && from > 0 && w[0] != "put") || (numbered && from == 0) => Some(("tab", what)),
                ["beside"] | ["next", "to", "it"] if en && w[0] == "put" => Some(("beside", what)),
                ["gec" | "git" | "don" | "ac" | "goster"] => Some(("tab", what)),
                ["kapat"] => Some(("close", what)),
                ["yana" | "yanina", "koy" | "ac" | "al"] | ["yan", "yana", "koy" | "ac"] => Some(("beside", what)),
                _ => None,
            };
        }
    }
    // the number behind it, in English: "tab 3"
    match w[..] {
        ["tab", x] | ["go" | "switch", "to", "tab", x] => return number(x).map(|x| ("tab", x)),
        ["close", "tab", x] => return number(x).map(|x| ("close", x)),
        _ => {}
    }
    // "iş alanına geç", "switch to work space"
    if n >= 3 && w[n - 2] == "alanina" && matches!(last, "gec" | "git") {
        return Some(("space", of(0, n - 2)));
    }
    if n >= 4 && fits("go|switch to", &w[..2]) && last == "space" {
        return Some(("space", of(2, n - 1)));
    }
    // "sayfada iade bul", "find refund on this page"
    if n >= 3 && matches!(w[0], "sayfada" | "sitede") && matches!(last, "bul" | "ara") {
        return Some(("find", as_said(1, n - 1)));
    }
    if n >= 4 && w[0] == "find" && fits("on|in page", &w[n - 2..]) {
        return Some(("find", as_said(1, n - 2)));
    }
    if n >= 4 && fits("search page for", &w[..3]) {
        return Some(("find", as_said(3, n)));
    }
    // "sayfada giriş düğmesine bas", "click sign in on this page": the agent of the browser does it
    if n >= 3 && matches!(w[0], "sayfada" | "sitede") && DEEDS.contains(&last) || n >= 4 && DEEDS_EN.contains(&w[0]) && fits("on page", &w[n - 2..]) {
        return Some(("ask", text.into()));
    }
    // "10 saniye ileri sar", "videoyu 1 dakika geri al", "skip 30 seconds", "rewind 10 seconds"
    let amount = |x: &str| x.parse::<f64>().ok().or_else(|| super::num_word(x)).filter(|v| *v > 0.0 && *v <= 600.0);
    let unit = |x: &str| match x { "saniye" | "second" | "seconds" => Some(1.0), "dakika" | "minute" | "minutes" => Some(60.0), _ => None };
    let v = w.strip_prefix(&["videoyu"]).unwrap_or(&w);
    let jump = match *v {
        [x, u, "ileri", "sar" | "al" | "git"] | ["ileri", x, u, "sar" | "al"] => Some((x, u, 1.0)),
        [x, u, "geri", "sar" | "al" | "git"] => Some((x, u, -1.0)),
        ["skip", x, u] | ["skip" | "go", "forward" | "ahead", x, u] | ["fast", "forward", x, u] => Some((x, u, 1.0)),
        ["rewind", x, u] | ["go" | "skip", "back", x, u] => Some((x, u, -1.0)),
        _ => None,
    };
    if let Some((x, u, way)) = jump {
        return Some(("skip", format!("{}", amount(x)? * unit(u)? * way)));
    }
    // "1.5 hızda oynat", "play at 1.5 speed"
    let pace = match *v {
        [x, "hizda", "oynat"] | [x, "kat", "hizda", "oynat"] | ["play", "at", x, "speed"] => x,
        _ => return None,
    };
    pace.replace(',', ".").parse::<f64>().ok().or_else(|| super::num_word(pace)).filter(|v| (0.25..=4.0).contains(v)).map(|v| ("speed", v.to_string()))
}

/// The browser that is meant: its window, and whether it is MoonBrowser.
fn meant(text: &str) -> Option<(isize, bool)> {
    let named = norm(text).split(|c: char| !c.is_alphanumeric()).any(|w| ["tarayici", "browser", "moonbrowser"].iter().any(|n| w.starts_with(n)));
    crate::page::last_browser(!named)
}

/// Whether `text` is one of these, here and now.
pub(super) fn here(text: &str) -> bool {
    asked(text).is_some() && meant(text).is_some()
}
pub(super) fn done(text: &str) -> Option<(String, Result<String, String>)> {
    let (word, what) = asked(text)?;
    let at = meant(text)?;
    Some((t("Tarayıcı", "Browser"), run(at, word, &what)))
}

/// Every act there is, for the tool a model has.
pub(crate) const ACTS: &[&str] = &[
    "new", "reopen", "close", "others", "tab", "next", "prev", "back", "forward", "reload", "down", "up", "top", "bottom", "find", "skip", "speed", "faster", "short", "zoom", "mute", "pin", "star", "calm", "full", "bar", "library",
    "settings", "sleep", "beside", "alone", "space", "later", "ask",
];
/// The same from a model: whichever browser was used last.
pub(crate) fn by_model(word: &str, what: &str) -> Result<String, String> {
    let word = ACTS.iter().find(|a| **a == word).ok_or_else(|| t("Böyle bir işlem yok.", "There is no such act."))?;
    let at = crate::page::last_browser(false).ok_or_else(|| t("Açık bir tarayıcı bulamadım.", "I found no open browser."))?;
    run(at, word, what)
}

fn run((hwnd, moon): (isize, bool), word: &'static str, what: &str) -> Result<String, String> {
    if crate::perms::mode("browser_do") == crate::perms::Mode::Off {
        return Err(t("Web izni Ayarlar ▸ MoonAgent ▸ İzinler’de kapalı.", "The web is off in Settings ▸ MoonAgent ▸ Permissions."));
    }
    // (a tab or a line end would be read as another part of what is asked)
    let what = what.replace(['\t', '\n', '\r'], " ");
    let what = what.trim();
    let mut got = if moon { tell(word, what)? } else { None };
    // "iadeyi bul": the page has the word without its ending
    if word == "find" && got == Some(serde_json::Value::Bool(false)) {
        for cut in 1..=3 {
            let less: String = what.chars().take(what.chars().count().saturating_sub(cut)).collect();
            if what.split(' ').next_back().map_or(0, |w| w.chars().count()) < cut + 4 || got != Some(serde_json::Value::Bool(false)) {
                break;
            }
            got = tell(word, &less)?;
        }
    }
    match got {
        Some(serde_json::Value::Bool(true)) if word == "ask" => answer(),
        Some(serde_json::Value::Bool(false)) => Err(nothing(word, what)),
        Some(v) => {
            if word == "close" {
                crate::undo::back(|| drop(tell("reopen", "")));
            }
            Ok(said(word, v.as_str().unwrap_or_default()))
        }
        None => keys(hwnd, word, what).map(|()| said(word, "")),
    }
}
/// What came of the errand on the page: it is MoonAgent's own answer, said and remembered as any other.
fn answer() -> Result<String, String> {
    let end = std::time::Instant::now() + Duration::from_secs(600);
    let mut quiet = 0;
    while !crate::moon::cancelled() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(400));
        match tell("answer", "")? {
            Some(serde_json::Value::String(s)) if s.is_empty() => return Ok(t("Cevap tarayıcıda yazıyor.", "The answer is in the browser.")),
            Some(serde_json::Value::String(s)) => return Ok(s),
            Some(serde_json::Value::Bool(true)) => quiet = 0,
            // (a browser that was shut, or is busy for a moment)
            _ => quiet += 1,
        }
        if quiet > 5 {
            return Err(t("Tarayıcı kapandı, iş yarım kaldı.", "The browser was closed before it was done."));
        }
    }
    let _ = tell("answer", "stop");
    Err(t("Durdurdum.", "Stopped."))
}
/// None: this MoonBrowser does not know the word (an older one, or its other engine), or nobody answers.
fn tell(word: &str, what: &str) -> Result<Option<serde_json::Value>, String> {
    crate::veil::shut()?;
    let got = crate::shell::browser_ask(&format!("do\t{word}\t{what}"), Duration::from_millis(2500)).ok().and_then(|s| serde_json::from_str::<serde_json::Value>(s.trim()).ok());
    Ok(got.filter(|v| v.is_boolean() || v.is_string()))
}

/// What the other browsers do by a key they all share.
fn combo(word: &str, what: &str) -> Option<String> {
    Some(match (word, what) {
        ("new", _) => "ctrl+t", ("close", "") => "ctrl+w", ("reopen", _) => "ctrl+shift+t", ("next", _) => "ctrl+tab", ("prev", _) => "ctrl+shift+tab", ("back", _) => "alt+left", ("forward", _) => "alt+right", ("reload", _) => "f5",
        ("down", _) => "pagedown", ("up", _) => "pageup", ("top", _) => "ctrl+home", ("bottom", _) => "ctrl+end", ("zoom", "1") => "ctrl+plus", ("zoom", "-1") => "ctrl+minus", ("zoom", _) => "ctrl+0",
        ("star", "on") => "ctrl+d", ("library", _) => "ctrl+h", ("full", _) => "f11", ("tab", "last") => "ctrl+9",
        ("tab", n) if n.len() == 1 && ("1"..="8").contains(&n) => return Some(format!("ctrl+{n}")),
        _ => return None,
    }.into())
}
fn keys(hwnd: isize, word: &str, what: &str) -> Result<(), String> {
    let combo = combo(word, what).ok_or_else(|| t("Bunu yalnızca MoonBrowser’ın yeni sürümünde yapabiliyorum.", "I can do that only in the newest MoonBrowser."))?;
    let h = windows::Win32::Foundation::HWND(hwnd as _);
    if crate::fg::front_now() != h {
        crate::fg::activate(h);
        std::thread::sleep(Duration::from_millis(150));
    }
    // (keys go to whatever is in front: never to something else)
    if crate::fg::front_now() != h {
        return Err(t("Tarayıcı öne gelmedi.", "The browser did not come to the front."));
    }
    crate::computer::hotkey(&combo)
}

fn nothing(word: &str, what: &str) -> String {
    match word {
        "tab" | "beside" => t("Böyle bir sekme bulamadım.", "I found no such tab."),
        "close" if !what.is_empty() => t("Böyle bir sekme bulamadım.", "I found no such tab."),
        "ask" => t("Tarayıcıda başka bir iş sürüyor ya da açık sekme yok.", "The browser is at something else, or no tab is open."),
        "space" => t("Böyle bir alan bulamadım.", "I found no such space."),
        "find" => t("Sayfada bulamadım.", "It is not on the page."),
        "others" | "sleep" => t("Başka sekme yok.", "There are no others."),
        "reopen" => t("Geri açılacak sekme yok.", "There is no closed tab."),
        "skip" | "speed" | "faster" | "short" => t("Bu sayfada oynayan bir video bulamadım.", "I found no video on this page."),
        _ => t("Bunu bu sekmede yapamadım.", "That cannot be done in this tab."),
    }
}
fn said(word: &str, got: &str) -> String {
    match word {
        "tab" | "space" | "beside" if !got.is_empty() => got.into(),
        "new" => t("Yeni sekme açtım.", "New tab."),
        "close" => t("Sekmeyi kapattım.", "Tab closed."),
        "others" => t("Diğer sekmeleri kapattım.", "Closed the others."),
        "reopen" => t("Sekme geri geldi.", "The tab is back."),
        "find" => t("Buldum, sayfada işaretli.", "Found, it is marked on the page."),
        "sleep" => t("Diğer sekmeleri uyuttum.", "The other tabs are asleep."),
        "later" => t("Sekmeyi kaldırdım, vakti gelince geri gelecek.", "Put away; it comes back in time."),
        _ => t("Tamam.", "Done."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_of_the_browser_is_understood_in_both_languages() {
        for (s, word, what) in [
            ("yeni sekme aç", "new", ""), ("Yeni bir sekme açar mısın?", "new", ""), ("open a new tab", "new", ""), ("sekmeyi kapat", "close", ""), ("Bu sekmeyi kapatır mısın", "close", ""), ("close this tab", "close", ""),
            ("kapattığım sekmeyi geri aç", "reopen", ""), ("reopen the last closed tab", "reopen", ""), ("diğer sekmeleri kapat", "others", ""), ("close all other tabs", "others", ""), ("sonraki sekmeye geç", "next", ""),
            ("previous tab", "prev", ""), ("3. sekme", "tab", "3"), ("üçüncü sekmeye geç", "tab", "3"), ("son sekmeye git", "tab", "last"), ("switch to the second tab", "tab", "2"), ("go to tab 4", "tab", "4"),
            ("YouTube sekmesine geç", "tab", "YouTube"), ("YouTube'un sekmesini aç", "tab", "YouTube"), ("Hava Durumu sekmesini kapat", "close", "Hava Durumu"), ("go to the weather tab", "tab", "weather"), ("close the YouTube tab", "close", "YouTube"),
            ("haberler sekmesini yan yana koy", "beside", "haberler"), ("2. sekmeyi kapat", "close", "2"), ("geri dön", "back", ""), ("go back", "back", ""), ("sayfayı yenile", "reload", ""), ("refresh", "reload", ""),
            ("aşağı kaydır", "down", ""), ("biraz aşağı in", "down", ""), ("scroll up", "up", ""), ("sayfanın en sonuna in", "bottom", ""), ("en üste çık", "top", ""), ("scroll to the top of the page", "top", ""),
            ("sayfayı büyüt", "zoom", "1"), ("zoom out", "zoom", "-1"), ("sekmeyi sessize al", "mute", "on"), ("unmute this tab", "mute", "off"), ("sekmeyi sabitle", "pin", "on"), ("bu sayfayı yer işaretlerine ekle", "star", "on"),
            ("okuma moduna geç", "calm", ""), ("reader mode", "calm", ""), ("diğer sekmeleri uyut", "sleep", ""), ("bu sekmeyi yarın aç", "later", "tomorrow"), ("sekmeyi pazartesiye bırak", "later", "monday"),
            ("sayfada iade süresini bul", "find", "iade süresini"), ("find free shipping on this page", "find", "free shipping"), ("iş alanına geç", "space", "iş"), ("switch to work space", "space", "work"),
            ("10 saniye ileri sar", "skip", "10"), ("videoyu 1 dakika geri al", "skip", "-60"), ("skip 30 seconds", "skip", "30"), ("rewind 10 seconds", "skip", "-10"), ("1.5 hızda oynat", "speed", "1.5"), ("2 kat hızda oynat", "speed", "2"),
            ("videoyu hızlandır", "faster", "0.25"), ("sonraki kısa video", "short", "1"), ("bu sayfayı özetle", "ask", "bu sayfayı özetle"), ("translate this page to Turkish", "ask", "translate this page to Turkish"),
            ("bu sayfada giriş düğmesine bas", "ask", "bu sayfada giriş düğmesine bas"), ("Tarayıcıya söyle: en ucuz uçuşu bul", "ask", "en ucuz uçuşu bul"), ("tell the browser to sort by price", "ask", "sort by price"),
            ("tarayıcı ayarlarını aç", "settings", ""), ("Tarayıcıda yeni sekme aç.", "new", ""),
        ] {
            assert_eq!(asked(s), Some((word, what.to_string())), "{s}");
            assert!(ACTS.contains(&word), "{word}");
        }
    }

    #[test]
    fn what_is_about_something_else_is_left_alone() {
        for s in [
            "", "sesi kapat", "müziği durdur", "Chrome'u kapat", "tarayıcıyı kapat", "tarayıcıyı aç", "pencereyi kapat", "hepsini kapat", "her şeyi kapat", "sekme nedir", "hangi sekme açık", "what tab is open", "close all tabs", "kaç sekme açık",
            "3", "10 dakika sonra haber ver", "yarın hatırlat", "dosyada iade bul", "bu sayfada ne yazıyor", "find a good pizza place", "play some music", "geri dönüşüm kutusunu boşalt", "sayfa", "ışığı yakınlaştır", "çalışma alanına nasıl geçerim",
            "0 saniye ileri sar", "9 kat hızda oynat", "sekmeyi", "tell me a story", "set a timer for 3 minutes",
        ] {
            assert_eq!(asked(s), None, "{s}");
        }
    }

    #[test]
    fn another_browser_gets_keys_only_for_what_they_all_do() {
        for (w, a, k) in [("new", "", Some("ctrl+t")), ("close", "", Some("ctrl+w")), ("close", "YouTube", None), ("tab", "3", Some("ctrl+3")), ("tab", "9", None), ("tab", "last", Some("ctrl+9")), ("tab", "YouTube", None), ("star", "off", None), ("ask", "x", None)] {
            assert_eq!(combo(w, a).as_deref(), k, "{w} {a}");
            for p in k.into_iter().flat_map(|k| k.split('+')) {
                assert!(crate::computer::vk_of(p).is_some(), "{p}");
            }
        }
    }
}

//! Units, money and the clock in other cities, for what is said to MoonAgent with no model:
//! "5 kilometre kaç mil", "100 dolar kaç TL", "Tokyo'da saat kaç". The tables are the ones the
//! launcher's calculator row uses (src/launcher/convert.json), so both convert alike.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::LazyLock;

/// Something an amount is counted in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Thing {
    /// A unit: what it measures ("len", "mass"…), how many base units it is, its symbol.
    Unit(&'static str, f64, &'static str),
    /// "°C", "°F" or "K".
    Temp(&'static str),
    /// A currency's ISO code.
    Money(&'static str),
}

struct Tables {
    /// What each name may mean, the likeliest first: "pound" is money before it is weight.
    things: HashMap<String, Vec<Thing>>,
    zones: HashMap<String, &'static str>,
}

#[derive(Deserialize)]
struct Raw {
    units: Vec<Vec<serde_json::Value>>,
    temp: HashMap<String, String>,
    currencies: HashMap<String, String>,
    zones: HashMap<String, String>,
}

fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let raw: Raw = serde_json::from_str(include_str!("../../src/launcher/convert.json")).unwrap_or_else(|e| panic!("convert.json: {e}"));
    let key = |s: &str| crate::intent::norm(s);
    let mut things: HashMap<String, Vec<Thing>> = HashMap::new();
    for u in &raw.units {
        let (Some(dim), Some(f), Some(sym)) = (u.first().and_then(|v| v.as_str()), u.get(1).and_then(|v| v.as_f64()), u.get(2).and_then(|v| v.as_str())) else { continue };
        let t = Thing::Unit(leak(dim), f, leak(sym));
        for n in u.iter().skip(3).filter_map(|v| v.as_str()) {
            things.entry(key(n)).or_default().push(t);
        }
    }
    for (n, sym) in &raw.temp {
        things.entry(key(n)).or_default().push(Thing::Temp(leak(sym)));
    }
    for (n, code) in &raw.currencies {
        things.entry(key(n)).or_default().insert(0, Thing::Money(leak(code)));
    }
    for v in things.values_mut() {
        v.dedup();
    }
    let zones = raw.zones.iter().map(|(n, z)| (key(n), leak(z))).collect();
    Tables { things, zones }
});

/// Turkish endings a unit's name takes in "100 doları TL'ye çevir", "5 mili kilometreye".
const ENDINGS: &[&str] = &["ya", "ye", "yi", "yu", "a", "e", "i", "u"];

/// What a word may name, folded as intent::norm folds it: "dolar", "doları", "TL'ye",
/// "kilometreye", "km", "euros".
fn meanings(word: &str) -> Vec<Thing> {
    let t = &*TABLES;
    let (stem, ended) = match word.split_once('\'') {
        Some((s, _)) => (s, true),
        None => (word, false),
    };
    let mut out: Vec<Thing> = t.things.get(stem).cloned().unwrap_or_default();
    // an English plural the table lacks ("euros"), or one that names something more ("pounds"
    // is money as well as weight)
    if let Some(one) = stem.strip_suffix('s').filter(|s| s.chars().count() >= 3).and_then(|s| t.things.get(s)) {
        out.extend(one.iter().filter(|x| !out.contains(x)).copied().collect::<Vec<_>>());
    }
    if out.is_empty() && !ended {
        if let Some(x) = ENDINGS.iter().find_map(|e| word.strip_suffix(e).filter(|s| s.chars().count() >= 3).and_then(|s| t.things.get(s))) {
            out.clone_from(x);
        }
    }
    out
}

/// What is said in more than one word, or means more than the tables have for it, and the table's name for it.
const SAID: &[(&str, &str)] = &[
    ("deniz mili", "nmi"), ("nautical mile", "nmi"), ("sivi ons", "floz"), ("fluid ounce", "floz"), ("fl oz", "floz"), ("ounce", "floz"), ("oz", "floz"), ("ons", "floz"), ("yemek kasigi", "tbsp"), ("cay kasigi", "tsp"),
    ("mili", "mi"), ("mili", "ml"), ("mili", "mm"), ("su bardagi", "cup"), ("bardagi", "cup"), ("kilometre saat", "km/h"), ("saatte kilometre", "km/h"), ("kilometer per hour", "km/h"), ("kilometre per hour", "km/h"), ("kilometer an hour", "km/h"), ("mil saat", "mph"), ("saatte mil", "mph"),
    ("mile per hour", "mph"), ("mile an hour", "mph"), ("metre saniye", "m/s"), ("saniyede metre", "m/s"), ("meter per second", "m/s"), ("metre per second", "m/s"), ("foot per second", "ft/s"),
    ("metre kare", "m2"), ("square meter", "m2"), ("square metre", "m2"), ("kilometre kare", "km2"), ("square kilometer", "km2"), ("square kilometre", "km2"), ("santimetre kare", "cm2"), ("santim kare", "cm2"),
    ("square centimeter", "cm2"), ("square centimetre", "cm2"), ("square foot", "ft2"), ("fit kare", "ft2"), ("square inch", "in2"), ("inc kare", "in2"), ("square yard", "yd2"), ("yarda kare", "yd2"), ("square mile", "mi2"), ("mil kare", "mi2"),
    ("metre kup", "m3"), ("cubic meter", "m3"), ("cubic metre", "m3"), ("santimetre kup", "cm3"), ("cubic centimeter", "cm3"), ("cubic centimetre", "cm3"), ("kilovat saat", "kwh"), ("kilowatt hour", "kwh"), ("beygir gucu", "hp"),
    ("derece fahrenhayt", "f"), ("derece fahrenheit", "f"), ("fahrenhayt derece", "f"), ("fahrenheit derece", "f"), ("degree fahrenheit", "f"), ("degree f", "f"), ("degree", "f"), ("derece santigrat", "c"), ("santigrat derece", "c"), ("derece celsius", "c"),
    ("degree celsius", "c"), ("degree centigrade", "c"), ("degree c", "c"), ("derece kelvin", "k"), ("degree kelvin", "k"), ("us dollar", "usd"), ("american dollar", "usd"), ("amerikan dolari", "usd"), ("abd dolari", "usd"), ("canadian dollar", "cad"),
    ("kanada dolari", "cad"), ("australian dollar", "aud"), ("avustralya dolari", "aud"), ("new zealand dollar", "nzd"), ("yeni zelanda dolari", "nzd"), ("singapore dollar", "sgd"), ("singapur dolari", "sgd"), ("hong kong dollar", "hkd"),
    ("hong kong dolari", "hkd"), ("turk lirasi", "try"), ("turkish lira", "try"), ("british pound", "gbp"), ("pound sterling", "gbp"), ("ingiliz sterlini", "gbp"), ("ingiliz poundu", "gbp"), ("swiss franc", "chf"), ("isvicre frangi", "chf"),
    ("japanese yen", "jpy"), ("japon yeni", "jpy"), ("chinese yuan", "cny"), ("cin yuani", "cny"), ("swedish krona", "sek"), ("isvec kronu", "sek"), ("isvec kronasi", "sek"), ("norwegian krone", "nok"), ("norvec kronu", "nok"), ("danish krone", "dkk"),
    ("danimarka kronu", "dkk"), ("polish zloty", "pln"), ("polonya zlotisi", "pln"), ("russian ruble", "rub"), ("rus rublesi", "rub"), ("indian rupee", "inr"), ("hint rupisi", "inr"), ("south korean won", "krw"), ("korean won", "krw"), ("kore wonu", "krw"),
    ("guney kore wonu", "krw"), ("brazilian real", "brl"), ("brezilya reali", "brl"), ("mexican peso", "mxn"), ("meksika pesosu", "mxn"), ("saudi riyal", "sar"), ("suudi riyali", "sar"), ("suudi arabistan riyali", "sar"), ("emirates dirham", "aed"),
    ("uae dirham", "aed"), ("bae dirhemi", "aed"), ("dubai dirhemi", "aed"), ("czech koruna", "czk"), ("cek korunasi", "czk"), ("macar forinti", "huf"), ("hungarian forint", "huf"), ("romanian leu", "ron"), ("rumen leyi", "ron"), ("bulgarian lev", "bgn"),
    ("bulgar levasi", "bgn"), ("south african rand", "zar"), ("israeli shekel", "ils"), ("israil sekeli", "ils"), ("azerbaycan manati", "azn"), ("azerbaijani manat", "azn"), ("gurcu larisi", "gel"), ("georgian lari", "gel"), ("ukrayna grivnasi", "uah"), ("ukrainian hryvnia", "uah"),
];
/// Words around a unit that say nothing of which one.
const AROUND: &[&str] = &[
    "kac", "ne", "kadar", "olarak", "cinsinden", "cinsine", "birimine", "birimi", "birim", "biriminden", "gibi", "bir", "tane", "bu", "su", "how", "many", "much", "to", "into", "in", "is", "are", "the", "a", "an", "of", "worth", "please",
];
const CASES: &[&str] = &[
    "yi", "yu", "ya", "ye", "i", "u", "a", "e", "in", "un", "nin", "nun", "si", "su", "ni", "nu", "na", "ne", "da", "de", "ta", "te", "dan", "den", "tan", "ten", "lik", "luk", "lar", "ler", "la", "le", "yla", "yle", "s", "es", "dir", "tir",
];

/// What a unit or a currency said in a sentence may mean, with whatever stands around it or is put on its end: "TL'ye",
/// "square meters", "Amerikan dolarının", "santim olarak". The likeliest first.
pub fn said(words: &str) -> Vec<Thing> {
    let clean = crate::intent::norm(words).replace(['’', '‘', '`'], "'");
    let w: Vec<&str> = clean.split(|c: char| c.is_whitespace() || c == ',' || c == '-').map(|w| w.trim_matches(['.', '!', '?', ':', ';', '(', ')', '"'])).filter(|w| !w.is_empty()).collect();
    let mut w = w.as_slice();
    // (never down to nothing: "in" alone is the inch)
    // ("su bardağı" is a glass of water, "şu bardak" that glass: folded they look the same)
    while w.len() > 1 && AROUND.contains(&w[0]) && !(w[0] == "su" && w[1].starts_with("bardag")) {
        w = &w[1..];
    }
    while w.len() > 1 && AROUND.contains(&w[w.len() - 1]) {
        w = &w[..w.len() - 1];
    }
    // the last word has the ending; the first may only describe it ("dijital megabayt")
    for from in 0..w.len().min(3) {
        let Some((last, head)) = w[from..].split_last() else { break };
        let head: String = head.iter().flat_map(|h| [h.split('\'').next().unwrap_or(h), " "]).collect();
        let found = |last: &str| -> Vec<Thing> {
            let name = format!("{head}{last}");
            let mut out = TABLES.things.get(&name).or_else(|| TABLES.things.get(&name.replace(' ', ""))).cloned().unwrap_or_default();
            // ("miles per hour" as "mile per hour")
            let one = head.split(' ').map(|h| h.strip_suffix('s').filter(|x| x.len() > 2).unwrap_or(h)).collect::<Vec<_>>().join(" ") + last;
            for (_, to) in SAID.iter().filter(|(n, _)| *n == name || *n == one) {
                out.extend(TABLES.things.get(*to).into_iter().flatten().filter(|t| !out.contains(t)).copied().collect::<Vec<_>>());
            }
            out
        };
        // endings come off one by one: "dolar-lar-ın", "metre-lik"
        let mut stems = vec![last.split('\'').next().unwrap_or(last).to_string()];
        let mut out: Vec<Thing> = vec![];
        for _ in 0..4 {
            for s in &stems {
                let more = found(s);
                out.extend(more.into_iter().filter(|t| !out.contains(t)).collect::<Vec<_>>());
            }
            if !out.is_empty() {
                // ("pounds" is money and weight, whichever of the two forms the tables have)
                if let Some(one) = last.strip_suffix('s').filter(|s| s.len() > 2) {
                    out.extend(found(one).into_iter().filter(|t| !out.contains(t)).collect::<Vec<_>>());
                }
                return out;
            }
            stems = stems.iter().flat_map(|s| CASES.iter().filter_map(move |e| s.strip_suffix(e)).filter(|s| s.chars().count() >= 3 || ["tl", "km", "cm", "mm", "kg", "gr", "lt", "ml", "gb", "mb", "kb", "tb", "dk", "sn", "sa", "ay", "hp"].contains(s))).map(|s| match s.strip_suffix("ng") {
                // "frank" is softened: "frangı"
                Some(x) => format!("{x}nk"),
                None => s.to_string(),
            }).collect();
            stems.sort_by_key(|s| std::cmp::Reverse(s.len()));
            stems.dedup();
        }
    }
    vec![]
}

/// So much of something, as it was said: "5 feet 11 inches" is one amount of two pieces.
#[derive(Debug, Clone, PartialEq)]
pub struct Amount {
    pub v: f64,
    pub thing: Thing,
    pub pieces: Vec<(f64, Thing)>,
}

/// The number that `words` are, all of them: "yirmi beş bin", "two and a half", "1.500". `tr`: read the Turkish way first.
fn number(words: &[&str], tr: bool) -> Option<f64> {
    match words {
        ["yarim" | "half"] | ["half", "a" | "an"] | ["a", "half"] => return Some(0.5),
        ["ceyrek" | "quarter"] | ["a", "quarter"] | ["quarter" , "of", "a" | "an"] | ["a", "quarter", "of", "a" | "an"] => return Some(0.25),
        ["bir" | "a" | "an" | "one"] => return Some(1.0),
        [one] => {
            // "1.500" is a thousand and more in Turkish, "1,500" in English; "1.500.000" in either
            let g: Vec<&str> = one.split([',', '.']).collect();
            let marked = g.len() > 2 || one.contains(if tr { '.' } else { ',' });
            if marked && g.len() > 1 && g[0] != "0" && (1..=3).contains(&g[0].len()) && g.iter().all(|x| x.chars().all(|c| c.is_ascii_digit())) && g[1..].iter().all(|x| x.len() == 3) {
                return g.concat().parse().ok();
            }
        }
        _ => {}
    }
    // "2 bin 500", "3 million 200 thousand": figures among the words
    let mixed = || {
        let (mut all, mut now) = (0.0, 0.0);
        for w in words {
            let v = w.parse::<f64>().ok().or_else(|| crate::intent::num_word(w)).or(match *w {
                "bin" | "thousand" => Some(1e3),
                "milyon" | "million" => Some(1e6),
                "milyar" | "billion" => Some(1e9),
                "trilyon" | "trillion" => Some(1e12),
                _ => None,
            })?;
            match v {
                100.0 | 1e3 | 1e6 | 1e9 | 1e12 if w.starts_with(char::is_alphabetic) => {
                    now = if now == 0.0 { v } else { now * v };
                    if v >= 1e3 {
                        all += now;
                        now = 0.0;
                    }
                }
                // ("5 11" is no number)
                _ if now != 0.0 && (now % 10.0 != 0.0 || v >= 10.0 && now % 100.0 != 0.0) => return None,
                _ => now += v,
            }
        }
        Some(all + now)
    };
    if words.len() > 1 && words.iter().any(|w| w.chars().all(|c| c.is_ascii_digit())) {
        if let Some(n) = mixed() {
            return Some(n);
        }
    }
    for way in if tr { [" artı 0", " plus 0"] } else { [" plus 0", " artı 0"] } {
        let s: Vec<char> = format!("{}{way}", words.join(" ")).chars().collect();
        if let Some(r) = moonluna::sum::find(&s).filter(|r| r.from == 0 && r.to == s.len() && r.value.is_finite()) {
            return Some(r.value);
        }
    }
    None
}

/// A number that is said and nothing else: "yirmi beş", "25", "a dozen".
pub fn count(words: &str, tr: bool) -> Option<f64> {
    let low = crate::intent::norm(words).replace('’', "'");
    // ("5'ten 90'a kadar": a number's ending is no part of it)
    let w: Vec<&str> = low.split_whitespace().map(|w| if w.starts_with(|c: char| c.is_ascii_digit()) { w.split('\'').next().unwrap_or(w) } else { w }).map(|w| w.trim_end_matches(['.', ',', '?'])).filter(|w| !w.is_empty()).collect();
    number(&w, tr)
}

/// How much of what is said: "6 fitin", "$100", "bin euro'yu", "5 foot 11", "dolar" (one of it). Every way it may be meant, the
/// likeliest first; none when it names nothing that can be counted.
pub fn amounts(words: &str, tr: bool) -> Vec<Amount> {
    // figures stand apart from what they count: "100km", "$100", "5'11"
    let mut apart = String::new();
    let c: Vec<char> = words.replace(['’', '‘', '′'], "'").chars().collect();
    let mut sign = None;
    for (i, &x) in c.iter().enumerate() {
        let (before, after) = (i.checked_sub(1).map(|i| c[i]), c.get(i + 1).copied());
        let digit = |c: Option<char>| c.is_some_and(|c| c.is_ascii_digit());
        if matches!(x, '$' | '€' | '£' | '₺' | '¥') {
            if digit(before) || (before == Some(' ') && i >= 2 && c[i - 2].is_ascii_digit()) { apart.extend([' ', x, ' ']) } else { sign = Some(x) }
            continue;
        }
        if x == '\'' && digit(before) && digit(after) {
            apart.push_str(" ft ");
            continue;
        }
        if x.is_ascii_digit() && before.is_some_and(|b| b.is_alphabetic()) {
            apart.push(' ');
        }
        apart.push(x);
        if x.is_ascii_digit() && after.is_some_and(|a| a.is_alphabetic() || a == '°') {
            apart.push(' ');
        }
        if x.is_ascii_digit() && !after.is_some_and(|a| a.is_ascii_digit() || a == '.' || a == ',') {
            if let Some(s) = sign.take() {
                apart.extend([' ', s, ' ']);
            }
        }
    }
    let low = crate::intent::norm(&apart);
    let w: Vec<&str> = low.split_whitespace().map(|w| w.trim_matches(['!', '?', ':', ';', '"', '(', ')']).trim_end_matches(['.', ','])).filter(|w| !w.is_empty()).collect();
    // "saatte 100 kilometre" counts kilometres an hour
    let mut w = w;
    if w.len() > 2 && matches!(w[0], "saatte" | "saniyede") {
        if let Some(j) = (2..w.len()).rev().find(|&j| said(w[j - 1]).is_empty() && number(&w[1..j], tr).is_some()) {
            w[..j].rotate_left(1);
        }
    }
    // the longest number at `i`, and where it ends
    // (the sum engine takes "yüz dolar" whole, and what is counted must stay)
    let count = |i: usize| (i + 1..=w.len().min(i + 8)).rev().filter(|&j| j == i + 1 || said(w[j - 1]).is_empty()).find_map(|j| number(&w[i..j], tr).map(|n| (n, j)));
    let thing = |i: usize| (i + 1..=w.len().min(i + 4)).rev().find_map(|j| {
        // nothing around it counts here, and no number inside
        let fits = !AROUND.contains(&w[j - 1]) && (i..j).all(|k| k == i || !w[k].starts_with(|c: char| c.is_ascii_digit()));
        Some(said(&w[i..j].join(" "))).filter(|t| fits && !t.is_empty()).map(|t| (t, j))
    });
    let mut i = 0;
    while i < w.len() && count(i).is_none() && thing(i).is_none() {
        i += 1;
    }
    let (mut first, mut at) = match count(i) {
        // ("a ton", but not the "a" of something else)
        Some((n, j)) => (n, j),
        None => (1.0, i),
    };
    // "half of a mile", "bir tane mil"
    while at < w.len() && matches!(w[at], "of" | "a" | "an" | "the" | "tane" | "adet") {
        at += 1;
    }
    let Some((all, mut at)) = thing(at) else { return vec![] };
    let mut more: Vec<(f64, Option<Vec<Thing>>)> = vec![];
    while at < w.len() {
        let from = if matches!(w[at], "and" | "ve") { at + 1 } else { at };
        let Some((n, j)) = count(from) else { break };
        match thing(j) {
            Some((t, k)) => {
                more.push((n, Some(t)));
                at = k;
            }
            // "5 foot 11", "1 metre 80"
            // "a mile and a half"
            None if j == w.len() && n == 0.5 => {
                first += n;
                break;
            }
            None if j == w.len() && more.is_empty() => {
                more.push((n, None));
                at = j;
            }
            None => break,
        }
    }
    all.into_iter()
        .filter_map(|t| {
            let mut pieces = vec![(first, t)];
            for (n, next) in &more {
                let small = match (next, t) {
                    (Some(l), _) => l.iter().copied().find(|x| convertible(*x, t))?,
                    (None, Thing::Unit(_, _, "ft")) => find("inch")?,
                    (None, Thing::Unit(_, _, "m")) => find("cm")?,
                    _ => return None,
                };
                pieces.push((*n, small));
            }
            // (only what is counted in steps of one another adds up)
            if pieces.len() > 1 && !matches!(t, Thing::Unit(..)) {
                return None;
            }
            let v = pieces.iter().map(|(n, x)| match (x, t) {
                (Thing::Unit(_, a, _), Thing::Unit(_, b, _)) if *x != t => n * a / b,
                _ => *n,
            }).sum();
            Some(Amount { v, thing: t, pieces })
        })
        .collect()
}

/// What something is asked in when nothing is said of it: miles for kilometres, the money of the user's own country for any other.
pub fn usual(t: Thing, v: f64) -> Option<Thing> {
    let to = match t {
        Thing::Money(code) => {
            let home = home_money()?;
            return if home != t { Some(home) } else { find(if code == "USD" { "eur" } else { "usd" }) };
        }
        Thing::Temp("°C") => "f",
        Thing::Temp(_) => "c",
        Thing::Unit(_, _, sym) => match sym {
            "mm" => "in",
            "cm" if v >= 100.0 => "ft",
            "cm" => "in",
            "in" | "ft" if v * if sym == "in" { 2.54 } else { 30.48 } < 300.0 => "cm",
            "in" | "ft" | "yd" => "m",
            "m" => "ft",
            "km" => "mi",
            "mi" | "nmi" => "km",
            "mg" => "g",
            "g" => "ounce",
            "oz" => "g",
            "kg" => "lbs",
            "t" | "lb" | "st" => "kg",
            "ml" | "cl" | "dl" => "floz",
            "floz" | "cup" | "tbsp" | "tsp" => "ml",
            "l" => "gal",
            "gal" | "qt" | "pt" | "m³" => "l",
            "B" => "kb",
            "KB" => "mb",
            "MB" if v >= 1000.0 => "gb",
            "MB" => "kb",
            "GB" if v >= 1000.0 => "tb",
            "GB" => "mb",
            "TB" | "TiB" | "GiB" => "gb",
            "PB" => "tb",
            "KiB" => "kb",
            "MiB" | "Mbit" | "Gbit" => "mb",
            "bit" => "byte",
            "ms" => "s",
            "s" => "min",
            "min" if v >= 60.0 => "h",
            "min" => "s",
            "h" if v >= 48.0 => "day",
            "h" => "min",
            "d" if v >= 14.0 => "week",
            "d" => "h",
            "wk" | "mo" => "day",
            "yr" => "month",
            "century" => "year",
            "m/s" | "mph" | "kn" | "ft/s" => "km/h",
            "km/h" => "mph",
            "m²" => "ft2",
            "ft²" | "yd²" | "dönüm" | "ac" => "m2",
            "cm²" => "in2",
            "in²" => "cm2",
            "km²" => "mi2",
            "mi²" => "km2",
            "ha" => "dönüm",
            "J" | "kcal" => "kj",
            "kJ" => "kcal",
            "kWh" => "kcal",
            "W" => "hp",
            "kW" => "hp",
            "hp" => "kw",
            "Pa" | "psi" | "atm" => "bar",
            "bar" => "psi",
            _ => return None,
        },
    };
    find(&crate::intent::norm(to))
}

/// The likeliest thing a word names.
pub fn find(word: &str) -> Option<Thing> {
    meanings(word).first().copied()
}

/// What two words name when an amount in the first is asked for in the second: "5 pound kaç
/// kilo" is weight, "5 pound kaç lira" is money.
pub fn pair(a: &str, b: &str) -> Option<(Thing, Thing)> {
    let bs = meanings(b);
    meanings(a).into_iter().find_map(|x| bs.iter().find(|y| convertible(x, **y)).map(|y| (x, *y)))
}

/// Whether an amount in `a` can be said in `b`: length in length, money in money, and not in
/// itself.
pub fn convertible(a: Thing, b: Thing) -> bool {
    match (a, b) {
        (Thing::Unit(da, _, sa), Thing::Unit(db, _, sb)) => da == db && sa != sb,
        (Thing::Temp(x), Thing::Temp(y)) | (Thing::Money(x), Thing::Money(y)) => x != y,
        _ => false,
    }
}

/// The money the PC's region uses ("TRY" in Türkiye), for "dolar ne kadar".
pub fn home_money() -> Option<Thing> {
    let code = windows::Globalization::GeographicRegion::new()
        .and_then(|r| r.CurrenciesInUse())
        .and_then(|c| c.GetAt(0))
        .map(|c| c.to_string())
        .unwrap_or_else(|_| if crate::tools::tr() { "TRY".into() } else { "USD".into() });
    TABLES.things.values().flatten().find(|t| matches!(t, Thing::Money(c) if *c == code)).copied()
}

/// `v` in `a` said in `b`. For money also how old the rates are, in days, when they could not
/// be fetched again.
pub fn value(v: f64, a: Thing, b: Thing) -> Result<(f64, Option<u64>), String> {
    match (a, b) {
        (Thing::Unit(_, fa, _), Thing::Unit(_, fb, _)) => Ok((v * fa / fb, None)),
        (Thing::Temp(x), Thing::Temp(y)) => Ok((from_kelvin(to_kelvin(v, x), y), None)),
        (Thing::Money(x), Thing::Money(y)) => {
            let r = rates()?;
            let out = money(v, x, y, &r.rates).ok_or_else(|| crate::tools::t("Bu para biriminin kuru bulunamadı.", "There's no rate for that currency."))?;
            let days = crate::notes::now().saturating_sub(r.at) / 86_400_000;
            Ok((out, (r.stale && days >= 1).then_some(days)))
        }
        _ => Err(crate::tools::t("Bunlar birbirine çevrilmez.", "Those can't be converted into each other.")),
    }
}

fn to_kelvin(v: f64, u: &str) -> f64 {
    match u {
        "°C" => v + 273.15,
        "°F" => (v - 32.0) * 5.0 / 9.0 + 273.15,
        _ => v,
    }
}

fn from_kelvin(v: f64, u: &str) -> f64 {
    match u {
        "°C" => v - 273.15,
        "°F" => (v - 273.15) * 9.0 / 5.0 + 32.0,
        _ => v,
    }
}

/// `v` of currency `a` in `b`, with rates against one base.
fn money(v: f64, a: &str, b: &str, rates: &HashMap<String, f64>) -> Option<f64> {
    let (ra, rb) = (rates.get(a).filter(|r| **r > 0.0)?, rates.get(b).filter(|r| **r > 0.0)?);
    Some(v / ra * rb)
}

#[derive(Serialize, Deserialize, Default)]
struct Rates {
    /// When they were fetched, unix ms.
    at: u64,
    rates: HashMap<String, f64>,
    /// Kept from an earlier day because no source answered this time.
    #[serde(skip)]
    stale: bool,
}

const DAY_MS: u64 = 86_400_000;

/// Rates against the euro, fetched at most once a day: the ECB's reference rates, the rest
/// (the dirham, the riyal, the hryvnia…) from a second free source that needs no key, as the
/// launcher does. Without a connection an older copy is used.
fn rates() -> Result<Rates, String> {
    let file = crate::store::dir().join("rates.json");
    let saved: Option<Rates> = crate::store::read(&file);
    if let Some(r) = saved.as_ref().filter(|r| crate::notes::now().saturating_sub(r.at) < DAY_MS) {
        return Ok(Rates { at: r.at, rates: r.rates.clone(), stale: false });
    }
    let mut got: HashMap<String, f64> = HashMap::new();
    for (url, key) in [("https://api.frankfurter.dev/v1/latest?base=EUR", "rates"), ("https://open.er-api.com/v6/latest/EUR", "rates")] {
        let Ok(j) = crate::tools::get_json(url) else { continue };
        for (k, v) in j[key].as_object().into_iter().flatten() {
            if let Some(x) = v.as_f64().filter(|x| *x > 0.0) {
                got.entry(k.clone()).or_insert(x);
            }
        }
    }
    if got.len() > 5 {
        got.insert("EUR".into(), 1.0);
        let r = Rates { at: crate::notes::now(), rates: got, stale: false };
        let _ = crate::store::write(&file, &serde_json::to_vec(&r).unwrap_or_default());
        return Ok(r);
    }
    saved.map(|r| Rates { stale: true, ..r }).ok_or_else(|| crate::tools::t("Kurlar alınamadı; internet bağlantısını kontrol et.", "Couldn't get the exchange rates; check the internet connection."))
}

/// An amount of one money in another, by the day's rates. None when they are not to be had.
pub fn change(amount: f64, from: &str, to: &str) -> Option<f64> {
    if from == to || amount == 0.0 {
        return Some(amount);
    }
    let r = rates().ok()?;
    Some(amount / r.rates.get(from)? * r.rates.get(to)?)
}

/// A thing as it is said after an amount: "kilometre", "kilometres", "dolar", "dollars".
/// Turkish has one form after any number.
pub fn name(t: Thing, many: bool, tr: bool) -> String {
    let (a, one, more) = match t {
        Thing::Unit(_, _, sym) => unit_name(sym),
        Thing::Temp(sym) => match sym {
            "°C" => ("derece", "degree Celsius", "degrees Celsius"),
            "°F" => ("fahrenheit", "degree Fahrenheit", "degrees Fahrenheit"),
            _ => ("kelvin", "kelvin", "kelvins"),
        },
        Thing::Money(code) => money_name(code),
    };
    let s = if tr {
        a
    } else if many {
        more
    } else {
        one
    };
    if s.is_empty() {
        match t {
            Thing::Unit(_, _, x) | Thing::Temp(x) | Thing::Money(x) => x.to_string(),
        }
    } else {
        s.to_string()
    }
}

fn unit_name(sym: &str) -> (&'static str, &'static str, &'static str) {
    match sym {
        "mm" => ("milimetre", "millimetre", "millimetres"),
        "cm" => ("santimetre", "centimetre", "centimetres"),
        "m" => ("metre", "metre", "metres"),
        "km" => ("kilometre", "kilometre", "kilometres"),
        "in" => ("inç", "inch", "inches"),
        "ft" => ("fit", "foot", "feet"),
        "yd" => ("yarda", "yard", "yards"),
        "mi" => ("mil", "mile", "miles"),
        "nmi" => ("deniz mili", "nautical mile", "nautical miles"),
        "mg" => ("miligram", "milligram", "milligrams"),
        "g" => ("gram", "gram", "grams"),
        "kg" => ("kilogram", "kilogram", "kilograms"),
        "t" => ("ton", "tonne", "tonnes"),
        "lb" => ("libre", "pound", "pounds"),
        "oz" => ("ons", "ounce", "ounces"),
        "st" => ("stone", "stone", "stone"),
        "ml" => ("mililitre", "millilitre", "millilitres"),
        "cl" => ("santilitre", "centilitre", "centilitres"),
        "l" => ("litre", "litre", "litres"),
        "gal" => ("galon", "gallon", "gallons"),
        "qt" => ("quart", "quart", "quarts"),
        "pt" => ("pint", "pint", "pints"),
        "cup" => ("bardak", "cup", "cups"),
        "floz" => ("sıvı ons", "fluid ounce", "fluid ounces"),
        "tbsp" => ("yemek kaşığı", "tablespoon", "tablespoons"),
        "tsp" => ("çay kaşığı", "teaspoon", "teaspoons"),
        "B" => ("bayt", "byte", "bytes"),
        "KB" => ("kilobayt", "kilobyte", "kilobytes"),
        "MB" => ("megabayt", "megabyte", "megabytes"),
        "GB" => ("gigabayt", "gigabyte", "gigabytes"),
        "TB" => ("terabayt", "terabyte", "terabytes"),
        "KiB" => ("kibibayt", "kibibyte", "kibibytes"),
        "MiB" => ("mebibayt", "mebibyte", "mebibytes"),
        "GiB" => ("gibibayt", "gibibyte", "gibibytes"),
        "TiB" => ("tebibayt", "tebibyte", "tebibytes"),
        "ms" => ("milisaniye", "millisecond", "milliseconds"),
        "s" => ("saniye", "second", "seconds"),
        "min" => ("dakika", "minute", "minutes"),
        "h" => ("saat", "hour", "hours"),
        "d" => ("gün", "day", "days"),
        "wk" => ("hafta", "week", "weeks"),
        "yr" => ("yıl", "year", "years"),
        "m/s" => ("metre/saniye", "metre per second", "metres per second"),
        "km/h" => ("kilometre/saat", "kilometre per hour", "kilometres per hour"),
        "mph" => ("mil/saat", "mile per hour", "miles per hour"),
        "kn" => ("knot", "knot", "knots"),
        "m²" => ("metrekare", "square metre", "square metres"),
        "km²" => ("kilometrekare", "square kilometre", "square kilometres"),
        "ha" => ("hektar", "hectare", "hectares"),
        "dönüm" => ("dönüm", "dönüm", "dönüm"),
        "ac" => ("akre", "acre", "acres"),
        "ft²" => ("fitkare", "square foot", "square feet"),
        "cm²" => ("santimetrekare", "square centimetre", "square centimetres"),
        "in²" => ("inçkare", "square inch", "square inches"),
        "yd²" => ("yardakare", "square yard", "square yards"),
        "mi²" => ("milkare", "square mile", "square miles"),
        "dl" => ("desilitre", "decilitre", "decilitres"),
        "m³" => ("metreküp", "cubic metre", "cubic metres"),
        "bit" => ("bit", "bit", "bits"),
        "Mbit" => ("megabit", "megabit", "megabits"),
        "Gbit" => ("gigabit", "gigabit", "gigabits"),
        "PB" => ("petabayt", "petabyte", "petabytes"),
        "mo" => ("ay", "month", "months"),
        "century" => ("yüzyıl", "century", "centuries"),
        "ft/s" => ("fit/saniye", "foot per second", "feet per second"),
        "J" => ("jul", "joule", "joules"),
        "kJ" => ("kilojul", "kilojoule", "kilojoules"),
        "kcal" => ("kalori", "calorie", "calories"),
        "kWh" => ("kilovatsaat", "kilowatt hour", "kilowatt hours"),
        "W" => ("vat", "watt", "watts"),
        "kW" => ("kilovat", "kilowatt", "kilowatts"),
        "hp" => ("beygir", "horsepower", "horsepower"),
        "Pa" => ("paskal", "pascal", "pascals"),
        "bar" => ("bar", "bar", "bars"),
        "psi" => ("psi", "psi", "psi"),
        "atm" => ("atmosfer", "atmosphere", "atmospheres"),
        _ => ("", "", ""),
    }
}

/// "120 lira", "1 US dollar", "12.50 euros".
pub fn money_said(v: f64, code: &str, tr: bool) -> String {
    let (a, one, many) = money_name(code);
    let n = crate::intent::money_said((v * 100.0).round() / 100.0, tr);
    match (a.is_empty(), tr) {
        (true, _) => format!("{n} {code}"),
        (_, true) => format!("{n} {a}"),
        _ => format!("{n} {}", if v == 1.0 { one } else { many }),
    }
}

fn money_name(code: &str) -> (&'static str, &'static str, &'static str) {
    match code {
        "USD" => ("dolar", "US dollar", "US dollars"),
        "EUR" => ("euro", "euro", "euros"),
        "TRY" => ("lira", "Turkish lira", "Turkish lira"),
        "GBP" => ("sterlin", "pound", "pounds"),
        "JPY" => ("yen", "yen", "yen"),
        "CHF" => ("İsviçre frangı", "Swiss franc", "Swiss francs"),
        "CAD" => ("Kanada doları", "Canadian dollar", "Canadian dollars"),
        "AUD" => ("Avustralya doları", "Australian dollar", "Australian dollars"),
        "CNY" => ("yuan", "yuan", "yuan"),
        "SEK" => ("İsveç kronu", "Swedish krona", "Swedish kronor"),
        "NOK" => ("Norveç kronu", "Norwegian krone", "Norwegian kroner"),
        "DKK" => ("Danimarka kronu", "Danish krone", "Danish kroner"),
        "PLN" => ("zloti", "zloty", "zloty"),
        "RUB" => ("ruble", "rouble", "roubles"),
        "INR" => ("rupi", "rupee", "rupees"),
        "KRW" => ("won", "won", "won"),
        "BRL" => ("real", "real", "reais"),
        "MXN" => ("Meksika pesosu", "Mexican peso", "Mexican pesos"),
        "AED" => ("dirhem", "dirham", "dirhams"),
        "SAR" => ("riyal", "riyal", "riyals"),
        "CZK" => ("Çek korunası", "Czech koruna", "Czech korunas"),
        "HUF" => ("forint", "forint", "forints"),
        "RON" => ("ley", "leu", "lei"),
        "BGN" => ("leva", "lev", "leva"),
        "NZD" => ("Yeni Zelanda doları", "New Zealand dollar", "New Zealand dollars"),
        "SGD" => ("Singapur doları", "Singapore dollar", "Singapore dollars"),
        "HKD" => ("Hong Kong doları", "Hong Kong dollar", "Hong Kong dollars"),
        "ZAR" => ("rand", "rand", "rand"),
        "ILS" => ("şekel", "shekel", "shekels"),
        "AZN" => ("manat", "manat", "manat"),
        "GEL" => ("lari", "lari", "lari"),
        "UAH" => ("grivna", "hryvnia", "hryvnias"),
        _ => ("", "", ""),
    }
}

/// The time zone of a city as it is said, folded: "tokyo", "new york", "londra".
pub fn zone(city: &str) -> Option<&'static str> {
    TABLES.zones.get(city).copied()
}

/// The wall clock in a time zone now: year, month, day, hour, minute.
pub fn wall_in(zone: &str) -> Option<(i64, u32, u32, u32, u32)> {
    use windows::core::HSTRING;
    let c = windows::Globalization::Calendar::new().ok()?;
    c.ChangeTimeZone(&HSTRING::from(zone)).ok()?;
    c.ChangeClock(&HSTRING::from("24HourClock")).ok()?;
    Some((c.Year().ok()? as i64, c.Month().ok()? as u32, c.Day().ok()? as u32, c.Hour().ok()? as u32, c.Minute().ok()? as u32))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_found_with_their_turkish_endings() {
        assert_eq!(find("dolar"), Some(Thing::Money("USD")));
        assert_eq!(find("dolari"), Some(Thing::Money("USD")));
        assert_eq!(find("tl'ye"), Some(Thing::Money("TRY")));
        assert_eq!(find("liraya"), Some(Thing::Money("TRY")));
        assert_eq!(find("euroyu"), Some(Thing::Money("EUR")));
        assert!(matches!(find("kilometreye"), Some(Thing::Unit("len", _, "km"))));
        assert!(matches!(find("mili"), Some(Thing::Unit("len", _, "mi"))));
        assert_eq!(find("fahrenheit"), Some(Thing::Temp("°F")));
        // an ending after an apostrophe is not cut again, and a short stem is no name
        assert_eq!(find("mi'ye"), find("mi"));
        assert_eq!(find("ne"), None);
        assert_eq!(find("hava"), None);
    }

    #[test]
    fn a_name_two_things_share_is_read_by_the_other_one() {
        assert_eq!(find("pound"), Some(Thing::Money("GBP")));
        assert!(matches!(pair("pound", "kg"), Some((Thing::Unit("mass", _, "lb"), Thing::Unit("mass", _, "kg")))));
        assert_eq!(pair("pound", "lira"), Some((Thing::Money("GBP"), Thing::Money("TRY"))));
        assert_eq!(pair("km", "lira"), None);
        assert_eq!(pair("pounds", "euros"), Some((Thing::Money("GBP"), Thing::Money("EUR"))));
        assert!(matches!(pair("pounds", "kg"), Some((Thing::Unit("mass", _, "lb"), _))));
    }

    #[test]
    fn only_like_things_are_converted() {
        let (km, mi, kg) = (find("km").unwrap(), find("mil").unwrap(), find("kg").unwrap());
        assert!(convertible(km, mi));
        assert!(!convertible(km, kg));
        assert!(!convertible(km, km));
        assert!(!convertible(find("dolar").unwrap(), km));
    }

    #[test]
    fn units_and_temperatures_are_worked_out_here() {
        let (v, age) = value(5.0, find("km").unwrap(), find("mil").unwrap()).unwrap();
        assert!((v - 3.106_855).abs() < 1e-5, "{v}");
        assert_eq!(age, None);
        let (f, _) = value(100.0, find("fahrenheit").unwrap(), find("celsius").unwrap()).unwrap();
        assert!((f - 37.777_78).abs() < 1e-4, "{f}");
        let (h, _) = value(2.0, find("saat").unwrap(), find("dakika").unwrap()).unwrap();
        assert_eq!(h, 120.0);
    }

    #[test]
    fn money_is_worked_out_through_the_euro() {
        let rates: HashMap<String, f64> = [("EUR".to_string(), 1.0), ("USD".to_string(), 1.25), ("TRY".to_string(), 50.0)].into();
        assert_eq!(money(100.0, "USD", "TRY", &rates), Some(4000.0));
        assert_eq!(money(10.0, "EUR", "USD", &rates), Some(12.5));
        assert_eq!(money(1.0, "USD", "JPY", &rates), None);
    }

    #[test]
    fn every_unit_and_currency_has_a_name_to_say() {
        let raw: Raw = serde_json::from_str(include_str!("../../src/launcher/convert.json")).unwrap();
        let mut missing = Vec::new();
        for u in &raw.units {
            let sym = u[2].as_str().unwrap();
            if unit_name(sym).0.is_empty() {
                missing.push(sym.to_string());
            }
        }
        for code in raw.currencies.values() {
            if money_name(code).0.is_empty() {
                missing.push(code.clone());
            }
        }
        assert!(missing.is_empty(), "nothing to say for {missing:?}");
        assert_eq!(name(find("km").unwrap(), true, false), "kilometres");
        assert_eq!(name(find("km").unwrap(), false, false), "kilometre");
        assert_eq!(name(find("km").unwrap(), true, true), "kilometre");
        assert_eq!(name(find("dolar").unwrap(), true, false), "US dollars");
    }

    #[test]
    fn cities_are_found_by_their_names() {
        assert_eq!(zone("tokyo"), Some("Asia/Tokyo"));
        assert_eq!(zone("new york"), Some("America/New_York"));
        assert_eq!(zone("londra"), Some("Europe/London"));
        assert_eq!(zone("baku"), Some("Asia/Baku"));
        assert_eq!(zone("mars"), None);
    }
}

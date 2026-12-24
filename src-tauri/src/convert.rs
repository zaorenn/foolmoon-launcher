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
        _ => ("", "", ""),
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

use super::*;
use crate::convert::{amounts, find, said, usual};

fn job(id: &str, parts: &[(&str, &str)]) -> Job {
    Job { id: id.into(), parts: parts.iter().map(|(a, b)| (a.to_string(), crate::mind::Part::Said(b.to_string()))).collect() }
}
fn planned(id: &str, parts: &[(&str, &str)], whole: &str) -> Plan {
    plan(&job(id, parts), whole, true)
}
/// What the job says, for one that only answers.
fn told(id: &str, parts: &[(&str, &str)], whole: &str) -> Result<String, String> {
    match planned(id, parts, whole) {
        Ok(Do::Fn(f)) => f().1,
        Ok(_) => Err("not an answer".into()),
        Err(e) => Err(format!("{e:?}")),
    }
}

#[test]
fn sums_are_said_right() {
    for (v, s, tr, want) in [
        (623.0, "89 çarpı 7", true, "623 eder."),
        (623.0, "89 times 7", false, "That's 623."),
        (-4.5, "3 eksi 7,5", true, "-4,5 eder."),
        (1200.0 / 7.0, "1200 bölü 7", true, "Yaklaşık 171,4286 eder."),
        (1.0 / 3.0, "1 bölü 3", true, "Yaklaşık 0,3333 eder."),
        (1.0 / 3.0, "1 divided by 3", false, "That's about 0.3333."),
        (1_234_567.0, "1234567 artı 0", true, "1.234.567 eder."),
        (0.0, "5 eksi 5", true, "0 eder."),
        (0.000_002, "2 / 1000000", false, "That's about 0.000002."),
    ] {
        assert_eq!(sum_said(v, s, tr).as_deref(), Ok(want), "{s}");
    }
    assert!(sum_said(f64::INFINITY, "5 bölü 0", true).unwrap_err().contains("Sıfıra"));
    assert!(sum_said(f64::INFINITY, "5 divided by zero", false).unwrap_err().contains("zero"));
    assert!(sum_said(1e40, "10 üssü 40", true).unwrap_err().contains("büyük"));
}

#[test]
fn a_sum_is_found_in_what_was_marked_or_in_the_sentence() {
    for (part, whole, want) in [
        ("89 çarpı 7", "89 çarpı 7 kaç eder", "623"),
        ("yirmi beş kere dört", "yirmi beş kere dört kaç yapar", "100"),
        ("what is 12 plus 30", "hey what is 12 plus 30", "42"),
        ("fifteen percent of 80", "what's fifteen percent of 80", "12"),
        ("80'in yüzde 15'i", "80'in yüzde 15'i kaç", "12"),
        // too little was marked
        ("144'ün", "144'ün karekökü kaç", "12"),
    ] {
        let r = told("info.sum", &[("sum", part)], whole);
        assert!(r.as_ref().is_ok_and(|r| r.contains(want)), "{whole}: {r:?}");
    }
    assert!(matches!(planned("info.sum", &[("sum", "hayatın anlamı")], "hayatın anlamı kaç eder"), Err(Not::Mine)));
}

#[test]
fn amounts_are_read_however_they_are_said() {
    for (s, tr, v, thing) in [
        ("5 kilometre", true, 5.0, "km"), ("5km", true, 5.0, "km"), ("yüz dolar", true, 100.0, "dolar"), ("$100", false, 100.0, "usd"), ("100$", true, 100.0, "usd"), ("bin euro'yu", true, 1000.0, "eur"),
        ("6 fitin", true, 6.0, "ft"), ("two and a half pounds", false, 2.5, "usd?"), ("bir buçuk litre", true, 1.5, "l"), ("yarım kilo", true, 0.5, "kg"), ("half a mile", false, 0.5, "mi"), ("a gallon", false, 1.0, "gal"), ("2 buçuk kilo", true, 2.5, "kg"),
        ("350 fahrenheit", false, 350.0, "f"), ("350 degrees fahrenheit", false, 350.0, "f"), ("20 derece", true, 20.0, "c"), ("1.250,5 lira", true, 1250.5, "try"), ("1,250.5 dollars", false, 1250.5, "usd"), ("dolar", true, 1.0, "usd"),
        ("üç yüz gram", true, 300.0, "g"), ("2 bin 500 kalori", true, 2500.0, "kcal"), ("100 metrekare", true, 100.0, "m2"), ("60 miles per hour", false, 60.0, "mph"), ("saatte 100 kilometre", true, 100.0, "km/h"), ("a mile and a half", false, 1.5, "mi"),
    ] {
        let a = amounts(s, tr);
        assert!(!a.is_empty(), "{s}: nothing found");
        assert!((a[0].v - v).abs() < 1e-9, "{s}: {}", a[0].v);
        if !thing.ends_with('?') {
            assert!(a.iter().any(|a| Some(a.thing) == find(thing)), "{s}: {:?}", a[0].thing);
        }
    }
    // pieces add up
    for (s, tr, cm) in [("5 foot 11", false, 180.34), ("5'11", false, 180.34), ("5 feet 11 inches", false, 180.34), ("1 metre 80", true, 180.0), ("1 metre 80 santim", true, 180.0), ("six foot two", false, 187.96)] {
        let a = amounts(s, tr);
        let v = a.first().map(|a| crate::convert::value(a.v, a.thing, find("cm").unwrap()).unwrap().0).unwrap_or_default();
        assert!((v - cm).abs() < 0.01, "{s}: {v}");
    }
    for s in ["merhaba", "hava nasıl", "what a day"] {
        assert!(amounts(s, true).is_empty() || s == "what a day", "{s}");
    }
}

#[test]
fn units_are_converted_and_said_in_both_languages() {
    use crate::convert::value;
    let say = |a: &str, to: &str, tr: bool| {
        let (a, to) = (amounts(a, tr).remove(0), said(to).remove(0));
        convert_amount(&a, to, tr).unwrap()
    };
    assert_eq!(say("5 kilometre", "mile", true), "5 kilometre 3,11 mil eder.");
    assert_eq!(say("5 kilometres", "miles", false), "5 kilometres is 3.11 miles.");
    assert_eq!(say("1 inç", "santime", true), "1 inç 2,54 santimetre eder.");
    assert_eq!(say("180 santim", "fit", true), "180 santimetre 5,91 fit eder, yani 5 fit 11 inç.");
    assert_eq!(say("180 cm", "feet", false), "180 centimetres is 5.91 feet, or 5 feet 11 inches.");
    assert_eq!(say("5 foot 11", "cm", false), "5 feet 11 inches is 180.3 centimetres.");
    assert_eq!(say("350 degrees fahrenheit", "celsius", false), "350 degrees Fahrenheit is 176.7 degrees Celsius.");
    assert_eq!(say("1 gram", "tona", true), "1 gram 0,000001 ton eder.");
    assert_eq!(say("8 megabit", "megabayt", true), "8 megabit 1 megabayt eder.");
    // each usual way round is to something of the same kind, and not to itself
    for w in ["km", "mi", "cm", "in", "ft", "m", "mm", "kg", "lbs", "g", "oz", "l", "gal", "ml", "c", "f", "mph", "km/h", "m2", "ft2", "gb", "mb", "tb", "h", "min", "s", "day", "week", "month", "year", "kcal", "kj", "hp", "kw", "bar", "psi", "ha", "acre", "bit", "century"] {
        for v in [1.0, 5000.0] {
            let Some(a) = find(w) else { panic!("{w} is no unit") };
            let b = usual(a, v).unwrap_or_else(|| panic!("{w}: nothing usual"));
            assert!(a != b && value(v, a, b).is_ok(), "{w}: {b:?}");
        }
    }
}

#[test]
fn what_it_is_asked_in_is_read_from_the_sentence_when_it_was_not_marked() {
    for (whole, amount, want) in [
        ("this holds 2 gallons, but how many liters is that", "2 gallons", "l"),
        ("12 ons kaç gram", "12 ons", "g"),
        ("5 mil kaç kilometre eder", "5 mil", "km"),
        ("100 fahrenheit in celsius", "100 fahrenheit", "c"),
        ("3 saat kaç dakika", "3 saat", "min"),
        ("what's 70 kilos in pounds", "70 kilos", "lbs"),
    ] {
        let a = amounts(amount, false).remove(0);
        assert_eq!(asked_in(whole, a.thing), find(want), "{whole}");
    }
    // what cannot be turned into the other is said so, with both names
    let r = told("info.convert", &[("amount", "3 litre"), ("to", "dakika")], "3 litre kaç dakika");
    assert!(r.as_ref().is_err_and(|e| e.contains("litre") && (e.contains("dakika") || e.contains("minutes"))), "{r:?}");
    assert!(matches!(planned("info.convert", &[("amount", "3 zortlak")], "3 zortlak kaç"), Err(Not::Mine)));
    assert!(matches!(planned("info.convert", &[], "çevirsene"), Err(Not::Said("amount", _))));
}

#[test]
fn languages_are_known_by_every_name() {
    for (s, code) in [
        ("Almanca'ya", "de"), ("almancaya", "de"), ("ingilizceye", "en"), ("İngilizce", "en"), ("into French", "fr"), ("italiano", "it"), ("español", "es"), ("Japonca", "ja"), ("to Turkish", "tr"), ("türkçeye", "tr"), ("Çince", "zh"), ("русский", "ru"), ("Hollandaca'ya", "nl"),
    ] {
        assert_eq!(language(s).map(|l| l.0), Some(code), "{s}");
    }
    assert_eq!(language("elma"), None);
    assert_eq!(language("beni anla"), None);
}

#[test]
fn what_only_points_is_not_the_text_itself() {
    for s in ["bunu", "bu yazıyı", "seçtiğim metni", "this", "this text", "the selected sentence", "translate the sentence", "what this means", "şunu", "kopyaladığım yazıyı", "panodakini"] {
        assert!(points(s, "xyz"), "{s}");
    }
    for s in ["nasılsın", "good morning", "seni seviyorum", "where is the station", "bu akşam geliyorum"] {
        assert!(!points(s, "xyz"), "{s}");
    }
    assert!(!points("this", "translate \"this\" to turkish"));
}

#[test]
fn times_and_days_are_put_together() {
    let at = |at: &str, day: Option<&str>, whole: &str| clock_of(at, day, whole, true).map(|a| (a.day, a.h, a.m, a.twelve));
    assert_eq!(at("7'de", Some("yarın sabah"), "yarın sabah 7'de uyandır"), Some((Some(1), 7, 0, false)));
    assert_eq!(at("yedi buçukta", None, "beni yedi buçukta uyandır"), Some((None, 7, 30, false)));
    assert_eq!(at("half past six", None, "set an alarm for half past six").map(|a| (a.1, a.2)), Some((6, 30)));
    assert_eq!(at("8pm", None, "alarm at 8pm").map(|a| (a.1, a.2)), Some((20, 0)));
    assert_eq!(at("dokuza çeyrek kala", None, "dokuza çeyrek kala alarm kur").map(|a| (a.1, a.2)), Some((8, 45)));
    assert_eq!(at("mavi", None, "mavi"), None);
    for (s, secs) in [("on beş dakika", 900), ("on beş dakikalığına", 900), ("yirmi dakika", 1200), ("20 dk", 1200), ("bir buçuk saat", 5400), ("half an hour", 1800), ("an hour and a half", 5400), ("90 seconds", 90), ("2 hours", 7200), ("çeyrek saat", 900), ("bir hafta", 604_800), ("yarım saatliğine", 1800)] {
        assert_eq!(span_of(s), Some(secs), "{s}");
    }
    assert_eq!(span_of("kedi"), None);
}

#[test]
fn a_date_is_worked_out() {
    for (s, n) in [("two days ago", Some(-2)), ("üç gün önce", Some(-3)), ("dün", Some(-1)), ("önceki gün", Some(-2)), ("yarın", Some(1)), ("bayram", None)] {
        assert_eq!(date_of(s), n, "{s}");
    }
    let date = |whole: &str| match planned("info.date", &[], whole) {
        Ok(Do::Is(i)) => i,
        _ => panic!("{whole}"),
    };
    assert_eq!(date("tell me the date like, um, the day after tomorrow"), Intent::DateOn(2));
    assert_eq!(date("yarın ayın kaçı"), Intent::DateOn(1));
    assert_eq!(date("bugün günlerden ne"), Intent::Clock(true));
}

#[test]
fn an_amount_in_so_many_words_needs_no_model() {
    let said = |s: &str| match so_much(s) {
        Some(Ok(Do::Fn(f))) => f().1.unwrap_or_else(|e| e),
        _ => String::new(),
    };
    for (s, a) in [
        ("3 su bardağı kaç mililitre", "709,8"), ("iki buçuk saat kaç dakika", "150 "), ("bir gün kaç saat", "24 "), ("yarım su bardağı kaç yemek kaşığı", "8 "), ("how many feet are in two metres", "6,56"), ("how many minutes are there in an hour and a half", "90 "),
        ("250 grams in ounces?", "8,82"), ("1 metre 80 kaç feet", "5,91"), ("yarım litre kaç bardak eder", "2,11"), ("what's 100 miles to kilometres", "160,9"),
    ] {
        // (the figures, written as the program's language writes them)
        assert!(said(s).replace('.', ",").contains(a), "{s}: {}", said(s));
    }
    for s in ["saat kaç", "saat kaç oldu", "iki saat sonra saat kaç olur", "kaç dakika kaldı", "3 kişi kaç bilet aldı", "how many people are in the room", "remind me in two hours", "5 elma kaç lira", "what is the time in tokyo"] {
        assert!(so_much(s).is_none(), "{s}");
    }
}

#[test]
fn words_in_another_language_are_found_without_a_model() {
    // what goes to be translated, and into what
    let of = |s: &str| {
        let i = &crate::moon::REWORKED;
        match word_for(s) {
            Some(Ok(Do::Fn(f))) => {
                let _ = f();
                i.lock().unwrap().take().unwrap_or_default()
            }
            _ => Default::default(),
        }
    };
    for (s, x, l) in [
        ("good morning cümlesini türkçeye çevir", "good morning", "Turkish"), ("“yarın geç kalacağım” bunu İngilizceye çevirir misin?", "yarın geç kalacağım", "English"), ("teşekkür ederim Almanca ne demek", "teşekkür ederim", "German"),
        ("seni seviyorum ispanyolca ne demek", "seni seviyorum", "Spanish"), ("\"where is the nearest pharmacy\" ne demek", "where is the nearest pharmacy", "Turkish"), ("how do you say good night in Italian?", "good night", "Italian"),
        ("translate \"the meeting is moved to friday\" into turkish", "the meeting is moved to friday", "Turkish"), ("İngilizce apple ne demek", "apple", "Turkish"), ("İngilizce teşekkür ederim nasıl denir", "teşekkür ederim", "English"),
        ("İngilizceye çevir: yarın akşam geliyorum", "yarın akşam geliyorum", "English"), ("good night'ı Türkçeye çevir", "good night", "Turkish"), ("what does \"guten Morgen\" mean in English", "guten Morgen", "English"),
        ("nasılsın Fransızcada nasıl denir", "nasılsın", "French"), ("elma İngilizce ne demek", "elma", "English"), ("what is hello in japanese", "hello", "Japanese"),
    ] {
        let got = of(s);
        assert!(got.0 == x && got.1.contains(l), "{s}: {got:?}");
    }
    for s in ["bunu İngilizceye çevir", "seçili yazıyı türkçeye çevir", "translate this into turkish", "müstesna ne demek", "sesi aç ne demek istiyorsun", "what is the best film in italian cinema", "what does this mean", "100 doları liraya çevir", "translate", "ingilizce", "çevir"] {
        assert!(word_for(s).is_none(), "{s}");
    }
}

#[test]
fn small_things_are_read_right() {
    assert_eq!(keys_of("kontrol c").as_deref(), Some("ctrl+c"));
    assert_eq!(keys_of("Alt+Tab").as_deref(), Some("alt+tab"));
    assert_eq!(keys_of("enter tuşuna").as_deref(), Some("enter"));
    assert_eq!(keys_of("escape key").as_deref(), Some("esc"));
    assert_eq!(keys_of("kapat gitsin"), None);
    assert_eq!(format_of("mp3'e"), Some("mp3"));
    assert_eq!(format_of("a jpeg"), Some("jpg"));
    assert_eq!(format_of("kedi"), None);
    assert_eq!(stem("Spotify'ı"), "Spotify");
    assert_eq!(stem("don't stop me now"), "don't stop me now");
    assert_eq!(main_folder("indirilenler klasörü"), Some("downloads"));
    assert_eq!(main_folder("my documents folder"), Some("documents"));
    assert_eq!(main_folder("müzik projem"), None);
    assert_eq!(folder("D sürücüsü").as_deref(), Ok("D:\\"));
    assert_eq!(file_name("rapor/son").ok(), None);
    assert_eq!(place_of("burada"), "");
    assert_eq!(place_of("Paris'te"), "Paris'te");
    assert_eq!(win_uri("yazicilar").map(|x| x.0), Some("ms-settings:printers"));
    assert_eq!(win_uri("bluetooth"), None);
    assert_eq!(crate::convert::count("5'ten", true), Some(5.0));
    assert_eq!(crate::convert::count("yirmi beş", true), Some(25.0));
}

#[test]
fn small_numbers_are_not_said_as_nothing() {
    assert_eq!(small_said(0.000_012_3, true), "0,0000123");
    assert_eq!(small_said(0.000_68, false), "0.00068");
    assert_eq!(small_said(0.05, true), "0,05");
    assert_eq!(small_said(0.0, true), "0");
    assert_eq!(small_said(1.0e-20, false), "0");
}

#[test]
fn days_have_their_names() {
    assert_eq!(day_label("2026-12-26", 0, true), "bugün");
    assert_eq!(day_label("2026-12-28", 2, true), "pazartesi");
    assert_eq!(day_label("2027-01-03", 8, true), "3 Ocak Pazar");
    assert_eq!(day_label("2027-01-03", 8, false), "Sunday, January 3");
}

#[test]
fn english_hours_become_figures() {
    for (s, want) in [
        ("half past six", "6:30"), ("a quarter to nine", "8:45"), ("quarter past 7 pm", "7:15 pm"), ("ten to five", "4:50"), ("six thirty", "6:30"), ("seven forty five in the morning", "7:45 in the morning"), ("nine oh five", "9:05"), ("twenty past eight", "8:20"),
        ("ten minutes", "ten minutes"), ("at 8", "at 8"), ("noon", "noon"),
    ] {
        assert_eq!(english_clock(s), want, "{s}");
    }
}

/// Sentences from a file of one's own, with what they ask for, as this file plans them: `FOOLMOON_SAID` is the file (one JSON a line:
/// `say`, `want`), `FOOLMOON_JOBS` the jobs to look at (all without it). Nothing is done but answers that are only worked out.
#[test]
#[ignore = "reads a file of one's own"]
fn a_file_of_sentences_is_planned() {
    let file = std::env::var("FOOLMOON_SAID").expect("FOOLMOON_SAID");
    let only = std::env::var("FOOLMOON_JOBS").unwrap_or_default();
    let most: usize = std::env::var("FOOLMOON_MOST").ok().and_then(|n| n.parse().ok()).unwrap_or(usize::MAX);
    let mut seen: std::collections::HashMap<String, usize> = Default::default();
    for l in std::fs::read_to_string(file).unwrap().lines() {
        let v: Value = serde_json::from_str(l).unwrap();
        let say = v["say"].as_str().unwrap_or_default();
        let want = v["want"].as_array().cloned().unwrap_or_default();
        for j in &want {
            let id = j["job"].as_str().unwrap_or_default();
            let base = id.split('/').next().unwrap_or_default();
            if !only.is_empty() && !only.split(',').any(|o| o == base) {
                continue;
            }
            let n = seen.entry(base.to_string()).or_default();
            *n += 1;
            if *n > most {
                continue;
            }
            let parts = j["parts"].as_object().map(|p| p.iter().map(|(k, v)| (k.clone(), crate::mind::Part::Said(v.as_str().or(v["ref"].as_str()).unwrap_or_default().into()))).collect()).unwrap_or_default();
            let what = match plan(&Job { id: id.into(), parts }, say, want.len() == 1) {
                Err(Not::Mine) => "MODEL".to_string(),
                Err(Not::Said(p, q)) => format!("ASKS {p}: {q}"),
                Ok(Do::Is(i)) => format!("{i:?}"),
                Ok(Do::Tool(n, a) | Do::Card(n, a, _)) => format!("{n} {a}"),
                Ok(Do::Fn(f)) if matches!(id, "info.sum" | "info.convert" | "info.weather") => format!("{:?}", f().1),
                Ok(Do::Fn(_)) => "does it".into(),
            };
            println!("> {id} | {say} | {} | {what}", j["parts"]);
        }
    }
}

//! Days as people say them: "öbür gün", "hafta sonu", "ayın on beşi", "next Friday", "in three days". Counted from today.

use super::{civil_from_days, days_from_civil, norm, num_word, weekday_of};

/// From this day to that one; 0 is today, below it what is over.
pub(super) type Span = (i64, i64);

const PAST: Span = (-1, -1);
const ENDS: &[&str] = &["", "si", "i", "u", "su", "nin", "nun", "in", "un", "ye", "ya", "e", "a", "de", "da", "te", "ta", "den", "dan", "ten", "tan", "ki", "deki", "daki", "teki", "taki", "yi", "yu", "leri", "lari", "s"];
const EN_DAYS: [(&str, &str); 7] = [("monday", "mon"), ("tuesday", "tue"), ("wednesday", "wed"), ("thursday", "thu"), ("friday", "fri"), ("saturday", "sat"), ("sunday", "sun")];
const TR_DAYS: [&str; 7] = ["pazartesi", "sali", "carsamba", "persembe", "cuma", "cumartesi", "pazar"];
const TR_MONTHS: [&str; 12] = ["ocak", "subat", "mart", "nisan", "mayis", "haziran", "temmuz", "agustos", "eylul", "ekim", "kasim", "aralik"];
const EN_MONTHS: [&str; 12] = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

fn weekday(w: &str) -> Option<i64> {
    let tr = TR_DAYS.iter().position(|d| w.strip_prefix(d).is_some_and(|e| ENDS.contains(&e.trim_start_matches('\''))));
    tr.or_else(|| EN_DAYS.iter().position(|(d, s)| w == *s || w == *d || w.strip_prefix(d) == Some("s") || w == format!("{s}."))).map(|i| i as i64)
}
fn month(w: &str) -> Option<u32> {
    // "aralığın", "ocağın": the k is softened
    let w = w.replace("cag", "cak").replace("lig", "lik");
    let tr = TR_MONTHS.iter().position(|m| w.strip_prefix(m).is_some_and(|e| ENDS.contains(&e.trim_start_matches('\''))));
    tr.or_else(|| EN_MONTHS.iter().position(|m| w == *m || (w.len() >= 3 && *m != "may" && w.trim_end_matches('.') == &m[..3]) || w == "sept" && *m == "september")).map(|i| i as u32 + 1)
}

/// A whole number at `i`, in figures or words, bare or as the name of a day: "15'inde", "on beşi", "the twenty-first". And where it ends.
fn count(w: &[String], i: usize) -> Option<(i64, usize)> {
    const ORD: [&str; 20] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth", "tenth", "eleventh", "twelfth", "thirteenth", "fourteenth", "fifteenth", "sixteenth", "seventeenth", "eighteenth", "nineteenth", "twentieth",
    ];
    const TEEN: [&str; 7] = ["thirteen", "fourteen", "fifteen", "sixteen", "seventeen", "eighteen", "nineteen"];
    const TR: [(&str, i64); 14] = [
        ("yirmi", 20), ("otuz", 30), ("dorde", 4), ("dordu", 4), ("bir", 1), ("iki", 2), ("uc", 3), ("dort", 4), ("bes", 5), ("alti", 6), ("yedi", 7), ("sekiz", 8), ("dokuz", 9), ("on", 10),
    ];
    let one = |w: &str| -> Option<(i64, bool)> {
        let digits: String = w.chars().take_while(char::is_ascii_digit).collect();
        if !digits.is_empty() {
            let end = w[digits.len()..].trim_start_matches(['\'', '.']);
            let known = end.is_empty() || ["st", "nd", "rd", "th", "inde", "unde", "sinde", "sunda", "unda", "inci", "uncu"].contains(&end) || ENDS.contains(&end);
            return digits.parse().ok().filter(|_| known).map(|n| (n, end.is_empty()));
        }
        if let Some(n) = ORD.iter().position(|o| *o == w) {
            return Some((n as i64 + 1, false));
        }
        if w == "thirtieth" {
            return Some((30, false));
        }
        if let Some(n) = TEEN.iter().position(|o| *o == w) {
            return Some((n as i64 + 13, true));
        }
        if let Some(n) = num_word(w).filter(|n| n.fract() == 0.0 && *n < 100.0) {
            return Some((n as i64, true));
        }
        // "beşi", "yirmisinde", "onuna"
        TR.iter().find_map(|(s, n)| {
            let e = w.strip_prefix(s)?;
            let mine = ["i", "u", "si", "su", "inde", "unda", "unde", "sinde", "sina", "ine", "una", "une", "nci", "inci", "uncu", "ncu"].contains(&e) || (*s == "dordu" || *s == "dorde") && (e.is_empty() || e == "nde" || e == "ncu");
            mine.then_some((*n, false))
        })
    };
    // "on" is ten, but not in "on the 21st", "on 5 January", "on Friday"
    if w[i..].first().is_some_and(|x| x == "on") && w.get(i + 1).is_some_and(|x| x == "the" || x.starts_with(|c: char| c.is_ascii_digit()) || ORD.contains(&x.as_str()) || EN_DAYS.iter().any(|(d, s)| x == d || x == s) || EN_MONTHS.contains(&x.as_str())) {
        return None;
    }
    let (n, bare) = one(w.get(i)?)?;
    // "on beşi", "twenty first"
    if bare && n >= 10 && n % 10 == 0 {
        if let Some((m, _)) = w.get(i + 1).and_then(|w| one(w)).filter(|(m, _)| *m < 10) {
            return Some((n + m, i + 2));
        }
    }
    Some((n, i + 1))
}

/// Which days `said` means, counted from `today` (days since 1970). None when it names no day that is understood here.
pub(super) fn span(said: &str, today: i64) -> Option<Span> {
    let low = norm(said).replace(['’', '‘', '`'], "'").replace(['-', '–', ',', '!', '?', '"'], " ");
    // ("today's", "tomorrow's")
    let w: Vec<String> = low.split_whitespace().map(|w| w.trim_end_matches("'s").trim_matches(['.', '\'']).to_string()).filter(|w| !w.is_empty()).collect();
    let has = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str()));
    let starts = |s: &str| w.iter().any(|x| x.starts_with(s));
    let all = w.join(" ");
    let wd = weekday_of(today);
    let next = has(&["next", "gelecek", "onumuzdeki", "haftaya", "oburku"]);

    // over already
    if has(&["dun", "dunku", "yesterday", "evvelsi", "evvelki", "ago", "once", "onceki", "gecen", "last", "gectigimiz"]) {
        return Some(PAST);
    }
    // days with a name of their own, the next one of them
    let feast = if all.contains("yilbasi gecesi") || all.contains("yilbasi aksami") || all.contains("new year's eve") || all.contains("new years eve") || all.contains("new year s eve") || (all.contains("new year") && has(&["eve"])) {
        Some((12, 31))
    } else if starts("yilbasi") || all.contains("yeni yil") || all.contains("new year") {
        Some((1, 1))
    } else if all.contains("christmas eve") {
        Some((12, 24))
    } else if starts("christmas") || starts("noel") || starts("xmas") {
        Some((12, 25))
    } else if all.contains("valentine") || all.contains("sevgililer gunu") {
        Some((2, 14))
    } else {
        None
    };
    if let Some((m, d)) = feast {
        let (y, ..) = civil_from_days(today);
        return (0..2).filter_map(|k| on(y + k, m, d)).find(|d| *d >= today).map(|d| (d - today, d - today));
    }
    // "ayın sonu", "the end of the month"
    if all.contains("ayin son") || all.contains("ay son") || all.contains("end of the month") || all.contains("end of month") {
        let (y, m, _) = civil_from_days(today);
        let end = if m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, m + 1, 1) } - 1;
        return Some((end - today, end - today));
    }
    // so many days or weeks from now
    for i in 0..w.len() {
        let Some((n, j)) = count(&w, i).or_else(|| (w[i] == "a" || w[i] == "bir").then_some((1, i + 1))) else { continue };
        let Some(unit) = w.get(j) else { continue };
        let days = match unit.trim_end_matches("lik").trim_end_matches("luk") {
            "gun" | "gune" | "gunun" | "day" | "days" => n,
            "hafta" | "haftaya" | "week" | "weeks" => n * 7,
            _ => continue,
        };
        // ("ayın 3 günü" is no such thing, "3 Ocak günü" neither)
        let after = has(&["sonra", "sonraki", "sonrasi", "sonraya", "later", "from", "in"]) || matches!(unit.as_str(), "gune" | "haftaya");
        if after {
            return Some((days, days));
        }
        if next {
            return Some((1, days));
        }
        if unit.ends_with("luk") || unit.ends_with("lik") || has(&["for", "boyunca", "icin", "coming", "following"]) {
            return Some((0, days - 1));
        }
    }
    if all.contains("haftaya bugun") || all.contains("week from today") || all.contains("week today") {
        return Some((7, 7));
    }
    if all.contains("obur gun") || all.contains("oburgun") || all.contains("ertesi gun") || all.contains("day after tomorrow") || all.contains("yarindan sonra") || has(&["overmorrow"]) {
        return Some((2, 2));
    }
    // a week, or its end
    if all.contains("hafta sonu") || starts("haftasonu") || starts("weekend") || all.contains("week end") {
        return Some(match wd {
            5 if !next => (0, 1),
            6 if !next => (0, 0),
            5 | 6 => (12 - wd, 13 - wd),
            _ => (5 - wd, 6 - wd),
        });
    }
    // a day of the year or of the month, before the days of the week: "15 Ocak Perşembe" is the fifteenth
    if let Some((at, m)) = w.iter().enumerate().find_map(|(i, x)| month(x).map(|m| (i, m))) {
        let day = (0..w.len()).find_map(|i| count(&w, i).filter(|(_, j)| *j == at || i == at + 1 || (i == at + 2 && w[at + 1] == "the") || (*j + 1 == at && w[*j] == "of")).map(|(n, _)| n));
        let (y, ..) = civil_from_days(today);
        return match day {
            Some(d) => (0..2).map(|k| on(y + k, m, d)).find_map(|d| d.filter(|d| *d >= today)).map(|d| (d - today, d - today)),
            // the month alone
            None => {
                let (y, now, _) = civil_from_days(today);
                let y = if m < now { y + 1 } else { y };
                let (first, end) = (days_from_civil(y, m, 1), if m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, m + 1, 1) });
                Some(((first - today).max(0), end - 1 - today))
            }
        };
    }
    let of_month = has(&["ayin", "the"]) || w.len() == 1;
    if let Some(n) = (0..w.len()).filter(|&i| i == 0 || w[i - 1] == "ayin" || w[i - 1] == "the" || w[i - 1] == "on").find_map(|i| count(&w, i).map(|(n, _)| n)).filter(|n| of_month && (1..=31).contains(n)) {
        let (y, m, _) = civil_from_days(today);
        let day = (0..3).find_map(|k| on(y + i64::from(m + k > 12), (m + k - 1) % 12 + 1, n).filter(|d| *d >= today))?;
        return Some((day - today, day - today));
    }
    if let Some(d) = w.iter().find_map(|x| weekday(x)) {
        // "haftaya cuma" is the one of next week; "next Friday" the one that comes
        return Some(if all.contains("haftaya") || all.contains("gelecek hafta") || all.contains("onumuzdeki hafta") || all.contains("next week") {
            (7 - wd + d, 7 - wd + d)
        } else {
            let n = (d - wd).rem_euclid(7);
            let n = if n == 0 && next { 7 } else { n };
            (n, n)
        });
    }
    if has(&["bugun", "bugunku", "bugune", "bugunun", "today", "tonight", "now", "simdi", "simdiki", "suan", "currently"]) || all.contains("su an") || all.contains("right now") || all.contains("this morning") || all.contains("this evening") || all.contains("this afternoon") {
        return Some((0, 0));
    }
    if starts("yarin") || has(&["tomorrow", "tmrw", "tmr"]) {
        return Some((1, 1));
    }
    if all.contains("haftaya") || (next && has(&["hafta", "week", "haftaki"])) {
        return Some((7 - wd, 13 - wd));
    }
    if next && has(&["ay", "ayki", "month"]) {
        let (y, m, _) = civil_from_days(today);
        let first = if m == 12 { days_from_civil(y + 1, 1, 1) } else { days_from_civil(y, m + 1, 1) };
        return Some((first - today, first - today + 27));
    }
    if starts("hafta") || has(&["week", "weekly"]) {
        // "bu hafta" ends with Sunday; "haftalık hava" is seven days
        return Some(if has(&["bu", "this"]) { (0, 6 - wd) } else { (0, 6) });
    }
    if has(&["ay", "month"]) && has(&["bu", "this"]) {
        return Some((0, 15));
    }
    // "bu akşam", "sabah", "evening": today's
    ["aksam", "gece", "sabah", "ogle", "evening", "night", "morning", "afternoon", "noon"].iter().any(|s| starts(s)).then_some((0, 0))
}

/// Which days `said` means when it asks about what is over, counted from `today`: "dün", "salı günü", "geçen hafta", "two days ago", "3 Aralık".
/// Neither end is after today. None when it names no day.
pub(super) fn past(said: &str, today: i64) -> Option<Span> {
    let low = norm(said).replace(['’', '‘', '`'], "'").replace(['-', '–', ',', '!', '?', '"'], " ");
    let w: Vec<String> = low.split_whitespace().map(|w| w.trim_end_matches("'s").trim_matches(['.', '\'']).to_string()).filter(|w| !w.is_empty()).collect();
    let has = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str()));
    let all = w.join(" ");
    let wd = weekday_of(today);
    let last = has(&["gecen", "gectigimiz", "last", "onceki"]);
    let months = |back: i64, d: i64| -> Span {
        let (y, m, _) = civil_from_days(today);
        let n = y * 12 + i64::from(m) - 1 - back;
        let first = |n: i64| days_from_civil(n.div_euclid(12), n.rem_euclid(12) as u32 + 1, 1);
        (first(n) - today, (first(n + 1) - 1 - today).min(d))
    };
    if all.contains("evvelsi") || all.contains("evvelki gun") || all.contains("onceki gun") || all.contains("day before yesterday") {
        return Some((-2, -2));
    }
    // "three days ago", "iki hafta önce", "son 3 gün", "the last two weeks"
    for i in 0..w.len() {
        let Some((n, j)) = count(&w, i).or_else(|| (w[i] == "a" || w[i] == "bir").then_some((1, i + 1))) else { continue };
        let ago = w.get(j + 1).is_some_and(|x| x == "once" || x == "ago" || x == "onceki" || x == "evvel");
        let before = i > 0 && ["son", "last", "past", "gecen"].contains(&w[i - 1].as_str());
        if !(ago || before) || !(1..3660).contains(&n) {
            continue;
        }
        match (w.get(j).map_or("", String::as_str), ago) {
            ("gun" | "day" | "days", true) => return Some((-n, -n)),
            ("gun" | "gunde" | "day" | "days", false) => return Some((1 - n, 0)),
            ("hafta" | "week" | "weeks", true) => return Some((-wd - 7 * n, 6 - wd - 7 * n)),
            ("hafta" | "haftada" | "week" | "weeks", false) => return Some((-7 * n, 0)),
            ("ay" | "month" | "months", true) => return Some(months(n, 0)),
            ("ay" | "ayda" | "month" | "months", false) => return Some((-30 * n, 0)),
            _ => {}
        }
    }
    if let Some((at, m)) = w.iter().enumerate().find_map(|(i, x)| month(x).filter(|_| x != "may" || i > 0).map(|m| (i, m))) {
        let day = (0..w.len()).find_map(|i| count(&w, i).filter(|(_, j)| *j == at || i == at + 1 || (i == at + 2 && w[at + 1] == "the") || (*j + 1 == at && w[*j] == "of")).map(|(n, _)| n)).filter(|n| (1..=31).contains(n));
        let (y, now, _) = civil_from_days(today);
        return match day {
            Some(d) => (0..2).filter_map(|k| on(y - k, m, d)).find(|d| *d <= today).map(|d| (d - today, d - today)),
            None => Some(months((i64::from(now) - i64::from(m)).rem_euclid(12), 0)),
        };
    }
    let week = has(&["hafta", "haftaki", "week"]);
    if let Some(d) = w.iter().find_map(|x| weekday(x)) {
        let n = (wd - d).rem_euclid(7);
        // "geçen hafta salı" is the one of last week, "geçen salı" the one that was last
        let n = if week && last { wd + 7 - d } else if n == 0 && last { 7 } else { n };
        return Some((-n, -n));
    }
    if all.contains("hafta sonu") || has(&["haftasonu", "weekend"]) {
        let sat = if wd >= 5 && !last { wd - 5 } else { wd + 2 };
        return Some((-sat, (1 - sat).min(0)));
    }
    if week {
        return Some(if last { (-wd - 7, -wd - 1) } else { (-wd, 0) });
    }
    if has(&["ay", "ayki", "month"]) && (last || has(&["bu", "this"])) {
        return Some(months(i64::from(last), 0));
    }
    if has(&["dun", "dunku", "yesterday"]) || all.contains("last night") || all.contains("gecen gece") {
        return Some((-1, -1));
    }
    (has(&["bugun", "bugunku", "today", "tonight", "demin", "deminki"]) || all.contains("this morning") || all.contains("bu sabah") || all.contains("bu aksam")).then_some((0, 0))
}

/// Is `w` the name of a day or a month?
pub(super) fn names(w: &str) -> bool {
    weekday(w).is_some() || month(w).is_some()
}

/// The day, when there is one of that number in the month.
fn on(y: i64, m: u32, d: i64) -> Option<i64> {
    let day = days_from_civil(y, m, d as u32);
    (d >= 1 && civil_from_days(day) == (y, m, d as u32)).then_some(day)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_understood_as_people_say_them() {
        // a Saturday
        let sat = days_from_civil(2026, 12, 26);
        for (said, want) in [
            ("bugün", (0, 0)), ("bugünkü", (0, 0)), ("bu akşam", (0, 0)), ("yarın", (1, 1)), ("yarınki", (1, 1)), ("yarın sabah", (1, 1)), ("öbür gün", (2, 2)), ("yarından sonraki gün", (2, 2)), //
            ("üç gün sonra", (3, 3)), ("3 gün sonra", (3, 3)), ("on gün sonra", (10, 10)), ("iki hafta sonra", (14, 14)), ("haftaya bugün", (7, 7)), ("pazartesi", (2, 2)), ("Pazartesi günü", (2, 2)), ("pazar", (1, 1)), //
            ("cumartesi", (0, 0)), ("önümüzdeki cumartesi", (7, 7)), ("Önümüzdeki perşembe", (5, 5)), ("haftaya salı", (3, 3)), ("cumaya", (6, 6)), ("Hafta sonu", (0, 1)), ("önümüzdeki hafta sonu", (7, 8)), //
            ("ayın yirmi beşinde", (30, 30)), ("Ayın yirmi beşi", (30, 30)), ("ayın on beşi", (20, 20)), ("ayın 31'i", (5, 5)), ("ayın biri", (6, 6)), ("ayın yirmisi", (25, 25)), ("15 Ocak", (20, 20)), ("on beş ocakta", (20, 20)), //
            ("31 Aralık", (5, 5)), ("bu hafta", (0, 1)), ("gelecek hafta", (2, 8)), ("haftaya", (2, 8)), ("önümüzdeki üç gün", (1, 3)), ("5 günlük", (0, 4)), ("haftalık", (0, 6)), ("gelecek ay", (6, 33)), //
            ("dün", PAST), ("Evvelsi gün", PAST), ("önceki gün", PAST), ("geçen cuma", PAST), //
            ("today", (0, 0)), ("today's", (0, 0)), ("tonight", (0, 0)), ("right now", (0, 0)), ("tomorrow", (1, 1)), ("tomorrow morning", (1, 1)), ("the day after tomorrow", (2, 2)), ("in three days", (3, 3)), //
            ("three days from now", (3, 3)), ("in a week", (7, 7)), ("Friday", (6, 6)), ("on Friday", (6, 6)), ("next Friday", (6, 6)), ("this weekend's", (0, 1)), ("the weekend", (0, 1)), ("next week", (2, 8)), ("this week", (0, 1)), //
            ("the fifteenth", (20, 20)), ("the 15th", (20, 20)), ("on the twenty-first", (26, 26)), ("January 15th", (20, 20)), ("the 3rd of January", (8, 8)), ("Jan 3", (8, 8)), ("next 3 days", (1, 3)), ("next month", (6, 33)), //
            ("last Friday", PAST), ("yesterday", PAST), ("two days ago", PAST),
        ] {
            assert_eq!(span(said, sat), Some(want), "{said}");
        }
        // a Wednesday
        let wed = days_from_civil(2026, 12, 30);
        for (said, want) in [("hafta sonu", (3, 4)), ("this weekend", (3, 4)), ("cuma", (2, 2)), ("haftaya cuma", (9, 9)), ("bu hafta", (0, 4)), ("salı", (6, 6)), ("ayın otuzu", (0, 0)), ("ayın yirmi dokuzu", (30, 30))] {
            assert_eq!(span(said, wed), Some(want), "{said}");
        }
        for said in ["", "bir ara", "sometime", "Kadıköy", "30 Şubat"] {
            assert_eq!(span(said, sat), None, "{said}");
        }
    }

    #[test]
    fn days_that_are_over() {
        // a Wednesday
        let wed = days_from_civil(2026, 12, 30);
        for (said, want) in [
            ("bugün", (0, 0)), ("dün", (-1, -1)), ("dünkü arama", (-1, -1)), ("evvelsi gün", (-2, -2)), ("salı günü", (-1, -1)), ("Salı'daki", (-1, -1)), ("çarşamba", (0, 0)), ("geçen çarşamba", (-7, -7)), ("perşembe", (-6, -6)), //
            ("geçen hafta salı", (-8, -8)), ("geçen hafta", (-9, -3)), ("bu hafta", (-2, 0)), ("üç gün önce", (-3, -3)), ("iki hafta önce", (-16, -10)), ("son 3 gün", (-2, 0)), ("hafta sonu", (-4, -3)), ("geçen ay", (-59, -30)), ("bu ay", (-29, 0)), //
            ("15 Aralık'ta", (-15, -15)), ("3 Ocak", (-361, -361)), ("kasımda", (-59, -30)), ("aralık ayında", (-29, 0)), //
            ("yesterday", (-1, -1)), ("last night", (-1, -1)), ("the day before yesterday", (-2, -2)), ("on Tuesday", (-1, -1)), ("last Wednesday", (-7, -7)), ("two days ago", (-2, -2)), ("a week ago", (-9, -3)), ("last week", (-9, -3)), //
            ("December 15th", (-15, -15)), ("last month", (-59, -30)), ("the last two weeks", (-14, 0)), ("this weekend", (-4, -3)),
        ] {
            assert_eq!(past(said, wed), Some(want), "{said}");
        }
        // a Sunday, in the middle of a weekend
        let sun = days_from_civil(2026, 12, 27);
        assert_eq!((past("hafta sonu", sun), past("last weekend", sun)), (Some((-1, 0)), Some((-8, -7))));
        for said in ["", "Elif ne dedi", "taslak"] {
            assert_eq!(past(said, wed), None, "{said}");
        }
    }

    #[test]
    fn days_with_a_name_and_an_ending() {
        let today = days_from_civil(2026, 12, 26);
        for (s, n) in [("15 Ocak'ta", 20), ("29 Aralık'ta", 3), ("yılbaşı", 6), ("yılbaşında", 6), ("New Year's Eve", 5), ("yılbaşı gecesi", 5), ("Christmas", 364), ("ayın sonu", 5), ("the end of the month", 5), ("cuma'ya", 6)] {
            assert_eq!(span(s, today), Some((n, n)), "{s}");
        }
    }
}

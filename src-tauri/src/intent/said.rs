//! A question about what was said: "salı günü saat 3'te Elif ne dedi?", "what did we decide about the draft last week?". Which days and
//! hours it means, and the words that are left to look for. What was said is kept by meet.rs.

use super::*;

/// Words of such a question that say nothing of what is looked for.
const EMPTY: &[&str] = &[
    "ne", "neydi", "neyi", "neler", "nerede", "zaman", "hangi", "hangisi", "kim", "kime", "kimle", "nasil", "niye", "neden", "mi", "mu", "ile", "ve", "bu", "su", "o", "ben", "biz", "sen", "bana", "bize", "benim", "bizim", "hakkinda", "icin",
    "sey", "seyi", "seyler", "oluyordu", "oluyodu", "olmustu", "oldu", "olan", "vardi", "var", "dedi", "dedim", "dedik", "demisti", "demistik", "diyordu", "soyledi", "soylemisti", "soylemistik", "konustuk", "konusmustuk", "konusuyorduk",
    "konusuldu", "konustu", "konusma", "konusmada", "konusulan", "bahsetti", "bahsettik", "anlatti", "gecti", "arama", "aramada", "gorusme", "gorusmede", "toplanti", "toplantida", "kayit", "kayitta", "saat", "saati", "saatte", "saatlerde",
    "gun", "gunu", "gunku", "hafta", "haftaki", "ay", "ayki", "once", "onceki", "gecen", "son", "dun", "bugun", "sabah", "sabahki", "aksam", "aksamki", "gece", "ogle", "ogleden", "sonra", "oglen", "gibi", "falan", "civari",
    "the", "a", "an", "what", "who", "whom", "when", "where", "which", "how", "why", "was", "were", "is", "are", "did", "do", "does", "had", "have", "has", "we", "i", "you", "he", "she", "they", "it", "me", "us", "my", "our", "with", "about",
    "said", "say", "saying", "talk", "talked", "talking", "told", "tell", "going", "on", "at", "in", "of", "to", "for", "and", "that", "this", "call", "meeting", "recording", "last", "ago", "day", "week", "month", "morning", "evening",
    "afternoon", "night", "noon", "today", "yesterday", "around", "o'clock", "oclock", "am", "pm", "happened", "happening",
];

#[derive(Debug, PartialEq, Default)]
pub(crate) struct Ask {
    /// Days since 1970, the first and the last one meant.
    pub days: Option<(i64, i64)>,
    /// Minutes of a day, from and to; past 1440 it runs into the next. Two when neither morning nor evening was said.
    pub hours: Vec<(i64, i64)>,
    pub words: Vec<String>,
}

pub(crate) fn ask_of(q: &str) -> Ask {
    asked(q, local_now().div_euclid(86_400_000))
}

fn asked(q: &str, today: i64) -> Ask {
    let days = days::past(q, today).map(|(a, b)| (today + a, today + b));
    let low = norm(q).replace(['’', '‘', '`'], "'");
    let w: Vec<&str> = low.split(|c: char| c.is_whitespace() || ",;!?\"()".contains(c)).filter(|w| !w.is_empty()).collect();
    let has = |l: &[&str]| w.iter().any(|x| l.iter().any(|p| x.starts_with(p)));
    // an hour only where one is plainly said: "3 kişi" is none
    let clock = |x: &str| x.split_once([':', '.']).is_some_and(|(a, b)| !a.is_empty() && a.len() < 3 && a.bytes().all(|c| c.is_ascii_digit()) && b.len() > 1 && b.as_bytes()[..2].iter().all(u8::is_ascii_digit));
    let at = w.iter().position(|x| *x == "saat" || *x == "at" || clock(x) || matches!(*x, "am" | "pm") || x.trim_start_matches(|c: char| c.is_ascii_digit()).trim_matches('.') == "pm");
    let said = at.and_then(|_| jobs::clock_of(q, None, q, true));
    let hours = match &said {
        Some(a) => {
            let m = i64::from(a.h * 60 + a.m);
            // half an hour before it to an hour after: nobody remembers it to the minute
            let near = |m: i64| (m - 30, m + 60);
            if a.twelve && a.h <= 12 { vec![near(m % 720), near(m % 720 + 720)] } else { vec![near(m)] }
        }
        None if has(&["sabah", "morning"]) => vec![(5 * 60, 12 * 60)],
        None if low.contains("ogleden sonra") || has(&["afternoon"]) => vec![(12 * 60, 18 * 60)],
        None if has(&["ogle", "noon"]) => vec![(11 * 60, 15 * 60)],
        None if has(&["aksam", "evening"]) => vec![(17 * 60, 24 * 60)],
        // ("film gecesi" is no time of day)
        None if w.iter().any(|x| matches!(*x, "gece" | "geceki" | "geceleyin" | "night" | "tonight")) => vec![(20 * 60, 29 * 60)],
        None => vec![],
    };
    let words = w.iter().enumerate().filter(|(i, x)| !(said.is_some() && at.is_some_and(|a| *i == a || *i == a + 1)) && !(days.is_some() && days::names(x))).map(|(_, x)| jobs::stem(x)).flat_map(|x| x.split(|c: char| !c.is_alphanumeric()).map(String::from).collect::<Vec<_>>());
    Ask { days, hours, words: words.filter(|x| x.chars().count() > 1 && !EMPTY.contains(&x.as_str()) && !(days.is_some() && x.bytes().all(|c| c.is_ascii_digit()))).collect() }
}

impl Ask {
    /// Was it said then? `hours`: whether the time of day counts.
    pub(crate) fn then(&self, at: u64, hours: bool) -> bool {
        let ms = local_in(None, at as i64);
        self.holds(ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000) / 60_000, hours)
    }
    fn holds(&self, day: i64, min: i64, hours: bool) -> bool {
        let on = |d: i64| self.days.is_none_or(|(a, b)| (a..=b).contains(&d));
        if !hours || self.hours.is_empty() {
            return on(day);
        }
        self.hours.iter().any(|(a, b)| (on(day) && (*a..=*b).contains(&min)) || (on(day - 1) && (*a..=*b).contains(&(min + 1440))) || (on(day + 1) && (*a..=*b).contains(&(min - 1440))))
    }
    /// How many of the words are in `text`.
    pub(crate) fn meets(&self, text: &str) -> usize {
        let low = norm(text);
        let t: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|x| !x.is_empty()).collect();
        self.words.iter().filter(|w| t.iter().any(|x| jobs::kept::like(w, x))).count()
    }
}

/// When something was said, for whoever reads it: "bugün 14:05", "3 Aralık 14:05".
pub(crate) fn when(at: u64) -> String {
    jobs::kept::when_said(at, local_now().div_euclid(86_400_000), crate::tools::tr())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_days_hours_and_words() {
        // a Friday
        let fri = days_from_civil(2027, 1, 1);
        let ask = |q: &str| {
            let a = asked(q, fri);
            (a.days.map(|(x, y)| (x - fri, y - fri)), a.hours, a.words.join(" "))
        };
        let one = |h: i64| vec![(h * 60 - 30, h * 60 + 60)];
        for (q, days, hours, words) in [
            ("Salı günü saat 15:00'te ne oluyordu?", Some((-3, -3)), one(15), ""),
            ("salı günü saat 3'te ne oluyodu", Some((-3, -3)), vec![(150, 240), (870, 960)], ""),
            ("dün akşam Elif'le ne konuştuk", Some((-1, -1)), vec![(1020, 1440)], "elif"),
            ("geçen hafta taslak hakkında ne dedik?", Some((-11, -5)), vec![], "taslak"),
            ("Can taslağı ne zaman bitirecekti", None, vec![], "can taslagi bitirecekti"),
            ("What did Ada say about the budget last Tuesday at 4pm?", Some((-3, -3)), one(16), "ada budget"),
            ("3 kişi kim", None, vec![], "kisi"),
            ("geçen salı", Some((-3, -3)), vec![], ""),
        ] {
            assert_eq!(ask(q), (days, hours, words.to_string()), "{q}");
        }
    }

    #[test]
    fn a_night_runs_into_the_next_day() {
        let a = Ask { days: Some((10, 10)), hours: vec![(20 * 60, 29 * 60)], words: vec![] };
        assert!(a.holds(10, 21 * 60, true) && a.holds(11, 2 * 60, true));
        assert!(!a.holds(11, 21 * 60, true) && !a.holds(10, 2 * 60, true) && a.holds(10, 2 * 60, false));
        let a = Ask { words: vec!["taslak".into(), "can".into()], ..Ask::default() };
        assert_eq!((a.meets("Can taslağı bitirdi."), a.meets("Canım sıkkın")), (2, 0));
    }
}

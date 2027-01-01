//! What is kept on purpose (keeps.rs), in words: what was told or shown is found again, and habits, spending, birthdays and the
//! morning's summary are said. No model is asked. What is not there is said not to be there.

use super::*;
use crate::keeps::{self, Kept, What};

type R = Result<String, String>;

/* ---- words ---- */

/// Words of a question that say nothing of what is looked for.
const EMPTY: &[&str] = &[
    "ne", "neydi", "nedir", "neyi", "neler", "hangi", "hangisi", "kim", "kimdi", "nerede", "nereye", "nerde", "nerdeydi", "neredeydi", "bana", "sana", "benim", "ben", "soylemistim", "soyledim", "soyledigim",
    "dedigim", "demistim", "hatirla", "hatirliyor", "hatirlat", "musun", "misin", "mi", "mu", "sakladigim", "sakladigin", "sakladim", "ekrandan", "ekran", "ekrani", "ekrandaki", "bu", "o", "ile", "ve",
    "icin", "hakkinda", "sey", "seyi", "olan", "neymis", "the", "a", "an", "my", "what", "was", "is", "are", "where", "who", "did", "do", "i", "tell", "told", "you", "about", "remember", "kept", "saved",
    "keep", "screen", "of", "to", "me", "for", "that", "this", "which", "it", "on",
];
fn words_of(s: &str) -> Vec<String> {
    norm(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty() && !EMPTY.contains(w)).map(Into::into).collect()
}
/// One word in two of its forms: "şifresi" and "şifre", "kitabı" and "kitap".
pub(in crate::intent) fn like(a: &str, b: &str) -> bool {
    let (n, m) = (a.chars().count(), b.chars().count());
    let same = a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count();
    // (a number is that number and no other)
    a == b || (!a.starts_with(|c: char| c.is_ascii_digit()) && same >= 4 && same + 1 >= n.min(m) && n.abs_diff(m) <= 6)
}
fn meets(q: &[String], text: &str) -> usize {
    let t = words_of(text);
    q.iter().filter(|w| t.iter().any(|x| like(w, x))).count()
}
fn hit(q: &[String], n: usize) -> bool {
    n > 0 && n * 2 >= q.len()
}
/// Is this the thing that was asked for? Nothing asked for: everything is.
fn about(q: &str, of: &str) -> bool {
    let w = words_of(q);
    w.is_empty() || meets(&w, of) == w.len()
}

fn l(tr: bool, a: &str, b: &str) -> String {
    if tr { a.into() } else { b.into() }
}
/// The day (since 1970) something was kept on.
fn day_of(at: u64) -> i64 {
    local_in(None, at as i64).div_euclid(86_400_000)
}
fn day_month(m: u32, d: u32, tr: bool) -> String {
    let i = (m as usize).clamp(1, 12) - 1;
    format!("{d} {}", if tr { MONTHS_TR[i] } else { MONTHS_EN[i] })
}
/// "bugün 14:05", "3 Aralık 14:05".
pub(in crate::intent) fn when_said(at: u64, today: i64, tr: bool) -> String {
    let ms = local_in(None, at as i64);
    let (day, mins) = (ms.div_euclid(86_400_000), ms.rem_euclid(86_400_000) / 60_000);
    let (_, m, d) = civil_from_days(day);
    let on = match today - day {
        0 => l(tr, "bugün", "today"),
        1 => l(tr, "dün", "yesterday"),
        _ => day_month(m, d, tr),
    };
    format!("{on} {:02}:{:02}", mins / 60, mins % 60)
}
fn cut(s: &str, most: usize) -> String {
    if s.chars().count() <= most { s.into() } else { format!("{}…", s.chars().take(most).collect::<String>().trim_end()) }
}
fn kept(what: What, title: String) -> Result<u64, String> {
    let id = keeps::add(what).map_err(|e| t(&format!("Kaydedilemedi: {e}"), &format!("It could not be kept: {e}")))?;
    crate::undo::record(&title, crate::undo::Op::Kept { ids: vec![id] });
    Ok(id)
}

/* ---- told and shown ---- */

/// What was told ("bunu unutma") or kept from the screen about `q`; the newest when nothing is named. The pictures it brings come second.
pub(super) fn recall(q: &str, tr: bool) -> (R, Vec<u64>) {
    let facts: Vec<(u64, String)> = crate::memory::list().into_iter().filter(|f| f.kind.is_empty()).map(|f| (f.at, f.text)).collect();
    recalled(q, &facts, &keeps::all(), today(), tr)
}
pub(super) fn recalled(q: &str, facts: &[(u64, String)], all: &[Kept], today: i64, tr: bool) -> (R, Vec<u64>) {
    let w = words_of(q);
    // (how well it fits, when, what is said, its picture)
    let mut found: Vec<(usize, u64, String, Option<u64>)> = vec![];
    for (at, f) in facts {
        let n = meets(&w, f);
        if w.is_empty() || hit(&w, n) {
            found.push((n, *at, l(tr, &format!("Şunu söylemiştin: “{f}”"), &format!("You told me: “{f}”")), None));
        }
    }
    for k in all {
        let What::Seen { app, title, about, text } = &k.what else { continue };
        let n = meets(&w, &format!("{about} {title} {app} {text}"));
        if w.is_empty() || hit(&w, n) {
            let from = if app.is_empty() { String::new() } else { format!("{app}, ") };
            let line = part_of(text, &w);
            let name = if about.is_empty() { title } else { about };
            found.push((n, k.at, l(tr, &format!("Ekrandan sakladığın ({from}{}): “{}”", when_said(k.at, today, tr), cut(name, 80)), &format!("Kept from your screen ({from}{}): “{}”", when_said(k.at, today, tr), cut(name, 80))) + &if line.is_empty() { String::new() } else { format!("\n{line}") }, Some(k.id)));
        }
    }
    if found.is_empty() {
        let none = if w.is_empty() { l(tr, "Henüz bir şey saklamadım.", "I have nothing kept yet.") } else { l(tr, "Bunu bana söylememiştin.", "You haven't told me that.") };
        return (Ok(none), vec![]);
    }
    let best = found.iter().map(|f| f.0).max().unwrap_or(0);
    found.retain(|f| f.0 == best);
    found.sort_by_key(|f| std::cmp::Reverse(f.1));
    let more = found.len().saturating_sub(3);
    found.truncate(3);
    let mut said: Vec<String> = found.iter().map(|f| f.2.clone()).collect();
    if more > 0 {
        said.push(l(tr, &format!("Buna benzer {more} şey daha var."), &format!("There are {more} more like it.")));
    }
    (Ok(said.join("\n")), found.iter().filter_map(|f| f.3).collect())
}
/// The lines of a text that `w` is in, or how it begins.
fn part_of(text: &str, w: &[String]) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|s| !s.is_empty()).collect();
    let best = (0..lines.len()).map(|i| (meets(w, lines[i]), i)).filter(|(n, _)| *n > 0).max_by_key(|(n, i)| (*n, std::cmp::Reverse(*i)));
    let from = best.map_or(0, |b| b.1);
    cut(&lines.iter().skip(from).take(3).copied().collect::<Vec<_>>().join(" · "), 260)
}

/// A window title that says nothing in it is to be kept.
pub(super) fn private_title(title: &str) -> bool {
    let low = norm(title);
    ["inprivate", "incognito", "gizli pencere", "gizli gezinti", "gizli mod", "private browsing", "private window", "ozel gezinti", "ozel pencere", "(private)", "(gizli)"].iter().any(|p| low.contains(p))
}

/// The window in front: its words and its picture, without the passwords and numbers on it.
pub(super) fn keep_screen(on: &str) -> (R, Vec<u64>) {
    let r = (|| -> Result<(String, u64), String> {
        let s = crate::snap::front_piece()?;
        if private_title(&s.title) {
            return Err(t("Bu gizli bir pencere, saklamadım.", "This is a private window, so I didn't keep it."));
        }
        let what = What::Seen { app: s.app.clone(), title: s.title.clone(), about: capital(on.trim()), text: s.text.clone() };
        let id = kept(what, t("Ekran saklandı", "Screen kept"))?;
        if let Err(e) = keeps::put_picture(id, &s.png) {
            let _ = keeps::take_out(&[id]);
            return Err(t(&format!("Kaydedilemedi: {e}"), &format!("It could not be kept: {e}")));
        }
        let name = if on.trim().is_empty() { cut(&s.title, 80) } else { capital(on.trim()) };
        let hid = if s.hidden > 0 { t(" Şifre ve numara gibi yerleri kapattım.", " I covered what looked like passwords and numbers.") } else { String::new() };
        let no_words = if s.text.trim().is_empty() { t(" Üstünde okunacak yazı bulamadım, yalnız görüntüsü duruyor.", " I found no words on it, so only the picture is there.") } else { String::new() };
        Ok((t(&format!("Sakladım: “{name}”.{hid}{no_words}"), &format!("Kept: “{name}”.{hid}{no_words}")), id))
    })();
    match r {
        Ok((said, id)) => (Ok(said), vec![id]),
        Err(e) => (Err(e), vec![]),
    }
}

/// What was kept from the screen about `q` is taken out. How many.
pub(crate) fn forget_screens(q: &str) -> Vec<u64> {
    let all = keeps::all();
    let low = norm(q);
    let every = matches!(low.trim(), "all" | "everything" | "hepsi" | "hepsini" | "her sey" | "her seyi");
    let w = words_of(q);
    let ids: Vec<u64> = all.iter().filter(|k| match &k.what {
        // (by its name, not by any word that stood on it)
        What::Seen { app, title, about, .. } => every || (!w.is_empty() && meets(&w, &format!("{about} {title} {app}")) == w.len()),
        _ => false,
    }).map(|k| k.id).collect();
    if ids.is_empty() || keeps::take_out(&ids).is_err() { vec![] } else { ids }
}

/// "son 30 saniyeyi", "5 minutes", "the last minute": how many seconds of what was held. Thirty when nothing is said.
pub(super) fn how_far_back(said: &str) -> u64 {
    let low = norm(said).split_whitespace().map(|w| ["saniye", "dakika"].into_iter().find(|u| w.starts_with(u)).unwrap_or(w).to_string()).collect::<Vec<_>>().join(" ");
    let one = || (low.contains("dakika") || low.contains("minute")).then_some(60);
    super::span_of(&low).or_else(one).unwrap_or(30).clamp(5, (crate::snap::replay::MOST / 10_000_000) as u64)
}

/// "Son 30 saniyeyi kaydettim."
pub(super) fn length_said(secs: u64, tr: bool) -> String {
    let (m, s) = (secs / 60, secs % 60);
    let how = match (m, s, tr) {
        (0, s, true) => format!("{s} saniyeyi"),
        (m, 0, true) => format!("{m} dakikayı"),
        (m, s, true) => format!("{m} dakika {s} saniyeyi"),
        (0, s, _) => format!("{s} seconds"),
        (m, 0, _) => if m == 1 { "minute".into() } else { format!("{m} minutes") },
        (m, s, _) => format!("{m} min {s} s"),
    };
    l(tr, &format!("Son {how} kaydettim."), &format!("I saved the last {how}."))
}

/* ---- habits ---- */

/// "2 bardak", "yarım saat", "5 km": how many of what.
pub(super) fn how_many(said: &str, tr: bool) -> (f64, String) {
    let w: Vec<&str> = said.split_whitespace().collect();
    for n in (1..=w.len().min(4)).rev() {
        if let Some(v) = crate::convert::count(&w[..n].join(" "), tr).filter(|v| *v > 0.0 && v.is_finite()) {
            return (v, w[n..].join(" ").trim_matches(['.', ',', '!']).to_string());
        }
    }
    // "30dk", "5km"
    let digits = said.chars().take_while(|c| c.is_ascii_digit() || matches!(c, ',' | '.')).count();
    let (a, b): (String, String) = (said.chars().take(digits).collect(), said.chars().skip(digits).collect());
    match crate::convert::count(&a, tr).filter(|v| digits > 0 && *v > 0.0) {
        Some(v) => (v, b.trim().to_string()),
        None => (1.0, String::new()),
    }
}
fn amount_said(n: f64, unit: &str, tr: bool) -> String {
    match (unit.is_empty(), tr) {
        (true, true) => format!("{} kez", num_said(n, tr)),
        (true, false) => if n == 1.0 { "once".into() } else { format!("{} times", num_said(n, tr)) },
        _ => format!("{} {unit}", num_said(n, tr)),
    }
}
/// The sums of each unit, in the order they came.
fn sums<'a>(of: impl Iterator<Item = (f64, &'a str)>) -> Vec<(f64, String)> {
    let mut v: Vec<(f64, String)> = vec![];
    for (n, u) in of {
        match v.iter_mut().find(|x| norm(&x.1) == norm(u)) {
            Some(x) => x.0 += n,
            None => v.push((n, u.into())),
        }
    }
    v
}
fn did_on(all: &[Kept], habit: &str, days: std::ops::RangeInclusive<i64>, tr: bool) -> String {
    let v = sums(all.iter().filter(|k| days.contains(&day_of(k.at))).filter_map(|k| match &k.what {
        What::Did { habit: h, n, unit } if norm(h) == norm(habit) => Some((*n, unit.as_str())),
        _ => None,
    }));
    v.iter().map(|(n, u)| amount_said(*n, u, tr)).collect::<Vec<_>>().join(" + ")
}
/// Days one after another up to today; today itself may still be empty.
fn in_a_row(all: &[Kept], habit: &str, today: i64) -> i64 {
    let days: std::collections::HashSet<i64> = all.iter().filter(|k| matches!(&k.what, What::Did { habit: h, .. } if norm(h) == norm(habit))).map(|k| day_of(k.at)).collect();
    let end = if days.contains(&today) { today } else { today - 1 };
    (0..).take_while(|n| days.contains(&(end - n))).count() as i64
}
/// The habits there are, the one done last first.
fn habits(all: &[Kept]) -> Vec<String> {
    let mut v: Vec<String> = vec![];
    for k in all.iter().rev() {
        if let What::Did { habit, .. } = &k.what {
            if !v.iter().any(|h| norm(h) == norm(habit)) {
                v.push(habit.clone());
            }
        }
    }
    v
}

pub(super) fn habit_log(habit: &str, amount: &str, tr: bool) -> R {
    let all = keeps::all();
    let said = habit.trim().trim_matches(['.', '!', '"']);
    // the same habit goes on under the name it has
    let name = habits(&all).into_iter().find(|h| norm(h) == norm(said) || about(said, h) && about(h, said) && !words_of(h).is_empty()).unwrap_or_else(|| said.to_string());
    let (n, unit) = how_many(amount, tr);
    kept(What::Did { habit: name.clone(), n, unit: unit.clone() }, t(&format!("Alışkanlık: {name}"), &format!("Habit: {name}")))?;
    let (all, day) = (keeps::all(), today());
    let (now, row) = (did_on(&all, &name, day..=day, tr), in_a_row(&all, &name, day));
    let row = if row > 1 { l(tr, &format!(" {row} gündür üst üste."), &format!(" {row} days in a row.")) } else { String::new() };
    let one = if amount.trim().is_empty() { String::new() } else { format!(", {}", amount_said(n, &unit, tr)) };
    Ok(l(tr, &format!("Yazdım: {name}{one}. Bugün {now}.{row}"), &format!("Noted: {name}{one}. Today {now}.{row}")))
}

pub(super) fn habit_show(habit: &str, tr: bool) -> R {
    let (all, day) = (keeps::all(), today());
    let mine: Vec<String> = habits(&all).into_iter().filter(|h| about(habit, h)).collect();
    if mine.is_empty() {
        return Ok(if habits(&all).is_empty() {
            l(tr, "Henüz alışkanlık yazmadın. “Bugün iki bardak su içtim, yaz” diyebilirsin.", "No habits are noted yet. You can say “log two glasses of water”.")
        } else {
            l(tr, &format!("“{habit}” için bir şey yazmamıştın."), &format!("Nothing is noted for “{habit}”."))
        });
    }
    let none = || l(tr, "yok", "nothing");
    let lines: Vec<String> = mine.iter().take(6).map(|h| {
        let (d, w, row) = (did_on(&all, h, day..=day, tr), did_on(&all, h, day - 6..=day, tr), in_a_row(&all, h, day));
        let (d, w) = (if d.is_empty() { none() } else { d }, if w.is_empty() { none() } else { w });
        let row = if row > 1 { l(tr, &format!(", {row} gündür üst üste"), &format!(", {row} days in a row")) } else { String::new() };
        l(tr, &format!("{}: bugün {d}, son 7 günde {w}{row}.", capital(h)), &format!("{}: today {d}, in the last 7 days {w}{row}.", capital(h)))
    }).collect();
    Ok(lines.join("\n"))
}

/* ---- spending ---- */

/// "120 lira", "15 dolar", "yüz elli" (the money of the PC's region).
pub(super) fn money(said: &str, tr: bool) -> Option<(f64, &'static str)> {
    use crate::convert::Thing;
    if let Some((v, c)) = crate::convert::amounts(said, tr).into_iter().find_map(|a| match a.thing {
        Thing::Money(c) if a.v > 0.0 && a.v.is_finite() => Some((a.v, c)),
        _ => None,
    }) {
        return Some((v, c));
    }
    let v = crate::convert::count(said, tr).filter(|v| *v > 0.0 && v.is_finite())?;
    match crate::convert::home_money()? {
        Thing::Money(c) => Some((v, c)),
        _ => None,
    }
}
fn paid(v: &[(f64, String)], tr: bool) -> String {
    v.iter().map(|(n, c)| crate::convert::money_said(*n, c, tr)).collect::<Vec<_>>().join(" + ")
}
fn spent_on(all: &[Kept], what: &str, days: std::ops::RangeInclusive<i64>) -> Vec<(f64, String)> {
    sums(all.iter().filter(|k| days.contains(&day_of(k.at))).filter_map(|k| match &k.what {
        What::Spent { v, cur, on } if about(what, on) => Some((*v, cur.as_str())),
        _ => None,
    }))
}

pub(super) fn spend_add(amount: &str, on: &str, tr: bool) -> Option<R> {
    let (v, cur) = money(amount, tr)?;
    let on = on.trim().trim_matches(['.', '!', '"']).to_string();
    let said = crate::convert::money_said(v, cur, tr);
    let r = kept(What::Spent { v, cur: cur.into(), on: on.clone() }, t(&format!("Harcama: {said}"), &format!("Spent: {said}")));
    let day = today();
    let of = if on.is_empty() { String::new() } else { format!(" ({on})") };
    Some(r.map(|_| {
        let sum = paid(&spent_on(&keeps::all(), "", day..=day), tr);
        l(tr, &format!("Yazdım: {said}{of}. Bugünkü toplam {sum}."), &format!("Noted: {said}{of}. Today's total is {sum}."))
    }))
}

/// The days that are asked about, and what they are called: "bu ay", "geçen hafta", "dün", "last month". None said: this month.
pub(super) fn days_asked(said: &str, today: i64, tr: bool) -> Option<(i64, i64, String)> {
    let low = norm(said);
    let has = |w: &[&str]| w.iter().any(|x| low.split(|c: char| !c.is_alphanumeric()).any(|y| y.starts_with(x)));
    let (y, m, _) = civil_from_days(today);
    let last = has(&["gecen", "onceki", "last", "previous"]);
    let name = |a: &str, b: &str| l(tr, a, b);
    let week = today - weekday_of(today);
    let (py, pm) = if m == 1 { (y - 1, 12) } else { (y, m - 1) };
    Some(if low.trim().is_empty() {
        (days_from_civil(y, m, 1), today, name("Bu ay", "This month"))
    } else if has(&["hepsi", "toplam", "simdiye", "ever", "all"]) && !has(&["ay", "hafta", "yil", "month", "week", "year"]) {
        (0, today, name("Şimdiye kadar", "So far"))
    } else if has(&["hafta", "week"]) {
        if last { (week - 7, week - 1, name("Geçen hafta", "Last week")) } else { (week, today, name("Bu hafta", "This week")) }
    } else if low.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "ay" | "ayki" | "ayin" | "ayda" | "month")) {
        if last { (days_from_civil(py, pm, 1), days_from_civil(y, m, 1) - 1, name("Geçen ay", "Last month")) } else { (days_from_civil(y, m, 1), today, name("Bu ay", "This month")) }
    } else if low.split(|c: char| !c.is_alphanumeric()).any(|w| matches!(w, "yil" | "yilki" | "sene" | "senenin" | "yilin" | "year")) {
        if last { (days_from_civil(y - 1, 1, 1), days_from_civil(y, 1, 1) - 1, name("Geçen yıl", "Last year")) } else { (days_from_civil(y, 1, 1), today, name("Bu yıl", "This year")) }
    } else {
        // a day by its name is one that is over: "pazartesi", "3 Aralık"
        let d = match date_of(said)? {
            d if d <= 0 => today + d,
            d if d < 7 && !low.contains(|c: char| c.is_ascii_digit()) => today + d - 7,
            d => {
                let (_, m, dd) = civil_from_days(today + d);
                days_from_civil(y, m, dd) - if days_from_civil(y, m, dd) > today { 365 } else { 0 }
            }
        };
        let (_, m, dd) = civil_from_days(d);
        (d, d, match today - d { 0 => name("Bugün", "Today"), 1 => name("Dün", "Yesterday"), _ => day_month(m, dd, tr) })
    })
}
pub(super) fn spend_total(day: &str, on: &str, tr: bool) -> Option<R> {
    let (from, to, name) = days_asked(day, today(), tr)?;
    let v = spent_on(&keeps::all(), on, from..=to);
    let of = if on.trim().is_empty() { String::new() } else { format!(" ({})", on.trim()) };
    Some(Ok(if v.is_empty() {
        l(tr, &format!("{name} için yazılmış harcama yok{of}."), &format!("{name}{of}: nothing is noted."))
    } else {
        l(tr, &format!("{name}{of}: {}.", paid(&v, tr)), &format!("{name}{of}: {}.", paid(&v, tr)))
    }))
}

/* ---- birthdays ---- */

/// How many days are left until the next one (0 is today), and the age then; 0 when the year is not known.
pub(super) fn next_one(month: u32, day: u32, year: i64, today: i64) -> (i64, i64) {
    let (y, ..) = civil_from_days(today);
    // (the 29th of February is the 1st of March in the years without one)
    let on = |y: i64| days_from_civil(y, month, day);
    let y = if on(y) >= today { y } else { y + 1 };
    (on(y) - today, if year > 0 { y - year } else { 0 })
}
pub(super) fn born_on(said: &str, today: i64) -> Option<(u32, u32, i64)> {
    let (now, ..) = civil_from_days(today);
    let year = said.split(|c: char| !c.is_ascii_digit()).filter(|w| w.len() == 4).find_map(|w| w.parse::<i64>().ok()).filter(|y| (1900..=now).contains(y));
    let rest = match year {
        Some(y) => said.replace(&y.to_string(), " "),
        None => said.to_string(),
    };
    let rest = rest.split_whitespace().filter(|w| !matches!(norm(w).as_str(), "dogumlu" | "yilinda")).collect::<Vec<_>>().join(" ");
    let (_, m, d) = civil_from_days(today + days::span(&rest, today).filter(|s| s.0 == s.1 && s.0 >= 0)?.0);
    Some((m, d, year.unwrap_or(0)))
}
fn left_said(n: i64, tr: bool) -> String {
    match n {
        0 => l(tr, "bugün", "today"),
        1 => l(tr, "yarın", "tomorrow"),
        n => l(tr, &format!("{n} gün sonra"), &format!("in {n} days")),
    }
}
pub(super) fn birthday_add(who: &str, day: &str, tr: bool) -> Option<R> {
    let (month, d, year) = born_on(day, today())?;
    let who = title_case(who);
    let r = kept(What::Born { who: who.clone(), month, day: d, year, told: 0 }, t(&format!("Doğum günü: {who}"), &format!("Birthday: {who}")));
    let (left, _) = next_one(month, d, year, today());
    let (on, left) = (day_month(month, d, tr), left_said(left, tr));
    Some(r.map(|_| l(tr, &format!("Yazdım: {who}, {on} ({left}). Günü gelince söylerim."), &format!("Noted: {who}, {on} ({left}). I'll tell you on the day."))))
}
pub(super) fn birthday_next(who: &str, tr: bool) -> R {
    let day = today();
    let mut v: Vec<(i64, String)> = keeps::all().iter().filter_map(|k| match &k.what {
        What::Born { who: w, month, day: d, year, .. } if about(who, w) => {
            let (left, age) = next_one(*month, *d, *year, day);
            let age = if age > 0 { l(tr, &format!(", {age} yaşına giriyor"), &format!(", turning {age}")) } else { String::new() };
            Some((left, format!("{w}: {} ({}{age})", day_month(*month, *d, tr), left_said(left, tr))))
        }
        _ => None,
    }).collect();
    v.sort();
    Ok(if v.is_empty() {
        let who = who.trim();
        if who.is_empty() { l(tr, "Henüz bir doğum günü söylemedin.", "You haven't told me any birthdays yet.") } else { l(tr, &format!("{who} için doğum günü söylememiştin."), &format!("You haven't told me a birthday for {who}.")) }
    } else {
        v.into_iter().take(3).map(|x| x.1 + ".").collect::<Vec<_>>().join("\n")
    })
}

/// The birthdays of today that were not told of yet: (its number, what is said).
fn born_today(all: &[Kept], today: i64, tr: bool) -> Vec<(u64, String)> {
    all.iter().filter_map(|k| match &k.what {
        What::Born { who, month, day, year, told } if *told != today => match next_one(*month, *day, *year, today) {
            (0, age) => Some((k.id, if age > 0 { l(tr, &format!("{who} bugün {age} yaşına giriyor."), &format!("{who} turns {age} today.")) } else { l(tr, &format!("Bugün doğum günü: {who}."), &format!("It is {who}'s birthday today.")) })),
            _ => None,
        },
        _ => None,
    }).collect()
}
/// Looks once an hour whether it is somebody's birthday, and says so from nine in the morning on, once.
pub(crate) fn watch(app: tauri::AppHandle) {
    let _ = std::thread::Builder::new().name("birthdays".into()).spawn(move || loop {
        let now = local_now();
        if now.rem_euclid(86_400_000) >= 9 * 3_600_000 {
            for (id, said) in born_today(&keeps::all(), today(), crate::tools::tr()) {
                crate::messages::own(&app, &t("Doğum günü", "Birthday"), &said);
                keeps::told(id, today());
            }
        }
        std::thread::sleep(Duration::from_secs(3600));
    });
}

/* ---- the morning ---- */

/// The weather, the calendar, the to-dos, who wrote and whose birthday it is. What cannot be looked at is said to be so.
pub(super) fn brief(tr: bool) -> R {
    let mut out = vec![];
    out.push(crate::tools::weather_days("", 0, 0).unwrap_or_else(|e| l(tr, &format!("Hava durumu alınamadı: {e}"), &format!("The weather could not be had: {e}"))));
    out.push(if crate::mcp::has("calendar") {
        l(tr, "Takvimin için “takvimimde ne var” de; bu özete girmiyor.", "Ask “what is on my calendar” for your calendar; it is not part of this summary.")
    } else {
        l(tr, "Takvim bağlı değil.", "No calendar is connected.")
    });
    let end = (today() + 1) * 86_400_000;
    let todos: Vec<(bool, String)> = crate::notes::todos().into_iter().filter(|x| !x.done).map(|x| (x.due.is_some_and(|d| local_in(None, d as i64) < end), x.text)).collect();
    out.push(todos_said(&todos, tr));
    let since = crate::notes::now().saturating_sub(12 * 3_600_000);
    let from: Vec<String> = crate::inbox::inbox_list().into_iter().filter(|m| m.time >= since && m.app != "FoolMoon").map(|m| if m.from.is_empty() { m.app } else { m.from }).collect();
    out.push(messages_said(&from, tr));
    let all = keeps::all();
    let born: Vec<&str> = all.iter().filter_map(|k| match &k.what {
        What::Born { who, month, day, year, .. } if next_one(*month, *day, *year, today()).0 == 0 => Some(who.as_str()),
        _ => None,
    }).collect();
    if !born.is_empty() {
        out.push(l(tr, &format!("Bugün doğum günü: {}.", born.join(", ")), &format!("Birthday today: {}.", born.join(", "))));
    }
    Ok(out.join("\n"))
}
fn todos_said(v: &[(bool, String)], tr: bool) -> String {
    if v.is_empty() {
        return l(tr, "Yapılacak bir şey yok.", "Nothing is on your to-do list.");
    }
    let mut first: Vec<&(bool, String)> = v.iter().collect();
    first.sort_by_key(|x| !x.0);
    let names = first.iter().take(3).map(|x| cut(&x.1, 60)).collect::<Vec<_>>().join(", ");
    let more = v.len().saturating_sub(3);
    let due = v.iter().filter(|x| x.0).count();
    let due = if due > 0 { l(tr, &format!(" ({due} tanesinin günü geldi)"), &format!(" ({due} due)")) } else { String::new() };
    let more = if more > 0 { l(tr, &format!(" ve {more} iş daha"), &format!(" and {more} more")) } else { String::new() };
    l(tr, &format!("Yapılacaklar{due}: {names}{more}."), &format!("To do{due}: {names}{more}."))
}
fn messages_said(from: &[String], tr: bool) -> String {
    if from.is_empty() {
        return l(tr, "Yeni mesaj yok.", "No new messages.");
    }
    let mut who: Vec<&String> = vec![];
    from.iter().for_each(|f| if !who.contains(&f) { who.push(f) });
    let more = who.len().saturating_sub(4);
    let names = who.iter().take(4).map(|s| cut(s, 40)).collect::<Vec<_>>().join(", ");
    let more = if more > 0 { l(tr, &format!(" ve {more} kişi daha"), &format!(" and {more} more")) } else { String::new() };
    l(tr, &format!("{} yeni mesaj var: {names}{more}.", from.len()), &format!("{} new messages: {names}{more}.", from.len()))
}

/* ---- said in so many words ---- */

/// What needs no model to be understood: the everyday ways of asking for these. (job, its parts)
pub(super) fn rule(text: &str) -> Option<(&'static str, Vec<(&'static str, String)>)> {
    let raw = text.trim().trim_end_matches(['.', '!', '?']).trim();
    let low = norm(raw).replace('’', "'");
    // the words as they were written, for the parts
    let of = |from: usize, to: usize| raw.split_whitespace().skip(from).take(to.saturating_sub(from)).collect::<Vec<_>>().join(" ").trim_matches([',', ':', '"', '“', '”']).to_string();
    let w: Vec<&str> = low.split_whitespace().map(|x| x.trim_matches([',', ':', '"', '“', '”'])).collect();
    let n = w.len();
    let is = |l: &[&str]| l.contains(&low.as_str());
    if n == 0 || n > 16 {
        return None;
    }
    if is(&["sabah ozeti", "gunun ozeti", "gunluk ozet", "gunumu ozetle", "gunu ozetle", "bugunu ozetle", "sabah ozetini ver", "gunun ozetini ver", "morning brief", "daily brief", "daily briefing", "brief me", "give me my morning brief"]) {
        return Some(("day.brief", vec![]));
    }
    /* the screen */
    if is(&["ekrani sakla", "bu ekrani sakla", "ekrandakini sakla", "ekrandakini hatirla", "bu ekrani hatirla", "ekrani hatirla", "keep this screen", "keep the screen", "remember this screen", "remember what is on the screen", "remember what's on the screen"]) {
        return Some(("moon.keep_screen", vec![]));
    }
    // "ekranı fatura diye sakla", "keep this screen as invoice"
    if n >= 4 && matches!(w[n - 1], "sakla" | "kaydet" | "hatirla") && matches!(w[n - 2], "diye" | "olarak" | "adiyla") {
        let from = match (w[0], w[1]) { ("bu" | "su", "ekrani") => 2, ("ekrani" | "ekrandakini", _) => 1, _ => 0 };
        if from > 0 && from < n - 2 {
            return Some(("moon.keep_screen", vec![("about", of(from, n - 2))]));
        }
    }
    if n >= 5 && matches!(w[..4], ["keep" | "remember" | "save", "this" | "the", "screen", "as"]) {
        return Some(("moon.keep_screen", vec![("about", of(4, n))]));
    }
    // "sana wifi şifresi hakkında ne söylemiştim", "what did I tell you about the wifi", "ekrandan sakladıklarım"
    if is(&["ekrandan sakladiklarim", "ekrandan ne sakladim", "neler sakladin", "sana neler soylemistim", "what did i tell you", "what have you kept"]) {
        return Some(("moon.recall", vec![]));
    }
    let told = w.contains(&"sana") && matches!(w[n - 1], "soylemistim" | "demistim");
    let kept = w.contains(&"ekrandan") && w.iter().any(|x| x.starts_with("sakladig"));
    if (told || kept) && !words_of(&low).is_empty() {
        return Some(("moon.recall", vec![("about", raw.to_string())]));
    }
    for p in ["what did i tell you about ", "do you remember what i said about ", "what did i say about "] {
        if let Some(rest) = low.strip_prefix(p) {
            return Some(("moon.recall", vec![("about", of(n - rest.split_whitespace().count(), n))]));
        }
    }
    /* the last minutes */
    if n >= 3 && w[0] == "son" && matches!(w[n - 1], "kaydet" | "sakla" | "kaydeder") && w[1..n - 1].iter().any(|x| x.starts_with("saniye") || x.starts_with("dakika")) {
        return Some(("shot.replay", vec![("for", of(0, n - 1))]));
    }
    if n >= 4 && matches!(w[..3], ["save" | "keep" | "clip", "the", "last"]) && w[3..].iter().any(|x| x.starts_with("second") || x.starts_with("minute")) {
        return Some(("shot.replay", vec![("for", of(3, n))]));
    }
    if is(&["tekrar kaydini ac", "tekrar kaydi ac", "anlik tekrari ac", "turn on instant replay", "instant replay on"]) {
        return Some(("shot.replay_on/on", vec![]));
    }
    if is(&["tekrar kaydini kapat", "tekrar kaydi kapat", "anlik tekrari kapat", "turn off instant replay", "instant replay off"]) {
        return Some(("shot.replay_on/off", vec![]));
    }
    /* habits */
    if is(&["aliskanliklarim", "aliskanliklarim nasil", "aliskanliklarimi goster", "aliskanliklarimi soyle", "my habits", "show my habits", "how are my habits"]) {
        return Some(("habit.show", vec![]));
    }
    // "bugün 2 bardak su içtim, yaz", "30 dakika koştum yaz", "log 2 glasses of water"
    const UNITS: &[&str] = &["bardak", "fincan", "litre", "dakika", "saat", "sayfa", "km", "kilometre", "adim", "tane", "set", "tekrar"];
    let end = match w[..] { [.., "yaz" | "kaydet"] => n - 1, [.., "not", "et" | "al"] => n - 2, _ => 0 };
    let from = usize::from(w[0] == "bugun");
    if end >= from + 3 && w[from].starts_with(|c: char| c.is_ascii_digit()) && UNITS.contains(&w[from + 1]) {
        let habit = match w[end - 1] {
            "ictim" | "okudum" | "yaptim" | "calistim" | "cozdum" | "cektim" if end > from + 3 => Some(of(from + 2, end - 1)),
            "kostum" if end == from + 3 => Some("koşu".into()),
            "yurudum" if end == from + 3 => Some("yürüyüş".into()),
            "yuzdum" if end == from + 3 => Some("yüzme".into()),
            _ => None,
        };
        if let Some(h) = habit {
            return Some(("habit.log", vec![("habit", h), ("amount", of(from, from + 2))]));
        }
    }
    if n >= 5 && w[0] == "log" && w[1].starts_with(|c: char| c.is_ascii_digit()) && w[3] == "of" {
        return Some(("habit.log", vec![("habit", of(4, n)), ("amount", of(1, 3))]));
    }
    /* spending */
    let spend = |x: &str| matches!(x, "harcadim" | "odedim");
    if n >= 2 && (spend(w[n - 1]) || (spend(w[n - 2]) && matches!(w[n - 1], "yaz" | "not"))) {
        let end = if spend(w[n - 1]) { n - 1 } else { n - 2 };
        if w[..end].iter().any(|x| matches!(*x, "kadar" | "kac" | "ne")) {
            if !w[..end].contains(&"kadar") {
                return None;
            }
            // "bu ay markete ne kadar harcadım"
            let cut = w.iter().position(|x| *x == "ne").unwrap_or(end);
            let day = match w.first().copied() { Some("bu" | "gecen") if cut >= 2 => 2, Some("bugun" | "dun") => 1, _ => 0 };
            return Some(("spend.total", vec![("day", of(0, day)), ("for", of(day, cut))]));
        }
        // the longest run of words that is money; the rest is what it was for
        let (from, to) = (0..end).flat_map(|a| (a + 1..=end).map(move |b| (a, b))).filter(|&(a, b)| w[a].starts_with(|c: char| c.is_ascii_digit()) && money_named(&of(a, b), true)).min_by_key(|(a, b)| b - a)?;
        let rest: Vec<String> = [of(0, from), of(to, end)].into_iter().filter(|s| !s.is_empty() && !matches!(norm(s).as_str(), "bugun" | "ben")).collect();
        // ("dün 50 lira harcadım" is not of today, and is not written down as if it were)
        if rest.iter().any(|r| words_of(r).iter().any(|x| matches!(x.as_str(), "dun" | "gecen" | "once" | "yarin"))) {
            return None;
        }
        return Some(("spend.add", vec![("amount", of(from, to)), ("for", rest.join(" ").trim_start_matches("bugün ").to_string())]));
    }
    if n >= 4 && w[0] == "i" && w[1] == "spent" {
        let on = w.iter().position(|x| matches!(*x, "on" | "for")).unwrap_or(n);
        if money_named(&of(2, on), false) && !low.contains("yesterday") && !low.contains("last ") {
            return Some(("spend.add", vec![("amount", of(2, on)), ("for", of(on + 1, n))]));
        }
    }
    if let Some(rest) = low.strip_prefix("how much did i spend") {
        let rest = rest.trim();
        let (on, day) = match rest.strip_prefix("on ") {
            Some(r) => ["this month", "last month", "this week", "last week", "this year", "today", "yesterday"].iter().find_map(|d| r.strip_suffix(d).map(|o| (o.trim().to_string(), d.to_string()))).unwrap_or((r.to_string(), String::new())),
            None => (String::new(), rest.to_string()),
        };
        return Some(("spend.total", vec![("day", day), ("for", on)]));
    }
    /* birthdays */
    if is(&["dogum gunleri", "siradaki dogum gunu", "siradaki dogum gunu kimin", "whose birthday is next", "birthdays", "upcoming birthdays"]) {
        return Some(("birthday.next", vec![]));
    }
    // "Ayşe'nin doğum günü ne zaman", "Ayşe'nin doğum günü 12 Mart"
    if let Some(i) = (1..n.saturating_sub(1)).find(|&i| w[i] == "dogum" && w[i + 1].starts_with("gunu")) {
        let who = stem(&of(0, i));
        let rest = of(i + 2, n);
        let r = norm(&rest);
        if i <= 3 && !w[..i].iter().any(|x| matches!(*x, "benim" | "bugun" | "yarin" | "kimin")) {
            if matches!(r.as_str(), "ne zaman" | "ne zamandi" | "hangi gun") {
                return Some(("birthday.next", vec![("who", who)]));
            }
            if r.contains(|c: char| c.is_ascii_digit()) && born_on(&rest, today()).is_some() {
                return Some(("birthday.add", vec![("who", who), ("day", rest)]));
            }
        }
    }
    if let Some((who, rest)) = low.split_once("'s birthday is ") {
        let k = who.split_whitespace().count();
        if k <= 3 && !who.starts_with("when") && rest.contains(|c: char| c.is_ascii_digit()) && born_on(rest, today()).is_some() {
            return Some(("birthday.add", vec![("who", stem(&of(0, k))), ("day", of(k + 2, n))]));
        }
    }
    if let Some(who) = low.strip_prefix("when is ").and_then(|r| r.strip_suffix("'s birthday")) {
        let k = who.split_whitespace().count();
        return Some(("birthday.next", vec![("who", stem(&of(2, 2 + k)))]));
    }
    None
}
/// Is money itself named, and nothing beside it?
fn money_named(s: &str, tr: bool) -> bool {
    let low = norm(s);
    crate::convert::amounts(s, tr).iter().any(|a| matches!(a.thing, crate::convert::Thing::Money(_))) && low.contains(|c: char| !(c.is_ascii_digit() || c.is_whitespace() || matches!(c, '.' | ',')))
}

/// "Düşünen modele sor: …", "iyice düşün: …", "think hard about …": what is to be thought over, past everything that is quick.
pub(super) fn to_think(text: &str) -> Option<String> {
    let first = ["dusunen modele sor", "buyuk modele sor", "iyice dusun", "derin dusun", "ask the thinking model", "ask the big model", "think hard about", "think hard", "think carefully about", "think carefully"];
    let last = ["dusunen modele sor", "buyuk modele sor", "diye iyice dusun", "iyice dusun"];
    let q = after(text, &first).or_else(|| before(text, &last))?;
    let q = q.trim().trim_start_matches([':', ',', '-']).trim();
    (q.split_whitespace().count() >= 2).then(|| q.to_string())
}

#[cfg(test)]
#[path = "kept_tests.rs"]
mod tests;

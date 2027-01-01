//! Son tarih yakalayıcı: a PDF that has just come into the Downloads folder is read on this PC, and when it names a day something has
//! to be handed in, paid or sat by, the notch offers to remind of it. Nothing is set without a press.

use crate::intent::{civil_from_days, days_from_civil, local_in, norm, parse_local};
use crate::messages::Message;
use crate::tools::t;
use crate::Lock;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use tauri::AppHandle;

/// Pages that are read; each takes about half a second.
const PAGES: u32 = 6;
const MOST: usize = 3;
const DAY: u64 = 86_400_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Due {
    /// Unix ms; the end of the day when no time was named.
    at: u64,
    timed: bool,
    /// What it is for, in the paper's own words.
    what: String,
}

/* ---------- finding them ---------- */

const MONTHS: [&[&str]; 12] = [
    &["ocak", "january", "jan"],
    &["subat", "february", "feb"],
    &["mart", "march", "mar"],
    &["nisan", "april", "apr"],
    &["mayis", "may"],
    &["haziran", "june", "jun"],
    &["temmuz", "july", "jul"],
    &["agustos", "august", "aug"],
    &["eylul", "september", "sept", "sep"],
    &["ekim", "october", "oct"],
    &["kasim", "november", "nov"],
    &["aralik", "december", "dec"],
];
/// What makes a day one to be reminded of.
const DUE: [&str; 30] = [
    "son tarih", "son teslim", "teslim tarih", "teslim gun", "teslim edil", "teslimi", "son gun", "son basvuru", "basvuru tarih", "son odeme", "bitis tarih", "en gec", "tarihine kadar", "gunune kadar", "sinav tarih", "sinavi", "son kayit",
    "deadline", "due date", "due on", "due by", "due:", "is due", "submit by", "no later than", "last day", "closing date", "apply by", "exam date", "pay by",
];

fn month(w: &str) -> Option<u32> {
    let w = w.split('\'').next().unwrap_or(w);
    MONTHS.iter().position(|m| m.iter().any(|n| w == *n || (n.len() > 3 && w.strip_prefix(n).is_some_and(|e| ["a", "e", "da", "de", "ta", "te", "i", "in"].contains(&e))))).map(|i| i as u32 + 1)
}

/// Year, month, day.
type Date = (i64, u32, u32);

fn real(y: i64, m: u32, d: u32) -> Option<Date> {
    // (the 31st of February is the 3rd of March)
    ((1..=12).contains(&m) && (1..=31).contains(&d) && (2000..2100).contains(&y) && civil_from_days(days_from_civil(y, m, d)) == (y, m, d)).then_some((y, m, d))
}

/// "15.01.2027", "2027-01-15", "1/15/2027" where the month is written first.
fn numbers(w: &str, month_first: bool) -> Option<Date> {
    let p: Vec<&str> = w.split(['.', '/', '-']).collect();
    let [a, b, c] = p[..] else { return None };
    let n = |s: &str| (!s.is_empty() && s.len() <= 4).then(|| s.parse::<i64>().ok()).flatten();
    let (x, y, z) = (n(a)?, n(b)?, n(c)?);
    if a.len() == 4 {
        return real(x, y as u32, z as u32);
    }
    let year = match c.len() { 4 => z, 2 => 2000 + z, _ => return None };
    let (d, m) = if w.contains('/') && month_first && y <= 31 && x <= 12 { (y, x) } else { (x, y) };
    real(year, m as u32, d as u32)
}

/// The days a line names, and an hour when it has one. A day without a year is the next one. Pure.
fn days(line: &str, today: Date, month_first: bool) -> Vec<(Date, Option<(u32, u32)>)> {
    let n = norm(line);
    let w: Vec<&str> = n.split(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '(' | ')' | '[' | ']' | '|' | '–' | '—')).map(|x| x.trim_matches(|c: char| !c.is_alphanumeric())).filter(|x| !x.is_empty()).collect();
    // ("1-15 ocak": the last day of it; "15th")
    let day = |s: &str| {
        let s = s.rsplit('-').next().unwrap_or(s);
        let s = ["th", "st", "nd", "rd"].iter().find_map(|e| s.strip_suffix(e)).unwrap_or(s);
        (s.len() <= 2).then(|| s.parse::<u32>().ok()).flatten().filter(|d| (1..=31).contains(d))
    };
    let year = |s: Option<&&str>| s.and_then(|s| s.split('\'').next()).filter(|s| s.len() == 4).and_then(|s| s.parse::<i64>().ok()).filter(|y| (2000..2100).contains(y));
    let next = |m: u32, d: u32| {
        let y = today.0 + i64::from((m, d) < (today.1, today.2));
        real(y, m, d)
    };
    let mut out = Vec::new();
    for i in 0..w.len() {
        let got = numbers(w[i].split('\'').next().unwrap_or(w[i]), month_first).map(|d| (d, i + 1)).or_else(|| {
            let m = month(w[i])?;
            if let Some(d) = i.checked_sub(1).and_then(|j| day(w[j])) {
                let y = year(w.get(i + 1));
                return Some((y.map_or_else(|| next(m, d), |y| real(y, m, d))?, i + 1 + usize::from(y.is_some())));
            }
            let d = day(w.get(i + 1)?)?;
            let y = year(w.get(i + 2));
            Some((y.map_or_else(|| next(m, d), |y| real(y, m, d))?, i + 2 + usize::from(y.is_some())))
        });
        let Some((d, after)) = got else { continue };
        // the hour stands close behind it
        let time = (after..w.len().min(after + 5)).find_map(|j| {
            let s = w[j].split('\'').next()?;
            let (h, m) = s.split_once(':').or_else(|| s.split_once('.').filter(|_| matches!(w[j - 1], "saat" | "at" | "by")))?;
            let (h, m) = (h.parse::<u32>().ok()?, m.get(..2)?.parse::<u32>().ok()?);
            let late = m < 60 && h < 12 && (w.get(j + 1) == Some(&"pm") || s.ends_with("pm"));
            (h < 24 && m < 60).then_some((if late { h + 12 } else { h }, m))
        });
        out.push((d, time));
    }
    out
}

/// The days still to come that something is due on, soonest first. Pure but for the time zone.
fn find(text: &str, now: u64, month_first: bool) -> Vec<Due> {
    let today = civil_from_days(local_in(None, now as i64).div_euclid(DAY as i64));
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let says = |l: &str| {
        let n = norm(l).split_whitespace().collect::<Vec<_>>().join(" ");
        DUE.iter().any(|d| n.contains(d))
    };
    let mut out: Vec<Due> = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        let before = i.checked_sub(1).map(|j| lines[j]).unwrap_or_default();
        // in a table the words stand above or before the day
        let what = if says(l) { l } else if says(before) && days(before, today, month_first).is_empty() { before } else { continue };
        for ((y, m, d), time) in days(l, today, month_first) {
            let (h, mi) = time.unwrap_or((23, 59));
            let Some(at) = parse_local(&format!("{y}-{m}-{d} {h}:{mi:02}")) else { continue };
            if at > now + 3_600_000 && at < now + 400 * DAY && !out.iter().any(|o| o.at.abs_diff(at) < DAY / 2) {
                out.push(Due { at, timed: time.is_some(), what: what.chars().take(90).collect() });
            }
        }
    }
    out.sort_by_key(|d| d.at);
    out.truncate(MOST);
    out
}

/// When to ring for it: at nine the day before, else at nine that day, else an hour before. Pure but for the time zone.
fn ring(at: u64, now: u64) -> u64 {
    let day = local_in(None, at as i64).div_euclid(DAY as i64);
    let nine = |d: i64| {
        let (y, m, d) = civil_from_days(d);
        parse_local(&format!("{y}-{m}-{d} 9:00"))
    };
    [nine(day - 1), nine(day)].into_iter().flatten().find(|r| *r > now && *r < at).unwrap_or(at.saturating_sub(3_600_000).max(now + 60_000))
}

/* ---------- the folder ---------- */

fn pdfs(dir: &Path) -> HashSet<PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pdf"))).collect()
}

/// Waits for changes in the Downloads folder; asleep until there is one.
pub fn init(app: AppHandle) {
    std::thread::spawn(move || {
        use windows::core::HSTRING;
        use windows::Win32::Foundation::{INVALID_HANDLE_VALUE, WAIT_OBJECT_0};
        use windows::Win32::Storage::FileSystem::{FindFirstChangeNotificationW, FindNextChangeNotification, FILE_NOTIFY_CHANGE_FILE_NAME};
        use windows::Win32::System::Threading::{WaitForSingleObject, INFINITE};
        let dir = crate::tools::downloads();
        let Ok(h) = (unsafe { FindFirstChangeNotificationW(&HSTRING::from(dir.as_os_str()), false, FILE_NOTIFY_CHANGE_FILE_NAME) }) else { return };
        if h == INVALID_HANDLE_VALUE {
            return;
        }
        let mut seen = pdfs(&dir);
        while unsafe { WaitForSingleObject(h, INFINITE) } == WAIT_OBJECT_0 {
            // (a browser keeps the place first and gives the file its name when it is whole)
            std::thread::sleep(Duration::from_millis(1500));
            let now = pdfs(&dir);
            for p in now.iter().filter(|p| !seen.contains(*p)) {
                if !crate::settings::stored().no_dues {
                    look(&app, p);
                }
            }
            seen = now;
            if unsafe { FindNextChangeNotification(h) }.is_err() {
                return;
            }
        }
    });
}

/// Until it stops growing, two minutes at most.
fn whole(p: &Path) -> bool {
    let size = || std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    let mut was = size();
    (0..120).any(|_| {
        std::thread::sleep(Duration::from_secs(1));
        let now = size();
        let done = now > 0 && now == was && std::fs::File::open(p).is_ok();
        was = now;
        done
    })
}

static SHOWN: Mutex<Option<HashMap<u64, Vec<Due>>>> = Mutex::new(None);

fn look(app: &AppHandle, p: &Path) {
    if !whole(p) {
        return;
    }
    let Ok(text) = crate::tools::pdf_pages(p, PAGES) else { return };
    let turkish = crate::tools::tr() || text.contains(['ğ', 'ş', 'ı', 'İ']);
    let l = find(&text, crate::notes::now(), !turkish);
    let Some(first) = l.first() else { return };
    let more = match l.len() - 1 { 0 => String::new(), n => t(&format!(" (+{n} tarih)"), &format!(" (+{n} more)")) };
    let m = Message {
        id: crate::messages::next_id(),
        app: t("Son tarih", "Deadline"),
        from: p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        text: format!("{}{more}: {}", when(first), first.what),
        time: crate::notes::now(),
        buttons: vec![t("Hatırlat", "Remind me"), t("Gerek yok", "No need")],
        ..Default::default()
    };
    SHOWN.guard().get_or_insert_default().insert(m.id, l);
    crate::inbox::add(app, m, crate::inbox::Way::Due, true);
}

fn when(d: &Due) -> String {
    let s = crate::intent::local_text(d.at);
    if d.timed { s } else { s.trim_end_matches("23:59").trim().to_string() }
}

/// The button on the notice: 0 puts them on the to-do list and sets a reminder for each.
pub fn press(app: &AppHandle, id: u64, index: usize) -> Result<(), String> {
    let l = SHOWN.guard().as_mut().and_then(|m| m.remove(&id)).ok_or("gone")?;
    if index == 0 {
        for d in l {
            crate::notes::add_todo(&d.what, Some(d.at));
            crate::system::start_alarm(app, ring(d.at, crate::notes::now()), &format!("{} · {}", d.what, when(&d)));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TODAY: (i64, u32, u32) = (2027, 1, 1);

    #[test]
    fn a_day_is_read_however_it_is_written() {
        let one = |s: &str| days(s, TODAY, false).first().copied();
        for s in ["Son teslim: 15 Ocak 2027", "15.01.2027", "en geç 15/01/2027'ye kadar", "2027-01-15", "January 15, 2027", "15th January 2027", "1-15 Ocak 2027", "15 Ocak'a kadar", "Jan 15"] {
            assert_eq!(one(s), Some(((2027, 1, 15), None)), "{s}");
        }
        assert_eq!(one("15 Ocak 2027 saat 17.00"), Some(((2027, 1, 15), Some((17, 0)))));
        assert_eq!(one("15 Ocak 2027 Cuma, 23:59'a kadar"), Some(((2027, 1, 15), Some((23, 59)))));
        assert_eq!(one("January 15 at 5:30 pm"), Some(((2027, 1, 15), Some((17, 30)))));
        assert_eq!(days("1/15/2027", TODAY, true), [((2027, 1, 15), None)]);
        assert_eq!(days("due 02/03/2027", TODAY, true), [((2027, 2, 3), None)]);
        // a day that has gone by is next year's
        assert_eq!(days("3 Mart", (2027, 6, 1), false), [((2028, 3, 3), None)]);
        for s in ["31 Şubat 2027", "sürüm 1.2.3", "192.168.1.1", "may be 15 of them", "5 marttan", "bölüm 12"] {
            assert_eq!(one(s), None, "{s}");
        }
    }

    #[test]
    fn only_a_day_something_is_due_on_is_offered() {
        let now = parse_local("2027-01-01 12:00").unwrap();
        let text = "FİZİK ÖDEVİ\nYayın tarihi: 1 Ocak 2027\nÖdevin son teslim tarihi 15 Ocak 2027 saat 23:59.\nDersler 20 Ocak 2027'de başlar.\nSon başvuru\n10.02.2027\nSon ödeme: 3 Aralık 2026";
        let l = find(text, now, false);
        assert_eq!(l.iter().map(|d| d.at).collect::<Vec<_>>(), [parse_local("2027-01-15 23:59").unwrap(), parse_local("2027-02-10 23:59").unwrap()]);
        assert!(l[0].timed && !l[1].timed && l[1].what == "Son başvuru", "{l:?}");
        assert!(find("Invoice 15 January 2027\nThank you", now, false).is_empty());
        assert_eq!(find("The report is due on January 15, 2027", now, true).len(), 1);
    }

    #[test]
    fn it_rings_the_day_before_or_as_early_as_it_still_can() {
        let at = |s: &str| parse_local(s).unwrap();
        let due = at("2027-01-15 23:59");
        assert_eq!(ring(due, at("2027-01-01 12:00")), at("2027-01-14 9:00"));
        assert_eq!(ring(due, at("2027-01-14 12:00")), at("2027-01-15 9:00"));
        assert_eq!(ring(due, at("2027-01-15 12:00")), at("2027-01-15 22:59"));
    }

    /// A paper made here is read the way one from the web is. `FM_PDF` names it.
    #[test]
    #[ignore]
    fn a_paper_is_read() {
        let Some(p) = std::env::var_os("FM_PDF") else { return };
        let text = crate::tools::pdf_pages(Path::new(&p), PAGES).unwrap();
        let l = find(&text, crate::notes::now(), false);
        println!("{l:?}");
        assert!(!l.is_empty(), "{text}");
    }
}

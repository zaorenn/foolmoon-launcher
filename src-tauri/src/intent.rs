//! Quick voice commands that need no model: timers, alarms, reminders, notes, to-dos and the
//! plain media commands (pause, resume, next, previous, volume, what is playing).
//!
//! MoonAgent tries these first, so "10 dakika sonra haber ver", "wake me up at 7:30",
//! "yapılacaklara süt ekle" or "videoyu durdur" work instantly, the same way every time, and even
//! when no local model is installed. Anything that does not clearly match goes on to the model.

pub(crate) mod aim;
mod days;
mod free;
mod jobs;
pub(crate) mod said;
pub(crate) mod tabs;

use crate::settings::VoiceCmd;
use crate::system::Timer;

#[derive(Debug, PartialEq)]
pub enum Intent {
    /// A tool with all it needs, read from the shape of the sentence (aim.rs).
    Plain(&'static str, serde_json::Value),
    Timer { secs: u64, label: String },
    /// `day`: days from today, or None for "the next time the clock shows h:m". `weekday`: the
    /// day of the week it was asked for ("pazartesi 9'da"), Monday 0: the next one at h:m.
    /// `twelve`: an hour said with nothing to tell morning from evening ("5'te hatırlat"), which
    /// may be h or h + 12 (see when).
    Alarm { day: Option<i64>, weekday: Option<u32>, h: u32, m: u32, twelve: bool, label: String },
    ListTimers,
    Cancel { which: String },
    Note(String),
    Todo(String),
    /// Something said or selected, written the way it should read (style.rs).
    Style(crate::style::Ask),
    /// Answer the last chat message that came in.
    Reply(String),
    /// A media action for what plays: "pause", "play", "next", "previous", "volume-up",
    /// "volume-down", "mute", "get-volume".
    Media(&'static str),
    /// The volume set to this percent: "sesi yüzde 30 yap", "volume 40".
    Volume(u32),
    /// A website asked for by its address and nothing else: "github.com'u aç", "open reddit.com".
    OpenUrl(String),
    /// An app asked for by its name and nothing else ("hesap makinesini aç", "open Spotify"):
    /// the ways the name may be meant, with and without a Turkish ending. It opens only when one
    /// is an installed app's (or game's) name exactly; otherwise the model hears it.
    OpenApp(Vec<String>),
    NowPlaying,
    /// The page open in the browser: "hangi sekme açık", "what site am I on".
    PageNow,
    /// A page of FoolMoon's Settings asked for in so many words: "sesini değiştirmek istiyorum"
    /// opens Speech. The model explained where it was instead of opening it.
    Settings(&'static str),
    /// A tool that needs nothing but its name, asked for in so many words: "panoda ne var" reads
    /// the clipboard, "geri dönüşüm kutusunu boşalt" empties the Recycle Bin (which asks first).
    /// On the command eval Qwen 3.5 9B took the clipboard ("pano") for a folder, and said it had
    /// emptied the bin without calling anything. With the arguments it always takes for those
    /// words: "bilgisayarı kilitle" is system_power with lock.
    Tool(&'static str, Args),
    /// One of the user's own voice commands, made in Settings ▸ Voice commands.
    Own(VoiceCmd),
    /// The time or the date, from the PC's clock: "saat kaç" (false), "bugün günlerden ne" (true).
    Clock(bool),
    /// How full the battery is: "pil kaç", "şarj ne durumda".
    Battery,
    /// Something asked of the paired phone, or (true) of the other PC: see `phone::asked`.
    Device(&'static str, bool),
    /// The video in the browser tab that is open, or only its sound, downloaded.
    OpenVideo { audio: bool },
    /// What plays or is open, or something by its name, downloaded.
    Grab(crate::grab::Grab),
    /// What today held: focus, downloads, notes, the busiest program (Ay Saati).
    Day,
    /// An app's or somebody's notifications silenced for so many minutes (0: until taken back), or (None) heard again: "Ada'yı bir
    /// saat sustur", "mute WhatsApp today". The ways the name may be meant; one that is no app or person known here is the model's.
    Hush { who: Vec<String>, minutes: Option<u64> },
    /// A desk (the open windows and their places) set up, saved or left again: "iş masasını aç", "save this as my work desk",
    /// "önceki masaya dön". `what` is "open", "save" or "back".
    Desk { what: &'static str, name: String },
    /// Something about a friend in MoonCall: a call, a message, listening along. Only a name that is there.
    Friend(crate::pals::Ask),
    /// The PC kept awake for so many minutes (0: until it is taken back), or (None) no longer: "iki saat uyuma".
    Awake(Option<u64>),
    /// Something waited for, and what is done when it happens: "Blender kapanınca haber ver", "indirme bitince bilgisayarı kapat".
    Wait(crate::waits::Ask),
    /// What is being waited for: "neyi bekliyorsun".
    Waits,
    /// The QR code on the screen read, and (`open`) where it leads opened: "ekrandaki QR kodunu aç".
    Code { open: bool },
    /// The weather in a city, or where the user is when none is said ("İzmir'de hava nasıl",
    /// "hava nasıl"); tomorrow's when asked so.
    Weather { place: String, tomorrow: bool },
    /// Two numbers worked out: "25 kere 4 kaç", "80'in yüzde 15'i", "what is 7 times 8". The op
    /// is '+', '-', '*', '/' or '%' (a percent of b).
    Calc { a: f64, op: char, b: f64 },
    /// An app closed (it asks first): "Spotify'ı kapat", "close Chrome". The ways the name may be
    /// meant, as for OpenApp; it closes only an app that runs with a window by that name.
    CloseApp(Vec<String>),
    /// A tool with what the sentence says for it: "YouTube'da kedi videoları aç" plays the first
    /// video found, "Tarkan çal" plays music, "Google'da hava durumu ara" opens the results.
    ToolWith(&'static str, Vec<(&'static str, String)>),
    /// A page of Windows' Settings, for what FoolMoon cannot switch itself: "bluetooth'u aç".
    WinSettings(&'static str),
    /// A Windows shortcut pressed for the user: "masaüstünü göster" is Win+D.
    Keys(&'static str),
    /// An amount said in another unit or currency: "5 kilometre kaç mil", "100 dolar kaç TL".
    Convert { v: f64, from: crate::convert::Thing, to: crate::convert::Thing },
    /// The clock in another city: "Tokyo'da saat kaç". The city as it was said, and its zone.
    TimeIn { city: String, zone: &'static str },
    /// One thing about the PC: "disk", "ram", "cpu", "ip" or "uptime".
    PcStat(&'static str),
    /// "yazı tura at".
    Coin,
    /// "zar at", "iki zar at": how many dice.
    Dice(u8),
    /// "1 ile 100 arasında bir sayı seç": the lowest and the highest it may be.
    Pick(i64, i64),
    /// One of the user's main folders, by its key in FOLDERS: "indirilenleri aç".
    Folder(&'static str),
    /// The file downloaded last, opened ("son indirdiğim dosyayı aç") or shown in Explorer.
    LastDownload(bool),
    /// The date a day from today: "yarın günlerden ne" is 1, "dün ayın kaçıydı" -1.
    DateOn(i64),
    /// The stopwatch: "start", "read" or "stop".
    Stopwatch(&'static str),
    /// Directions on the map to a place: "Kadıköy'e nasıl giderim".
    Directions(String),
    /// The map of something nearby: "en yakın eczane nerede".
    Nearby(String),
}

/* ---------- local time ---------- */

/// Days since 1970-01-01 for a civil date (proleptic Gregorian).
/// The days a sentence about the past means, counted from today.
pub(crate) fn past_days(said: &str, today: i64) -> Option<(i64, i64)> {
    days::past(said, today)
}
/// The name of a day or a month.
pub(crate) fn day_name(w: &str) -> bool {
    days::names(w)
}

pub(crate) fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

pub(crate) fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { yoe + era * 400 + 1 } else { yoe + era * 400 }, m, d)
}

use windows::Win32::Foundation::SYSTEMTIME;
use windows::Win32::System::Time::TIME_ZONE_INFORMATION;

fn system_time(ms: i64) -> SYSTEMTIME {
    let (y, mo, d) = civil_from_days(ms.div_euclid(86_400_000));
    let r = ms.rem_euclid(86_400_000);
    SYSTEMTIME { wYear: y as u16, wMonth: mo as u16, wDayOfWeek: 0, wDay: d as u16, wHour: (r / 3_600_000) as u16, wMinute: (r / 60_000 % 60) as u16, wSecond: (r / 1000 % 60) as u16, wMilliseconds: (r % 1000) as u16 }
}

fn millis(t: SYSTEMTIME) -> i64 {
    days_from_civil(t.wYear as i64, t.wMonth as u32, t.wDay as u32) * 86_400_000 + t.wHour as i64 * 3_600_000 + t.wMinute as i64 * 60_000 + t.wSecond as i64 * 1000 + t.wMilliseconds as i64
}

/// Unix ms as local wall-clock ms, with the offset the time zone has on that day (summer time
/// or not), in `tz` or the PC's zone. The offset of today would put an alarm set before the
/// clocks change an hour off.
pub(crate) fn local_in(tz: Option<&TIME_ZONE_INFORMATION>, unix: i64) -> i64 {
    use windows::Win32::System::Time::SystemTimeToTzSpecificLocalTime;
    let mut out = SYSTEMTIME::default();
    match unsafe { SystemTimeToTzSpecificLocalTime(tz.map(|z| z as *const _), &system_time(unix), &mut out) } {
        Ok(()) => millis(out),
        Err(_) => unix,
    }
}

/// Local wall-clock ms as unix ms, the other way round.
fn unix_in(tz: Option<&TIME_ZONE_INFORMATION>, local: i64) -> i64 {
    use windows::Win32::System::Time::TzSpecificLocalTimeToSystemTime;
    let mut out = SYSTEMTIME::default();
    match unsafe { TzSpecificLocalTimeToSystemTime(tz.map(|z| z as *const _), &system_time(local), &mut out) } {
        Ok(()) => millis(out),
        Err(_) => local,
    }
}

fn now_ms() -> i64 {
    crate::notes::now() as i64
}

/// Local wall-clock milliseconds (unix ms shifted by the time zone).
fn local_now() -> i64 {
    local_in(None, now_ms())
}

fn to_unix(local: i64) -> u64 {
    unix_in(None, local).max(0) as u64
}

/// "2026-12-06 07:30" (or just the date) in local time -> unix ms.
pub fn parse_local(s: &str) -> Option<u64> {
    let s = s.trim();
    let (date, time) = s.split_once([' ', 'T']).unwrap_or((s, "00:00"));
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, mo, da) = (d.next()??, d.next()??, d.next()??);
    let (h, mi) = clock(time)?;
    if !(1..=12).contains(&mo) || !(1..=31).contains(&da) {
        return None;
    }
    Some(to_unix(days_from_civil(y, mo as u32, da as u32) * 86_400_000 + (h * 60 + mi) as i64 * 60_000))
}

fn clock(t: &str) -> Option<(u32, u32)> {
    let (h, m) = t.trim().split_once([':', '.']).unwrap_or((t.trim(), "0"));
    let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
    (h < 24 && m < 60).then_some((h, m))
}

/// The next time the clock shows "HH:MM" -> unix ms.
pub fn next_clock(t: &str) -> Option<u64> {
    let (h, m) = clock(t)?;
    Some(resolve(None, None, h, m, false))
}

fn resolve(day: Option<i64>, weekday: Option<u32>, h: u32, m: u32, twelve: bool) -> u64 {
    to_unix(when(local_now(), day, weekday, h, m, twelve))
}

/// The day of the week of a day counted from 1970 (a Thursday), Monday 0.
fn weekday_of(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

/// "30 dakika sonra bilgisayarı kapat", "23:30'da müziği durdur", "lock the pc in 10 minutes": when, in unix ms, and what is left of the
/// sentence. A number that is no time ("sesi 20'ye çek") and what comes again and again ("her gün") are not this.
pub(crate) fn later(text: &str) -> Option<(u64, String)> {
    let t = tokens(text);
    let n: Vec<String> = t.iter().map(|w| norm(w)).collect();
    if n.iter().any(|w| matches!(w.as_str(), "her" | "every" | "each" | "daily")) {
        return None;
    }
    let (at, mut used) = match duration(&t) {
        Some((secs, mut used)) => {
            let word = n.iter().position(|w| w == "sonra").or_else(|| used[0].checked_sub(1).filter(|&i| n[i] == "in"))?;
            used.push(word);
            (crate::notes::now() + secs * 1000, used)
        }
        None => {
            let a = time_of_day(&t).filter(|a| a.weekday.is_none())?;
            let hour = |i: usize| {
                n[i].contains(':') || n[i].starts_with("yarisi") || matches!(n[i].as_str(), "midnight" | "noon" | "am" | "pm") || n[i].split_once('\'').is_some_and(|(_, s)| matches!(s, "de" | "da" | "te" | "ta")) || (i > 0 && matches!(n[i - 1].as_str(), "at" | "saat"))
            };
            if !a.used.iter().any(|&i| hour(i)) {
                return None;
            }
            let mut used = a.used;
            used.extend((0..n.len()).filter(|&i| matches!(n[i].as_str(), "at" | "saat" | "sabah" | "aksam" | "gece" | "ogleden" | "tonight" | "morning" | "evening")));
            (resolve(a.day, None, a.h, a.m, a.twelve), used)
        }
    };
    used.sort_unstable();
    // the words as they were typed, where none of them was put together with another
    let raw: Vec<&str> = text.split_whitespace().collect();
    let kept = |i: &usize| used.binary_search(i).is_err();
    let rest: Vec<&str> = (0..t.len()).filter(kept).map(|i| if raw.len() == t.len() { raw[i].trim_matches(',') } else { t[i].as_str() }).collect();
    (!rest.is_empty() && at < crate::notes::now() + 6 * 86_400_000).then(|| (at, rest.join(" ")))
}

/// The local moment an alarm rings, `now` in local ms: the next time the clock shows h:m, on
/// the day asked for. The weekday it is today means today while h:m is still ahead. An hour that
/// may be morning or evening (`twelve`) is the sooner of the two, as "5'te hatırlat" said at two
/// in the afternoon means five that afternoon, not the next morning; on another day, one to six
/// is the afternoon and seven to eleven the morning.
fn when(now: i64, day: Option<i64>, weekday: Option<u32>, h: u32, m: u32, twelve: bool) -> i64 {
    if twelve && h < 12 {
        if day.unwrap_or(0) == 0 && weekday.is_none() {
            return when(now, None, None, h, m, false).min(when(now, None, None, h + 12, m, false));
        }
        if h <= 6 {
            return when(now, day, weekday, h + 12, m, false);
        }
    }
    let today = now.div_euclid(86_400_000);
    let at = |d: i64| d * 86_400_000 + (h * 60 + m) as i64 * 60_000;
    let ahead = at(today) > now + 30_000;
    match (day, weekday) {
        (_, Some(w)) => match (w as i64 - weekday_of(today)).rem_euclid(7) {
            0 if !ahead => at(today + 7),
            d => at(today + d),
        },
        (Some(d), None) => at(today + d),
        (None, None) if ahead => at(today),
        (None, None) => at(today + 1),
    }
}

/// "07:30", "tomorrow 07:30", "Fri 6 Dec 07:30" in the UI language.
pub fn local_text(unix: u64) -> String {
    let tr = crate::tools::tr();
    let local = local_in(None, unix as i64);
    let day = local.div_euclid(86_400_000);
    let mins = local.rem_euclid(86_400_000) / 60_000;
    let hm = format!("{:02}:{:02}", mins / 60, mins % 60);
    let today = local_now().div_euclid(86_400_000);
    match day - today {
        0 => hm,
        1 => format!("{} {hm}", if tr { "yarın" } else { "tomorrow" }),
        _ => {
            let (_, m, d) = civil_from_days(day);
            let mon_tr = ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"];
            let mon_en = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
            format!("{d} {} {hm}", if tr { mon_tr[m as usize - 1] } else { mon_en[m as usize - 1] })
        }
    }
}

fn left_text(ms: u64) -> String {
    let tr = crate::tools::tr();
    let s = ms / 1000;
    let (h, m, sec) = (s / 3600, s / 60 % 60, s % 60);
    match (h, m) {
        (0, 0) => if tr { format!("{sec} sn") } else { format!("{sec}s") },
        (0, _) => if tr { format!("{m} dk") } else { format!("{m} min") },
        (24.., _) if h % 24 == 0 && m == 0 => if tr { format!("{} gün", h / 24) } else if h == 24 { "1 day".into() } else { format!("{} days", h / 24) },
        (24.., _) => if tr { format!("{} gün {} sa", h / 24, h % 24) } else { format!("{} d {} h", h / 24, h % 24) },
        _ => if tr { format!("{h} sa {m} dk") } else { format!("{h} h {m} min") },
    }
}

pub fn timers_text() -> String {
    let tr = crate::tools::tr();
    let list = crate::system::timers();
    if list.is_empty() {
        return if tr { "Kurulu zamanlayıcı ya da alarm yok.".into() } else { "No timers or alarms are set.".into() };
    }
    let now = crate::notes::now();
    list.iter()
        .map(|t: &Timer| {
            if t.alarm {
                format!("- Alarm {} ({})", local_text(t.ends), t.label)
            } else {
                format!("- {}: {} {}", t.label, left_text(t.ends.saturating_sub(now)), if tr { "kaldı" } else { "left" })
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn cancel_text(which: &str) -> Result<String, String> {
    let tr = crate::tools::tr();
    let app = crate::moon::app().ok_or("no app")?;
    let list = crate::system::timers();
    let hits = matching(&list, which, local_text);
    if hits.is_empty() {
        let all: Vec<String> = list.iter().map(|t| format!("{} ({})", t.label, local_text(t.ends))).collect();
        let more = if all.is_empty() { String::new() } else if tr { format!(" Kurulu olanlar: {}.", all.join(", ")) } else { format!(" Set now: {}.", all.join(", ")) };
        return Err(if tr { format!("Eşleşen zamanlayıcı ya da alarm yok.{more}") } else { format!("No timer or alarm matches that.{more}") });
    }
    for t in &hits {
        crate::system::cancel_timer(app, t.id);
    }
    Ok(match (hits.len(), tr) {
        (1, true) => format!("{} iptal edildi.", hits[0].label),
        (1, false) => format!("Cancelled {}.", hits[0].label),
        (n, true) => format!("{n} zamanlayıcı iptal edildi."),
        (n, false) => format!("Cancelled {n} timers."),
    })
}

/// The timers and alarms `which` means. A name or a time wins over the bare words "timer" or
/// "alarm": "çay zamanlayıcısını iptal et" cancelled every timer, since it says "zamanlayıcı".
fn matching<'a>(list: &'a [Timer], which: &str, when: impl Fn(u64) -> String) -> Vec<&'a Timer> {
    let w = norm(which);
    // whole words: "football" holds "all"
    if w.trim().is_empty() || w.split_whitespace().any(|x| ["all", "every", "everything", "hepsi", "hepsini", "tum", "tumu", "tumunu"].contains(&x)) {
        return list.iter().collect();
    }
    let generic = |x: &str| ["zamanlay", "timer", "sayac", "alarm", "hatirlat", "reminder"].iter().any(|g| x.starts_with(g));
    let filler = ["the", "my", "a", "an", "this", "that", "bu", "su", "o", "lutfen", "please", "et", "iptal", "cancel"];
    let rest = w.split_whitespace().filter(|x| !generic(x) && !filler.contains(x)).collect::<Vec<_>>().join(" ");
    let named: Vec<&Timer> = list
        .iter()
        .filter(|t| {
            let l = norm(&t.label);
            let clock = when(t.ends);
            let clock = clock.rsplit(' ').next().unwrap_or("");
            !rest.is_empty() && ((!generic(&l) && (l.contains(&rest) || rest.contains(&l))) || (!clock.is_empty() && rest.contains(clock)))
        })
        .collect();
    if !named.is_empty() {
        return named;
    }
    // "ilk kurduğum", "the last one": in the order they were set
    let one = |l: &[&str]| rest.split_whitespace().any(|x| l.contains(&x));
    let same = |t: &&Timer| w.contains("alarm") == t.alarm || !(w.contains("alarm") || w.contains("timer") || w.contains("zamanlay"));
    let by = if one(&["ilk", "first", "birinci"]) { list.iter().filter(same).min_by_key(|t| t.id) } else if one(&["son", "last", "latest", "sonuncu"]) { list.iter().filter(same).max_by_key(|t| t.id) } else { None };
    if let Some(t) = by {
        return vec![t];
    }
    // "yarım saatlik olan", "the ten minute one": by how long it was set for
    let long = rest.replace("lik", "").replace("luk", "");
    if let Some((secs, _)) = duration(&tokens(&free::spelled(&long))) {
        let hit: Vec<&Timer> = list.iter().filter(|t| !t.alarm && t.secs == secs).collect();
        if !hit.is_empty() {
            return hit;
        }
    }
    let kind: Vec<&Timer> = list.iter().filter(|t| if t.alarm { w.contains("alarm") || w.contains("hatirlat") || w.contains("remind") } else { w.contains("timer") || w.contains("zamanlay") || w.contains("sayac") }).collect();
    // "cancel the timer" with exactly one running: that one, even under another name
    if kind.is_empty() && list.len() == 1 {
        return list.iter().collect();
    }
    // a name that matches none of several is not all of them
    if !rest.is_empty() && kind.len() > 1 {
        return Vec::new();
    }
    kind
}

/* ---------- parsing ---------- */

/// Lower case with Turkish letters folded to ASCII, one character for one, for matching only
/// ("Akşam" -> "aksam").
fn fold(c: char) -> char {
    match c {
        'I' | 'İ' | 'ı' => 'i',
        'ş' | 'Ş' => 's',
        'ğ' | 'Ğ' => 'g',
        'ü' | 'Ü' => 'u',
        'ö' | 'Ö' => 'o',
        'ç' | 'Ç' => 'c',
        '’' => '\'',
        c => c.to_lowercase().next().unwrap_or(c),
    }
}

pub(crate) fn norm(s: &str) -> String {
    s.chars().map(fold).collect()
}

fn lower(s: &str) -> String {
    s.replace('İ', "i").replace('I', "ı").to_lowercase().replace('’', "'")
}

pub(crate) fn num_word(w: &str) -> Option<f64> {
    Some(match w {
        "bir" | "one" | "a" | "an" => 1.0,
        "iki" | "two" => 2.0,
        "üç" | "uc" | "three" => 3.0,
        "dört" | "dort" | "four" => 4.0,
        "beş" | "bes" | "five" => 5.0,
        "altı" | "alti" | "six" => 6.0,
        "yedi" | "seven" => 7.0,
        "sekiz" | "eight" => 8.0,
        "dokuz" | "nine" => 9.0,
        "on" | "ten" => 10.0,
        "eleven" => 11.0,
        "twelve" => 12.0,
        "thirteen" => 13.0,
        "fourteen" => 14.0,
        "fifteen" => 15.0,
        "sixteen" => 16.0,
        "seventeen" => 17.0,
        "eighteen" => 18.0,
        "nineteen" => 19.0,
        "yirmi" | "twenty" => 20.0,
        "otuz" | "thirty" => 30.0,
        "kırk" | "kirk" | "forty" => 40.0,
        "elli" | "fifty" => 50.0,
        "altmış" | "altmis" | "sixty" => 60.0,
        "yetmiş" | "yetmis" | "seventy" => 70.0,
        "seksen" | "eighty" => 80.0,
        "doksan" | "ninety" => 90.0,
        "yüz" | "yuz" | "hundred" => 100.0,
        "yarım" | "yarim" | "half" => 0.5,
        _ => return None,
    })
}

/// An hour said as a word with "at" on it: "yedide" is 7. Not "onda" (also "in it"), nor "birde"
/// (also "and also") unless it follows ten or twenty: "on birde". Nor "ada", a name and an island: "a" is one in English only.
fn hour_word(w: &str, after_tens: bool) -> Option<f64> {
    let n = norm(w);
    ["de", "da", "te", "ta"].iter().find_map(|s| n.strip_suffix(s)).filter(|h| !matches!(*h, "on" | "a" | "an") && (*h != "bir" || after_tens)).and_then(num_word).filter(|h| h.fract() == 0.0 && *h < 60.0)
}

/// The words of a text as tokens() cuts them, as they were written: "I", "iPhone", "İlacımı".
fn written(text: &str) -> Vec<&str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == ':' || c == '.' || c == ',' || c == '\'' || c == '’')).map(|w| w.trim_matches(|c| c == '.' || c == ',')).filter(|w| !w.is_empty()).collect()
}

/// Words with number words folded into digits: "yirmi beş dakika" -> ["25", "dakika"].
fn tokens(text: &str) -> Vec<String> {
    let clean: String = lower(text).chars().map(|c| if c.is_alphanumeric() || c == ':' || c == '.' || c == ',' || c == '\'' { c } else { ' ' }).collect();
    let mut out: Vec<String> = Vec::new();
    let mut acc: Option<f64> = None;
    for raw in clean.split_whitespace() {
        let w = raw.trim_matches(|c| c == '.' || c == ',').to_string();
        // "yedide" -> 7'de; "on ikide" and "yirmi ikide" are 12 and 22
        if let Some(h) = hour_word(&w, acc.is_some_and(|a| a >= 10.0) || out.last().is_some_and(|l| l == "on")) {
            let tens = match (acc.take(), out.last().map(String::as_str)) {
                (Some(a), _) if a >= 10.0 => a,
                (Some(a), _) => {
                    out.push(fmt(a));
                    0.0
                }
                (None, Some("on")) => {
                    out.pop();
                    10.0
                }
                _ => 0.0,
            };
            out.push(format!("{}'de", fmt(tens + h)));
            continue;
        }
        // "a", "an" and "on" are ordinary words too; they are settled below, by what follows.
        if let Some(n) = num_word(&norm(&w)).filter(|_| !["a", "an", "on"].contains(&w.as_str())) {
            // "on beş" is fifteen; "on" alone waits below for what follows it
            if acc.is_none() && (1.0..10.0).contains(&n) && out.last().is_some_and(|l| l == "on") && ["bir", "iki", "uc", "dort", "bes", "alti", "yedi", "sekiz", "dokuz"].contains(&norm(&w).as_str()) {
                out.pop();
                acc = Some(10.0);
            }
            acc = Some(match acc {
                Some(a) if (n < 10.0 && a >= 10.0) || (a == 100.0 && n < 100.0) => a + n,
                Some(a) => {
                    out.push(fmt(a));
                    n
                }
                None => n,
            });
            continue;
        }
        out.extend(acc.take().map(fmt));
        out.push(w);
    }
    out.extend(acc.map(fmt));
    // "a"/"an"/"on" before a unit or another number mean 1 and 10.
    for i in 0..out.len() {
        let next = out.get(i + 1).map(String::as_str).unwrap_or("");
        let unit_next = unit(next).is_some() || next == "half";
        if (out[i] == "a" || out[i] == "an") && unit_next {
            out[i] = "1".into();
        } else if out[i] == "on" && (unit_next || next.parse::<f64>().is_ok()) {
            out[i] = "10".into();
        }
    }
    out
}

fn fmt(n: f64) -> String {
    if n.fract() == 0.0 { format!("{}", n as i64) } else { format!("{n}") }
}

fn unit(w: &str) -> Option<f64> {
    let n = norm(w);
    let w = n.split('\'').next().unwrap_or(&n);
    if w == "sa" || w == "h" || w == "hr" || w == "hrs" || w.starts_with("saat") || w.starts_with("hour") {
        Some(3600.0)
    } else if w == "dk" || w == "min" || w == "mins" || w.starts_with("dakika") || w.starts_with("minute") {
        Some(60.0)
    } else if w == "sn" || w == "sec" || w == "secs" || w.starts_with("saniye") || w.starts_with("second") {
        Some(1.0)
    } else if ["gun", "gunu", "gunluk", "day", "days"].contains(&w) {
        Some(86_400.0)
    } else {
        None
    }
}

fn number(w: &str) -> Option<f64> {
    w.split('\'').next()?.replace(',', ".").parse().ok()
}

/// Total seconds of every "<number> <unit>" pair, and the indexes of the words used.
fn duration(t: &[String]) -> Option<(u64, Vec<usize>)> {
    let t: Vec<String> = t.iter().map(|w| norm(w)).collect();
    let mut total = 0.0;
    let mut used = Vec::new();
    let mut i = 0;
    while i < t.len() {
        // "bir buçuk saat", "2 buçuk dakika"
        if let (Some(n), true, Some(u)) = (number(&t[i]), t.get(i + 1).is_some_and(|w| w.starts_with("bucuk")), t.get(i + 2).and_then(|w| unit(w))) {
            total += (n + 0.5) * u;
            used.extend([i, i + 1, i + 2]);
            i += 3;
            continue;
        }
        if let (Some(n), Some(u)) = (number(&t[i]), t.get(i + 1).and_then(|w| unit(w))) {
            total += n * u;
            used.extend([i, i + 1]);
            // "1 saat buçuk", "an hour and a half"
            if t.get(i + 2).is_some_and(|w| w.starts_with("bucuk")) {
                total += 0.5 * u;
                used.push(i + 2);
            }
            i += 2;
            continue;
        }
        // "yarım saat", "half an hour"
        if t[i] == "0.5" && t.get(i + 1).is_some_and(|w| w == "1") && t.get(i + 2).and_then(|w| unit(w)).is_some() {
            total += 0.5 * unit(&t[i + 2]).unwrap_or(60.0);
            used.extend([i, i + 1, i + 2]);
            i += 3;
            continue;
        }
        i += 1;
    }
    (total >= 1.0).then(|| (total.round() as u64, used))
}

/// "pazartesi", "cumaya", "Friday": the day of the week a word names, Monday 0. "pazar" only as
/// it is (Sunday): "pazara" and "pazarı" are the market too.
fn weekday_named(w: &str) -> Option<u32> {
    const DAYS: [(&str, &str); 7] = [("pazartesi", "monday"), ("sali", "tuesday"), ("carsamba", "wednesday"), ("persembe", "thursday"), ("cuma", "friday"), ("cumartesi", "saturday"), ("pazar", "sunday")];
    let w = w.replace('\'', "");
    DAYS.iter().position(|(tr, en)| w == *tr || w == *en || (*tr != "pazar" && (w == format!("{tr}ya") || w == format!("{tr}ye")))).map(|i| i as u32)
}

/// When an alarm rings, as it was said, and the words that said it.
#[derive(Debug, PartialEq)]
struct At {
    day: Option<i64>,
    weekday: Option<u32>,
    h: u32,
    m: u32,
    /// nothing said tells morning from evening (see Intent::Alarm)
    twelve: bool,
    used: Vec<usize>,
}

/// A time of day: "7", "7:30", "7.30", "7'de", "7 buçukta", "6 pm", "akşam 6", "gece yarısı",
/// "öğlen", plus "yarın"/"tomorrow" or a day of the week.
fn time_of_day(t: &[String]) -> Option<At> {
    let t: Vec<String> = t.iter().map(|w| norm(w)).collect();
    let has = |w: &str| t.iter().any(|x| x.starts_with(w));
    let mut day = None;
    let mut weekday = None;
    let mut used = Vec::new();
    for (i, w) in t.iter().enumerate() {
        if let Some(d) = weekday_named(w) {
            weekday = Some(d);
            used.push(i);
            // "cuma günü", "on Friday"
            if t.get(i + 1).is_some_and(|n| n == "gunu") {
                used.push(i + 1);
            }
            if i > 0 && t[i - 1] == "on" {
                used.push(i - 1);
            }
        }
        if w.starts_with("yarin") || w == "tomorrow" {
            day = Some(1);
            used.push(i);
        }
        if w == "today" || w.starts_with("bugun") {
            day = Some(0);
            used.push(i);
        }
    }
    let at_word = |w: &str| ["at", "saat", "for", "alarm", "to"].contains(&w);
    // Prefer a number right after "at"/"saat", else one with ':' or a Turkish locative suffix.
    let idx = (0..t.len())
        .find(|&i| i > 0 && at_word(&t[i - 1]) && hm(&t[i]).is_some() && t.get(i + 1).and_then(|w| unit(w)).is_none())
        .or_else(|| (0..t.len()).find(|&i| (t[i].contains(':') || at_suffix(&t[i]) || t[i].ends_with("de") || t[i].ends_with("da")) && hm(&t[i]).is_some()))
        .or_else(|| (0..t.len()).find(|&i| hm(&t[i]).is_some() && t.get(i + 1).is_some_and(|w| w == "am" || w == "pm" || w.starts_with("bucuk")) && t.get(i + 2).and_then(|w| unit(w)).is_none()));
    let Some(idx) = idx else {
        // no hour said: "gece yarısı alarm kur", "öğlen hatırlat"
        let midnight = t.iter().position(|w| w == "midnight").map(|i| vec![i]).or_else(|| t.windows(2).position(|p| p[0] == "gece" && p[1].starts_with("yarisi")).map(|i| vec![i, i + 1]));
        let noon = || t.iter().position(|w| w == "noon" || w == "oglen").map(|i| vec![i]);
        let (h, at) = match midnight {
            Some(at) => (0, at),
            None => (12, noon()?),
        };
        used.extend(at);
        return Some(At { day, weekday, h, m: 0, twelve: false, used });
    };
    let (mut h, mut m) = hm(&t[idx])?;
    used.push(idx);
    let next = t.get(idx + 1).map(String::as_str).unwrap_or("");
    if next.starts_with("bucuk") {
        m = 30;
        used.push(idx + 1);
    }
    // "öğlen 1'de" is 13:00, "öğlen 11'de" 11:00
    let pm = next == "pm" || has("aksam") || has("ogleden") || has("evening") || has("afternoon") || has("tonight") || (has("gece") && h >= 7) || (has("ogle") && (1..=5).contains(&h));
    used.extend(t.iter().enumerate().filter(|(_, w)| *w == "oglen" || *w == "ogle").map(|(i, _)| i));
    if next == "pm" || next == "am" {
        used.push(idx + 1);
    }
    if pm && h < 12 {
        h += 12;
    }
    if (next == "am" || has("sabah") || has("morning")) && h == 12 {
        h = 0;
    }
    // "17:00", "08:30" and "sabah 5", "5 pm" say which; "5'te" does not
    let said = next == "am" || next == "pm" || ["sabah", "aksam", "gece", "ogle", "morning", "evening", "afternoon", "tonight", "noon"].iter().any(|w| has(w));
    let twelve = !said && (1..12).contains(&h) && !t[idx].starts_with('0');
    Some(At { day, weekday, h, m, twelve, used })
}

/// "7'de", "7:30'a", "8'den": a number with a suffix that makes it a time, unlike "23'ün" or "5'in".
fn at_suffix(w: &str) -> bool {
    w.split_once('\'').is_some_and(|(_, s)| ["de", "da", "te", "ta", "e", "a", "ye", "ya", "den", "dan", "ten", "tan"].contains(&s))
}

fn hm(w: &str) -> Option<(u32, u32)> {
    let core: String = w.split('\'').next()?.trim_end_matches("de").trim_end_matches("da").trim_end_matches("te").trim_end_matches("ta").to_string();
    let (h, m) = match core.split_once([':', '.']) {
        Some((h, m)) => (h.parse().ok()?, m.parse().ok()?),
        None => (core.parse().ok()?, 0),
    };
    (h < 24 && m < 60).then_some((h, m))
}

const FILLER: &[&str] = &[
    "bana", "beni", "hatirlat", "hatırlat", "haber", "ver", "kur", "kurar", "misin", "mısın", "lutfen", "lütfen", "bir", "zamanlayici", "zamanlayıcı", "zamanlayicisi", "alarm", "alarmi", "sonra", "icin", "için", "sayac", "sayaç", "baslat", "başlat", "tut", "uyandir", "uyandır", "saat", "yarin", "yarın", "sabah", "aksam", "akşam", "gece", "ogleden", "öğleden", "de", "da", "te", "ta",
    "set", "a", "an", "the", "timer", "for", "me", "remind", "in", "to", "please", "start", "wake", "up", "at", "alarm", "tomorrow", "morning", "evening", "tonight", "afternoon", "and", "can", "you", "minute", "minutes", "am", "pm", "an", "of", "about", "that",
];

/// Words that only point at what plays or soften the request. A media command may have these
/// around it and nothing else: "arkaplandaki videoyu durdur lütfen" is a command, "Tarkan'ı
/// durdur" or "kaydı durdur" are not and go to the model.
const MEDIA_FILL: &[&str] = &[
    "muzik", "muzigi", "muzige", "muzikte", "sarki", "sarkiyi", "sarkiya", "sarkida", "sarkinin", "muzigin", "videonun", "parcanin", "video", "videoyu", "videoya", "videodaki", "parca", "parcayi", "parcaya", "medya", "medyayi", "youtube", "youtube'u", "youtube'daki",
    "youtubedaki", "spotify", "spotify'i", "spotify'daki", "spotifydaki", "calan", "calani", "calinan", "calinani", "oynatilan", "oynatilani", "oynayan", "arkaplandaki", "arka", "plandaki", "arkadaki", "su", "bu", "sunu", "bunu",
    "simdiki", "lutfen", "biraz", "artik", "1", "the", "this", "that", "it", "music", "song", "track", "playback", "media", "current", "please", "a", "bit",
];
/// Of those, the ones that name what plays; a bare "durdur" or "stop" may mean the task, so it
/// needs one of these with it.
const MEDIA_THING: &[&str] = &[
    "muzik", "muzigi", "muzige", "muzikte", "sarki", "sarkiyi", "sarkiya", "sarkida", "sarkinin", "muzigin", "videonun", "parcanin", "video", "videoyu", "videoya", "videodaki", "parca", "parcayi", "parcaya", "medya", "medyayi", "youtube", "youtube'u", "youtube'daki", "youtubedaki",
    "spotify", "spotify'i", "spotify'daki", "spotifydaki", "calan", "calani", "calinan", "calinani", "oynatilan", "oynatilani", "oynayan", "music", "song", "track", "playback", "media",
];

/// Words around a short command that change nothing.
const POLITE: &[&str] = &["lutfen", "bana", "benim", "acaba", "hemen", "simdi", "please", "my", "the", "now", "can", "could", "you"];

/// A tool's arguments that are always the same for the words that ask for it.
pub type Args = &'static [(&'static str, &'static str)];

/// Commands that are one tool and nothing more, as people say them: folded, polite words left out.
const BARE_TOOLS: &[(&str, Args, &[&str])] = &[
    (
        "clipboard_get",
        &[],
        &["panoda ne var", "panoda ne yaziyor", "panodaki ne", "panodaki metin ne", "panodaki yazi ne", "panoyu oku", "panodakini oku", "panoya bak", "panoyu goster", "panodakini goster", "show clipboard", "what's on clipboard", "what is on clipboard", "whats on clipboard", "read clipboard"],
    ),
    (
        "empty_recycle_bin",
        &[],
        &[
            "geri donusum kutusunu bosalt", "geri donusum kutusunu temizle", "geri donusum kutusunu bosaltir misin", "geri donusum kutusunu bosaltsana",
            "cop kutusunu bosalt", "cop kutusunu temizle", "cop kutusunu bosaltir misin", "cop kutusunu bosaltsana", "empty recycle bin", "clear recycle bin", "empty trash",
        ],
    ),
    // locking asks nothing; sleep, restart and shutting down always ask first
    (
        "system_power",
        &[("action", "lock")],
        &[
            "bilgisayari kilitle", "bilgisayarimi kilitle", "bilgisayari kilitler misin", "bilgisayarimi kilitler misin", "bilgisayari kilitlesene", "pc'yi kilitle", "pcyi kilitle",
            "ekrani kilitle", "ekrani kilitler misin", "oturumu kilitle", "lock computer", "lock pc", "lock screen",
        ],
    ),
    (
        "dark_mode",
        &[("mode", "dark")],
        &[
            "karanlik moda gec", "koyu moda gec", "karanlik modu ac", "koyu modu ac", "karanlik modu acar misin", "koyu modu acar misin", "karanlik temaya gec", "koyu temaya gec",
            "dark mode", "switch to dark mode", "turn on dark mode", "dark mode on", "enable dark mode",
        ],
    ),
    (
        "dark_mode",
        &[("mode", "light")],
        &[
            "aydinlik moda gec", "acik moda gec", "aydinlik modu ac", "aydinlik temaya gec", "acik temaya gec", "karanlik modu kapat", "koyu modu kapat",
            "light mode", "switch to light mode", "turn on light mode", "light mode on", "turn off dark mode", "disable dark mode", "dark mode off",
        ],
    ),
    (
        "system_power",
        &[("action", "restart")],
        &[
            "bilgisayari yeniden baslat", "bilgisayarimi yeniden baslat", "bilgisayari yeniden baslatir misin", "bilgisayari yeniden baslatsana", "pc'yi yeniden baslat", "pcyi yeniden baslat",
            "restart computer", "restart pc", "reboot computer", "reboot pc",
        ],
    ),
    (
        "system_power",
        &[("action", "shutdown")],
        &[
            "bilgisayari kapat", "bilgisayarimi kapat", "bilgisayari kapatir misin", "bilgisayari kapatsana", "pc'yi kapat", "pcyi kapat", "shut down computer", "shut down pc",
            "shutdown computer", "turn off computer", "turn off pc",
        ],
    ),
    (
        "system_power",
        &[("action", "sleep")],
        &[
            "bilgisayari uyku moduna al", "bilgisayarimi uyku moduna al", "bilgisayari uyut", "bilgisayari uyku moduna alir misin", "uyku moduna gec", "uyku moduna al",
            "put computer to sleep", "sleep computer",
        ],
    ),
    (
        "system_power",
        &[("action", "sign-out")],
        &["oturumu kapat", "oturumumu kapat", "oturumu kapatir misin", "sign out", "log out", "sign out of windows"],
    ),
    ("window_layout", &[("layout", "maximize")], &["tam ekran yap", "pencereyi tam ekran yap", "pencereyi buyut", "pencereyi ekrana yay", "ekrani kapla", "maximize", "maximize window", "maximize this window"]),
    (
        "window_layout",
        &[("layout", "minimize")],
        &["pencereyi kucult", "uygulamayi kucult", "kucult", "pencereyi asagi al", "asagi al", "simge durumuna kucult", "pencereyi simge durumuna kucult", "minimize", "minimize window", "minimize this window"],
    ),
    (
        "window_layout",
        &[("layout", "left-half")],
        &["pencereyi sola yasla", "sola yasla", "pencereyi sola al", "sola al", "pencereyi sol yariya al", "sol yariya al", "pencereyi sola tasi", "snap left", "snap window left", "snap window to left", "move window left", "move window to left"],
    ),
    (
        "window_layout",
        &[("layout", "right-half")],
        &["pencereyi saga yasla", "saga yasla", "pencereyi saga al", "saga al", "pencereyi sag yariya al", "sag yariya al", "pencereyi saga tasi", "snap right", "snap window right", "snap window to right", "move window right", "move window to right"],
    ),
    (
        "window_layout",
        &[("layout", "on-top")],
        &["pencereyi ustte tut", "bu pencereyi ustte tut", "bunu ustte tut", "pencere hep ustte kalsin", "pencereyi sabitle", "bu pencereyi sabitle", "pencereyi ustte tutma", "bu pencereyi ustte tutma", "pencereyi birak", "keep window on top", "keep this window on top", "keep on top", "keep this on top", "pin window", "pin this window", "unpin window", "unpin this window", "always on top"],
    ),
    ("window_layout", &[("layout", "center")], &["pencereyi ortala", "center window", "center this window"]),
    (
        "window_layout",
        &[("layout", "next-display")],
        &["pencereyi diger ekrana tasi", "diger ekrana tasi", "pencereyi oteki ekrana tasi", "pencereyi diger monitore tasi", "move window to other monitor", "move window to next monitor", "move window to other screen"],
    ),
    (
        "notes_read",
        &[],
        &["notlarimi oku", "notlarimi goster", "notlari oku", "notlari goster", "notlarim", "notlarim neler", "notlarimda ne var", "aldigim notlar", "read notes", "show notes", "what are notes"],
    ),
    (
        "todos_list",
        &[],
        &[
            "yapilacaklar listemi oku", "yapilacaklar listemi goster", "yapilacaklar listemde ne var", "yapilacaklar listesini goster", "yapilacaklar listesini oku", "yapilacaklar listesinde ne var",
            "yapilacaklarim neler", "yapilacaklar neler", "yapilacaklari oku", "yapilacaklari goster", "yapilacaklarimi goster", "yapilacaklarimi oku", "what's on to do list", "what is on to do list",
            "read to do list", "show to do list", "what's on todo list", "show todo list", "read todo list", "show to dos", "what are to dos",
        ],
    ),
    (
        "list_running_apps",
        &[],
        &["hangi uygulamalar acik", "acik uygulamalar neler", "acik uygulamalar", "hangi programlar acik", "acik programlar neler", "what apps are open", "what apps are running", "which apps are open", "which apps are running", "list running apps", "list open apps"],
    ),
    (
        "list_games",
        &[],
        &["hangi oyunlar yuklu", "bilgisayarda hangi oyunlar yuklu", "bilgisayarimda hangi oyunlar var", "hangi oyunlarim var", "oyunlarim neler", "oyunlarimi listele", "yuklu oyunlar neler", "what games do i have", "what games are installed", "list games"],
    ),
    (
        "messages_recent",
        &[],
        &["son gelen mesajlari goster", "son gelen mesajlar", "son mesajlari goster", "son mesajlar", "mesajlarimi goster", "gelen mesajlari goster", "show recent messages", "recent messages", "show messages", "read recent messages",
            "son bildirimi oku", "son bildirimleri oku", "son bildirimleri goster", "bildirimlerimi oku", "read notifications", "read last notification", "read latest notification"],
    ),
    (
        "system_info",
        &[],
        &["sistem bilgisi", "sistem bilgilerini goster", "sistem bilgileri", "system info", "system information", "show system info"],
    ),
];

/// Settings pages, as people ask to change what they hold: MoonAgent's voice, the shortcuts.
const PAGES: &[(&str, &[&str])] = &[
    (
        "speech",
        &[
            "sesini degistir", "sesini degistirmek istiyorum", "senin sesini degistir", "senin sesini degistirmek istiyorum", "sesini degistirebilir miyim", "konusma sesini degistir",
            "konusma sesini degistirmek istiyorum", "change your voice", "i want to change your voice", "change the voice you speak with", "your voice settings",
        ],
    ),
    (
        "general",
        &[
            "foolmoon ayarlari", "foolmoon ayarlarini ac", "foolmoon ayarlarini goster", "foolmoon ayarlarina git", "foolmoon settings", "open foolmoon settings", "show foolmoon settings",
            "foolmoon's settings", "open foolmoon's settings",
        ],
    ),
    ("moon", &["moonagent ayarlari", "moonagent ayarlarini ac", "moonagent ayarlarini goster", "moonagent settings", "open moonagent settings", "moonagent's settings"]),
    (
        "cmds",
        &[
            "ses komutlarini ac", "ses komutlarini goster", "sesli komutlari ac", "sesli komutlari goster", "ses komutlari", "sesli komutlar", "hangi komutlar var", "hangi sesli komutlar var",
            "neler soyleyebilirim", "ne soyleyebilirim", "voice commands", "show voice commands", "open voice commands",
            // "what can I say", with "can" left out as a polite word
            "what i say",
        ],
    ),
    (
        "keys",
        &["kisayollari degistir", "kisayollari degistirmek istiyorum", "klavye kisayollarini degistir", "klavye kisayollarini degistirmek istiyorum", "change shortcuts", "change the shortcuts", "change keyboard shortcuts", "change the keyboard shortcuts"],
    ),
];

fn settings_page(t: &[String]) -> Option<&'static str> {
    let said = t.iter().map(String::as_str).filter(|w| !POLITE.contains(w)).collect::<Vec<_>>().join(" ");
    PAGES.iter().find(|(_, l)| l.contains(&said.as_str())).map(|(p, _)| *p)
}

fn bare_tool(t: &[String]) -> Option<(&'static str, Args)> {
    let said = t.iter().map(String::as_str).filter(|w| !POLITE.contains(w)).collect::<Vec<_>>().join(" ");
    BARE_TOOLS.iter().find(|(_, _, l)| l.contains(&said.as_str())).map(|(n, a, _)| (*n, *a))
}

/// "ses şu an kaç" asks the volume; "sesi yüzde 30 yap" or "set volume to 40" sets it. `rest` is
/// what is left of the sentence without the word for the sound.
fn volume_asked(rest: &[&str]) -> Option<Intent> {
    const ASK: &[&str] = &["kac", "kacta", "ne", "what", "what's", "whats"];
    const ASK_FILL: &[&str] = &["an", "simdi", "seviyesi", "seviye", "kadar", "level", "is", "current", "yuzde", "kacinci"];
    if !rest.is_empty() && rest.iter().any(|w| ASK.contains(w)) && rest.iter().all(|w| ASK.contains(w) || ASK_FILL.contains(w)) {
        return Some(Intent::Media("get-volume"));
    }
    // a number, said as "30", "30'a" (to 30) or "%30"; "30 kıs" may mean by 30, so turning it up or
    // down needs the "to"
    const SET: &[&str] = &["yap", "ayarla", "getir", "cek", "al", "set", "to", "at", "make", "it", "yuzde", "percent", "seviyesini", "seviyesi", "level"];
    const TURN: &[&str] = &["kis", "dusur", "azalt", "indir", "ac", "artir", "yukselt", "cikar"];
    let mut n = None;
    let mut to = false;
    for w in rest {
        let (num, end) = w.split_once('\'').unwrap_or((w, ""));
        if let Ok(v) = num.trim_start_matches('%').parse::<u32>() {
            if n.is_some() {
                return None;
            }
            n = Some(v);
            to = matches!(end, "a" | "e" | "ya" | "ye");
        } else if !(SET.contains(w) || (TURN.contains(w) && to)) {
            return None;
        }
    }
    n.filter(|v| *v <= 100).map(Intent::Volume)
}

/* ---------- everyday requests ---------- */

/// "saat kaç", "what time is it": the clock.
const TIME_ASKS: &[&str] = &[
    "saat kac", "saat kac oldu", "su an saat kac", "saat su an kac", "saat ne", "saat kacti", "saati soyle", "saati soyler misin", "saat kac biliyor musun",
    "what time is it", "what's time", "whats time", "what is time", "time", "tell me time", "what time is it right",
];
/// "bugün günlerden ne", "what's the date": the calendar.
const DATE_ASKS: &[&str] = &[
    "bugun gunlerden ne", "gunlerden ne", "bugun ne gunu", "bugun hangi gun", "bugun gunlerden hangisi", "bugunun tarihi ne", "bugunun tarihi", "bugun ayin kaci", "ayin kaci",
    "bugun ayin kac", "tarih ne", "bugun tarih ne", "hangi gundeyiz", "tarihi soyle", "bugunun tarihini soyle", "what's date", "what is date", "whats date", "what's date today",
    "what is date today", "whats date today", "what day is it", "what day is it today", "what day is today", "what's today's date", "what is today's date", "whats today's date",
    "today's date", "date today",
];
/// "yarın günlerden ne", "what's the date tomorrow".
const TOMORROW_ASKS: &[&str] = &[
    "yarin gunlerden ne", "yarin ne gunu", "yarin hangi gun", "yarin gunlerden hangisi", "yarinin tarihi ne", "yarinin tarihi", "yarin ayin kaci", "yarin ayin kac", "yarin tarih ne",
    "what day is tomorrow", "what day is it tomorrow", "what's date tomorrow", "what is date tomorrow", "whats date tomorrow", "what's tomorrow's date", "what is tomorrow's date",
    "tomorrow's date",
];
/// "dün günlerden neydi", "what day was yesterday".
const YESTERDAY_ASKS: &[&str] = &[
    "dun gunlerden neydi", "dun ne gunuydu", "dun hangi gundu", "dunun tarihi neydi", "dunun tarihi ne", "dun ayin kaciydi", "what day was yesterday", "what was date yesterday",
    "what was yesterday's date", "yesterday's date",
];
/// "kronometre başlat", "kronometre kaç oldu", "kronometreyi durdur", by what they do.
const STOPWATCH: &[(&str, &[&str])] = &[
    ("start", &["kronometre baslat", "kronometreyi baslat", "kronometre tut", "kronometreyi calistir", "start stopwatch", "start a stopwatch"]),
    (
        "read",
        &[
            "kronometre kac oldu", "kronometre ne kadar oldu", "kronometrede ne kadar oldu", "kronometrede kac oldu", "kronometreye bak", "kronometre ne durumda",
            "how long has stopwatch been running", "stopwatch time", "check stopwatch",
        ],
    ),
    ("stop", &["kronometreyi durdur", "kronometre durdur", "kronometreyi bitir", "kronometreyi kapat", "kronometreyi sifirla", "stop stopwatch", "end stopwatch", "reset stopwatch"]),
];
/// "pil kaç", "how much battery is left".
/// The day as the family saw it (src-tauri/src/day.rs).
const DAY_ASKS: &[&str] = &[
    "gunum", "gunum nasil", "gunum nasil gecti", "bugunum", "bugunum nasil", "bugun ne yaptim", "bugun neler yaptim", "gunun ozeti", "gun ozeti", "bugunun ozeti", "ay saati",
    "my day", "how was my day", "what did i do today", "today summary", "day summary", "summary of today", "todays summary",
];

const BATTERY_ASKS: &[&str] = &[
    "pil kac", "pil yuzde kac", "pil durumu", "pil durumu nasil", "pil durumu ne", "pil ne durumda", "pil ne kadar", "pil seviyesi", "pil seviyesi ne", "pilim kac", "pilim ne kadar",
    "sarj kac", "sarj yuzde kac", "sarj ne durumda", "sarj durumu", "sarj durumu nasil", "sarjim kac", "sarjim ne kadar", "ne kadar sarj var", "ne kadar sarjim var", "kac sarj var",
    "pil ne kadar gider", "pil ne kadar dayanir", "sarj ne kadar gider", "battery", "battery level", "battery status", "battery percentage", "how much battery", "how much battery is left",
    "how much battery do i have", "how's battery", "how is battery", "what's battery level", "what is battery level", "what's battery at", "how long will battery last",
];
/// Windows' own shortcuts, pressed for the user.
const KEYS: &[(&str, &[&str])] = &[
    (
        "win+d",
        &["masaustunu goster", "masaustune don", "masaustune gec", "tum pencereleri kucult", "butun pencereleri kucult", "show desktop", "go to desktop", "minimize all windows", "minimize all"],
    ),
    // no keys of Windows' for it: FoolMoon turns them off itself (system.rs)
    (
        "screen-off",
        &["ekrani kapat", "ekranlari kapat", "monitoru kapat", "monitorleri kapat", "turn off screen", "turn screen off", "turn off screens", "turn off monitor", "turn monitor off", "turn off monitors", "turn off display", "screen off"],
    ),
    (
        "win+shift+s",
        &[
            "ekran goruntusu al", "ekran goruntusu alir misin", "ekran goruntusu alsana", "ekran goruntusu", "ekran alintisi al", "ekran resmi al", "ekranin goruntusunu al", "ss al",
            "take a screenshot", "take screenshot", "screenshot", "capture screen", "screen capture",
        ],
    ),
    (
        "win+shift+r",
        &[
            "ekrani kaydet", "ekranimi kaydet", "ekran kaydi al", "ekran kaydi baslat", "ekran kaydini baslat", "ekrani kaydetmeye basla", "ekran videosu cek", "ekran kaydini durdur", "ekran kaydini bitir", "kaydi durdur",
            "record the screen", "record my screen", "record screen", "screen record", "start a screen recording", "start screen recording", "stop the screen recording", "stop screen recording", "stop recording",
        ],
    ),
    (
        "win+shift+d",
        &["ekrana ciz", "ekranda ciz", "ekrana cizeyim", "ekrana cizim yap", "ekranda cizim yap", "ekranin ustune ciz", "draw on the screen", "draw on my screen", "draw on screen", "let me draw on the screen"],
    ),
];

/// Windows and pages of FoolMoon's own, by the command that opens them.
const OWN_PAGES: &[(&str, &[&str])] = &[
    (
        "snap:long",
        &[
            "uzun ekran goruntusu al", "uzun ekran goruntusu", "kaydirmali ekran goruntusu al", "kaydirarak ekran goruntusu al", "tum sayfanin goruntusunu al", "sayfanin tamaminin goruntusunu al", "butun sayfanin goruntusunu al",
            "take a long screenshot", "long screenshot", "take a scrolling screenshot", "scrolling screenshot", "screenshot the whole page", "capture the whole page",
        ],
    ),
    (
        "snap:mini",
        &["bir pencereyi kucuk ve canli tut", "1 pencereyi kucuk ve canli tut", "pencereyi kucuk ve canli tut", "bu pencereyi kucuk ve canli tut", "pencerenin kucugunu ustte tut", "kucuk canli pencere ac", "keep a window small and live", "keep a small live window", "keep a small copy of a window on top"],
    ),
    ("sheet", &["hesap sayfasini ac", "hesap sayfasi ac", "hesap sayfasi", "open the calculation page", "open calculation page", "calculation page"]),
    (
        "subs:on",
        &[
            "canli altyazi", "canli altyaziyi ac", "altyaziyi ac", "altyazi ac", "videoya altyazi", "bu videoya altyazi ekle", "videoya altyazi ekle", "bu videoya altyazi koy", "videoya altyazi koy", "sesi yaziya dok", "konusulani yaz", "konusulanlari altyazi yap",
            "live captions", "turn on captions", "turn on live captions", "turn captions on", "captions on", "caption this video", "subtitle this video", "add subtitles to this video", "show subtitles",
        ],
    ),
    ("subs:off", &["canli altyaziyi kapat", "altyaziyi kapat", "altyazi kapat", "turn off captions", "turn off live captions", "turn captions off", "captions off", "hide subtitles"]),
    (
        "teach:new",
        &["goster ogrensin", "beni izle ve ogren", "izle ve ogren", "bunu benden ogren", "sana 1 is gostereyim", "sana bir is gostereyim", "yaptigimi kaydet", "yaptiklarimi kaydet", "watch me and learn", "watch and learn", "learn this from me", "let me show you something", "let me teach you something"],
    ),
    (
        "teach:keep",
        &["bunu tarif olarak sakla", "tarif olarak sakla", "bu isi sakla", "bunu tarif olarak kaydet", "bunu boyle yapmayi ogren", "bunu recipe olarak sakla", "bunu recipe olarak save et", "keep this as a recipe", "save this as a recipe", "remember how you did this", "remember how you did that"],
    ),
    ("teach", &["ogrendiklerin", "ogrendigin isler", "ogrendigin isleri goster", "ogrettigim isler", "jobs you learned", "show jobs you learned", "show jobs learned", "jobs learned", "what did i teach"]),
    (
        "sticky",
        &["buraya not yapistir", "buraya 1 not yapistir", "buraya bir not yapistir", "not yapistir", "bu sayfaya not birak", "bu sayfaya not yapistir", "bu programa not birak", "buraya not birak", "stick a note here", "leave a note here", "pin a note here", "stick a note on this page"],
    ),
    ("inside", &["videonun icinde ara", "videoda ara", "videolarin icinde ara", "search inside a video", "search in a video", "search my videos"]),
    ("describe", &["tarif ederek bul", "tarif edeyim bul", "find by description", "find something i describe"]),
    ("point", &["nereye basacagimi goster", "nereye basacagim", "show me where to press", "show me where to click"]),
    ("controls", &["bu uygulamada dugme ara", "uygulamada dugme ara", "dugme ara", "menulerde ara", "search the buttons of this app", "find a button in this app", "search the menus", "find a button"]),
    (
        "tidy",
        &["indirilenleri duzenle", "indirilenleri duzenler misin", "indirilenlerimi duzenle", "indirilenler klasorunu duzenle", "indirilenleri topla", "indirilenler klasorunu topla", "indirilenleri toparla", "tidy downloads", "tidy up downloads", "tidy downloads folder", "clean up downloads folder", "organize downloads"],
    ),
];

/// What is asked of a paired device, by the word `phone::asked` knows it by; true: of the other PC.
const DEVICE_ASKS: &[(&str, bool, &[&str])] = &[
    (
        "ring",
        false,
        &[
            "telefonum nerede", "telefonumu bul", "telefonumu caldir", "telefonu caldir", "telefonu bul", "telefonum nerde", "telefonumu bulamiyorum", "telefonumu cal", "telefonu cal", "telefonumu calar misin",
            "find phone", "ring phone", "where is phone", "where's phone", "i can't find phone", "make phone ring", "call phone",
        ],
    ),
    (
        "battery",
        false,
        &[
            "telefonumun sarji kac", "telefonun sarji kac", "telefonumun pili kac", "telefonun pili kac", "telefonumun sarji ne kadar", "telefonumun pili ne kadar", "telefonumun sarji ne durumda", "telefonda sarj var mi", "telefonumda sarj var mi",
            "phone battery", "phone's battery", "how much battery does phone have", "how much battery is left on phone", "what is phone's battery", "what's phone's battery",
        ],
    ),
    (
        "page",
        false,
        &[
            "bu sayfayi telefonumda ac", "bu sayfayi telefonda ac", "sayfayi telefonumda ac", "sayfayi telefonda ac", "bu sayfayi telefonuma gonder", "bu sayfayi telefona gonder", "sayfayi telefonuma gonder", "sayfayi telefona gonder", "bunu telefonumda ac",
            "bu siteyi telefonumda ac", "bu siteyi telefonuma gonder", "telefonumda devam et",
            "open this page on phone", "send this page to phone", "open this on phone", "send page to phone", "send this to phone", "continue on phone", "open this site on phone",
        ],
    ),
    (
        "clip",
        false,
        &[
            "panoyu telefonuma gonder", "panoyu telefona gonder", "kopyaladigimi telefonuma gonder", "kopyaladigimi telefona gonder", "bunu telefonuma kopyala", "panodakini telefonuma gonder", "panodakini telefona gonder",
            "send clipboard to phone", "copy this to phone", "send what i copied to phone",
        ],
    ),
    (
        "page",
        true,
        &[
            "bu sayfayi diger bilgisayarda ac", "bu sayfayi diger bilgisayarimda ac", "sayfayi diger bilgisayarda ac", "bu sayfayi diger bilgisayara gonder", "bu sayfayi diger bilgisayarima gonder", "bu sayfayi laptopta ac", "diger bilgisayarda devam et",
            "open this page on other pc", "open this page on other computer", "send this page to other pc", "send this page to other computer", "open this page on laptop", "continue on other pc", "continue on other computer",
        ],
    ),
    (
        "clip",
        true,
        &[
            "panoyu diger bilgisayara gonder", "panoyu diger bilgisayarima gonder", "kopyaladigimi diger bilgisayara gonder", "panodakini diger bilgisayara gonder",
            "send clipboard to other pc", "send clipboard to other computer", "copy this to other pc",
        ],
    ),
];

/// What is asked in so many words and needs no tool: the clock, the battery, a page of Windows'
/// Settings, a Windows shortcut.
fn said_intent(t: &[String]) -> Option<Intent> {
    let said = t.iter().map(String::as_str).filter(|w| !POLITE.contains(w)).collect::<Vec<_>>().join(" ");
    let s = said.as_str();
    if TIME_ASKS.contains(&s) {
        return Some(Intent::Clock(false));
    }
    if DATE_ASKS.contains(&s) {
        return Some(Intent::Clock(true));
    }
    if let Some((k, _)) = STOPWATCH.iter().find(|(_, l)| l.contains(&s)) {
        return Some(Intent::Stopwatch(k));
    }
    if TOMORROW_ASKS.contains(&s) {
        return Some(Intent::DateOn(1));
    }
    if YESTERDAY_ASKS.contains(&s) {
        return Some(Intent::DateOn(-1));
    }
    if BATTERY_ASKS.contains(&s) {
        return Some(Intent::Battery);
    }
    if let Some((k, pc, _)) = DEVICE_ASKS.iter().find(|(_, _, l)| l.contains(&s)) {
        return Some(Intent::Device(k, *pc));
    }
    // (asked as said, "my" and all: "my day" is not "day")
    if DAY_ASKS.contains(&s) || DAY_ASKS.contains(&t.join(" ").as_str()) {
        return Some(Intent::Day);
    }
    if slow_asked(s) {
        return Some(Intent::PcStat("slow"));
    }
    if let Some((k, _)) = STATS.iter().find(|(_, l)| l.contains(&s)) {
        return Some(Intent::PcStat(k));
    }
    if let Some(open) = last_download_asked(s) {
        return Some(Intent::LastDownload(open));
    }
    if let Some((k, _)) = KEYS.iter().chain(OWN_PAGES).find(|(_, l)| l.contains(&s)) {
        return Some(Intent::Keys(k));
    }
    win_page_asked(s).map(Intent::WinSettings)
}

/// "bluetooth'u aç", "turn off wifi", "parlaklığı artır": what FoolMoon cannot switch itself, so
/// the page of Windows' Settings where it is switched.
fn win_page_asked(s: &str) -> Option<&'static str> {
    const ON_OFF: &[&str] = &[
        "ac", "kapat", "acar misin", "kapatir misin", "acsana", "kapatsana", "acabilir misin", "kapatabilir misin", "ayarlari", "ayarlarini ac", "ayarlarini goster", "ayarlarina git",
        "ayarlarini acar misin",
    ];
    const UP_DOWN: &[&str] = &["artir", "arttir", "azalt", "dusur", "kis", "yukselt", "ac", "ayarla", "biraz artir", "biraz azalt", "biraz kis", "biraz dusur", "ayarlari", "ayarlarini ac"];
    const AROUND: &[(&str, &str)] = &[("turn on ", ""), ("turn off ", ""), ("turn ", " on"), ("turn ", " off"), ("", " on"), ("", " off"), ("enable ", ""), ("disable ", ""), ("", " settings"), ("open ", " settings")];
    let tr = |nouns: &[&str], verbs: &[&str]| nouns.iter().any(|n| s.strip_prefix(n).and_then(|r| r.strip_prefix(' ')).is_some_and(|v| verbs.contains(&v)));
    let en = |nouns: &[&str]| nouns.iter().any(|n| s == *n || AROUND.iter().any(|(a, b)| s.strip_prefix(a).and_then(|r| r.strip_suffix(b)) == Some(n)));
    if tr(&["bluetooth'u", "bluetoothu", "bluetooth"], ON_OFF) || en(&["bluetooth"]) {
        return Some("bluetooth");
    }
    if tr(&["wifi'yi", "wifiyi", "wifi'i", "wifi", "wi fi'yi", "wi fiyi", "wi fi", "kablosuz agi", "kablosuz ag", "kablosuz baglantiyi"], ON_OFF) || en(&["wifi", "wi fi"]) {
        return Some("wifi");
    }
    if tr(&["rahatsiz etme modunu", "rahatsiz etme modu", "rahatsiz etmeyi", "rahatsiz etme"], ON_OFF) || en(&["do not disturb"]) {
        return Some("dnd");
    }
    if tr(&["gece isigini", "gece isigi"], ON_OFF) || en(&["night light", "nightlight"]) {
        return Some("nightlight");
    }
    const BRIGHT: &[&str] = &[
        "ekrani karart", "ekrani biraz karart", "ekrani aydinlat", "ekrani biraz aydinlat", "brightness", "brightness up", "brightness down", "increase brightness", "decrease brightness",
        "lower brightness", "raise brightness", "turn brightness up", "turn brightness down", "turn up brightness", "turn down brightness", "brightness settings", "open brightness settings",
    ];
    if tr(&["parlakligi", "parlaklik", "ekran parlakligini", "ekran parlakligi", "ekranin parlakligini"], UP_DOWN) || BRIGHT.contains(&s) {
        return Some("brightness");
    }
    let one_of = |l: &[&str]| l.contains(&s);
    if one_of(&["ses ayarlari", "ses ayarlarini ac", "ses ayarlarini goster", "sound settings", "open sound settings"]) {
        return Some("sound");
    }
    if one_of(&["ekran ayarlari", "ekran ayarlarini ac", "ekran ayarlarini goster", "display settings", "open display settings"]) {
        return Some("display");
    }
    if one_of(&["windows ayarlari", "windows ayarlarini ac", "windows ayarlarini goster", "windows settings", "open windows settings"]) {
        return Some("settings");
    }
    None
}

/// A page of Windows' Settings: its link, its name, what is said on opening it, and what the
/// voice commands page says it does.
fn win_page(key: &str, tr: bool) -> (&'static str, String, String, String) {
    let t = |a: &str, b: &str| if tr { a.to_string() } else { b.to_string() };
    match key {
        "bluetooth" => (
            "ms-settings:bluetooth",
            "Bluetooth".into(),
            t("Bluetooth ayarlarını açtım; oradan açıp kapatabilirsin.", "I opened the Bluetooth settings; you can turn it on or off there."),
            t("Windows'un Bluetooth ayarlarını açar", "Opens Windows' Bluetooth settings"),
        ),
        "wifi" => (
            "ms-settings:network-wifi",
            "Wi-Fi".into(),
            t("Wi-Fi ayarlarını açtım; oradan açıp kapatabilirsin.", "I opened the Wi-Fi settings; you can turn it on or off there."),
            t("Windows'un Wi-Fi ayarlarını açar", "Opens Windows' Wi-Fi settings"),
        ),
        "dnd" => (
            "ms-settings:notifications",
            t("Rahatsız etme", "Do not disturb"),
            t("Bildirim ayarlarını açtım; Rahatsız etme oradan açılıp kapanır.", "I opened the notification settings; Do not disturb is switched there."),
            t("Windows'un bildirim ayarlarını açar (Rahatsız etme)", "Opens Windows' notification settings (Do not disturb)"),
        ),
        "brightness" => (
            "ms-settings:display",
            t("Parlaklık", "Brightness"),
            t("Ekran ayarlarını açtım; parlaklık en üstteki kaydırıcıyla ayarlanır.", "I opened the display settings; the brightness slider is at the top."),
            t("Windows'un ekran ayarlarını açar (parlaklık)", "Opens Windows' display settings (brightness)"),
        ),
        "nightlight" => (
            "ms-settings:nightlight",
            t("Gece ışığı", "Night light"),
            t("Gece ışığı ayarlarını açtım; oradan açıp kapatabilirsin.", "I opened the Night light settings; you can turn it on or off there."),
            t("Windows'un gece ışığı ayarlarını açar", "Opens Windows' Night light settings"),
        ),
        "sound" => ("ms-settings:sound", t("Ses ayarları", "Sound settings"), t("Ses ayarlarını açtım.", "I opened the sound settings."), t("Windows'un ses ayarlarını açar", "Opens Windows' sound settings")),
        "display" => (
            "ms-settings:display",
            t("Ekran ayarları", "Display settings"),
            t("Ekran ayarlarını açtım.", "I opened the display settings."),
            t("Windows'un ekran ayarlarını açar", "Opens Windows' display settings"),
        ),
        _ => ("ms-settings:", t("Windows Ayarları", "Windows Settings"), t("Windows Ayarları'nı açtım.", "I opened Windows Settings."), t("Windows Ayarları'nı açar", "Opens Windows Settings")),
    }
}

/// A Windows shortcut pressed for the user: its title, what is said after it, and what the voice
/// commands page says it does.
fn keys_said(combo: &str, tr: bool) -> (String, String, String) {
    let t = |a: &str, b: &str| if tr { a.to_string() } else { b.to_string() };
    match combo {
        "snap:long" => (t("Uzun ekran görüntüsü", "Long screenshot"), t("Kayan yeri seç; sonuna kadar kaydırıp tek resim yaparım.", "Choose what scrolls; I scroll it to its end and make one picture of it."), t("Bir sayfayı kaydırıp tek resim yapar", "Scrolls a page and makes one picture of it")),
        "snap:mini" => (t("Küçük canlı pencere", "Small live window"), t("Küçük kalacak yeri seç.", "Choose what to keep in sight."), t("Bir pencereyi küçük ve canlı tutar", "Keeps a window small and live")),
        "sheet" => (t("Hesap sayfası", "Calculation page"), t("Hesap sayfası açık.", "The calculation page is open."), t("Hesap sayfasını açar", "Opens the calculation page")),
        "subs:on" => (t("Canlı altyazı", "Live captions"), t("Çalan sesi ekrana yazıyorum.", "I write what plays on the screen."), t("Bilgisayarda çalan sesi altyazı yapar", "Captions whatever this PC plays")),
        "subs:off" => (t("Canlı altyazı", "Live captions"), t("Altyazı kapandı.", "The captions are off."), t("Canlı altyazıyı kapatır", "Turns the live captions off")),
        "teach:new" => (t("Göster, öğrensin", "Show me once"), t("İzliyorum. İşi bir kez yap, bitince ✓’e bas.", "I'm watching. Do it once, then press ✓."), t("Yaptığın işi izleyip öğrenir", "Watches a job you do and learns it")),
        "teach:keep" => (t("Tarif olarak sakla", "Keep as a recipe"), String::new(), t("Son yaptığı işi tarif olarak saklar", "Keeps the job it did last as a recipe")),
        "teach" => (t("Öğrendiklerim", "What I learned"), t("Öğrendiğim işler ekranda.", "The jobs I learned are on the screen."), t("Öğrettiğin işleri gösterir", "Shows the jobs you taught")),
        "sticky" => (t("Yapışık not", "Sticky note"), t("Notunu yaz, buraya yapıştırayım.", "Write your note and I stick it here."), t("Açık sayfaya, dosyaya ya da programa not yapıştırır", "Sticks a note on the open page, file or app")),
        "inside" => (t("Videonun içinde ara", "Search inside a video"), t("Videoyu seç, neyden bahsedildiğini yaz.", "Choose the video and say what is talked about."), t("Bir videoda bir konunun geçtiği yeri bulur", "Finds where something is talked about in a video")),
        "describe" => (t("Tarif ederek bul", "Find by description"), t("Aradığın şeyi tarif et.", "Describe what you are looking for."), t("Tarifinden sayfa ve dosya bulur", "Finds a page or file from how you describe it")),
        "point" => (t("Nereye basacağım", "Where to press"), t("Neyi aradığını yaz, yerini göstereyim.", "Say what you are looking for and I show you where it is."), t("Öndeki uygulamada basacağın yeri işaretler", "Marks where to press in the app in front")),
        "controls" => (t("Düğmeler", "Buttons"), t("Aradığın düğmeyi yaz.", "Type the button you look for."), t("Öndeki uygulamanın düğmelerinde arar", "Searches the buttons of the app in front")),
        "tidy" => (t("İndirilenler", "Downloads"), t("Neyin nereye gideceği ekranda; onaylarsan yerleştiririm.", "What goes where is on the screen; I put it away when you say so."), t("İndirilenleri türüne göre yerleştirir, önce gösterir", "Puts Downloads in order by kind, shown first")),
        "win+d" => (t("Masaüstü", "Desktop"), t("Masaüstü gösterildi.", "Here's the desktop."), t("Masaüstünü gösterir (Win+D)", "Shows the desktop (Win+D)")),
        "screen-off" => (t("Ekran", "Screen"), t("Ekran kapanıyor; fareyi oynatınca açılır.", "The screen goes off; move the mouse and it is back."), t("Ekranı kapatır, bilgisayar çalışmaya devam eder", "Turns the screen off; the PC goes on")),
        "win+shift+r" => (
            t("Ekran kaydı", "Screen recording"),
            t("Filme alınacak yeri seç; kayıt sürüyorsa bitti.", "Choose what to record; if one was running, it has ended."),
            t("Ekranı kaydeder, ikincisinde durdurur (Win+Shift+R)", "Records the screen, and stops it the second time (Win+Shift+R)"),
        ),
        "win+shift+d" => (
            t("Ekrana çizim", "Drawing on the screen"),
            t("Çizebilirsin; Esc bitirir.", "Draw away; Esc ends it."),
            t("Ekranın üstüne çizdirir (Win+Shift+D)", "Lets you draw over the screen (Win+Shift+D)"),
        ),
        _ => (
            t("Ekran görüntüsü", "Screenshot"),
            t("Ekran alıntısı aracı açıldı: almak istediğin alanı seç.", "The snipping tool is open: pick the area to capture."),
            t("Ekran alıntısı aracını açar (Win+Shift+S)", "Opens the snipping tool (Win+Shift+S)"),
        ),
    }
}

/// The time or the date, from local ms: "Saat 14:05.", "Bugün 11 Aralık 2026, Cuma."
fn clock_said(local: i64, date: bool, tr: bool) -> String {
    let day = local.div_euclid(86_400_000);
    let mins = local.rem_euclid(86_400_000) / 60_000;
    let (h, m) = (mins / 60, mins % 60);
    if !date {
        if tr {
            return format!("Saat {h:02}:{m:02}.");
        }
        return format!("It's {}.", en_clock(h as u32, m as u32));
    }
    date_said(day, 0, tr)
}

const MONTHS_TR: [&str; 12] = ["Ocak", "Şubat", "Mart", "Nisan", "Mayıs", "Haziran", "Temmuz", "Ağustos", "Eylül", "Ekim", "Kasım", "Aralık"];
const MONTHS_EN: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// The date some days (ahead) from today, counted in days since 1970: "Bugün 11 Aralık 2026, Cuma.",
/// "Yarın 12 Aralık 2026, Cumartesi.", "Yesterday was Thursday, 10 December 2026."
fn date_said(today: i64, ahead: i64, tr: bool) -> String {
    let day = today + ahead;
    let (y, mo, d) = civil_from_days(day);
    let wd = weekday_of(day) as usize;
    const DAYS_TR: [&str; 7] = ["Pazartesi", "Salı", "Çarşamba", "Perşembe", "Cuma", "Cumartesi", "Pazar"];
    const DAYS_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    let mo = mo as usize - 1;
    let (m_tr, m_en, d_tr, d_en) = (MONTHS_TR[mo], MONTHS_EN[mo], DAYS_TR[wd], DAYS_EN[wd]);
    match (tr, ahead) {
        (true, 0) => format!("Bugün {d} {m_tr} {y}, {d_tr}."),
        (true, 1) => format!("Yarın {d} {m_tr} {y}, {d_tr}."),
        (true, -1) => format!("Dün {d} {m_tr} {y}, {d_tr} idi."),
        (true, _) => format!("{d} {m_tr} {y}, {d_tr}."),
        (false, 0) => format!("Today is {d_en}, {d} {m_en} {y}."),
        (false, 1) => format!("Tomorrow is {d_en}, {d} {m_en} {y}."),
        (false, -1) => format!("Yesterday was {d_en}, {d} {m_en} {y}."),
        (false, _) => format!("{d_en}, {d} {m_en} {y}."),
    }
}

/// A city of Turkey, or one the clock knows, as `norm` writes it.
fn known_city(s: &str) -> bool {
    const TR: &str = " adana adiyaman afyon afyonkarahisar agri aksaray amasya ankara antalya ardahan artvin aydin balikesir bartin batman bayburt bilecik bingol bitlis bolu burdur bursa canakkale cankiri corum denizli diyarbakir duzce edirne elazig erzincan erzurum eskisehir gaziantep giresun gumushane hakkari hatay igdir isparta istanbul izmir kahramanmaras karabuk karaman kars kastamonu kayseri kilis kirikkale kirklareli kirsehir kocaeli izmit konya kutahya malatya manisa mardin mersin mugla bodrum mus nevsehir nigde ordu osmaniye rize sakarya samsun sanliurfa siirt sinop sivas sirnak tekirdag tokat trabzon tunceli usak van yalova yozgat zonguldak ";
    (!s.is_empty() && !s.contains(' ') && TR.contains(&format!(" {s} "))) || crate::convert::zone(s).is_some()
}

/// "hava nasıl", "yarın İzmir'de hava nasıl olacak", "what's the weather in London tomorrow".
/// A city is taken only as Turkish writes a name, with its ending after an apostrophe
/// ("İzmir'de"), or after "in" in English; "evde hava nasıl" says no city and is left alone.
fn weather_intent(text: &str, t: &[String], orig: &[String]) -> Option<Intent> {
    let mut tomorrow = false;
    // the words that are left, with where they are in orig (which keeps a city's letters)
    let mut w: Vec<(usize, &str)> = Vec::new();
    let mut i = 0;
    while i < t.len() {
        let next = t.get(i + 1).map(String::as_str);
        match (t[i].as_str(), next) {
            ("yarin" | "yarinki" | "tomorrow", _) => tomorrow = true,
            ("bugun" | "bugunku" | "today" | "tonight" | "disarida" | "disarisi" | "disari" | "outside" | "burada" | "burda" | "here", _) => {}
            ("bu", Some("aksam" | "sabah" | "gece")) | ("su", Some("an")) | ("right", Some("now")) | ("this", Some("evening" | "morning" | "afternoon")) => i += 1,
            (x, _) if POLITE.contains(&x) => {}
            (x, _) => w.push((i, x)),
        }
        i += 1;
    }
    let mut place = String::new();
    let city_end = |x: &str| x.split_once('\'').is_some_and(|(_, e)| matches!(e, "da" | "de" | "ta" | "te"));
    if let Some(k) = w.iter().position(|(_, x)| city_end(x)) {
        // "New York'ta hava nasıl": the name comes first, in up to three words
        if k > 2 {
            return None;
        }
        let mut p = w[..=k].iter().map(|(j, _)| as_written(text, &orig[*j])).collect::<Vec<_>>().join(" ");
        if let Some(cut) = p.rfind('\'') {
            p.truncate(cut);
        }
        place = p;
        w.drain(..=k);
    } else if let Some(j) = w.first().filter(|(_, x)| {
        // "ankarada hava nasıl": speech often comes without the apostrophe
        const NOT_PLACES: &[&str] = &["bura", "ora", "sura", "disari", "icer", "hafta", "aksam", "sabah", "gece", "ogle", "bugun", "yarin", "simdi", "sonra", "once"];
        ["da", "de", "ta", "te"].iter().find_map(|e| x.strip_suffix(e)).is_some_and(|s| s.chars().count() >= 3 && !NOT_PLACES.contains(&s))
    }).map(|(j, _)| *j)
    {
        let said = as_written(text, &orig[j]);
        place = said.chars().take(said.chars().count().saturating_sub(2)).collect();
        w.remove(0);
    } else if let Some(k) = w.iter().position(|(_, x)| *x == "in") {
        let p: Vec<String> = w[k + 1..].iter().map(|(j, _)| as_written(text, &orig[*j])).collect();
        if p.is_empty() || p.len() > 3 {
            return None;
        }
        place = p.join(" ");
        w.truncate(k);
    } else if let Some((a, b)) = (1..=3.min(w.len().saturating_sub(1))).rev().flat_map(|k| [(0, k), (w.len() - k, w.len())]).find(|&(a, b)| known_city(&w[a..b].iter().map(|(_, x)| *x).collect::<Vec<_>>().join(" "))) {
        // "istanbul hava", "weather tokyo", as one types it: only a city known by name
        place = city_case(&w[a..b].iter().map(|(j, _)| as_written(text, &orig[*j])).collect::<Vec<_>>().join(" "));
        w.drain(a..b);
    }
    const ASKS: &[&str] = &[
        "hava nasil", "hava nasil olacak", "hava nasil olcak", "hava nasildir", "havalar nasil", "hava durumu", "hava durumu nasil", "hava durumu ne", "hava durumu ne diyor",
        "hava durumunu soyle", "hava durumunu soyler misin", "hava durumunu goster", "hava durumuna bak", "hava durumuna bakar misin", "hava kac derece", "kac derece", "hava ne durumda",
        "hava soguk mu", "hava sicak mi", "yagmur yagacak mi", "yagmur var mi", "yagmur yagiyor mu", "kar yagacak mi", "kar var mi", "semsiye almali miyim", "semsiye alayim mi", "hava",
        "what's weather", "whats weather", "what is weather", "how's weather", "hows weather", "how is weather", "weather", "what's weather like", "what is weather like",
        "how's weather looking", "weather forecast", "forecast", "what's forecast", "what is forecast", "will it rain", "is it going to rain", "is it raining", "will it snow",
        "do i need an umbrella", "do i need umbrella", "how cold is it", "how hot is it", "what's temperature", "what is temperature",
    ];
    // "weather in London this weekend", "hafta sonu İstanbul'da hava nasıl": a day further off than
    // tomorrow, which the model looks up, and no part of the place's name
    const WHEN: &[&str] = &[
        "this", "next", "weekend", "week", "on", "at", "for", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday", "morning", "evening", "afternoon", "night", "hafta",
        "sonu", "haftaya", "gelecek", "onumuzdeki", "pazartesi", "sali", "carsamba", "persembe", "cuma", "cumartesi", "pazar", "sabah", "aksam", "gece", "ogle", "ogleden",
    ];
    if place.split(' ').any(|p| WHEN.contains(&norm(p).as_str())) {
        return None;
    }
    let rest = w.iter().map(|(_, x)| *x).collect::<Vec<_>>().join(" ");
    ASKS.contains(&rest.as_str()).then_some(Intent::Weather { place, tomorrow })
}

/// "5 kilometre kaç mil", "100 doları TL'ye çevir", "dolar kaç TL", "dolar ne kadar",
/// "convert 100 dollars to euros", "5 km in miles", "how many grams in a pound".
fn convert_intent(text: &str) -> Option<Intent> {
    use crate::convert::{convertible, find, pair, Thing};
    let t: Vec<String> = tokens(text).iter().map(|w| norm(w)).filter(|w| !POLITE.contains(&w.as_str())).collect();
    let mut w: Vec<&str> = t.iter().map(String::as_str).collect();
    // "how much is 100 dollars" asks it in the user's own money; "100 dollars" alone asks nothing
    let how_much = w.starts_with(&["how", "much"]);
    for p in [&["convert"][..], &["how", "much", "is"], &["how", "much", "are"], &["what", "is"], &["what's"], &["whats"]] {
        if w.starts_with(p) {
            w.drain(..p.len());
            break;
        }
    }
    // "çevir" says which way round: "100 doları TL'ye çevir"; "100 dolar kaç eder" asks it in lira
    let mut turned = false;
    let mut worth = false;
    for (e, turn) in [
        (&["kac", "eder"][..], false),
        (&["kac", "yapar"], false),
        (&["ne", "eder"], false),
        (&["ne", "yapar"], false),
        (&["eder"], false),
        (&["yapar"], false),
        (&["ediyor"], false),
        (&["tutar"], false),
        (&["cevirir", "misin"], true),
        (&["cevirsene"], true),
        (&["cevir"], true),
        (&["donustur"], true),
    ] {
        if w.ends_with(e) {
            worth = e.len() == 2;
            w.truncate(w.len() - e.len());
            turned = turn;
            break;
        }
    }
    let conv = |v: f64, a: &str, b: &str| pair(a, b).map(|(from, to)| Intent::Convert { v, from, to });
    let money = |x: &str| find(x).filter(|t| matches!(t, Thing::Money(_)));
    // what a currency is asked in when no other is named: lira for Turkish words, else the PC's
    // region's money
    let home = |v: f64, a: &str, turkish: bool| {
        let from = money(a)?;
        let to = if turkish { find("try")? } else { crate::convert::home_money()? };
        convertible(from, to).then_some(Intent::Convert { v, from, to })
    };
    // "a pound", "one dollar": tokens() makes a 1 of "a" only before a span of time
    let amount = |x: &str| calc_num(x).or_else(|| matches!(x, "a" | "an" | "one" | "bir").then_some(1.0));
    let num = |x: &str| amount(x).is_some();
    match w.as_slice() {
        [a, "kuru"] | [a, "kuru", "ne", "kadar"] | [a, "kuru", "kac"] | [a, "kuru", "nedir"] | [a, "kac"] | [a, "ne", "kadar"] => home(1.0, a, true),
        [a, "rate"] | [a, "exchange", "rate"] => home(1.0, a, false),
        [n, a, "kac" | "to" | "in" | "into", b] if num(n) => conv(amount(n)?, a, b),
        [n, a, b] if turned && num(n) => conv(amount(n)?, a, b),
        ["how", "many", b, "in" | "is" | "are", n, a] | ["how", "many", b, "are", "in", n, a] if num(n) => conv(amount(n)?, a, b),
        [n, a, "ne", "kadar"] if num(n) => home(amount(n)?, a, true),
        [n, a] if how_much && num(n) => home(amount(n)?, a, false),
        [n, a] if worth && num(n) => home(amount(n)?, a, true),
        [a, "kac" | "to", b] if money(a).is_some() => conv(1.0, a, b),
        _ => None,
    }
}

/// An amount said in another unit or currency: "100 dolar 4.123,45 lira eder.",
/// "5 kilometres is 3.11 miles."
fn convert_said(v: f64, from: crate::convert::Thing, to: crate::convert::Thing, tr: bool) -> Result<String, String> {
    let (r, days) = crate::convert::value(v, from, to)?;
    if !r.is_finite() || r.abs() >= 1e15 {
        return Err(crate::tools::t("Bu sayı söylenemeyecek kadar büyük.", "That number is too big to say."));
    }
    Ok(convert_text(v, from, r, to, days, tr))
}

/// The same for an amount that may have been said in two pieces ("5 foot 11") and is said back that way.
fn convert_amount(a: &crate::convert::Amount, to: crate::convert::Thing, tr: bool) -> Result<String, String> {
    if a.pieces.len() < 2 {
        return convert_said(a.v, a.thing, to, tr);
    }
    let (r, _) = crate::convert::value(a.v, a.thing, to)?;
    let whole = a.pieces.iter().map(|(n, t)| format!("{} {}", num_said(*n, tr), crate::convert::name(*t, *n != 1.0, tr))).collect::<Vec<_>>().join(" ");
    let said = rounded(r, to);
    let b = crate::convert::name(to, said != 1.0, tr);
    Ok(if tr { format!("{whole} {} {b} eder.", small_said(said, tr)) } else { format!("{whole} is {} {b}.", small_said(said, tr)) })
}

/// Money in cents, a temperature to a tenth, and other units as closely as is worth saying.
fn rounded(r: f64, to: crate::convert::Thing) -> f64 {
    use crate::convert::Thing;
    let round = |x: f64, places: i32| (x * 10f64.powi(places)).round() / 10f64.powi(places);
    match to {
        // a won is worth less than a cent of a dollar: "0" would be wrong
        Thing::Money(_) if r.abs() >= 0.1 || r == 0.0 => round(r, 2),
        Thing::Temp(_) => round(r, 1),
        _ if r.abs() >= 100.0 => round(r, 1),
        _ if r.abs() >= 1.0 => round(r, 2),
        _ => r,
    }
}

/// "5.160,40": a price has two figures after the point, or none.
pub(crate) fn money_said(x: f64, tr: bool) -> String {
    let s = small_said(x, tr);
    let tenths = s.rsplit_once(if tr { ',' } else { '.' }).is_some_and(|(_, d)| d.len() == 1);
    if tenths { s + "0" } else { s }
}

/// A number said so that a very small one is not said as nothing: "0,000012".
fn small_said(x: f64, tr: bool) -> String {
    if x == 0.0 || x.abs() >= 0.01 {
        return num_said(x, tr);
    }
    // three figures that count
    let places = (2 - x.abs().log10().floor() as i32).clamp(4, 18) as usize;
    let s = format!("{x:.places$}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s.is_empty() || s == "-" || s == "0" || s == "-0" { "0".into() } else if tr { s.replace('.', ",") } else { s.into() }
}

fn convert_text(v: f64, from: crate::convert::Thing, r: f64, to: crate::convert::Thing, days: Option<u64>, tr: bool) -> String {
    use crate::convert::{name, Thing};
    let feet = r;
    let r = rounded(r, to);
    let (x, y) = (small_said(v, tr), if matches!(to, Thing::Money(_)) { money_said(r, tr) } else { small_said(r, tr) });
    let (a, b) = (name(from, v != 1.0, tr), name(to, r != 1.0, tr));
    // somebody's height: "5 feet 11 inches" is what 5.91 feet is said as
    let tall = matches!((from, to), (Thing::Unit(_, _, "cm" | "m"), Thing::Unit(_, _, "ft"))) && (1.0..10.0).contains(&feet);
    if tall {
        let inches = (feet * 12.0).round() as u32;
        let (f, i) = (inches / 12, inches % 12);
        if i > 0 {
            let (nf, ni) = (name(to, f != 1, tr), name(crate::convert::find("inch").unwrap_or(to), i != 1, tr));
            return if tr { format!("{x} {a} {y} {b} eder, yani {f} {nf} {i} {ni}.") } else { format!("{x} {a} is {y} {b}, or {f} {nf} {i} {ni}.") };
        }
    }
    let mut s = if tr { format!("{x} {a} {y} {b} eder.") } else { format!("{x} {a} is {y} {b}.") };
    if let Some(d) = days {
        s.push_str(&if tr { format!(" Kurlar şu an alınamadı; bu {d} gün önceki kur.") } else { format!(" The rates couldn't be updated; this is the rate from {d} days ago.") });
    }
    s
}

/// A day as it is said among others: "bugün", "yarın", "pazar", and from a week on with its date: "3 Ocak Pazar". `date` is
/// "2026-12-27", `ahead` how many days from today that is.
pub(crate) fn day_label(date: &str, ahead: i64, tr: bool) -> String {
    const DAYS_TR: [&str; 7] = ["pazartesi", "salı", "çarşamba", "perşembe", "cuma", "cumartesi", "pazar"];
    const DAYS_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    match ahead {
        0 => return if tr { "bugün" } else { "today" }.into(),
        1 => return if tr { "yarın" } else { "tomorrow" }.into(),
        _ => {}
    }
    let mut p = date.split('-').map(|x| x.parse::<i64>().unwrap_or(0));
    let (y, m, d) = (p.next().unwrap_or(0), p.next().unwrap_or(0), p.next().unwrap_or(0));
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return date.to_string();
    }
    let wd = weekday_of(days_from_civil(y, m as u32, d as u32)).rem_euclid(7) as usize;
    match (ahead < 7, tr) {
        (true, true) => DAYS_TR[wd].into(),
        (true, false) => DAYS_EN[wd].into(),
        (false, true) => format!("{d} {} {}", MONTHS_TR[m as usize - 1], city_case(DAYS_TR[wd])),
        (false, false) => format!("{}, {} {d}", DAYS_EN[wd], MONTHS_EN[m as usize - 1]),
    }
}

/// "Tokyo'da saat kaç", "New York'ta saat kaç", "Londra saati", "what time is it in Tokyo",
/// "Tokyo time".
fn time_in_intent(t: &[String], orig: &[String]) -> Option<Intent> {
    let w: Vec<(usize, &str)> = t.iter().enumerate().map(|(i, x)| (i, x.as_str())).filter(|(_, x)| !POLITE.contains(x)).collect();
    let words: Vec<&str> = w.iter().map(|(_, x)| *x).collect();
    // the city as it was written, its case ending cut off: "tokyo'da" -> "Tokyo"
    let said = |from: usize, to: usize, cut: usize| {
        let mut s = w[from..to].iter().map(|(j, _)| orig[*j].as_str()).collect::<Vec<_>>().join(" ");
        if let Some(i) = s.rfind('\'') {
            s.truncate(i);
        } else {
            for _ in 0..cut {
                s.pop();
            }
        }
        city_case(&s)
    };
    let found = |city: String, said: String| crate::convert::zone(&city).map(|zone| Intent::TimeIn { city: said, zone });
    // "tokyo'da", "tokyoda", "new york'ta": the name and how much of it is the ending
    let locative = |x: &str| -> Option<(String, usize)> {
        if let Some((s, e)) = x.split_once('\'') {
            return matches!(e, "da" | "de" | "ta" | "te").then(|| (s.to_string(), 0));
        }
        ["da", "de", "ta", "te"].iter().find_map(|e| x.strip_suffix(e)).filter(|s| s.chars().count() >= 3).map(|s| (s.to_string(), 2))
    };
    const TR_ASKS: &[&str] = &["saat kac", "saat kac oldu", "saat kactir", "saat ne", "su an saat kac", "saat kac su an", "saat", "kac"];
    for k in 0..words.len().min(3) {
        let Some((last, cut)) = locative(words[k]) else { continue };
        if TR_ASKS.contains(&words[k + 1..].join(" ").as_str()) {
            let city = words[..k].iter().map(|s| s.to_string()).chain([last]).collect::<Vec<_>>().join(" ");
            return found(city, said(0, k + 1, cut));
        }
    }
    // "tokyo saati", "londra saati kaç"
    if let Some(k) = words.iter().position(|x| *x == "saati").filter(|k| (1..=3).contains(k)) {
        if ["", "kac", "ne", "nedir", "kac oldu"].contains(&words[k + 1..].join(" ").as_str()) {
            return found(words[..k].join(" "), said(0, k, 0));
        }
    }
    // "what time is it in tokyo", "what's the time in tokyo" ("the" is left out), "time in tokyo"
    const EN_ASKS: &[&str] = &["what time is it", "what's time", "whats time", "what is time", "time", "current time", "what time", "what's current time", "local time"];
    if let Some(k) = words.iter().position(|x| *x == "in") {
        if EN_ASKS.contains(&words[..k].join(" ").as_str()) && (1..=3).contains(&(words.len() - k - 1)) {
            return found(words[k + 1..].join(" "), said(k + 1, words.len(), 0));
        }
    }
    // "tokyo time"
    if words.len() >= 2 && words.len() <= 4 && words.last() == Some(&"time") {
        return found(words[..words.len() - 1].join(" "), said(0, words.len() - 1, 0));
    }
    None
}

/// A city's name with each word capitalised, the Turkish way for a dotted i: "İstanbul".
fn city_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some('i') => format!("İ{}", c.as_str()),
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The Turkish ending that says "in" after a name: "Tokyo'da", "Paris'te", "Berlin'de".
fn locative_of(name: &str) -> &'static str {
    let low = lower(name);
    let back = low.chars().rev().find(|c| "aeıioöuü".contains(*c)).is_some_and(|c| "aıou".contains(c));
    let hard = low.chars().last().is_some_and(|c| "fstkçşhp".contains(c));
    match (hard, back) {
        (true, true) => "ta",
        (true, false) => "te",
        (false, true) => "da",
        (false, false) => "de",
    }
}

/// The clock in a city now: "Tokyo'da saat 03:12, orada cumartesi oldu."
fn time_in_said(city: &str, zone: &str, tr: bool) -> Result<String, String> {
    let (y, mo, d, h, m) = crate::convert::wall_in(zone).ok_or_else(|| crate::tools::t("O şehrin saati bulunamadı.", "Couldn't find the time there."))?;
    let there = days_from_civil(y, mo, d);
    let here = local_now().div_euclid(86_400_000);
    Ok(time_in_text(city, there - here, weekday_of(there) as usize, h, m, tr))
}

/// The clock where the time is `offset` seconds from the world's: for a place that is in no list here.
fn time_there(city: &str, offset: i64, tr: bool) -> String {
    let there = now_ms() + offset * 1000;
    let (day, mins) = (there.div_euclid(86_400_000), there.rem_euclid(86_400_000) / 60_000);
    time_in_text(city, day - local_now().div_euclid(86_400_000), weekday_of(day) as usize, (mins / 60) as u32, (mins % 60) as u32, tr)
}

/// `ahead`: how many days the city's date is ahead of ours (-1, 0 or 1).
fn time_in_text(city: &str, ahead: i64, weekday: usize, h: u32, m: u32, tr: bool) -> String {
    const DAYS_TR: [&str; 7] = ["pazartesi", "salı", "çarşamba", "perşembe", "cuma", "cumartesi", "pazar"];
    const DAYS_EN: [&str; 7] = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"];
    let wd = weekday.min(6);
    if tr {
        let at = format!("{city}'{} saat {h:02}:{m:02}", locative_of(city));
        return match ahead {
            0 => format!("{at}."),
            a if a > 0 => format!("{at}, orada {} oldu.", DAYS_TR[wd]),
            _ => format!("{at}, orada hâlâ {}.", DAYS_TR[wd]),
        };
    }
    let clock = en_clock(h, m);
    if ahead == 0 {
        format!("It's {clock} in {city}.")
    } else {
        format!("It's {clock} on {} in {city}.", DAYS_EN[wd])
    }
}

/// "3:12 PM".
fn en_clock(h: u32, m: u32) -> String {
    let (h12, half) = match h {
        0 => (12, "AM"),
        1..=11 => (h, "AM"),
        12 => (12, "PM"),
        _ => (h - 12, "PM"),
    };
    format!("{h12}:{m:02} {half}")
}

/// When the stopwatch was started, while it runs.
static WATCH: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);

/// What the stopwatch says to "start", "read" or "stop", and what it does: one stopwatch, kept
/// while FoolMoon runs.
fn stopwatch(what: &str, tr: bool) -> Result<String, String> {
    use crate::Lock;
    let mut w = WATCH.guard();
    let t = |a: &str, b: &str| if tr { a.to_string() } else { b.to_string() };
    let none = || t("Çalışan bir kronometre yok.", "No stopwatch is running.");
    match (what, *w) {
        ("start", Some(at)) => Ok(format!("{} {}.", t("Kronometre zaten çalışıyor:", "The stopwatch is already running:"), span_said(at.elapsed().as_secs(), tr))),
        ("start", None) => {
            *w = Some(std::time::Instant::now());
            Ok(t("Kronometre başladı.", "Stopwatch started."))
        }
        ("read", Some(at)) => Ok(format!("{} {}.", t("Kronometre:", "Stopwatch:"), span_said(at.elapsed().as_secs(), tr))),
        (_, Some(at)) => {
            *w = None;
            Ok(format!("{} {}.", t("Kronometre durdu:", "Stopwatch stopped at"), span_said(at.elapsed().as_secs(), tr)))
        }
        (_, None) => Err(none()),
    }
}

/// "1 sa 2 dk 5 sn", "1 h 2 min 5 s"; parts that are nothing are left out.
fn span_said(secs: u64, tr: bool) -> String {
    let (h, m, s) = (secs / 3600, secs % 3600 / 60, secs % 60);
    let units = if tr { ["sa", "dk", "sn"] } else { ["h", "min", "s"] };
    let parts: Vec<String> = [h, m, s].iter().zip(units).filter(|(n, _)| **n > 0).map(|(n, u)| format!("{n} {u}")).collect();
    if parts.is_empty() {
        format!("0 {}", units[2])
    } else {
        parts.join(" ")
    }
}

/// "son indirdiğim dosyayı aç" (true), "son indirileni göster" (false).
fn last_download_asked(s: &str) -> Option<bool> {
    // named and no more, as one types it: shown, not run
    if ["son indirilen", "en son indirilen", "son indirilen dosya", "son indirdigim", "son indirdigim dosya", "son indirme", "last download", "latest download"].contains(&s) {
        return Some(false);
    }
    const WHAT: &[&str] = &[
        "son indirdigim dosyayi", "en son indirdigim dosyayi", "son indirdigimi", "en son indirdigimi", "son indirileni", "en son indirileni", "son indirilen dosyayi", "son indirmeyi",
    ];
    const OPEN: &[&str] = &["ac", "acar misin", "acsana"];
    const SHOW: &[&str] = &["goster", "gosterir misin", "bul"];
    const EN: &[&str] = &["last download", "latest download", "last downloaded file", "latest downloaded file", "most recent download"];
    for w in WHAT {
        if let Some(v) = s.strip_prefix(w).and_then(|r| r.strip_prefix(' ')) {
            if OPEN.contains(&v) {
                return Some(true);
            }
            if SHOW.contains(&v) {
                return Some(false);
            }
        }
    }
    let en = |verb: &str| EN.iter().any(|x| s.strip_prefix(verb).and_then(|r| r.strip_prefix(' ')) == Some(x));
    if en("open") {
        return Some(true);
    }
    (en("show") || en("find")).then_some(false)
}

/// Questions about the PC itself, as people ask them, by what they ask about.
const STATS: &[(&str, &[&str])] = &[
    (
        "disk",
        &[
            "disk ne kadar dolu", "disk doluluk", "disk dolulugu", "disk durumu", "diskte ne kadar yer var", "diskte ne kadar yer kaldi", "ne kadar yer kaldi", "ne kadar bos yer var",
            "bos alan ne kadar", "diskte ne kadar bos yer var", "how much disk space", "how much disk space is left", "disk space", "free space", "how much space is left", "how full is disk",
        ],
    ),
    (
        "ram",
        &[
            "ram kullanimi", "ram ne kadar", "ram ne durumda", "ram durumu", "bellek kullanimi", "bellek ne kadar dolu", "ne kadar ram kullaniliyor", "ram usage", "memory usage",
            "how much ram is used", "how much memory is used", "how much ram is in use", "how much memory is in use",
        ],
    ),
    ("cpu", &["islemci kullanimi", "cpu kullanimi", "islemci ne kadar yuklu", "islemci yuku", "islemci ne durumda", "cpu usage", "processor usage", "how busy is cpu", "how busy is processor"]),
    ("ip", &["ip adresim ne", "ip adresim", "ip adresim nedir", "ip adresi ne", "ip adresimi soyle", "yerel ip adresim ne", "what's ip address", "what is ip address", "whats ip address", "ip address", "what's ip", "what is ip"]),
    (
        "slow",
        &[
            "bilgisayar neden yavas", "bilgisayar niye yavas", "bilgisayarim neden yavas", "bilgisayarim niye yavas", "bilgisayar neden bu kadar yavas", "bilgisayar niye bu kadar yavas", "neden yavas", "niye yavas",
            "bilgisayar neden kasiyor", "bilgisayar niye kasiyor", "neden kasiyor", "niye kasiyor", "bilgisayar neden takiliyor", "bilgisayar niye takiliyor", "bilgisayari ne yavaslatiyor", "ne yavaslatiyor",
            "why is computer slow", "why is computer so slow", "why is pc slow", "why is pc so slow", "why is it slow", "why is it so slow", "why is it lagging", "why is pc lagging", "what's slowing computer down", "what's slowing pc down",
        ],
    ),
    (
        "uptime",
        &["bilgisayar ne kadar zamandir acik", "bilgisayar ne zamandir acik", "bilgisayar ne kadardir acik", "how long has computer been on", "how long has pc been on", "uptime"],
    ),
];

/// "Bilgisayarım bugün niye bu kadar yavaş", "why is my pc lagging so much": in any order, but about the PC and nothing else
/// ("internet neden yavaş" is another question).
fn slow_asked(s: &str) -> bool {
    const FILL: &[&str] = &[
        "bu", "kadar", "cok", "boyle", "simdi", "su", "an", "anda", "bugun", "yine", "hala", "birden", "acaba", "calisiyor", "oldu", "ne", "is", "my", "so", "this", "the", "it", "running", "again", "today", "now", "right", "suddenly",
        "much", "been", "has", "pc", "computer", "laptop",
    ];
    const WHY: &[&str] = &["neden", "niye", "nicin", "why"];
    const SLOW: &[&str] = &["yavas", "yavasladi", "yavasliyor", "kasiyor", "takiliyor", "donuyor", "agirlasti", "slow", "sluggish", "lagging", "laggy", "freezing", "stuttering"];
    let w: Vec<&str> = s.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric())).filter(|w| !w.is_empty()).collect();
    let any = |l: &[&str]| w.iter().any(|x| l.contains(x));
    any(WHY) && any(SLOW) && w.iter().all(|x| WHY.contains(x) || SLOW.contains(x) || FILL.contains(x) || x.starts_with("bilgisayar"))
}

fn stat_title(kind: &str, tr: bool) -> &'static str {
    let (a, b) = match kind {
        "disk" => ("Disk", "Disk"),
        "ram" => ("Bellek", "Memory"),
        "cpu" => ("İşlemci", "Processor"),
        "ip" => ("IP adresi", "IP address"),
        "slow" => ("Neden yavaş", "Why it is slow"),
        _ => ("Açık kalma süresi", "Uptime"),
    };
    if tr { a } else { b }
}

/// "yazı tura at", "zar at", "iki zar at", "1 ile 100 arasında bir sayı seç", "rastgele bir sayı
/// söyle", "flip a coin", "roll two dice", "pick a number between 1 and 10".
fn chance_intent(t: &[String]) -> Option<Intent> {
    let w: Vec<&str> = t.iter().map(String::as_str).filter(|w| !POLITE.contains(w)).collect();
    let s = w.join(" ");
    // tokens() has made a 1 of "bir": "bir yazı tura at" is "1 yazi tura at"
    const COIN: &[&str] = &[
        "yazi tura at", "yazi tura", "yazi mi tura mi", "yazi tura atar misin", "1 yazi tura at", "para at", "para atar misin", "1 para at", "flip a coin", "flip coin", "toss a coin",
        "toss coin", "heads or tails", "coin flip", "coin toss",
    ];
    if COIN.contains(&s.as_str()) {
        return Some(Intent::Coin);
    }
    let dice = |n: &str| n.parse::<u8>().ok().filter(|n| (1..=10).contains(n)).map(Intent::Dice);
    match w.as_slice() {
        ["zar", "at"] | ["zar", "atar", "misin"] | ["zar", "atsana"] | ["roll", "a" | "1", "die" | "dice"] | ["roll", "die" | "dice"] => return Some(Intent::Dice(1)),
        [n, "zar", "at"] | [n, "zar", "atar", "misin"] | ["roll", n, "dice" | "die"] => return dice(n),
        _ => {}
    }
    let int = |x: &str| calc_num(x).filter(|v| v.fract() == 0.0 && v.abs() < 1e12).map(|v| v as i64);
    let pick = |a: i64, b: i64| Some(Intent::Pick(a.min(b), a.max(b)));
    // what asks for a number, with "bir" (now 1) and "rastgele" left out
    let asks = |rest: &[&str]| {
        let r: Vec<&str> = rest.iter().copied().filter(|x| !matches!(*x, "1" | "rastgele" | "random" | "a" | "me")).collect();
        matches!(r.as_slice(), ["sayi"] | ["sayi", "sec" | "tut" | "soyle" | "ver" | "secer" | "tutar" | "soyler"] | ["sayi", "sec" | "tut" | "soyle", "misin"] | ["sayi", "secer" | "tutar" | "soyler", "misin"])
    };
    let en_asks = |rest: &[&str]| {
        let r: Vec<&str> = rest.iter().copied().filter(|x| !matches!(*x, "a" | "1" | "random" | "me")).collect();
        matches!(r.as_slice(), ["number"] | ["pick" | "choose" | "give" | "say" | "generate", "number"] | ["think", "of", "number"])
    };
    // "1 ile 100 arasında bir sayı seç", "1'den 100'e kadar bir sayı seç"
    if let Some(k) = w.iter().position(|x| *x == "arasinda" || *x == "kadar").filter(|k| *k >= 2) {
        let (a, b) = match (&w[..k], w[k]) {
            ([a, "ile", b], "arasinda") => (int(a)?, int(b)?),
            ([a, b], "kadar") if a.contains('\'') && b.contains('\'') => (int(a)?, int(b)?),
            _ => return None,
        };
        return asks(&w[k + 1..]).then(|| pick(a, b)).flatten();
    }
    // "pick a number between 1 and 10", "random number from 1 to 6"
    if let Some(k) = w.iter().position(|x| *x == "between" || *x == "from") {
        return match &w[k..] {
            ["between", a, "and", b] | ["from", a, "to", b] if en_asks(&w[..k]) => pick(int(a)?, int(b)?),
            _ => None,
        };
    }
    (asks(&w) || en_asks(&w)).then_some(Intent::Pick(1, 100))
}

/// A number from 0 to `n` - 1, for coins and dice: no more is needed than that it cannot be
/// guessed.
fn draw(n: u64) -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    h.finish() % n.max(1)
}

fn coin_said(heads: bool, tr: bool) -> String {
    match (tr, heads) {
        (true, true) => "Yazı.".into(),
        (true, false) => "Tura.".into(),
        (false, true) => "Heads.".into(),
        (false, false) => "Tails.".into(),
    }
}

fn dice_said(rolled: &[u64], tr: bool) -> String {
    let list = |and: &str| match rolled {
        [] => String::new(),
        [one] => one.to_string(),
        [rest @ .., last] => format!("{} {and} {last}", rest.iter().map(u64::to_string).collect::<Vec<_>>().join(", ")),
    };
    let sum: u64 = rolled.iter().sum();
    match (tr, rolled.len()) {
        (true, 1) => format!("Zar: {}.", list("ve")),
        (true, _) => format!("Zarlar: {}; toplam {sum}.", list("ve")),
        (false, 1) => format!("You rolled a {}.", list("and")),
        (false, _) => format!("You rolled {}: {sum} in all.", list("and")),
    }
}

fn pick_said(n: i64, tr: bool) -> String {
    if tr {
        format!("Seçtiğim sayı: {}.", num_said(n as f64, true))
    } else {
        format!("I picked {}.", num_said(n as f64, false))
    }
}

/// The user's main folders by what they are called, in the way tools::path finds them: the
/// key, its Turkish name and its English one.
const FOLDERS: &[(&str, &str, &str)] = &[
    ("downloads", "İndirilenler", "Downloads"),
    ("documents", "Belgeler", "Documents"),
    ("pictures", "Resimler", "Pictures"),
    ("desktop", "Masaüstü", "Desktop"),
    ("music", "Müzik", "Music"),
    ("videos", "Videolar", "Videos"),
];

/// "indirilenleri", "belgeler klasörünü", "downloads", "documents folder": one of the user's
/// main folders. Desktop, music and videos only with the word folder, as "masaüstünü göster",
/// "müziği aç" and "videoları aç" ask for something else.
fn folder_named(what: &str) -> Option<&'static str> {
    let words: Vec<&str> = what.strip_prefix("the ").unwrap_or(what).split(' ').collect();
    let (name, with_word) = match words.as_slice() {
        [n] => (*n, false),
        [n, f] if ["klasorunu", "klasoru", "klasorumu", "klasorum", "dizinini", "folder"].contains(f) => (*n, true),
        _ => return None,
    };
    const ANY: &[(&str, &[&str])] = &[
        ("downloads", &["indirilenler", "indirilenleri", "indirdiklerim", "indirdiklerimi", "downloads"]),
        ("documents", &["belgeler", "belgeleri", "belgelerim", "belgelerimi", "dokumanlar", "dokumanlarim", "dokumanlarimi", "documents"]),
        ("pictures", &["resimler", "resimleri", "resimlerim", "resimlerimi", "pictures"]),
    ];
    const WITH_WORD: &[(&str, &[&str])] = &[("desktop", &["masaustu", "desktop"]), ("music", &["muzik", "music"]), ("videos", &["videolar", "video", "videos"]), ("pictures", &["fotograflar", "photos"])];
    ANY.iter().chain(WITH_WORD.iter().filter(|_| with_word)).find(|(_, l)| l.contains(&name)).map(|(k, _)| *k)
}

fn folder_names(key: &str) -> (&'static str, &'static str) {
    FOLDERS.iter().find(|(k, _, _)| *k == key).map(|(_, a, b)| (*a, *b)).unwrap_or(("", ""))
}

/// "Kadıköy'e nasıl giderim", "Taksim'e yol tarifi", "directions to the airport": the place to
/// go to. "en yakın eczane nerede", "nearest pharmacy", "pharmacies near me": what to find
/// nearby. Both are for looking at, on the map.
fn places_intent(text: &str, t: &[String], orig: &[String]) -> Option<Intent> {
    let w: Vec<(usize, &str)> = t.iter().enumerate().map(|(i, x)| (i, x.as_str())).filter(|(_, x)| !POLITE.contains(x)).collect();
    let words: Vec<&str> = w.iter().map(|(_, x)| *x).collect();
    let n = words.len();
    let said = |from: usize, to: usize| w[from..to].iter().map(|(j, _)| as_written(text, &orig[*j])).collect::<Vec<_>>().join(" ");
    // ("where is the nearest pharmacy" ne demek: about the words, not the place)
    if words.ends_with(&["ne", "demek"]) || words.iter().any(|x| x.starts_with("cevir") || *x == "translate") {
        return None;
    }
    // Turkish: the place first, with "to" on its end
    // the longer ones first: "Kadıköy için yol tarifi" is not a place called "Kadıköy için"
    const TR_WAY: &[&[&str]] = &[
        &["icin", "yol", "tarifi", "ver"], &["icin", "yol", "tarifi"], &["yol", "tarifi", "verir", "misin"], &["yol", "tarifini", "goster"], &["yol", "tarifi", "ver"], &["nasil", "giderim"],
        &["nasil", "gidilir"], &["nasil", "gidebilirim"], &["nasil", "gidecegim"], &["yol", "tarifi"], &["rota", "olustur"],
    ];
    for ask in TR_WAY {
        if n > ask.len() && n - ask.len() <= 5 && words.ends_with(ask) {
            let k = n - ask.len();
            let mut place = said(0, k);
            if let Some(i) = place.rfind('\'') {
                place.truncate(i);
            } else if ask[0] != "icin" {
                // the ending written on, as speech comes out: "ankaraya", "havalimanına"
                let low = norm(words[k - 1]);
                if let Some(e) = ["ya", "ye", "na", "ne", "a", "e"].iter().find(|e| low.ends_with(*e) && low.chars().count() >= e.len() + 3) {
                    let keep = place.chars().count() - e.len();
                    place = place.chars().take(keep).collect();
                }
            }
            return (!place.is_empty()).then_some(Intent::Directions(place));
        }
    }
    for p in [&["directions", "to"][..], &["get", "directions", "to"], &["navigate", "to"], &["how", "do", "i", "get", "to"], &["how", "i", "get", "to"], &["how", "to", "get", "to"], &["route", "to"]] {
        if words.starts_with(p) && n > p.len() && n - p.len() <= 5 {
            return Some(Intent::Directions(said(p.len(), n)));
        }
    }
    // "en yakın eczane nerede", "yakınımdaki eczaneler", "where is the nearest gas station"
    const NEAR_BEFORE: &[&[&str]] = &[
        &["buraya", "en", "yakin"], &["en", "yakin"], &["yakinimdaki"], &["yakindaki"], &["civardaki"], &["cevredeki"], &["where", "is", "nearest"], &["where's", "nearest"], &["wheres", "nearest"],
        &["find", "nearest"], &["nearest"], &["closest"], &["find", "closest"],
    ];
    const NEAR_ASK: &[&str] = &["nerede", "nerde", "nerededir", "neresi", "bul", "goster", "ara"];
    if let Some(p) = NEAR_BEFORE.iter().find(|p| words.starts_with(p)) {
        let mut rest = &words[p.len()..];
        let asked = rest.last().is_some_and(|x| NEAR_ASK.contains(x));
        // "bul", "göster" and "ara" put an ending on what they find; "nerede" does not
        let found = rest.last().is_some_and(|x| matches!(*x, "bul" | "goster" | "ara"));
        if asked {
            rest = &rest[..rest.len() - 1];
        }
        // in Turkish "en yakın zamanda" is soon, not a place: without an asking word, one word only
        let english = matches!(p[0], "where" | "where's" | "wheres" | "find" | "nearest" | "closest");
        let fits = if asked || english { (1..=3).contains(&rest.len()) } else { rest.len() == 1 && !rest[0].starts_with("zaman") };
        let mut what = said(p.len(), p.len() + rest.len());
        // "en yakın eczaneyi bul": the ending is no part of what is looked for
        if found {
            let low = norm(&what);
            let cut = if ["yi", "yu"].iter().any(|e| low.ends_with(e)) {
                2
            } else {
                let c: Vec<char> = low.chars().collect();
                usize::from(c.len() >= 5 && matches!(c[c.len() - 1], 'i' | 'u') && !"aeiou".contains(c[c.len() - 2]) && what.chars().nth_back(1) != Some('ğ'))
            };
            what = what.chars().take(what.chars().count() - cut).collect();
        }
        return fits.then_some(Intent::Nearby(what));
    }
    for e in [&["near", "me"][..], &["nearby"], &["around", "me"], &["around", "here"]] {
        if words.ends_with(e) {
            let start = usize::from(words.first().is_some_and(|x| matches!(*x, "find" | "show")));
            let end = n - e.len();
            if end > start && end - start <= 3 {
                return Some(Intent::Nearby(said(start, end)));
            }
        }
    }
    None
}

/// A map opened in the browser: directions and places nearby are for looking at.
fn open_map(title: String, url: &str) -> (String, Result<String, String>) {
    open_page(title, url, crate::tools::t("Haritada açtım.", "It's open on the map."))
}

/// A page opened in the browser, under the same switch and question as any page MoonAgent opens.
fn open_page(title: String, url: &str, done: String) -> (String, Result<String, String>) {
    let args = serde_json::json!({ "url": url });
    if crate::perms::refused("open_url").is_some() {
        return (title, Err(off_note()));
    }
    let id = format!("quick_map_{}", crate::notes::now());
    let kind = crate::tools::describe("open_url", &args).1;
    if crate::perms::must_ask("open_url", &args) && !crate::moon::ask_permission(&id, &crate::tools::question("open_url", &args), kind, &args) {
        return (title, Err(crate::tools::t("Kullanıcı izin vermedi.", "You didn't allow it.")));
    }
    (title, crate::shell::open(url, "open").map(|_| done))
}

/// A word as it was written, found by its lowered form: "Istanbul" for "ıstanbul", which the
/// Turkish lowering made of an English capital I.
fn as_written(text: &str, low: &str) -> String {
    text.split_whitespace()
        .map(|w| w.trim_matches(|c: char| !(c.is_alphanumeric() || c == '\'' || c == '’')).replace('’', "'"))
        .find(|w| lower(w) == low)
        .unwrap_or_else(|| low.to_string())
}

/// "25 kere 4 kaç", "80'in yüzde 15'i ne eder", "17 ile 23'ün çarpımı kaç", "what is 7 times 8",
/// "15% of 80": two numbers and what to do with them, and nothing more.
fn calc_intent(text: &str) -> Option<Intent> {
    // the signs as words, so the words below find them: "25+4", "%15", "15%", "6x7"
    let c: Vec<char> = text.chars().collect();
    let mut s = String::with_capacity(text.len() + 16);
    for (i, ch) in c.iter().enumerate() {
        let before = c[..i].iter().rev().find(|x| !x.is_whitespace()).is_some_and(|x| x.is_ascii_digit());
        let after = c[i + 1..].iter().find(|x| !x.is_whitespace()).is_some_and(|x| x.is_ascii_digit());
        match ch {
            '+' => s.push_str(" arti "),
            '×' | '*' => s.push_str(" carpi "),
            '÷' | '/' if before && after => s.push_str(" bolu "),
            'x' | 'X' if before && after => s.push_str(" carpi "),
            '-' | '−' if before && after => s.push_str(" eksi "),
            '%' if after => s.push_str(" yuzde "),
            '%' if before => s.push_str(" percent "),
            '=' | '?' => s.push(' '),
            _ => s.push(*ch),
        }
    }
    let t: Vec<String> = tokens(&s).iter().map(|w| norm(w)).filter(|w| !POLITE.contains(&w.as_str())).collect();
    let mut w: Vec<&str> = t.iter().map(String::as_str).collect();
    for p in [&["what", "is"][..], &["what's"], &["whats"], &["how", "much", "is"], &["calculate"], &["compute"], &["hesapla"]] {
        if w.starts_with(p) {
            w.drain(..p.len());
            break;
        }
    }
    for e in [&["kac", "eder"][..], &["kac", "yapar"], &["ne", "eder"], &["ne", "yapar"], &["esittir", "kac"], &["hesaplar", "misin"], &["kactir"], &["kac"], &["eder"], &["yapar"], &["nedir"], &["esittir"], &["hesapla"], &["equals"]] {
        if w.ends_with(e) {
            w.truncate(w.len() - e.len());
            break;
        }
    }
    // a number said bare ("25") and one with an ending ("80'in", "23'ün")
    let bare = |x: &str| (!x.contains('\'')).then(|| calc_num(x)).flatten();
    let ended = |x: &str| x.contains('\'').then(|| calc_num(x)).flatten();
    let calc = |a: f64, op: char, b: f64| Some(Intent::Calc { a, op, b });
    match w.as_slice() {
        [n, "yuzde", p] => calc(ended(p)?, '%', ended(n)?),
        [a, op, b] => {
            let op = match *op {
                "arti" | "plus" => '+',
                "eksi" | "minus" => '-',
                "carpi" | "kere" | "times" | "x" => '*',
                "bolu" | "over" => '/',
                _ => return None,
            };
            calc(bare(a)?, op, bare(b)?)
        }
        [a, "divided", "by", b] => calc(bare(a)?, '/', bare(b)?),
        [a, "multiplied", "by", b] => calc(bare(a)?, '*', bare(b)?),
        [p, "percent", "of", n] => calc(bare(p)?, '%', bare(n)?),
        [a, "ile" | "ve", b, noun] => {
            let op = match *noun {
                "carpimi" => '*',
                "toplami" => '+',
                "farki" => '-',
                "bolumu" => '/',
                _ => return None,
            };
            calc(bare(a)?, op, ended(b)?)
        }
        _ => None,
    }
}

/// A number as it is written in a sum: "25", "2,5", "1.000" (a thousand, as Turkish writes it),
/// "80'in" (with its ending), "on" (ten, which the words leave as it is before an operator).
fn calc_num(w: &str) -> Option<f64> {
    if w == "on" {
        return Some(10.0);
    }
    let n = w.split('\'').next()?;
    let thousands = !n.contains(',') && n.contains('.') && n.split('.').skip(1).all(|g| g.len() == 3 && g.chars().all(|c| c.is_ascii_digit()));
    let n = if thousands { n.replace('.', "") } else { n.replace(',', ".") };
    if !n.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    n.parse::<f64>().ok().filter(|x| x.is_finite())
}

/// A number as MoonAgent says it: "1.250,5" in Turkish, "1,250.5" in English, at most four
/// decimals.
pub(crate) fn num_said(x: f64, tr: bool) -> String {
    let r = (x.abs() * 10_000.0).round() / 10_000.0;
    let int = r.trunc() as u64;
    let frac = ((r - r.trunc()) * 10_000.0).round() as u64;
    let (th, dec) = if tr { ('.', ',') } else { (',', '.') };
    let digits = int.to_string();
    let mut out = String::new();
    if x < 0.0 && (int > 0 || frac > 0) {
        out.push('-');
    }
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(th);
        }
        out.push(ch);
    }
    if frac > 0 {
        out.push(dec);
        out.push_str(format!("{frac:04}").trim_end_matches('0'));
    }
    out
}

/// The last word a number is read with in Turkish (80 seksen, 1.500 yüz, 2,25 beş), which the
/// ending after it follows: 80'in, 15'i, 6'sı.
fn last_word_tr(x: f64) -> &'static str {
    let s = num_said(x, true);
    let part = s.rsplit(',').next().unwrap_or(&s);
    let mut n: u64 = part.chars().filter(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0);
    if n == 0 {
        return "sıfır";
    }
    let mut zeros = 0;
    while n.is_multiple_of(10) {
        n /= 10;
        zeros += 1;
    }
    const ONES: [&str; 9] = ["bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz"];
    const TENS: [&str; 9] = ["on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan"];
    let d = (n % 10) as usize - 1;
    match zeros {
        0 => ONES[d],
        1 => TENS[d],
        2 => "yüz",
        3..=5 => "bin",
        6..=8 => "milyon",
        _ => "milyar",
    }
}

/// The ending after a word, by its last vowel: of (genitive: seksen'in, yirmi'nin) or its
/// (possessive: beş'i, altı'sı).
fn ending(word: &str, genitive: bool) -> String {
    const VOWELS: &str = "aeıioöuü";
    let v = match word.chars().rev().find(|c| VOWELS.contains(*c)).unwrap_or('e') {
        'a' | 'ı' => 'ı',
        'e' | 'i' => 'i',
        'o' | 'u' => 'u',
        _ => 'ü',
    };
    let open = word.chars().last().is_some_and(|c| VOWELS.contains(c));
    match (genitive, open) {
        (true, true) => format!("n{v}n"),
        (true, false) => format!("{v}n"),
        (false, true) => format!("s{v}"),
        (false, false) => v.to_string(),
    }
}

/// A sum worked out and said: "25 çarpı 4, 100 eder.", "80'in yüzde 15'i 12 eder.",
/// "15% of 80 is 12."
fn calc_said(a: f64, op: char, b: f64, tr: bool) -> Result<String, String> {
    let t = |x: &str, y: &str| if tr { x.to_string() } else { y.to_string() };
    let r = match op {
        '+' => a + b,
        '-' => a - b,
        '*' => a * b,
        '/' if b == 0.0 => return Err(t("Sıfıra bölünemez.", "You can't divide by zero.")),
        '/' => a / b,
        _ => a * b / 100.0,
    };
    if !r.is_finite() || r.abs() >= 1e15 {
        return Err(t("Bu sayı söylenemeyecek kadar büyük.", "That number is too big to say."));
    }
    let (x, y) = (num_said(a, tr), num_said(b, tr));
    // a result with more decimals than are said is about that much
    let scaled = r.abs() * 10_000.0;
    let z = if (scaled - scaled.round()).abs() > 1e-6 { format!("{}{}", t("yaklaşık ", "about "), num_said(r, tr)) } else { num_said(r, tr) };
    let word = |tr_word: &'static str, en_word: &'static str| if tr { tr_word } else { en_word };
    let op_word = match op {
        '+' => word("artı", "plus"),
        '-' => word("eksi", "minus"),
        '*' => word("çarpı", "times"),
        _ => word("bölü", "divided by"),
    };
    Ok(match (op, tr) {
        ('%', true) => format!("{y}'{} yüzde {x}'{} {z} eder.", ending(last_word_tr(b), true), ending(last_word_tr(a), false)),
        ('%', false) => format!("{x}% of {y} is {z}."),
        (_, true) => format!("{x} {op_word} {y}, {z} eder."),
        (_, false) => format!("{x} {op_word} {y} is {z}."),
    })
}

/// Words after a song or a search, as Turkish says them: "Tarkan çal", "kedi videoları aç",
/// "hava durumu ara".
const PLAY_AFTER: &[&str] = &["cal", "calar misin", "calsana", "calabilir misin", "dinlet", "dinletir misin", "dinletsene", "dinlemek istiyorum", "dinleyelim"];
const SHOW_AFTER: &[&str] = &["ac", "acar misin", "acsana", "acabilir misin", "oynat", "oynatir misin", "oynatsana", "izle", "izleyelim", "izlet", "izletir misin", "goster", "gosterir misin"];
const SEARCH_AFTER: &[&str] = &["ara", "arat", "arar misin", "aratir misin", "aratsana", "arasana", "bul", "bulur musun", "bulsana"];
/// What music is called after the name of it: "lofi müzik aç", "Tarkan şarkıları aç".
const MUSIC_NOUN: &[&str] = &[
    "muzik", "muzigi", "muzikler", "muzikleri", "sarki", "sarkiyi", "sarkisi", "sarkisini", "sarkilar", "sarkilari", "sarkilarini", "parcasini", "parcalarini", "albumunu", "albumu", "playlist",
    "playlistimi",
];
/// Words that name no song: "müzik çal" and "en sevdiğim şarkıyı çal" ask for the favourite.
const NO_SONG: &[&str] = &[
    "muzik", "muzigi", "muzikler", "muzikleri", "sarki", "sarkiyi", "sarkilar", "sarkilari", "sarkimi", "sarkilarimi", "bir", "sey", "seyler", "birseyler", "biraz", "bana", "en",
    "sevdigim", "favori", "favorim", "favorimi", "music", "song", "songs", "something", "some", "a",
];
/// With these it is not a song that is asked for: "tekrar çal", "play the next one", "play a game".
const NOT_A_SONG: &[&str] = &["tekrar", "yeniden", "bastan", "sonraki", "onceki", "siradaki", "again", "next", "previous", "last", "oyun", "oyunu", "game", "games", "alarm", "alarmi"];

/// What to play or look for, as it was said, without the ending of a name at its end
/// ("Tarkan'ı" is Tarkan, "Sezen Aksu'dan" Sezen Aksu).
fn named(raw: &[String]) -> String {
    let mut words = raw.to_vec();
    if let Some(last) = words.last_mut() {
        if let Some((stem, end)) = last.split_once('\'') {
            if ["i", "u", "yi", "yu", "ni", "nu", "dan", "den", "tan", "ten"].contains(&norm(end).as_str()) {
                *last = stem.to_string();
            }
        }
    }
    words.join(" ")
}

/// The song in what was said: empty when it names none ("müzik", "en sevdiğim şarkıyı"), None
/// when it is not a song at all ("tekrar", "next"). "biraz" before it and "bir şey" after it go.
fn song(raw: &[String], low: &[String]) -> Option<String> {
    if low.iter().any(|w| NOT_A_SONG.contains(&w.as_str())) {
        return None;
    }
    if low.iter().all(|w| NO_SONG.contains(&w.as_str())) {
        return Some(String::new());
    }
    let (mut from, mut to) = (0, raw.len());
    while from < to && ["biraz", "bana", "some", "a", "little"].contains(&low[from].as_str()) {
        from += 1;
    }
    while to > from && ["bir", "sey", "seyler", "birseyler", "something"].contains(&low[to - 1].as_str()) {
        to -= 1;
    }
    (to - from <= 10).then(|| named(&raw[from..to]))
}

fn music(query: String, app: Option<&str>) -> Intent {
    let mut args = Vec::new();
    if !query.is_empty() {
        args.push(("query", query));
    }
    if let Some(a) = app {
        args.push(("app", a.to_string()));
    }
    Intent::ToolWith("play_music", args)
}

fn search(engine: &str, query: String) -> Intent {
    let mut args = vec![("query", query)];
    if engine != "google" {
        args.push(("engine", engine.to_string()));
    }
    Intent::ToolWith("open_search_page", args)
}

/// Where a search goes, said with its ending: "Google'da", "YouTube'da", "haritada".
fn engine_at(w: &str) -> Option<&'static str> {
    if at(w, &["google"]) {
        Some("google")
    } else if at(w, &["youtube"]) {
        Some("youtube")
    } else if at(w, &["vikipedi", "vikipedia", "wikipedia"]) {
        Some("wikipedia")
    } else if at(w, &["harita", "haritalar"]) {
        Some("maps")
    } else {
        None
    }
}

/// Where something plays, said with its ending: "YouTube'da", "Spotify'da", "tarayıcımda".
fn player_at(w: &str) -> Option<&'static str> {
    if at(w, &["youtube"]) {
        Some("youtube")
    } else if at(w, &["spotify"]) {
        Some("spotify")
    } else if w.starts_with("tarayici") && (w.ends_with("da") || w.ends_with("de")) {
        Some("browser")
    } else {
        None
    }
}

/// "youtube'da", "youtubeda", "spotify'dan": one of these places, said with the ending of in or from.
fn at(w: &str, names: &[&str]) -> bool {
    names.iter().any(|p| w.strip_prefix(p).is_some_and(|e| matches!(e.trim_start_matches('\''), "da" | "de" | "ta" | "te" | "dan" | "den")))
}

/// "YouTube'da kedi videoları aç", "Tarkan çal", "Spotify'da Duman çal", "play some jazz",
/// "Google'da hava durumu ara", "search YouTube for cats": what to play or look for, and where.
fn play_intent(text: &str) -> Option<Intent> {
    let (raw, low): (Vec<String>, Vec<String>) = text
        .split_whitespace()
        .map(|w| w.replace('’', "'").trim_matches(|c: char| !(c.is_alphanumeric() || c == '\'')).to_string())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let l = norm(&w);
            (w, l)
        })
        .filter(|(_, l)| !POLITE.contains(&l.as_str()))
        .unzip();
    let n = low.len();
    if n < 2 {
        return None;
    }
    let joined = low.join(" ");
    // how many words the asking at the end takes ("çalar mısın" two)
    let tail = |l: &[&str]| l.iter().filter(|v| joined.ends_with(&format!(" {v}"))).map(|v| v.split(' ').count()).max();
    // the place at the start ("YouTube'da kedi ara") or right before the asking ("kedi
    // videolarını YouTube'da ara"), and the words between
    let placed = |k: usize, of: fn(&str) -> Option<&'static str>| {
        of(&low[0]).map(|p| (p, 1, n - k)).or_else(|| (n - k >= 2).then(|| of(&low[n - k - 1]).map(|p| (p, 0, n - k - 1))).flatten()).filter(|(_, from, to)| to > from)
    };
    if let Some((e, from, to)) = tail(SEARCH_AFTER).and_then(|k| placed(k, engine_at)) {
        return Some(search(e, named(&raw[from..to])));
    }
    if let Some(k) = tail(&["googlela", "google'la", "googlelar misin", "googlelasana"]).filter(|k| n > *k) {
        return Some(search("google", named(&raw[..n - k])));
    }
    if let Some((p, from, to)) = tail(SHOW_AFTER).or_else(|| tail(PLAY_AFTER)).and_then(|k| placed(k, player_at)) {
        let q = song(&raw[from..to], &low[from..to])?;
        return match p {
            "youtube" => (!q.is_empty()).then(|| Intent::ToolWith("youtube_play", vec![("query", q)])),
            p => Some(music(q, Some(p))),
        };
    }
    if let Some(k) = tail(PLAY_AFTER).filter(|k| n > *k) {
        return song(&raw[..n - k], &low[..n - k]).map(|q| music(q, None));
    }
    if let Some(k) = tail(&["ac", "acar misin", "acsana", "acabilir misin", "koy", "koyar misin", "koysana"]).filter(|k| n > *k && MUSIC_NOUN.contains(&low[n - k - 1].as_str())) {
        return song(&raw[..n - k], &low[..n - k]).map(|q| music(q, None));
    }
    // English: "play some jazz", "play lofi on YouTube", "watch cats on YouTube"
    let on = |a: &str, b: &str| n >= 4 && low[n - 2] == a && low[n - 1] == b;
    let (end, place) = if on("on", "youtube") {
        (n - 2, Some("youtube"))
    } else if on("on", "spotify") {
        (n - 2, Some("spotify"))
    } else if on("in", "browser") {
        (n - 2, Some("browser"))
    } else {
        (n, None)
    };
    // a Turkish sentence that starts with an English word ("google drive'ı aç") is not one of these
    if [OPEN_AFTER, GO_AFTER, SHOW_AFTER, PLAY_AFTER, SEARCH_AFTER, CLOSE_AFTER].iter().any(|l| tail(l).is_some()) {
        return None;
    }
    let engine = |w: &str| match w {
        "google" => Some("google"),
        "youtube" => Some("youtube"),
        "wikipedia" => Some("wikipedia"),
        "maps" | "map" => Some("maps"),
        _ => None,
    };
    match low[0].as_str() {
        "play" | "watch" if end > 1 => {
            let q = song(&raw[1..end], &low[1..end])?;
            match place {
                Some("youtube") => (!q.is_empty()).then(|| Intent::ToolWith("youtube_play", vec![("query", q)])),
                _ if low[0] == "watch" => None,
                p => Some(music(q, p)),
            }
        }
        // "search YouTube for cats", "search for cats on Google", "look up Atatürk on Wikipedia"
        "search" | "look" => {
            let start = if low[0] == "look" { (low[1] == "up").then_some(2)? } else { 1 };
            if n > start + 2 && low[start + 1] == "for" {
                if let Some(e) = engine(&low[start]) {
                    return Some(search(e, raw[start + 2..].join(" ")));
                }
            }
            let start = if low.get(start).is_some_and(|w| w == "for") { start + 1 } else { start };
            if n >= start + 3 && low[n - 2] == "on" {
                if let Some(e) = engine(&low[n - 1]) {
                    return Some(search(e, raw[start..n - 2].join(" ")));
                }
            }
            None
        }
        "google" => Some(search("google", raw[1..].join(" "))),
        _ => None,
    }
}

/// Words asking for an app to be closed, after it in Turkish and before it in English.
const CLOSE_AFTER: &[&str] = &["kapat", "kapatir misin", "kapatsana", "kapatabilir misin", "sonlandir"];
const CLOSE_BEFORE: &[&str] = &["close", "quit", "exit"];

/// "Spotify'ı kapat", "close Chrome": the app's name in the ways it may be meant.
fn close_intent(t: &[String]) -> Option<Intent> {
    let joined = t.iter().map(String::as_str).filter(|w| !POLITE.contains(w)).collect::<Vec<_>>().join(" ");
    let what = CLOSE_AFTER
        .iter()
        .find_map(|v| joined.strip_suffix(v).and_then(|h| h.strip_suffix(' ')))
        .or_else(|| CLOSE_BEFORE.iter().find_map(|v| joined.strip_prefix(v).and_then(|h| h.strip_prefix(' '))))?;
    app_names(what).map(Intent::CloseApp)
}

/// "spotify" as it is shown: "Spotify", "Visual Studio Code".
fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// What the quick path says when the user switched a kind of task off.
pub(crate) fn off_note() -> String {
    crate::tools::t("Bu iş Ayarlar ▸ MoonAgent ▸ İzinler’de kapalı; oradan açabilirsin.", "This is turned off in Settings ▸ MoonAgent ▸ Permissions; you can turn it on there.")
}

/// Words asking for something to be opened, after it as Turkish says them ("Spotify'ı aç"), and
/// before it in English ("open Spotify"). Going to (git, visit) is only for websites.
const OPEN_AFTER: &[&str] = &["ac", "acar misin", "acsana", "acabilir misin", "baslat", "baslatir misin", "baslatsana", "calistir", "calistirir misin", "calistirsana"];
const GO_AFTER: &[&str] = &["git", "gir", "gider misin", "gir misin"];
const OPEN_BEFORE: &[&str] = &["open", "launch", "start", "run"];
const GO_BEFORE: &[&str] = &["go to", "visit"];
/// Websites people ask for by name alone: "youtube'a git", or "netflix'i aç" with no Netflix app.
const SITES: &[(&str, &str)] = &[
    ("youtube", "https://www.youtube.com"),
    ("google", "https://www.google.com"),
    ("gmail", "https://mail.google.com"),
    ("google drive", "https://drive.google.com"),
    ("google maps", "https://maps.google.com"),
    ("google haritalar", "https://maps.google.com"),
    ("gemini", "https://gemini.google.com"),
    ("chatgpt", "https://chatgpt.com"),
    ("instagram", "https://www.instagram.com"),
    ("twitter", "https://x.com"),
    ("facebook", "https://www.facebook.com"),
    ("tiktok", "https://www.tiktok.com"),
    ("reddit", "https://www.reddit.com"),
    ("linkedin", "https://www.linkedin.com"),
    ("netflix", "https://www.netflix.com"),
    ("twitch", "https://www.twitch.tv"),
    ("spotify", "https://open.spotify.com"),
    ("whatsapp", "https://web.whatsapp.com"),
    ("whatsapp web", "https://web.whatsapp.com"),
    ("outlook", "https://outlook.live.com"),
    ("github", "https://github.com"),
    ("wikipedia", "https://www.wikipedia.org"),
    ("vikipedi", "https://tr.wikipedia.org"),
    ("x", "https://x.com"),
    ("bing", "https://www.bing.com"),
    ("duckduckgo", "https://duckduckgo.com"),
    ("yandex", "https://yandex.com.tr"),
    ("yahoo", "https://www.yahoo.com"),
    ("pinterest", "https://www.pinterest.com"),
    ("tumblr", "https://www.tumblr.com"),
    ("threads", "https://www.threads.com"),
    ("snapchat", "https://www.snapchat.com"),
    ("discord", "https://discord.com/app"),
    ("telegram", "https://web.telegram.org"),
    ("eksi sozluk", "https://eksisozluk.com"),
    ("quora", "https://www.quora.com"),
    ("medium", "https://medium.com"),
    ("stack overflow", "https://stackoverflow.com"),
    ("stackoverflow", "https://stackoverflow.com"),
    ("imdb", "https://www.imdb.com"),
    ("letterboxd", "https://letterboxd.com"),
    ("goodreads", "https://www.goodreads.com"),
    ("youtube music", "https://music.youtube.com"),
    ("soundcloud", "https://soundcloud.com"),
    ("apple music", "https://music.apple.com"),
    ("prime video", "https://www.primevideo.com"),
    ("disney plus", "https://www.disneyplus.com"),
    ("blutv", "https://www.blutv.com"),
    ("exxen", "https://www.exxen.com"),
    ("kick", "https://kick.com"),
    ("trendyol", "https://www.trendyol.com"),
    ("hepsiburada", "https://www.hepsiburada.com"),
    ("n11", "https://www.n11.com"),
    ("sahibinden", "https://www.sahibinden.com"),
    ("ciceksepeti", "https://www.ciceksepeti.com"),
    ("cicek sepeti", "https://www.ciceksepeti.com"),
    ("letgo", "https://www.letgo.com"),
    ("dolap", "https://dolap.com"),
    ("yemeksepeti", "https://www.yemeksepeti.com"),
    ("getir", "https://getir.com"),
    ("akakce", "https://www.akakce.com"),
    ("cimri", "https://www.cimri.com"),
    ("amazon", "https://www.amazon.com.tr"),
    ("ebay", "https://www.ebay.com"),
    ("etsy", "https://www.etsy.com"),
    ("aliexpress", "https://www.aliexpress.com"),
    ("booking", "https://www.booking.com"),
    ("airbnb", "https://www.airbnb.com"),
    ("tripadvisor", "https://www.tripadvisor.com"),
    ("duolingo", "https://www.duolingo.com"),
    ("khan academy", "https://www.khanacademy.org"),
    ("coursera", "https://www.coursera.org"),
    ("udemy", "https://www.udemy.com"),
    ("eba", "https://www.eba.gov.tr"),
    ("e devlet", "https://www.turkiye.gov.tr"),
    ("e-devlet", "https://www.turkiye.gov.tr"),
    ("edevlet", "https://www.turkiye.gov.tr"),
    ("notion", "https://www.notion.so"),
    ("figma", "https://www.figma.com"),
    ("canva", "https://www.canva.com"),
    ("gitlab", "https://gitlab.com"),
    ("google translate", "https://translate.google.com"),
    ("google ceviri", "https://translate.google.com"),
    ("google calendar", "https://calendar.google.com"),
    ("google takvim", "https://calendar.google.com"),
    ("google docs", "https://docs.google.com"),
    ("google fotograflar", "https://photos.google.com"),
    ("google photos", "https://photos.google.com"),
    ("steam", "https://store.steampowered.com"),
    ("epic games", "https://store.epicgames.com"),
];

/// The website a name (folded) stands for, when it is one of SITES.
pub(crate) fn site(name: &str) -> Option<&'static str> {
    SITES.iter().find(|(n, _)| *n == name).map(|(_, u)| *u)
}

/// Sites that are desktop apps on many PCs too: "spotify'a git" may mean the Spotify window
/// already open, which the model sorts out. "Spotify'ı aç" opens the app, or the site without one.
const APPS_TOO: &[&str] = &["spotify", "whatsapp", "outlook", "netflix", "chatgpt"];

/// Names the quick path leaves to the model: "ayarları aç" may mean Windows' Settings or
/// FoolMoon's own; "bunu kapat", "sekmeyi kapat" and "open a new tab" are about what is in front,
/// and "her şeyi kapat" about every app, none of them an app by its name.
const NOT_AN_APP: &[&str] = &["mute", 
    "ayarlar", "settings", "ayar", "bu", "bunu", "su", "sunu", "o", "onu", "pencere", "sekme", "sekmeler", "yeni sekme", "yeni pencere", "uygulama", "uygulamalar", "program", "programlar", "her sey",
    "hepsi", "hepsini", "tumu", "tumunu", "it", "this", "that", "window", "windows", "tab", "tabs", "all tabs", "new tab", "a new tab", "new window", "a new window", "app", "apps", "all apps",
    "everything", "all",
];
/// The endings of a website address people type; a file's ("rapor.docx") is none of them, so
/// .ai (an Illustrator drawing) and .au (a sound) are left to the model.
const TLDS: &[&str] = &[
    "com", "net", "org", "io", "dev", "app", "co", "tr", "me", "tv", "info", "gg", "edu", "gov", "xyz", "uk", "de", "fr", "eu", "us", "ly", "fm", "cc", "biz", "site", "online", "store", "tech", "blog", "news", "nl", "it", "es", "ru", "jp", "ca", "in",
];

/// "github.com", "www.youtube.com", "eksisozluk.com/basliklar": an address, without the Turkish
/// ending after an apostrophe.
fn web_address(w: &str) -> Option<String> {
    let w = w.split(['\'', '’']).next().unwrap_or(w).trim_end_matches(['.', ',', '!', '?']).to_lowercase();
    let w = w.strip_prefix("https://").or_else(|| w.strip_prefix("http://")).unwrap_or(&w).to_string();
    let host = w.split('/').next().unwrap_or_default();
    let labels: Vec<&str> = host.split('.').collect();
    let ok = labels.len() >= 2 && labels.iter().all(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) && TLDS.contains(labels.last()?);
    ok.then_some(w)
}

/// An app or a website asked for by name and nothing more.
fn open_intent(text: &str, t: &[String]) -> Option<Intent> {
    // an address, read from the text as typed (the words split it at its slashes and colon), with
    // nothing but the asking around it; "chrome'da github.com'u aç" says more and goes to the model
    let raw: Vec<&str> = text.split_whitespace().collect();
    if let Some(i) = raw.iter().position(|w| web_address(w).is_some()) {
        let rest = raw.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, w)| norm(w.trim_matches(|c: char| !c.is_alphanumeric() && c != '\''))).filter(|w| !w.is_empty() && !POLITE.contains(&w.as_str())).collect::<Vec<_>>().join(" ");
        let asked = [OPEN_AFTER, GO_AFTER, OPEN_BEFORE, GO_BEFORE].iter().any(|l| l.contains(&rest.as_str()));
        return asked.then(|| web_address(raw[i])).flatten().map(Intent::OpenUrl);
    }
    let said: Vec<&str> = t.iter().map(String::as_str).filter(|w| !POLITE.contains(w)).collect();
    let joined = said.join(" ");
    let ends = |l: &[&str]| l.iter().filter_map(|v| joined.strip_suffix(v).and_then(|h| h.strip_suffix(' '))).next().map(str::to_string);
    let starts = |l: &[&str]| l.iter().filter_map(|v| joined.strip_prefix(v).and_then(|h| h.strip_prefix(' '))).next().map(str::to_string);
    // "youtube'a git", "instagram'a gir", "go to reddit": a website known by its name
    if let Some(w) = ends(GO_AFTER).or_else(|| starts(GO_BEFORE)) {
        let w = w.strip_prefix("the ").unwrap_or(&w);
        let name = w.split_once('\'').map_or(w, |(stem, _)| stem);
        // the ending written on, as speech comes out: "vikipediye git", "instagrama gir"
        let found = site(name).map(|u| (name, u)).or_else(|| ["ya", "ye", "a", "e"].iter().find_map(|e| name.strip_suffix(e).and_then(|s| site(s).map(|u| (s, u)))));
        return found.filter(|(n, _)| !APPS_TOO.contains(n)).map(|(_, u)| Intent::OpenUrl(u.into()));
    }
    // "indirilenleri aç", "belgeler klasörünü göster", "open the downloads folder"
    if let Some(f) = ends(OPEN_AFTER).or_else(|| ends(&["goster", "gosterir misin"])).or_else(|| starts(OPEN_BEFORE)).or_else(|| starts(&["show"])).and_then(|w| folder_named(&w)) {
        return Some(Intent::Folder(f));
    }
    // "Chrome'u yeniden başlat" closes it first: more than opening it, so the model does that
    if ["yeniden", "tekrar", "bastan"].iter().any(|r| ["baslat", "calistir"].iter().any(|v| joined.contains(&format!("{r} {v}")))) {
        return None;
    }
    let what = ends(OPEN_AFTER).or_else(|| starts(OPEN_BEFORE))?;
    app_names(&what).map(Intent::OpenApp)
}

/// The ways an app's name may be meant, from the words that name it ("hesap makinesini",
/// "Spotify uygulamasını", "the Spotify app"): with and without a Turkish ending. None when the
/// words say more than a name: a place in an app, a file, a number, the music itself.
fn app_names(what: &str) -> Option<Vec<String>> {
    // ("launch the game Hades")
    let what = what.strip_prefix("the ").unwrap_or(what);
    let what = what.strip_prefix("game ").filter(|w| !["bar", "pass", "mode", "center", "centre"].contains(w)).unwrap_or(what).trim();
    let mut words: Vec<&str> = what.split(' ').collect();
    // "Spotify uygulamasını aç", "open the Spotify app"
    if words.len() > 1 && ["uygulamasini", "uygulamasi", "programini", "programi", "oyununu", "app", "application"].contains(words.last().unwrap_or(&"")) {
        words.pop();
    }
    // "YouTube'da kedi videoları aç", "rapor 2'yi aç" or a file ("rapor.docx'i aç") ask for more than an app
    let place = |w: &str| w.split_once('\'').is_some_and(|(_, e)| ["da", "de", "ta", "te", "dan", "den", "tan", "ten", "daki", "deki"].contains(&e));
    // "müziği aç" is about what plays; Spotify and YouTube are apps as well
    let media = |w: &str| MEDIA_THING.contains(&w) && !w.starts_with("spotify") && !w.starts_with("youtube");
    if words.is_empty() || words.len() > 3 || words.iter().any(|w| place(w) || w.chars().any(|c| c.is_ascii_digit() || c == '.') || media(w)) {
        return None;
    }
    let (last, head) = words.split_last()?;
    let join = |w: &str| if head.is_empty() { w.to_string() } else { format!("{} {w}", head.join(" ")) };
    let mut names = Vec::new();
    match last.split_once('\'') {
        Some((stem, _)) => names.push(join(stem)),
        None => {
            names.push(join(last));
            // hesap makinesi-ni, kamera-yı, terminal-i (folded: ı and ü read as i and u)
            for end in ["ni", "nu", "yi", "yu", "i", "u"] {
                if let Some(stem) = last.strip_suffix(end).filter(|s| s.chars().count() >= 2) {
                    names.push(join(stem));
                }
            }
        }
    }
    if names.iter().any(|n| NOT_AN_APP.contains(&n.as_str())) {
        return None;
    }
    Some(names)
}

/// "Ada'yı bir saat sustur", "WhatsApp bildirimlerini kapat", "mute Ada for an hour", "unmute WhatsApp".
fn hush_intent(t: &[String]) -> Option<Intent> {
    const POLITE: &[&str] = &["lutfen", "please", "moon", "artik"];
    let (secs, used) = duration(t).map_or((None, vec![]), |(s, u)| (Some(s), u));
    let mut w: Vec<&str> = t.iter().enumerate().filter(|(i, w)| !used.contains(i) && !POLITE.contains(&w.as_str())).map(|(_, w)| w.as_str()).collect();
    let all = w.len();
    w.retain(|x| !matches!(*x, "bugun" | "today" | "bugunluk"));
    let today = w.len() < all;
    let mut cut = |end: &[&str]| -> bool {
        let is = w.len() > end.len() && w.ends_with(end);
        if is {
            w.truncate(w.len() - end.len());
        }
        is
    };
    let on = [&["susturmayi", "birak"][..], &["susturmayi", "kaldir"], &["susturmasini", "kaldir"], &["bildirimlerini", "ac"], &["bildirimlerini", "tekrar", "ac"]].iter().any(|e| cut(e));
    let off = !on && [&["sustur"][..], &["susturur", "musun"], &["sustursana"], &["bildirimlerini", "kapat"], &["bildirimlerini", "sessize", "al"]].iter().any(|e| cut(e));
    let mut back = on;
    if !on && !off {
        match w.first() {
            Some(&"mute" | &"silence") => {}
            Some(&"unmute") => back = true,
            _ => return None,
        }
        w.remove(0);
    }
    w.retain(|x| {
        !matches!(*x, "for" | "the" | "from" | "icin" | "boyunca" | "bildirimlerini" | "bildirimleri" | "notifications" | "messages" | "mesajlarini" | "all" | "until" | "forever" | "hep")
    });
    let name = w.join(" ");
    // whose they are: "Ada'nın", "Ada's"; app_names takes the other endings off
    let name = ["'nin", "'nun", "'in", "'un", "'s"].iter().find_map(|e| name.strip_suffix(e)).unwrap_or(&name);
    const THINGS: &[&str] = &["ses", "sesi", "sound", "volume", "mikrofon", "mikrofonu", "mikrofonumu", "mic", "microphone", "muzik", "muzigi", "music", "video", "videoyu", "pc", "computer", "bilgisayar", "bilgisayari", "telefon", "telefonu", "phone", "tab", "sekmeyi", "it", "this", "that", "bunu", "onu", "sunu"];
    if name.is_empty() || THINGS.contains(&name) {
        return None;
    }
    let who = app_names(name)?;
    let minutes = match (back, secs, today) {
        (true, ..) => None,
        (_, Some(s), _) => Some((s / 60).max(1)),
        (_, None, true) => Some(24 * 60),
        _ => Some(0),
    };
    Some(Intent::Hush { who, minutes })
}

/// "iş masasını aç", "oyun masasına geç", "bunu iş masası olarak kaydet", "open my work desk", "save this as my work desk".
/// `orig` is the sentence as it was written, for the name.
fn desk_intent(t: &[String], orig: &[String]) -> Option<Intent> {
    const DESK: &[&str] = &["masa", "masasi", "masasini", "masasina", "masami", "masama", "masayi", "masaya", "desk"];
    const FILL: &[&str] = &[
        "bu", "bunu", "sunu", "su", "duzeni", "duzen", "pencereleri", "pencerelerimi", "pencereler", "acik", "simdiki", "benim", "bana", "lutfen", "hadi", "moon", "my", "the", "a", "an", "this", "these", "as", "please",
        "windows", "up", "to", "back", "me", "for",
    ];
    let Some(at) = t.iter().position(|w| DESK.contains(&w.as_str())) else {
        // "ödevime dön", "ödevimi burada bırak", "back to my homework": a desk of that name is meant, and only when there is one
        let w: Vec<&str> = t.iter().map(String::as_str).collect();
        let (what, name) = match w[..] {
            [n, "don"] | [n, "devam"] | [n, "devam", "et" | "edelim"] | ["hadi", n, "don" | "donelim"] | [n, "donelim"] => ("open", n),
            ["back", "to", "my", n] | ["back", "to", n] | ["go" | "get", "back", "to", "my", n] | ["continue" | "resume", "my", n] => ("open", n),
            [n, "burada", "birak"] | [n, "burada", "birakiyorum"] | ["leave", "my", n, "here"] | ["save", "my", n, "here"] => ("save", n),
            _ => return None,
        };
        return crate::desks::homeward(name).map(|name| Intent::Desk { what, name });
    };
    let rest: Vec<&str> = t[at + 1..].iter().map(String::as_str).filter(|w| !FILL.contains(w)).collect();
    let save_tr = matches!(rest[..], ["olarak", "kaydet"] | ["diye", "kaydet"] | ["olarak", "sakla"] | ["diye", "sakla"] | ["olarak", "kaydeder", "misin"]);
    let open_tr = matches!(rest[..], ["ac"] | ["kur"] | ["getir"] | ["gec"] | ["don"] | ["acar", "misin"] | ["kurar", "misin"] | ["gecelim"] | ["acalim"]);
    let (what, from) = match (t[0].as_str(), save_tr, open_tr) {
        (_, true, _) => ("save", 0),
        (_, _, true) => ("open", 0),
        ("save" | "keep", ..) if rest.is_empty() => ("save", 1),
        ("open" | "switch" | "load" | "bring" | "restore", ..) if rest.is_empty() => ("open", 1),
        ("go" | "set" | "get", ..) if rest.is_empty() && t.len() > 2 => ("open", 1),
        _ => return None,
    };
    let name = (from..at).filter(|&i| !FILL.contains(&t[i].as_str())).map(|i| orig[i].trim_matches(['"', '“', '”', '\'', ',', '.'])).collect::<Vec<_>>().join(" ");
    let last = |n: &str| ["onceki", "eski", "previous", "last", "old"].contains(&norm(n).as_str());
    if what == "open" && last(&name) {
        return Some(Intent::Desk { what: "back", name: String::new() });
    }
    // a table somebody buys or lays is no desk of windows: a name of a word or three
    (!name.is_empty() && name.split(' ').count() <= 3).then(|| Intent::Desk { what, name: capital(&name) })
}

/// The first letter large, as a name is written: "iş" → "İş".
pub(crate) fn capital(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some('i') if crate::tools::tr() => format!("İ{}", c.as_str()),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// "bilgisayarı uyanık tut", "iki saat uyuma", "ekran kapanmasın", "keep the PC awake for 2 hours", "artık uyuyabilirsin".
fn awake_intent(t: &[String]) -> Option<Intent> {
    let (secs, used) = duration(t).map_or((None, vec![]), |(s, u)| (Some(s), u));
    const FILL: &[&str] = &[
        "lutfen", "please", "moon", "for", "the", "my", "boyunca", "icin", "bilgisayar", "bilgisayari", "bilgisayarim", "bilgisayarimi", "pc", "pc'yi", "computer", "ekran", "ekrani", "screen", "display", "sakin", "on",
    ];
    let w: Vec<&str> = t.iter().enumerate().filter(|(i, w)| !used.contains(i) && !FILL.contains(&w.as_str())).map(|(_, w)| w.as_str()).collect();
    match w[..] {
        ["uyanik", "tut"] | ["uyanik", "kal"] | ["uyuma"] | ["uyumasin"] | ["uykuya", "gecme"] | ["uykuya", "gecmesin"] | ["uykuya", "dalma"] | ["uykuya", "dalmasin"] | ["kapanmasin"] | ["kararmasin"] | ["acik", "kalsin"]
        | ["keep", "awake"] | ["stay", "awake"] | ["don't", "sleep"] | ["dont", "sleep"] | ["do", "not", "sleep"] | ["keep"]
            if w != ["keep"] || t.iter().any(|x| x == "on") && t.iter().any(|x| x == "screen" || x == "display") =>
        {
            // ("açık kalsın" alone may be about anything)
            if w == ["acik", "kalsin"] && !t.iter().any(|x| x.starts_with("ekran") || x.starts_with("bilgisayar")) {
                return None;
            }
            Some(Intent::Awake(Some(secs.map_or(0, |s| (s / 60).max(1)))))
        }
        ["artik", "uyuyabilir"] | ["artik", "uyuyabilirsin"] | ["uyuyabilirsin"] | ["uyuyabilir"] | ["uyanik", "tutma"] | ["uyanik", "tutmayi", "birak"] | ["uyanik", "kalma"] | ["can", "sleep"] | ["can", "sleep", "now"]
        | ["let", "sleep"] | ["stop", "keeping", "awake"] | ["you", "can", "sleep", "now"] | ["you", "can", "sleep"] => Some(Intent::Awake(None)),
        _ => None,
    }
}

/// "ekrandaki QR kodunu oku", "QR kodu aç", "read the QR code", "what does this QR code say".
fn code_intent(t: &[String]) -> Option<Intent> {
    const FILL: &[&str] = &[
        "ekrandaki", "ekranda", "ekran", "su", "bu", "sunu", "bunu", "bana", "lutfen", "moon", "kod", "kodu", "kodunu", "kodunda", "kodda", "karekodu", "karekod", "the", "this", "that", "on", "my", "screen", "code", "please", "me", "for",
        "olan", "gorunen",
    ];
    if !t.iter().any(|w| matches!(w.as_str(), "qr" | "karekod" | "karekodu" | "karekodda" | "qr'i" | "qr'yi")) {
        return None;
    }
    let w: Vec<&str> = t.iter().map(String::as_str).filter(|w| !FILL.contains(w) && !matches!(*w, "qr" | "karekodda" | "qr'i" | "qr'yi")).collect();
    match w[..] {
        ["oku"] | ["okur", "musun"] | ["tara"] | ["coz"] | ["kopyala"] | ["ne", "yaziyor"] | ["ne", "diyor"] | ["ne", "var"] | ["read"] | ["scan"] | ["copy"] | ["what", "does", "say"] | ["what's", "in"] => Some(Intent::Code { open: false }),
        ["ac"] | ["acar", "misin"] | ["oku", "ve", "ac"] | ["open"] | ["follow"] => Some(Intent::Code { open: true }),
        _ => None,
    }
}

/// "hangi sekme açık", "şu an hangi sitedeyim", "what tab is open": a question about the page itself, nothing about what is on it.
fn page_intent(t: &[String]) -> Option<Intent> {
    const FILL: &[&str] = &["su", "an", "anda", "simdi", "bende", "tarayicida", "tarayicimda", "browserda", "moon", "lutfen", "bana", "soyle", "right", "now", "currently", "in", "my", "the", "browser", "tell", "me"];
    let said = t.iter().map(|w| norm(w)).filter(|w| !FILL.contains(&w.as_str())).collect::<Vec<_>>().join(" ");
    const ASKED: &[&str] = &[
        "hangi sekme acik", "hangi sekmedeyim", "hangi sekmede", "acik sekme ne", "acik sekme hangisi", "acik olan sekme ne", "hangi sayfa acik", "hangi sayfadayim", "acik sayfa ne", "hangi site acik", "hangi sitedeyim",
        "what tab is open", "which tab is open", "what page is open", "which page is open", "what tab am i on", "which tab am i on", "what page am i on", "which page am i on", "what site am i on", "which site am i on", "what website am i on", "which website am i on",
    ];
    ASKED.contains(&said.as_str()).then_some(Intent::PageNow)
}

fn media_intent(t: &[String]) -> Option<Intent> {
    let thing = t.iter().any(|w| MEDIA_THING.contains(&w.as_str()));
    let rest: Vec<&str> = t.iter().map(String::as_str).filter(|w| !MEDIA_FILL.contains(w)).collect();
    let said = rest.join(" ");
    let one_of = |l: &[&str]| l.contains(&said.as_str());
    // what is playing: asked as a question
    if one_of(&["ne caliyor", "ne caliniyor", "ne", "hangisi", "ne bu", "adi ne", "ismi ne", "kimin", "kim soyluyor", "what's playing", "what is playing", "whats playing", "what is", "what's", "which", "name", "who sings"]) && (thing || said.contains("caliyor") || said.contains("calini") || said.contains("playing")) {
        return Some(Intent::NowPlaying);
    }
    // volume: "sesi kıs", "sesi biraz aç", "volume up", "turn it down", "sessize al"
    let vol = t.iter().any(|w| matches!(w.as_str(), "ses" | "sesi" | "volume" | "sesini" | "sesin"));
    let rest_vol: Vec<&str> = rest.iter().copied().filter(|w| !matches!(*w, "ses" | "sesi" | "sesini" | "sesin" | "volume" | "turn")).collect();
    // "sesi biraz daha aç", "sesi çok kıs": by how much, which a step answers the same
    let v = rest_vol.iter().copied().filter(|w| !matches!(*w, "daha" | "da" | "de" | "az" | "cok" | "tamamen")).collect::<Vec<_>>().join(" ");
    // "unmute", "sessizden çıkar": the sound back on, at the level it had
    if ["unmute", "sessizden cikar", "sessizi kapat", "sessiz modu kapat", "sesi geri ac", "sesi geri getir", "turn sound back on", "sound back on"].contains(&said.as_str()) {
        return Some(Intent::Media("unmute"));
    }
    if vol || said.starts_with("turn ") || said == "sessize al" || said == "mute" {
        if vol {
            if let Some(v) = volume_asked(&rest_vol) {
                return Some(v);
            }
        }
        if ["sonuna kadar ac", "sonuna kadar artir", "sonuna kadar yukselt", "en yuksege getir", "full", "max", "all way up", "all up"].contains(&v.as_str()) {
            return Some(Intent::Volume(100));
        }
        if ["yariya indir", "yariya kis", "yariya dusur", "yariya getir", "to half", "half", "halfway"].contains(&v.as_str()) {
            return Some(Intent::Volume(50));
        }
        let up = ["ac", "artir", "arttir", "yukselt", "yukari", "up", "ac biraz", "acar misin", "artirir misin", "acsana", "artirsana"];
        let down = ["kis", "azalt", "dusur", "indir", "alcalt", "asagi", "down", "kisar misin", "azaltir misin", "kissana", "azaltsana"];
        let mute = ["kapat", "kapatir misin", "kapatsana", "sustur", "sessize al", "mute"];
        if up.contains(&v.as_str()) {
            return Some(Intent::Media("volume-up"));
        }
        if down.contains(&v.as_str()) {
            return Some(Intent::Media("volume-down"));
        }
        if mute.contains(&v.as_str()) {
            return Some(Intent::Media("mute"));
        }
        return None;
    }
    let pause_bare = ["duraklat", "pause", "duraklatir misin", "duraklatsana"];
    let pause = ["durdur", "dur", "kes", "stop", "sustur", "durdurur musun", "durdurabilir misin", "durdursana", "durdur artik"];
    // "müziği kapat" turns the music off; "YouTube'u kapat" may mean the app, so the model decides that
    let content = t.iter().any(|w| MEDIA_THING.contains(&w.as_str()) && !w.starts_with("youtube") && !w.starts_with("spotify"));
    let resume_bare = ["resume", "unpause", "devam ettir"];
    let resume = ["devam", "devam et", "devam etsin", "devam eder misin", "devam ettirir misin", "kaldigi yerden devam et", "surdur", "oynat", "baslat", "play", "continue", "ac"];
    let next = ["sonraki", "siradaki", "sonraki gec", "sonrakine gec", "sonrakine", "gec", "atla", "gecer misin", "gecsene", "atlar misin", "next", "skip", "ileri"];
    let prev = ["onceki", "oncekine", "oncekine don", "onceki don", "onceki gec", "oncekine gec", "oncekini cal", "geri don", "previous", "prev", "back", "go back"];
    if one_of(&pause_bare) || (thing && one_of(&pause)) || (content && said == "kapat") {
        return Some(Intent::Media("pause"));
    }
    // "Spotify'ı aç" or "YouTube'u başlat" opens the app; resuming needs the music itself named
    if one_of(&resume_bare) || (content && one_of(&resume)) {
        return Some(Intent::Media("play"));
    }
    if one_of(&["sonraki", "siradaki", "next", "skip", "atla"]) || (thing && one_of(&next)) {
        return Some(Intent::Media("next"));
    }
    if one_of(&["onceki", "previous"]) || (thing && one_of(&prev)) {
        return Some(Intent::Media("previous"));
    }
    None
}

/// What a timer or an alarm is for: what is left of the request without the words that set it,
/// as the user wrote it ("İlacımı", "I"), less a closing "diye".
fn label(text: &str, t: &[String], used: &[usize]) -> String {
    let words: Vec<&str> = t
        .iter()
        .enumerate()
        .filter(|(i, w)| {
            let n = norm(w);
            !used.contains(i) && !FILLER.contains(&n.as_str()) && unit(w).is_none() && number(w).is_none() && !["bucuk", "dakika", "zamanlay", "alarm", "hatirlat", "uyandir", "uyar"].iter().any(|p| n.starts_with(p))
        })
        .map(|(_, w)| w.as_str())
        .collect();
    let written = written(text);
    let mut words: Vec<&str> = words.iter().map(|w| written.iter().find(|o| lower(o) == *w).copied().unwrap_or(w)).collect();
    if words.last().is_some_and(|w| norm(w) == "diye") {
        words.pop();
    }
    // Turkish object suffixes read oddly as a title: "çayı" stays, "'i" goes.
    let s = words.join(" ").replace(['\'', '’'], "");
    let mut c = s.chars();
    match c.next() {
        Some('i') if turkish(text) => format!("İ{}", c.as_str()),
        Some('ı') => format!("I{}", c.as_str()),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Whether a request was made in Turkish, where a capital i has its dot.
fn turkish(text: &str) -> bool {
    let n = norm(text);
    text.chars().any(|c| "çğıöşüÇĞİÖŞÜ".contains(c)) || ["hatirlat", "uyandir", "haber ver", "sonra", "zamanlayici", "alarm kur"].iter().any(|w| n.contains(w))
}

/// Text after a leading command phrase, or before a trailing one (phrases given folded).
fn after(text: &str, starts: &[&str]) -> Option<String> {
    let t = text.trim();
    let low = norm(t);
    starts.iter().find_map(|p| {
        low.starts_with(p).then(|| t.chars().skip(p.chars().count()).collect::<String>())
            .map(|r| r.trim().trim_start_matches([':', ',', '-']).trim().to_string())
            .filter(|r| !r.is_empty())
    })
}

fn before(text: &str, ends: &[&str]) -> Option<String> {
    let t = text.trim().trim_end_matches(['.', '!']);
    let low = norm(t);
    let n = t.chars().count();
    ends.iter().find_map(|p| {
        low.ends_with(p).then(|| t.chars().take(n - p.chars().count()).collect::<String>())
            .map(|r| r.trim().trim_end_matches([',', ':']).trim().to_string())
            .filter(|r| !r.is_empty())
    })
}

pub fn parse(text: &str) -> Option<Intent> {
    match parse_said(text) {
        // ("downloads'ı aç" is a folder before it is an app of that name)
        None | Some(Intent::OpenApp(_)) => unmixed(text).and_then(|t| parse_said(&t)).or_else(|| parse_said(text)),
        i => i,
    }
}

/// The two languages in one sentence ("volume'u 30 yap", "müziği pause et"), with its English words turned into the Turkish ones a
/// Turkish sentence would have. None when there is nothing to turn.
fn unmixed(text: &str) -> Option<String> {
    const THINGS: &[(&str, &str, &str)] = &[
        // the word, what it is alone, what it is with an ending ("volume'u", "timer'ı")
        ("volume", "ses", "sesi"), ("sound", "ses", "sesi"), ("music", "müzik", "müziği"), ("song", "şarkı", "şarkıyı"), ("track", "şarkı", "şarkıyı"), ("video", "video", "videoyu"), ("timer", "zamanlayıcı", "zamanlayıcıyı"),
        ("screenshot", "ekran görüntüsü", "ekran görüntüsünü"), ("downloads", "indirilenler", "indirilenleri"), ("desktop", "masaüstü", "masaüstünü"), ("documents", "belgeler", "belgeleri"), ("pictures", "resimler", "resimleri"),
        ("settings", "ayarlar", "ayarları"), ("computer", "bilgisayar", "bilgisayarı"), ("clipboard", "pano", "panoyu"), ("weather", "hava", "havayı"), ("screen", "ekran", "ekranı"), ("recycle bin", "çöp kutusu", "çöp kutusunu"),
        ("minute", "dakika", "dakikayı"), ("minutes", "dakika", "dakikayı"), ("hour", "saat", "saati"), ("hours", "saat", "saati"), ("seconds", "saniye", "saniyeyi"), ("second", "saniye", "saniyeyi"), ("next", "sonraki", "sonrakini"),
    ];
    // a deed said with "et" or "yap": "pause et", "play yap", "close eder misin"
    const DEEDS: &[(&str, &str)] = &[
        ("open", "aç"), ("launch", "aç"), ("start", "başlat"), ("close", "kapat"), ("play", "çal"), ("pause", "durdur"), ("stop", "durdur"), ("resume", "devam ettir"), ("mute", "sessize al"), ("unmute", "sesini aç"), ("skip", "geç"),
        ("lock", "kilitle"), ("restart", "yeniden başlat"), ("shutdown", "kapat"), ("cancel", "iptal et"),
    ];
    let words: Vec<&str> = text.split_whitespace().collect();
    // only a sentence that is Turkish otherwise
    let turkish = |w: &str| matches!(norm(w).trim_matches(|c: char| !c.is_alphanumeric()), "ac" | "kapat" | "yap" | "et" | "eder" | "yapar" | "al" | "kur" | "durdur" | "baslat" | "kis" | "artir" | "azalt" | "cal" | "gec" | "nasil" | "kac" | "ne" | "goster" | "temizle" | "bosalt" | "kilitle" | "iptal" | "getir" | "devam" | "ettir" | "yukselt" | "dusur");
    if !words.iter().any(|w| turkish(w)) {
        return None;
    }
    let (mut out, mut changed, mut k): (Vec<String>, bool, usize) = (Vec::new(), false, 0);
    while k < words.len() {
        let end: String = words[k].chars().rev().take_while(|c| !c.is_alphanumeric()).collect::<Vec<_>>().into_iter().rev().collect();
        let w = norm(words[k].trim_end_matches(|c: char| !c.is_alphanumeric())).replace('’', "'");
        let next = words.get(k + 1).map(|n| norm(n).trim_matches(|c: char| !c.is_alphanumeric()).to_string());
        let (stem, ending) = w.split_once('\'').map_or((w.as_str(), ""), |(s, e)| (s, e));
        let helper = next.as_deref().is_some_and(|n| matches!(n, "et" | "yap" | "eder" | "yapar" | "etsene" | "yapsana" | "edersin" | "edebilir" | "ediver"));
        if let (Some((_, tr)), true, true) = (DEEDS.iter().find(|(e, _)| *e == stem), ending.is_empty(), helper) {
            out.push(tr.to_string());
            k += 1;
            changed = true;
        } else if let Some((_, bare, with)) = THINGS.iter().find(|(e, _, _)| *e == stem) {
            out.push(format!("{}{end}", if matches!(ending, "u" | "i" | "yu" | "yi" | "" ) && (!ending.is_empty() || stem == "volume") { with } else { bare }));
            changed = true;
        } else {
            out.push(words[k].to_string());
        }
        k += 1;
    }
    changed.then(|| out.join(" "))
}

fn parse_said(text: &str) -> Option<Intent> {
    // "Hey Moon, Spotify'ı aç", "Moon, sesi kıs": the name MoonAgent is called by is not part of
    // the ask. When what follows the name asks nothing here, the whole is read as it came: a name
    // the user chose may be a word of the sentence too.
    if let Some(rest) = called(text) {
        if let Some(i) = parse(&rest) {
            return Some(i);
        }
    }
    // the user's own commands first: one of theirs may be said like one of FoolMoon's
    if let Some(c) = own(text, &crate::settings::stored().voice_cmds) {
        return Some(Intent::Own(c));
    }
    // a job the user showed, by its name; something seen before, by how it is described
    let run = |say: String, arg: String| Some(Intent::Own(VoiceCmd { say, kind: "cmd".into(), arg, off: false }));
    if let Some((id, name)) = crate::teach::named(&spoken(text), spoken) {
        return run(name, format!("teach:{id}"));
    }
    if crate::describe::asked(text) {
        return run(crate::tools::t("Tarif ederek bul", "Find by description"), format!("describe:{}", text.trim()));
    }
    // said just as they are listed, before "search" or "let me" is taken for the beginning of something else
    let low = norm(text);
    if let Some((k, _)) = OWN_PAGES.iter().find(|(_, l)| l.contains(&low.trim().trim_end_matches(['.', '!', '?']))) {
        return Some(Intent::Keys(k));
    }
    if crate::inside::asked(text) {
        return run(crate::tools::t("Videonun içinde ara", "Search inside a video"), format!("inside:{}", text.trim()));
    }
    if crate::point::asked(text) {
        return run(crate::tools::t("Nereye basacağını göster", "Show where to press"), format!("point:{}", text.trim()));
    }
    if let Some(a) = crate::waits::meant(text) {
        return Some(Intent::Wait(a));
    }
    if matches!(norm(text).trim_matches(['?', '.', ' ']), "neyi bekliyorsun" | "ne bekliyorsun" | "neleri bekliyorsun" | "bekledigin seyler" | "what are you waiting for") {
        return Some(Intent::Waits);
    }
    if let Some(a) = crate::pals::meant(text) {
        return Some(Intent::Friend(a));
    }
    let low = norm(text);
    let orig = tokens(text);
    let t: Vec<String> = orig.iter().map(|w| norm(w)).collect();
    let has = |w: &str| low.contains(w);
    let word = |w: &str| t.iter().any(|x| x == w);

    // said whole, from its first word to its last
    if let Some((name, args)) = aim::direct(text).filter(|_| bare_tool(&t).is_none()) {
        return Some(Intent::Plain(name, args));
    }
    if let Some(a) = crate::style::parse(text) {
        return Some(Intent::Style(a));
    }

    // "yanıtla: geliyorum", "tamam diye cevap ver", "reply: on my way".
    if let Some(r) = after(text, &["yanitla:", "yanitla ", "cevapla:", "cevapla ", "cevap ver:", "yanit ver:", "reply:", "reply with ", "reply ", "answer:"])
        .or_else(|| before(text, &["diye yanitla", "diye cevap ver", "diye cevapla", "diye yanit ver", "diye yaz"]))
    {
        let r = r.trim_matches(['"', '“', '”', '\'']).trim().to_string();
        // "reply to Ali that…" names someone else: the model sorts that out.
        if !r.is_empty() && !norm(&r).starts_with("to ") {
            return Some(Intent::Reply(r));
        }
    }

    // Notes and to-dos: an explicit phrase at the start or the end.
    if let Some(n) = after(text, &["not al", "not et", "take a note", "make a note", "note that", "note:"]).or_else(|| before(text, &["diye not al", "diye not et", "not al", "notu al"])) {
        return Some(Intent::Note(n));
    }
    if let Some(x) = after(text, &["yapilacaklara ekle", "add to my to-do list", "add to my to do list", "add to-do", "add todo", "to-do:", "todo:"])
        .or_else(|| before(text, &["yapilacaklara ekle", "yapilacaklar listesine ekle", "listeme ekle", "to my to-do list", "to my to do list", "to my todo list", "to the to-do list", "to my list"]))
        .or_else(|| after(text, &["yapilacaklar listesine", "yapilacaklara", "listeme"]).and_then(|r| before(&r, &["ekle", "ekler misin", "eklesene"])))
    {
        let x = if norm(&x).starts_with("add ") { x.chars().skip(4).collect() } else { x };
        return Some(Intent::Todo(x));
    }

    if let Some(g) = if text.contains("://") { crate::grab::linked(text) } else { crate::grab::asked(&t, &orig) } {
        return Some(Intent::Grab(g));
    }
    if let Some(p) = page_intent(&t) {
        return Some(p);
    }
    if let Some(m) = media_intent(&t) {
        return Some(m);
    }
    if let Some(h) = hush_intent(&t) {
        return Some(h);
    }
    if let Some(i) = desk_intent(&t, &orig).or_else(|| awake_intent(&t)).or_else(|| code_intent(&t)) {
        return Some(i);
    }
    if let Some((n, a)) = bare_tool(&t) {
        return Some(Intent::Tool(n, a));
    }
    if let Some(p) = settings_page(&t) {
        return Some(Intent::Settings(p));
    }
    if let Some(i) = said_intent(&t) {
        return Some(i);
    }

    // Listing and cancelling.
    // "sil" as a word of its own: "nasıl" ends with it
    let cancel = has("iptal") || has("cancel") || has("stop the") || has("kapat") || t.iter().any(|w| w.starts_with("sil")) || has("durdur");
    let about_timer = has("zamanlay") || has("timer") || has("alarm") || has("sayac") || has("hatirlatici") || has("reminder");
    // "alarm nasıl kurulur", "what is a timer": a question about them, not one to set or list
    if about_timer && (word("nasil") || word("nedir") || has("how do") || has("how to") || has("what is a ") || has("what's a ") || has("whats a ")) {
        return None;
    }
    if about_timer && cancel {
        let which = t.iter().filter(|w| !["iptal", "et", "cancel", "the", "my", "stop", "kapat", "sil", "durdur", "lutfen", "lütfen", "please"].contains(&w.as_str())).cloned().collect::<Vec<_>>().join(" ");
        return Some(Intent::Cancel { which });
    }
    if about_timer && (has("hangi") || has("durum") || has("status") || has("listele") || has("goster") || has("neler") || has("ne var") || has("var mi") || has("what") || has("which") || has("list") || has("ne kadar") || has("how long") || has("kaldi") || has("left")) && duration(&t).is_none() {
        return Some(Intent::ListTimers);
    }

    // "söyle" alone is not a reminder: "tell me what 17 times 23 is" must not set an alarm for 23:00
    let remind = has("hatirlat") || has("haber ver") || has("remind me") || has("let me know") || t.iter().any(|w| w.starts_with("uyar"));
    let alarmish = has("alarm") || has("uyandir") || has("wake me");
    // waking up is in the morning: "7'de uyandır" said at night is seven tomorrow morning
    let wake = has("uyandir") || has("wake me");
    // "her gün 8'de uyandır", "every morning at 7": FoolMoon's alarms ring once, so one that comes
    // back is left to the model to answer, not set once under the name "Her"
    const EACH: &[&str] = &["gun", "sabah", "aksam", "gece", "hafta", "saat", "ay", "pazartesi", "sali", "carsamba", "persembe", "cuma", "pazar"];
    let again = t.windows(2).any(|p| p[0] == "every" || (p[0] == "her" && (EACH.iter().any(|e| p[1].starts_with(e)) || p[1].starts_with(|c: char| c.is_ascii_digit()))))
        || ["daily", "everyday", "hergun", "weekdays"].iter().any(|w| word(w))
        || has("hafta ici");
    if again && (about_timer || remind || alarmish) {
        return None;
    }

    // "in 10 minutes" / "10 dakika sonra" / "timer 5 min".
    let rel = word("in") || has("sonra") || has("icinde");
    if let Some((secs, used)) = duration(&t) {
        if about_timer || (remind && rel) || (rel && alarmish) || has("geri say") || has("countdown") {
            // "3 gün sonra saat 9'da": whole days and a time of day are an alarm on that day
            if secs % 86_400 == 0 && (alarmish || remind) {
                if let Some(at) = time_of_day(&t).filter(|a| a.day.is_none() && a.weekday.is_none()) {
                    let lbl = label(text, &orig, &[used, at.used].concat());
                    return Some(Intent::Alarm { day: Some((secs / 86_400) as i64), weekday: None, h: at.h, m: at.m, twelve: at.twelve && !wake, label: lbl });
                }
            }
            return Some(Intent::Timer { secs, label: label(text, &orig, &used) });
        }
    }
    if alarmish || remind {
        if let Some(At { day, weekday, h, m, twelve, used }) = time_of_day(&t) {
            let lbl = label(text, &orig, &used);
            return Some(Intent::Alarm { day, weekday, h, m, twelve: twelve && !wake, label: lbl });
        }
    }
    if about_timer || alarmish || remind {
        return None;
    }
    if let Some(i) = convert_intent(text).or_else(|| places_intent(text, &t, &orig)).or_else(|| time_in_intent(&t, &orig)).or_else(|| chance_intent(&t)).or_else(|| calc_intent(text)).or_else(|| weather_intent(text, &t, &orig)).or_else(|| play_intent(text)).or_else(|| close_intent(&t)) {
        return Some(i);
    }
    open_intent(text, &t)
}

/// What to say after starting a timer, in the user's own words where it can: "çayı hatırlat"
/// gets "çayı hatırlatırım", not the label tacked on in brackets.
fn timer_reply(tr: bool, d: &str, label: &str, said: &str) -> String {
    let label = &as_said(label, said);
    match (tr, label.is_empty()) {
        (true, true) => format!("Tamam, {d} sonra haber veririm."),
        (true, false) if said.to_lowercase().contains("hatırlat") => format!("Tamam, {d} sonra {label} hatırlatırım."),
        (true, false) => format!("Tamam, {d} sonra haber veririm: {label}."),
        (false, true) => format!("OK, I'll tell you in {d}."),
        (false, false) => format!("OK, I'll remind you in {d}: {label}."),
    }
}

/// The label as it was written in the request ("çayı", not the title-cased "Çayı"), when it
/// appears there unchanged; otherwise the label itself.
fn as_said(label: &str, said: &str) -> String {
    // folded a letter at a time, so İ and I match i and the positions line up
    let (l, s): (Vec<char>, Vec<char>) = (label.chars().map(fold).collect(), said.chars().map(fold).collect());
    match (!l.is_empty()).then(|| s.windows(l.len()).position(|w| w == l.as_slice())).flatten() {
        Some(i) => said.chars().skip(i).take(l.len()).collect(),
        None => label.to_string(),
    }
}

/// Runs a quick command. Returns what to say, or None to let the model handle the text.
/// What was said after the name MoonAgent was called by, when it was: "Hey Moon, …", or the name
/// alone set off by a comma ("Moon, …"), which the wake word does not take without a greeting.
pub(crate) fn called(text: &str) -> Option<String> {
    let names = crate::wake::names();
    let rest = crate::wake::find(text, &names).or_else(|| {
        let (head, tail) = text.split_once([',', ':'])?;
        names.iter().any(|n| norm(head) == norm(n)).then(|| tail.trim().to_string())
    })?;
    (!rest.is_empty() && rest.len() < text.trim().len()).then_some(rest)
}

/// A tool called from the quick path, through the same door as the model's calls: the
/// permissions, and the questions the tool or Settings ask, are the same.
/// The song that plays, the video that is open, or one by its name, saved to Downloads.
fn grab(g: &crate::grab::Grab, tr: bool) -> (String, Result<String, String>) {
    let found = match crate::grab::find(&g.what) {
        Ok(f) => f,
        Err(e) => return (if tr { "İndirme" } else { "Download" }.into(), Err(e)),
    };
    // without the program that downloads, nothing is under way: that is asked first
    if crate::tools::find_bin("yt-dlp").is_some() {
        let name: String = found.name.chars().take(80).collect();
        crate::moon::say_first(&match (g.audio, tr) {
            (false, true) => format!("“{name}” indiriliyor (MP4).\n"),
            (true, true) => format!("“{name}” indiriliyor (MP3).\n"),
            (false, false) => format!("Downloading “{name}” (MP4).\n"),
            (true, false) => format!("Downloading “{name}” (MP3).\n"),
        });
    }
    drop(crate::grab::took());
    let (title, r) = call("download_media", serde_json::json!({ "url": found.url, "kind": if g.audio { "audio" } else { "video" } }));
    let r = r.and_then(|said| match crate::grab::took().filter(|_| g.open) {
        Some(file) => call("open_path", serde_json::json!({ "path": file })).1.map(|_| said),
        None => Ok(said),
    });
    (title, r)
}

pub(crate) fn call(name: &str, args: serde_json::Value) -> (String, Result<String, String>) {
    let (title, kind) = crate::tools::describe(name, &args);
    // switched off in Settings: said to the user, not the note meant for a model
    if crate::perms::refused(name).is_some() {
        return (title, Err(off_note()));
    }
    let id = format!("quick_{name}_{}", crate::notes::now());
    let r = if crate::perms::must_ask(name, &args) && !crate::moon::ask_for(name, &id, &crate::tools::question(name, &args), kind, &args) {
        Err(crate::tools::t("Kullanıcı izin vermedi.", "You didn't allow it."))
    } else {
        crate::tools::run(&id, name, &args)
    };
    (title, r)
}

pub fn handle(text: &str) -> Option<(String, Result<String, String>)> {
    handle_at(text, 0)
}

/// What was read from `text` already, done.
pub(crate) fn act_on(i: Intent, text: &str) -> Option<(String, Result<String, String>)> {
    act(i, text, 0)
}

pub(crate) use jobs::kept::{forget_screens, watch as birthdays};

/// What is to be thought over by the big model, when that is what `text` asks for: nothing quick is tried on it.
pub fn think_over(text: &str) -> Option<String> {
    let text = called(text).unwrap_or_else(|| text.to_string());
    jobs::think_over(&text)
}

/// Can this be done on the spot?
pub fn doable(text: &str) -> bool {
    think_over(text).is_none() && (tabs::here(text) || parse(text).is_some() || (!about_the_page(text) && (jobs::doable(text) || free::understood(text).is_some())))
}

/// Whether Luna's model knows what `text` asks for, and all of it is there to be done without another word.
pub fn by_luna(text: &str) -> bool {
    jobs::whole(text)
}

/// "Yanlış anladın", "that's not what I asked": what Luna's model reads as that, and what was meant when it is said.
pub fn took_back(text: &str) -> Option<String> {
    jobs::took_back(text)
}

/// `text` done as what `like` asks for: the same kind of thing, with what `text` itself says of times, names and amounts.
pub fn handle_like(text: &str, like: &str) -> Option<(String, Result<String, String>)> {
    act(free::like(text, like)?, text, 0)
}

/// Are the two read as the same kind of thing, rightly or not?
pub fn same_kind(a: &str, b: &str) -> bool {
    free::same_kind(a, b)
}

/// `depth`: how deep in the user's lists of commands this is (a list does not run another).
fn handle_at(text: &str, depth: u8) -> Option<(String, Result<String, String>)> {
    if depth == 0 {
        // the answer to a question asked just now ("Hangi uygulama?")
        if let Some(r) = jobs::answered(text) {
            return Some(r);
        }
    }
    // (the user's own words come first)
    if let Some(r) = if is_own(text) { None } else { tabs::done(text) } {
        return Some(r);
    }
    if let Some(r) = jobs::plain(text) {
        return Some(r);
    }
    parse(text).and_then(|i| act(i, text, depth)).or_else(|| if about_the_page(text) { None } else { jobs::done(text).or_else(|| act(free::understood(text)?, text, depth)) })
}

/// A site MoonAgent made is open before the user: "daha koyu yap", "biraz büyüt" is about that page, and a guess at a command of
/// the PC would turn something else down and call it done. What names the sound, a reminder or the PC is still done on the spot.
fn about_the_page(text: &str) -> bool {
    crate::tools::site::open_now().is_some() && !names_the_pc(text)
}
fn names_the_pc(text: &str) -> bool {
    norm(text).split(|c: char| !c.is_alphanumeric()).any(|w| {
        ["sesi", "volume", "muzig", "muzik", "music", "sarki", "song", "alarm", "hatirlat", "remind", "uyandir", "zamanlay", "timer", "parlakl", "brightness", "bilgisayar", "windows", "computer", "spotify", "hava", "weather"].iter().any(|p| w.starts_with(p)) || matches!(w, "ses" | "sound" | "pc" | "mute")
    })
}

/// The sound as it is now comes back when the user says they were understood wrongly.
fn sound_back() {
    if let Ok((level, muted)) = crate::system::volume() {
        crate::undo::back(move || {
            let _ = crate::system::set_volume(level);
            let _ = crate::system::set_mute(muted);
        });
    }
}

fn act(intent: Intent, text: &str, depth: u8) -> Option<(String, Result<String, String>)> {
    let tr = crate::tools::tr();
    let t = |a: &str, b: &str| if tr { a.to_string() } else { b.to_string() };
    // (only some of it needs the app itself)
    let app = crate::moon::app();
    Some(match intent {
        Intent::Timer { secs, label } => {
            let id = crate::system::start_timer(app?, secs, &label).id;
            crate::undo::back(move || crate::moon::app().into_iter().for_each(|a| crate::system::cancel_timer(a, id)));
            (t("Zamanlayıcı", "Timer"), Ok(timer_reply(tr, &left_text(secs * 1000), &label, text)))
        }
        Intent::Alarm { day, weekday, h, m, twelve, label } => {
            let tm = crate::system::start_alarm(app?, resolve(day, weekday, h, m, twelve), &label);
            let id = tm.id;
            crate::undo::back(move || crate::moon::app().into_iter().for_each(|a| crate::system::cancel_timer(a, id)));
            (t("Alarm", "Alarm"), Ok(if tr { format!("Alarm kuruldu: {}.", local_text(tm.ends)) } else { format!("Alarm set for {}.", local_text(tm.ends)) }))
        }
        Intent::ListTimers => (t("Zamanlayıcılar", "Timers"), Ok(timers_text())),
        Intent::Cancel { which } => (t("İptal", "Cancel"), cancel_text(&which)),
        Intent::Style(a) => (t("Yazıyı düzenle", "Rework text"), crate::style::run(&a)),
        Intent::Note(n) if crate::moonnotes::capture(&n) => (t("Not", "Note"), Ok(t("Not aldım, MoonNotes'ta.", "Noted, in MoonNotes."))),
        Intent::Note(n) => (t("Not", "Note"), crate::notes::add_note(&n).map(|n| {
            crate::undo::record(&n.text, crate::undo::Op::Note { id: n.id });
            t("Not aldım.", "Noted.")
        }).ok_or_else(|| t("Not boş.", "Empty note."))),
        Intent::Reply(text) => {
            // Only right after a message came in; otherwise it is probably meant for the model.
            let m = crate::inbox::newest(crate::notes::now().saturating_sub(15 * 60_000))?;
            let title = format!("{} → {}: “{}”", m.app, m.from, text);
            let args = serde_json::json!({"app": m.app, "chat": m.from, "text": text});
            let r = if crate::moon::ask_for("send_message", &format!("reply_{}", m.id), &title, "execute", &args) {
                tauri::async_runtime::block_on(crate::inbox::inbox_reply(app?.clone(), m.id, text)).map(|()| t("Gönderildi.", "Sent."))
            } else {
                Err(t("Gönderilmedi.", "Not sent."))
            };
            (format!("{} → {}", m.app, m.from), r)
        }
        Intent::Volume(p) => {
            if crate::perms::mode("media") == crate::perms::Mode::Off {
                return Some((t("Medya", "Media"), Err(t("Medya kontrolü Ayarlar ▸ MoonAgent ▸ İzinler’de kapalı.", "Media control is off in Settings ▸ MoonAgent ▸ Permissions."))));
            }
            sound_back();
            (t("Ses", "Volume"), crate::tools::media("set-volume", Some(p as f64)))
        }
        Intent::OpenUrl(url) => call("open_url", serde_json::json!({ "url": url })),
        Intent::OpenApp(names) => {
            use tauri::Manager;
            let apps = app?.try_state::<std::sync::Arc<crate::apps::Apps>>();
            if let Some(a) = apps.as_ref().and_then(|apps| names.iter().find_map(|n| apps.named(n))) {
                return Some(call("open_app", serde_json::json!({ "name": a.name })));
            }
            let games = crate::games::installed();
            if let Some(g) = names.iter().find_map(|n| crate::games::named(&games, n)) {
                return Some(call("start_game", serde_json::json!({ "name": g.name })));
            }
            // a name that failed before and what it turned out to mean
            if let Some(right) = names.iter().find_map(|n| crate::fixes::app(n)) {
                return Some(call("open_app", serde_json::json!({ "name": right })));
            }
            // "netflix'i aç" with no Netflix app: its website
            let url = names.iter().find_map(|n| site(n))?;
            call("open_url", serde_json::json!({ "url": url }))
        }
        Intent::Media(action) => {
            if crate::perms::mode("media") == crate::perms::Mode::Off {
                return Some((t("Medya", "Media"), Err(t("Medya kontrolü Ayarlar ▸ MoonAgent ▸ İzinler’de kapalı.", "Media control is off in Settings ▸ MoonAgent ▸ Permissions."))));
            }
            let now = crate::media::now();
            // "müziği aç" with nothing paused asks for music to start: the favourite, as play_music
            // has it; "videoyu oynat" with nothing paused is left to the model
            if action == "play" && !now.as_ref().is_some_and(|m| !m.playing) {
                let low = norm(text);
                return ["muzi", "sarki", "music", "song"].iter().any(|w| low.contains(w)).then(|| call("play_music", serde_json::json!({})));
            }
            // "sesi aç" while muted means sound back on
            let action = if action == "volume-up" && crate::system::volume().is_ok_and(|(_, muted)| muted) { "unmute" } else { action };
            match action {
                "pause" | "play" => {
                    let other = if action == "pause" { "play" } else { "pause" };
                    crate::undo::back(move || drop(crate::tools::media(other, None)));
                }
                "next" | "previous" => {}
                _ => sound_back(),
            }
            (t("Medya", "Media"), crate::tools::media(action, None))
        }
        Intent::PageNow => {
            let said = crate::page::open_now().map_or_else(|| t("Tarayıcıda açık bir sayfa bulamadım.", "I found no page open in a browser."), |p| {
                let site = p.site();
                if p.title.is_empty() { site } else { format!("{} — {site}", p.title) }
            });
            (t("Açık sekme", "Open tab"), Ok(said))
        }
        Intent::NowPlaying => {
            let said = match crate::media::now() {
                Some(m) if !m.title.is_empty() => {
                    let who = if m.artist.is_empty() { String::new() } else { format!(" — {}", m.artist) };
                    let state = match (m.playing, tr) {
                        (true, true) => "Çalıyor",
                        (false, true) => "Duraklatıldı",
                        (true, false) => "Playing",
                        (false, false) => "Paused",
                    };
                    format!("{state}: {}{who}", m.title)
                }
                _ => t("Şu an çalan bir şey yok.", "Nothing is playing right now."),
            };
            (t("Çalan", "Now playing"), Ok(said))
        }
        Intent::Tool(name, args) => call(name, args.iter().map(|(k, v)| (k.to_string(), serde_json::json!(v))).collect::<serde_json::Map<_, _>>().into()),
        Intent::Settings(page) => call("open_settings", serde_json::json!({ "page": page })),
        Intent::Todo(x) => (t("Yapılacaklar", "To-do"), crate::notes::add_todo(&x, None).map(|x| {
            crate::undo::record(&x.text, crate::undo::Op::Todo { id: x.id });
            t("Yapılacaklara ekledim.", "Added to your to-do list.")
        }).ok_or_else(|| t("Boş görev.", "Empty task."))),
        Intent::Own(c) => run_own(app?, &c, depth),
        Intent::Clock(date) => (if date { t("Tarih", "Date") } else { t("Saat", "Time") }, Ok(clock_said(local_now(), date, tr))),
        Intent::Stopwatch(what) => (t("Kronometre", "Stopwatch"), stopwatch(what, tr)),
        Intent::Directions(place) => open_map(
            if tr { format!("Yol tarifi: {place}") } else { format!("Directions: {place}") },
            &format!("https://www.google.com/maps/dir/?api=1&destination={}", crate::tools::enc(&place)),
        ),
        Intent::Nearby(what) => open_map(if tr { format!("Yakında: {what}") } else { format!("Nearby: {what}") }, &crate::tools::search_url("maps", &what)),
        Intent::DateOn(ahead) => (t("Tarih", "Date"), Ok(date_said(local_now().div_euclid(86_400_000), ahead, tr))),
        Intent::Battery => (t("Pil", "Battery"), Ok(crate::procs::battery_text(tr))),
        Intent::Device(what, pc) => (if pc { t("Diğer bilgisayar", "The other PC") } else { t("Telefon", "Phone") }, crate::phone::asked(what, pc)),
        Intent::Hush { who, minutes } => {
            // (a day said is till midnight, as on the notification's card)
            (t("Bildirimler", "Notifications"), Ok(crate::notices::said(app?, &who, minutes, tr)?))
        }
        Intent::Desk { what, name } => (t("Masa", "Desk"), crate::desks::said(app?, what, &name)),
        Intent::Awake(m) => (t("Uyanık", "Awake"), crate::awake::said(m)),
        Intent::Wait(a) => (t("Bekliyor", "Waiting"), crate::waits::run(a)?),
        Intent::Waits => (t("Bekliyor", "Waiting"), Ok(crate::waits::list_text())),
        Intent::Friend(a) => crate::pals::run(app?, &a),
        Intent::Code { open } => match crate::snap::code_on_screen() {
            Ok((_, Some(l))) if open => open_page(t("QR kodu", "QR code"), &l, if tr { format!("Kodun gösterdiği sayfayı açtım: {l}") } else { format!("Opened where the code leads: {l}") }),
            r => (t("QR kodu", "QR code"), r.map(|r| r.0)),
        },
        Intent::OpenVideo { audio } => grab(&crate::grab::Grab { what: crate::grab::What::Page, audio, open: false }, tr),
        Intent::Grab(g) => grab(&g, tr),
        Intent::Day => (t("Bugün", "Today"), Ok(crate::day::told(&crate::day::day_today(), tr))),
        Intent::Convert { v, from, to } => (
            if matches!(from, crate::convert::Thing::Money(_)) { t("Döviz", "Exchange rate") } else { t("Çevirme", "Conversion") },
            convert_said(v, from, to, tr),
        ),
        Intent::TimeIn { city, zone } => (t("Saat", "Time"), time_in_said(&city, zone, tr)),
        Intent::PcStat(kind) => (stat_title(kind, tr).to_string(), Ok(crate::procs::stat_text(kind, tr))),
        Intent::Coin => (t("Yazı tura", "Coin flip"), Ok(coin_said(draw(2) == 0, tr))),
        Intent::Dice(n) => (t("Zar", "Dice"), Ok(dice_said(&(0..n).map(|_| draw(6) + 1).collect::<Vec<_>>(), tr))),
        Intent::Pick(a, b) => (t("Rastgele sayı", "Random number"), Ok(pick_said(a + draw(b.abs_diff(a) + 1) as i64, tr))),
        Intent::Folder(key) => {
            let (a, b) = folder_names(key);
            call("open_path", serde_json::json!({ "path": if tr { a } else { b } }))
        }
        // a program or a script asks first, as open_path asks for any
        Intent::LastDownload(open) => match crate::tools::last_download() {
            Some(p) => call(if open { "open_path" } else { "reveal_path" }, serde_json::json!({ "path": p.to_string_lossy() })),
            None => (t("İndirilenler", "Downloads"), Err(t("İndirilenler klasöründe dosya yok.", "There are no files in Downloads."))),
        },
        Intent::Weather { place, tomorrow } => {
            let title = crate::tools::describe("weather", &serde_json::json!({ "place": place })).0;
            if crate::perms::refused("weather").is_some() {
                return Some((title, Err(off_note())));
            }
            (title, crate::tools::weather_said(&place, tomorrow))
        }
        Intent::Calc { a, op, b } => (t("Hesap", "Calculation"), calc_said(a, op, b, tr)),
        Intent::CloseApp(names) => {
            use tauri::Manager;
            if let Some(n) = names.iter().find(|n| crate::procs::running(n)) {
                return Some(call("close_app", serde_json::json!({ "name": title_case(n) })));
            }
            // an app that is there but not open is said so; any other name is the model's
            let apps = app?.try_state::<std::sync::Arc<crate::apps::Apps>>();
            let a = apps.as_ref().and_then(|apps| names.iter().find_map(|n| apps.named(n)))?;
            (a.name.clone(), Ok(t(&format!("{} açık değil.", a.name), &format!("{} isn't open.", a.name))))
        }
        Intent::Plain(name, args) => {
            let args = crate::tools::typed_args(name, args);
            if !aim::ready(name, &args) {
                return None;
            }
            let (title, r) = call(name, args.clone());
            (title, r.map(|s| aim::heard(name, &args).unwrap_or(s)))
        }
        Intent::ToolWith(name, args) => {
            let query = args.iter().find(|(k, _)| *k == "query").map(|(_, v)| v.clone()).unwrap_or_default();
            if name == "play_music" && query.is_empty() && crate::perms::mode("media") != crate::perms::Mode::Off && crate::media::now().is_some_and(|m| !m.playing) {
                // "müzik çal" with something paused: what was playing goes on
                return Some((t("Medya", "Media"), crate::tools::media("play", None)));
            }
            if name == "play_music" && !query.is_empty() && !args.iter().any(|(k, _)| *k == "app") {
                // "play Minecraft" is a game
                let games = crate::games::installed();
                if let Some(g) = crate::games::named(&games, &query) {
                    return Some(call("start_game", serde_json::json!({ "name": g.name })));
                }
            }
            call(name, args.into_iter().map(|(k, v)| (k.to_string(), serde_json::json!(v))).collect::<serde_json::Map<_, _>>().into())
        }
        Intent::WinSettings(key) => {
            let (uri, title, said, _) = win_page(key, tr);
            (title, crate::shell::open(uri, "open").map(|_| said))
        }
        Intent::Keys(combo) => {
            let (title, said, _) = keys_said(combo, tr);
            // (whether there is a job to keep is known only there)
            if combo == "teach:keep" {
                return Some((title, crate::teach::teach_keep()));
            }
            // after a spoken request the notch or the launcher may be in front: out of the way first
            if crate::fg::ours_in_front() {
                crate::fg::restore();
                std::thread::sleep(std::time::Duration::from_millis(180));
            }
            if known_command(combo) {
                crate::run_command(crate::moon::app()?, combo);
                return Some((title, Ok(said)));
            }
            let done = if combo == "screen-off" { crate::system::run(combo) } else { crate::computer::hotkey(combo) };
            (title, done.map(|_| said))
        }
    })
}

/* ---------- the user's own voice commands ---------- */

/// A sentence as the user's own commands are matched: its words folded, without punctuation or
/// the polite words, so "Çalışma modu!" and "çalışma modu lütfen" are the same.
fn spoken(text: &str) -> String {
    let clean: String = lower(text).chars().map(fold).map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    clean.split_whitespace().filter(|w| !POLITE.contains(w)).collect::<Vec<_>>().join(" ")
}

/// The ways one of the user's commands is said, matched as spoken() has them.
fn phrases(say: &str) -> Vec<String> {
    say.split([',', '\n']).map(spoken).filter(|p| !p.is_empty()).collect()
}

/// Whether `text` is one of the user's own voice commands, which come before FoolMoon's (undo too).
pub fn is_own(text: &str) -> bool {
    own(text, &crate::settings::stored().voice_cmds).is_some()
}

/// The user's command that `text` says, if any; one switched off is not listened for.
fn own(text: &str, cmds: &[VoiceCmd]) -> Option<VoiceCmd> {
    let said = spoken(text);
    if said.is_empty() {
        return None;
    }
    cmds.iter().find(|c| !c.off && phrases(&c.say).contains(&said)).cloned()
}

/// FoolMoon's commands that one of the user's may run, as shortcuts run them.
fn known_command(id: &str) -> bool {
    const SYS: &[&str] = &["lock", "sleep", "dark-mode", "volume-up", "volume-down", "mute", "play-pause", "next", "empty-trash", "wake", "awake", "restart", "shutdown", "sign-out", "desktop", "tasks", "screen-off"];
    const VIEWS: &[&str] = &["clip", "emoji", "files", "text", "desk-back", "notes", "todo", "snippet-new", "live", "lens", "notch", "shots", "meet", "meets", "snap", "snap:text", "snap:color", "snap:full", "snap:film", "snap:last", "snap:last5", "snap:draw", "snap:watch", "snap:mini", "snap:long", "sheet", "controls", "tidy", "sticky", "describe", "inside", "point", "subs", "subs:on", "subs:off", "teach"];
    id.strip_prefix("sys:").is_some_and(|s| SYS.contains(&s)) || id.strip_prefix("wm:").is_some_and(|w| crate::wm::IDS.contains(&w)) || ["desk:", "teach:", "describe:", "point:", "inside:"].iter().any(|p| id.starts_with(p)) || VIEWS.contains(&id)
}

/// What one of the user's commands opens, as Windows opens it: an address without its https://
/// ("github.com"), a folder or file, or another program's link ("spotify:", "ms-settings:bluetooth").
fn open_target(arg: &str) -> Result<String, String> {
    let a = expand_env(arg.trim());
    let a = a.as_str();
    let low = a.to_ascii_lowercase();
    if a.is_empty() || ["javascript:", "vbscript:", "data:"].iter().any(|s| low.starts_with(s)) {
        return Err(crate::tools::t("Açılacak bir adres yok.", "There is no address to open."));
    }
    let b = a.as_bytes();
    let path = (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')) || a.starts_with("\\\\");
    // "ms-settings:bluetooth" is a link; "localhost:3000" an address with its port
    let link = a.split_once(':').is_some_and(|(s, rest)| s.len() > 1 && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.')) && !rest.starts_with(|c: char| c.is_ascii_digit()));
    Ok(if path || link {
        a.to_string()
    } else if low.starts_with("localhost") || low.starts_with("127.") {
        format!("http://{a}")
    } else {
        format!("https://{a}")
    })
}

/// A folder written the way Windows users write one: "%USERPROFILE%\Downloads", "%APPDATA%",
/// "~\Documents". A name Windows does not know stays as it was written.
fn expand_env(a: &str) -> String {
    let home = || std::env::var("USERPROFILE").ok();
    let a = match a.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['\\', '/']) => match home() {
            Some(h) => format!("{h}{rest}"),
            None => a.to_string(),
        },
        _ => a.to_string(),
    };
    let mut out = String::with_capacity(a.len());
    let mut rest = a.as_str();
    while let Some(start) = rest.find('%') {
        let after = &rest[start + 1..];
        let Some(len) = after.find('%') else { break };
        let name = &after[..len];
        match (!name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '(' | ')'))).then(|| std::env::var(name).ok()).flatten() {
            Some(v) => {
                out.push_str(&rest[..start]);
                out.push_str(&v);
                rest = &after[len + 1..];
            }
            None => {
                out.push_str(&rest[..start + 1]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// One of the user's commands, done as it was set: like a shortcut it does just that, so the
/// limits on what the model may do unasked (no browser the user did not ask for) are not in its
/// way; what cannot be undone (shutting down, emptying the bin) still asks first.
fn run_own(app: &tauri::AppHandle, c: &VoiceCmd, depth: u8) -> (String, Result<String, String>) {
    let tr = crate::tools::tr();
    let t = |a: &str, b: &str| if tr { a.to_string() } else { b.to_string() };
    let title = c.say.split([',', '\n']).map(str::trim).find(|p| !p.is_empty()).unwrap_or_default().to_string();
    let arg = c.arg.trim();
    let r = match c.kind.as_str() {
        "app" => crate::tools::open_app_named(arg),
        "open" => open_target(arg).and_then(|u| crate::shell::open(&u, "open").map(|_| t(&format!("Açıldı: {arg}"), &format!("Opened {arg}")))),
        "type" if arg.is_empty() => Err(t("Yazılacak bir şey yok.", "There is nothing to type.")),
        "type" => {
            // after a spoken request the notch may have the keyboard: the text goes to the window
            // the user was in, as MoonAgent's own typing does, or to the one a step before opened
            if crate::fg::ours_in_front() {
                crate::fg::restore();
                std::thread::sleep(std::time::Duration::from_millis(180));
            }
            crate::snippets::type_plain(&c.arg);
            Ok(t("Yazdım.", "Typed."))
        }
        "cmd" => match arg {
            "sys:sleep" | "sys:restart" | "sys:shutdown" | "sys:sign-out" => call("system_power", serde_json::json!({ "action": &arg[4..] })).1,
            "sys:empty-trash" => call("empty_recycle_bin", serde_json::json!({})).1,
            _ if known_command(arg) => {
                crate::run_command(app, arg);
                Ok(t("Tamam.", "Done."))
            }
            _ => Err(t(&format!("“{arg}” diye bir FoolMoon komutu yok."), &format!("FoolMoon has no command “{arg}”."))),
        },
        "do" if depth > 0 => Err(t("Bir komut listesi başka bir listeyi çalıştırmaz.", "A list of commands does not run another list.")),
        "do" => {
            let steps: Vec<&str> = c.arg.lines().map(str::trim).filter(|s| !s.is_empty()).collect();
            let mut said = Vec::new();
            let mut failed = steps.is_empty();
            for (i, s) in steps.iter().enumerate() {
                let before = crate::fg::front_now();
                let r = if crate::undo::is_request(s) && !is_own(s) { Some((String::new(), crate::undo::undo_last(true))) } else { handle_at(s, depth + 1) };
                // what the next step does (typing, a window layout) is meant for what this one opened
                if i + 1 < steps.len() && opens(s) && matches!(r, Some((_, Ok(_)))) {
                    crate::fg::wait_new_front(before, std::time::Duration::from_secs(3));
                }
                match r {
                    Some((_, Ok(r))) => said.push(r),
                    Some((_, Err(e))) => {
                        failed = true;
                        said.push(format!("{s}: {e}"));
                    }
                    None => {
                        failed = true;
                        said.push(t(&format!("“{s}” model olmadan anlaşılmıyor."), &format!("“{s}” isn't understood without a model.")));
                    }
                }
            }
            if steps.is_empty() {
                said.push(t("Listede komut yok.", "The list has no commands."));
            }
            if failed {
                Err(said.join("\n"))
            } else {
                Ok(said.join("\n"))
            }
        }
        _ => Err(t("Bu komutun ne yapacağı seçilmemiş.", "What this command does is not set.")),
    };
    (title, r)
}

/// Whether a step of a list opens something, which the steps after it are then meant for.
fn opens(step: &str) -> bool {
    match parse(step) {
        Some(Intent::OpenApp(_) | Intent::OpenUrl(_)) => true,
        Some(Intent::Own(c)) => matches!(c.kind.as_str(), "app" | "open"),
        _ => false,
    }
}

/// What saying `text` does with no model, without doing it, for Settings ▸ Voice commands:
/// {"own": index} for one of the user's own commands, {"what": "…"} for one of FoolMoon's, and
/// null when only a model would know what to do.
pub fn explain(text: &str) -> serde_json::Value {
    use serde_json::json;
    let tr = crate::tools::tr();
    let t = |a: String, b: String| if tr { a } else { b };
    let what = match parse(text) {
        None if crate::undo::is_request(text) => t("Son yaptığını geri alır".into(), "Undoes what was done last".into()),
        None => return serde_json::Value::Null,
        Some(Intent::Own(c)) if c.kind == "cmd" && c.arg.starts_with("describe:") => t("Gördüğün bir şeyi tarifinden bulur".into(), "Finds something you saw from how you describe it".into()),
        Some(Intent::Own(c)) if c.kind == "cmd" && c.arg.starts_with("inside:") => t("Bir videoda o konunun geçtiği yeri bulur".into(), "Finds the place in a video where that is talked about".into()),
        Some(Intent::Own(c)) if c.kind == "cmd" && c.arg.starts_with("point:") => t("Öndeki uygulamada basacağın yeri işaretler".into(), "Marks where to press in the app in front".into()),
        Some(Intent::Own(c)) if c.kind == "cmd" && c.arg.starts_with("teach:") && !crate::settings::stored().voice_cmds.contains(&c) => t(format!("Gösterdiğin işi yapar: {}", c.say), format!("Does the job you showed: {}", c.say)),
        Some(Intent::Own(c)) => return json!({ "own": crate::settings::stored().voice_cmds.iter().position(|x| *x == c) }),
        Some(Intent::Timer { secs, label }) => {
            let l = if label.is_empty() { String::new() } else { format!(" ({label})") };
            t(format!("{} sonra çalan bir zamanlayıcı kurar{l}", left_text(secs * 1000)), format!("Sets a timer that rings in {}{l}", left_text(secs * 1000)))
        }
        Some(Intent::Alarm { day, weekday, h, m, twelve, label }) => {
            let at = local_text(resolve(day, weekday, h, m, twelve));
            let l = if label.is_empty() { String::new() } else { format!(" ({label})") };
            t(format!("{at} için alarm kurar{l}"), format!("Sets an alarm for {at}{l}"))
        }
        Some(Intent::ListTimers) => t("Kurulu zamanlayıcıları söyler".into(), "Tells the timers that run".into()),
        Some(Intent::Cancel { .. }) => t("Zamanlayıcıyı iptal eder".into(), "Cancels the timer".into()),
        Some(Intent::Style(a)) => match (a.to, a.what.is_empty()) {
            (crate::style::To::Note, _) => t("Söylediğini düzenleyip not alır".into(), "Puts what you said right and notes it".into()),
            (_, true) => t("Seçili yazıyı düzenler".into(), "Reworks the selected text".into()),
            _ => t("Söylediğini düzenleyip yazar".into(), "Puts what you said right and types it".into()),
        },
        Some(Intent::Note(n)) => t(format!("Not alır: {n}"), format!("Takes a note: {n}")),
        Some(Intent::Todo(x)) => t(format!("Yapılacaklara ekler: {x}"), format!("Adds to the to-do list: {x}")),
        Some(Intent::Reply(r)) => t(format!("Az önce gelen mesajı yanıtlar: {r}"), format!("Replies to the message that just came: {r}")),
        Some(Intent::Media(a)) => {
            let (x, y) = match a {
                "pause" => ("Çalanı duraklatır", "Pauses what plays"),
                "play" => ("Duraklatılanı sürdürür", "Resumes what was paused"),
                "next" => ("Sonraki parçaya geçer", "Skips to the next track"),
                "previous" => ("Önceki parçaya döner", "Goes back a track"),
                "volume-up" => ("Sesi açar", "Turns the volume up"),
                "volume-down" => ("Sesi kısar", "Turns the volume down"),
                "mute" => ("Sesi kapatır", "Mutes the sound"),
                "unmute" => ("Sesi geri açar", "Turns the sound back on"),
                _ => ("Ses düzeyini söyler", "Tells the volume"),
            };
            t(x.into(), y.into())
        }
        Some(Intent::Volume(p)) => t(format!("Sesi %{p} yapar"), format!("Sets the volume to {p}%")),
        Some(Intent::OpenUrl(u)) => t(format!("{u} adresini açar"), format!("Opens {u}")),
        Some(Intent::OpenApp(names)) => {
            use tauri::Manager;
            let apps = crate::moon::app().and_then(|a| a.try_state::<std::sync::Arc<crate::apps::Apps>>());
            if let Some(a) = apps.as_ref().and_then(|apps| names.iter().find_map(|n| apps.named(n))) {
                t(format!("{} uygulamasını açar", a.name), format!("Opens {}", a.name))
            } else if let Some(g) = {
                let games = crate::games::installed();
                names.iter().find_map(|n| crate::games::named(&games, n).map(|g| g.name.clone()))
            } {
                t(format!("{g} oyununu başlatır"), format!("Starts {g}"))
            } else if let Some(u) = names.iter().find_map(|n| site(n)) {
                t(format!("{u} sitesini açar"), format!("Opens {u}"))
            } else {
                return serde_json::Value::Null;
            }
        }
        Some(Intent::NowPlaying) => t("Çalan şarkıyı söyler".into(), "Tells what is playing".into()),
        Some(Intent::PageNow) => t("Tarayıcıda açık olan sayfayı söyler".into(), "Tells which page is open in the browser".into()),
        Some(Intent::Settings(p)) => {
            let page = crate::tools::page_name(p, tr);
            t(format!("Ayarlar ▸ {page} sayfasını açar"), format!("Opens Settings ▸ {page}"))
        }
        Some(Intent::Tool(name, args)) => crate::tools::describe(name, &args.iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>().into()).0,
        Some(Intent::Clock(false)) => t("Saati söyler".into(), "Tells the time".into()),
        Some(Intent::Clock(true)) => t("Bugünün tarihini söyler".into(), "Tells today's date".into()),
        Some(Intent::Device(what, pc)) => {
            let (a, b) = if pc { ("Diğer bilgisayarınız", "your other PC") } else { ("Telefonunuz", "your phone") };
            match what {
                "ring" => t("Telefonunuzu çaldırır, bulasınız diye".into(), "Rings your phone, so you can find it".into()),
                "battery" => t("Telefonunuzun pilini söyler".into(), "Tells your phone's battery".into()),
                "page" => t(format!("{a} tarayıcıda açık sayfayı açar"), format!("Opens the page in your browser on {b}")),
                _ => t(format!("{a} son kopyaladığınız metni panosuna alır"), format!("Puts the text you copied last on {b}")),
            }
        }
        Some(Intent::Battery) => t("Pilin ne kadar dolu olduğunu söyler".into(), "Tells how full the battery is".into()),
        Some(Intent::Hush { who, minutes }) => match (minutes, who.first().cloned().unwrap_or_default()) {
            (None, w) => t(format!("Bildirimleri yine duyurur: {w}"), format!("Lets its notifications be heard again: {w}")),
            (Some(0), w) => t(format!("Bildirimlerini susturur: {w}"), format!("Silences the notifications of {w}")),
            (Some(m), w) => t(format!("Bildirimlerini {m} dakika susturur: {w}"), format!("Silences the notifications of {w} for {m} minutes")),
        },
        Some(Intent::Friend(a)) => crate::pals::says(&a),
        Some(Intent::Desk { what, name }) => match what {
            "save" => t(format!("Açık pencereleri yerleriyle “{name}” masası olarak kaydeder"), format!("Saves the open windows and their places as the desk “{name}”")),
            "back" => t("Pencereleri son masadan önceki yerlerine koyar".into(), "Puts the windows back where they were before the last desk".into()),
            _ => t(format!("“{name}” masasını kurar: pencereler yerine gider, kapalı olanlar açılır"), format!("Sets up the desk “{name}”: windows go to their places, and what is closed is opened")),
        },
        Some(Intent::Code { open: false }) => t("Ekrandaki QR kodunu okur ve kopyalar".into(), "Reads the QR code on the screen and copies it".into()),
        Some(Intent::Code { open: true }) => t("Ekrandaki QR kodunun gösterdiği sayfayı açar".into(), "Opens where the QR code on the screen leads".into()),
        Some(Intent::Wait(a)) => return json!({ "what": crate::waits::says(&a), "wait": true }),
        Some(Intent::Waits) => t("Neleri beklediğini söyler".into(), "Tells what it is waiting for".into()),
        Some(Intent::Awake(m)) => match m {
            None => t("Bilgisayarın yine kendi zamanında uyumasına izin verir".into(), "Lets the PC sleep at its own time again".into()),
            Some(0) => t("Sen kapatana kadar bilgisayarı ve ekranı uyanık tutar".into(), "Keeps the PC and its screen awake until you switch it off".into()),
            Some(m) => t(format!("Bilgisayarı ve ekranı {m} dakika uyanık tutar"), format!("Keeps the PC and its screen awake for {m} minutes")),
        },
        Some(Intent::Grab(g)) if matches!(g.what, crate::grab::What::Song | crate::grab::What::Named(_) | crate::grab::What::Link(_)) => t("Şarkıyı ya da videoyu indirir".into(), "Downloads the song or the video".into()),
        Some(Intent::OpenVideo { .. } | Intent::Grab(_)) => t("Açık sekmedeki videoyu indirir".into(), "Downloads the video in the open tab".into()),
        Some(Intent::Day) => t("Bugünü özetler: odak, indirmeler, notlar".into(), "Sums up today: focus, downloads, notes".into()),
        Some(Intent::Weather { place, tomorrow }) => {
            let p = if place.is_empty() { crate::tools::home_place() } else { place };
            match (p.is_empty(), tomorrow) {
                (true, false) => t("Hava durumunu söyler".into(), "Tells the weather".into()),
                (true, true) => t("Yarının hava durumunu söyler".into(), "Tells tomorrow's weather".into()),
                (false, false) => t(format!("{p} için hava durumunu söyler"), format!("Tells the weather in {p}")),
                (false, true) => t(format!("{p} için yarının hava durumunu söyler"), format!("Tells tomorrow's weather in {p}")),
            }
        }
        Some(Intent::Calc { a, op, b }) => match calc_said(a, op, b, tr) {
            Ok(r) | Err(r) => t(format!("Hesaplar: {r}"), format!("Works it out: {r}")),
        },
        Some(Intent::CloseApp(names)) => {
            use tauri::Manager;
            let apps = crate::moon::app().and_then(|a| a.try_state::<std::sync::Arc<crate::apps::Apps>>());
            let name = names.iter().find(|n| crate::procs::running(n)).map(|n| title_case(n)).or_else(|| apps.as_ref().and_then(|apps| names.iter().find_map(|n| apps.named(n))).map(|a| a.name));
            match name {
                Some(n) => t(format!("{n} uygulamasını kapatır (önce sorar)"), format!("Closes {n} (asks first)")),
                None => return serde_json::Value::Null,
            }
        }
        Some(Intent::Plain(name, args)) => crate::tools::describe(name, &args).0,
        Some(Intent::ToolWith(name, args)) => crate::tools::describe(name, &args.into_iter().map(|(k, v)| (k.to_string(), json!(v))).collect::<serde_json::Map<_, _>>().into()).0,
        Some(Intent::WinSettings(key)) => win_page(key, tr).3,
        Some(Intent::Keys(combo)) => keys_said(combo, tr).2,
        Some(Intent::Convert { v, from, to }) => {
            let (a, b) = (crate::convert::name(from, v != 1.0, tr), crate::convert::name(to, true, tr));
            t(format!("{} {a} kaç {b} eder, söyler", num_said(v, true)), format!("Says how many {b} {} {a} is", num_said(v, false)))
        }
        Some(Intent::TimeIn { city, .. }) => t(format!("{city} saatini söyler"), format!("Tells the time in {city}")),
        Some(Intent::PcStat(kind)) => {
            let (a, b) = match kind {
                "disk" => ("Diskte ne kadar yer kaldığını söyler", "Tells how much disk space is left"),
                "ram" => ("Belleğin ne kadarının kullanıldığını söyler", "Tells how much memory is in use"),
                "cpu" => ("İşlemcinin ne kadar meşgul olduğunu söyler", "Tells how busy the processor is"),
                "ip" => ("Yerel IP adresini söyler", "Tells your local IP address"),
                "slow" => ("Bilgisayara bakıp neyin yavaşlattığını söyler", "Looks at the PC and tells what slows it down"),
                _ => ("Bilgisayarın ne zamandır açık olduğunu söyler", "Tells how long the PC has been on"),
            };
            t(a.into(), b.into())
        }
        Some(Intent::Coin) => t("Yazı tura atar".into(), "Flips a coin".into()),
        Some(Intent::Dice(n)) => t(format!("{n} zar atar"), format!("Rolls {n} {}", if n == 1 { "die" } else { "dice" })),
        Some(Intent::Pick(a, b)) => t(format!("{a} ile {b} arasında bir sayı seçer"), format!("Picks a number from {a} to {b}")),
        Some(Intent::Folder(key)) => {
            let (a, b) = folder_names(key);
            t(format!("{a} klasörünü açar"), format!("Opens your {b} folder"))
        }
        Some(Intent::Directions(place)) => t(format!("{place} için yol tarifini haritada açar"), format!("Opens directions to {place} on the map")),
        Some(Intent::Nearby(what)) => t(format!("Yakındaki yerleri haritada açar: {what}"), format!("Opens the map of {what} nearby")),
        Some(Intent::Stopwatch("start")) => t("Kronometreyi başlatır".into(), "Starts the stopwatch".into()),
        Some(Intent::Stopwatch("read")) => t("Kronometrede ne kadar olduğunu söyler".into(), "Tells the stopwatch's time".into()),
        Some(Intent::Stopwatch(_)) => t("Kronometreyi durdurur ve süresini söyler".into(), "Stops the stopwatch and tells its time".into()),
        Some(Intent::DateOn(1)) => t("Yarının tarihini söyler".into(), "Tells tomorrow's date".into()),
        Some(Intent::DateOn(_)) => t("Dünün tarihini söyler".into(), "Tells yesterday's date".into()),
        Some(Intent::LastDownload(true)) => t("Son indirdiğin dosyayı açar (programsa önce sorar)".into(), "Opens the file you downloaded last (asks first for a program)".into()),
        Some(Intent::LastDownload(false)) => t("Son indirdiğin dosyayı Explorer'da gösterir".into(), "Shows the file you downloaded last in Explorer".into()),
    };
    json!({ "what": what })
}

/// What can be said with no model, by kind, with sentences that do it, for Settings ▸ Voice
/// commands. A test says every one of them, so the list cannot promise what is not done.
/// One kind of command: its name in Turkish and English, and sentences that do it in each.
type Said = (&'static str, &'static str, &'static [&'static str], &'static [&'static str]);
const CATALOG: &[(&str, &str, &[Said])] = &[
    (
        "Zamanlayıcılar ve alarmlar",
        "Timers and alarms",
        &[
            ("Zamanlayıcı", "Timer", &["10 dakika sonra hatırlat", "5 dakikalık zamanlayıcı kur", "yarım saat sonra çayı hatırlat"], &["remind me in 10 minutes", "set a timer for 5 minutes", "timer 25 minutes"]),
            ("Alarm ve hatırlatma", "Alarm and reminder", &["yarın 7'de uyandır", "cuma 9'da toplantıyı hatırlat", "akşam 8'de ilacımı hatırlat"], &["wake me up at 7 am", "remind me at 9 pm to call mom", "set an alarm for 6:30"]),
            ("Bir şeyi beklemek", "Waiting for something", &["indirme bitince bilgisayarı kapat", "film bitince bilgisayarı uyut", "pil yüzde 80 olunca haber ver", "biri yazınca haber ver", "yarım saat sonra bilgisayarı kapat", "23:30'da müziği durdur", "neyi bekliyorsun"], &["shut down the computer when the download is done", "tell me when the movie is over", "tell me when the battery is at 80%", "tell me when someone writes", "shut down the computer in half an hour", "pause the music at 23:30", "what are you waiting for"]),
            ("Kronometre", "Stopwatch", &["kronometre başlat", "kronometre kaç oldu", "kronometreyi durdur"], &["start a stopwatch", "check the stopwatch", "stop the stopwatch"]),
            ("Bakmak ve iptal etmek", "Checking and cancelling", &["zamanlayıcılar ne durumda", "hatırlatıcılarımı listele", "çay zamanlayıcısını iptal et"], &["what timers are running", "list my reminders", "cancel the tea timer"]),
        ],
    ),
    (
        "Saat, hava, pil ve hesap",
        "Time, weather, battery and sums",
        &[
            ("Saat ve tarih", "Time and date", &["saat kaç", "bugün günlerden ne", "Tokyo'da saat kaç"], &["what time is it", "what's the date today", "what time is it in Tokyo"]),
            ("Hava durumu", "Weather", &["hava nasıl", "yarın hava nasıl olacak", "İzmir'de hava nasıl"], &["what's the weather", "weather tomorrow", "what's the weather in London"]),
            ("Pil", "Battery", &["pil kaç", "şarj ne durumda"], &["battery level", "how much battery is left"]),
            ("Hesap", "Sums", &["25 kere 4 kaç eder", "80'in yüzde 15'i kaç", "17 ile 23'ün çarpımı kaç"], &["what is 25 times 4", "15 percent of 80", "what's 144 divided by 12"]),
            ("Yazı tura, zar ve sayı", "Coins, dice and numbers", &["yazı tura at", "iki zar at", "1 ile 100 arasında bir sayı seç"], &["flip a coin", "roll a die", "pick a number between 1 and 10"]),
            ("Döviz ve birimler", "Money and units", &["100 dolar kaç TL", "euro ne kadar", "5 kilometre kaç mil"], &["convert 100 dollars to euros", "5 km in miles", "how many grams in a pound"]),
        ],
    ),
    (
        "Notlar ve yapılacaklar",
        "Notes and to-dos",
        &[
            ("Yazıyı düzenle", "Rework text", &["resmi bir mail yaz: hocam yarın gelemiyorum", "bunu profesyonel bir dille not al: müşteri fiyatı beğenmedi", "bunu resmileştir"], &["write a professional email: I can't come on Monday", "make this more professional"]),
            ("Not", "Note", &["not al: süt bitti", "yarın erken kalk diye not al"], &["take a note: milk is out", "note: call the bank"]),
            ("Yapılacak", "To-do", &["ekmek al yapılacaklara ekle", "faturayı öde listeme ekle"], &["add bread to my to-do list", "todo: pay the bill"]),
        ],
    ),
    (
        "Müzik ve ses",
        "Music and sound",
        &[
            ("Çalan", "What plays", &["müziği durdur", "sonraki şarkı", "önceki şarkıya geç", "ne çalıyor"], &["pause the music", "next song", "previous track", "what's playing"]),
            ("Ses", "Volume", &["sesi kıs", "sesi aç", "sesi yüzde 30 yap", "sessize al", "sessizden çıkar", "ses kaç"], &["turn the volume down", "volume up", "set volume to 40", "mute", "unmute", "what is the volume"]),
            ("Müzik ve video çalmak", "Playing music and videos", &["Tarkan çal", "biraz lofi müzik aç", "YouTube'da kedi videoları aç", "Spotify'da Duman çal"], &["play some jazz", "play lofi on YouTube", "play Duman on Spotify"]),
        ],
    ),
    (
        "Uygulamalar ve siteler",
        "Apps and websites",
        &[
            ("Uygulama", "App", &["Spotify'ı aç", "hesap makinesini aç", "Not Defteri'ni başlat"], &["open Spotify", "open calculator", "launch Notepad"]),
            ("Site", "Website", &["YouTube'u aç", "github.com'u aç", "vikipediye git"], &["open YouTube", "go to github.com", "open gmail"]),
            ("Kapatmak (önce sorar)", "Closing (asks first)", &["Chrome'u kapat", "Spotify'ı kapat"], &["close Chrome", "quit Spotify"]),
            ("Klasörler", "Folders", &["İndirilenleri aç", "belgeler klasörünü aç", "son indirdiğim dosyayı göster"], &["open Downloads", "open the documents folder", "show my last download"]),
            ("Harita", "Maps", &["Kadıköy'e nasıl giderim", "Taksim'e yol tarifi", "en yakın eczane nerede"], &["directions to the airport", "how do I get to Central Park", "nearest pharmacy"]),
            ("Arama", "Searching", &["Google'da hava durumu ara", "YouTube'da yemek tarifi ara", "haritada eczane ara"], &["google best pizza", "search YouTube for cat videos", "search Wikipedia for Atatürk"]),
        ],
    ),
    (
        "Bilgisayar",
        "The PC",
        &[
            ("Kilit ve tema", "Lock and theme", &["bilgisayarı kilitle", "karanlık moda geç", "aydınlık moda geç"], &["lock the computer", "dark mode", "light mode"]),
            ("Pano ve çöp", "Clipboard and bin", &["panoda ne var", "geri dönüşüm kutusunu boşalt"], &["what's on the clipboard", "empty the recycle bin"]),
            ("Disk, bellek ve ağ", "Disk, memory and network", &["disk ne kadar dolu", "RAM kullanımı", "IP adresim ne", "bilgisayar ne zamandır açık"], &["how much disk space is left", "memory usage", "what's my IP address", "uptime"]),
            ("Pencereler", "Windows", &["pencereyi sola yasla", "tam ekran yap", "pencereyi küçült", "masaüstünü göster", "ekranı kapat"], &["snap window left", "maximize the window", "minimize the window", "show desktop", "turn off the screen"]),
            ("Masalar: pencereler yerleriyle", "Desks: windows and their places", &["bunu iş masası olarak kaydet", "iş masasını aç", "önceki masaya dön"], &["save this as my work desk", "open my work desk", "go back to the previous desk"]),
            ("Ekrandaki QR kodu", "The QR code on the screen", &["ekrandaki QR kodunu oku", "QR kodunu aç"], &["read the QR code", "open the QR code on the screen"]),
            ("Üstte tutmak, uyanık tutmak", "Keeping on top, keeping awake", &["bu pencereyi üstte tut", "bilgisayarı iki saat uyanık tut", "artık uyuyabilirsin"], &["keep this window on top", "keep the PC awake for 2 hours", "you can sleep now"]),
            ("Yeniden başlatma, kapatma, uyku (önce sorar)", "Restart, shut down, sleep (asks first)", &["bilgisayarı yeniden başlat", "bilgisayarı kapat", "bilgisayarı uyku moduna al"], &["restart the computer", "shut down the computer", "put the computer to sleep"]),
            ("Windows ayarları", "Windows settings", &["bluetooth'u aç", "wifi'yi kapat", "rahatsız etme modunu aç", "parlaklığı artır", "gece ışığını aç"], &["turn on bluetooth", "turn off wifi", "turn on do not disturb", "brightness up", "turn on night light"]),
            ("Canlı altyazı", "Live captions", &["canlı altyazıyı aç", "bu videoya altyazı ekle", "altyazıyı kapat"], &["turn on live captions", "caption this video", "turn off captions"]),
            ("Nereye basacağını göstermek", "Being shown where to press", &["karanlık modu nereden açıyorum", "kaydet düğmesi nerede"], &["where do I turn on dark mode", "where is the save button"]),
            ("Bir videonun içinde aramak", "Searching inside a video", &["uykudan bahsettikleri yer", "videonun içinde ara"], &["the part where they talk about sleep", "search inside a video"]),
            ("Göstererek öğretmek", "Teaching by showing", &["izle ve öğren", "öğrettiğim işler"], &["watch and learn", "show the jobs you learned"]),
            ("Yapışık not", "Sticky notes", &["buraya not yapıştır", "bu sayfaya not bırak"], &["stick a note here", "leave a note here"]),
            ("Tarif ederek bulmak", "Finding by description", &["geçen hafta baktığım yeşil tablolu sayfayı bul", "dün okuduğum makale hangisiydi"], &["find the page about rent I looked at yesterday"]),
            ("Uzun görüntü, küçük pencere, düğmeler", "Long screenshots, small windows, buttons", &["uzun ekran görüntüsü al", "bir pencereyi küçük ve canlı tut", "bu uygulamada düğme ara"], &["take a long screenshot", "keep a window small and live", "find a button in this app"]),
            ("Hesap sayfası, İndirilenler", "Calculation page, Downloads", &["hesap sayfasını aç", "indirilenleri düzenle"], &["open the calculation page", "tidy my downloads"]),
            ("Ekranın bir yerini gözlemek", "Watching a part of the screen", &["burası değişince haber ver", "ekranda tamamlandı yazınca haber ver"], &["tell me when this changes", "tell me when the screen says finished"]),
            ("Ekran görüntüsü ve listeler", "Screenshot and lists", &["ekran görüntüsü al", "ekrana çiz", "notlarımı oku", "yapılacaklar listemde ne var", "hangi uygulamalar açık"], &["take a screenshot", "draw on the screen", "read my notes", "what's on my to-do list", "what apps are open"]),
        ],
    ),
    (
        "Telefon ve diğer bilgisayarlar",
        "The phone and other PCs",
        &[
            ("Telefon", "Phone", &["telefonumu çaldır", "telefonumun şarjı kaç"], &["find my phone", "my phone's battery"]),
            ("Göndermek", "Sending", &["bu sayfayı telefonumda aç", "panoyu telefonuma gönder", "bu sayfayı diğer bilgisayarda aç"], &["open this page on my phone", "send the clipboard to my phone", "open this page on my other PC"]),
        ],
    ),
    (
        "Mesajlar ve FoolMoon",
        "Messages and FoolMoon",
        &[
            ("Bildirim susturmak", "Silencing notifications", &["WhatsApp'ı bir saat sustur", "Ada'yı bugün sustur", "WhatsApp'ı susturmayı bırak"], &["mute WhatsApp for an hour", "mute Ada today", "unmute WhatsApp"]),
            ("MoonCall arkadaşları", "MoonCall friends", &["Elif'i ara", "Elif'e geç kalacağım diye yaz", "Elif ile dinle", "Elif ne dinliyor", "Elif'e el salla"], &["call Elif", "tell Elif I'm running late", "listen with Elif", "what is Elif listening to", "wave at Elif"]),
            ("Gelen mesaja yanıt (15 dakika içinde)", "Replying to a message (within 15 minutes)", &["yanıtla: geliyorum", "tamam diye cevap ver"], &["reply: on my way", "reply with see you soon"]),
            ("FoolMoon", "FoolMoon", &["sesini değiştir", "kısayolları değiştir", "ses komutlarını göster", "FoolMoon ayarlarını aç", "geri al"], &["change your voice", "change the shortcuts", "show voice commands", "open FoolMoon settings", "undo"]),
        ],
    ),
];

/// CATALOG in the language in use: [{title, items: [{title, say: [...]}]}].
pub fn catalog() -> serde_json::Value {
    let tr = crate::tools::tr();
    CATALOG
        .iter()
        .map(|(gt, ge, items)| {
            let items: Vec<_> = items.iter().map(|(it, ie, st, se)| serde_json::json!({ "title": if tr { it } else { ie }, "say": if tr { st } else { se } })).collect();
            serde_json::json!({ "title": if tr { gt } else { ge }, "items": items })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sentence_the_voice_command_list_shows_is_done_without_a_model() {
        let needs_model: Vec<&str> = CATALOG
            .iter()
            .flat_map(|(_, _, items)| items.iter().flat_map(|(_, _, tr, en)| tr.iter().chain(en.iter()).copied()))
            .filter(|s| parse(s).is_none() && !crate::undo::is_request(s))
            .collect();
        assert!(needs_model.is_empty(), "the list shows sentences that need a model: {needs_model:?}");
    }

    #[test]
    fn money_units_and_other_cities_clocks_are_asked_without_a_model() {
        let conv = |s: &str| match parse(s) {
            Some(Intent::Convert { v, from, to }) => Some((v, crate::convert::name(from, false, false), crate::convert::name(to, false, false))),
            _ => None,
        };
        let is = |v: f64, a: &str, b: &str| Some((v, a.to_string(), b.to_string()));
        assert_eq!(conv("100 dolar kaç TL"), is(100.0, "US dollar", "Turkish lira"));
        assert_eq!(conv("100 doları TL'ye çevir"), is(100.0, "US dollar", "Turkish lira"));
        assert_eq!(conv("50 euro kaç lira eder"), is(50.0, "euro", "Turkish lira"));
        assert_eq!(conv("1.000 sterlin kaç euro"), is(1000.0, "pound", "euro"));
        assert_eq!(conv("dolar kaç TL"), is(1.0, "US dollar", "Turkish lira"));
        assert_eq!(conv("250 euro kaç eder"), is(250.0, "euro", "Turkish lira"));
        assert_eq!(conv("dolar ne kadar"), is(1.0, "US dollar", "Turkish lira"));
        assert_eq!(conv("euro kuru ne kadar"), is(1.0, "euro", "Turkish lira"));
        assert_eq!(conv("5 kilometre kaç mil"), is(5.0, "kilometre", "mile"));
        assert_eq!(conv("2 saat kaç dakika"), is(2.0, "hour", "minute"));
        assert_eq!(conv("100 fahrenheit kaç derece"), is(100.0, "degree Fahrenheit", "degree Celsius"));
        assert_eq!(conv("5 pound kaç kilo"), is(5.0, "pound", "kilogram"));
        assert_eq!(conv("convert 100 dollars to euros"), is(100.0, "US dollar", "euro"));
        assert_eq!(conv("5 km in miles"), is(5.0, "kilometre", "mile"));
        assert_eq!(conv("how many grams in a pound"), is(1.0, "pound", "gram"));
        for s in ["5 dakika sonra haber ver", "saat kaç", "25 kere 4 kaç", "5 kilometre kaç kilo", "hava kaç derece", "100 dolar", "tl ne kadar"] {
            assert_eq!(conv(s), None, "{s}");
        }
        let at = |city: &str, zone: &'static str| Some(Intent::TimeIn { city: city.into(), zone });
        assert_eq!(parse("Tokyo'da saat kaç"), at("Tokyo", "Asia/Tokyo"));
        assert_eq!(parse("New York'ta saat kaç?"), at("New York", "America/New_York"));
        assert_eq!(parse("londrada saat kaç"), at("Londra", "Europe/London"));
        assert_eq!(parse("istanbul saati"), at("İstanbul", "Europe/Istanbul"));
        assert_eq!(parse("what time is it in Tokyo"), at("Tokyo", "Asia/Tokyo"));
        assert_eq!(parse("what's the time in new york"), at("New York", "America/New_York"));
        assert_eq!(parse("Tokyo time"), at("Tokyo", "Asia/Tokyo"));
        assert_eq!(parse("Mars'ta saat kaç"), None);
        assert_eq!(parse("Tokyo'da hava nasıl"), Some(Intent::Weather { place: "Tokyo".into(), tomorrow: false }));
    }

    #[test]
    fn a_paired_device_is_asked_without_a_model() {
        for (s, k, pc) in [
            ("telefonum nerede?", "ring", false), ("telefonumu çaldır lütfen", "ring", false), ("find my phone", "ring", false), ("telefonumun şarjı kaç", "battery", false), ("what's my phone's battery", "battery", false),
            ("bu sayfayı telefonumda aç", "page", false), ("Open this page on my phone", "page", false), ("bu sayfayı diğer bilgisayarımda aç", "page", true), ("open this page on my other PC", "page", true),
            ("panoyu telefonuma gönder", "clip", false), ("send the clipboard to my other computer", "clip", true),
        ] {
            assert_eq!(parse(s), Some(Intent::Device(k, pc)), "{s}");
        }
        assert_ne!(parse("telefonu kapat"), Some(Intent::Device("ring", false)));
    }

    #[test]
    fn coins_dice_numbers_folders_and_the_pc_are_asked_without_a_model() {
        for s in ["internet neden yavaş", "bu video neden donuyor", "why is the internet so slow"] {
            assert_ne!(parse(s), Some(Intent::PcStat("slow")), "{s}");
        }
        for s in ["yazı tura at", "bir yazı tura at", "yazı mı tura mı", "flip a coin", "heads or tails"] {
            assert_eq!(parse(s), Some(Intent::Coin), "{s}");
        }
        for (s, n) in [("zar at", 1), ("iki zar at", 2), ("roll a die", 1), ("roll the dice", 1), ("roll two dice", 2)] {
            assert_eq!(parse(s), Some(Intent::Dice(n)), "{s}");
        }
        for (s, a, b) in [
            ("1 ile 100 arasında bir sayı seç", 1, 100),
            ("10 ile 1 arasında sayı tut", 1, 10),
            ("1'den 6'ya kadar bir sayı söyle", 1, 6),
            ("rastgele bir sayı seç", 1, 100),
            ("pick a number between 1 and 10", 1, 10),
            ("random number from 1 to 6", 1, 6),
            ("pick a random number", 1, 100),
        ] {
            assert_eq!(parse(s), Some(Intent::Pick(a, b)), "{s}");
        }
        for (s, k) in [
            ("disk ne kadar dolu", "disk"),
            ("how much disk space is left", "disk"),
            ("RAM kullanımı", "ram"),
            ("işlemci kullanımı", "cpu"),
            ("IP adresim ne", "ip"),
            ("what's my IP address", "ip"),
            ("bilgisayar ne zamandır açık", "uptime"),
            ("bilgisayar neden yavaş?", "slow"),
            ("bilgisayarım bugün niye bu kadar yavaş", "slow"),
            ("yavaşladı bu bilgisayar neden", "slow"),
            ("why is my computer so slow?", "slow"),
            ("what's slowing my pc down", "slow"),
        ] {
            assert_eq!(parse(s), Some(Intent::PcStat(k)), "{s}");
        }
        for (s, k) in [
            ("indirilenleri aç", "downloads"),
            ("İndirilenler klasörünü aç", "downloads"),
            ("belgelerimi aç", "documents"),
            ("belgeler klasörünü göster", "documents"),
            ("masaüstü klasörünü aç", "desktop"),
            ("open downloads", "downloads"),
            ("open the documents folder", "documents"),
            ("open my pictures", "pictures"),
        ] {
            assert_eq!(parse(s), Some(Intent::Folder(k)), "{s}");
        }
        // what asks for something else
        assert_eq!(parse("masaüstünü göster"), Some(Intent::Keys("win+d")));
        assert!(!matches!(parse("müziği aç"), Some(Intent::Folder(_))));
        assert_eq!(parse("Chrome'u yeniden başlat"), None);
        assert_eq!(parse("ses komutlarını göster"), Some(Intent::Settings("cmds")));
        for (s, place) in [
            ("Kadıköy'e nasıl giderim", "Kadıköy"),
            ("Taksim'e yol tarifi", "Taksim"),
            ("ankaraya nasıl gidilir", "ankara"),
            ("havalimanına nasıl giderim", "havalimanı"),
            ("Kadıköy için yol tarifi", "Kadıköy"),
            ("directions to the airport", "airport"),
            ("how do I get to Central Park", "Central Park"),
        ] {
            assert_eq!(parse(s), Some(Intent::Directions(place.into())), "{s}");
        }
        for (s, what) in [
            ("en yakın eczane nerede", "eczane"),
            ("en yakın benzinlik", "benzinlik"),
            ("yakınımdaki eczaneler", "eczaneler"),
            ("en yakın eczaneyi bul", "eczane"),
            ("en yakın marketi göster", "market"),
            ("en yakın benzinliği bul", "benzinliği"),
            ("en yakın taksi nerede", "taksi"),
            ("nearest pharmacy", "pharmacy"),
            ("where is the nearest gas station", "gas station"),
            ("pharmacies near me", "pharmacies"),
        ] {
            assert_eq!(parse(s), Some(Intent::Nearby(what.into())), "{s}");
        }
        for s in ["bana yol tarifi ver", "en yakın arkadaşım kim", "en yakın zamanda"] {
            assert!(!matches!(parse(s), Some(Intent::Directions(_) | Intent::Nearby(_))), "{s}");
        }
        for (s, what) in [("kronometre başlat", "start"), ("start a stopwatch", "start"), ("kronometre kaç oldu", "read"), ("kronometreyi durdur", "stop"), ("stop the stopwatch", "stop")] {
            assert_eq!(parse(s), Some(Intent::Stopwatch(what)), "{s}");
        }
        assert_eq!(span_said(3725, true), "1 sa 2 dk 5 sn");
        assert_eq!(span_said(65, false), "1 min 5 s");
        assert_eq!(span_said(0, true), "0 sn");
        // one stopwatch, started, read and stopped
        assert_eq!(stopwatch("stop", true), Err("Çalışan bir kronometre yok.".into()));
        assert_eq!(stopwatch("start", true), Ok("Kronometre başladı.".into()));
        assert_eq!(stopwatch("start", false), Ok("The stopwatch is already running: 0 s.".into()));
        assert_eq!(stopwatch("read", true), Ok("Kronometre: 0 sn.".into()));
        assert_eq!(stopwatch("stop", false), Ok("Stopwatch stopped at 0 s.".into()));
        assert_eq!(stopwatch("read", false), Err("No stopwatch is running.".into()));
        for (s, ahead) in [("yarın günlerden ne", 1), ("yarın ayın kaçı", 1), ("what's the date tomorrow", 1), ("dün günlerden neydi", -1)] {
            assert_eq!(parse(s), Some(Intent::DateOn(ahead)), "{s}");
        }
        // 20798 is Friday, 11 December 2026
        assert_eq!(date_said(20_798, 1, true), "Yarın 12 Aralık 2026, Cumartesi.");
        assert_eq!(date_said(20_798, -1, true), "Dün 10 Aralık 2026, Perşembe idi.");
        assert_eq!(date_said(20_798, 1, false), "Tomorrow is Saturday, 12 December 2026.");
        assert_eq!(date_said(20_798, 0, false), "Today is Friday, 11 December 2026.");
        for (s, open) in [("son indirdiğim dosyayı aç", true), ("en son indirdiğimi aç", true), ("son indirileni göster", false), ("open my last download", true), ("show the latest download", false), ("son indirilen", false), ("last download", false)] {
            assert_eq!(parse(s), Some(Intent::LastDownload(open)), "{s}");
        }
        assert_eq!(parse("what can I say"), Some(Intent::Settings("cmds")));
        assert!(matches!(parse("Chrome'u tekrar aç"), Some(Intent::OpenApp(_))));
        // the city with no apostrophe, as speech often writes it
        assert_eq!(parse("ankarada hava nasıl"), Some(Intent::Weather { place: "ankara".into(), tomorrow: false }));
        assert_eq!(parse("İstanbulda yarın hava nasıl olacak"), Some(Intent::Weather { place: "İstanbul".into(), tomorrow: true }));
        assert_eq!(parse("burada hava nasıl"), Some(Intent::Weather { place: String::new(), tomorrow: false }));
        assert_eq!(parse("haftada hava nasıl"), None);
    }

    #[test]
    fn coins_dice_and_numbers_are_said_plainly() {
        assert_eq!(coin_said(true, true), "Yazı.");
        assert_eq!(coin_said(false, false), "Tails.");
        assert_eq!(dice_said(&[4], true), "Zar: 4.");
        assert_eq!(dice_said(&[3, 5], true), "Zarlar: 3 ve 5; toplam 8.");
        assert_eq!(dice_said(&[3, 5, 2], false), "You rolled 3, 5 and 2: 10 in all.");
        assert_eq!(dice_said(&[6], false), "You rolled a 6.");
        assert_eq!(pick_said(1250, true), "Seçtiğim sayı: 1.250.");
        assert_eq!(pick_said(42, false), "I picked 42.");
        assert!((0..200).all(|_| draw(6) < 6));
        let heads = (0..400).filter(|_| draw(2) == 0).count();
        assert!((100..300).contains(&heads), "{heads} heads in 400");
    }

    #[test]
    fn conversions_and_other_cities_clocks_are_said_as_people_say_them() {
        use crate::convert::find;
        let (usd, tl, km, mi) = (find("dolar").unwrap(), find("tl").unwrap(), find("km").unwrap(), find("mil").unwrap());
        assert_eq!(convert_text(100.0, usd, 4123.456, tl, None, true), "100 dolar 4.123,46 lira eder.");
        assert_eq!(convert_text(1.0, usd, 41.2, tl, None, false), "1 US dollar is 41.20 Turkish lira.");
        assert_eq!(convert_text(5.0, km, 3.106_855, mi, None, false), "5 kilometres is 3.11 miles.");
        assert_eq!(convert_text(100.0, usd, 4000.0, tl, Some(3), true), "100 dolar 4.000 lira eder. Kurlar şu an alınamadı; bu 3 gün önceki kur.");
        assert_eq!(time_in_text("Tokyo", 0, 4, 15, 12, true), "Tokyo'da saat 15:12.");
        assert_eq!(time_in_text("Tokyo", 1, 5, 3, 12, true), "Tokyo'da saat 03:12, orada cumartesi oldu.");
        assert_eq!(time_in_text("New York", -1, 4, 21, 5, true), "New York'ta saat 21:05, orada hâlâ cuma.");
        assert_eq!(time_in_text("Paris", 0, 0, 9, 0, true), "Paris'te saat 09:00.");
        assert_eq!(time_in_text("Berlin", 0, 0, 9, 0, true), "Berlin'de saat 09:00.");
        assert_eq!(time_in_text("Tokyo", 1, 5, 3, 12, false), "It's 3:12 AM on Saturday in Tokyo.");
        assert_eq!(time_in_text("London", 0, 0, 0, 30, false), "It's 12:30 AM in London.");
        // the zone's clock comes from Windows, which knows the city's summer time
        assert!(crate::convert::wall_in("Asia/Tokyo").is_some());
    }

    #[test]
    fn the_clock_the_battery_and_the_weather_are_asked_without_a_model() {
        for s in ["saat kaç", "Saat kaç oldu?", "şimdi saat kaç", "what time is it", "what's the time"] {
            assert_eq!(parse(s), Some(Intent::Clock(false)), "{s}");
        }
        for s in ["bugün günlerden ne", "bugünün tarihi ne", "bugün ayın kaçı", "what's the date today", "what day is it"] {
            assert_eq!(parse(s), Some(Intent::Clock(true)), "{s}");
        }
        for s in ["pil kaç", "şarj ne durumda", "pil durumu nasıl", "battery level", "how much battery is left"] {
            assert_eq!(parse(s), Some(Intent::Battery), "{s}");
        }
        let hush = |who: &str, minutes: Option<u64>, s: &str| match parse(s) {
            Some(Intent::Hush { who: w, minutes: m }) => assert!(w.contains(&who.to_string()) && m == minutes, "{s}: {w:?} {m:?}"),
            other => panic!("{s}: {other:?}"),
        };
        hush("whatsapp", Some(60), "WhatsApp'ı bir saat sustur");
        hush("ada", Some(0), "Ada'yı sustur");
        hush("ada", Some(1440), "Ada'nın bildirimlerini bugün kapat");
        hush("telegram", Some(30), "Telegram bildirimlerini yarım saat sessize al");
        hush("telegram", None, "Telegram'ı susturmayı bırak");
        hush("ada", Some(60), "mute Ada for an hour");
        hush("whatsapp", Some(0), "mute WhatsApp notifications");
        hush("ada", Some(1440), "silence Ada's messages today");
        hush("whatsapp", None, "unmute WhatsApp");
        for s in ["mute", "unmute", "sessize al", "mikrofonu sustur", "mute the microphone", "müziği sustur", "mute the music", "bildirimleri kapat", "bunu sustur"] {
            assert!(!matches!(parse(s), Some(Intent::Hush { .. })), "{s}");
        }
        let desk = |what: &'static str, name: &str| Some(Intent::Desk { what, name: name.into() });
        for (s, want) in [
            ("oyun masasını aç", desk("open", "Oyun")),
            ("Okul masasına geç", desk("open", "Okul")),
            ("bunu yazı masası olarak kaydet", desk("save", "Yazı")),
            ("bu düzeni ev ofis masası diye kaydet", desk("save", "Ev ofis")),
            ("önceki masaya dön", desk("back", "")),
            ("open my work desk", desk("open", "Work")),
            ("switch to the game desk", desk("open", "Game")),
            ("save this as my work desk", desk("save", "Work")),
            ("go back to the previous desk", desk("back", "")),
        ] {
            assert_eq!(parse(s), want, "{s}");
        }
        for s in ["masa aç", "masaüstünü göster", "masayı kaydet", "what is a desk", "yemek masası nasıl kurulur", "open a desk drawer"] {
            assert!(!matches!(parse(s), Some(Intent::Desk { .. })), "{s}: {:?}", parse(s));
        }
        for (s, want) in [
            ("bilgisayarı uyanık tut", Some(0)), ("bilgisayarı iki saat uyanık tut", Some(120)), ("yarım saat uyuma", Some(30)), ("ekran kapanmasın", Some(0)), ("keep the PC awake for 2 hours", Some(120)),
            ("don't sleep", Some(0)), ("keep the screen on", Some(0)), ("artık uyuyabilirsin", None), ("the PC can sleep", None),
        ] {
            assert_eq!(parse(s), Some(Intent::Awake(want)), "{s}");
        }
        for (s, open) in [("ekrandaki QR kodunu oku", false), ("bu QR kodda ne yazıyor", false), ("karekodu aç", true), ("read the QR code on the screen", false), ("open this QR code", true)] {
            assert_eq!(parse(s), Some(Intent::Code { open }), "{s}");
        }
        for s in ["QR kod nedir", "bana bir QR kodu yap", "bu kodu oku", "make a QR code for my site"] {
            assert!(!matches!(parse(s), Some(Intent::Code { .. })), "{s}");
        }
        for s in ["keep", "açık kalsın", "bilgisayarı uyut", "uyku moduna geç"] {
            assert!(!matches!(parse(s), Some(Intent::Awake(_))), "{s}");
        }
        for s in ["günüm nasıl geçti", "bugün ne yaptım", "günün özeti", "my day", "what did I do today"] {
            assert_eq!(parse(s), Some(Intent::Day), "{s}");
        }
        let wx = |p: &str, tomorrow: bool| Some(Intent::Weather { place: p.into(), tomorrow });
        assert_eq!(parse("hava nasıl"), wx("", false));
        assert_eq!(parse("yarın hava nasıl olacak"), wx("", true));
        assert_eq!(parse("İzmir'de hava nasıl"), wx("İzmir", false));
        assert_eq!(parse("yarın İstanbul'da hava nasıl olacak"), wx("İstanbul", true));
        assert_eq!(parse("New York'ta şu an kaç derece"), wx("New York", false));
        assert_eq!(parse("bu akşam Ankara'da yağmur yağacak mı"), wx("Ankara", false));
        assert_eq!(parse("what's the weather like in New York tomorrow"), wx("New York", true));
        assert_eq!(parse("will it rain today"), wx("", false));
        // as one types it, without a case ending
        for (s, p, tomorrow) in [("istanbul hava", "İstanbul", false), ("izmir hava durumu", "İzmir", false), ("hava durumu ankara", "Ankara", false), ("yarın bursa hava", "Bursa", true), ("weather tokyo", "Tokyo", false), ("new york weather", "New York", false)] {
            assert_eq!(parse(s), wx(p, tomorrow), "{s}");
        }
        for s in ["istanbul hava limanı", "bluetooth hava", "weather app", "ordu hava kuvvetleri", "van"] {
            assert!(!matches!(parse(s), Some(Intent::Weather { .. })), "{s}: {:?}", parse(s));
        }
        // no city written as one, or more than the weather, goes to the model
        for s in ["evde hava nasıl", "hafta sonu Antalya'ya gidiyorum, hava nasıl olacak", "hava durumunu İzmir ile karşılaştır", "what's the weather in the city where I was born"] {
            assert!(!matches!(parse(s), Some(Intent::Weather { .. })), "{s}: {:?}", parse(s));
        }
    }

    #[test]
    fn the_clock_is_read_out() {
        let at = days_from_civil(2026, 12, 11) * 86_400_000 + (14 * 60 + 5) * 60_000;
        assert_eq!(clock_said(at, false, true), "Saat 14:05.");
        assert_eq!(clock_said(at, false, false), "It's 2:05 PM.");
        assert_eq!(clock_said(at, true, true), "Bugün 11 Aralık 2026, Cuma.");
        assert_eq!(clock_said(at, true, false), "Today is Friday, 11 December 2026.");
        let midnight = days_from_civil(2026, 1, 1) * 86_400_000;
        assert_eq!(clock_said(midnight, false, false), "It's 12:00 AM.");
        assert_eq!(clock_said(midnight, true, true), "Bugün 1 Ocak 2026, Perşembe.");
    }

    #[test]
    fn sums_are_worked_out_without_a_model() {
        let calc = |a: f64, op: char, b: f64| Some(Intent::Calc { a, op, b });
        assert_eq!(parse("25 kere 4 kaç eder"), calc(25.0, '*', 4.0));
        assert_eq!(parse("yirmi beş çarpı dört kaç"), calc(25.0, '*', 4.0));
        assert_eq!(parse("100 bölü 8 kaç"), calc(100.0, '/', 8.0));
        assert_eq!(parse("15 artı 27"), calc(15.0, '+', 27.0));
        assert_eq!(parse("1.250 eksi 2,5 nedir"), calc(1250.0, '-', 2.5));
        assert_eq!(parse("80'in yüzde 15'i kaç"), calc(15.0, '%', 80.0));
        assert_eq!(parse("80'in %15'i ne eder"), calc(15.0, '%', 80.0));
        assert_eq!(parse("17 ile 23'ün çarpımı kaç"), calc(17.0, '*', 23.0));
        assert_eq!(parse("what is 7 times 8"), calc(7.0, '*', 8.0));
        assert_eq!(parse("what's 144 divided by 12"), calc(144.0, '/', 12.0));
        assert_eq!(parse("15% of 80"), calc(15.0, '%', 80.0));
        assert_eq!(parse("6x7"), calc(6.0, '*', 7.0));
        for s in ["100 dolar kaç TL", "5'in karesini bana söyle", "10 dakikada ne yapılır", "how many minutes are in a day", "bir pizza 240 lira, dört kişi bölüşürsek kişi başı ne düşer"] {
            assert!(!matches!(parse(s), Some(Intent::Calc { .. })), "{s}: {:?}", parse(s));
        }
    }

    #[test]
    fn sums_are_said_as_people_say_them() {
        assert_eq!(calc_said(25.0, '*', 4.0, true).unwrap(), "25 çarpı 4, 100 eder.");
        assert_eq!(calc_said(25.0, '*', 4.0, false).unwrap(), "25 times 4 is 100.");
        assert_eq!(calc_said(10.0, '/', 4.0, true).unwrap(), "10 bölü 4, 2,5 eder.");
        assert_eq!(calc_said(10.0, '/', 3.0, true).unwrap(), "10 bölü 3, yaklaşık 3,3333 eder.");
        assert_eq!(calc_said(1500.0, '+', 250.0, true).unwrap(), "1.500 artı 250, 1.750 eder.");
        assert_eq!(calc_said(1500.0, '+', 250.0, false).unwrap(), "1,500 plus 250 is 1,750.");
        assert_eq!(calc_said(2.0, '-', 5.0, true).unwrap(), "2 eksi 5, -3 eder.");
        assert!(calc_said(5.0, '/', 0.0, true).is_err());
        // the endings follow how the number is read: seksen'in, on beş'i, yirmi'nin, altı'sı
        assert_eq!(calc_said(15.0, '%', 80.0, true).unwrap(), "80'in yüzde 15'i 12 eder.");
        assert_eq!(calc_said(6.0, '%', 20.0, true).unwrap(), "20'nin yüzde 6'sı 1,2 eder.");
        assert_eq!(calc_said(10.0, '%', 300.0, true).unwrap(), "300'ün yüzde 10'u 30 eder.");
        assert_eq!(calc_said(40.0, '%', 1000.0, true).unwrap(), "1.000'in yüzde 40'ı 400 eder.");
        assert_eq!(calc_said(15.0, '%', 80.0, false).unwrap(), "15% of 80 is 12.");
    }

    #[test]
    fn music_videos_and_searches_are_done_without_a_model() {
        let with = |n: &'static str, a: &[(&'static str, &str)]| Some(Intent::ToolWith(n, a.iter().map(|(k, v)| (*k, v.to_string())).collect()));
        assert_eq!(parse("Tarkan çal"), with("play_music", &[("query", "Tarkan")]));
        assert_eq!(parse("Tarkan'dan Şımarık çal"), with("play_music", &[("query", "Tarkan'dan Şımarık")]));
        assert_eq!(parse("Sezen Aksu'dan bir şey dinlemek istiyorum"), with("play_music", &[("query", "Sezen Aksu")]));
        assert_eq!(parse("biraz lofi müzik aç"), with("play_music", &[("query", "lofi müzik")]));
        assert_eq!(parse("Tarkan'ı çalar mısın"), with("play_music", &[("query", "Tarkan")]));
        assert_eq!(parse("en sevdiğim şarkıyı çal"), with("play_music", &[]));
        assert_eq!(parse("müzik çal"), with("play_music", &[]));
        assert_eq!(parse("Spotify'da Duman çal"), with("play_music", &[("query", "Duman"), ("app", "spotify")]));
        assert_eq!(parse("tarayıcımda caz çal"), with("play_music", &[("query", "caz"), ("app", "browser")]));
        assert_eq!(parse("play some jazz"), with("play_music", &[("query", "jazz")]));
        assert_eq!(parse("play Duman on Spotify"), with("play_music", &[("query", "Duman"), ("app", "spotify")]));
        assert_eq!(parse("YouTube'da kedi videoları aç"), with("youtube_play", &[("query", "kedi videoları")]));
        assert_eq!(parse("kedi videolarını YouTube'da aç"), with("youtube_play", &[("query", "kedi videolarını")]));
        assert_eq!(parse("play lofi on YouTube"), with("youtube_play", &[("query", "lofi")]));
        assert_eq!(parse("watch cat videos on YouTube"), with("youtube_play", &[("query", "cat videos")]));
        assert_eq!(parse("Google'da hava durumu ara"), with("open_search_page", &[("query", "hava durumu")]));
        assert_eq!(parse("Atatürk'ü google'da ara"), with("open_search_page", &[("query", "Atatürk")]));
        assert_eq!(parse("YouTube'da yemek tarifi ara"), with("open_search_page", &[("query", "yemek tarifi"), ("engine", "youtube")]));
        assert_eq!(parse("haritada eczane ara"), with("open_search_page", &[("query", "eczane"), ("engine", "maps")]));
        assert_eq!(parse("vikipedide Atatürk ara"), with("open_search_page", &[("query", "Atatürk"), ("engine", "wikipedia")]));
        assert_eq!(parse("google best pizza"), with("open_search_page", &[("query", "best pizza")]));
        assert_eq!(parse("search YouTube for cat videos"), with("open_search_page", &[("query", "cat videos"), ("engine", "youtube")]));
        assert_eq!(parse("search for Atatürk on Wikipedia"), with("open_search_page", &[("query", "Atatürk"), ("engine", "wikipedia")]));
        // not a song, a search with nowhere to search, or more than one thing: the model's
        for s in [
            "tekrar çal", "play the next song", "play a game", "annemi ara", "en yakın eczaneyi bul", "Rust'ta ownership nedir, internette ara", "çalışırken dinleyeceğim sakin bir şeyler aç",
            "YouTube'u aç", "Spotify'ı aç", "google drive'ı aç", "YouTube'da sonraki videoyu aç",
        ] {
            assert!(!matches!(parse(s), Some(Intent::ToolWith(..))), "{s}: {:?}", parse(s));
        }
    }

    #[test]
    fn an_app_is_closed_by_its_name_and_nothing_else_is() {
        assert_eq!(parse("Chrome'u kapat"), Some(Intent::CloseApp(vec!["chrome".into()])));
        assert_eq!(parse("Spotify'ı kapatır mısın"), Some(Intent::CloseApp(vec!["spotify".into()])));
        assert_eq!(parse("close Discord"), Some(Intent::CloseApp(vec!["discord".into()])));
        assert_eq!(parse("quit Visual Studio Code"), Some(Intent::CloseApp(vec!["visual studio code".into()])));
        // what is not an app keeps its meaning
        assert_eq!(parse("müziği kapat"), Some(Intent::Media("pause")));
        assert_eq!(parse("sesi kapat"), Some(Intent::Media("mute")));
        assert!(matches!(parse("alarmı kapat"), Some(Intent::Cancel { .. })));
        assert_eq!(parse("bluetooth'u kapat"), Some(Intent::WinSettings("bluetooth")));
        assert_eq!(parse("bilgisayarı kapat"), Some(Intent::Tool("system_power", &[("action", "shutdown")])));
        assert_eq!(title_case("visual studio code"), "Visual Studio Code");
    }

    #[test]
    fn the_pc_is_run_by_voice_without_a_model() {
        // a day further off than tomorrow is not part of the place
        for s in ["weather in London this weekend", "weather in Paris next week", "hafta sonu İstanbul'da hava nasıl", "cuma Ankara'da hava nasıl"] {
            assert_eq!(parse(s), None, "{s}");
        }
        assert_eq!(parse("weather in London tonight"), Some(Intent::Weather { place: "London".into(), tomorrow: false }));
        assert_eq!(parse("New York'ta hava nasıl"), Some(Intent::Weather { place: "New York".into(), tomorrow: false }));
        // what is in front, every app, or a question: none of them an app, an alarm or a list
        for s in [
            "bunu kapat", "pencereyi kapat", "sekmeyi kapat", "uygulamayı kapat", "her şeyi kapat", "hepsini kapat", "close it", "close all tabs", "open a new tab", "yeni sekme aç",
            "alarm nasıl kurulur", "zamanlayıcı nedir", "how do I set a timer", "what is a timer",
        ] {
            assert_eq!(parse(s), None, "{s}");
        }
        assert!(matches!(parse("alarmı sil"), Some(Intent::Cancel { .. })));
        assert!(matches!(parse("Chrome'u kapat"), Some(Intent::CloseApp(_))));
        // alarms ring once: one that comes back is not set as a single alarm
        for s in ["her gün 8'de uyandır", "her sabah 7'de alarm kur", "her pazartesi 9'da toplantıyı hatırlat", "her 10 dakikada bir hatırlat", "wake me up every day at 7", "remind me daily at 9 to stretch", "hafta içi 7'de uyandır"] {
            assert_eq!(parse(s), None, "{s}");
        }
        // "her" alone is English too
        assert_eq!(parse("remind me to call her at 5 pm"), Some(Intent::Alarm { day: None, weekday: None, h: 17, m: 0, twelve: false, label: "Call her".into() }));
        for (s, k) in [
            ("bluetooth'u aç", "bluetooth"), ("Bluetooth'u kapatır mısın", "bluetooth"), ("turn on bluetooth", "bluetooth"), ("wifi'yi kapat", "wifi"), ("Wi-Fi'yi aç", "wifi"), ("turn off wifi", "wifi"),
            ("rahatsız etme modunu aç", "dnd"), ("turn on do not disturb", "dnd"), ("parlaklığı artır", "brightness"), ("ekranı karart", "brightness"), ("brightness up", "brightness"),
            ("ses ayarlarını aç", "sound"), ("windows ayarlarını aç", "settings"), ("gece ışığını aç", "nightlight"), ("gece ışığını kapat", "nightlight"), ("turn on night light", "nightlight"),
        ] {
            assert_eq!(parse(s), Some(Intent::WinSettings(k)), "{s}");
        }
        for (s, k) in [("masaüstünü göster", "win+d"), ("show desktop", "win+d"), ("ekranı kapat", "screen-off"), ("turn off the screen", "screen-off"), ("ekran görüntüsü al", "win+shift+s"), ("take a screenshot", "win+shift+s"), ("ekranı kaydet", "win+shift+r"), ("stop the screen recording", "win+shift+r"), ("ekrana çiz", "win+shift+d"), ("draw on my screen", "win+shift+d")] {
            assert_eq!(parse(s), Some(Intent::Keys(k)), "{s}");
            // each says what it does itself, and only the capture speaks of the snipping tool
            assert_eq!(keys_said(k, false).0 == "Screenshot", k == "win+shift+s", "{s}");
        }
        for (s, k) in [("uzun ekran görüntüsü al", "snap:long"), ("take a long screenshot", "snap:long"), ("Bu uygulamada düğme ara", "controls"), ("indirilenleri düzenler misin", "tidy"), ("tidy up my downloads", "tidy"), ("hesap sayfasını aç", "sheet"), ("Bu videoya altyazı ekle", "subs:on"), ("altyazıyı kapat", "subs:off"), ("izle ve öğren", "teach:new"), ("buraya bir not yapıştır", "sticky"), ("stick a note here", "sticky"), ("keep a window small and live", "snap:mini")] {
            assert_eq!(parse(s), Some(Intent::Keys(k)), "{s}");
        }
        assert!(OWN_PAGES.iter().all(|(k, _)| known_command(k) && keys_said(k, false).0 != "Screenshot"));
        let lost: Vec<&str> = OWN_PAGES.iter().flat_map(|(_, l)| l.iter().copied()).filter(|s| parse(s).is_none()).collect();
        assert!(lost.is_empty(), "never heard as they are written: {lost:?}");
        for (s, a) in [
            ("bilgisayarı yeniden başlat", "restart"), ("restart the computer", "restart"), ("bilgisayarı kapat", "shutdown"), ("shut down the computer", "shutdown"),
            ("bilgisayarı uyku moduna al", "sleep"), ("put the computer to sleep", "sleep"), ("oturumu kapat", "sign-out"),
        ] {
            assert!(matches!(parse(s), Some(Intent::Tool("system_power", args)) if args == [("action", a)]), "{s}: {:?}", parse(s));
        }
        for (s, l) in [
            ("pencereyi sola yasla", "left-half"), ("snap window left", "left-half"), ("pencereyi sağa yasla", "right-half"), ("tam ekran yap", "maximize"), ("maximize the window", "maximize"),
            ("pencereyi küçült", "minimize"), ("minimize the window", "minimize"), ("pencereyi ortala", "center"), ("bu pencereyi üstte tut", "on-top"), ("keep this window on top", "on-top"), ("pencereyi diğer ekrana taşı", "next-display"),
        ] {
            assert!(matches!(parse(s), Some(Intent::Tool("window_layout", args)) if args == [("layout", l)]), "{s}: {:?}", parse(s));
        }
        for (s, n) in [
            ("notlarımı oku", "notes_read"), ("read my notes", "notes_read"), ("yapılacaklar listemde ne var", "todos_list"), ("what's on my to-do list", "todos_list"),
            ("hangi uygulamalar açık", "list_running_apps"), ("hangi oyunlar yüklü", "list_games"), ("son gelen mesajları göster", "messages_recent"), ("son bildirimi oku", "messages_recent"), ("sistem bilgisi", "system_info"),
            ("panoyu göster", "clipboard_get"),
        ] {
            assert!(matches!(parse(s), Some(Intent::Tool(name, _)) if name == n), "{s}: {:?}", parse(s));
        }
        assert_eq!(parse("hatırlatıcılarımı listele"), Some(Intent::ListTimers));
        assert_eq!(parse("list my reminders"), Some(Intent::ListTimers));
        // more than the bare words goes to the model
        for s in ["bluetooth kulaklığımı bağla", "wifi şifresi ne", "parlaklık ne kadar", "pencereleri yan yana diz", "notlarımdan alışveriş listesini bul", "bilgisayarı yarın sabah yeniden başlat"] {
            assert!(!matches!(parse(s), Some(Intent::WinSettings(_) | Intent::Keys(_) | Intent::Tool(..))), "{s}: {:?}", parse(s));
        }
    }

    fn cmd(say: &str, kind: &str, arg: &str) -> VoiceCmd {
        VoiceCmd { say: say.into(), kind: kind.into(), arg: arg.into(), off: false }
    }

    #[test]
    fn the_users_own_commands_are_heard_however_they_are_said() {
        let cmds = vec![cmd("Çalışma modu, odaklan", "do", "Spotify'ı aç\nsesi yüzde 30 yap"), cmd("e-posta adresim", "type", "ben@example.com"), VoiceCmd { off: true, ..cmd("kapalı olan", "app", "x") }];
        assert_eq!(own("çalışma modu", &cmds), Some(cmds[0].clone()));
        assert_eq!(own("Çalışma Modu!", &cmds), Some(cmds[0].clone()));
        assert_eq!(own("odaklan lütfen", &cmds), Some(cmds[0].clone()));
        assert_eq!(own("E-posta adresim", &cmds), Some(cmds[1].clone()));
        // only the whole of what was set: more or less is something else
        assert_eq!(own("çalışma modunu kapat", &cmds), None);
        assert_eq!(own("çalışma", &cmds), None);
        assert_eq!(own("kapalı olan", &cmds), None, "a command switched off is not listened for");
        assert_eq!(own("", &cmds), None);
        assert_eq!(own("lütfen", &cmds), None);
    }

    #[test]
    fn a_list_waits_for_what_a_step_opened_before_the_next_step() {
        for s in ["Spotify'ı aç", "Not Defteri'ni başlat", "github.com'u aç", "youtube'a git"] {
            assert!(opens(s), "{s}");
        }
        for s in ["sesi yüzde 30 yap", "müziği durdur", "geri al", "kahve yap", "10 dakika sonra haber ver"] {
            assert!(!opens(s), "{s}");
        }
    }

    #[test]
    fn what_a_command_of_the_users_opens_is_opened_as_windows_would() {
        assert_eq!(open_target("github.com").as_deref(), Ok("https://github.com"));
        assert_eq!(open_target(" https://example.com/a?b=1 ").as_deref(), Ok("https://example.com/a?b=1"));
        assert_eq!(open_target("ms-settings:bluetooth").as_deref(), Ok("ms-settings:bluetooth"));
        assert_eq!(open_target("spotify:playlist:37i9dQZF1DX0XUsuxWHRQd").as_deref(), Ok("spotify:playlist:37i9dQZF1DX0XUsuxWHRQd"));
        assert_eq!(open_target("localhost:3000").as_deref(), Ok("http://localhost:3000"));
        assert_eq!(open_target(r"C:\Users\Public\Documents").as_deref(), Ok(r"C:\Users\Public\Documents"));
        assert_eq!(open_target(r"\\nas\share").as_deref(), Ok(r"\\nas\share"));
        assert!(open_target("javascript:alert(1)").is_err());
        assert!(open_target("  ").is_err());
        // a folder written with Windows' own names for places
        let home = std::env::var("USERPROFILE").unwrap();
        assert_eq!(open_target(r"%USERPROFILE%\Downloads"), Ok(format!(r"{home}\Downloads")));
        assert_eq!(open_target(r"%userprofile%\Downloads"), Ok(format!(r"{home}\Downloads")), "Windows' names are matched in any case");
        assert_eq!(open_target(r"~\Documents"), Ok(format!(r"{home}\Documents")));
        assert_eq!(expand_env("100% sure"), "100% sure");
        assert_eq!(expand_env(r"%NOT_A_NAME_WINDOWS_HAS%\x"), r"%NOT_A_NAME_WINDOWS_HAS%\x");
        assert_eq!(expand_env("~user"), "~user");
    }

    #[test]
    fn foolmoons_commands_a_voice_command_may_run_are_the_ones_that_exist() {
        for id in ["sys:lock", "sys:dark-mode", "sys:shutdown", "wm:left-half", "wm:minimize", "clip", "lens", "live", "notch", "snippet-new"] {
            assert!(known_command(id), "{id}");
        }
        for id in ["sys:format-disk", "wm:explode", "rm", "", "sys:", "wm:"] {
            assert!(!known_command(id), "{id}");
        }
    }

    #[test]
    fn a_time_across_the_clock_change_keeps_its_hour() {
        // Central Europe: UTC+1, and UTC+2 from the last Sunday of March (29 March 2026) to the
        // last Sunday of October
        let at = |mo: u16, h: u16| SYSTEMTIME { wMonth: mo, wDay: 5, wHour: h, ..Default::default() };
        let tz = TIME_ZONE_INFORMATION { Bias: -60, StandardDate: at(10, 3), DaylightDate: at(3, 2), DaylightBias: -60, ..Default::default() };
        let local = |y: i64, mo: u32, d: u32, h: i64, m: i64| days_from_civil(y, mo, d) * 86_400_000 + h * 3_600_000 + m * 60_000;
        // 07:30 on the Saturday before is 06:30 UTC, on the Monday after 05:30 UTC
        assert_eq!(unix_in(Some(&tz), local(2026, 3, 28, 7, 30)), local(2026, 3, 28, 6, 30));
        assert_eq!(unix_in(Some(&tz), local(2026, 3, 30, 7, 30)), local(2026, 3, 30, 5, 30));
        assert_eq!(local_in(Some(&tz), local(2026, 3, 30, 5, 30)), local(2026, 3, 30, 7, 30));
        assert_eq!(local_in(Some(&tz), local(2026, 11, 2, 6, 30)), local(2026, 11, 2, 7, 30));
        // and seconds are kept both ways
        let t = local(2026, 7, 1, 12, 0) + 59_999;
        assert_eq!(unix_in(Some(&tz), local_in(Some(&tz), t)), t);
    }

    #[test]
    fn a_command_that_is_one_tool_is_done_without_the_model() {
        for s in ["panoda ne var", "Panoda ne var?", "panodaki metin ne", "panoyu oku lütfen", "what's on my clipboard", "read the clipboard"] {
            assert_eq!(parse(s), Some(Intent::Tool("clipboard_get", &[])), "{s}");
        }
        for s in ["geri dönüşüm kutusunu boşalt", "Çöp kutusunu boşaltır mısın", "lütfen geri dönüşüm kutusunu temizle", "empty the recycle bin", "can you empty the trash"] {
            assert_eq!(parse(s), Some(Intent::Tool("empty_recycle_bin", &[])), "{s}");
        }
        for s in ["Bilgisayarı kilitle", "bilgisayarımı kilitler misin?", "PC’yi kilitle", "ekranı kilitle lütfen", "Moon, bilgisayarı kilitle", "lock my computer", "lock the screen"] {
            assert_eq!(parse(s), Some(Intent::Tool("system_power", &[("action", "lock")])), "{s}");
        }
        for s in ["karanlık moda geç", "Koyu modu aç", "dark mode", "switch to dark mode please", "turn on dark mode"] {
            assert_eq!(parse(s), Some(Intent::Tool("dark_mode", &[("mode", "dark")])), "{s}");
        }
        for s in ["aydınlık moda geç", "açık temaya geç", "karanlık modu kapat", "light mode", "turn off dark mode"] {
            assert_eq!(parse(s), Some(Intent::Tool("dark_mode", &[("mode", "light")])), "{s}");
        }
        // more than the bare command goes to the model
        for s in [
            "panoya merhaba yaz", "panodaki metni Türkçeye çevir", "geri dönüşüm kutusunda ne var", "çöp kutusundaki rapor.docx'i geri getir", "empty the recycle bin tomorrow",
            "bilgisayarı 5 dakika sonra kapat", "dosyayı kilitle", "karanlık mod nedir", "dark mode at 8 pm", "lock the door",
        ] {
            assert!(!matches!(parse(s), Some(Intent::Tool(..))), "{s} must go to the model, got {:?}", parse(s));
        }
    }

    fn timer(s: &str) -> Option<u64> {
        match parse(s) {
            Some(Intent::Timer { secs, .. }) => Some(secs),
            _ => None,
        }
    }
    fn alarm(s: &str) -> Option<(Option<i64>, u32, u32)> {
        match parse(s) {
            Some(Intent::Alarm { day, h, m, .. }) => Some((day, h, m)),
            _ => None,
        }
    }

    fn media(s: &str) -> Option<&'static str> {
        match parse(s) {
            Some(Intent::Media(a)) => Some(a),
            _ => None,
        }
    }

    #[test]
    fn a_settings_page_asked_for_opens_without_the_model() {
        for s in ["senin sesini değiştirmek istiyorum", "sesini değiştir", "Sesini değiştirebilir miyim?", "I want to change your voice"] {
            assert_eq!(parse(s), Some(Intent::Settings("speech")), "{s}");
        }
        for s in ["klavye kısayollarını değiştirmek istiyorum", "change the keyboard shortcuts"] {
            assert_eq!(parse(s), Some(Intent::Settings("keys")), "{s}");
        }
        for (s, p) in [("FoolMoon ayarlarını aç", "general"), ("open FoolMoon settings", "general"), ("MoonAgent ayarlarını aç", "moon"), ("ses komutlarını göster", "cmds")] {
            assert_eq!(parse(s), Some(Intent::Settings(p)), "{s}");
        }
        // each page is named in the list as its tab is titled
        for (s, p) in [("ses komutlarını göster", "cmds"), ("open FoolMoon settings", "general"), ("kısayolları değiştir", "keys")] {
            let what = explain(s)["what"].as_str().unwrap_or_default().to_string();
            assert!(what.ends_with(&format!("▸ {}", crate::tools::page_name(p, crate::tools::tr()))) || what.contains(&format!("▸ {} ", crate::tools::page_name(p, crate::tools::tr()))), "{s}: {what}");
        }
        // a question, or a voice to pick by name, is the model's
        for s in ["klavye kısayollarını nereden değiştiririm", "sesini kadın sesi yap", "sesin çok güzel"] {
            assert!(!matches!(parse(s), Some(Intent::Settings(_))), "{s} gave {:?}", parse(s));
        }
    }

    #[test]
    fn the_volume_asked_or_set_needs_no_model() {
        for s in ["ses şu an kaç", "ses kaç", "ses seviyesi ne", "sesin seviyesi kaç", "what's the volume", "ses yüzde kaç"] {
            assert_eq!(media(s), Some("get-volume"), "{s}");
        }
        for (s, v) in [("sesi yüzde 30 yap", 30), ("sesi 30 yap", 30), ("sesi %40'a ayarla", 40), ("sesi yüzde elli yap", 50), ("sesi 20'ye kıs", 20), ("set volume to 70", 70), ("set the volume to 15", 15), ("volume 25", 25), ("sesi sonuna kadar aç", 100), ("turn it all the way up", 100), ("sesi yarıya indir", 50)] {
            assert_eq!(parse(s), Some(Intent::Volume(v)), "{s}");
        }
        // by how much, too much, or more than the volume goes to the model
        for s in ["sesi 30 kıs", "sesi 150 yap", "sesi 30 yap ve müziği aç", "ses kaydını aç"] {
            assert!(!matches!(parse(s), Some(Intent::Volume(_)) | Some(Intent::Media("get-volume"))), "{s} gave {:?}", parse(s));
        }
    }

    #[test]
    fn an_app_or_a_site_asked_for_by_name_needs_no_model() {
        let names = |s: &str| match parse(s) {
            Some(Intent::OpenApp(n)) => n,
            other => panic!("{s} gave {other:?}"),
        };
        assert!(names("hesap makinesini aç").contains(&"hesap makinesi".to_string()));
        assert!(names("not defterini başlat").contains(&"not defteri".to_string()));
        assert!(names("Spotify'ı açar mısın").contains(&"spotify".to_string()));
        assert!(names("Minecraft'ı başlat").contains(&"minecraft".to_string()));
        assert!(names("kamerayı aç").contains(&"kamera".to_string()));
        assert!(names("terminali aç lütfen").contains(&"terminal".to_string()));
        assert!(names("open the calculator").contains(&"calculator".to_string()));
        assert!(names("launch Spotify").contains(&"spotify".to_string()));
        assert_eq!(names("launch the game Hades")[0], "hades");
        assert_eq!(names("Hades oyununu başlat")[0], "hades");
        assert_eq!(names("open the game bar")[0], "game bar");
        assert!(names("Spotify uygulamasını aç").contains(&"spotify".to_string()));
        assert!(names("open the Discord app").contains(&"discord".to_string()));
        for (s, u) in [("github.com'u aç", "github.com"), ("open reddit.com", "reddit.com"), ("eksisozluk.com'a git", "eksisozluk.com"), ("https://www.youtube.com/feed aç", "www.youtube.com/feed"), ("go to news.ycombinator.com", "news.ycombinator.com")] {
            assert_eq!(parse(s), Some(Intent::OpenUrl(u.into())), "{s}");
        }
        // more than a name, a file, a place in an app, or Settings (whose?) goes to the model
        for s in ["YouTube'da kedi videoları aç", "rapor.docx'i aç", "logo.ai'yi aç", "masaüstündeki rapor 2'yi aç", "ayarları aç", "chrome'da github.com'u aç", "bana bir şaka anlat", "bilgisayarı kapat", "github'a git ve yıldızla", "dosya gezgininde indirilenleri aç ve sırala", "spotify'a git"] {
            assert!(!matches!(parse(s), Some(Intent::OpenApp(_)) | Some(Intent::OpenUrl(_))), "{s} must go to the model, got {:?}", parse(s));
        }
        // the media and timer words keep their meaning ("müziği aç" resumes what was paused)
        assert!(!matches!(parse("müziği aç"), Some(Intent::OpenApp(_))));
        assert!(!matches!(parse("alarmı aç"), Some(Intent::OpenApp(_))));
    }

    #[test]
    fn the_name_moonagent_is_called_by_is_not_part_of_the_ask() {
        assert_eq!(parse("Hey Moon, Spotify'ı aç."), Some(Intent::OpenApp(vec!["spotify".into()])));
        assert_eq!(parse("Moon, sesi kıs."), Some(Intent::Media("volume-down")));
        assert_eq!(parse("okay moon set a timer for 5 minutes"), Some(Intent::Timer { secs: 300, label: String::new() }));
        // the name alone asks nothing
        assert_eq!(parse("Hey Moon"), None);
        assert_eq!(parse("Moon,"), None);
    }

    #[test]
    fn plain_media_commands_need_no_model() {
        for s in ["arkaplandaki videoyu durdur oynatılan", "müziği durdur", "videoyu durdur lütfen", "şarkıyı durdurur musun", "duraklat", "pause", "stop the music", "pause the video", "YouTube'u durdur", "çalanı durdur", "müziği kapat", "videoyu durdursana artık"] {
            assert_eq!(media(s), Some("pause"), "{s}");
        }
        for s in ["müziğe devam et", "videoyu oynat", "resume", "şarkıya devam", "resume the music"] {
            assert_eq!(media(s), Some("play"), "{s}");
        }
        for s in ["sonraki şarkı", "bir sonraki şarkı", "şarkıyı geç", "next", "next song", "skip this song", "sıradaki", "şarkıyı atla"] {
            assert_eq!(media(s), Some("next"), "{s}");
        }
        for s in ["önceki şarkı", "bir önceki şarkıya dön", "previous track", "önceki"] {
            assert_eq!(media(s), Some("previous"), "{s}");
        }
        for s in ["sesi kıs", "sesi biraz kıs", "sesi azalt", "volume down", "turn it down", "sesi çok kıs", "sesi biraz daha kıs", "sesi biraz indir"] {
            assert_eq!(media(s), Some("volume-down"), "{s}");
        }
        for s in ["sesi aç", "sesi biraz artır", "volume up", "turn it up", "sesi biraz daha aç", "sesi daha da artır"] {
            assert_eq!(media(s), Some("volume-up"), "{s}");
        }
        for s in ["unmute", "sessizden çıkar", "sesi geri aç", "lütfen sessizi kapat"] {
            assert_eq!(media(s), Some("unmute"), "{s}");
        }
        for s in ["sesi kapat", "sessize al", "mute"] {
            assert_eq!(media(s), Some("mute"), "{s}");
        }
        for s in ["ne çalıyor", "bu şarkı ne", "what's playing", "çalan şarkı ne", "bu ne şarkı", "şarkının adı ne"] {
            assert_eq!(parse(s), Some(Intent::NowPlaying), "{s}");
        }
        for s in ["hangi sekme açık", "Şu an hangi sitedeyim?", "tarayıcıda hangi sayfa açık", "what tab is open right now", "Which site am I on?"] {
            assert_eq!(parse(s), Some(Intent::PageNow), "{s}");
        }
        for s in ["yeni sekme aç", "sekmeyi kapat", "bu sayfada ne yazıyor", "summarize this page"] {
            assert_ne!(parse(s), Some(Intent::PageNow), "{s}");
        }
    }

    #[test]
    fn other_requests_still_go_to_the_model() {
        // a bare stop may mean the task; a song by name needs searching; other things are not media
        for s in ["durdur", "dur", "stop", "Tarkan'ı çal", "Tarkan oynat", "kaydı durdur", "bilgisayarı kapat", "videoyu indir", "müzik öner", "şarkı sözlerini göster", "en sevdiğim şarkıyı çal", "devam et", "geri al", "sesli oku", "ne yapıyorsun", "bu ne", "videoyu durdur ve kapat", "YouTube'u kapat"] {
            assert!(media(s).is_none() && parse(s) != Some(Intent::NowPlaying), "{s} must go to the model, got {:?}", parse(s));
        }
        // timers keep their own words
        assert!(matches!(parse("zamanlayıcıyı durdur"), Some(Intent::Cancel { .. })));
    }

    #[test]
    fn a_timer_named_is_the_only_one_cancelled() {
        let t = |id: u64, label: &str, alarm: bool| Timer { id, label: label.into(), ends: id * 3_600_000, secs: 60, alarm };
        let list = [t(1, "Çay", false), t(2, "Zamanlayıcı", false), t(3, "Makarna", false), t(4, "Alarm", true), t(5, "Toplantı", true)];
        let when = |ends: u64| format!("{:02}:00", ends / 3_600_000 + 6);
        let ids = |which: &str| matching(&list, which, when).iter().map(|t| t.id).collect::<Vec<_>>();
        assert_eq!(ids("çay zamanlayıcısını"), [1]);
        assert_eq!(ids("makarnayı"), [3]);
        assert_eq!(ids("toplantı alarmını"), [5]);
        assert_eq!(ids("10:00 alarmını"), [4]);
        // the bare words still mean every timer, or every alarm
        assert_eq!(ids("zamanlayıcıyı"), [1, 2, 3]);
        assert_eq!(ids("alarmı"), [4, 5]);
        assert_eq!(ids("hepsini"), [1, 2, 3, 4, 5]);
        assert_eq!(ids("tüm zamanlayıcıları"), [1, 2, 3, 4, 5]);
        assert!(ids("football timer").is_empty());
        // a name that matches none of several cancels none
        assert!(ids("pizza zamanlayıcısını").is_empty());
        assert_eq!(ids("the timer"), [1, 2, 3]);
        // with one running, "cancel it" is that one, even under another name
        let one = [t(1, "Çay", false)];
        assert_eq!(matching(&one, "", when).len(), 1);
        assert_eq!(matching(&one, "the", when).len(), 1);
        assert_eq!(matching(&one, "pizza zamanlayıcısını", when).len(), 1);
    }

    #[test]
    fn timers_by_voice() {
        assert_eq!(timer("10 dakika sonra haber ver"), Some(600));
        assert_eq!(timer("5 dakikalık zamanlayıcı kur"), Some(300));
        assert_eq!(timer("yirmi beş dakikalık zamanlayıcı"), Some(1500));
        assert_eq!(timer("yarım saat sonra bana çayı hatırlat"), Some(1800));
        assert_eq!(timer("1 saat 30 dakika zamanlayıcı"), Some(5400));
        assert_eq!(timer("set a timer for 5 minutes"), Some(300));
        assert_eq!(timer("remind me in 20 minutes to check the oven"), Some(1200));
        assert_eq!(timer("timer ten seconds"), Some(10));
        assert_eq!(timer("set a timer for an hour"), Some(3600));
        assert_eq!(timer("half an hour timer"), Some(1800));
        match parse("yarım saat sonra bana çayı hatırlat") {
            Some(Intent::Timer { label, .. }) => assert_eq!(label, "Çayı"),
            x => panic!("{x:?}"),
        }
        match parse("remind me in 20 minutes to check the oven") {
            Some(Intent::Timer { label, .. }) => assert_eq!(label, "Check oven"),
            x => panic!("{x:?}"),
        }
    }

    /// Replies reuse the request's own words instead of a bracketed, title-cased label.
    /// Thursday 10 December 2026 at two in the afternoon, local time.
    #[test]
    fn an_alarm_rings_on_the_day_and_at_the_hour_that_were_meant() {
        const DAY: i64 = 86_400_000;
        let thu = days_from_civil(2026, 12, 10);
        assert_eq!(weekday_of(thu), 3);
        let now = thu * DAY + 14 * 3_600_000;
        let at = |d: i64, h: i64| (thu + d) * DAY + h * 3_600_000;
        assert_eq!(when(now, None, Some(0), 9, 0, false), at(4, 9), "Monday at 9 is next Monday");
        assert_eq!(when(now, None, Some(3), 15, 0, false), at(0, 15), "Thursday at 15:00, said on a Thursday at two, is today");
        assert_eq!(when(now, None, Some(3), 9, 0, false), at(7, 9), "and at 9:00 it is next week");
        assert_eq!(when(now, None, None, 5, 0, true), at(0, 17), "5 said at two in the afternoon is five that afternoon");
        assert_eq!(when(now, None, None, 3, 0, true), at(0, 15));
        assert_eq!(when(thu * DAY + 16 * 3_600_000, None, None, 3, 0, true), at(1, 3), "3 said at four is three in the night");
        assert_eq!(when(now, Some(0), None, 5, 0, true), at(0, 17), "today at 5");
        assert_eq!(when(now, None, None, 5, 0, false), at(1, 5), "an hour said as the morning stays so");
        assert_eq!(when(now, None, Some(4), 5, 0, true), at(1, 17), "Friday at 5 is the afternoon");
        assert_eq!(when(now, Some(1), None, 9, 0, true), at(1, 9), "tomorrow at 9 is the morning");
        assert_eq!(when(now, Some(3), None, 9, 0, false), at(3, 9));
    }

    #[test]
    fn reminders_are_read_as_people_say_them() {
        let a = |s: &str| match parse(s) {
            Some(Intent::Alarm { day, weekday, h, m, twelve, label }) => Some((day, weekday, h, m, twelve, label)),
            other => panic!("{s}: {other:?}"),
        };
        let none = String::new;
        assert_eq!(a("pazartesi 9'da toplantıyı hatırlat"), Some((None, Some(0), 9, 0, true, "Toplantıyı".into())));
        assert_eq!(a("cuma günü saat 17:00'de raporu gönder diye hatırlat"), Some((None, Some(4), 17, 0, false, "Raporu gönder".into())));
        assert_eq!(a("cumaya 10'da hatırlat"), Some((None, Some(4), 10, 0, true, none())));
        assert_eq!(a("remind me on Friday at 5 pm to call Ali"), Some((None, Some(4), 17, 0, false, "Call Ali".into())));
        assert_eq!(a("pazara gitmeyi 5'te hatırlat"), Some((None, None, 5, 0, true, "Pazara gitmeyi".into())), "the market is not Sunday");
        assert_eq!(a("akşam 8'de ilacımı hatırlat"), Some((None, None, 20, 0, false, "İlacımı".into())));
        assert_eq!(a("yarın sabah yedide uyandır beni"), Some((Some(1), None, 7, 0, false, none())));
        assert_eq!(a("7'de uyandır"), Some((None, None, 7, 0, false, none())), "waking up is in the morning");
        assert_eq!(a("gece on birde uyandır"), Some((None, None, 23, 0, false, none())));
        assert_eq!(a("akşam yirmi ikide hatırlat"), Some((None, None, 22, 0, false, none())));
        assert_eq!(a("on ikide hatırlat"), Some((None, None, 12, 0, false, none())));
        assert_eq!(a("gece yarısı alarm kur"), Some((None, None, 0, 0, false, none())));
        assert_eq!(a("öğlen hatırlat"), Some((None, None, 12, 0, false, none())));
        assert_eq!(a("öğlen 1'de yemeği hatırlat"), Some((None, None, 13, 0, false, "Yemeği".into())));
        assert_eq!(a("3 gün sonra saat 9'da faturayı hatırlat"), Some((Some(3), None, 9, 0, true, "Faturayı".into())));
        assert_eq!(a("saat 08:30'da hatırlat"), Some((None, None, 8, 30, false, none())), "a leading zero is the 24-hour clock");

        assert_eq!(parse("bir buçuk saat sonra hatırlat"), Some(Intent::Timer { secs: 5400, label: none() }));
        assert_eq!(parse("2 gün sonra faturayı hatırlat"), Some(Intent::Timer { secs: 172_800, label: "Faturayı".into() }));
        assert_eq!(parse("on dakika sonra uyar"), Some(Intent::Timer { secs: 600, label: none() }));
        assert_eq!(parse("remind me in 20 minutes to check the iPhone"), Some(Intent::Timer { secs: 1200, label: "Check iPhone".into() }));
        assert_eq!(parse("zamanlayıcılarım neler"), Some(Intent::ListTimers));
        assert_eq!(parse("kurulu alarm var mı"), Some(Intent::ListTimers));
        // "birde" alone is "and also", "onda" is "in it"
        assert_eq!(tokens("birde onda"), ["birde", "onda"]);
        assert_eq!(as_said("İlacımı", "akşam 8'de ilacımı hatırlat"), "ilacımı");
    }

    #[test]
    fn a_website_known_by_name_is_opened_without_the_model() {
        for (s, url) in [
            ("youtube'a git", "https://www.youtube.com"), ("Instagram'a gir", "https://www.instagram.com"), ("go to reddit", "https://www.reddit.com"), ("visit github", "https://github.com"),
            ("google drive'a git", "https://drive.google.com"), ("vikipediye git", "https://tr.wikipedia.org"), ("instagrama gir", "https://www.instagram.com"), ("Youtubea git", "https://www.youtube.com"),
        ] {
            assert_eq!(parse(s), Some(Intent::OpenUrl(url.into())), "{s}");
        }
        // an app first, its website when there is no app of that name (see handle)
        assert_eq!(parse("netflix'i aç"), Some(Intent::OpenApp(vec!["netflix".into()])));
        assert_eq!(site("netflix"), Some("https://www.netflix.com"));
        assert_eq!(site("kapi"), None);
        // anywhere else, and anything more, goes to the model
        for s in ["eve git", "markete git", "kitaplığa gir", "go to sleep", "youtube'a girip lofi aç", "spotify'a git", "whatsapp'a gir"] {
            assert!(!matches!(parse(s), Some(Intent::OpenUrl(_))), "{s}: {:?}", parse(s));
        }
    }

    #[test]
    fn timer_replies_read_naturally() {
        assert_eq!(timer_reply(true, "10 sn", "Çayı", "10 saniye sonra çayı hatırlat"), "Tamam, 10 sn sonra çayı hatırlatırım.");
        assert_eq!(timer_reply(true, "5 dk", "Fırın", "5 dakika sonra fırın için haber ver"), "Tamam, 5 dk sonra haber veririm: fırın.");
        assert_eq!(timer_reply(true, "5 dk", "", "5 dakika sonra haber ver"), "Tamam, 5 dk sonra haber veririm.");
        assert_eq!(timer_reply(false, "20 min", "Check oven", "remind me in 20 minutes to check the oven"), "OK, I'll remind you in 20 min: Check oven.");
        assert_eq!(as_said("Ahmet'i", "10 dk sonra Ahmet'i aramayı hatırlat"), "Ahmet'i");
    }

    #[test]
    fn alarms_by_voice() {
        assert_eq!(alarm("sabah 7'de alarm kur"), Some((None, 7, 0)));
        assert_eq!(alarm("yarın 7:30'a alarm kur"), Some((Some(1), 7, 30)));
        assert_eq!(alarm("beni saat 8 buçukta uyandır"), Some((None, 8, 30)));
        assert_eq!(alarm("akşam 6'da annemi aramayı hatırlat"), Some((None, 18, 0)));
        assert_eq!(alarm("wake me up at 6:45"), Some((None, 6, 45)));
        assert_eq!(alarm("set an alarm for 7 am tomorrow"), Some((Some(1), 7, 0)));
        assert_eq!(alarm("remind me at 5 pm to call mom"), Some((None, 17, 0)));
    }

    #[test]
    fn other_commands_and_questions() {
        assert_eq!(parse("not al: toplantı cumaya kaldı"), Some(Intent::Note("toplantı cumaya kaldı".into())));
        assert_eq!(parse("take a note buy batteries"), Some(Intent::Note("buy batteries".into())));
        assert_eq!(parse("süt yapılacaklara ekle"), Some(Intent::Todo("süt".into())));
        assert_eq!(parse("Yapılacaklara faturayı öde ekle"), Some(Intent::Todo("faturayı öde".into())));
        assert_eq!(parse("add milk to my to-do list"), Some(Intent::Todo("milk".into())));
        assert_eq!(parse("yanıtla: 10 dakikaya oradayım"), Some(Intent::Reply("10 dakikaya oradayım".into())));
        assert_eq!(parse("tamam akşam görüşürüz diye cevap ver"), Some(Intent::Reply("tamam akşam görüşürüz".into())));
        assert_eq!(parse("reply: on my way"), Some(Intent::Reply("on my way".into())));
        assert!(matches!(parse("alarmı iptal et"), Some(Intent::Cancel { .. })));
        assert!(matches!(parse("cancel the timer"), Some(Intent::Cancel { .. })));
        assert_eq!(parse("hangi alarmlar kurulu"), Some(Intent::ListTimers));
        // Ordinary questions go to the model.
        assert_eq!(parse("what's the weather in Istanbul"), Some(Intent::Weather { place: "Istanbul".into(), tomorrow: false }));
        assert_eq!(parse("what's the capital of Istanbul"), None);
        // an app opened is not music played
        assert!(matches!(parse("spotify'ı aç"), Some(Intent::OpenApp(_))));
        // worked out here now, and still no timer
        assert!(matches!(parse("how many minutes are in a day"), Some(Intent::Convert { v: 1.0, .. })));
        assert_eq!(parse("10 dakikada ne yapılır"), None);
        assert_eq!(parse("Hermes Agent’a sor: 17 ile 23'ün çarpımı kaç? Onun cevabını bana söyle."), None);
        assert_eq!(parse("5'in karesini bana söyle"), None);
        assert_eq!(parse("17 ile 23’ün çarpımını hatırlat"), None);
        assert_eq!(alarm("akşam 7’de haber ver"), Some((None, 19, 0)));
    }

    #[test]
    fn two_languages_in_one_sentence() {
        for (mixed, plain) in [
            ("volume'u 30 yap", "sesi 30 yap"),
            ("volume'u biraz kıs", "sesi biraz kıs"),
            ("müziği pause et", "müziği durdur"),
            ("music'i durdur", "müziği durdur"),
            ("sesi mute et", "sesi sessize al"),
            ("bu şarkıyı skip et", "bu şarkıyı geç"),
            ("Spotify'ı open et", "Spotify'ı aç"),
            ("Spotify'ı close et", "Spotify'ı kapat"),
            ("10 dakikalık timer kur", "10 dakikalık zamanlayıcı kur"),
            ("10 minute timer kur", "10 dakika zamanlayıcı kur"),
            ("screenshot al", "ekran görüntüsü al"),
            ("downloads'ı aç", "indirilenleri aç"),
            ("computer'ı kilitle", "bilgisayarı kilitle"),
            ("İzmir'de weather nasıl", "İzmir'de hava nasıl"),
        ] {
            let want = parse(plain);
            assert!(want.is_some(), "{plain}");
            assert_eq!(parse(mixed), want, "{mixed}");
        }
        for t in ["let's talk about music", "music hakkında konuşalım", "play store nedir"] {
            assert_eq!(unmixed(t).and_then(|t| parse_said(&t)), None, "{t}");
        }
    }

    #[test]
    fn civil_dates() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(days_from_civil(2026, 12, 5)), (2026, 12, 5));
        assert_eq!(civil_from_days(days_from_civil(2028, 2, 29)), (2028, 2, 29));
    }
}


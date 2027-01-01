//! What the user does one thing after another ("opens the notes, then plays that song"), so that the pet can offer to do the next
//! part. Learned from which app is opened and which song starts, kept on this PC alone in `routine.json`, sealed (`vault`). Nothing
//! of it is sent anywhere and no model is asked. The user turns it off, reads it and wipes it in Settings ▸ Appearance ▸ Pet.

use crate::Lock;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::sync::mpsc::{sync_channel, SyncSender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

/// What follows within this long belongs to what was opened before it.
const AFTER_MS: u64 = 4 * 60_000;
/// An app that was away for this long is opened again when it comes back, though it was never closed.
const AGAIN_MS: u64 = 45 * 60_000;
/// Days back that count, and on how many of them it must have happened.
const LOOKS_BACK: u32 = 28;
const SEEN_ON: usize = 3;
const MOST: f32 = 0.6;
/// Between two offers.
const APART_MS: u64 = 20 * 60_000;
const DAY_MS: u64 = 86_400_000;
const MAX_PAIRS: usize = 400;

#[derive(Serialize, Deserialize, Default, Clone, Debug, PartialEq)]
struct Pair {
    /// Days (since 1970) on which it happened.
    days: Vec<u32>,
    /// The user said to do it by itself from now on, or never to ask again.
    #[serde(default)]
    always: bool,
    #[serde(default)]
    never: bool,
    #[serde(default)]
    nos: u8,
    /// Not asked before this moment.
    #[serde(default)]
    wait: u64,
    /// The app a song was played in.
    #[serde(default)]
    via: String,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
struct Data {
    #[serde(default)]
    off: bool,
    /// Days on which something that can start a habit happened: "app:MoonNotes", "hour:9".
    starts: HashMap<String, Vec<u32>>,
    /// "app:MoonNotes|song:Artist – Title" and how it went.
    pairs: BTreeMap<String, Pair>,
}

fn add_day(days: &mut Vec<u32>, day: u32) {
    if !days.contains(&day) {
        days.push(day);
    }
    days.retain(|d| d + LOOKS_BACK > day);
}

impl Data {
    fn started(&mut self, what: &str, day: u32) {
        add_day(self.starts.entry(what.into()).or_default(), day);
        self.starts.retain(|_, d| d.iter().any(|x| x + LOOKS_BACK > day));
    }
    fn followed(&mut self, first: &str, then: &str, via: &str, day: u32) {
        let p = self.pairs.entry(format!("{first}|{then}")).or_default();
        add_day(&mut p.days, day);
        p.via = via.into();
        // what happened once, long ago, makes room; what the user decided stays
        self.pairs.retain(|_, p| p.always || p.never || p.days.iter().any(|x| x + LOOKS_BACK > day));
        while self.pairs.len() > MAX_PAIRS {
            let Some(k) = self.pairs.iter().filter(|(_, p)| !p.always && !p.never).min_by_key(|(_, p)| (p.days.len(), p.days.last().copied())).map(|(k, _)| k.clone()) else { break };
            self.pairs.remove(&k);
        }
    }
    /// How often it followed, of the days it could have since it was first seen.
    fn share(&self, key: &str, p: &Pair) -> f32 {
        let (first, from) = (key.split('|').next().unwrap_or_default(), p.days.iter().min().copied().unwrap_or(0));
        let could = self.starts.get(first).map_or(0, |d| d.iter().filter(|x| **x >= from).count());
        p.days.len() as f32 / could.max(p.days.len()).max(1) as f32
    }
    /// What mostly follows `first`, the surest first. One song that always follows is better than "music".
    fn next(&self, first: &str, now: u64) -> Vec<(String, Pair)> {
        let mut all: Vec<(f32, String, Pair)> = self
            .pairs
            .range(format!("{first}|")..format!("{first}}}"))
            .filter(|(_, p)| !p.never && (p.always || (now >= p.wait && p.days.len() >= SEEN_ON)))
            .map(|(k, p)| (if p.always { 2.0 } else { self.share(k, p) + if k.contains("|song:") { 0.1 } else { 0.0 } }, k.clone(), p.clone()))
            .filter(|(s, _, _)| *s >= MOST)
            .collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        all.into_iter().map(|(_, k, p)| (k, p)).collect()
    }
    fn may_ask(&self, key: &str, now: u64) -> bool {
        self.pairs.get(key).is_none_or(|p| !p.never && now >= p.wait)
    }
    /// The answer to an offer. A no waits longer each time and the third one is final.
    fn answer(&mut self, key: &str, said: &str, now: u64) {
        // what the pet asks by itself (a break, dark mode) has no days behind it, only the answers
        let p = if key.contains('|') { self.pairs.get_mut(key) } else { Some(self.pairs.entry(key.into()).or_default()) };
        let Some(p) = p else { return };
        match said {
            "yes" => p.nos = 0,
            "always" => p.always = true,
            "never" => (p.never, p.always) = (true, false),
            "ask" => (p.never, p.always, p.nos, p.wait) = (false, false, 0, 0),
            _ => {
                p.nos = p.nos.saturating_add(1);
                p.never = p.nos >= 3;
                p.wait = now + 3 * DAY_MS * p.nos as u64;
            }
        }
    }
}

fn file() -> std::path::PathBuf {
    crate::store::dir().join("routine.json")
}
static DATA: Mutex<Option<Data>> = Mutex::new(None);
/// Reads and, when `f` says that it changed something, writes.
fn with<R>(f: impl FnOnce(&mut Data) -> (bool, R)) -> R {
    let mut g = DATA.guard();
    let d = g.get_or_insert_with(|| crate::vault::read(&file()).and_then(|b| crate::store::parse(&file(), Some(b))).unwrap_or_default());
    let (changed, r) = f(d);
    if changed {
        if let Ok(b) = serde_json::to_vec(d) {
            let _ = crate::vault::write(&file(), &b);
        }
    }
    r
}

enum Seen {
    Front(isize),
    Song { name: String, app: String },
    Focus,
}
static SEEN: OnceLock<SyncSender<Seen>> = OnceLock::new();
fn tell(s: Seen) {
    if let Some(t) = SEEN.get() {
        let _ = t.try_send(s); // never waits: this comes from the keyboard hook's own thread
    }
}
pub fn front(h: windows::Win32::Foundation::HWND) {
    tell(Seen::Front(h.0 as isize));
}
pub fn song(artist: &str, title: &str, app: &str) {
    if !title.trim().is_empty() {
        let name = if artist.trim().is_empty() { title.trim().into() } else { format!("{} – {}", artist.trim(), title.trim()) };
        tell(Seen::Song { name, app: app.into() });
    }
}
pub fn focus() {
    tell(Seen::Focus);
}

/// What the pet asks. `kind`: app, song, music, focus, break or dark; `after` is what the user just did.
#[derive(Serialize, Clone, Debug)]
struct Offer {
    key: String,
    kind: String,
    what: String,
    after: String,
    /// It is done without asking, as the user wished.
    sure: bool,
}
fn offer_of(key: &str, sure: bool) -> Offer {
    let (after, then) = key.split_once('|').unwrap_or(("", key));
    let (kind, what) = then.split_once(':').unwrap_or((then, ""));
    Offer { key: key.into(), kind: kind.into(), what: what.into(), after: after.trim_start_matches("app:").into(), sure }
}

fn clean(s: &str) -> String {
    s.replace(['|', '{', '}'], " ").chars().take(120).collect::<String>().trim().to_string()
}

fn undisturbed() -> bool {
    !crate::settings::stored().pet_off && crate::settings::stored().pet_home != "notch" && !crate::notch::fills_a_screen(false) && crate::system::focus_until().is_none()
}

/// What is there to do and is not running already.
fn worth(kind: &str, what: &str) -> bool {
    match kind {
        "app" => !crate::procs::running(what),
        "song" | "music" => !crate::media::now().is_some_and(|t| t.playing),
        _ => true,
    }
}

pub fn start(app: AppHandle) {
    let (tx, rx) = sync_channel(64);
    if SEEN.set(tx).is_err() {
        return;
    }
    std::thread::spawn(move || {
        let mut last: HashMap<String, (u32, u64)> = HashMap::new(); // app → its process and when it was last in front
        let mut recent: Vec<(String, u64)> = Vec::new(); // what started lately
        let (mut asked, mut hour, mut busy_since, mut quiet_day) = (0u64, 99u32, 0u64, 0u32);
        loop {
            let got = rx.recv_timeout(Duration::from_secs(60));
            // the companion belongs to Luna: without it nothing is learned and nothing is offered
            if with(|d| (false, d.off)) || !crate::luna::has() {
                continue;
            }
            let now = crate::notes::now();
            let local = wall(now);
            recent.retain(|(_, at)| now.saturating_sub(*at) < AFTER_MS);
            let mut began: Option<String> = None;
            let mut then: Option<(String, String)> = None;
            match got {
                Ok(Seen::Front(h)) => {
                    let hwnd = windows::Win32::Foundation::HWND(h as *mut _);
                    let Some(exe) = crate::procs::exe_of_window(hwnd) else { continue };
                    // only what the Start menu knows can be opened again; the shell and FoolMoon itself are no apps here
                    let Some(name) = crate::tools::app_in_start(&crate::procs::app_name(&exe), &exe) else { continue };
                    let name = clean(&name);
                    let pid = crate::procs::pid_of_window(hwnd);
                    let was = last.insert(name.clone(), (pid, now));
                    if was.is_none_or(|(p, at)| p != pid && now.saturating_sub(at) > 5_000 || now.saturating_sub(at) > AGAIN_MS) {
                        began = Some(format!("app:{name}"));
                        then = Some((format!("app:{name}"), String::new()));
                    }
                }
                Ok(Seen::Song { name, app }) => then = Some((format!("song:{}", clean(&name)), app)),
                Ok(Seen::Focus) => then = Some(("focus".into(), String::new())),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return,
                Err(_) => {}
            }
            // the first minute at the PC in an hour starts that hour
            let idle = crate::pet::idle_secs();
            if idle < 60 && hour != local.1 {
                hour = local.1;
                with(|d| (true, d.started(&format!("hour:{hour}"), local.0)));
                if began.is_none() {
                    began = Some(format!("hour:{hour}"));
                }
            }
            if let Some((then, via)) = &then {
                let mut firsts: Vec<String> = recent.iter().map(|(f, _)| f.clone()).filter(|f| f != then).collect();
                if then.starts_with("app:") {
                    firsts.push(format!("hour:{}", local.1));
                }
                with(|d| {
                    for f in &firsts {
                        d.followed(f, then, via, local.0);
                        if then.starts_with("song:") {
                            d.followed(f, "music", via, local.0);
                        }
                    }
                    (!firsts.is_empty(), ())
                });
            }
            if let Some(b) = &began {
                if b.starts_with("app:") {
                    with(|d| (true, d.started(b, local.0)));
                    recent.push((b.clone(), now));
                }
            }
            if idle > 300 {
                busy_since = 0;
            } else if busy_since == 0 {
                busy_since = now;
            }
            // ask
            let mut offer = None;
            if undisturbed() {
                if let Some(b) = &began {
                    offer = with(|d| (false, d.next(b, now))).into_iter().map(|(k, p)| offer_of(&k, p.always)).find(|o| worth(&o.kind, &o.what));
                }
                if offer.is_none() && busy_since > 0 && now - busy_since > 100 * 60_000 {
                    busy_since = now;
                    offer = with(|d| (false, d.may_ask("break", now))).then(|| offer_of("break", false));
                }
                if offer.is_none() && quiet_day != local.0 && (local.1 >= 22 || local.1 < 5) && idle < 60 && !crate::system::dark_mode() {
                    quiet_day = local.0;
                    offer = with(|d| (false, d.may_ask("dark", now))).then(|| offer_of("dark", false));
                }
            }
            if let Some(o) = offer.filter(|o| o.sure || now.saturating_sub(asked) > APART_MS) {
                if !o.sure {
                    asked = now;
                }
                let _ = app.emit_to("pet", "pet-offer", o);
            }
        }
    });
}

/// The day since 1970 and the hour, as the clock on the wall has them.
fn wall(now: u64) -> (u32, u32) {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let off = {
        // the wall clock's own midnight, from its hours and the moment itself
        let into = (t.wHour as u64 * 3600 + t.wMinute as u64 * 60 + t.wSecond as u64) * 1000;
        now.saturating_sub(into) + 12 * 3_600_000
    };
    ((off / DAY_MS) as u32, t.wHour as u32)
}

/// Goes to the icon of what is to be opened, hops on it (the page does) and opens it.
#[tauri::command]
pub async fn routine_do(app: AppHandle, key: String, said: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let now = crate::notes::now();
        with(|d| (true, d.answer(&key, &said, now)));
        if said != "yes" && said != "always" {
            return Ok(());
        }
        let (o, via) = (offer_of(&key, false), with(|d| (false, d.pairs.get(&key).map(|p| p.via.clone()).unwrap_or_default())));
        if matches!(o.kind.as_str(), "app" | "song" | "music") {
            // the song's own player, else the browser it is opened in
            let at = if o.kind == "app" { crate::taskbar::icon_at(&o.what) } else { crate::taskbar::icon_at(via.trim_end_matches(".exe")).or_else(|| crate::taskbar::icon_at(&crate::tools::browser_name())) };
            if let Some(x) = at {
                crate::pet::walk_to(&app, x);
                for _ in 0..90 {
                    if crate::pet::arrived() {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            }
            let _ = app.emit_to("pet", "pet-act", &o.kind);
            std::thread::sleep(Duration::from_millis(1300));
        }
        match o.kind.as_str() {
            "app" => crate::tools::open_app_named(&o.what).map(|_| ()),
            // where it was heard before: Spotify only searches, so a song goes to the player the user chose
            "song" | "music" => crate::tools::run("pet", "play_music", &serde_json::json!({ "query": o.what, "app": "auto" })).map(|_| ()),
            "focus" => {
                crate::system::start_timer(&app, 25 * 60, if crate::tools::tr() { "Odak" } else { "Focus" });
                Ok(())
            }
            "break" => {
                crate::system::start_timer(&app, 5 * 60, if crate::tools::tr() { "Mola" } else { "Break" });
                Ok(())
            }
            "dark" => crate::system::set_dark_mode(true),
            _ => Err("no such offer".into()),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
pub struct Learned {
    on: bool,
    list: Vec<Habit>,
}
#[derive(Serialize)]
struct Habit {
    key: String,
    kind: String,
    what: String,
    after: String,
    days: usize,
    state: &'static str,
}
#[tauri::command]
pub fn routine_list() -> Learned {
    with(|d| {
        let mut list: Vec<Habit> = d
            .pairs
            .iter()
            .filter(|(k, p)| p.always || p.never || (p.days.len() >= SEEN_ON && d.share(k, p) >= MOST))
            .map(|(k, p)| {
                let o = offer_of(k, false);
                Habit { key: o.key, kind: o.kind, what: o.what, after: o.after, days: p.days.len(), state: if p.never { "never" } else if p.always { "always" } else { "ask" } }
            })
            .collect();
        list.sort_by_key(|h| std::cmp::Reverse(h.days));
        (false, Learned { on: !d.off, list })
    })
}
/// `key` empty: `state` "on", "off" or "wipe" for all of it. Otherwise what becomes of one habit.
#[tauri::command]
pub fn routine_set(key: String, state: String) {
    with(|d| {
        match (key.as_str(), state.as_str()) {
            ("", "wipe") => *d = Data { off: d.off, ..Default::default() },
            ("", s) => d.off = s == "off",
            (k, "forget") => drop(d.pairs.remove(k)),
            (k, s) => d.answer(k, s, 0),
        }
        (true, ())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn learned(days: u32, of: u32) -> Data {
        let mut d = Data::default();
        for day in 100..100 + of {
            d.started("app:Notes", day);
            if day < 100 + days {
                d.followed("app:Notes", "song:A – B", "Spotify.exe", day);
                d.followed("app:Notes", "music", "Spotify.exe", day);
            }
        }
        d
    }

    #[test]
    fn offers_what_mostly_follows_and_nothing_seen_by_chance() {
        assert!(learned(2, 2).next("app:Notes", 0).is_empty(), "two days are chance");
        let d = learned(4, 5);
        let n = d.next("app:Notes", 0);
        assert_eq!(n[0].0, "app:Notes|song:A – B");
        assert_eq!(n[0].1.via, "Spotify.exe");
        assert!(learned(3, 9).next("app:Notes", 0).is_empty(), "once in three times is no habit");
        assert!(d.next("app:Note", 0).is_empty() && d.next("app:Notes 2", 0).is_empty());
        // the same day again adds nothing
        let mut twice = Data::default();
        for _ in 0..9 {
            twice.started("hour:9", 5);
            twice.followed("hour:9", "app:X", "", 5);
        }
        assert!(twice.next("hour:9", 0).is_empty());
    }

    #[test]
    fn a_no_is_heard() {
        let (mut d, k) = (learned(5, 5), "app:Notes|song:A – B");
        d.pairs.remove("app:Notes|music");
        d.answer(k, "no", 1000);
        assert!(d.next("app:Notes", 2000).is_empty());
        assert_eq!(d.next("app:Notes", 1000 + 3 * DAY_MS).len(), 1);
        d.answer(k, "no", 0);
        d.answer(k, "no", 0);
        assert!(d.next("app:Notes", u64::MAX).is_empty(), "the third no is final");
        d.answer(k, "ask", 0);
        assert_eq!(d.next("app:Notes", 0).len(), 1);
        d.answer(k, "always", 0);
        assert!(d.next("app:Notes", 0)[0].1.always);
        d.answer(k, "never", 0);
        assert!(d.next("app:Notes", 0).is_empty());
    }

    #[test]
    fn old_days_fade() {
        let mut d = learned(5, 5);
        d.started("app:Notes", 200);
        d.followed("app:Notes", "app:Z", "", 200);
        assert_eq!(d.pairs.len(), 1);
        assert_eq!(d.starts["app:Notes"], vec![200]);
    }
}

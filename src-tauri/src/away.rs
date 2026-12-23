//! While nobody is at the PC: calls missed, messages, tasks MoonAgent finished, timers that rang and downloads that came. Told
//! in one card of the notch when somebody is back. Kept in memory alone; MoonAgent does not see it.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter};
use windows::Win32::System::SystemInformation::GetTickCount;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};

use crate::Lock as _;

/// Nobody touched the PC for this long: they were away. (A film in full screen is somebody there.)
const AWAY_MS: u64 = 10 * 60_000;
/// What is kept until somebody is back; the oldest goes first.
const KEEP: usize = 200;
/// Lines on the card.
const LINES: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Call,
    Message,
    Agent,
    Timer,
    Download,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Thing {
    pub kind: Kind,
    /// When it happened, the last time if it happened more than once.
    pub at: u64,
    /// How often: messages of one person, calls of one friend, downloads.
    pub n: u32,
    /// Who called or wrote, the timer's name, the request, the file's name.
    pub who: String,
    pub app: String,
    /// The last message; the names of the files.
    pub text: String,
    /// The MoonCall conversation, to open it.
    pub conv: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Digest {
    pub since: u64,
    pub until: u64,
    pub things: Vec<Thing>,
    /// Lines that had no room.
    pub more: usize,
}

static SEEN: Mutex<Vec<Thing>> = Mutex::new(Vec::new());
static LAST: Mutex<Option<Digest>> = Mutex::new(None);
/// When somebody last touched the PC, as far as it was looked.
static HERE: AtomicU64 = AtomicU64::new(0);

pub fn note(kind: Kind, who: &str, app: &str, text: &str, conv: Option<String>) {
    crate::afar::news(kind, who, app, text);
    let short = |s: &str, n: usize| s.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(n).collect::<String>();
    let mut l = SEEN.guard();
    l.push(Thing { kind, at: crate::notes::now(), n: 1, who: short(who, 80), app: app.into(), text: short(text, 200), conv });
    let over = l.len().saturating_sub(KEEP);
    l.drain(..over);
}

/// What happened between two moments: people first, one line each, the newest on top. Pure.
fn digest(seen: &[Thing], since: u64, until: u64) -> Option<Digest> {
    let mut things: Vec<Thing> = Vec::new();
    for t in seen.iter().filter(|t| t.at >= since && t.at <= until) {
        let same = |x: &&mut Thing| x.kind == t.kind && (t.kind == Kind::Download || (matches!(t.kind, Kind::Call | Kind::Message) && x.who == t.who && x.app == t.app));
        match things.iter_mut().find(same) {
            Some(x) => {
                x.n += 1;
                x.at = t.at;
                if t.kind == Kind::Download {
                    x.text = if x.n == 2 { format!("{}, {}", t.who, x.who) } else { format!("{}, {}", t.who, x.text) };
                } else {
                    x.text = t.text.clone();
                }
            }
            None => things.push(t.clone()),
        }
    }
    if things.is_empty() {
        return None;
    }
    things.sort_by(|a, b| a.kind.cmp(&b.kind).then(b.at.cmp(&a.at)));
    let more = things.len().saturating_sub(LINES);
    things.truncate(LINES);
    Some(Digest { since, until, things, more })
}

/// Somebody is back: the last touch jumped forward by more than `AWAY_MS`. Gives the time they were away. Pure.
fn back(before: u64, touched: u64) -> Option<(u64, u64)> {
    (before > 0 && touched >= before + AWAY_MS).then_some((before, touched))
}

pub(crate) fn idle_ms() -> u64 {
    unsafe {
        let mut li = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if GetLastInputInfo(&mut li).as_bool() { GetTickCount().wrapping_sub(li.dwTime) as u64 } else { 0 }
    }
}

/// Looks whether somebody came back; every second or two, from the notch's own thread.
pub fn look(app: &AppHandle, full_screen: bool) {
    let now = crate::notes::now();
    crate::afar::tick(now);
    let touched = if full_screen { now } else { now.saturating_sub(idle_ms()) };
    // (the two clocks drift by a few milliseconds: an older moment is the same touch)
    let before = HERE.fetch_max(touched, Ordering::Relaxed);
    let Some((since, until)) = back(before, touched) else { return };
    let mut seen = SEEN.guard();
    let d = digest(&seen, since, now.max(until));
    seen.clear();
    drop(seen);
    if let Some(d) = d {
        *LAST.guard() = Some(d.clone());
        let _ = app.emit_to("notch", "away", &d);
    }
}

/// MoonAgent finished what it was asked, or could not (the notch knows when).
#[tauri::command]
pub fn away_agent(text: String, answer: String, failed: bool) {
    if !failed {
        note(Kind::Agent, &text, "MoonAgent", "", None);
    }
    crate::afar::answered(&text, &answer, failed);
}

/// The last card again. False when there was none since FoolMoon started.
#[tauri::command]
pub fn away_again(app: AppHandle) -> bool {
    let d = LAST.guard().clone();
    d.is_some_and(|d| app.emit_to("notch", "away", &d).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(kind: Kind, at: u64, who: &str, text: &str) -> Thing {
        Thing { kind, at, n: 1, who: who.into(), app: "WhatsApp".into(), text: text.into(), conv: None }
    }

    #[test]
    fn somebody_is_back_after_ten_minutes_without_a_touch() {
        assert_eq!(back(0, 5_000_000), None, "the first look knows nothing");
        assert_eq!(back(1_000_000, 1_000_000 + AWAY_MS - 1), None);
        assert_eq!(back(1_000_000, 1_000_000 + AWAY_MS), Some((1_000_000, 1_000_000 + AWAY_MS)));
    }

    #[test]
    fn people_come_first_and_each_has_one_line() {
        let seen = [
            t(Kind::Download, 10, "a.zip", ""),
            t(Kind::Message, 20, "Deniz", "Selam"),
            t(Kind::Timer, 25, "çay", ""),
            t(Kind::Message, 30, "Elif", "Geldim"),
            t(Kind::Message, 40, "Deniz", "Neredesin?"),
            t(Kind::Download, 50, "b.pdf", ""),
            t(Kind::Call, 60, "Can", ""),
        ];
        let d = digest(&seen, 5, 100).unwrap();
        let got: Vec<_> = d.things.iter().map(|x| (x.kind, x.who.as_str(), x.n, x.text.as_str())).collect();
        assert_eq!(
            got,
            [
                (Kind::Call, "Can", 1, ""),
                (Kind::Message, "Deniz", 2, "Neredesin?"),
                (Kind::Message, "Elif", 1, "Geldim"),
                (Kind::Timer, "çay", 1, ""),
                (Kind::Download, "a.zip", 2, "b.pdf, a.zip"),
            ]
        );
        assert_eq!(d.more, 0);
    }

    #[test]
    fn only_that_time_counts_and_nothing_makes_no_card() {
        let seen = [t(Kind::Message, 10, "Deniz", "Selam")];
        assert_eq!(digest(&seen, 11, 100), None);
        assert_eq!(digest(&[], 0, 100), None);
    }

    #[test]
    fn a_long_list_says_how_many_lines_it_left_out() {
        let seen: Vec<_> = (0..9).map(|i| t(Kind::Message, i, &format!("kişi {i}"), "x")).collect();
        let d = digest(&seen, 0, 100).unwrap();
        assert_eq!((d.things.len(), d.more), (LINES, 3));
        assert_eq!(d.things[0].who, "kişi 8");
    }
}

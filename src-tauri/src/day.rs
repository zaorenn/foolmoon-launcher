//! The day as the family saw it (Ay Saati): minutes spent in focus, what MoonGet finished, the notes taken, and which programs
//! kept the processor busy. Kept on this PC only (`day.json` in FoolMoon's own folder), for today only: a new day starts empty.
//! The notch shows it in its Focus panel, the launcher answers "bugün" / "today" with it.

use serde::{Deserialize, Serialize};
use std::sync::Mutex;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    /// The local date, "2026-12-18".
    pub date: String,
    pub focus_min: u32,
    /// Names of the files MoonGet finished, the last first (at most 20 kept).
    pub downloads: Vec<String>,
    pub notes: u32,
    /// Program and how often MoonTask said it was busy, the busiest first.
    pub busy: Vec<(String, u32)>,
}

static DAY: Mutex<Option<Day>> = Mutex::new(None);
static APP: std::sync::OnceLock<tauri::AppHandle> = std::sync::OnceLock::new();

pub fn init(app: tauri::AppHandle) {
    let _ = APP.set(app);
}

fn file() -> std::path::PathBuf {
    crate::store::dir().join("day.json")
}

#[cfg(windows)]
pub fn today() -> String {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}
#[cfg(not(windows))]
pub fn today() -> String {
    String::new()
}

/// What is kept, as of `date`: another day's is dropped. Pure.
pub fn as_of(kept: Option<Day>, date: &str) -> Day {
    match kept {
        Some(d) if d.date == date => d,
        _ => Day { date: date.to_string(), ..Day::default() },
    }
}

/// Changes today's record and saves it; tells the notch.
fn change(f: impl FnOnce(&mut Day)) {
    let date = today();
    let Ok(mut held) = DAY.lock() else { return };
    let mut d = as_of(held.take().or_else(|| crate::store::read(&file())), &date);
    f(&mut d);
    let _ = crate::store::write(&file(), &serde_json::to_vec(&d).unwrap_or_default());
    if let Some(app) = APP.get() {
        use tauri::Emitter;
        let _ = app.emit_to("notch", "day", &d);
    }
    *held = Some(d);
}

pub fn focused(minutes: u32) {
    crate::trophies::did("focus", minutes);
    change(|d| d.focus_min += minutes);
}

/// MoonGet finished a file: `at` tells one finish from another of the same name, each counted once.
pub fn downloaded(name: &str, at: u64) {
    static LAST: Mutex<(String, u64)> = Mutex::new((String::new(), 0));
    if let Ok(mut last) = LAST.lock() {
        if last.0 == name && last.1 == at {
            return;
        }
        *last = (name.to_string(), at);
    }
    let name = name.trim().to_string();
    if name.is_empty() {
        return;
    }
    crate::away::note(crate::away::Kind::Download, &name, "MoonGet", "", None);
    change(|d| {
        d.downloads.insert(0, name);
        d.downloads.truncate(20);
    });
}

pub fn noted() {
    change(|d| d.notes += 1);
}

/// MoonTask told of a busy program: counted once for each time it is told of (`pid`), not on every change of the file.
pub fn busy(name: &str, pid: u64) {
    static LAST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    if LAST.swap(pid, std::sync::atomic::Ordering::Relaxed) == pid {
        return;
    }
    let name = name.trim_end_matches(".exe").to_string();
    change(|d| count(&mut d.busy, &name));
}

/// One more for `name`, the list kept busiest first and at most 5 long. Pure.
pub fn count(list: &mut Vec<(String, u32)>, name: &str) {
    match list.iter_mut().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
        Some((_, c)) => *c += 1,
        None => list.push((name.to_string(), 1)),
    }
    list.sort_by_key(|e| std::cmp::Reverse(e.1));
    list.truncate(5);
}

#[tauri::command]
pub fn day_today() -> Day {
    let date = today();
    let mut held = DAY.lock().unwrap_or_else(|e| e.into_inner());
    let d = as_of(held.take().or_else(|| crate::store::read(&file())), &date);
    *held = Some(d.clone());
    d
}

/// The day in one or two sentences, for the launcher and for speaking. Pure.
pub fn told(d: &Day, tr: bool) -> String {
    let mut parts = Vec::new();
    if d.focus_min > 0 {
        let (h, m) = (d.focus_min / 60, d.focus_min % 60);
        parts.push(match (tr, h) {
            (true, 0) => format!("{m} dk odak"),
            (true, _) => format!("{h} sa {m} dk odak"),
            (false, 0) => format!("{m} min of focus"),
            (false, _) => format!("{h} h {m} min of focus"),
        });
    }
    if !d.downloads.is_empty() {
        parts.push(if tr { format!("{} indirme", d.downloads.len()) } else { format!("{} downloads", d.downloads.len()) });
    }
    if d.notes > 0 {
        parts.push(if tr { format!("{} not", d.notes) } else { format!("{} notes", d.notes) });
    }
    let mut s = if parts.is_empty() {
        (if tr { "Bugün henüz bir şey yok." } else { "Nothing yet today." }).to_string()
    } else {
        format!("{}{}.", if tr { "Bugün: " } else { "Today: " }, parts.join(", "))
    };
    if let Some((name, _)) = d.busy.first() {
        s.push_str(&if tr { format!(" En çok işlemci yiyen: {name}.") } else { format!(" Busiest program: {name}.") });
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_day_starts_empty_and_today_is_kept() {
        let kept = Day { date: "2026-12-17".into(), focus_min: 50, ..Day::default() };
        assert_eq!(as_of(Some(kept.clone()), "2026-12-18"), Day { date: "2026-12-18".into(), ..Day::default() });
        assert_eq!(as_of(Some(kept.clone()), "2026-12-17").focus_min, 50);
        assert_eq!(as_of(None, "2026-12-18").date, "2026-12-18");
    }

    #[test]
    fn the_busiest_come_first_and_only_five_stay() {
        let mut l = Vec::new();
        for n in ["a", "b", "b", "c", "d", "e", "f", "B"] {
            count(&mut l, n);
        }
        assert_eq!(l[0], ("b".to_string(), 3));
        assert_eq!(l.len(), 5);
    }

    #[test]
    fn the_day_in_words() {
        let d = Day { date: "x".into(), focus_min: 75, downloads: vec!["a.iso".into()], notes: 2, busy: vec![("chrome".into(), 3)] };
        assert_eq!(told(&d, true), "Bugün: 1 sa 15 dk odak, 1 indirme, 2 not. En çok işlemci yiyen: chrome.");
        assert_eq!(told(&Day::default(), false), "Nothing yet today.");
    }
}

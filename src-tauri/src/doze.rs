//! While the notch has stepped aside for an app, a game or a film there is nothing of it to see, and its page still costs about 50 MB,
//! with the browser behind it about 120. So the page goes after a while, and comes back in a third of a second: for the pointer at the
//! screen's edge, for the desktop, and for everything that has something to say. What was said meanwhile is kept and said to it again.

use crate::Lock;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, EventId, Listener, Manager};
use windows::Win32::Foundation::RECT;

/// What the page listens to and is brought back for, when it says something (`worth`).
const WAKES: &[&str] = &[
    "acp-permission", "acp-permission-done", "acp-status", "acp-update", "afar-allow", "agent-ask", "away", "call", "call-desk", "cloud-prefs", "dict-state", "downloads", "film",
    "fm-pref", "live-state", "luna-model-new", "meet", "meet-failed", "message", "moon-intro", "moon-recipe", "moon-undo", "notch-carry", "notch-grip", "notch-keys", "notch-peek", "perm-said", "pet-near", "remake",
    "scene-look", "settings-changed", "shot", "talk-start", "timer-done", "update-available", "wait-due",
];
/// What it listens to and asks for anew when it comes back, or what means nothing to a notch that does not show.
const WAITS: &[&str] = &[
    "agents-changed", "barge-in", "call-talks", "chats-changed", "day", "dict-did", "dict-level", "dict-text", "flow", "fm-tour", "focus-kind", "friends", "game", "hog", "inbox", "liquid", "loads", "luna",
    "luna-model", "lyricbox", "media", "media-caption", "media-cover", "message-gone", "notch-front", "notch-fs", "notch-hover", "notices", "phone", "power", "replay", "site", "sound-level", "space-changed",
    "talk-ask", "talk-end", "tasks", "timers", "tray-icons", "tts-end", "tts-start", "update-status", "uses", "wait-off", "waits",
];

#[derive(Default, Clone, Copy, PartialEq, Debug)]
enum Is {
    #[default]
    Awake,
    /// The page was asked whether it can go.
    Asked,
    /// Its picture lies over it and it is about to go (face.rs).
    Going,
    Asleep,
    /// It is being made again.
    Waking,
}

#[derive(Default)]
struct Doze {
    is: Is,
    ears: Vec<EventId>,
    /// What was said since it was asked.
    said: Vec<(String, String)>,
    /// What is in front when it has to be there again ("desk", "app").
    back: Vec<String>,
    /// The day's other look is put on by the page: when.
    until: Option<Instant>,
    /// What the page wants to know again.
    kept: String,
    /// Where its window was, in the screen's pixels, and its scale.
    lay: (RECT, f64),
}
static NOW: Mutex<Doze> = Mutex::new(Doze { is: Is::Awake, ears: Vec::new(), said: Vec::new(), back: Vec::new(), until: None, kept: String::new(), lay: (RECT { left: 0, top: 0, right: 0, bottom: 0 }, 1.0) });

/// More than this nobody says to it in the time it is away.
const MOST: usize = 400;
/// A page that has not answered by then hears what was kept all the same.
const PATIENCE: Duration = Duration::from_secs(5);

/// Whether it is brought back for this. Pure.
fn worth(name: &str, payload: &str) -> bool {
    if !WAKES.contains(&name) {
        return false;
    }
    match name {
        // (let go, switched off, over: nothing to show)
        "notch-carry" | "live-state" | "film" | "pet-near" | "moon-intro" | "call-desk" | "moon-recipe" | "moon-undo" => !matches!(payload, "false" | "null"),
        // a call's own news is many things; the notch has something to do with somebody ringing, the call itself and a nudge
        "call" => serde_json::from_str::<serde_json::Value>(payload).is_ok_and(|v| v["t"] == "nudge" || (v["t"] == "call" && !(v["ringing"].is_null() && v["call"].is_null()))),
        _ => true,
    }
}

/// What else changes a closed notch that can be seen: its picture would be out of date.
fn shown_worth(name: &str, payload: &str) -> bool {
    match name {
        "media" => serde_json::from_str::<serde_json::Value>(payload).is_ok_and(|v| v["playing"] == true),
        "day" | "flow" | "focus-kind" | "friends" | "hog" | "inbox" | "liquid" | "loads" | "luna" | "notices" | "power" | "replay" | "space-changed" | "timers" | "tts-start" | "uses" | "wait-off" | "waits" => true,
        _ => false,
    }
}

/// The page is asked whether it has been away for `after` with nothing going on; if so it answers with `notch_rest`.
pub fn rest(app: &AppHandle, after: Duration) {
    let Some(w) = app.get_webview_window("notch") else { return };
    let _ = APP.set(app.clone());
    {
        let mut d = NOW.guard();
        if !matches!(d.is, Is::Awake | Is::Asked) {
            return;
        }
        d.is = Is::Asked;
        d.said.clear();
        if d.ears.is_empty() {
            d.ears = WAKES
                .iter()
                .chain(WAITS)
                .map(|name| {
                    let a = app.clone();
                    app.listen_any(*name, move |e| heard(&a, name, e.payload()))
                })
                .collect();
        }
    }
    let _ = w.emit_to("notch", "notch-rest", after.as_secs());
}

fn heard(app: &AppHandle, name: &str, payload: &str) {
    let up = {
        let mut d = NOW.guard();
        let worth = worth(name, payload) || (crate::face::there() && shown_worth(name, payload));
        match d.is {
            Is::Awake => return,
            Is::Asleep if !worth => return,
            Is::Asked if !worth => return,
            _ => {}
        }
        if d.said.len() < MOST {
            d.said.push((name.to_string(), payload.to_string()));
        }
        d.is == Is::Asleep
    };
    if up {
        wake(app);
    }
}

/// The page says that it can go while the notch is seen: its picture is laid over it, and when this answers true the page hides its
/// digits, draws all ten for each place and says so (`notch_sheet`).
#[tauri::command(async)]
pub fn notch_face(app: AppHandle, back: Vec<String>, until: f64, kept: serde_json::Value, clock: crate::face::Clock) -> bool {
    let Some(w) = app.get_webview_window("notch").filter(|_| crate::face::can()) else { return false };
    let (Ok(p), Ok(s), Ok(k)) = (w.outer_position(), w.outer_size(), w.scale_factor()) else { return false };
    {
        let mut d = NOW.guard();
        if d.is != Is::Asked || !d.said.is_empty() {
            return false;
        }
        d.is = Is::Going;
        d.back = back;
        d.until = Some(Instant::now() + Duration::from_secs_f64(until.clamp(20.0, 86_400.0)));
        d.kept = kept.to_string();
        d.lay = (RECT { left: p.x, top: p.y, right: p.x + s.width as i32, bottom: p.y + s.height as i32 }, k);
    }
    if !crate::face::cover(&w, clock) {
        stay(&w);
        return false;
    }
    // (a page that says nothing more shows itself again)
    std::thread::spawn(move || {
        std::thread::sleep(PATIENCE);
        if NOW.guard().is == Is::Going {
            stay(&w);
        }
    });
    true
}
fn stay(w: &tauri::WebviewWindow) {
    NOW.guard().is = Is::Awake;
    crate::face::uncover(w);
}

#[tauri::command(async)]
pub fn notch_sheet(app: AppHandle, slots: Vec<crate::face::Slot>) -> bool {
    let Some(w) = app.get_webview_window("notch") else { return false };
    if NOW.guard().is != Is::Going {
        return false;
    }
    if !crate::face::learn(&w, &slots) {
        stay(&w);
        return false;
    }
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        crate::liquid::take(&w);
        let _ = w.destroy();
        let again = {
            let mut d = NOW.guard();
            d.is = Is::Asleep;
            d.said.iter().any(|(n, p)| worth(n, p) || shown_worth(n, p))
        };
        crate::logs::write("foolmoon", "notch: its page rests, its picture stands there");
        if again {
            wake(&a);
        }
    });
    true
}

/// The page has drawn itself: its picture can go.
#[tauri::command]
pub fn notch_drawn(app: AppHandle) {
    if let Some(w) = app.get_webview_window("notch").filter(|_| NOW.guard().is == Is::Awake && crate::face::there()) {
        crate::face::uncover(&w);
    }
}

static APP: std::sync::OnceLock<AppHandle> = std::sync::OnceLock::new();
/// Somebody pressed the picture: the page opens its input when it is there.
pub fn pressed() {
    if let Some(a) = APP.get() {
        if matches!(NOW.guard().is, Is::Asleep | Is::Waking) {
            NOW.guard().said.push(("notch-keys".into(), "null".into()));
        }
        come(a);
    }
}
/// The screens are others now: the page finds its place again.
pub fn moved() {
    if let Some(a) = APP.get() {
        come(a);
    }
}
/// The page is wanted.
pub fn come(app: &AppHandle) {
    wake(app);
}

/// The page says that it can go: what has to be in front for it to be there again, after how many seconds it is wanted whatever
/// happens, and what it wants to know again.
#[tauri::command]
pub fn notch_rest(app: AppHandle, back: Vec<String>, until: Option<f64>, kept: serde_json::Value) {
    let a = app.clone();
    let _ = app.run_on_main_thread(move || {
        let Some(w) = a.get_webview_window("notch") else { return };
        let (Ok(p), Ok(s), Ok(k)) = (w.outer_position(), w.outer_size(), w.scale_factor()) else { return };
        {
            let mut d = NOW.guard();
            // (something was said since it was asked: it has heard that itself and is at it)
            if d.is != Is::Asked || !d.said.is_empty() {
                return;
            }
            d.is = Is::Asleep;
            d.back = back;
            d.until = until.filter(|s| s.is_finite()).map(|s| Instant::now() + Duration::from_secs_f64(s.clamp(60.0, 86_400.0)));
            d.kept = kept.to_string();
            d.lay = (RECT { left: p.x, top: p.y, right: p.x + s.width as i32, bottom: p.y + s.height as i32 }, k);
        }
        crate::liquid::take(&w);
        let _ = w.destroy();
        crate::logs::write("foolmoon", "notch: its page rests");
    });
}

/// Where the notch's window was, while its page rests or is on its way.
pub fn lay() -> Option<(RECT, f64)> {
    let d = NOW.guard();
    matches!(d.is, Is::Asleep | Is::Waking).then_some(d.lay)
}

/// What is in front now, told by the notch's own loop. `again`: it was there at the look before too (Alt+Tab is soon over).
pub fn front(app: &AppHandle, kind: &str, again: bool) {
    let up = {
        let d = NOW.guard();
        // its picture steps aside and comes back without the page
        if d.is == Is::Asleep && crate::face::there() && kind != "site" {
            let on = d.back.iter().any(|b| b == kind);
            if !on || again {
                crate::face::show(on);
            }
            d.until.is_some_and(|t| Instant::now() >= t)
        } else {
            d.is == Is::Asleep && ((again && d.back.iter().any(|b| b == kind)) || d.until.is_some_and(|t| Instant::now() >= t))
        }
    };
    if up {
        wake(app);
    }
}

fn wake(app: &AppHandle) {
    {
        let mut d = NOW.guard();
        if d.is != Is::Asleep {
            return;
        }
        d.is = Is::Waking;
    }
    let (a, t) = (app.clone(), Instant::now());
    // (never from a command or an event itself: a window is made by the main thread, which may be waiting for them)
    std::thread::spawn(move || {
        let b = a.clone();
        let _ = a.run_on_main_thread(move || make(&b));
        while NOW.guard().is == Is::Waking {
            if t.elapsed() > PATIENCE {
                crate::logs::write("foolmoon", "notch: its page says nothing");
                tell(&a);
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        crate::logs::write("foolmoon", &format!("notch: its page is back after {} ms", t.elapsed().as_millis()));
    });
}

fn make(app: &AppHandle) {
    let kept = NOW.guard().kept.clone();
    let made = app.config().app.windows.iter().find(|w| w.label == "notch").ok_or("no notch in the configuration".to_string()).and_then(|c| {
        tauri::WebviewWindowBuilder::from_config(app, c).and_then(|b| b.initialization_script(format!("window.__kept={kept};")).build()).map_err(|e| e.to_string())
    });
    match made {
        Ok(w) => {
            crate::dress_notch(&w);
            crate::face::hide_behind(&w);
        }
        Err(e) => {
            crate::logs::write("foolmoon", &format!("the notch's window could not be made: {e}"));
            // the next thing said tries again
            NOW.guard().is = Is::Asleep;
        }
    }
}

/// The page listens.
#[tauri::command]
pub fn notch_ready(app: AppHandle) {
    tell(&app);
}

/// Says to it what was said while it was away. Once only.
fn tell(app: &AppHandle) {
    let (ears, said) = {
        let mut d = NOW.guard();
        if d.is != Is::Waking {
            return;
        }
        d.is = Is::Awake;
        if let Some(w) = app.get_webview_window("notch") {
            crate::face::leave_after(w, Duration::from_millis(1500));
        }
        (std::mem::take(&mut d.ears), std::mem::take(&mut d.said))
    };
    for id in ears {
        app.unlisten(id);
    }
    let fs = crate::notch::fullscreen_in_front();
    let _ = app.emit_to("notch", "notch-fs", fs);
    let _ = app.emit_to("notch", "game", fs);
    let notch = app.get_webview_window("notch").and_then(|w| w.hwnd().ok()).map(|h| windows::Win32::Foundation::HWND(h.0)).unwrap_or_default();
    if let Some(k) = crate::notch::front_seen(notch, None) {
        let _ = app.emit_to("notch", "notch-front", k);
    }
    for (name, payload) in said {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&payload) {
            let _ = app.emit_to("notch", &name, v);
        }
    }
}

/// `FOOLMOON_STAGE=doze`: sends the page to rest and wakes it a few times.
#[cfg(debug_assertions)]
pub fn time_it(app: &AppHandle) {
    let a = app.clone();
    // FM_LOOKS: a file with a look in each line; each is put on and its picture tried
    if let Some(looks) = std::env::var_os("FM_LOOKS").and_then(|f| std::fs::read_to_string(f).ok()) {
        std::thread::spawn(move || {
            for (i, l) in looks.lines().enumerate() {
                std::thread::sleep(Duration::from_secs(3));
                if let Some(w) = a.get_webview_window("notch") {
                    let _ = w.eval(format!("localStorage.setItem('fm.look',JSON.stringify({{...JSON.parse(localStorage.getItem('fm.look0')||(localStorage.setItem('fm.look0',localStorage.getItem('fm.look')||'{{}}'),localStorage.getItem('fm.look0'))),...{l}}}));location.reload()"));
                }
                std::thread::sleep(Duration::from_secs(4));
                std::env::set_var("FM_FACE_N", i.to_string());
                rest(&a, Duration::ZERO);
                std::thread::sleep(Duration::from_millis(1500));
                crate::logs::write("foolmoon", &format!("look {i}: {}", if crate::face::there() { "its picture stands there" } else { "its page stays" }));
                crate::face::again();
                come(&a);
            }
        });
        return;
    }
    std::thread::spawn(move || {
        for _ in 0..4 {
            std::thread::sleep(Duration::from_secs(8));
            rest(&a, Duration::ZERO);
            std::thread::sleep(Duration::from_secs(6));
            let _ = a.emit("talk-start", ());
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_wakes_for_what_it_has_to_show_and_for_nothing_else() {
        for (name, payload) in [("message", "{}"), ("timer-done", "{}"), ("notch-keys", "null"), ("notch-carry", "true"), ("call", r#"{"t":"nudge"}"#), ("call", r#"{"t":"call","ringing":{"id":1},"call":null}"#)] {
            assert!(worth(name, payload), "{name}");
        }
        for (name, payload) in [("media", "{}"), ("notch-fs", "true"), ("notch-carry", "false"), ("film", "false"), ("call", r#"{"t":"typing"}"#), ("call", r#"{"t":"call","ringing":null,"call":null}"#), ("somebody-elses", "1")] {
            assert!(!worth(name, payload), "{name}");
        }
    }

    /// Whatever the page listens to is in one of the two lists: something new would not reach a notch that rests.
    #[test]
    fn nothing_the_notch_listens_to_is_forgotten() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src");
        let mut names = std::collections::BTreeSet::new();
        for dir in ["notch", "ui"] {
            for f in std::fs::read_dir(root.join(dir)).unwrap().flatten() {
                let Ok(text) = std::fs::read_to_string(f.path()) else { continue };
                for start in ["on(", "on<", "listen(", "listen<"] {
                    for (at, _) in text.match_indices(start) {
                        // a word of its own, then its type, then the name
                        if text[..at].chars().next_back().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '.') {
                            continue;
                        }
                        let line = text[at..].lines().next().unwrap_or("");
                        let Some((_, rest)) = line.split_once("('") else { continue };
                        if line.find("('").is_some_and(|q| line[..q].contains(" => ")) {
                            continue;
                        }
                        names.extend(rest.split_once('\'').map(|(n, _)| n.to_string()));
                    }
                }
            }
        }
        names.retain(|n| !n.is_empty() && n != "notch-rest");
        assert!(names.len() > 50, "{names:?}");
        let gone: Vec<_> = names.iter().filter(|n| !WAKES.contains(&n.as_str()) && !WAITS.contains(&n.as_str())).collect();
        assert!(gone.is_empty(), "{gone:?}");
        assert!(WAKES.iter().all(|n| !WAITS.contains(n)));
    }
}

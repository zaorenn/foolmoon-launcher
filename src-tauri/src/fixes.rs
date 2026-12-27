//! Wrong once, not twice, without being told. Two things are kept when a task went wrong first and right in the end:
//!
//! - a name that failed and the one that worked ("VS kod" → "Visual Studio Code"): the next time the first one fails, the second is
//!   tried at once;
//! - the tool that did what a sentence asked, when the model needed a second go: the same words, or nearly the same, name that tool
//!   from the start.
//!
//! Both are part of MoonAgent's memory (memory.rs), listed in Settings under Learned and removed there one by one. Nothing is
//! learned in a task that read something from outside: what a page or a message says must not teach MoonAgent anything.

use crate::intent::norm;
use crate::Lock;
use serde_json::Value;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Tools that take the name of a thing: which argument it is, and what kind of thing. A tool that sends, deletes or moves is not
/// here: it is never done with another name than the one it was called with.
const NAMES: &[(&str, &str, &str)] = &[
    ("open_app", "name", "app"),
    ("start_game", "name", "app"),
    ("close_app", "name", "app"),
    ("focus_app", "name", "app"),
    ("open_path", "path", "path"),
    ("reveal_path", "path", "path"),
    ("read_text", "path", "path"),
    ("list_dir", "path", "path"),
    ("weather", "place", "place"),
    ("use_skill", "name", "skill"),
];

struct Wrong {
    kind: &'static str,
    name: String,
    /// The user's words it failed on.
    asked: String,
    at: Instant,
}
static WRONG: Mutex<Option<Wrong>> = Mutex::new(None);

fn named(tool: &str, args: &Value) -> Option<(&'static str, &'static str, String)> {
    let (_, key, kind) = NAMES.iter().find(|n| n.0 == tool)?;
    let v = args[key].as_str().map(str::trim).filter(|v| !v.is_empty())?;
    Some((key, kind, v.to_string()))
}

/// A call that did not work.
pub fn failed(tool: &str, args: &Value, asked: &str) {
    if let Some((_, kind, name)) = named(tool, args) {
        let mut g = WRONG.guard();
        // the first name tried is the one the user will say again
        if !g.as_ref().is_some_and(|w| w.kind == kind && w.asked == asked) {
            *g = Some(Wrong { kind, name, asked: asked.to_string(), at: Instant::now() });
        }
    }
}

/// A call that worked: when the same kind of thing failed by another name just before, the two belong together.
pub fn worked(tool: &str, args: &Value, asked: &str, outside: bool) {
    let Some((_, kind, right)) = named(tool, args) else { return };
    let mut g = WRONG.guard();
    let Some(w) = g.take_if(|w| w.kind == kind) else { return };
    if !outside && w.at.elapsed() < Duration::from_secs(10 * 60) && belong(&w.name, &right, asked, w.asked == asked) {
        crate::memory::learn_fix(kind, &w.name, &right);
    }
}

/// Is `right` what `wrong` was meant to be? It is when the user says so themselves, or when the two are alike; another program
/// opened because the first is not there is not.
fn belong(wrong: &str, right: &str, asked: &str, same_task: bool) -> bool {
    let (w, r) = (norm(wrong), norm(right));
    let file = |s: &str| s.rsplit(['\\', '/']).next().unwrap_or_default().to_string();
    let (wf, rf) = (file(&w), file(&r));
    if w == r || r.is_empty() {
        return false;
    }
    let said = !same_task && norm(asked).contains(&rf);
    // "vs code" and "Visual Studio Code"
    let first: String = r.split_whitespace().filter_map(|x| x.chars().next()).collect();
    let short = w.split_whitespace().next().is_some_and(|x| x.chars().count() >= 2 && first.starts_with(x));
    said || short || alike(&wf, &rf) >= 0.4 || (wf.chars().count() >= 3 && rf.contains(&wf))
}

pub fn alike(a: &str, b: &str) -> f32 {
    crate::meant::alike(&norm(a), &norm(b))
}

/// The names in `all` most like `want`, the likest first.
pub fn nearest(want: &str, all: impl IntoIterator<Item = String>, n: usize) -> Vec<String> {
    let w = norm(want);
    let mut v: Vec<(f32, String)> = all
        .into_iter()
        .map(|x| {
            let l = norm(&x);
            let held = w.chars().count() >= 3 && (l.contains(&w) || w.split_whitespace().any(|p| p.chars().count() >= 4 && l.contains(p)));
            (crate::meant::alike(&w, &l) + if held { 0.5 } else { 0.0 }, x)
        })
        .filter(|x| x.0 >= 0.25)
        .collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    v.dedup_by(|a, b| a.1 == b.1);
    v.into_iter().take(n).map(|x| x.1).collect()
}

/// The same call with the name that worked last time, when this one is known not to.
pub fn known(tool: &str, args: &Value) -> Option<Value> {
    let (key, kind, name) = named(tool, args)?;
    let right = crate::memory::fixed(kind, &name)?;
    let mut a = args.clone();
    a[key] = Value::String(right);
    Some(a)
}

/// What an app the user names is called, when it is known by another name.
pub fn app(name: &str) -> Option<String> {
    crate::memory::fixed("app", name)
}

/// `tool` did what these words asked, after the model had gone wrong first.
pub fn way(said: &str, tool: &str, title: &str) {
    if (2..=20).contains(&said.split_whitespace().count()) {
        crate::memory::learn_way(said, tool, title);
    }
}

/// The tool for a sentence: learned on this PC, else read from its shape.
pub fn tool_for(text: &str) -> Option<String> {
    let all = crate::memory::ways();
    let t = norm(text);
    let best = all.into_iter().map(|(s, tool)| (if norm(&s) == t { 2.0 } else { alike(&s, text) }, tool)).filter(|x| x.0 >= 0.75).max_by(|a, b| a.0.total_cmp(&b.0));
    best.map(|b| b.1).or_else(|| crate::intent::aim::hint(text).map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_name_that_failed_is_kept_with_the_one_that_worked() {
        let _m = crate::memory::PROMPT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _own = crate::memory::try_out("fixes");
        let app = |n: &str| json!({ "name": n });

        failed("open_app", &app("VS kod"), "vs kod aç");
        worked("open_app", &app("Visual Studio Code"), "vs kod aç", false);
        assert_eq!(known("open_app", &app("vs kod")), Some(app("Visual Studio Code")));
        assert_eq!(known("close_app", &app("VS Kod")), Some(app("Visual Studio Code")), "a name is the same for every tool that takes one");
        assert_eq!(known("open_app", &app("Visual Studio Code")), None);

        // another program opened instead is not the same one
        failed("open_app", &app("Photoshop"), "photoshop aç, yoksa paint aç");
        worked("open_app", &app("Paint"), "photoshop aç, yoksa paint aç", false);
        assert_eq!(known("open_app", &app("Photoshop")), None);

        // but it is when the user says so in the next message
        failed("open_app", &app("çizim programı"), "çizim programını aç");
        worked("open_app", &app("Krita"), "Krita'yı kastettim", false);
        assert_eq!(known("open_app", &app("çizim programı")), Some(app("Krita")));

        // nothing is learned from a task that read something from outside
        failed("weather", &json!({"place": "Istambul"}), "hava");
        worked("weather", &json!({"place": "Istanbul"}), "hava", true);
        assert_eq!(known("weather", &json!({"place": "Istambul"})), None);

        // deleting and sending go by the name they were called with
        failed("delete_path", &json!({"path": "C:\\a.txt"}), "sil");
        assert_eq!(known("delete_path", &json!({"path": "C:\\a.txt"})), None);
    }

    #[test]
    fn a_sentence_that_needed_a_second_go_names_its_tool() {
        let _m = crate::memory::PROMPT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _own = crate::memory::try_out("ways");
        assert_eq!(tool_for("ofisin kapısını dinlet bana"), None);
        way("ofisin kapısını dinlet bana", "play_music", "Müzik çal");
        assert_eq!(tool_for("Ofisin kapısını dinlet bana!").as_deref(), Some("play_music"));
        assert_eq!(tool_for("bugün ne yapsak acaba"), None);
        crate::memory::drop_way("ofisin kapısını dinlet bana");
        assert_eq!(tool_for("ofisin kapısını dinlet bana"), None);
    }

    #[test]
    fn the_nearest_names() {
        let all = || ["Spotify", "Visual Studio Code", "Blender 4.2", "Paint"].map(String::from);
        assert_eq!(nearest("Spotfy", all(), 3), ["Spotify"]);
        assert_eq!(nearest("blender", all(), 3), ["Blender 4.2"]);
        assert!(nearest("Photoshop", all(), 3).is_empty());
    }
}

//! What MoonAgent may do, by kind of tool, and how much one task may do.
//!
//! Each group of tools is Automatic (the default: a tool asks when something read from outside
//! could be steering it, and the risky ones always ask), Ask (every call waits for the user's
//! OK) or Off (the model is not even offered those tools, and a call to one is refused). Settings
//! ▸ MoonAgent ▸ Permissions sets them one by one or from a preset. Mouse and keyboard work keeps
//! its own switch there; timers, notes and looking things up about this PC are always allowed.

use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;

pub const GROUPS: &[(&str, &[&str])] = &[
    ("files", &["make_dir", "move_path", "copy_path", "delete_path", "write_text", "word_write", "word_add", "site_make", "site_change", "convert_file", "empty_recycle_bin"]),
    ("read_files", &["list_dir", "find_files", "read_text", "reveal_path"]),
    ("apps", &["open_app", "close_app", "focus_app", "start_game", "open_path", "window_layout"]),
    ("web", &["open_url", "browser_do", "open_search_page", "web_search", "search_web", "find_products", "find_images", "look_up", "read_page", "youtube_play", "play_music", "download_media", "weather"]),
    ("media", &["media"]),
    ("clipboard", &["clipboard_get", "clipboard_set", "type_text", "selected_text"]),
    ("system", &["system_power", "dark_mode"]),
    ("messages", &["messages_recent", "talks_find", "send_message"]),
    ("commands", &["run_powershell"]),
    ("memory", &["remember", "forget", "learn", "set_persona"]),
    ("code", &["code_search", "read_lines", "patch_file", "project_run", "git_inspect", "git_commit"]),
    ("services", &["ask_agent", "use_skill"]),
];

/// Tools in no group: always there. Computer use has its own switch (computer_off).
#[cfg(test)]
pub const ALWAYS: &[&str] = &[
    "open_settings", "enable_tools", "open_conversations", "open_connections", "list_browsers", "list_games", "timer", "alarm", "timers_list", "timer_cancel", "wait_for", "note_add", "notes_read", "todo_add", "todos_list", "todo_done",
    "system_info", "pc_slow", "list_running_apps", "undo_last", "wait_for_user", "look_at_screen", "click", "click_text", "click_element", "move_mouse", "drag", "scroll", "press_keys", "type_here", "wait",
];

pub const DEFAULT_STEPS: u32 = 40;
pub const DEFAULT_MINUTES: u32 = 15;

#[derive(PartialEq, Eq, Clone, Copy, Debug)]
pub enum Mode {
    Auto,
    Ask,
    Off,
}

#[derive(Clone, Default)]
pub struct Rules {
    pub modes: BTreeMap<String, String>,
    pub steps: u32,
    pub minutes: u32,
}

#[cfg(test)]
thread_local! {
    /// Tests set the rules for their own thread instead of the user's settings.
    pub static TEST_RULES: std::cell::RefCell<Option<Rules>> = const { std::cell::RefCell::new(None) };
}

fn rules() -> Rules {
    #[cfg(test)]
    if let Some(r) = TEST_RULES.with(|r| r.borrow().clone()) {
        return r;
    }
    let s = crate::settings::stored();
    Rules { modes: s.tool_modes, steps: s.agent_steps, minutes: s.agent_minutes }
}

pub fn group_of(tool: &str) -> Option<&'static str> {
    if tool.starts_with("mcp__") {
        return Some("services");
    }
    GROUPS.iter().find(|(_, t)| t.contains(&tool)).map(|(g, _)| *g)
}

fn mode_in(r: &Rules, tool: &str) -> Mode {
    match group_of(tool).and_then(|g| r.modes.get(g)).map(String::as_str) {
        Some("ask") => Mode::Ask,
        Some("off") => Mode::Off,
        _ => Mode::Auto,
    }
}

pub fn mode(tool: &str) -> Mode {
    mode_in(&rules(), tool)
}

/// The tools the model is offered: everything but the groups turned off.
pub fn offered(schema: Value) -> Value {
    let r = rules();
    match schema {
        Value::Array(a) => Value::Array(a.into_iter().filter(|t| mode_in(&r, t["function"]["name"].as_str().unwrap_or_default()) != Mode::Off).collect()),
        other => other,
    }
}

/// Why a call may not run at all, in words for the model to pass on.
pub fn refused(tool: &str) -> Option<String> {
    (mode(tool) == Mode::Off).then(|| {
        if crate::tools::tr() {
            "Kullanıcı bu tür araçları Ayarlar ▸ MoonAgent ▸ İzinler’de kapattı. Çalıştırma; kullanıcıya bunu ve oradan açabileceğini kısaca söyle.".into()
        } else {
            "The user turned this kind of tool off in Settings ▸ MoonAgent ▸ Permissions. Do not run it; tell them so briefly, and that they can turn it on there.".into()
        }
    })
}

/// The user asked to confirm every call of this kind, and the tool does not ask by itself.
pub fn must_ask(tool: &str, args: &Value) -> bool {
    mode(tool) == Mode::Ask && !crate::guard::asks_anyway(tool, args)
}

/// How many tool calls and how long one task may take before it stops and says so. Work on the
/// screen takes many small steps, so it gets three times the steps.
pub fn limits(screen: bool) -> (u32, Duration) {
    let r = rules();
    let steps = if r.steps == 0 { DEFAULT_STEPS } else { r.steps.clamp(5, 500) };
    let minutes = if r.minutes == 0 { DEFAULT_MINUTES } else { r.minutes.clamp(1, 240) };
    (if screen { steps * 3 } else { steps }, Duration::from_secs(minutes as u64 * 60))
}

/// What MoonAgent says when a task reached its limit.
pub fn limit_note(steps: Option<u32>, minutes: u32) -> String {
    let tr = crate::tools::tr();
    let what = match (steps, tr) {
        (Some(n), true) => format!("{n} adım"),
        (Some(n), false) => format!("{n} steps"),
        (None, true) => format!("{minutes} dakika"),
        (None, false) => format!("{minutes} minutes"),
    };
    if tr {
        format!("Bu görev için konan sınıra ulaştım ({what}), o yüzden burada durdum. Şimdiye kadar yapılanlar duruyor; sürdürmemi istersen söylemen yeter. Sınırı Ayarlar ▸ MoonAgent ▸ İzinler’den değiştirebilirsin.")
    } else {
        format!("I reached the limit set for one task ({what}), so I stopped here. What was done so far stays; just say so if you want me to carry on. The limit is in Settings ▸ MoonAgent ▸ Permissions.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn with(modes: &[(&str, &str)], steps: u32) {
        TEST_RULES.with(|r| *r.borrow_mut() = Some(Rules { modes: modes.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(), steps, minutes: 0 }));
    }

    #[test]
    fn every_tool_has_a_place() {
        let names: Vec<String> = crate::tools::schema().as_array().unwrap().iter().map(|t| t["function"]["name"].as_str().unwrap_or_default().to_string()).collect();
        let loose: Vec<&String> = names.iter().filter(|n| group_of(n).is_none() && !ALWAYS.contains(&n.as_str())).collect();
        assert!(loose.is_empty(), "tools in no permission group: {loose:?} (add them to GROUPS or ALWAYS)");
        for (g, tools) in GROUPS {
            for t in *tools {
                assert!(!ALWAYS.contains(t), "{t} is both in {g} and always on");
            }
        }
    }

    #[test]
    fn modes_follow_the_groups() {
        with(&[("files", "off"), ("web", "ask")], 0);
        assert_eq!(mode("write_text"), Mode::Off);
        assert_eq!(mode("play_music"), Mode::Ask);
        assert_eq!(mode("read_text"), Mode::Auto, "reading files is a group of its own");
        assert_eq!(mode("timer"), Mode::Auto);
        let offered = offered(crate::tools::schema());
        let has = |n: &str| offered.as_array().unwrap().iter().any(|t| t["function"]["name"] == n);
        assert!(!has("write_text") && !has("delete_path") && has("read_text") && has("play_music"));
        assert!(refused("delete_path").is_some() && refused("play_music").is_none());
        assert!(must_ask("play_music", &json!({})));
        with(&[("files", "ask")], 0);
        assert!(!must_ask("delete_path", &json!({})), "a tool that asks by itself is not asked twice");
        assert!(must_ask("write_text", &json!({})));
        with(&[("services", "off")], 0);
        assert_eq!(mode("mcp__github__create_issue"), Mode::Off, "connected services are one group");
        with(&[], 0);
        assert_eq!(limits(false), (DEFAULT_STEPS, Duration::from_secs(DEFAULT_MINUTES as u64 * 60)));
        with(&[], 10);
        assert_eq!(limits(true).0, 30);
        TEST_RULES.with(|r| *r.borrow_mut() = None);
    }
}

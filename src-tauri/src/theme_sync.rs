//! The look chosen here, for the other FoolMoon apps (crates/foolmoon-core), and this app's entry
//! in the list they find each other by.

/// Writes the look to `shared\\theme.json`; the colours in it are worked out there, not taken from the page.
pub fn write(theme: serde_json::Value) -> Result<(), String> {
    let t = foolmoon_core::Theme::read(&theme).ok_or("not a look")?;
    t.save().map_err(|e| {
        crate::logs::write("foolmoon", &format!("could not save theme.json: {e}"));
        e.to_string()
    })
}

pub fn register_app() {
    if let Err(e) = foolmoon_core::apps::register("launcher", "FoolMoon Launcher", env!("CARGO_PKG_VERSION"), "") {
        crate::logs::write("foolmoon", &format!("could not save apps.json: {e}"));
    }
}

/// Whether the launcher answers the Win key, when another app's settings said so.
pub fn read_win_key_override() -> Option<bool> {
    foolmoon_core::shared::flag("winKeyReplace")
}

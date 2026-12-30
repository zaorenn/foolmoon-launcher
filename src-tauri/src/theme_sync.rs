//! The look chosen here, for the other FoolMoon apps (crates/foolmoon-core), and this app's entry
//! in the list they find each other by.

/// Grain belongs to Luna, also in the other apps.
fn gated(mut t: foolmoon_core::Theme) -> foolmoon_core::Theme {
    if !crate::luna::has() && t.choice.material == foolmoon_core::theme::Material::Grain {
        t.choice.material = foolmoon_core::theme::Material::Moonstone;
    }
    t
}

/// Writes the look to `shared\\theme.json`; the colours in it are worked out there, not taken from the page.
pub fn write(theme: serde_json::Value) -> Result<(), String> {
    let t = gated(foolmoon_core::Theme::read(&theme).ok_or("not a look")?);
    t.save().map_err(|e| {
        crate::logs::write("foolmoon", &format!("could not save theme.json: {e}"));
        e.to_string()
    })
}

/// Gives one app the look sent (`app`), or takes its own look away again (`theme` null): it then follows the shared one.
pub fn write_for(app: &str, theme: Option<serde_json::Value>) -> Result<(), String> {
    if !app.starts_with("moon") || !app.chars().all(|c| c.is_ascii_alphanumeric()) {
        return Err("not an app".into());
    }
    let r = match theme {
        Some(t) => gated(foolmoon_core::Theme::read(&t).ok_or("not a look")?).save_for(app),
        None => foolmoon_core::Theme::forget_for(app),
    };
    r.map_err(|e| e.to_string())
}

/// The FoolMoon apps on this PC, and which of them wear a look of their own (its material and accent, to show it).
pub fn own_looks() -> Vec<serde_json::Value> {
    foolmoon_core::apps::all().into_iter().filter(|(id, _)| id.starts_with("moon")).map(|(id, a)| {
        let own = foolmoon_core::Theme::load_for(&id);
        serde_json::json!({
            "id": id,
            "name": a.name,
            "own": own.as_ref().map(|t| t.choice.resolve().tokens.accent.to_string()),
            "material": own.as_ref().map(|t| t.choice.material.id()),
        })
    }).collect()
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

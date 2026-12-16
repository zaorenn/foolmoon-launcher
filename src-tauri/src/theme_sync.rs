//! Shared ecosystem theme file (`%APPDATA%\FoolMoon\shared\theme.json`).
//!
//! Whenever the user changes their theme, colors, material, or Notch look in FoolMoon Launcher,
//! this module atomically writes a clean, flat snapshot to the shared ecosystem directory so
//! FoolMoon Files, Monitor, Browser (userChrome.css generator) and Hub can stay visually in sync.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct SharedTheme {
    #[serde(default)]
    pub schema: u32,
    #[serde(default)]
    pub base: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub colors: BTreeMap<String, String>,
    #[serde(default)]
    pub material: String,
    #[serde(default)]
    pub paper: String,
    #[serde(default)]
    pub accent: String,
    #[serde(default)]
    pub tint: String,
    #[serde(default)]
    pub opacity: f64,
    #[serde(default)]
    pub blur: bool,
    #[serde(default)]
    pub grain: bool,
    #[serde(default)]
    pub font: f64,
    #[serde(default, rename = "notchRadius")]
    pub notch_radius: f64,
    #[serde(default, rename = "blurPx", skip_serializing_if = "Option::is_none")]
    pub blur_px: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub specular: Option<f64>,
    #[serde(default, rename = "fullGlass", skip_serializing_if = "Option::is_none")]
    pub full_glass: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depth: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub softness: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    #[serde(default, rename = "updatedAt")]
    pub updated_at: u64,
}

pub fn path() -> PathBuf {
    crate::store::shared_dir().join("theme.json")
}

pub fn write(mut t: SharedTheme) -> Result<(), String> {
    t.schema = 1;
    t.updated_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let bytes = serde_json::to_vec_pretty(&t).map_err(|e| e.to_string())?;
    crate::store::write(&path(), &bytes).map_err(|e| e.to_string())
}

/// Registers FoolMoon Launcher in `%APPDATA%\FoolMoon\shared\apps.json` so MoonHub and sister apps
/// discover its executable path and version without hardcoded locations.
pub fn register_app() {
    let dir = crate::store::shared_dir();
    let p = dir.join("apps.json");
    let mut map: serde_json::Map<String, serde_json::Value> = std::fs::read(&p)
        .ok()
        .and_then(|b| {
            let s = b.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&b);
            serde_json::from_slice(s).ok()
        })
        .unwrap_or_default();
    let exe = std::env::current_exe().map(|x| x.display().to_string()).unwrap_or_default();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    map.insert(
        "launcher".into(),
        serde_json::json!({
            "name": "FoolMoon Launcher",
            "exe": exe,
            "version": env!("CARGO_PKG_VERSION"),
            "updatedAt": now,
        }),
    );
    if let Ok(bytes) = serde_json::to_vec_pretty(&map) {
        let _ = crate::store::write(&p, &bytes);
    }
}

/// Reads optional `winKeyReplace` override from `%APPDATA%\FoolMoon\shared\system.json`.
pub fn read_win_key_override() -> Option<bool> {
    let p = crate::store::shared_dir().join("system.json");
    let bytes = std::fs::read(&p).ok()?;
    let slice = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(&bytes);
    let val: serde_json::Value = serde_json::from_slice(slice).ok()?;
    val.get("winKeyReplace").and_then(serde_json::Value::as_bool)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_shared_theme_atomically() {
        let mut t = SharedTheme { base: "blood".into(), name: "Velvet".into(), material: "glass".into(), opacity: 0.78, blur: true, font: 100.0, notch_radius: 22.0, ..Default::default() };
        t.colors.insert("acc".into(), "#d98aa6".into());
        write(t).unwrap();
        let read: SharedTheme = crate::store::read(&path()).unwrap();
        assert_eq!(read.schema, 1);
        assert_eq!(read.name, "Velvet");
        assert_eq!(read.colors.get("acc").map(String::as_str), Some("#d98aa6"));
        assert!(read.updated_at > 0);
    }
}

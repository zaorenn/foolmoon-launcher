//! Which FoolMoon apps are on this PC (`apps.json`). Each app writes itself down when it starts;
//! the launcher shows the list, and the apps find each other through it.

use crate::shared;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct App {
    pub name: String,
    pub exe: String,
    pub version: String,
    /// The pipe it answers on, if it does.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pipe: String,
    pub updated_at: u64,
    /// Whatever else it said about itself.
    #[serde(flatten)]
    pub more: Map<String, Value>,
}

fn file() -> PathBuf {
    shared::path("apps.json")
}

/// Puts this program into the list, or brings its entry up to date. Nothing is written when the
/// entry is already right: starting an app should not wake the disk.
pub fn register(id: &str, name: &str, version: &str, pipe: &str) -> std::io::Result<()> {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_default();
    put(id, App { name: name.into(), exe, version: version.into(), pipe: pipe.into(), ..App::default() })
}

pub fn put(id: &str, mut app: App) -> std::io::Result<()> {
    shared::update(&file(), |m| {
        let old = m.get(id).and_then(|v| serde_json::from_value::<App>(v.clone()).ok());
        if let Some(o) = &old {
            app.updated_at = o.updated_at;
            for (k, v) in &o.more {
                app.more.entry(k.clone()).or_insert_with(|| v.clone());
            }
        }
        if old.as_ref() == Some(&app) {
            return false;
        }
        app.updated_at = shared::now_ms();
        m.insert(id.into(), serde_json::to_value(&app).unwrap_or_default());
        true
    })
}

/// Takes an app that was uninstalled out of the list.
pub fn forget(id: &str) -> std::io::Result<()> {
    shared::update(&file(), |m| m.remove(id).is_some())
}

/// The apps written down whose program is still there, by id. One broken entry does not hide the rest.
pub fn all() -> Vec<(String, App)> {
    let map = shared::read::<Map<String, Value>>(&file()).unwrap_or_default();
    map.into_iter().filter_map(|(id, v)| Some((id, serde_json::from_value::<App>(v).ok()?))).filter(|(_, a)| Path::new(&a.exe).is_file()).collect()
}

pub fn find(id: &str) -> Option<App> {
    all().into_iter().find(|(i, _)| i == id).map(|(_, a)| a)
}

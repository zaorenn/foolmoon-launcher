//! A backup of how FoolMoon is set up, to keep or to carry to another PC: settings, snippets,
//! quick links and the windows' look. Keys and passwords are never in it (they live in Windows'
//! credential store), and neither is what belongs to this PC alone: the models folder, the
//! microphone, the chosen models, whether it starts with Windows.

use crate::Lock;
use serde_json::{json, Map, Value};

/// Settings that are not carried over, either way.
const LEAVE: [&str; 13] = ["moon_order", "autostart", "onboarded", "setup", "intro_done", "intro_offers", "models_dir", "dict_mic", "moon_model", "moon_provider", "vision_model", "moon_ctx", "dict_model"];

/// The backup as JSON. `prefs` are the windows' own choices (look, theme, pet…), "fm.*" keys.
pub fn make(prefs: &Map<String, Value>) -> Value {
    let mut s = serde_json::to_value(crate::settings::get()).unwrap_or(Value::Null);
    if let Some(o) = s.as_object_mut() {
        for k in LEAVE {
            o.remove(k);
        }
    }
    let st = crate::snippets::Store::get();
    let snippets = serde_json::to_value(&*st.snippets.guard()).unwrap_or(Value::Null);
    let links = serde_json::to_value(&*st.links.guard()).unwrap_or(Value::Null);
    json!({"foolmoon": "backup", "version": env!("CARGO_PKG_VERSION"), "made": crate::chats::now_ms(), "settings": s, "snippets": snippets, "links": links, "trophies": crate::trophies::carry(), "prefs": only_prefs(prefs)})
}

fn only_prefs(p: &Map<String, Value>) -> Map<String, Value> {
    p.iter().filter(|(k, v)| k.starts_with("fm.") && k.len() < 40 && v.as_str().is_some_and(|s| s.len() < 300_000)).map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// `cur` with the backup's settings laid over it, leaving out what stays on this PC and anything
/// this version doesn't know.
fn merged(mut cur: Value, from: &Value) -> Value {
    if let (Some(c), Some(f)) = (cur.as_object_mut(), from.as_object()) {
        for (k, v) in f {
            if !LEAVE.contains(&k.as_str()) && c.contains_key(k) {
                c.insert(k.clone(), v.clone());
            }
        }
    }
    cur
}

/// The settings `cur` becomes with the backup's laid over it. A value this version reads another
/// way (edited by hand, or changed since the backup was made) is passed over and the rest still
/// come back, where before one such value refused the whole backup.
fn fitted(cur: Value, from: &Value) -> crate::settings::Settings {
    let read = |v: &Value| serde_json::from_value::<crate::settings::Settings>(v.clone()).ok();
    let all = merged(cur.clone(), from);
    if let Some(s) = read(&all) {
        return s;
    }
    let mut keep = cur;
    if let Some(f) = from.as_object() {
        for (k, v) in f {
            let one = merged(keep.clone(), &json!({ k.clone(): v.clone() }));
            if read(&one).is_some() {
                keep = one;
            }
        }
    }
    read(&keep).unwrap_or_else(crate::settings::get)
}

/// Puts a backup back. Returns the windows' choices to restore, and how many snippets and links
/// it brought (entries with the same id are replaced, the others added).
pub fn restore(b: &Value, tr: bool) -> Result<(Map<String, Value>, usize), String> {
    if b["foolmoon"] != "backup" {
        return Err(if tr { "Bu bir FoolMoon yedeği değil.".into() } else { "That is not a FoolMoon backup.".into() });
    }
    let cur = serde_json::to_value(crate::settings::get()).map_err(|e| e.to_string())?;
    crate::settings::set(fitted(cur, &b["settings"]));
    crate::trophies::take(&b["trophies"]);

    let st = crate::snippets::Store::get();
    let mut n = 0;
    if let Ok(list) = serde_json::from_value::<Vec<crate::snippets::Snippet>>(b["snippets"].clone()) {
        let mut have = st.snippets.guard();
        for x in list {
            n += 1;
            match have.iter_mut().find(|h| h.id == x.id) {
                Some(h) => *h = x,
                None => have.push(x),
            }
        }
    }
    if let Ok(list) = serde_json::from_value::<Vec<crate::snippets::Quicklink>>(b["links"].clone()) {
        let mut have = st.links.guard();
        for x in list {
            n += 1;
            match have.iter_mut().find(|h| h.id == x.id) {
                Some(h) => *h = x,
                None => have.push(x),
            }
        }
    }
    st.save();
    Ok((only_prefs(b["prefs"].as_object().unwrap_or(&Map::new())), n))
}

/// Everything becomes as `b` says, also what is no longer in it. For PCs that go together (cloud_sync.rs).
pub fn settle(b: &Value) {
    if let Ok(cur) = serde_json::to_value(crate::settings::stored()) {
        crate::settings::set(fitted(cur, &b["settings"]));
    }
    let st = crate::snippets::Store::get();
    if let Ok(l) = serde_json::from_value(b["snippets"].clone()) {
        *st.snippets.guard() = l;
    }
    if let Ok(l) = serde_json::from_value(b["links"].clone()) {
        *st.links.guard() = l;
    }
    st.save();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_what_belongs_to_this_pc() {
        let cur = json!({"autostart": true, "gap": 8, "models_dir": "D:\\models", "lang": "tr"});
        let from = json!({"autostart": false, "gap": 12, "models_dir": "C:\\x", "lang": "en", "from_the_future": 1});
        assert_eq!(merged(cur, &from), json!({"autostart": true, "gap": 12, "models_dir": "D:\\models", "lang": "en"}));
    }

    #[test]
    fn takes_only_the_windows_choices() {
        let p = json!({"fm.look": "{}", "fm.theme": "blood", "secret": "x", "fm.n": 3});
        let got = only_prefs(p.as_object().unwrap());
        assert_eq!(got.len(), 2);
        assert!(got.contains_key("fm.look") && got.contains_key("fm.theme"));
    }

    #[test]
    fn a_value_that_no_longer_fits_is_passed_over_and_the_rest_come_back() {
        let cur = serde_json::to_value(crate::settings::Settings::default()).unwrap();
        let s = fitted(cur, &json!({"gap": "ten", "lang": "en", "clip_days": 7}));
        assert_eq!(s.lang, "en");
        assert_eq!(s.clip_days, 7);
        assert_eq!(s.gap, crate::settings::Settings::default().gap);
    }

    #[test]
    fn refuses_another_file() {
        assert!(restore(&json!({"hello": 1}), false).is_err());
    }
}

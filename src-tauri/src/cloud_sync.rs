//! Settings that follow somebody from PC to PC. What was changed on another PC of the same account is laid under what was changed
//! here since both were the same: neither takes back what the other did, and where both changed the same thing, this PC's word stands.

use super::*;

/// These differ from PC to PC, or widen what a program may do: they are never changed by another PC.
const STAY: [&str; 34] = [
    "roots", "privacy", "call", "call_music", "call_focus", "call_play", "call_take", "call_post_off", "tts_engine", "tts_voice", "dict_engine", "mic_gain", "vad_ms", "widgets", "wake_word", "msg_watch", "msg_all", "computer_off", "game_input", "tool_modes", "agent_steps",
    "agent_minutes", "hook_off", "update_off", "update_beta", "many_models", "engines_idle", "plain_files", "pet_home", "music_player", "quiet_shell", "win_keys", "voice_cmds", "keymap",
];
const STAY_PREFS: [&str; 14] = ["fm.before", "fm.try", "fm.shots", "fm.widgets", "fm.widgets.edit", "fm.scene.before", "fm.notchFlung", "fm.emojiMissing", "fm.emojiRecent", "fm.tours", "fm.sun", "fm.rates", "fm.sync", "fm.agent"];

fn stays(part: &str, k: &str) -> bool {
    if part == "settings" { STAY.contains(&k) } else { STAY_PREFS.contains(&k) || k.starts_with("fm.more.") }
}

/// Three states of one map into one.
fn maps(part: &str, base: &Value, mine: &Value, theirs: &Value) -> Value {
    let empty = Map::new();
    let [b, m, t] = [base, mine, theirs].map(|v| v.as_object().unwrap_or(&empty));
    let mut out = Map::new();
    for k in m.keys().chain(t.keys().filter(|k| !m.contains_key(*k))) {
        let v = if stays(part, k) || m.get(k) != b.get(k) { m.get(k) } else { t.get(k) };
        if let Some(v) = v {
            out.insert(k.clone(), v.clone());
        }
    }
    out.into()
}
/// And of one list whose entries have an id. The order is this PC's; what is new comes after it.
fn lists(base: &Value, mine: &Value, theirs: &Value) -> Value {
    let list = |v: &Value| v.as_array().cloned().unwrap_or_default();
    let (b, m, t) = (list(base), list(mine), list(theirs));
    let find = |l: &[Value], id: &Value| l.iter().find(|x| x["id"] == *id).cloned();
    let one = |id: &Value| { let (b, m, t) = (find(&b, id), find(&m, id), find(&t, id)); if m != b { m } else { t } };
    m.iter().chain(t.iter().filter(|x| find(&m, &x["id"]).is_none())).filter_map(|x| one(&x["id"])).collect()
}
pub(super) fn merge(base: &Value, mine: &Value, theirs: &Value) -> Value {
    let mut out = mine.clone();
    for k in ["settings", "prefs"] {
        out[k] = maps(k, &base[k], &mine[k], &theirs[k]);
    }
    for k in ["snippets", "links"] {
        out[k] = lists(&base[k], &mine[k], &theirs[k]);
    }
    out
}

fn path() -> PathBuf {
    store::dir().join("cloud-same.vault")
}
/// The state both had last.
pub(super) fn same() -> Option<Value> {
    vault::read(&path()).and_then(|b| serde_json::from_slice(&b).ok())
}
pub(super) fn set_same(v: Option<&Value>) {
    match v {
        Some(v) => {
            let parts: Map<String, Value> = ["settings", "prefs", "snippets", "links"].iter().map(|k| (k.to_string(), v[k].clone())).collect();
            let _ = vault::write_sealed(&path(), &serde_json::to_vec(&parts).unwrap_or_default());
        }
        None => _ = std::fs::remove_file(path()),
    }
}

/// Choices of the windows that wait for one of them to take them over; null: gone.
static COMES: Mutex<Option<Map<String, Value>>> = Mutex::new(None);

/// Brings what another PC changed. Returns this PC's state afterwards.
pub(super) fn bring(mine: &Value, theirs: &Value) -> Option<Value> {
    crate::trophies::take(&theirs["trophies"]);
    let base = same()?;
    let mut all = merge(&base, mine, theirs);
    all["trophies"] = crate::trophies::carry();
    if all == *mine {
        return Some(all);
    }
    backup::settle(&all);
    let (new, old) = (all["prefs"].as_object().cloned().unwrap_or_default(), mine["prefs"].as_object().cloned().unwrap_or_default());
    let mut change: Map<String, Value> = new.iter().filter(|(k, v)| old.get(*k) != Some(v)).map(|(k, v)| (k.clone(), v.clone())).collect();
    change.extend(old.keys().filter(|k| !new.contains_key(*k)).map(|k| (k.clone(), Value::Null)));
    if !change.is_empty() {
        COMES.guard().get_or_insert_with(Map::new).extend(change);
        crate::moon::emit("cloud-prefs", Value::Null);
    }
    *PREFS.guard() = Some(new);
    crate::moon::emit("settings-changed", Value::Null);
    Some(all)
}
/// A window says what it has; it gets what is to change, once.
pub(super) fn told(mut prefs: Map<String, Value>) -> Map<String, Value> {
    let comes = COMES.guard().take().unwrap_or_default();
    for (k, v) in &comes {
        if v.is_null() { prefs.remove(k); } else { prefs.insert(k.clone(), v.clone()); }
    }
    *PREFS.guard() = Some(prefs);
    comes
}

#[tauri::command]
pub async fn cloud_sync(on: bool) -> Result<Status, String> {
    work(move || {
        let mut st = load();
        st.sync_off = !on;
        save(&st)?;
        Ok(status(&st))
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_pcs_change_different_things_and_both_stand() {
        let base = json!({"settings": {"gap": 8, "lang": "tr", "clip_days": 7, "privacy": "half"}, "prefs": {"fm.look": "a", "fm.theme": "blood", "fm.widgets": "here"}, "snippets": [{"id": "1", "t": "a"}, {"id": "2", "t": "b"}], "links": []});
        let mut mine = base.clone();
        (mine["settings"]["gap"], mine["prefs"]["fm.new"], mine["snippets"]) = (json!(12), json!("x"), json!([{"id": "2", "t": "mine"}, {"id": "3", "t": "c"}]));
        let mut theirs = base.clone();
        (theirs["settings"]["gap"], theirs["settings"]["lang"], theirs["settings"]["privacy"]) = (json!(20), json!("en"), json!(""));
        (theirs["prefs"], theirs["links"]) = (json!({"fm.look": "b", "fm.widgets": "there"}), json!([{"id": "9"}]));
        theirs["snippets"] = json!([{"id": "1", "t": "a"}, {"id": "2", "t": "theirs"}, {"id": "4", "t": "d"}]);
        let all = merge(&base, &mine, &theirs);
        assert_eq!(all["settings"], json!({"gap": 12, "lang": "en", "clip_days": 7, "privacy": "half"}));
        assert_eq!(all["prefs"], json!({"fm.look": "b", "fm.widgets": "here", "fm.new": "x"}));
        // one that was deleted here stays deleted, and what each added is there
        assert_eq!(all["snippets"], json!([{"id": "2", "t": "mine"}, {"id": "3", "t": "c"}, {"id": "4", "t": "d"}]));
        assert_eq!(all["links"], json!([{"id": "9"}]));
        // the other PC takes it over with nothing left to change
        assert_eq!(merge(&theirs, &theirs, &all)["prefs"]["fm.new"], "x");
        let same = merge(&all, &all, &all);
        assert_eq!(same, all);
    }
}

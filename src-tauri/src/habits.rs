//! FoolMoon Adaptive Engine: a fast, 100% local learning engine shared across the FoolMoon
//! ecosystem. It learns from how each person types, what they open at different times of day,
//! which apps they use in sequence, and what they reach for while another app is in front.
//!
//! Everything stays on this PC in `%APPDATA%\FoolMoon\shared\habits.json`, sealed with Windows
//! data protection (`vault`). Zero telemetry, zero network calls, and <1 ms snapshot generation so launcher
//! keystrokes never wait on disk or IPC.

use crate::text::{loose, Fold};
use crate::Lock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Half-life for frecency decay: 7 days in milliseconds.
const HALF_LIFE_MS: f64 = 7.0 * 86_400_000.0;
/// Two picks within 10 minutes count as a transition (e.g. VS Code -> Terminal).
const CHAIN_WINDOW_MS: u64 = 10 * 60 * 1000;
/// Caps so the file stays compact (<100 KB) and loads in a couple of milliseconds.
const MAX_ITEMS: usize = 500;
const MAX_QUERIES: usize = 400;
const MAX_TRANSITIONS: usize = 200;
const MAX_CONTEXTS: usize = 120;
const MAX_TARGETS_PER_BUCKET: usize = 6;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct ItemStat {
    /// Decayed usage score at `last_ms`.
    score: f64,
    /// Total lifetime picks.
    count: u32,
    /// Last pick timestamp (ms since Unix epoch).
    last_ms: u64,
    /// Time-of-day affinity: 0=Night(00-06), 1=Morning(06-12), 2=Afternoon(12-18), 3=Evening(18-24).
    #[serde(default)]
    slots: [f32; 4],
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct WeightedTarget {
    key: String,
    weight: f32,
    last_ms: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
struct StoreData {
    version: u32,
    items: HashMap<String, ItemStat>,
    /// Folded query (including typos/abbreviations like "dc", "dsic") -> picked item keys.
    queries: HashMap<String, Vec<WeightedTarget>>,
    /// Previous item key -> next item keys (Markov chain).
    transitions: HashMap<String, Vec<WeightedTarget>>,
    /// Foreground app executable (folded, e.g. "code.exe") -> picked item keys.
    contexts: HashMap<String, Vec<WeightedTarget>>,
}

/// Precomputed ranking snapshot sent to the launcher when it opens, so every keystroke ranks
/// synchronously in microseconds without IPC round-trips.
#[derive(Serialize, Clone, Debug, Default)]
pub struct Snapshot {
    /// Per-item combined boost (frecency + time-of-day + current foreground context + last transition).
    pub boosts: HashMap<String, f64>,
    /// Learned query -> [(item_key, bonus)] for exact/prefix/typo promotion.
    pub queries: HashMap<String, Vec<(String, f64)>>,
}

struct Engine {
    data: StoreData,
    last_key: String,
    last_at: u64,
    dirty: bool,
    path: PathBuf,
}

impl Engine {
    fn load_from(path: PathBuf) -> Self {
        let mut data = crate::vault::read(&path)
            .and_then(|b| crate::store::parse::<StoreData>(&path, Some(b)))
            .unwrap_or(StoreData { version: 1, ..Default::default() });
        // words kept with their marks by an earlier version move to the spelling that is looked up
        let marked: Vec<String> = data.queries.keys().filter(|q| clean_query(q) != **q).cloned().collect();
        for q in marked {
            if let Some(list) = data.queries.remove(&q) {
                let to = data.queries.entry(clean_query(&q)).or_default();
                for t in list {
                    match to.iter_mut().find(|x| x.key == t.key) {
                        Some(x) => {
                            x.weight += t.weight;
                            x.last_ms = x.last_ms.max(t.last_ms);
                        }
                        None => to.push(t),
                    }
                }
                to.sort_by(|a, b| b.weight.total_cmp(&a.weight));
                to.truncate(MAX_TARGETS_PER_BUCKET);
            }
        }
        data.queries.remove("");
        Self { data, last_key: String::new(), last_at: 0, dirty: false, path }
    }

    fn record_at(&mut self, query: &str, key: &str, context_exe: &str, now_ms: u64, hour: u8) {
        let key = key.trim();
        if key.is_empty() || key.len() > 260 {
            return;
        }
        let slot = (hour / 6).min(3) as usize;

        // 1. Exponential-decay frecency + time-of-day slot
        let st = self.data.items.entry(key.to_string()).or_default();
        st.score = decay(st.score, st.last_ms, now_ms) + 1.0;
        st.count = st.count.saturating_add(1);
        st.last_ms = now_ms;
        for (i, w) in st.slots.iter_mut().enumerate() {
            *w = (*w * 0.94) + if i == slot { 1.0 } else { 0.0 };
        }

        // 2. Personal query / typo / abbreviation memory
        let q = clean_query(query);
        if !q.is_empty() {
            bump_target(&mut self.data.queries, &q, key, now_ms);
        }

        // 3. Sequential transition (Markov chain)
        if !self.last_key.is_empty() && self.last_key != key && now_ms.saturating_sub(self.last_at) <= CHAIN_WINDOW_MS {
            let prev = self.last_key.clone();
            bump_target(&mut self.data.transitions, &prev, key, now_ms);
        }
        self.last_key = key.to_string();
        self.last_at = now_ms;

        // 4. Active foreground app context
        let ctx = clean_ctx(context_exe);
        if !ctx.is_empty() {
            bump_target(&mut self.data.contexts, &ctx, key, now_ms);
        }

        self.data.version = 1;
        self.prune(now_ms);
        self.dirty = true;
    }

    fn snapshot_at(&self, context_exe: &str, now_ms: u64, hour: u8) -> Snapshot {
        let slot = (hour / 6).min(3) as usize;
        let mut boosts: HashMap<String, f64> = HashMap::with_capacity(self.data.items.len());

        // Base frecency + time-of-day affinity (bounded cleanly so literal matches remain respected)
        for (key, st) in &self.data.items {
            let f = decay(st.score, st.last_ms, now_ms);
            if f < 0.02 {
                continue;
            }
            // Logarithmic frecency: up to ~1.4 bonus
            let frec_bonus = (1.0 + f).ln().min(2.8) * 0.5;
            // Time-of-day affinity: up to ~0.45 bonus when user strongly prefers this item in this
            // slot, scaled by decayed frecency so stale habits fade out completely.
            let slot_sum: f32 = st.slots.iter().sum();
            let slot_bonus = if slot_sum >= 2.0 {
                let share = (st.slots[slot] / slot_sum) as f64;
                ((share - 0.25).max(0.0) * 0.6).min(0.45) * f.min(1.0)
            } else {
                0.0
            };
            boosts.insert(key.clone(), frec_bonus + slot_bonus);
        }

        // Markov next-item boost (if the previous pick was recent)
        if !self.last_key.is_empty() && now_ms.saturating_sub(self.last_at) <= CHAIN_WINDOW_MS {
            if let Some(list) = self.data.transitions.get(&self.last_key) {
                for t in list {
                    let w = decay(t.weight as f64, t.last_ms, now_ms);
                    if w >= 0.4 {
                        *boosts.entry(t.key.clone()).or_insert(0.0) += (1.0 + w).ln().min(2.0) * 0.35;
                    }
                }
            }
        }

        // Foreground app context boost
        let ctx = clean_ctx(context_exe);
        if !ctx.is_empty() {
            if let Some(list) = self.data.contexts.get(&ctx) {
                for t in list {
                    let w = decay(t.weight as f64, t.last_ms, now_ms);
                    if w >= 0.5 {
                        *boosts.entry(t.key.clone()).or_insert(0.0) += (1.0 + w).ln().min(2.0) * 0.3;
                    }
                }
            }
        }

        // Personal query / typo boosts
        let mut queries: HashMap<String, Vec<(String, f64)>> = HashMap::new();
        for (q, list) in &self.data.queries {
            let mut scored: Vec<(String, f64)> = list
                .iter()
                .filter_map(|t| {
                    let w = decay(t.weight as f64, t.last_ms, now_ms);
                    if w < 0.25 {
                        return None;
                    }
                    // Strong bonus (2.2..5.5) so a learned typo or abbreviation reliably jumps to #1
                    let bonus = 2.0 + (1.0 + w).ln().min(3.5);
                    Some((t.key.clone(), bonus))
                })
                .collect();
            if !scored.is_empty() {
                scored.sort_by(|a, b| b.1.total_cmp(&a.1));
                scored.truncate(4);
                queries.insert(q.clone(), scored);
            }
        }

        Snapshot { boosts, queries }
    }

    fn prune(&mut self, now_ms: u64) {
        if self.data.items.len() > MAX_ITEMS {
            let mut ranked: Vec<(String, f64)> = self.data.items.iter().map(|(k, v)| (k.clone(), decay(v.score, v.last_ms, now_ms))).collect();
            ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
            for (k, _) in ranked.into_iter().skip(MAX_ITEMS) {
                self.data.items.remove(&k);
            }
        }
        prune_map(&mut self.data.queries, MAX_QUERIES, now_ms);
        prune_map(&mut self.data.transitions, MAX_TRANSITIONS, now_ms);
        prune_map(&mut self.data.contexts, MAX_CONTEXTS, now_ms);
    }

    fn save(&mut self) {
        if !self.dirty {
            return;
        }
        self.dirty = false;
        if let Ok(bytes) = serde_json::to_vec(&self.data) {
            let _ = crate::vault::write(&self.path, &bytes);
        }
    }
}

fn decay(score: f64, last_ms: u64, now_ms: u64) -> f64 {
    if score <= 0.0 || last_ms == 0 {
        return score.max(0.0);
    }
    let dt = now_ms.saturating_sub(last_ms) as f64;
    score * 0.5_f64.powf(dt / HALF_LIFE_MS)
}

/// The words as the launcher compares them, without the marks over and under letters: what was
/// learned from "çay" is looked up as "cay" (rank.ts), and was never found while it was kept as typed.
fn clean_query(q: &str) -> String {
    let f = loose(q.trim());
    if f.is_empty() || f.chars().count() > 24 {
        return String::new();
    }
    f
}

fn clean_ctx(exe: &str) -> String {
    let base = exe.rsplit(['\\', '/']).next().unwrap_or(exe).trim().fold();
    if base.is_empty() || base.len() > 80 {
        return String::new();
    }
    base
}

fn bump_target(map: &mut HashMap<String, Vec<WeightedTarget>>, bucket: &str, key: &str, now_ms: u64) {
    let list = map.entry(bucket.to_string()).or_default();
    for t in list.iter_mut() {
        t.weight = decay(t.weight as f64, t.last_ms, now_ms) as f32;
    }
    if let Some(existing) = list.iter_mut().find(|t| t.key == key) {
        existing.weight += 1.0;
        existing.last_ms = now_ms;
    } else {
        list.push(WeightedTarget { key: key.to_string(), weight: 1.0, last_ms: now_ms });
    }
    list.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    list.truncate(MAX_TARGETS_PER_BUCKET);
}

fn prune_map(map: &mut HashMap<String, Vec<WeightedTarget>>, max: usize, now_ms: u64) {
    if map.len() <= max {
        return;
    }
    let mut ranked: Vec<(String, f64)> = map
        .iter()
        .map(|(k, list)| {
            let best = list.iter().map(|t| decay(t.weight as f64, t.last_ms, now_ms)).fold(0.0_f64, f64::max);
            (k.clone(), best)
        })
        .collect();
    ranked.sort_by(|a, b| b.1.total_cmp(&a.1));
    for (k, _) in ranked.into_iter().skip(max) {
        map.remove(&k);
    }
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Local hour (0..=23) via Win32 `GetLocalTime`.
fn local_hour() -> u8 {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let st = unsafe { GetLocalTime() };
    (st.wHour as u8).min(23)
}

/// Executable name of the window that was in front before the launcher opened.
fn prev_exe() -> String {
    crate::fg::prev().and_then(crate::procs::exe_of_window).unwrap_or_default()
}

fn path() -> PathBuf {
    crate::store::shared_dir().join("habits.json")
}

fn state() -> &'static Mutex<Engine> {
    static ENGINE: OnceLock<Mutex<Engine>> = OnceLock::new();
    ENGINE.get_or_init(|| Mutex::new(Engine::load_from(path())))
}

/// Records a pick in memory immediately and flushes to disk on a background thread.
pub fn record(query: &str, key: &str) {
    let now = now_ms();
    let hour = local_hour();
    let ctx = prev_exe();
    {
        let mut g = state().guard();
        g.record_at(query, key, &ctx, now, hour);
    }
    std::thread::spawn(|| {
        state().guard().save();
    });
}

/// Returns the precomputed ranking snapshot for the current time of day and foreground context.
pub fn snapshot() -> Snapshot {
    let now = now_ms();
    let hour = local_hour();
    let ctx = prev_exe();
    state().guard().snapshot_at(&ctx, now, hour)
}

/// Rewrites the sealed habits file when the user toggles file sealing in Settings.
pub fn resave() {
    let mut g = state().guard();
    if !g.data.items.is_empty() {
        g.dirty = true;
        g.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fresh(name: &str) -> Engine {
        let p = std::env::temp_dir().join(format!("fm-habits-{name}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&p);
        Engine::load_from(p)
    }

    #[test]
    fn learns_personal_typos_and_abbreviations() {
        let mut e = fresh("typo");
        let t = 1_700_000_000_000;
        e.record_at("dsic", "a:discord", "", t, 20);
        e.record_at("dsic", "a:discord", "", t + 1000, 20);
        let snap = e.snapshot_at("", t + 2000, 20);
        let list = snap.queries.get("dsic").expect("learned typo query");
        assert_eq!(list[0].0, "a:discord");
        assert!(list[0].1 > 2.5, "learned typo should get a strong bonus");
        let _ = std::fs::remove_file(&e.path);
    }

    #[test]
    fn turkish_words_are_learned_without_their_marks() {
        let mut e = fresh("marks");
        let t = 1_700_000_000_000;
        e.record_at("Çay", "a:notlar", "", t, 9);
        e.record_at("cay", "a:notlar", "", t + 1000, 9);
        e.record_at("ÇAY", "a:notlar", "", t + 2000, 9);
        assert_eq!(e.data.queries.keys().collect::<Vec<_>>(), ["cay"]);
        assert_eq!(e.snapshot_at("", t + 3000, 9).queries["cay"][0].0, "a:notlar");
        // a file from before, with the word kept as it was typed
        e.data.queries.insert("şarkı".into(), vec![WeightedTarget { key: "a:spotify".into(), weight: 3.0, last_ms: t }]);
        e.dirty = true;
        e.save();
        let again = Engine::load_from(e.path.clone());
        assert_eq!(again.snapshot_at("", t + 3000, 9).queries["sarki"][0].0, "a:spotify");
        assert!(!again.data.queries.contains_key("şarkı"));
        let _ = std::fs::remove_file(&e.path);
    }

    #[test]
    fn recent_habits_outweigh_stale_ones() {
        let mut e = fresh("decay");
        let day = 86_400_000;
        let t0 = 1_700_000_000_000;
        for i in 0..3 {
            e.record_at("old", "a:old", "", t0 + i * 1000, 10);
        }
        let t_now = t0 + 30 * day;
        e.record_at("new", "a:new", "", t_now - 1000, 10);
        let snap = e.snapshot_at("", t_now, 10);
        assert!(snap.boosts["a:new"] > snap.boosts["a:old"]);
        let _ = std::fs::remove_file(&e.path);
    }

    #[test]
    fn adapts_to_time_of_day_and_transitions_and_context() {
        let mut e = fresh("ctx");
        let t = 1_700_000_000_000;
        // Morning: VS Code -> Terminal
        for i in 0..4 {
            let base = t + i * 3_600_000;
            e.record_at("code", "a:vscode", "explorer.exe", base, 9);
            e.record_at("term", "a:terminal", "code.exe", base + 15_000, 9);
        }
        // Evening: Discord
        for i in 0..4 {
            e.record_at("dc", "a:discord", "steam.exe", t + i * 3_600_000, 21);
        }
        // Right after picking vscode in the morning with code.exe in front, terminal gets transition + context + morning boost
        e.record_at("code", "a:vscode", "explorer.exe", t + 20_000_000, 9);
        let morning = e.snapshot_at("code.exe", t + 20_005_000, 9);
        let evening = e.snapshot_at("steam.exe", t + 20_005_000, 21);
        assert!(morning.boosts["a:terminal"] > evening.boosts["a:terminal"]);
        assert!(evening.boosts["a:discord"] > morning.boosts["a:discord"]);
        let _ = std::fs::remove_file(&e.path);
    }

    #[test]
    fn persists_sealed_and_reloads() {
        let mut e = fresh("persist");
        let p = e.path.clone();
        let t = 1_700_000_000_000;
        e.record_at("spt", "a:spotify", "", t, 15);
        e.save();
        let loaded = Engine::load_from(p.clone());
        let snap = loaded.snapshot_at("", t + 5000, 15);
        assert_eq!(snap.queries.get("spt").unwrap()[0].0, "a:spotify");
        let _ = std::fs::remove_file(&p);
    }
}

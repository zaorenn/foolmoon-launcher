//! What the user listens to on this PC, so "play my music" plays what they actually like.
//!
//! Every song that starts playing in any player (Spotify, a browser, FoolMoon's own) is counted
//! once. MoonAgent sees the artists played most, and play_music with no song picks from them.

use crate::text::Fold;
use crate::Lock;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Play {
    artist: String,
    title: String,
    count: u32,
    /// When it last started, ms since the epoch.
    last: u64,
}

const KEEP: usize = 300;

static PLAYS: Mutex<Option<Vec<Play>>> = Mutex::new(None);
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

fn file() -> PathBuf {
    DIR.guard().clone().unwrap_or_else(crate::store::dir).join("music.json")
}

fn with<R>(write: bool, f: impl FnOnce(&mut Vec<Play>) -> R) -> R {
    let mut g = PLAYS.guard();
    let plays = g.get_or_insert_with(|| crate::store::read(&file()).unwrap_or_default());
    let r = f(plays);
    if write {
        let path = file();
        if let Some(d) = path.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_vec(&*plays).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, &path);
        }
    }
    r
}

/// A song started playing.
pub fn played(artist: &str, title: &str) {
    let (artist, title) = (artist.trim(), title.trim());
    if title.is_empty() {
        return;
    }
    let now = crate::notes::now();
    with(true, |plays| {
        match plays.iter_mut().find(|p| p.artist.eq_ignore_ascii_case(artist) && p.title.eq_ignore_ascii_case(title)) {
            Some(p) => {
                p.count += 1;
                p.last = now;
            }
            None => plays.push(Play { artist: artist.into(), title: title.into(), count: 1, last: now }),
        }
        // Full: the least played, longest unheard song makes room, never the one just played.
        // Cutting by count alone dropped every new song at once when all 300 had 2+ plays.
        while plays.len() > KEEP {
            let Some(i) = plays.iter().enumerate().filter(|(_, p)| p.last != now).min_by_key(|(_, p)| (p.count, p.last)).map(|(i, _)| i) else { break };
            plays.swap_remove(i);
        }
    });
}

/// Artists by how often their songs were played (recent plays count a little more).
fn top_artists(n: usize) -> Vec<(String, u32)> {
    let mut by: HashMap<String, (String, u32, u64)> = HashMap::new();
    with(false, |plays| {
        for p in plays.iter().filter(|p| !p.artist.is_empty()) {
            let e = by.entry(p.artist.fold()).or_insert_with(|| (p.artist.clone(), 0, 0));
            e.1 += p.count;
            e.2 = e.2.max(p.last);
        }
    });
    let mut v: Vec<_> = by.into_values().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
    v.into_iter().take(n).map(|(a, c, _)| (a, c)).collect()
}

/// What to play when the user asks for "my music": the artist they play most, else their most
/// played song.
pub fn favorite() -> Option<String> {
    if let Some((a, _)) = top_artists(1).into_iter().next() {
        return Some(a);
    }
    with(false, |plays| plays.iter().max_by_key(|p| (p.count, p.last)).map(|p| p.title.clone()))
}

/// A line for MoonAgent: the artists the user plays most here.
pub fn summary() -> String {
    let top = top_artists(6);
    if top.iter().map(|x| x.1).sum::<u32>() < 3 {
        return String::new();
    }
    top.into_iter().map(|(a, _)| a).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn learns_the_favourite_artist() {
        let _l = crate::memory::PROMPT_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        *DIR.guard() = Some(std::env::temp_dir().join(format!("fm-music-{}", std::process::id())));
        *PLAYS.guard() = None;
        played("Tarkan", "Şımarık");
        played("tarkan", "Kuzu Kuzu");
        played("Sezen Aksu", "Gidiyorum");
        played("Tarkan", "Şımarık");
        assert_eq!(favorite().as_deref(), Some("Tarkan"));
        assert_eq!(summary(), "Tarkan, Sezen Aksu");
        let _ = std::fs::remove_dir_all(file().parent().unwrap());
    }
}

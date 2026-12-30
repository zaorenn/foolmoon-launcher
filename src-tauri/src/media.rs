//! Now playing: the track Windows' media controls report (Spotify, YouTube in a browser, Apple
//! Music, VLC, …) with its position and cover, plus synced lyrics from LRCLIB, so the notch can
//! show what is playing and sing along line by line.
//!
//! Only the artist, title, album and length of the playing track are sent to lrclib.net, and only
//! while lyrics are switched on in Settings. Lyrics are kept on disk so a song is looked up once.
//! When LRCLIB has no synced lyrics for a video playing in a browser and yt-dlp is there
//! (Settings ▸ Components), the video is looked up on YouTube by its title and channel and its
//! subtitles stand in: hand-made ones in the language sung, else YouTube's automatic ones.

use crate::text::Fold;
use crate::Lock;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use windows::Media::Control::{GlobalSystemMediaTransportControlsSession as Session, GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status};

#[derive(Serialize, Clone, Default, Debug)]
pub struct Track {
    /// The app playing it, as Windows names it ("Spotify.exe", "MSEdge", …).
    pub app: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub playing: bool,
    /// Position in milliseconds at the moment `at` (Unix ms); while playing it moves on from there.
    pub pos: u64,
    pub dur: u64,
    pub at: u64,
    /// It plays in FoolMoon's own background player, which the notch can show or close.
    pub ours: bool,
    /// The title and artist (a video's channel) as the player gave them, before cleaning, to find
    /// the video by.
    #[serde(skip)]
    pub raw_title: String,
    #[serde(skip)]
    pub raw_artist: String,
}

impl Track {
    fn key(&self) -> String {
        format!("{}\u{1f}{}", self.artist.fold(), self.title.fold())
    }
    /// Where the track should be now.
    pub(crate) fn pos_now(&self, now: u64) -> u64 {
        if self.playing {
            self.pos + now.saturating_sub(self.at)
        } else {
            self.pos
        }
    }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Line {
    pub t: u64,
    pub text: String,
}

static NOW: Mutex<Option<Track>> = Mutex::new(None);
static LYRICS: Mutex<Option<(String, Value)>> = Mutex::new(None);
static COVER: Mutex<Option<String>> = Mutex::new(None);
/// For players that report no timeline (a browser replaying a video, for one): the position kept
/// here from the play, pause and seek changes seen. (song, position, as of, playing)
static CLOCK: Mutex<Option<(String, u64, u64, bool)>> = Mutex::new(None);

pub(crate) fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// A WinRT DateTime (100 ns ticks since 1601) as Unix milliseconds.
fn unix_ms(ticks: i64) -> u64 {
    (ticks.saturating_sub(116_444_736_000_000_000) / 10_000).max(0) as u64
}

/// Asked for once: asking Windows again on every button press made the controls feel slow.
static MGR: OnceLock<Manager> = OnceLock::new();
/// A button was pressed or a player changed: the watcher reads the player again now instead of
/// at its next round. It sleeps on this until then: looking at a flag every few milliseconds kept
/// the processor from resting for as long as FoolMoon ran, with or without music.
static POKE: Poke = Poke { due: Mutex::new(false), bell: Condvar::new() };

struct Poke {
    due: Mutex<bool>,
    bell: Condvar,
}

impl Poke {
    fn ring(&self) {
        *self.due.guard() = true;
        self.bell.notify_one();
    }
    /// Sleeps until rung or `wait` has passed; one ring wakes once.
    fn sleep(&self, wait: Duration) {
        let g = self.due.guard();
        let (mut g, _) = self.bell.wait_timeout_while(g, wait, |due| !*due).unwrap_or_else(|e| e.into_inner());
        *g = false;
    }
}
/// A player came or went: the watcher follows the new list of players.
static RESUB: AtomicBool = AtomicBool::new(true);

fn poke() -> windows::core::Result<()> {
    POKE.ring();
    Ok(())
}

/// Windows says when a player starts, pauses, skips or changes song. Each of those pokes the
/// watcher, so a change made in the player itself (Spotify's own button, a browser tab, a media
/// key) shows in the notch at once instead of at the next round, up to two seconds later.
fn follow(mgr: &Manager, old: Vec<(Session, i64, i64, i64)>) -> Vec<(Session, i64, i64, i64)> {
    use windows::Foundation::TypedEventHandler;
    for (s, a, b, c) in old {
        let _ = s.RemovePlaybackInfoChanged(a);
        let _ = s.RemoveMediaPropertiesChanged(b);
        let _ = s.RemoveTimelinePropertiesChanged(c);
    }
    let Ok(all) = mgr.GetSessions() else { return Vec::new() };
    all.into_iter()
        .filter_map(|s| {
            let a = s.PlaybackInfoChanged(&TypedEventHandler::new(|_, _| poke())).ok()?;
            let b = s.MediaPropertiesChanged(&TypedEventHandler::new(|_, _| poke())).ok()?;
            let c = s.TimelinePropertiesChanged(&TypedEventHandler::new(|_, _| poke())).ok()?;
            Some((s, a, b, c))
        })
        .collect()
}

const OURS: &str = "\u{1f}foolmoon";

/// One player at a time, as on a phone. When another player starts while FoolMoon's own plays,
/// FoolMoon's pauses; when FoolMoon's starts again (from the notch) while another plays, that one
/// pauses. Otherwise both play over each other and the media keys reach only one of them.
/// FoolMoon's player, left paused for ten minutes, is closed, so Windows' media keys and flyout go
/// to the user's own players again.
fn focus(app: &AppHandle, mgr: &Manager, was: &mut HashMap<String, bool>, idle: &mut Option<Instant>, first: bool) {
    let Ok(all) = mgr.GetSessions() else { return };
    // FoolMoon's player can show up under a hashed app id, so its song's title tells it apart
    // too; every session of it counts as one player, "ours".
    let list: Vec<(Session, String, bool)> = all
        .into_iter()
        .map(|s| {
            let id = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
            let title = s.TryGetMediaPropertiesAsync().ok().and_then(|o| o.get().ok()).and_then(|i| i.Title().ok()).map(|h| h.to_string()).unwrap_or_default();
            let id = if crate::player::shows(&id, &title) { OURS.to_string() } else { id };
            let p = s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).ok() == Some(Status::Playing);
            (s, id, p)
        })
        .collect();
    let mut now: HashMap<String, bool> = HashMap::new();
    for (_, id, p) in &list {
        *now.entry(id.clone()).or_default() |= *p;
    }
    let ours = |id: &str| id == OURS;
    let started = |id: &str| now.get(id).copied().unwrap_or(false) && !was.get(id).copied().unwrap_or(false);
    if !first {
        let ours_started = now.keys().any(|id| ours(id) && started(id));
        let other_started = now.keys().any(|id| !ours(id) && started(id));
        let ours_plays = now.iter().any(|(id, p)| ours(id) && *p);
        if ours_started {
            for (s, id, p) in &list {
                if *p && !ours(id) {
                    let _ = s.TryPauseAsync();
                }
            }
        } else if other_started && ours_plays && crate::player::control(app, "pause") {
            poke_soon();
        }
    }
    let ours_paused = now.iter().any(|(id, _)| ours(id)) && !now.iter().any(|(id, p)| ours(id) && *p);
    if !ours_paused {
        *idle = None;
    } else if idle.get_or_insert_with(Instant::now).elapsed() > Duration::from_secs(600) {
        crate::player::stop(app);
        *idle = None;
    }
    *was = now;
}

fn manager() -> Option<Manager> {
    if let Some(m) = MGR.get() {
        return Some(m.clone());
    }
    let m = Manager::RequestAsync().ok()?.get().ok()?;
    Some(MGR.get_or_init(|| m).clone())
}

/// Reads the player again a few times over the next second, as players take a moment to show a
/// pause, a skip or a new position.
pub fn poke_soon() {
    std::thread::spawn(|| {
        for ms in [60, 250, 600] {
            std::thread::sleep(Duration::from_millis(ms));
            POKE.ring();
        }
    });
}

/// The session to show: one that is playing, otherwise the one Windows calls current. Windows'
/// "current" can be a paused tab while music plays in another, so the playing one wins.
fn session(mgr: &Manager) -> Option<Session> {
    let playing = mgr.GetSessions().ok().and_then(|all| all.into_iter().find(|s| s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).ok() == Some(Status::Playing)));
    playing.or_else(|| mgr.GetCurrentSession().ok())
}

fn read(s: &Session) -> Option<Track> {
    let info = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let title = info.Title().ok()?.to_string();
    if title.trim().is_empty() {
        return None;
    }
    let pb = s.GetPlaybackInfo().ok()?;
    let playing = pb.PlaybackStatus().ok() == Some(Status::Playing);
    let tl = s.GetTimelineProperties().ok()?;
    let start = (tl.StartTime().map(|t| t.Duration).unwrap_or(0) / 10_000).max(0) as u64;
    let mut pos = (tl.Position().map(|t| t.Duration).unwrap_or(0) / 10_000).max(0) as u64;
    let mut end = (tl.EndTime().map(|t| t.Duration).unwrap_or(0) / 10_000).max(0) as u64;
    if end > start && start > 0 {
        pos = pos.saturating_sub(start);
        end = end.saturating_sub(start);
    }
    if end > 0 && pos > end {
        pos = end;
    }
    let updated = tl.LastUpdatedTime().map(|d| unix_ms(d.UniversalTime)).unwrap_or(0);
    let now = now_ms();
    // Some players never stamp the timeline; then the position is as of now.
    let mut at = if updated == 0 || updated > now { now } else { updated };
    let app = player(&s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default(), &title);
    let ours = crate::player::shows(&app, &title);
    if ours {
        if let Some((p_ms, d_ms, at_ms)) = crate::player::timing() {
            pos = p_ms;
            end = d_ms;
            at = at_ms;
        }
    }
    // during an advert the player names the advert; the song waiting behind it is what to show
    let title = if ours { crate::player::ad_song().unwrap_or(title) } else { title };
    let raw_artist = info.Artist().map(|h| h.to_string()).unwrap_or_default();
    let raw_title = title.clone();
    let (artist, title) = clean(&raw_artist, &title);
    Some(Track {
        raw_title,
        raw_artist,
        ours,
        app,
        title,
        artist,
        album: info.AlbumTitle().map(|h| h.to_string()).unwrap_or_default(),
        playing,
        pos,
        dur: end,
        at,
    })
}

/// The player's name. Firefox and the browsers built on it register under a hashed id
/// ("C8A7FE9AC4B8F560"); the window showing the video then tells which app it is.
fn player(id: &str, title: &str) -> String {
    static SEEN: Mutex<Option<(String, String)>> = Mutex::new(None);
    let hashed = id.len() >= 12 && id.chars().all(|c| c.is_ascii_hexdigit());
    if !hashed {
        return id.to_string();
    }
    if let Some((t, app)) = SEEN.guard().as_ref() {
        if t == title {
            return app.clone();
        }
    }
    let want = norm(title);
    let found = crate::procs::windows().into_iter().find(|w| !want.is_empty() && norm(&w.title).contains(&want));
    match found.and_then(|w| std::path::Path::new(&w.exe).file_stem().map(|s| s.to_string_lossy().into_owned())) {
        Some(app) => {
            *SEEN.guard() = Some((title.to_string(), app.clone()));
            app
        }
        None => id.to_string(),
    }
}

/// The cover as a data URL, when the player offers one.
fn cover(s: &Session) -> Option<String> {
    use windows::Storage::Streams::DataReader;
    let info = s.TryGetMediaPropertiesAsync().ok()?.get().ok()?;
    let stream = info.Thumbnail().ok()?.OpenReadAsync().ok()?.get().ok()?;
    let size = stream.Size().ok()? as u32;
    if size == 0 || size > 4 << 20 {
        return None;
    }
    let r = DataReader::CreateDataReader(&stream).ok()?;
    r.LoadAsync(size).ok()?.get().ok()?;
    let mut buf = vec![0u8; size as usize];
    r.ReadBytes(&mut buf).ok()?;
    let mime = if buf.starts_with(&[0x89, b'P', b'N', b'G']) { "image/png" } else { "image/jpeg" };
    Some(crate::icons::data_url_as(mime, &buf))
}

/// Video titles carry the artist and noise: "Artist - Song (Official Video) [4K]" from the
/// channel "ArtistVEVO". Returns the artist and song to look lyrics up with.
pub fn clean(artist: &str, title: &str) -> (String, String) {
    let mut t = strip_noise(title);
    let mut a = artist.trim().to_string();
    for tail in [" / Official Channel", " Official Channel", " - Topic", "VEVO", " Official"] {
        if let Some(x) = a.strip_suffix(tail) {
            a = x.trim().to_string();
        }
    }
    if let Some((left, right)) = t.split_once(" - ").or_else(|| t.split_once(" – ")).or_else(|| t.split_once(" — ")) {
        // "Artist - Song": trust the title over a channel name
        a = left.trim().to_string();
        t = right.to_string();
    }
    // Strip trailing separators/credits (" | ", " ft. ", " feat. ", " ft ", " feat ") safely on char boundaries,
    // including Turkish titles whose folded form differs in byte length (e.g. 'İ', 'ş', 'ğ').
    fn strip_credits(s: &str) -> &str {
        for (i, _) in s.char_indices() {
            let tail = &s[i..];
            let matched = tail.starts_with(" | ")
                || tail.len() >= 5 && tail.is_char_boundary(5) && tail[..5].eq_ignore_ascii_case(" ft. ")
                || tail.len() >= 7 && tail.is_char_boundary(7) && tail[..7].eq_ignore_ascii_case(" feat. ")
                || tail.len() >= 4 && tail.is_char_boundary(4) && tail[..4].eq_ignore_ascii_case(" ft ")
                || tail.len() >= 6 && tail.is_char_boundary(6) && tail[..6].eq_ignore_ascii_case(" feat ");
            if matched {
                return &s[..i];
            }
        }
        s
    }
    let a = strip_credits(&a).trim().to_string();
    let t = strip_credits(&t).trim().trim_matches(['"', '\'', '“', '”']).trim().to_string();
    (a, t)
}

/// Drops bracketed parts that are about the upload, not the song: "(Official Video)", "[4K]".
fn strip_noise(title: &str) -> String {
    const NOISE: [&str; 15] = ["official", "video", "audio", "lyric", "visualizer", "remaster", "hd", "4k", "mv", "clip", "resmi", "klip", "sözleri", "sozleri", "youtube"];
    let mut title = title.trim();
    if title.len() > 10 && title.is_char_boundary(title.len() - 10) && title[title.len() - 10..].eq_ignore_ascii_case(" - youtube") {
        title = title[..title.len() - 10].trim();
    }
    let mut out = String::new();
    let mut rest = title;
    while let Some((i, open)) = rest.char_indices().find(|(_, c)| matches!(c, '(' | '[' | '【')) {
        let close = match open {
            '(' => ')',
            '[' => ']',
            _ => '】',
        };
        let after = &rest[i + open.len_utf8()..];
        let Some(j) = after.find(close) else { break };
        let inner = after[..j].fold();
        out.push_str(&rest[..i]);
        if !NOISE.iter().any(|w| inner.contains(w)) {
            out.push_str(&rest[i..i + open.len_utf8() + j + close.len_utf8()]);
        }
        rest = &after[j + close.len_utf8()..];
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Parses LRC text ("[01:02.34] line") into timed lines, in order.
pub fn parse_lrc(lrc: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for raw in lrc.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(stripped) = rest.strip_prefix('[') {
            let Some(end) = stripped.find(']') else { break };
            let tag = &stripped[..end];
            rest = stripped[end + 1..].trim_start();
            let Some((m, s)) = tag.split_once(':') else { continue };
            let (Ok(m), Ok(s)) = (m.trim().parse::<u64>(), s.trim().parse::<f64>()) else { continue };
            times.push(m * 60_000 + (s * 1000.0).round() as u64);
        }
        for t in times {
            out.push(Line { t, text: rest.to_string() });
        }
    }
    out.sort_by_key(|l| l.t);
    out
}

fn lyrics_dir() -> PathBuf {
    crate::tools::bin_dir().parent().map(|p| p.join("lyrics")).unwrap_or_else(|| PathBuf::from("lyrics"))
}

fn cache_file(t: &Track) -> PathBuf {
    // FNV-1a, enough to name a cache file
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in t.key().bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    lyrics_dir().join(format!("{h:016x}.json"))
}

fn http() -> ureq::Agent {
    ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(Duration::from_secs(10))).http_status_as_error(false).build().into()
}

fn lrclib(url: &str) -> Option<Value> {
    let mut r = http().get(url).header("User-Agent", "FoolMoon").call().ok()?;
    if r.status().as_u16() != 200 {
        return None;
    }
    r.body_mut().read_json().ok()
}

/// Parses a YouTube `lengthText` like `"3:42"` or `"1:02:05"` into milliseconds.
fn parse_duration_ms(s: &str) -> Option<u64> {
    let parts: Vec<u64> = s.trim().split(':').map(|p| p.trim().parse::<u64>().ok()).collect::<Option<Vec<_>>>()?;
    let secs = match parts.as_slice() {
        [m, s] if *s < 60 => m * 60 + s,
        [h, m, s] if *m < 60 && *s < 60 => h * 3600 + m * 60 + s,
        _ => return None,
    };
    (secs > 0).then_some(secs * 1000)
}

/// Scores an LRCLIB search candidate against the playing track, rejecting mismatched titles or
/// wildly different durations so lyrics never lock onto a wrong song or remix.
fn score_lrclib(candidate: &Value, artist: &str, title: &str, dur_secs: u64) -> Option<i32> {
    let has_synced = candidate["syncedLyrics"].as_str().is_some_and(|s| !s.trim().is_empty());
    let has_plain = candidate["plainLyrics"].as_str().is_some_and(|s| !s.trim().is_empty());
    if !has_synced && !has_plain {
        return None;
    }
    let want_t = norm(title);
    let cand_t = norm(candidate["trackName"].as_str().unwrap_or(""));
    if want_t.is_empty() || cand_t.is_empty() {
        return None;
    }
    let mut score = if cand_t == want_t {
        100
    } else if cand_t.contains(&want_t) || want_t.contains(&cand_t) {
        60
    } else {
        let words = |s: &str| s.fold().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() >= 2).map(str::to_string).collect::<Vec<_>>();
        let (wt, ct) = (words(title), words(candidate["trackName"].as_str().unwrap_or("")));
        let shared = wt.iter().filter(|w| ct.contains(w)).count();
        if wt.is_empty() || shared * 100 / wt.len() < 60 {
            return None;
        }
        35
    };
    let want_a = norm(artist);
    let cand_a = norm(candidate["artistName"].as_str().unwrap_or(""));
    if !want_a.is_empty() && !cand_a.is_empty() {
        if cand_a == want_a {
            score += 60;
        } else if cand_a.contains(&want_a) || want_a.contains(&cand_a) {
            score += 35;
        } else {
            let aw: Vec<String> = artist.fold().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() >= 2).map(str::to_string).collect();
            let cw: Vec<String> = candidate["artistName"].as_str().unwrap_or("").fold().split(|c: char| !c.is_alphanumeric()).filter(|w| w.len() >= 2).map(str::to_string).collect();
            if aw.iter().any(|w| cw.contains(w)) {
                score += 15;
            } else {
                score -= 30;
            }
        }
    }
    if dur_secs > 0 {
        if let Some(d) = candidate["duration"].as_f64().filter(|d| *d > 0.0) {
            let diff = (d - dur_secs as f64).abs();
            if diff > 15.0 {
                return None;
            } else if diff <= 2.5 {
                score += 50;
            } else if diff <= 5.0 {
                score += 25;
            }
        }
    }
    score += if has_synced { 40 } else { 10 };
    Some(score)
}

/// Looks the track up on LRCLIB: exact match first (duration-verified), then a scored search that
/// rejects wrong songs/versions. Retries with the title alone when the artist looks like a channel.
fn fetch(t: &Track) -> Value {
    let enc = crate::tools::enc;
    let secs = (t.dur as f64 / 1000.0).round() as u64;
    let valid_hit = |h: &Value| {
        let has_lyrics = h["syncedLyrics"].as_str().is_some_and(|s| !s.trim().is_empty())
            || h["plainLyrics"].as_str().is_some_and(|s| !s.trim().is_empty());
        let dur_ok = secs == 0 || h["duration"].as_f64().is_none_or(|d| d <= 0.0 || (d - secs as f64).abs() <= 12.0);
        has_lyrics && dur_ok
    };
    let mut hit = None;
    if !t.artist.is_empty() {
        let mut url = format!("https://lrclib.net/api/get?artist_name={}&track_name={}", enc(&t.artist), enc(&t.title));
        if !t.album.is_empty() {
            url.push_str(&format!("&album_name={}", enc(&t.album)));
        }
        if secs > 0 {
            url.push_str(&format!("&duration={secs}"));
        }
        hit = lrclib(&url).filter(valid_hit);
    }
    if hit.is_none() {
        let queries: Vec<String> = if t.artist.is_empty() {
            vec![t.title.clone()]
        } else {
            vec![format!("{} {}", t.artist, t.title), t.title.clone()]
        };
        for q in queries {
            if let Some(list) = lrclib(&format!("https://lrclib.net/api/search?q={}", enc(&q))).and_then(|v| v.as_array().cloned()) {
                if let Some(best) = list
                    .into_iter()
                    .filter_map(|x| score_lrclib(&x, &t.artist, &t.title, secs).map(|s| (s, x)))
                    .max_by_key(|(s, _)| *s)
                    .map(|(_, x)| x)
                {
                    hit = Some(best);
                    break;
                }
            }
        }
    }
    let Some(h) = hit else {
        return json!({"synced": [], "plain": "", "instrumental": false, "duration": 0, "found": false});
    };
    json!({
        "synced": parse_lrc(h["syncedLyrics"].as_str().unwrap_or("")),
        "plain": h["plainLyrics"].as_str().unwrap_or(""),
        "instrumental": h["instrumental"].as_bool().unwrap_or(false),
        "duration": h["duration"].as_f64().map(|d| (d * 1000.0) as u64).unwrap_or(0),
        "found": true,
    })
}

fn lyrics_for(t: &Track) -> Value {
    let file = cache_file(t);
    if let Some(v) = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
        // v3: duration-verified and scored LRCLIB matching (invalidates older mismatched entries).
        let synced = v["synced"].as_array().is_some_and(|a| !a.is_empty());
        let tried = v["v"].as_u64() == Some(3);
        let young = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|m| m.elapsed().ok()).is_some_and(|e| e.as_secs() < 86_400);
        let cached_dur = v["duration"].as_u64().unwrap_or(0);
        let dur_ok = t.dur == 0 || cached_dur == 0 || cached_dur.abs_diff(t.dur) <= 12_000;
        let fresh = tried && dur_ok && ((v["found"].as_bool() == Some(true) && v.get("duration").is_some()) || young || synced);
        if fresh {
            return v;
        }
    }
    let mut v = fetch(t);
    let synced = v["synced"].as_array().is_some_and(|a| !a.is_empty());
    let can_subs = in_browser(&t.app) && crate::tools::find_bin("yt-dlp").is_some();
    if !synced && can_subs {
        if let Some((lines, dur)) = youtube_subs(t) {
            v["synced"] = json!(lines);
            v["found"] = json!(true);
            v["source"] = json!("youtube");
            v["duration"] = json!(if dur > 0 { dur } else { v["duration"].as_u64().unwrap_or(t.dur) });
        }
    }
    // When a browser reports duration 0, look up the video's real length on YouTube so the notch
    // shows the real video duration instead of 0:00 or a mismatched lyric duration.
    if t.dur == 0 && in_browser(&t.app) && v["source"].as_str() != Some("youtube") {
        let q = if t.raw_artist.is_empty() { t.raw_title.clone() } else { format!("{} {}", t.raw_title, t.raw_artist) };
        if let Ok(list) = crate::tools::youtube_search_list(&q, 3) {
            let want = norm(&t.raw_title);
            let want_clean = norm(&t.title);
            let hit = list.iter().find(|x| {
                let n = norm(&x.title);
                !n.is_empty() && (n == want || (!want_clean.is_empty() && n.contains(&want_clean)))
            }).or_else(|| list.first());
            if let Some(d_ms) = hit.and_then(|x| parse_duration_ms(&x.duration)) {
                v["duration"] = json!(d_ms);
            }
        }
    }
    v["v"] = json!(3);
    let _ = std::fs::create_dir_all(lyrics_dir());
    let _ = std::fs::write(&file, serde_json::to_vec(&v).unwrap_or_default());
    v
}

/// A browser plays it: it may be a YouTube video.
pub(crate) fn in_browser(app: &str) -> bool {
    let a = app.to_lowercase();
    ["moonbrowser", "chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "zen", "arc", "floorp", "librewolf", "yandex", "chromium", "thorium"].iter().any(|b| a.contains(b))
}

/// Runs yt-dlp with `args` and returns what it printed, or None when it failed or took longer
/// than `secs`.
fn ytdlp(args: &[&str], secs: u64) -> Option<String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::process::Stdio;
    crate::veil::shut().ok()?;
    let exe = crate::tools::find_bin("yt-dlp")?;
    let mut child = std::process::Command::new(exe)
        .args(["--ignore-config", "--no-warnings"])
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .ok()?;
    let mut out = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = out.read_to_string(&mut s);
        s
    });
    let t0 = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(st)) => {
                let s = reader.join().ok()?;
                return st.success().then_some(s);
            }
            Ok(None) if t0.elapsed() < Duration::from_secs(secs) => std::thread::sleep(Duration::from_millis(100)),
            _ => {
                let _ = child.kill();
                return None;
            }
        }
    }
}

/// The search result that is the video playing: the same title, and the same channel or length.
fn pick_video(found: &Value, title: &str, channel: &str, dur_ms: u64) -> Option<String> {
    let (want, chan) = (norm(title), norm(channel));
    if want.is_empty() {
        return None;
    }
    found["entries"]
        .as_array()?
        .iter()
        .filter(|e| norm(e["title"].as_str().unwrap_or("")) == want)
        .find(|e| {
            let c = norm(e["channel"].as_str().or(e["uploader"].as_str()).unwrap_or(""));
            let d = e["duration"].as_f64().map(|d| (d * 1000.0) as u64);
            (!chan.is_empty() && c == chan) || d.is_some_and(|d| dur_ms > 0 && d.abs_diff(dur_ms) <= 3000)
        })
        .and_then(|e| e["id"].as_str())
        .filter(|id| id.len() == 11 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .map(str::to_string)
}

/// Which subtitles to use: hand-made ones in the language sung, else YouTube's automatic ones in
/// that language, else any hand-made ones. yt-dlp lists the automatic original as "xx-orig" next
/// to machine translations into every language, which are never what was sung.
fn pick_subs(info: &Value) -> Option<(String, bool)> {
    let json3 = |f: &Value| f.as_array().is_some_and(|a| a.iter().any(|x| x["ext"] == "json3"));
    let base = |k: &str| k.split(['-', '_']).next().unwrap_or(k).to_ascii_lowercase();
    let hand: Vec<&String> = info["subtitles"].as_object().map(|h| h.iter().filter(|(k, f)| *k != "live_chat" && json3(f)).map(|(k, _)| k).collect()).unwrap_or_default();
    let auto = info["automatic_captions"].as_object();
    let sung = match info["language"].as_str().filter(|l| !l.is_empty()) {
        Some(l) => base(l),
        None => auto.and_then(|a| a.keys().find(|k| k.ends_with("-orig")).map(|k| base(k))).unwrap_or_default(),
    };
    if !sung.is_empty() {
        if let Some(k) = hand.iter().find(|k| base(k) == sung) {
            return Some((k.to_string(), false));
        }
        if let Some(a) = auto {
            for k in [format!("{sung}-orig"), sung.clone()] {
                if a.get(&k).is_some_and(json3) {
                    return Some((k, true));
                }
            }
        }
    }
    hand.first().map(|k| (k.to_string(), false))
}

/// YouTube's json3 subtitles as timed lines. A long pause after a line gets an empty line, so
/// its words don't stay up through an instrumental part.
fn parse_json3(v: &Value) -> Vec<Line> {
    let mut out: Vec<Line> = Vec::new();
    let mut end = 0u64;
    for e in v["events"].as_array().into_iter().flatten() {
        let (Some(t), Some(segs)) = (e["tStartMs"].as_u64(), e["segs"].as_array()) else { continue };
        let raw: String = segs.iter().filter_map(|s| s["utf8"].as_str()).collect();
        let text = crate::player::caption_line(&raw.replace('\n', " "));
        if text.is_empty() || out.last().is_some_and(|l| l.text == text) {
            continue;
        }
        if !out.is_empty() && t > end + 2500 {
            out.push(Line { t: end, text: String::new() });
        }
        out.push(Line { t, text });
        end = t + e["dDurationMs"].as_u64().unwrap_or(0);
    }
    out
}

/// The subtitles of the YouTube video playing in a browser, through yt-dlp: (lines, length in ms).
fn youtube_subs(t: &Track) -> Option<(Vec<Line>, u64)> {
    let query = format!("ytsearch5:{} {}", t.raw_title, t.raw_artist);
    let found: Value = serde_json::from_str(&ytdlp(&["--flat-playlist", "-J", &query], 30)?).ok()?;
    let id = pick_video(&found, &t.raw_title, &t.raw_artist, t.dur)?;
    let url = format!("https://www.youtube.com/watch?v={id}");
    let info: Value = serde_json::from_str(&ytdlp(&["-J", "--skip-download", "--no-playlist", &url], 40)?).ok()?;
    let (key, auto) = pick_subs(&info)?;
    let dur = info["duration"].as_f64().map(|d| (d * 1000.0) as u64).unwrap_or(0);
    let dir = std::env::temp_dir().join("FoolMoon-subs");
    std::fs::create_dir_all(&dir).ok()?;
    let out = dir.join("%(id)s.%(ext)s").display().to_string();
    ytdlp(&["--skip-download", "--no-playlist", if auto { "--write-auto-subs" } else { "--write-subs" }, "--sub-langs", &key, "--sub-format", "json3", "-o", &out, &url], 40)?;
    let file = dir.join(format!("{id}.{key}.json3"));
    let text = std::fs::read_to_string(&file).ok();
    let _ = std::fs::remove_file(&file);
    let lines = parse_json3(&serde_json::from_str(&text?).ok()?);
    (!lines.is_empty()).then_some((lines, dur))
}

/// The track now, for the notch when it opens and for MoonAgent ("what's playing?").
pub fn now() -> Option<Track> {
    NOW.guard().clone()
}

pub(crate) fn cover_now() -> Option<String> {
    COVER.guard().clone()
}

/// The track and its cover, for a notch that just opened.
pub fn snapshot() -> Value {
    json!({"track": now(), "cover": COVER.guard().clone()})
}

/// A made-up song with made-up words, for looking at what shows them (`stage` in lib.rs): nothing is played, read or looked up.
#[cfg(debug_assertions)]
pub(crate) fn pretend() {
    let t = Track { app: "Trial".into(), title: "Night Drive".into(), artist: "The Band".into(), playing: true, dur: 180_000, at: now_ms(), ..Default::default() };
    let words = ["The street is quiet now", "And every light is green", "I keep the window down", "The river runs between", "We never said the word", "We only turned around"];
    let lines: Vec<Line> = words.iter().cycle().take(60).enumerate().map(|(i, w)| Line { t: i as u64 * 3000, text: (*w).into() }).collect();
    *LYRICS.guard() = Some((t.key(), json!({"synced": lines, "plain": "", "instrumental": false, "found": true, "duration": 180_000})));
    *NOW.guard() = Some(t);
}

/// Lyrics of the track playing now, looked up once per song. The notch asks only while lyrics are
/// switched on, so nothing goes to LRCLIB otherwise.
pub fn lyrics() -> Value {
    let Some(t) = now() else { return Value::Null };
    if let Some((k, v)) = LYRICS.guard().as_ref() {
        let cached_dur = v["duration"].as_u64().unwrap_or(0);
        let dur_ok = t.dur == 0 || cached_dur == 0 || cached_dur.abs_diff(t.dur) <= 12_000;
        if *k == t.key() && dur_ok {
            return json!({"key": k, "lyrics": v});
        }
    }
    let v = lyrics_for(&t);
    *LYRICS.guard() = Some((t.key(), v.clone()));
    json!({"key": t.key(), "lyrics": v})
}

/// A line for MoonAgent's context: what is playing, if anything.
pub fn describe() -> Option<String> {
    let t = now()?;
    let who = if t.artist.is_empty() { String::new() } else { format!("{} – ", t.artist) };
    Some(format!("{who}{}{}", t.title, if t.playing { "" } else { " (paused)" }))
}

/// Play/pause, next, previous or seek (ms) on the session that is playing.
pub fn control(action: &str, ms: Option<u64>) -> Result<(), String> {
    poke_soon();
    let s = manager().as_ref().and_then(session).ok_or("nothing is playing")?;
    let ok = match action {
        "play-pause" => s.TryTogglePlayPauseAsync().and_then(|o| o.get()),
        "play" => s.TryPlayAsync().and_then(|o| o.get()),
        "pause" => s.TryPauseAsync().and_then(|o| o.get()),
        "next" => s.TrySkipNextAsync().and_then(|o| o.get()),
        "previous" => s.TrySkipPreviousAsync().and_then(|o| o.get()),
        "seek" => s.TryChangePlaybackPositionAsync(ms.unwrap_or(0) as i64 * 10_000).and_then(|o| o.get()),
        _ => return Err("unknown action".into()),
    }
    .map_err(|e| e.to_string())?;
    if ok && action == "seek" {
        if let Some(c) = CLOCK.guard().as_mut() {
            (c.1, c.2) = (ms.unwrap_or(0), now_ms());
        }
    }
    if ok {
        Ok(())
    } else {
        Err("the player refused".into())
    }
}

/// Pauses every player that is playing, a browser tab as much as Spotify or FoolMoon's own (the
/// media key alone is ignored by some browsers). Returns the titles it paused.
pub fn pause_playing() -> Vec<String> {
    poke_soon();
    let Some(mgr) = manager() else { return Vec::new() };
    let mut out = Vec::new();
    for s in mgr.GetSessions().into_iter().flatten() {
        if s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).ok() != Some(Status::Playing) {
            continue;
        }
        let title = s.TryGetMediaPropertiesAsync().ok().and_then(|o| o.get().ok()).and_then(|i| i.Title().ok()).map(|h| h.to_string()).unwrap_or_default();
        if s.TryPauseAsync().and_then(|o| o.get()).unwrap_or(false) {
            out.push(if title.trim().is_empty() { "?".into() } else { title });
        }
    }
    out
}

/// Letters and digits only, lowercased, for comparing titles that differ in punctuation.
fn norm(s: &str) -> String {
    s.fold().chars().filter(|c| c.is_alphanumeric()).collect()
}

/// `title` (as a player or window shows it) is the video we are looking for.
fn same_video(title: &str, want: &str) -> bool {
    let (t, w) = (norm(title), norm(want));
    let w: String = w.chars().take(14).collect();
    !w.is_empty() && t.contains(&w)
}

fn foreground_title() -> String {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowTextW};
    let mut buf = [0u16; 512];
    let n = unsafe { GetWindowTextW(GetForegroundWindow(), &mut buf) };
    String::from_utf16_lossy(&buf[..n.max(0) as usize])
}

/// The window in front, as the user sees it: when it is FoolMoon's own notch or launcher, the app
/// that was in front before them. 0 = none.
pub fn front_window() -> isize {
    use windows::Win32::UI::WindowsAndMessaging::{GetAncestor, GetForegroundWindow, GetWindowThreadProcessId, GA_ROOT};
    let root = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOT) };
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(root, Some(&mut pid)) };
    if root.is_invalid() || pid == std::process::id() {
        crate::fg::prev().map_or(0, |h| h.0 as isize)
    } else {
        root.0 as isize
    }
}

/// After a video was opened in a browser tab that should stay behind: as soon as the browser comes
/// forward the window from `before` goes back on top, then the video is made to play. If it had to
/// be brought forward to start, it goes behind again once it plays.
pub fn play_behind(title: &str, before: isize) -> bool {
    let back = || {
        if before != 0 && front_window() != before {
            crate::procs::bring_front(before);
        }
    };
    let t0 = std::time::Instant::now();
    while t0.elapsed() < Duration::from_secs(4) {
        std::thread::sleep(Duration::from_millis(100));
        if front_window() != before {
            // the browser may raise itself once more while the tab loads
            std::thread::sleep(Duration::from_millis(400));
            back();
            break;
        }
    }
    let playing = !title.is_empty() && ensure_playing(title);
    if same_video(&foreground_title(), title) {
        back();
    }
    playing
}

/// After a video was opened: makes sure it really plays. Browsers often block autoplay; then the
/// video is either there but paused (press play on its session) or never started (press YouTube's
/// own play key while its tab is in front, as a person would). Returns whether it plays.
pub fn ensure_playing(title: &str) -> bool {
    let Some(mgr) = manager() else { return false };
    let t0 = std::time::Instant::now();
    let mut nudged = 0;
    while t0.elapsed() < Duration::from_secs(12) {
        std::thread::sleep(Duration::from_millis(500));
        let mut seen = false;
        for s in mgr.GetSessions().into_iter().flatten() {
            let name = s.TryGetMediaPropertiesAsync().ok().and_then(|o| o.get().ok()).and_then(|p| p.Title().ok()).map(|h| h.to_string()).unwrap_or_default();
            if !same_video(&name, title) {
                continue;
            }
            seen = true;
            if s.GetPlaybackInfo().and_then(|p| p.PlaybackStatus()).ok() == Some(Status::Playing) {
                return true;
            }
            let _ = s.TryPlayAsync().and_then(|o| o.get());
        }
        // No session yet after a few seconds: the browser held the video back before it began.
        // Bring its window forward and press YouTube's play key, at most twice.
        if !seen && nudged < 2 && t0.elapsed() > Duration::from_secs(3 + 3 * nudged) {
            nudged += 1;
            if let Some(w) = crate::procs::windows().into_iter().find(|w| same_video(&w.title, title)) {
                crate::procs::bring_front(w.hwnd);
                std::thread::sleep(Duration::from_millis(350));
                if same_video(&foreground_title(), title) {
                    let _ = crate::computer::hotkey("k");
                }
            }
        }
    }
    false
}

/// Watches the media controls and tells the notch about the track, its cover and its lyrics.
pub fn start(app: AppHandle) {
    std::thread::spawn(move || {
        let mgr = loop {
            if let Some(m) = manager() {
                break m;
            }
            std::thread::sleep(Duration::from_secs(10));
        };
        let _ = mgr.SessionsChanged(&windows::Foundation::TypedEventHandler::new(|_, _| {
            RESUB.store(true, Ordering::Release);
            poke()
        }));
        let _ = mgr.CurrentSessionChanged(&windows::Foundation::TypedEventHandler::new(|_, _| poke()));
        let mut subs = Vec::new();
        let (mut was, mut idle, mut first) = (HashMap::new(), None, true);
        let mut last: Option<Track> = None;
        let mut cover_key = String::new();
        // Players often change the title first and the picture a moment later, so the cover is
        // read again a few times after each new song and sent whenever it changes.
        let mut cover_reads = 0;
        // the song last counted as played, so pausing and resuming does not count it again
        let mut counted = String::new();
        loop {
            if RESUB.swap(false, Ordering::AcqRel) {
                subs = follow(&mgr, std::mem::take(&mut subs));
            }
            focus(&app, &mgr, &mut was, &mut idle, first);
            first = false;
            let t = session(&mgr).and_then(|s| read(&s).map(|t| (s, t)));
            let now = now_ms();
            match t {
                Some((s, mut t)) => {
                    if t.dur == 0 {
                        let mut clock = CLOCK.guard();
                        // carry on from what was last known of this song (it may have had a timeline until now)
                        let from = last.as_ref().filter(|l| l.key() == t.key()).map_or(t.pos_now(now), |l| l.pos_now(now));
                        let c = clock.get_or_insert_with(|| (t.key(), from, now, t.playing));
                        if c.0 != t.key() {
                            *c = (t.key(), 0, now, t.playing);
                        }
                        if c.3 != t.playing {
                            if c.3 {
                                c.1 += now.saturating_sub(c.2);
                            }
                            (c.2, c.3) = (now, t.playing);
                        }
                        (t.pos, t.at) = (c.1, c.2);
                    } else {
                        *CLOCK.guard() = None;
                    }
                    let changed = match &last {
                        None => true,
                        Some(l) => l.key() != t.key() || l.playing != t.playing || l.dur != t.dur || l.pos_now(now).abs_diff(t.pos_now(now)) > 1500,
                    };
                    if cover_key != t.key() {
                        cover_key = t.key();
                        cover_reads = 5;
                        *COVER.guard() = None;
                    }
                    if t.playing && counted != t.key() && !(crate::player::is_ours(&t.app) && crate::player::in_ad()) {
                        counted = t.key();
                        crate::music::played(&t.artist, &t.title);
                        crate::routine::song(&t.artist, &t.title, &t.app);
                    }
                    if changed {
                        *NOW.guard() = Some(t.clone());
                        let _ = app.emit("media", &t);
                        crate::afar::song();
                        last = Some(t);
                    }
                    if cover_reads > 0 {
                        cover_reads -= 1;
                        let url = cover(&s);
                        if url.is_some() && url != *COVER.guard() {
                            *COVER.guard() = url.clone();
                            let _ = app.emit("media-cover", json!({"key": cover_key, "url": url}));
                            crate::afar::song();
                        }
                    }
                }
                None => {
                    if last.take().is_some() {
                        *NOW.guard() = None;
                        *COVER.guard() = None;
                        cover_key.clear();
                        let _ = app.emit("media", Value::Null);
                        crate::afar::song();
                    }
                }
            }
            let wait = Duration::from_millis(if last.as_ref().is_some_and(|t| t.playing) { 800 } else { 2000 });
            crate::lyricbox::song(&app, last.is_some());
            POKE.sleep(wait);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_wakes_the_watcher_at_once_and_only_once() {
        let p = Poke { due: Mutex::new(false), bell: Condvar::new() };
        p.ring();
        let t = Instant::now();
        p.sleep(Duration::from_secs(5));
        assert!(t.elapsed() < Duration::from_secs(1), "rung before it slept");
        let t = Instant::now();
        p.sleep(Duration::from_millis(60));
        assert!(t.elapsed() >= Duration::from_millis(55), "the ring was used up");
        std::thread::scope(|s| {
            s.spawn(|| {
                std::thread::sleep(Duration::from_millis(40));
                p.ring();
            });
            let t = Instant::now();
            p.sleep(Duration::from_secs(5));
            assert!(t.elapsed() < Duration::from_secs(1), "rung while it slept");
        });
    }

    #[test]
    fn cleans_video_titles() {
        assert_eq!(clean("SezenAksuVEVO", "Sezen Aksu - Gidiyorum (Official Video)"), ("Sezen Aksu".into(), "Gidiyorum".into()));
        assert_eq!(clean("Daft Punk", "Get Lucky (Radio Edit) [feat. Pharrell Williams]"), ("Daft Punk".into(), "Get Lucky (Radio Edit) [feat. Pharrell Williams]".into()));
        assert_eq!(clean("Tarkan - Topic", "Şımarık"), ("Tarkan".into(), "Şımarık".into()));
        assert_eq!(clean("Channel", "Artist – Song ft. Other [Official Music Video] (4K)"), ("Artist".into(), "Song".into()));
        assert_eq!(clean("宮下遊 miy_yuu / Official Channel", "哀悼、そして日常は続く"), ("宮下遊 miy_yuu".into(), "哀悼、そして日常は続く".into()));
    }

    #[test]
    fn finds_the_video_and_its_subtitles() {
        let found = json!({"entries": [
            {"id": "aaaaaaaaaaa", "title": "Paralel Dünyamız (Cover)", "channel": "Someone", "duration": 200.0},
            {"id": "bbbbbbbbbbb", "title": "PARALEL DÜNYAMIZ - Cypher", "channel": "Another", "duration": 95.0},
            {"id": "ccccccccccc", "title": "Paralel Dünyamız - Cypher", "channel": "The Channel", "duration": 240.0},
        ]});
        assert_eq!(pick_video(&found, "PARALEL DÜNYAMIZ - Cypher", "The Channel", 0).as_deref(), Some("ccccccccccc"));
        assert_eq!(pick_video(&found, "PARALEL DÜNYAMIZ - Cypher", "", 95_400).as_deref(), Some("bbbbbbbbbbb"));
        assert_eq!(pick_video(&found, "Something else", "The Channel", 0), None);

        let j3 = json!([{"ext": "vtt"}, {"ext": "json3"}]);
        let info = json!({"language": "tr", "subtitles": {"en": j3}, "automatic_captions": {"tr-orig": j3, "tr": j3, "en": j3}});
        assert_eq!(pick_subs(&info), Some(("tr-orig".into(), true)), "the language sung beats a hand-made translation");
        let info = json!({"language": "tr", "subtitles": {"tr": j3, "live_chat": j3}, "automatic_captions": {"tr-orig": j3}});
        assert_eq!(pick_subs(&info), Some(("tr".into(), false)));
        assert_eq!(pick_subs(&json!({"subtitles": {}, "automatic_captions": {}})), None);

        let lines = parse_json3(&json!({"events": [
            {"tStartMs": 0, "dDurationMs": 2000, "segs": [{"utf8": "[Müzik]"}]},
            {"tStartMs": 1000, "dDurationMs": 2000, "segs": [{"utf8": "ilk"}, {"utf8": " satır"}]},
            {"tStartMs": 2900, "aAppend": 1, "segs": [{"utf8": "\n"}]},
            {"tStartMs": 3000, "dDurationMs": 1000, "segs": [{"utf8": "ilk satır"}]},
            {"tStartMs": 9000, "dDurationMs": 1500, "segs": [{"utf8": "ikinci"}]},
        ]}));
        assert_eq!(lines, vec![Line { t: 1000, text: "ilk satır".into() }, Line { t: 3000, text: String::new() }, Line { t: 9000, text: "ikinci".into() }]);
    }

    #[test]
    fn parses_lrc() {
        let l = parse_lrc("[ar:x]\n[00:12.50] First\n[00:05.00][01:00.00] Chorus\n[00:20.123]\n");
        assert_eq!(l, vec![Line { t: 5000, text: "Chorus".into() }, Line { t: 12500, text: "First".into() }, Line { t: 20123, text: String::new() }, Line { t: 60000, text: "Chorus".into() }]);
    }

    #[test]
    fn cleans_turkish_titles_and_scores_lrclib() {
        assert_eq!(clean("Kanal", "Sezen Aksu - Şımarık | Resmi Klip - YouTube"), ("Sezen Aksu".into(), "Şımarık".into()));
        assert_eq!(clean("Kanal", "İbrahim Tatlıses ft. Yıldız Tilbe - Şarkı"), ("İbrahim Tatlıses".into(), "Şarkı".into()));
        assert_eq!(parse_duration_ms("3:42"), Some(222_000));
        assert_eq!(parse_duration_ms("1:02:05"), Some(3_725_000));
        assert_eq!(parse_duration_ms("bad"), None);

        let right = json!({"trackName": "Gidiyorum", "artistName": "Sezen Aksu", "duration": 240.0, "syncedLyrics": "[00:01.00] hi"});
        let wrong_dur = json!({"trackName": "Gidiyorum", "artistName": "Sezen Aksu", "duration": 310.0, "syncedLyrics": "[00:01.00] hi"});
        let wrong_song = json!({"trackName": "Bambaşka", "artistName": "Sezen Aksu", "duration": 240.0, "syncedLyrics": "[00:01.00] hi"});
        let plain = json!({"trackName": "Gidiyorum", "artistName": "Sezen Aksu", "duration": 241.0, "plainLyrics": "hi"});

        assert!(score_lrclib(&wrong_dur, "Sezen Aksu", "Gidiyorum", 240).is_none());
        assert!(score_lrclib(&wrong_song, "Sezen Aksu", "Gidiyorum", 240).is_none());
        assert!(score_lrclib(&right, "Sezen Aksu", "Gidiyorum", 240).unwrap() > score_lrclib(&plain, "Sezen Aksu", "Gidiyorum", 240).unwrap());
    }
}

//! Listening along: a friend's song plays here too, at the same second. Every PC plays it itself, in FoolMoon's own player;
//! what travels between them is only which song and where in it. It works with whatever the friend listens in: a song that is
//! not from YouTube is looked up there by name and length.
//!
//! The one who listens along asks; the one asked answers only while they let friends see their music. Pausing or picking
//! another song here ends it for this PC alone.

use crate::player::Here;
use crate::Lock;
use mooncall::side::Song;
use mooncall::Engine;
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::AppHandle;

/// How often a song that just goes on is told again, for those whose player drifted.
const AGAIN: Duration = Duration::from_secs(8);
/// Nothing heard for this long: the friend's PC is asleep or gone.
const SILENT: Duration = Duration::from_secs(30);
/// Ahead or behind by less than this nobody hears; once it is being made level, it is made more so.
const FINE: i64 = 110;
const LEVEL: i64 = 35;
/// By more than this it is quicker to jump than to catch up.
const JUMP: i64 = 1300;

/// A friend who listens along here.
#[derive(Clone, Serialize, PartialEq)]
pub struct Ear {
    pub id: String,
    pub name: String,
    pub hue: u16,
}

/// The friend whose music plays here.
struct Along {
    to: Ear,
    /// What they play, and when that was true here.
    song: Option<(Song, Instant)>,
    /// The video found for it, by the song it was found for.
    video: Option<(String, String)>,
    state: &'static str,
    opened: Instant,
    jumped: Option<Instant>,
    /// Where that jump landed has been looked at.
    learnt: bool,
    stilled: Option<Instant>,
    /// What a jump costs on this PC, learnt from the jumps before.
    lead: i64,
    rate: f64,
    heard: Instant,
}

static ALONG: Mutex<Option<Along>> = Mutex::new(None);
static EARS: Mutex<Vec<Ear>> = Mutex::new(vec![]);
/// One worker does both sides and is there only while somebody listens along.
static RUNS: AtomicBool = AtomicBool::new(false);

/// What there is to do about the player here.
#[derive(Debug, PartialEq, Clone, Copy)]
enum Act {
    Wait,
    Open,
    Play,
    Pause,
    /// To this place in the song.
    Jump(u64),
    /// This much faster or slower, until it is level.
    Rate(f64),
    /// The user took the player for themselves.
    Leave,
}

struct Want<'a> {
    video: &'a str,
    playing: bool,
    /// Where the friend is right now.
    pos: u64,
    dur: u64,
    /// How long ago the video was opened here, and the last jump made.
    opened: Duration,
    jumped: Option<Duration>,
    /// How long ago it was paused here because the friend did.
    stilled: Option<Duration>,
    lead: i64,
    rate: f64,
}

fn act(w: &Want, here: Option<&Here>) -> Act {
    let Some(h) = here else { return if w.opened > Duration::from_secs(12) { Act::Open } else { Act::Wait } };
    if h.id != w.video {
        // a page takes a moment to change; after that it is what the user picked
        return if w.opened > Duration::from_secs(12) { Act::Leave } else { Act::Wait };
    }
    // held by hand, not by this
    if h.held && w.opened > Duration::from_secs(3) {
        return Act::Leave;
    }
    if h.ad {
        return Act::Wait;
    }
    if !w.playing {
        return match w.stilled {
            _ if !h.playing => Act::Wait,
            None => Act::Pause,
            // played on by hand while the friend's stands still
            Some(ago) if ago > Duration::from_secs(3) => Act::Leave,
            _ => Act::Wait,
        };
    }
    if !h.playing {
        // over here a little before the friend's: their next song is on its way
        return if h.dur > 0 && h.pos + 2500 > h.dur { Act::Wait } else { Act::Play };
    }
    // a video a few seconds longer than the song still goes along; past its end there is nothing to jump to
    if h.dur > 0 && w.pos + 1500 > h.dur || w.dur > 0 && w.pos + 500 > w.dur {
        return Act::Wait;
    }
    let off = h.pos as i64 - w.pos as i64;
    if off.abs() > JUMP {
        return if w.jumped.is_some_and(|j| j < Duration::from_secs(3)) { Act::Wait } else { Act::Jump((w.pos as i64 + w.lead).max(0) as u64) };
    }
    let rate = match off {
        o if o.abs() <= if w.rate == 1.0 { FINE } else { LEVEL } => 1.0,
        o if o.abs() > 500 => if o > 0 { 0.92 } else { 1.08 },
        o => if o > 0 { 0.96 } else { 1.04 },
    };
    if rate != w.rate { Act::Rate(rate) } else { Act::Wait }
}

/// Whether what is played differs from what friends were told, beyond the time that went by.
fn news(told: &Option<Song>, ago: Duration, now: &Option<Song>) -> bool {
    match (told, now) {
        (None, None) => false,
        (Some(a), Some(b)) => {
            let there = if a.on { a.pos + ago.as_millis() as u64 } else { a.pos };
            a.id != b.id || a.a != b.a || a.b != b.b || a.on != b.on || there.abs_diff(b.pos) > 900 || ago >= AGAIN
        }
        _ => true,
    }
}

/// The nearest in length, among the first few that are found; a live or hour-long one only when nothing else is there.
fn nearest(list: &[(String, u64)], dur: u64) -> Option<String> {
    if dur == 0 {
        return list.first().map(|x| x.0.clone());
    }
    let near = list.iter().take(6).enumerate().filter(|(_, x)| x.1 > 0).min_by_key(|(i, x)| x.1.abs_diff(dur) / 2000 + *i as u64);
    near.filter(|(_, x)| x.1.abs_diff(dur) < 20_000).map(|(_, x)| x.0.clone()).or_else(|| list.first().map(|x| x.0.clone()))
}

fn key(s: &Song) -> String {
    format!("{}|{}|{}", s.id, s.b, s.a)
}

/// The song that plays here, as friends are told it.
fn mine() -> Option<Song> {
    crate::settings::stored().call_music.then(playing).flatten()
}

/// The song that plays here as a card for a conversation: its name, and what finds it on the other PC.
pub fn card() -> Option<(String, String)> {
    let s = playing()?;
    let name = [s.a.as_str(), s.b.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" · ");
    let code = if s.id.is_empty() { format!("q:{}", crate::tools::enc(&words(&s))) } else { format!("yt:{}", s.id) };
    Some((name, code))
}

fn words(s: &Song) -> String {
    [s.b.as_str(), s.a.as_str()].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(" ")
}

fn playing() -> Option<Song> {
    let t = crate::media::now().filter(|t| !t.title.is_empty())?;
    let ours = t.ours || crate::player::shows(&t.app, &t.title);
    let here = crate::player::here().filter(|h| ours && !h.ad);
    let (id, pos, dur) = match here {
        Some(h) => (h.id, h.pos, h.dur),
        None => (String::new(), t.pos_now(crate::media::now_ms()), t.dur),
    };
    Some(Song { id, a: t.title, b: t.artist, dur, pos, on: t.playing })
}

/// Asks to listen along with a friend, or stops.
pub fn along(e: &Arc<Engine>, app: &AppHandle, who: &str, on: bool) -> Result<(), String> {
    if !on {
        leave(e, app, true);
        return Ok(());
    }
    // two that follow each other would only follow themselves
    if EARS.guard().iter().any(|x| x.id == who) {
        return Err("hears-you".into());
    }
    let (name, hue) = e.about(who).ok_or("offline")?;
    e.hear(who, true)?;
    let old = {
        let mut a = ALONG.guard();
        if a.as_ref().is_some_and(|a| a.to.id == who) {
            return Ok(());
        }
        let now = Instant::now();
        a.replace(Along { to: Ear { id: who.into(), name, hue }, song: None, video: None, state: "asking", opened: now, jumped: None, learnt: true, stilled: None, lead: 350, rate: 1.0, heard: now })
    };
    if let Some(o) = old {
        let _ = e.hear(&o.to.id, false);
    }
    tell(app);
    work(e, app);
    Ok(())
}

/// Stops listening along. The song itself goes on when the user took it over, and stops when they pressed Leave.
fn leave(e: &Engine, app: &AppHandle, quiet: bool) {
    let Some(a) = ALONG.guard().take() else { return };
    let _ = e.hear(&a.to.id, false);
    if a.video.is_some() {
        if quiet {
            crate::player::stop(app);
        } else {
            crate::player::own(app);
        }
    }
    tell(app);
}

/// Sends somebody who listens along away.
pub fn drop_ear(e: &Engine, app: &AppHandle, who: &str) {
    EARS.guard().retain(|x| x.id != who);
    e.song(who, None);
    tell(app);
}

/// What the engine heard about it. True when it was for here.
pub fn heard(e: &Arc<Engine>, app: &AppHandle, v: &Value) {
    let from = v["from"].as_str().unwrap_or_default();
    match v["t"].as_str().unwrap_or_default() {
        "hear" => {
            let on = v["on"].as_bool().unwrap_or(false);
            let was = {
                let mut ears = EARS.guard();
                let was = ears.len();
                ears.retain(|x| x.id != from);
                if on {
                    let song = mine();
                    if song.is_none() || ears.len() >= 24 {
                        drop(ears);
                        e.song(from, None);
                        return;
                    }
                    ears.push(Ear { id: from.into(), name: v["name"].as_str().unwrap_or_default().into(), hue: v["hue"].as_u64().unwrap_or(0) as u16 });
                    let new = ears.len() > was;
                    drop(ears);
                    if new {
                        crate::call::tell(app, json!({"t": "nudge", "from": from, "name": v["name"], "hue": v["hue"], "kind": "hear"}));
                    }
                    e.song(from, song);
                    work(e, app);
                }
                was
            };
            if on || was > 0 {
                tell(app);
            }
        }
        "song" => {
            let song: Option<Song> = serde_json::from_value(v["song"].clone()).ok().flatten();
            {
                let mut a = ALONG.guard();
                let Some(a) = a.as_mut().filter(|a| a.to.id == from) else {
                    drop(a);
                    // told by somebody not asked any more
                    if song.is_some() {
                        let _ = e.hear(from, false);
                    }
                    return;
                };
                a.heard = Instant::now();
                if let Some(mut s) = song.clone() {
                    s.pos += if s.on { v["late"].as_u64().unwrap_or(0) } else { 0 };
                    a.song = Some((s, Instant::now()));
                }
            }
            // they stopped, or do not let their music be seen
            if song.is_none() {
                leave(e, app, false);
                crate::call::tell(app, json!({"t": "hear-over", "from": from}));
            }
        }
        "gone" => {
            let gone = {
                let mut ears = EARS.guard();
                let was = ears.len();
                ears.retain(|x| x.id != from);
                was != ears.len()
            };
            if ALONG.guard().as_ref().is_some_and(|a| a.to.id == from) {
                leave(e, app, false);
            } else if gone {
                tell(app);
            }
        }
        _ => {}
    }
}

/// Who listens along with whom, for the windows.
pub fn snapshot() -> Value {
    let along = ALONG.guard().as_ref().map(|a| json!({"who": a.to, "state": a.state, "a": a.song.as_ref().map(|s| &s.0.a), "b": a.song.as_ref().map(|s| &s.0.b)}));
    json!({"along": along, "ears": EARS.guard().clone()})
}

fn tell(app: &AppHandle) {
    crate::call::tell(app, json!({"t": "hearing", "now": snapshot()}));
}

/// MoonCall goes off: nobody listens along any more.
pub fn over() {
    EARS.guard().clear();
    *ALONG.guard() = None;
}

fn work(e: &Arc<Engine>, app: &AppHandle) {
    if RUNS.swap(true, Ordering::SeqCst) {
        return;
    }
    let (weak, app) = (Arc::downgrade(e), app.clone());
    std::thread::spawn(move || {
        let mut told: (Option<Song>, Instant, usize) = (None, Instant::now(), 0);
        loop {
            std::thread::sleep(Duration::from_millis(500));
            let Some(e) = weak.upgrade() else { break };
            let ears = EARS.guard().clone();
            if ears.is_empty() && ALONG.guard().is_none() {
                break;
            }
            if !ears.is_empty() {
                let now = mine();
                if news(&told.0, told.1.elapsed(), &now) || ears.len() > told.2 {
                    for x in &ears {
                        e.song(&x.id, now.clone());
                    }
                    if now.is_none() && !crate::settings::stored().call_music {
                        EARS.guard().clear();
                        tell(&app);
                    }
                    told.0 = now;
                    told.1 = Instant::now();
                }
                told.2 = ears.len();
            }
            follow(&e, &app);
        }
        RUNS.store(false, Ordering::SeqCst);
        // somebody may have come between the last look and now
        if let Some(e) = weak.upgrade() {
            if !EARS.guard().is_empty() || ALONG.guard().is_some() {
                work(&e, &app);
            }
        }
    });
}

/// Brings the player here to where the friend is.
fn follow(e: &Arc<Engine>, app: &AppHandle) {
    let (song, at, video) = {
        let mut a = ALONG.guard();
        let Some(a) = a.as_mut() else { return };
        if a.heard.elapsed() > SILENT {
            drop(a.song.take());
        }
        match &a.song {
            Some((s, at)) => (s.clone(), *at, a.video.clone().filter(|v| v.0 == key(s)).map(|v| v.1)),
            None if a.heard.elapsed() > SILENT => (Song::default(), Instant::now(), None),
            None => return,
        }
    };
    if song.a.is_empty() && song.id.is_empty() {
        return leave(e, app, false);
    }
    let Some(video) = video else {
        // the search is slow: nothing is held meanwhile, and the friend may be elsewhere when it is done
        state(app, "finding");
        let found = find(&song);
        let mut a = ALONG.guard();
        let Some(a) = a.as_mut() else { return };
        match found {
            Some(id) => {
                a.video = Some((key(&song), id.clone()));
                (a.opened, a.jumped, a.stilled, a.rate) = (Instant::now(), None, None, 1.0);
                let pos = song.pos + if song.on { at.elapsed().as_millis() as u64 } else { 0 };
                let _ = crate::player::start_at(app, &id, pos / 1000);
            }
            // remembered as not there, so it is not asked for again and again
            None => a.video = Some((key(&song), String::new())),
        }
        return;
    };
    if video.is_empty() {
        return state(app, "missing");
    }
    let here = crate::player::here();
    let what = {
        let mut a = ALONG.guard();
        let Some(a) = a.as_mut() else { return };
        let pos = song.pos + if song.on { at.elapsed().as_millis() as u64 } else { 0 };
        let w = Want { video: &video, playing: song.on, pos, dur: song.dur, opened: a.opened.elapsed(), jumped: a.jumped.map(|j| j.elapsed()), stilled: a.stilled.map(|j| j.elapsed()), lead: a.lead, rate: a.rate };
        let what = act(&w, here.as_ref());
        // two seconds after a jump it shows how far off that one landed
        if let (Some(j), Some(h)) = (a.jumped, here.as_ref()) {
            if !a.learnt && h.playing && !h.ad && j.elapsed() > Duration::from_millis(1900) && a.rate == 1.0 {
                a.learnt = true;
                // far off is not a slow jump but one the page did not take
                let off = pos as i64 - h.pos as i64;
                if off.abs() < JUMP {
                    a.lead = (a.lead + off / 2).clamp(0, 2500);
                }
            }
        }
        match what {
            Act::Open => a.opened = Instant::now(),
            Act::Jump(_) => (a.jumped, a.learnt, a.rate) = (Some(Instant::now()), false, 1.0),
            Act::Rate(r) => a.rate = r,
            Act::Pause => a.stilled = Some(Instant::now()),
            Act::Play => a.stilled = None,
            _ => {}
        }
        what
    };
    match what {
        Act::Wait => {}
        Act::Open => drop(crate::player::start_at(app, &video, song.pos / 1000)),
        Act::Play => drop(crate::player::still(app, false)),
        Act::Pause => drop(crate::player::still(app, true)),
        Act::Jump(ms) => {
            crate::player::rate(app, 1.0);
            crate::player::seek(app, ms);
        }
        Act::Rate(r) => drop(crate::player::rate(app, r)),
        Act::Leave => return leave(e, app, false),
    }
    state(app, match here {
        Some(h) if h.ad => "advert",
        Some(h) if h.playing && h.id == video => "playing",
        _ if !song.on => "paused",
        _ => "starting",
    });
}

fn state(app: &AppHandle, s: &'static str) {
    {
        let mut a = ALONG.guard();
        let Some(a) = a.as_mut().filter(|a| a.state != s) else { return };
        a.state = s;
    }
    tell(app);
}

fn find(s: &Song) -> Option<String> {
    if !s.id.is_empty() {
        return Some(s.id.clone());
    }
    let list = crate::tools::youtube_search_list(&words(s), 6).ok()?;
    nearest(&list.into_iter().map(|v| (v.id, millis(&v.duration))).collect::<Vec<_>>(), s.dur)
}

/// "3:45" as YouTube writes a length, in milliseconds; 0 when it is not one.
fn millis(s: &str) -> u64 {
    s.split(':').try_fold(0u64, |n, p| p.trim().parse::<u64>().ok().map(|p| n * 60 + p)).unwrap_or(0) * 1000
}

#[cfg(test)]
mod tests {
    use super::*;

    fn here(pos: u64) -> Here {
        Here { id: "vid".into(), playing: true, pos, dur: 200_000, ad: false, held: false }
    }
    fn want(pos: u64) -> Want<'static> {
        Want { video: "vid", playing: true, pos, dur: 198_000, opened: Duration::from_secs(20), jumped: None, stilled: None, lead: 350, rate: 1.0 }
    }

    #[test]
    fn goes_level_without_being_heard() {
        assert_eq!(act(&want(50_000), Some(&here(50_100))), Act::Wait);
        assert_eq!(act(&want(50_000), Some(&here(50_300))), Act::Rate(0.96));
        assert_eq!(act(&want(50_000), Some(&here(49_200))), Act::Rate(1.08));
        // level again: back to its own speed
        assert_eq!(act(&Want { rate: 1.08, ..want(50_000) }, Some(&here(49_980))), Act::Rate(1.0));
        assert_eq!(act(&Want { rate: 1.08, ..want(50_000) }, Some(&here(49_200))), Act::Wait);
        // far off: a jump, a little ahead of where the friend is, and not twice in a row
        assert_eq!(act(&want(50_000), Some(&here(10_000))), Act::Jump(50_350));
        assert_eq!(act(&Want { jumped: Some(Duration::from_secs(1)), ..want(50_000) }, Some(&here(10_000))), Act::Wait);
    }

    #[test]
    fn the_player_stays_the_users_own() {
        assert_eq!(act(&want(50_000), Some(&Here { held: true, playing: false, ..here(50_000) })), Act::Leave);
        assert_eq!(act(&want(50_000), Some(&Here { id: "other".into(), ..here(50_000) })), Act::Leave);
        // the page is still changing
        assert_eq!(act(&Want { opened: Duration::from_secs(2), ..want(50_000) }, Some(&Here { id: "other".into(), ..here(50_000) })), Act::Wait);
        // the friend paused: so does this one, unless it is played on by hand
        assert_eq!(act(&Want { playing: false, ..want(50_000) }, Some(&here(50_000))), Act::Pause);
        assert_eq!(act(&Want { playing: false, stilled: Some(Duration::from_secs(1)), ..want(50_000) }, Some(&here(50_000))), Act::Wait);
        assert_eq!(act(&Want { playing: false, stilled: Some(Duration::from_secs(9)), ..want(50_000) }, Some(&here(50_000))), Act::Leave);
        assert_eq!(act(&Want { playing: false, stilled: Some(Duration::from_secs(9)), ..want(50_000) }, Some(&Here { playing: false, ..here(50_000) })), Act::Wait);
        // an advert is left alone
        assert_eq!(act(&want(50_000), Some(&Here { ad: true, ..here(3_000) })), Act::Wait);
        assert_eq!(act(&want(50_000), None), Act::Open);
    }

    #[test]
    fn the_end_of_a_song_is_not_chased() {
        assert_eq!(act(&want(197_800), Some(&here(190_000))), Act::Wait);
        assert_eq!(act(&want(150_000), Some(&Here { playing: false, pos: 199_000, ..here(0) })), Act::Wait);
        assert_eq!(act(&want(50_000), Some(&Here { playing: false, ..here(50_000) })), Act::Play);
    }

    /// A real player follows a made-up friend: `cargo test hear::tests::a_real_player -- --ignored --nocapture`. It plays a
    /// video from YouTube, silent, in a profile of its own.
    #[test]
    #[ignore = "opens a hidden window and YouTube"]
    fn a_real_player_follows() {
        use tauri::Manager;
        let mut ctx = crate::context();
        ctx.config_mut().identifier = "app.foolmoon.trial".into();
        ctx.config_mut().app.windows.clear();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let app = tauri::Builder::default().any_thread().build(ctx).unwrap();
            tx.send(app.handle().clone()).unwrap();
            app.run(|_, e| {
                if let tauri::RunEvent::ExitRequested { api, .. } = e {
                    api.prevent_exit();
                }
            });
        });
        let app = rx.recv().unwrap();
        let dir = std::env::temp_dir().join(format!("foolmoon-hear-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("book.json"), r#"{"name":"Trial","helpers":"off"}"#).unwrap();
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        let disk = mooncall::store::Disk { dir: dir.clone(), read: |p| std::fs::read(p).ok(), write: |p, b| std::fs::write(p, b) };
        let e = rt.block_on(Engine::start(mooncall::Config { hide: false, disk, downloads: dir.join("down"), name: "Trial".into(), sink: Box::new(|_| {}) })).unwrap();

        let now = Instant::now();
        *ALONG.guard() = Some(Along { to: Ear { id: "x".into(), name: "Friend".into(), hue: 0 }, song: None, video: None, state: "asking", opened: now, jumped: None, learnt: true, stilled: None, lead: 350, rate: 1.0, heard: now });
        let say = |pos: u64, on: bool| {
            let mut a = ALONG.guard();
            let a = a.as_mut().expect("still along");
            a.song = Some((Song { a: "Big Buck Bunny 60fps 4K".into(), b: "Blender".into(), dur: 634_000, pos, on, ..Default::default() }, Instant::now()));
            a.heard = Instant::now();
        };
        let (mut pos, mut at, mut on) = (60_000u64, Instant::now(), true);
        let mut offs: Vec<i64> = vec![];
        let t0 = Instant::now();
        let mut quiet = false;
        let mut step = 0;
        while t0.elapsed() < Duration::from_secs(100) {
            let there = if on { pos + at.elapsed().as_millis() as u64 } else { pos };
            say(there, on);
            follow(&e, &app);
            if !quiet {
                if let Some(w) = app.get_webview_window("player") {
                    quiet = w
                        .with_webview(|p| unsafe {
                            use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
                            use windows_core::Interface;
                            if let Ok(v) = p.controller().CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_8>()) {
                                let _ = v.SetIsMuted(true);
                            }
                        })
                        .is_ok();
                }
            }
            let h = crate::player::here();
            let state = ALONG.guard().as_ref().map(|a| (a.state, a.rate, a.lead));
            let off = h.as_ref().map(|h| h.pos as i64 - there as i64);
            println!("{:5.1}s {state:?} off {off:?} {}", t0.elapsed().as_secs_f32(), h.map(|h| format!("{} playing {} ad {} held {}", h.id, h.playing, h.ad, h.held)).unwrap_or_default());
            assert!(state.is_some(), "it let go by itself");
            let s = t0.elapsed().as_secs();
            // the friend jumps, pauses and goes on
            if s >= 45 && step == 0 {
                (step, pos, at) = (1, 200_000, Instant::now());
            } else if s >= 65 && step == 1 {
                (step, pos, on) = (2, there, false);
            } else if s >= 75 && step == 2 {
                assert!(crate::player::here().is_some_and(|h| !h.playing), "paused with the friend");
                (step, at, on) = (3, Instant::now(), true);
            }
            if (36..45).contains(&s) || (58..65).contains(&s) || s >= 90 {
                offs.extend(off);
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        let worst = offs.iter().map(|o| o.abs()).max().unwrap_or(i64::MAX);
        if let Ok(d) = app.path().app_local_data_dir() {
            println!("its profile: {}", d.display());
        }
        println!("furthest apart once settled: {worst} ms of {}", offs.len());
        leave(&e, &app, true);
        rt.block_on(e.stop());
        let _ = std::fs::remove_dir_all(&dir);
        assert!(worst < 700, "{worst} ms apart");
    }

    #[test]
    fn only_news_is_told() {
        let s = |pos, on| Some(Song { a: "Song".into(), pos, on, ..Default::default() });
        let sec = Duration::from_secs;
        assert!(!news(&s(10_000, true), sec(2), &s(12_100, true)));
        assert!(news(&s(10_000, true), sec(2), &s(40_000, true)), "somebody jumped");
        assert!(news(&s(10_000, true), sec(2), &s(12_000, false)), "paused");
        assert!(!news(&s(10_000, false), sec(5), &s(10_000, false)));
        assert!(news(&s(10_000, true), sec(8), &s(18_000, true)), "said again now and then");
        assert!(news(&s(1, true), sec(0), &None) && !news(&None, sec(60), &None));
    }

    #[test]
    fn the_same_recording_is_found_by_its_length() {
        let l = [("live".to_string(), 412_000), ("video".to_string(), 251_000), ("song".to_string(), 214_000), ("cover".to_string(), 180_000)];
        assert_eq!(nearest(&l, 213_000).as_deref(), Some("song"));
        assert_eq!(nearest(&l, 0).as_deref(), Some("live"));
        // nothing near in length: what is found first
        assert_eq!(nearest(&l, 900_000).as_deref(), Some("live"));
        assert_eq!(nearest(&[], 1), None);
        assert_eq!((millis("3:34"), millis("1:02:03"), millis("LIVE"), millis("")), (214_000, 3_723_000, 0, 0));
    }
}

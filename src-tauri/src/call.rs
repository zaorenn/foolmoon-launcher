//! MoonCall in FoolMoon: holds the engine (crates/mooncall) while it is switched on, seals what it
//! keeps for the signed-in user, rings, and passes what happens to the windows as `call` events.
//! Off, which is how it starts, there is no engine, no thread and no connection.

use crate::Lock;
use crate::{messages, settings, vault};
use mooncall::back::Back;
use mooncall::seal::Proof;
use mooncall::store::{Disk, Helpers};
use mooncall::side::Gift;
use mooncall::wire::Doing;
use mooncall::{Config, Engine};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tokio::runtime::Runtime;

pub(crate) const LABEL: &str = "call";

struct On {
    engine: Arc<Engine>,
    rt: Runtime,
}

static ON: Mutex<Option<On>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();
/// What the other pages said before this one was there to hear it; None once it listens.
static EARLY: Mutex<Option<Vec<Value>>> = Mutex::new(Some(vec![]));
/// A friend's call rings here (not one's own that waits for them).
static COMES: AtomicBool = AtomicBool::new(false);
/// Which ring is sounding; another number ends it.
static RING: AtomicU64 = AtomicU64::new(0);
/// The call that sounds now, so one ring is not started twice.
static RINGS: Mutex<String> = Mutex::new(String::new());

fn dir() -> PathBuf {
    crate::store::dir().join("call")
}

/// Where files from friends arrive.
fn downloads() -> PathBuf {
    let home = std::env::var("USERPROFILE").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    home.join("Downloads").join("MoonCall")
}

pub(crate) fn engine() -> Option<Arc<Engine>> {
    ON.guard().as_ref().map(|o| o.engine.clone())
}

fn disk() -> Disk {
    Disk { dir: dir(), read: |p| vault::read(p), write: vault::write_sealed }
}

/// Who this PC's user is in MoonCall, for the account's backup.
pub fn pack() -> Option<(Value, mooncall::carry::Pictures)> {
    mooncall::carry::pack(&disk())
}
pub fn known() -> bool {
    mooncall::carry::known(&disk())
}
/// Moves in from another PC. Not in the middle of a call.
pub fn move_in(from: &Value, pics: mooncall::carry::Pictures, pages: Vec<(String, Vec<u8>)>) -> Result<(), String> {
    if in_call() {
        return Err("busy".into());
    }
    stop();
    // the words first: when one of them cannot be written this PC stays who it was, and it can be tried again
    let done = if mooncall::carry::put_pages(&disk(), pages) { mooncall::carry::unpack(&disk(), from, pics) } else { Err("disk".into()) };
    if let Err(e) = done {
        if let Some(a) = APP.get() {
            let _ = again(a);
        }
        return Err(e);
    }
    APP.get().map_or(Ok(()), |a| turn(a, true))
}
/// The conversations as they lie on the disk, for the account: the newest first.
pub(crate) fn pages() -> Vec<crate::cloud::chats::Page> {
    mooncall::carry::pages(&disk()).into_iter().map(|(name, mark)| crate::cloud::chats::Page { name, mark }).collect()
}
pub(crate) fn gone() -> Vec<String> {
    mooncall::carry::gone(&disk())
}
pub(crate) fn page_words(name: &str) -> Option<Vec<u8>> {
    mooncall::carry::page(&disk(), name)
}
/// It lives on another PC now: two with the same key would take each other's messages.
pub fn move_out() {
    if let Some(a) = APP.get() {
        let _ = turn(a, false);
    }
}

pub fn busy() -> bool {
    engine().is_some() && in_call()
}
/// Starts it again if it runs or should: how far this PC shows changed.
pub fn again(app: &AppHandle) -> Result<(), String> {
    if !settings::stored().call {
        return Ok(());
    }
    stop();
    start(app)
}

fn turn(app: &AppHandle, on: bool) -> Result<(), String> {
    if on {
        start(app)?;
    }
    let mut s = settings::stored();
    s.call = on;
    settings::set(s);
    if !on {
        stop();
    }
    tell(app, json!({"t": "state"}));
    Ok(())
}

fn start(app: &AppHandle) -> Result<(), String> {
    crate::veil::shut()?;
    let mut on = ON.guard();
    if on.is_some() {
        return Ok(());
    }
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("mooncall").enable_all().build().map_err(|e| e.to_string())?;
    let name = Some(settings::stored().user_name).filter(|n| !n.trim().is_empty()).or_else(|| std::env::var("USERNAME").ok()).unwrap_or_else(|| "Moon".into());
    seal_files(&dir());
    let a = app.clone();
    let cfg = Config { hide: crate::veil::level() >= crate::veil::Level::Crescent, disk: disk(), downloads: downloads(), name, sink: Box::new(move |v| heard(&a, v)) };
    let engine = rt.block_on(Engine::start(cfg))?;
    let weak = Arc::downgrade(&engine);
    *on = Some(On { engine, rt });
    std::thread::spawn(move || {
        // ends with the engine; what it looks at is already in memory
        while let Some(e) = weak.upgrade() {
            e.set_doing(doing());
            e.status_due();
            e.looks_due();
            e.time_due();
            drop(e);
            std::thread::sleep(Duration::from_secs(4));
        }
    });
    Ok(())
}

/// What friends may see that is done here right now, as far as it was switched on.
fn doing() -> Option<Doing> {
    if crate::veil::level() >= crate::veil::Level::Crescent {
        return None;
    }
    let s = settings::stored();
    if s.call_focus {
        if let Some(until) = crate::system::focus_until() {
            return Some(Doing { kind: "focus".into(), until, ..Default::default() });
        }
    }
    // (a game comes before the song that plays under it)
    if let Some((_, name, _)) = crate::play::playing().filter(|_| s.call_play) {
        return Some(Doing { kind: "play".into(), a: name, ..Default::default() });
    }
    let t = crate::media::now().filter(|t| s.call_music && t.playing && !t.title.is_empty())?;
    Some(Doing { kind: "music".into(), a: t.title, b: t.artist, until: 0 })
}

/// Goes offline. Those in a call with this PC are told.
pub fn stop() {
    hush();
    crate::quiet::call(false);
    crate::hear::over();
    let Some(on) = ON.guard().take() else { return };
    on.rt.block_on(async {
        let _ = tokio::time::timeout(Duration::from_secs(4), on.engine.stop()).await;
    });
    on.rt.shutdown_timeout(Duration::from_millis(300));
}

/// Comes online when FoolMoon starts, if MoonCall is on; a little later than the rest.
pub fn init(app: AppHandle) {
    let _ = APP.set(app.clone());
    if !settings::stored().call {
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(6));
        if settings::stored().call {
            if let Err(e) = start(&app) {
                crate::logs::write("foolmoon", &format!("MoonCall: {e}"));
            }
            tell(&app, json!({"t": "state"}));
        }
    });
}

pub(crate) fn tell(app: &AppHandle, v: Value) {
    let _ = app.emit("call", v);
}

/// What the engine says, on its way to the windows.
fn heard(app: &AppHandle, v: Value) {
    match v["t"].as_str().unwrap_or_default() {
        // what two pages say to each other is for the call's page alone, and none of it may be lost
        "rtc" => {
            let mut early = EARLY.guard();
            match early.as_mut() {
                Some(q) if q.len() < 400 => q.push(v),
                Some(_) => {}
                None => {
                    let _ = app.emit_to(LABEL, "call", v);
                }
            }
            return;
        }
        "call" => {
            crate::quiet::call(!v["call"].is_null());
            ring_for(&v["ringing"], &v["call"]);
        }
        "call-over" => {
            crate::trophies::did("talk", (v["secs"].as_u64().unwrap_or(0) / 60).min(600) as u32);
            if let Some(q) = EARLY.guard().as_mut() {
                q.clear();
            }
        }
        "msg" => {
            if refused(&v) {
                return tell(app, v);
            }
            card(app, &v);
            welcome(&v);
        }
        "hear" | "song" | "gone" => {
            if let Some(e) = engine() {
                crate::hear::heard(&e, app, &v);
            }
            // where in the song they are is of no use to the pages
            if v["t"] == "song" {
                return;
            }
        }
        "moved" => crate::loads::wake(),
        "later-not" => {
            let t = crate::tools::t("Zamanlanmış mesaj gönderilemedi", "A scheduled message could not be sent");
            messages::own(app, "MoonCall", &format!("{t}: {}", v["text"].as_str().unwrap_or_default().chars().take(80).collect::<String>()));
        }
        "pool-new" | "room-in" => news(app, &v),
        _ => {}
    }
    tell(app, v);
}

fn hush() {
    RING.fetch_add(1, Ordering::SeqCst);
    // the phrase that sounds now does not run on into the call
    if !std::mem::take(&mut *RINGS.guard()).is_empty() {
        crate::cues::quiet();
    }
}

/// Rings for a call that comes in, and the quiet tone while this PC waits for an answer.
fn ring_for(ringing: &Value, call: &Value) {
    let quiet = ringing["muted"].as_bool().unwrap_or(false) || foolmoon_core::focus::mode().is_some();
    let waits = call["since"].as_u64() == Some(0);
    let (id, cue, every) = match (ringing["id"].as_str(), call["id"].as_str()) {
        (Some(r), _) if !quiet => (r, "ring", 2400),
        (_, Some(c)) if waits => (c, "calling", 3200),
        _ => {
            hush();
            // declined, or they gave up: said here, for MoonCall's window may not be open
            if COMES.swap(false, Ordering::SeqCst) && call.is_null() && !quiet && !settings::stored().call_hush {
                crate::cues::play("missed");
            }
            return;
        }
    };
    COMES.store(cue == "ring", Ordering::SeqCst);
    {
        let mut now = RINGS.guard();
        if *now == id {
            return;
        }
        *now = id.into();
    }
    let turn = RING.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        // the engine ends a call nobody answers; this only makes sure a ring never outlives it
        for _ in 0..20 {
            if RING.load(Ordering::SeqCst) != turn {
                return;
            }
            crate::cues::play(cue);
            let t0 = std::time::Instant::now();
            while t0.elapsed() < Duration::from_millis(every) {
                if RING.load(Ordering::SeqCst) != turn {
                    return;
                }
                std::thread::sleep(Duration::from_millis(60));
            }
        }
    });
}

/// The largest file that comes in without a question.
const WELCOME: u64 = 200 * 1024 * 1024;

/// Whether a file that was just offered is one the user said yes to beforehand: from a friend and not a group, not something
/// that runs or changes the PC, and not a large one.
fn is_welcome(v: &Value) -> bool {
    let (m, f) = (&v["msg"], &v["msg"]["file"]);
    let from = m["from"].as_str().unwrap_or_default();
    !from.is_empty() && v["conv"] == from && f["danger"] == false && f["way"] == "offered" && f["size"].as_u64().is_some_and(|n| n <= WELCOME)
}

/// A file offered while none may come in is turned down, and they are told.
fn refused(v: &Value) -> bool {
    let m = &v["msg"];
    if crate::veil::level() < crate::veil::Level::Crescent || m["from"].as_str().is_none_or(str::is_empty) || m["file"]["way"] != "offered" {
        return false;
    }
    let (Some(conv), Some(id)) = (v["conv"].as_str().map(String::from), m["id"].as_str().map(String::from)) else { return false };
    // not from in here: the engine is still telling about it
    std::thread::spawn(move || {
        let _ = does(Do::Cancel { conv, id });
    });
    true
}

fn welcome(v: &Value) {
    if !settings::stored().call_take || !is_welcome(v) {
        return;
    }
    let (Some(conv), Some(id)) = (v["conv"].as_str().map(String::from), v["msg"]["id"].as_str().map(String::from)) else { return };
    // not from in here: the engine is still telling about it
    std::thread::spawn(move || {
        let _ = does(Do::Take { conv, id });
    });
}

/// A message nobody is looking at shows in the notch, like those of other chat apps.
fn card(app: &AppHandle, v: &Value) {
    let m = &v["msg"];
    if m["call"]["kind"] == "missed" && !m["from"].as_str().unwrap_or_default().is_empty() {
        let who = v["room"].as_str().or(v["name"].as_str()).unwrap_or_default();
        crate::away::note(crate::away::Kind::Call, who, "MoonCall", "", v["conv"].as_str().map(String::from));
    }
    let looking = app.get_webview_window(LABEL).is_some_and(|w| w.is_focused().unwrap_or(false));
    if looking || v["muted"].as_bool().unwrap_or(false) || m["from"].as_str().unwrap_or_default().is_empty() || !m["call"].is_null() {
        return;
    }
    let tr = crate::tools::tr();
    let name = v["name"].as_str().unwrap_or_default();
    let gift = m["gift"]["kind"].as_str().map(|k| {
        let n = m["gift"]["name"].as_str().unwrap_or_default();
        match (k, tr) {
            ("focus", true) => format!("Birlikte odaklanmaya çağırıyor: {n}"),
            ("focus", false) => format!("Asks you to focus together: {n}"),
            ("song", true) => format!("Bir şarkı gönderdi: {n}"),
            ("song", false) => format!("Sent a song: {n}"),
            // (its name is what was said about it already: "Sesli mesaj · 0:12")
            ("voice", _) => n.to_string(),
            ("poll", true) => format!("Bir anket açtı: {n}"),
            ("poll", false) => format!("Started a poll: {n}"),
            (_, true) => format!("Sana bir hediye: {n}"),
            (_, false) => format!("A gift for you: {n}"),
        }
    });
    let text = match m["file"]["name"].as_str() {
        _ if gift.is_some() => gift.unwrap_or_default(),
        Some(f) if tr => format!("Bir dosya gönderiyor: {f}"),
        Some(f) => format!("Wants to send a file: {f}"),
        None => m["text"].as_str().unwrap_or_default().chars().take(400).collect(),
    };
    let from = match v["room"].as_str() {
        Some(r) => format!("{name} · {r}"),
        None => name.to_string(),
    };
    messages::from_call(app, &from, &text, v["conv"].as_str().unwrap_or_default());
}

/// Somebody put something into a pool, or came into a group with its code.
fn news(app: &AppHandle, v: &Value) {
    let looking = app.get_webview_window(LABEL).is_some_and(|w| w.is_focused().unwrap_or(false));
    if looking || v["muted"].as_bool().unwrap_or(false) {
        return;
    }
    let (name, conv) = (v["name"].as_str().unwrap_or_default(), v["conv"].as_str().unwrap_or_default());
    let from = v["room"].as_str().map(|r| if v["t"] == "room-in" { r.to_string() } else { format!("{name} · {r}") }).unwrap_or_else(|| name.to_string());
    let (item, more) = (v["item"].as_str().unwrap_or_default(), v["n"].as_u64().unwrap_or(1).saturating_sub(1));
    let text = match (v["t"] == "room-in", crate::tools::tr(), more) {
        (true, true, _) => format!("{name} katıldı"),
        (true, false, _) => format!("{name} joined"),
        (_, true, 0) => format!("Havuza koydu: {item}"),
        (_, true, n) => format!("Havuza koydu: {item} ve {n} şey daha"),
        (_, false, 0) => format!("Put into the pool: {item}"),
        (_, false, n) => format!("Put into the pool: {item} and {n} more"),
    };
    messages::from_call(app, &from, &text, conv);
}

/// Sends what was written in the notch's card.
pub fn reply(conv: &str, text: &str) -> Result<String, String> {
    let e = engine().ok_or("off")?;
    e.say(conv, text, None).map_err(|w| words(&w))?;
    e.read(conv);
    Ok(String::new())
}

/// Offers a file again (sent.rs: it was changed since).
pub fn offer(conv: &str, path: &str) -> Result<(), String> {
    does(Do::Offer { conv: conv.into(), path: path.into() }).map(drop).map_err(|w| words(&w))
}

/// What the conversation is called: the friend, or the group.
fn called(conv: &str) -> String {
    let s = engine().map(|e| e.snapshot()).unwrap_or_default();
    ["friends", "groups"].iter().filter_map(|k| s[k].as_array()).flatten().find(|x| x["id"] == conv).and_then(|x| x["nick"].as_str().filter(|n| !n.is_empty()).or(x["name"].as_str())).unwrap_or("MoonCall").to_string()
}

fn words(why: &str) -> String {
    let tr = crate::tools::tr();
    match why {
        "nobody" if tr => "Bu konuşmada artık kimse yok.".into(),
        "nobody" => "Nobody is in this conversation any more.".into(),
        w => w.into(),
    }
}

/// The page may use the microphone and the camera, and only in this window; nothing else asks.
fn let_it_hear(w: &tauri::WebviewWindow) {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    use webview2_com::PermissionRequestedEventHandler;
    use windows_core::Interface;
    let _ = w.with_webview(|page| unsafe {
        let Ok(v) = page.controller().CoreWebView2() else { return };
        let mut token = 0;
        let _ = v.add_PermissionRequested(
            &PermissionRequestedEventHandler::create(Box::new(|_, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                args.PermissionKind(&mut kind)?;
                if kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE || kind == COREWEBVIEW2_PERMISSION_KIND_CAMERA {
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
                    // not remembered: every FoolMoon window shares one profile
                    if let Ok(a) = args.cast::<ICoreWebView2PermissionRequestedEventArgs3>() {
                        a.SetSavesInProfile(false)?;
                    }
                }
                Ok(())
            })),
            &mut token,
        );
    });
}

/// Opens MoonCall, on a conversation when given.
pub fn open(app: &AppHandle, conv: Option<String>) -> Result<(), String> {
    let conv = conv.filter(|c| mooncall::store::plain_id(c));
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        if let Some(c) = conv {
            let _ = w.emit("call-show", c);
        }
        return Ok(());
    }
    use tauri::utils::config::WindowEffectsConfig;
    let url = match &conv {
        Some(c) => format!("call.html#{c}"),
        None => "call.html".into(),
    };
    let w = tauri::WebviewWindowBuilder::new(app, LABEL, tauri::WebviewUrl::App(url.into()))
        .title("MoonCall")
        .inner_size(1180.0, 760.0)
        .min_inner_size(720.0, 480.0)
        .center()
        .decorations(false) // (the page draws the title bar: ui/titlebar.ts)
        .theme(Some(tauri::Theme::Dark))
        .transparent(true)
        .effects(WindowEffectsConfig { effects: vec![crate::backdrop()], ..Default::default() })
        .build()
        .map_err(|e| e.to_string())?;
    crate::style_frame(&w, 0x0024_1d2a, 0x001a_1618);
    crate::callapp::dress(&w, &crate::callapp::CALL);
    let_it_hear(&w);
    let w2 = w.clone();
    w.on_window_event(move |e| match e {
        // the call's sound lives in this page: closed during a call, the window only steps aside
        tauri::WindowEvent::CloseRequested { api, .. } if in_call() => {
            api.prevent_close();
            let _ = w2.hide();
        }
        tauri::WindowEvent::Destroyed => {
            crate::panes::gone();
            *EARLY.guard() = Some(vec![]);
            *WAS.guard() = None;
        }
        tauri::WindowEvent::DragDrop(d) => {
            let v = match d {
                tauri::DragDropEvent::Enter { paths, position: p } => json!({"over": true, "n": paths.len(), "x": p.x, "y": p.y}),
                tauri::DragDropEvent::Over { position: p } => json!({"over": true, "x": p.x, "y": p.y}),
                tauri::DragDropEvent::Drop { paths, position: p } => json!({"over": false, "paths": crate::giving::keep(paths), "x": p.x, "y": p.y}),
                _ => json!({"over": false}),
            };
            let _ = w2.emit_to(LABEL, "call-drop", v);
        }
        _ => {}
    });
    Ok(())
}

/// How the window was before it became small: its place, its size, and whether it filled the screen.
type Was = (tauri::PhysicalPosition<i32>, tauri::PhysicalSize<u32>, bool);
static WAS: std::sync::Mutex<Option<Was>> = std::sync::Mutex::new(None);

/// The window with nothing but the call in it, small in the corner of its screen and over all others; and back as it was. `bar`:
/// lower, one line with the picture, the name and the buttons (a window of pieces: call/pieces.css).
#[tauri::command]
pub async fn call_small(app: AppHandle, on: bool, bar: Option<bool>) -> Result<(), String> {
    let Some(w) = app.get_webview_window(LABEL) else { return Ok(()) };
    let e = |e: tauri::Error| e.to_string();
    if !on {
        let Some((at, size, whole)) = WAS.guard().take() else { return Ok(()) };
        w.set_always_on_top(false).map_err(e)?;
        w.set_min_size(Some(tauri::LogicalSize::new(720.0, 480.0))).map_err(e)?;
        w.set_size(size).map_err(e)?;
        w.set_position(at).map_err(e)?;
        return if whole { w.maximize().map_err(e) } else { Ok(()) };
    }
    if WAS.guard().is_some() {
        return Ok(());
    }
    let whole = w.is_maximized().map_err(e)?;
    if whole {
        w.unmaximize().map_err(e)?;
    }
    let was = (w.outer_position().map_err(e)?, w.inner_size().map_err(e)?, whole);
    let k = w.scale_factor().map_err(e)?;
    *WAS.guard() = Some(was);
    // (from 190 on it is the small window again)
    let (wide, high, least) = if bar == Some(true) { (460.0, 116.0, (400.0, 116.0)) } else { (420.0, 280.0, (280.0, 190.0)) };
    w.set_min_size(Some(tauri::LogicalSize::new(least.0, least.1))).map_err(e)?;
    w.set_size(tauri::LogicalSize::new(wide, high)).map_err(e)?;
    w.set_always_on_top(true).map_err(e)?;
    if let Some(m) = w.current_monitor().map_err(e)? {
        let a = m.work_area();
        let (ww, wh, gap) = ((wide * k) as i32, (high * k) as i32, (18.0 * k) as i32);
        w.set_position(tauri::PhysicalPosition::new(a.position.x + a.size.width as i32 - ww - gap, a.position.y + a.size.height as i32 - wh - gap)).map_err(e)?;
    }
    Ok(())
}

pub(crate) fn in_call() -> bool {
    engine().is_some_and(|e| !e.snapshot()["call"].is_null())
}

/* ---------- commands ---------- */

/// What the pages ask of the engine.
#[derive(Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case")]
pub enum Do {
    Me { name: String, hue: u16 },
    Invite,
    InviteCancel { code: String },
    Join { code: String },
    JoinCancel { id: String },
    Nick { id: String, nick: String },
    Block { id: String, on: bool },
    Remove { id: String },
    Mute { conv: String, on: bool },
    Check { id: String },
    Say { conv: String, text: String, re: Option<String>, #[serde(default)] link: Option<mooncall::wire::Link> },
    Edit { conv: String, id: String, text: String },
    Forward { conv: String, id: String, to: Vec<String> },
    /// In one conversation, or in all of them.
    Find { conv: Option<String>, words: String },
    Since { conv: String, id: String },
    /// New messages go by themselves after so many seconds; 0: they stay.
    Fade { conv: String, secs: u64 },
    Later { conv: String, text: String, at: u64, re: Option<String> },
    LaterDrop { id: String },
    Unseen { on: bool },
    /// Friends are not told what was read.
    QuietRead { on: bool },
    /// Messages may wait on the server for a friend who is away.
    Post { on: bool },
    Links { on: bool },
    RoomAct { id: String, act: mooncall::wire::Act },
    Offer { conv: String, path: String },
    Take { conv: String, id: String },
    Cancel { conv: String, id: String },
    React { conv: String, id: String, emoji: String },
    Pin { conv: String, id: String, on: bool },
    Pins { conv: String },
    TakeBack { conv: String, id: String },
    Page { conv: String, before: Option<String> },
    Read { conv: String },
    Typing { conv: String },
    RoomNew { name: String, friends: Vec<String> },
    RoomMember { id: String, who: String, add: bool },
    RoomAnswer { id: String, yes: bool },
    RoomLeave { id: String },
    Start { conv: String },
    Answer { yes: bool },
    Leave,
    Rtc { peer: String, data: Value },
    RoomCode { id: String, new: bool },
    RoomCodeCancel { id: String },
    Status { mood: String, line: String, until: u64 },
    /// `pic` and `back` (base64) left out keep the picture, an empty one takes it away.
    Look { look: mooncall::look::Look, #[serde(default)] pic: Option<String>, #[serde(default)] back: Option<String> },
    /// Somebody's picture.
    Picture { id: String },
    Share {
        music: bool,
        focus: bool,
        #[serde(default)]
        play: bool,
    },
    /// Files from friends come in by themselves, or ask first.
    Welcome { on: bool },
    Cues { on: bool },
    Nudge { to: String, kind: String },
    /// Listen along with a friend, or stop.
    Hear { who: String, on: bool },
    /// Send away somebody who listens along here.
    HearNot { who: String },
    /// The song that plays here, as a card with a play button.
    GiveSong { conv: String },
    Give { conv: String, kind: String, name: String, code: String },
    Pool { conv: String },
    PoolAdd { conv: String, kind: String, name: String, about: String, what: String },
    PoolTake { conv: String, id: String },
    PoolStop { conv: String, id: String },
    PoolRemove { conv: String, id: String },
    PoolSeen { conv: String },
    /// The backup a server of one's own keeps: the key it opens with, and the second step.
    KeepKey,
    KeepSaved,
    KeepNewKey,
    KeepServer { code: String },
    KeepSecondNew,
    KeepSecondOn,
    KeepSecondOff,
    KeepPasskey { id: String, name: String, answer: String },
    KeepPasskeyOff { id: String },
    KeepHere,
}

/// Runs in the engine's own runtime: some of it starts work that goes on.
pub(crate) fn ask(what: Do) -> Result<Value, String> {
    does(what)
}

#[cfg_attr(test, allow(dead_code))]
pub fn names() -> Vec<(String, String)> {
    engine().map(|e| e.names()).unwrap_or_default()
}

pub fn friends() -> Vec<(String, String)> {
    engine().map(|e| e.friends()).unwrap_or_default()
}

pub fn online(id: &str) -> bool {
    engine().is_some_and(|e| e.here(id))
}

/// Whether a friend is here and what they are up to, in a sentence.
pub fn about(id: &str, name: &str) -> String {
    let t = crate::tools::t;
    let s = engine().map(|e| e.snapshot()).unwrap_or_default();
    let find = |k: &str| s[k].as_array().and_then(|l| l.iter().find(|x| x["id"] == id).cloned());
    if let Some(g) = find("groups") {
        let here = g["members"].as_array().map_or(0, |m| m.iter().filter(|m| !m["live"].is_null()).count());
        return if crate::tools::tr() { format!("{name}: {here} kişi çevrimiçi.") } else { format!("{name}: {here} online.") };
    }
    let Some(f) = find("friends").filter(|f| !f["live"].is_null()) else { return t(&format!("{name} şu an çevrimiçi değil."), &format!("{name} is not online right now.")) };
    let d = &f["status"]["doing"];
    let (a, b, line) = (d["a"].as_str().unwrap_or_default(), d["b"].as_str().unwrap_or_default(), f["status"]["line"].as_str().unwrap_or_default());
    match d["kind"].as_str() {
        Some("music") => {
            let song = if b.is_empty() { a.to_string() } else { format!("{b} – {a}") };
            t(&format!("{name} şunu dinliyor: {song}."), &format!("{name} is listening to {song}."))
        }
        Some("focus") => t(&format!("{name} odakta."), &format!("{name} is focusing.")),
        _ if !line.is_empty() => t(&format!("{name} çevrimiçi: “{line}”"), &format!("{name} is online: “{line}”")),
        _ => t(&format!("{name} çevrimiçi."), &format!("{name} is online.")),
    }
}

pub(crate) fn does(what: Do) -> Result<Value, String> {
    let (e, rt) = {
        let on = ON.guard();
        let on = on.as_ref().ok_or("off")?;
        (on.engine.clone(), on.rt.handle().clone())
    };
    let _in = rt.enter();
    let to = |v: Result<mooncall::store::Message, String>| v.map(|m| json!(m));
    Ok(match what {
        Do::Me { name, hue } => {
            e.set_me(&name, hue);
            crate::cloud::people::changed();
            Value::Null
        }
        Do::Invite => json!(e.invite()?),
        Do::InviteCancel { code } => json!(e.invite_cancel(&code)),
        Do::Join { code } => json!(e.join(&code)?),
        Do::JoinCancel { id } => json!(e.join_cancel(&id)),
        Do::Nick { id, nick } => json!(e.friend_nick(&id, &nick)),
        Do::Block { id, on } => json!(e.friend_block(&id, on)),
        Do::Remove { id } => json!(e.friend_remove(&id)),
        Do::Mute { conv, on } => json!(e.mute(&conv, on)),
        Do::Check { id } => json!(e.check_words(&id)),
        Do::Say { conv, text, re, link } => to(e.say_with(&conv, &text, re, link))?,
        Do::Edit { conv, id, text } => json!(e.reword(&conv, &id, &text)?),
        Do::Forward { conv, id, to } => {
            for c in to {
                e.forward(&conv, &id, &c)?;
            }
            Value::Null
        }
        Do::Find { conv, words } => json!(e.find(conv.as_deref(), &words, 200)),
        Do::Since { conv, id } => json!(e.since(&conv, &id)),
        Do::Fade { conv, secs } => json!(e.set_fade(&conv, secs)?),
        Do::Later { conv, text, at, re } => json!(e.later(&conv, &text, at, re)?),
        Do::LaterDrop { id } => json!(e.later_drop(&id)),
        Do::Unseen { on } => json!(e.set_unseen(on)),
        Do::QuietRead { on } => json!(e.set_quiet_read(on)),
        Do::Post { on } => {
            let mut s = settings::stored();
            s.call_post_off = !on;
            settings::set(s);
            json!(on)
        }
        Do::Links { on } => {
            let mut s = settings::stored();
            s.call_links_off = !on;
            settings::set(s);
            json!(on)
        }
        Do::RoomAct { id, act } => json!(e.room_act(&id, act)?),
        Do::Offer { conv, path } => {
            let path = crate::giving::ready(&path)?;
            let v = to(e.offer(&conv, &path))?;
            crate::sent::note(&path, &conv, &called(&conv));
            v
        }
        Do::Take { conv, id } => json!(e.take(&conv, &id)?),
        Do::Cancel { conv, id } => json!(e.file_cancel(&conv, &id)),
        Do::React { conv, id, emoji } => json!(e.react(&conv, &id, &emoji)),
        Do::Pin { conv, id, on } => json!(e.pin(&conv, &id, on)),
        Do::Pins { conv } => json!(e.pins(&conv)),
        Do::TakeBack { conv, id } => json!(e.take_back(&conv, &id)),
        Do::Page { conv, before } => json!(e.page(&conv, before.as_deref())),
        Do::Read { conv } => json!(e.read(&conv)),
        Do::Typing { conv } => json!(e.typing(&conv)),
        Do::RoomNew { name, friends } => json!(e.room_new(&name, &friends)?),
        Do::RoomMember { id, who, add } => json!(e.room_member(&id, &who, add)?),
        Do::RoomAnswer { id, yes } => json!(e.room_answer(&id, yes)),
        Do::RoomLeave { id } => json!(e.room_leave(&id)),
        Do::Start { conv } => json!(e.call_start(&conv)?),
        Do::Answer { yes } => json!(e.call_answer(yes)?),
        Do::Leave => json!(e.call_leave()),
        Do::Rtc { peer, data } => json!(e.rtc(&peer, data)?),
        Do::RoomCode { id, new } => json!(e.room_code(&id, new)?),
        Do::RoomCodeCancel { id } => json!(e.room_code_cancel(&id)),
        Do::Status { mood, line, until } => json!(e.set_status(&mood, &line, until)),
        Do::Look { look, pic, back } => {
            let b = |p: Option<String>| p.map(|p| crate::packs::b64_decode(&p).ok_or("picture")).transpose();
            e.set_look(look, b(pic)?, b(back)?)?;
            crate::cloud::people::changed();
            Value::Null
        }
        Do::Picture { id } => json!(e.picture(&id)),
        Do::Share { music, focus, play } => {
            let mut s = settings::stored();
            (s.call_music, s.call_focus, s.call_play) = (music, focus, play);
            settings::set(s);
            json!(e.set_doing(doing()))
        }
        Do::Welcome { on } => {
            let mut s = settings::stored();
            s.call_take = on;
            settings::set(s);
            json!(on)
        }
        Do::Cues { on } => {
            let mut s = settings::stored();
            s.call_hush = !on;
            settings::set(s);
            json!(on)
        }
        Do::Nudge { to, kind } => json!(e.nudge(&to, &kind)?),
        Do::Hear { who, on } => json!(crate::hear::along(&e, APP.get().ok_or("off")?, &who, on)?),
        Do::HearNot { who } => json!(crate::hear::drop_ear(&e, APP.get().ok_or("off")?, &who)),
        Do::GiveSong { conv } => {
            let (name, code) = crate::hear::card().ok_or("nothing")?;
            to(e.give(&conv, Gift { kind: "song".into(), name, code }))?
        }
        Do::Give { conv, kind, name, code } => to(e.give(&conv, Gift { kind, name, code }))?,
        Do::Pool { conv } => e.pool_list(&conv),
        Do::PoolAdd { conv, kind, name, about, what } if kind == "file" => {
            let what = crate::giving::ready(&what)?;
            json!(e.pool_add(&conv, &kind, &name, &about, &what)?)
        }
        Do::PoolAdd { conv, kind, name, about, what } => json!(e.pool_add(&conv, &kind, &name, &about, &what)?),
        Do::PoolTake { conv, id } => json!(e.pool_take(&conv, &id)?),
        Do::PoolStop { conv, id } => json!(e.pool_stop(&conv, &id)),
        Do::PoolRemove { conv, id } => json!(e.pool_remove(&conv, &id)?),
        Do::PoolSeen { conv } => json!(e.pool_seen(&conv)),
        Do::KeepKey => json!(e.keep_key()),
        Do::KeepSaved => json!(e.keep_saved_key()),
        Do::KeepNewKey => json!(e.keep_new_key()),
        Do::KeepServer { code } => json!(e.keep_server(&code)?),
        Do::KeepSecondNew => json!(e.keep_second_new()),
        Do::KeepSecondOn => json!(e.keep_second_on()?),
        Do::KeepSecondOff => json!(e.keep_second_off()),
        Do::KeepPasskey { id, name, answer } => json!(e.keep_passkey(&id, &name, &answer)?),
        Do::KeepPasskeyOff { id } => json!(e.keep_passkey_off(&id)),
        Do::KeepHere => json!(e.keep_here()),
    })
}

/// Looking for one's own backup on a PC that does not have it. Beside the engine, which may be off or somebody else's until then.
struct Looking {
    back: Arc<Back>,
    rt: Runtime,
}
static BACK: Mutex<Option<Looking>> = Mutex::new(None);

fn back_over() {
    let Some(b) = BACK.guard().take() else { return };
    b.rt.block_on(b.back.stop());
    b.rt.shutdown_timeout(Duration::from_millis(300));
}
fn looking<T>(f: impl FnOnce(&Back) -> Result<T, String>) -> Result<T, String> {
    let b = BACK.guard().as_ref().map(|b| (b.back.clone(), b.rt.handle().clone())).ok_or("off")?;
    let _in = b.1.enter();
    f(&b.0)
}

/// Starts looking with the personal key.
#[tauri::command]
pub async fn call_back_start(app: AppHandle, key: String) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        back_over();
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("mooncall-back").enable_all().build().map_err(|e| e.to_string())?;
        // the same helper servers this PC uses otherwise
        let ways = engine().map(|e| e.snapshot()["ways"].clone()).unwrap_or_default();
        let (helpers, own) = (serde_json::from_value(ways["helpers"].clone()).unwrap_or_default(), ways["own"].as_str().unwrap_or_default());
        let back = rt.block_on(Back::start(&key, helpers, own, Box::new(move |v| tell(&app, v))))?;
        let v = back.snapshot();
        *BACK.guard() = Some(Looking { back, rt });
        Ok(v)
    })
    .await
    .map_err(|e| e.to_string())?
}
#[tauri::command]
pub async fn call_back_state() -> Result<Value, String> {
    looking(|b| Ok(b.snapshot()))
}
/// Where else to look: a friend's invite code or a server's code.
#[tauri::command]
pub async fn call_back_code(code: String) -> Result<Value, String> {
    looking(|b| b.code(&code).map(|_| b.snapshot()))
}
#[tauri::command]
pub async fn call_back_stop() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(back_over).await.map_err(|e| e.to_string())
}
/// Fetches it, puts it in place and comes online with it. Says how many messages came back.
#[tauri::command]
pub async fn call_back_take(app: AppHandle, code: String, passkey: String, answer: String) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (b, rt) = BACK.guard().as_ref().map(|b| (b.back.clone(), b.rt.handle().clone())).ok_or("off")?;
        let got = rt.block_on(b.fetch(&Proof { code, passkey, answer }))?;
        drop(b);
        if in_call() {
            return Err("busy".into());
        }
        let was = settings::stored().call;
        stop();
        let n = got.put(&disk());
        if n.is_ok() {
            back_over();
        }
        // whichever it is now: the old one is still whole when that went wrong
        if n.is_ok() || was {
            turn(&app, true)?;
        }
        n
    })
    .await
    .map_err(|e| e.to_string())?
}

/// What an address that was just written leads to: looked at by this PC alone, so whoever reads it asks nobody.
#[tauri::command]
pub async fn call_link(url: String) -> Option<mooncall::wire::Link> {
    if settings::stored().call_links_off || crate::veil::level() >= crate::veil::Level::Half {
        return None;
    }
    tauri::async_runtime::spawn_blocking(move || {
        let (title, about, pic) = crate::cards::page_head(&url, 48 * 1024).ok()?;
        (!title.trim().is_empty()).then_some(mooncall::wire::Link { url, title, about, pic })
    })
    .await
    .ok()?
}

#[tauri::command]
pub fn call_caption_can() -> bool {
    crate::whisper::server_installed()
}

/// What was said, in words. The sound comes from the call's window (16 bits, 16 000 a second) and stays on this PC.
#[tauri::command]
pub async fn call_caption(sound: String) -> Option<String> {
    if sound.len() > 900_000 {
        return None;
    }
    let b = crate::packs::b64_decode(&sound)?;
    let s: Vec<f32> = b.as_chunks::<2>().0.iter().map(|c| f32::from(i16::from_le_bytes(*c)) / 32768.0).collect();
    tauri::async_runtime::spawn_blocking(move || crate::dictation::caption(&s)).await.ok()?
}

#[tauri::command]
pub async fn call_do(what: Do) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || does(what)).await.map_err(|e| e.to_string())?
}

/// The overview, or how it is set up while it is off.
#[tauri::command]
pub async fn call_state() -> Value {
    tauri::async_runtime::spawn_blocking(|| {
        let mut v = engine().map(|e| e.snapshot()).unwrap_or_else(|| json!({}));
        v["veil"] = json!(crate::veil::veil_get());
        v["on"] = json!(settings::stored().call);
        v["runs"] = json!(engine().is_some());
        v["folder"] = json!(downloads());
        let s = settings::stored();
        v["share"] = json!({"music": s.call_music, "focus": s.call_focus, "play": s.call_play});
        v["welcome"] = json!(s.call_take);
        v["cues"] = json!(!s.call_hush);
        v["links"] = json!(!s.call_links_off && crate::veil::level() < crate::veil::Level::Half);
        v["postOn"] = json!(!s.call_post_off);
        v["hearing"] = crate::hear::snapshot();
        v
    })
    .await
    .unwrap_or_default()
}

/// What a friend points at on the screen this PC shares. False when it is not known where that picture is; then it is only in
/// the call's own window.
#[tauri::command]
pub fn call_mark(on: crate::snap::marks::Shown, who: String, name: String, hue: u16, mark: crate::snap::marks::Put) -> bool {
    crate::snap::marks::put(&on, &who, &name, hue, mark)
}

/// The page listens from here on; what was said before is handed over.
#[tauri::command]
pub fn call_ready() -> Vec<Value> {
    EARLY.guard().take().unwrap_or_default()
}

#[tauri::command]
pub async fn call_switch(app: AppHandle, on: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || turn(&app, on)).await
    .map_err(|e| e.to_string())?
}

/// How PCs find each other; the engine starts again with it.
#[tauri::command]
pub async fn call_ways(app: AppHandle, helpers: Helpers, own: String, hide: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let e = engine().ok_or("off")?;
        if in_call() {
            return Err("busy".into());
        }
        e.set_ways(helpers, &own, hide)?;
        drop(e);
        stop();
        let r = start(&app);
        tell(&app, json!({"t": "state"}));
        r
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Where the page sends this friend's sound and picture.
#[tauri::command]
pub async fn call_media(peer: String) -> Result<(String, u16), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (e, rt) = {
            let on = ON.guard();
            let on = on.as_ref().ok_or("off")?;
            (on.engine.clone(), on.rt.handle().clone())
        };
        rt.block_on(e.media(&peer))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn call_open(app: AppHandle, conv: Option<String>) -> Result<(), String> {
    open(&app, conv)
}

/// Lets the user choose files to offer, as many as they mark; only what they pick here is offered.
#[tauri::command]
pub async fn call_pick(window: tauri::WebviewWindow) -> Vec<String> {
    let owner = window.hwnd().ok().filter(|_| window.label() == LABEL).map(|h| h.0 as isize).unwrap_or(0);
    let title = crate::tools::t("Gönderilecek dosyalar", "Files to send");
    tauri::async_runtime::spawn_blocking(move || crate::dialog::pick_files(owner, &title)).await.unwrap_or_default()
}

/// What Ctrl+V in the composer sends when no words were copied: files copied in Explorer, or a picture, kept as a file first.
#[tauri::command]
pub async fn call_paste() -> Vec<String> {
    pasted("MoonCall").await
}

/// The files copied in Explorer, or the picture that was copied, kept in Pictures\\FoolMoon under `who`.
pub(crate) async fn pasted(who: &'static str) -> Vec<String> {
    tauri::async_runtime::spawn_blocking(move || match crate::clipboard::things() {
        Some(crate::clipboard::Things::Files(l)) => l,
        Some(crate::clipboard::Things::Picture(png)) => {
            let dir = crate::tools::pictures().join("FoolMoon");
            let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            let p = dir.join(format!("{who} {ms}.png"));
            let kept = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&p, png));
            kept.map(|_| vec![p.display().to_string()]).unwrap_or_default()
        }
        None => vec![],
    })
    .await
    .unwrap_or_default()
}

/// A small picture of a photo or a film that was sent or came in.
#[tauri::command]
pub async fn call_thumb(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let p = std::path::Path::new(&path);
        let kind = p.extension()?.to_string_lossy().to_lowercase();
        let looks = ["png", "jpg", "jpeg", "webp", "bmp", "gif", "heic", "avif", "mp4", "mov", "mkv", "webm"].contains(&kind.as_str());
        (looks && p.is_absolute() && !path.starts_with(r"\\") && p.is_file()).then(|| crate::icons::render_name(&path, 480, false)).flatten().map(|png| crate::icons::data_url(&png))
    })
    .await
    .ok()?
}

/// A moving picture for the profile, cut and made small (gifs.rs). `kind`: pic, back.
#[tauri::command]
pub async fn call_gif(data: String, back: bool, x: f32, y: f32, zoom: f32) -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let b = crate::packs::b64_decode(&data).ok_or("picture")?;
        crate::gifs::small(&b, if back { (480, 180) } else { (160, 160) }, (x, y, zoom), mooncall::look::PICTURE).map(|b| mooncall::look::b64(&b)).ok_or_else(|| "picture".to_string())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Friends, conversations and this PC's key are never plain on disk: what an earlier version left so is sealed.
fn seal_files(d: &std::path::Path) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let p = e.path();
        if p.is_dir() {
            seal_files(&p);
        } else if p.extension().is_some_and(|x| x == "json") {
            vault::seal_old(&p);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_friends_harmless_small_file_comes_in_without_a_question() {
        let v = |from: &str, danger: bool, size: u64| json!({"t": "msg", "conv": "elif", "msg": {"id": "1", "from": from, "file": {"name": "a", "size": size, "way": "offered", "danger": danger}}});
        assert!(is_welcome(&v("elif", false, 5_000)));
        assert!(!is_welcome(&v("elif", true, 5_000)), "it could run");
        assert!(!is_welcome(&v("elif", false, WELCOME + 1)), "large");
        assert!(!is_welcome(&v("can", false, 5_000)), "from a group");
        assert!(!is_welcome(&v("", false, 5_000)), "one's own");
        assert!(!is_welcome(&json!({"t": "msg", "conv": "elif", "msg": {"id": "1", "from": "elif", "text": "x"}})), "no file");
    }
}

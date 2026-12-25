//! MoonPlay: the games of every shop on one screen. What is here and what was played is read from the shops' own files (shops.rs), so
//! nobody signs in anywhere; games are started, put on and taken off by the shop they came from. FoolMoon keeps how long the ones are
//! played that no shop counts, copies of the saves (saves.rs) and what a game costs where (prices.rs).

pub mod prices;
mod saves;
pub mod shelf;
mod shops;

use crate::games::norm;
use crate::tools::t;
use crate::Lock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const LABEL: &str = "play";

/// One game of one shop.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Item {
    /// The shop and its own name for the game: "steam:367520".
    pub id: String,
    pub name: String,
    pub store: &'static str,
    pub installed: bool,
    pub size: u64,
    /// Played altogether, in minutes, and when last (Unix seconds).
    pub minutes: u64,
    pub last: u64,
    pub page: String,
    /// Known only by a cover the shop keeps here: it may not be the user's.
    pub unsure: bool,
    #[serde(skip)]
    pub dir: PathBuf,
    #[serde(skip)]
    pub art: String,
    #[serde(skip)]
    pub launch: String,
    #[serde(skip)]
    pub args: Vec<String>,
    #[serde(skip)]
    pub get: String,
    #[serde(skip)]
    pub drop: String,
}

/// A download one of the shops is busy with.
#[derive(Clone, Debug, Serialize)]
pub struct Load {
    pub id: String,
    pub name: String,
    pub store: &'static str,
    pub total: u64,
    pub done: u64,
    pub state: &'static str,
    /// The shop does not say how far it is; this is measured on the disk.
    pub about: bool,
}

/* ---------- what is kept ---------- */

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Time {
    pub name: String,
    pub store: String,
    /// Counted by FoolMoon on this PC.
    pub minutes: f64,
    pub last: u64,
    /// Day (days since 1970, local) and minutes, the last ten weeks.
    pub days: BTreeMap<i64, f64>,
    /// What the account's other PCs counted.
    pub other: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    pub time: BTreeMap<String, Time>,
    pub places: BTreeMap<String, Vec<PathBuf>>,
    pub hidden: Vec<String>,
    pub fav: Vec<String>,
    pub wish: Vec<prices::Wish>,
    /// Saves are copied by themselves when a game closes.
    pub copies: bool,
}
impl Default for Kept {
    fn default() -> Self {
        Kept { time: Default::default(), places: Default::default(), hidden: vec![], fav: vec![], wish: vec![], copies: true }
    }
}

fn dir() -> PathBuf {
    crate::store::dir().join("play")
}
static KEPT: Mutex<Option<Kept>> = Mutex::new(None);
fn kept<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    let mut k = KEPT.guard();
    f(k.get_or_insert_with(|| crate::store::read_values(&dir().join("play.json")).unwrap_or_default()))
}
/// Changes what is kept, and writes it down.
fn change<R>(f: impl FnOnce(&mut Kept) -> R) -> R {
    kept(|k| {
        let r = f(k);
        let _ = std::fs::create_dir_all(dir());
        let _ = crate::store::write(&dir().join("play.json"), &serde_json::to_vec(k).unwrap_or_default());
        r
    })
}

/* ---------- the names Steam does not write down ---------- */

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Named {
    n: String,
    /// The end of its cover's address.
    #[serde(default)]
    a: String,
    /// A game, and not a tool, an add-on or a sound track.
    g: bool,
}
static NAMES: Mutex<Option<HashMap<String, Named>>> = Mutex::new(None);
fn names<R>(f: impl FnOnce(&mut HashMap<String, Named>) -> R) -> R {
    f(NAMES.guard().get_or_insert_with(|| crate::store::read(&dir().join("names.json")).unwrap_or_default()))
}
const STEAM_ART: &str = "https://shared.fastly.steamstatic.com/store_item_assets/";

fn named(v: &Value) -> Option<(String, Named)> {
    let id = v["id"].as_u64()?;
    let a = v["assets"]["library_capsule"].as_str().and_then(|f| Some(v["assets"]["asset_url_format"].as_str()?.replace("${FILENAME}", f))).unwrap_or_default();
    // (one that is not sold any more has no name there; it is not asked for again)
    Some((id.to_string(), Named { n: v["name"].as_str().unwrap_or_default().into(), a, g: v["type"].as_u64() == Some(0) && v["name"].is_string() }))
}

/// Asks Steam's shop what its numbers stand for; no account and no key is needed. `came` hears of each fifty that came.
fn learn(ids: Vec<String>, came: impl Fn()) {
    let mut failed = 0;
    for some in ids.chunks(50) {
        let got: Vec<_> = prices::steam_items(some, true).unwrap_or_default().iter().filter_map(named).collect();
        if got.is_empty() {
            failed += 1;
            if failed > 1 {
                break;
            }
            continue;
        }
        let b = names(|n| {
            n.extend(got);
            serde_json::to_vec(n).unwrap_or_default()
        });
        let _ = std::fs::create_dir_all(dir());
        let _ = crate::store::write(&dir().join("names.json"), &b);
        *LIB.guard() = None;
        came();
    }
}

/* ---------- the library ---------- */

static LIB: Mutex<Option<(Instant, Vec<Item>)>> = Mutex::new(None);

/// Everything the shops know, with the names, and with FoolMoon's own count.
fn library(fresh: Duration) -> Vec<Item> {
    if let Some((at, l)) = LIB.guard().as_ref() {
        if at.elapsed() < fresh {
            return l.clone();
        }
    }
    let mut loads = vec![];
    let mut all = shops::steam();
    names(|n| {
        all.retain_mut(|i| {
            let Some(w) = n.get(i.id.trim_start_matches("steam:")) else { return true };
            if i.name.is_empty() {
                i.name = w.n.clone();
            }
            if !w.a.is_empty() {
                i.art = format!("{STEAM_ART}{}", w.a);
            }
            // one that is not sold any more has no name; what is here is shown whatever the shop calls it
            i.installed || w.g
        })
    });
    all.extend(shops::epic(&mut loads));
    all.extend(shops::gog());
    all.extend(shops::others());
    all.sort_by(|a, b| a.id.cmp(&b.id));
    all.dedup_by(|a, b| a.id == b.id);
    *LIB.guard() = Some((Instant::now(), all.clone()));
    all
}

/// The longer of the two: Steam counts all of an account's PCs, FoolMoon this one and those of its account.
fn counted(i: &mut Item, t: &Time) {
    i.minutes = i.minutes.max((t.minutes + t.other.values().sum::<f64>()).round() as u64);
    i.last = i.last.max(t.last);
}

/// The local day a moment lies in, counted from 1970.
fn day(secs: u64) -> i64 {
    crate::intent::local_in(None, secs as i64 * 1000).div_euclid(86_400_000)
}
fn now() -> u64 {
    crate::notes::now() / 1000
}

fn view() -> Value {
    let mut all = library(Duration::from_secs(3));
    let missing: Vec<String> = all.iter().filter(|i| i.name.is_empty()).map(|i| i.id.trim_start_matches("steam:").to_string()).collect();
    let k = kept(|k| k.clone());
    for i in &mut all {
        i.unsure = i.store == "Steam" && !i.installed && i.minutes == 0 && i.last == 0;
        if let Some(t) = k.time.get(&i.id) {
            counted(i, t);
        }
    }
    // (what was played here and is gone from its shop's files keeps its hours, but there is nothing to press)
    let today = day(now());
    let week: Vec<f64> = (0..14).rev().map(|n| k.time.values().filter_map(|t| t.days.get(&(today - n))).sum::<f64>().round()).collect();
    let recent: BTreeMap<&String, f64> = k.time.iter().map(|(id, t)| (id, t.days.range(today - 13..).map(|d| d.1).sum::<f64>().round())).filter(|x| x.1 > 0.0).collect();
    all.retain(|i| !i.name.is_empty());
    all.sort_by_key(|i| norm(&i.name));
    let cache = crate::settings::stored();
    json!({ "games": all, "naming": missing.len(), "now": playing().map(|p| json!({"id": p.0, "name": p.1, "since": p.2})), "week": week, "recent": recent, "hidden": k.hidden, "fav": k.fav, "tools": NOT_PLAYED, "wish": k.wish, "copies": k.copies, "shared": cache.call_play, "friends": cache.call })
}

/* ---------- pictures ---------- */

/// A cover as the page shows it, small, and kept so that it is made once. `net`: it may be fetched.
fn cover(id: &str, art: &str) -> Option<Vec<u8>> {
    let at = dir().join("covers").join(format!("{}.jpg", &blake3::hash(format!("{id}|{art}").as_bytes()).to_hex()[..24]));
    if let Ok(b) = std::fs::read(&at) {
        return (!b.is_empty()).then_some(b);
    }
    let raw = id.strip_prefix("steam:").and_then(shops::steam_cover).and_then(|p| std::fs::read(p).ok()).or_else(|| art.starts_with("https://").then(|| prices::bytes(art, 8 << 20).ok()).flatten())?;
    let mut r = image::ImageReader::new(std::io::Cursor::new(raw)).with_guessed_format().ok()?;
    let mut lim = image::Limits::default();
    (lim.max_image_width, lim.max_image_height) = (Some(6000), Some(6000));
    r.limits(lim);
    let i = r.decode().ok()?;
    let i = if i.width() > 300 { i.thumbnail(300, 600) } else { i };
    let out = jpeg(&i)?;
    let _ = std::fs::create_dir_all(at.parent()?);
    let _ = crate::store::write(&at, &out);
    Some(out)
}
fn jpeg(i: &image::DynamicImage) -> Option<Vec<u8>> {
    let mut out = std::io::Cursor::new(vec![]);
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 84).encode_image(&i.to_rgb8()).ok()?;
    Some(out.into_inner())
}

/// How many of the wide pictures are kept; the ones made first go.
const HEROES: usize = 120;
/// The wide picture of a game, to fill the window with. Steam's own files have it for most of its games; for the rest, and for the games
/// of other shops that Steam sells too, its shop is asked once.
fn hero(id: &str, name: &str) -> Option<Vec<u8>> {
    let all = dir().join("heroes");
    let at = all.join(format!("{}.jpg", &blake3::hash(id.as_bytes()).to_hex()[..24]));
    if let Ok(b) = std::fs::read(&at) {
        return (!b.is_empty()).then_some(b);
    }
    let _ = std::fs::create_dir_all(&all);
    let raw = match id.strip_prefix("steam:").and_then(shops::steam_hero).and_then(|p| std::fs::read(p).ok()) {
        Some(b) => b,
        None => {
            // (no answer is asked for again; "there is none" is written down as an empty file)
            let none = || drop(crate::store::write(&at, b""));
            let n = match id.strip_prefix("steam:") {
                Some(n) => n.to_string(),
                None => shelf::steam_number(name).ok()?.or_else(|| {
                    none();
                    None
                })?,
            };
            let v = prices::steam_items(&[n], true).ok()?;
            let a = v.first().map(|v| &v["assets"])?;
            let Some(url) = a["library_hero"].as_str().and_then(|f| Some(format!("{STEAM_ART}{}", a["asset_url_format"].as_str()?.replace("${FILENAME}", f)))) else {
                none();
                return None;
            };
            prices::bytes(&url, 16 << 20).ok()?
        }
    };
    let mut r = image::ImageReader::new(std::io::Cursor::new(raw)).with_guessed_format().ok()?;
    let mut lim = image::Limits::default();
    (lim.max_image_width, lim.max_image_height) = (Some(6000), Some(6000));
    r.limits(lim);
    let i = r.decode().ok()?;
    let out = jpeg(&if i.width() > 1920 { i.thumbnail(1920, 1920) } else { i })?;
    let _ = crate::store::write(&at, &out);
    let mut old: Vec<_> = std::fs::read_dir(&all).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    if old.len() > HEROES {
        old.sort();
        for (_, p) in &old[..old.len() - HEROES] {
            let _ = std::fs::remove_file(p);
        }
    }
    Some(out)
}
fn data(b: Vec<u8>) -> String {
    format!("data:image/jpeg;base64,{}", mooncall::look::b64(&b))
}

/* ---------- what is being played ---------- */

static NOW: Mutex<Option<(String, String, u64)>> = Mutex::new(None);
/// Id, name, and since when (Unix ms).
pub fn playing() -> Option<(String, String, u64)> {
    NOW.guard().clone()
}

/// Programs that Steam sells beside its games and that run all day behind everything: they are in the library, but nobody plays them.
/// Wallpaper Engine, Lossless Scaling, OBS, Blender, Soundpad, Borderless Gaming, SteamVR, DisplayFusion, Live2DViewerEX, VTube Studio, FPS Monitor.
const NOT_PLAYED: [&str; 11] = ["steam:431960", "steam:993090", "steam:1905180", "steam:365670", "steam:629520", "steam:388080", "steam:250820", "steam:227260", "steam:616720", "steam:1325860", "steam:274920"];

/// The game a program belongs to: the one with the longest folder around it. Pure.
fn game_of<'a>(exe: &str, games: &'a [(String, String, String)]) -> Option<&'a (String, String, String)> {
    let e = exe.to_lowercase();
    let stem = Path::new(&e).file_stem()?.to_string_lossy().into_owned();
    if crate::games::NOT_GAME.contains(&stem.as_str()) || ["crash", "launcher", "unins", "setup", "redist", "report", "helper", "anticheat"].iter().any(|w| stem.contains(w)) {
        return None;
    }
    games.iter().filter(|g| e.strip_prefix(g.2.as_str()).is_some_and(|r| r.starts_with('\\'))).max_by_key(|g| g.2.len())
}

/// Puts the time since the last look onto a game. Pure.
fn add(t: &mut Time, name: &str, store: &str, minutes: f64, at: u64) {
    (t.name, t.store, t.last) = (name.into(), store.into(), at);
    t.minutes += minutes;
    let d = day(at);
    *t.days.entry(d).or_default() += minutes;
    t.days = t.days.split_off(&(d - 70));
}

/// Watches which game runs. Nothing runs here while no game is installed but a look every few minutes; a look itself is one list of
/// the running programs, and only those not seen before are asked for their path.
pub fn start(app: AppHandle) {
    let _ = std::thread::Builder::new().name("play".into()).spawn(move || {
        std::thread::sleep(Duration::from_secs(20));
        prices::watch(app.clone());
        let mut known: HashMap<u32, (String, Option<String>)> = HashMap::new();
        let mut read = Instant::now();
        let mut games: Vec<(String, String, String)> = vec![];
        let mut first = true;
        let mut tick = Instant::now();
        let mut unsaved = 0.0;
        loop {
            if first || read.elapsed() > Duration::from_secs(300) {
                games = library(Duration::from_secs(200)).into_iter().filter(|i| i.installed && i.dir.components().count() > 1 && !NOT_PLAYED.contains(&i.id.as_str())).map(|i| (i.id, i.name, i.dir.to_string_lossy().trim_end_matches('\\').to_lowercase())).collect();
                known.clear();
                (read, first) = (Instant::now(), false);
            }
            let run = if games.is_empty() { vec![] } else { crate::procs::processes() };
            let alive: HashSet<u32> = run.iter().map(|p| p.pid).collect();
            known.retain(|k, _| alive.contains(k));
            for p in run {
                // (a number can be given to another program)
                if known.get(&p.pid).is_none_or(|k| k.0 != p.exe) {
                    let g = crate::procs::exe_path(p.pid).and_then(|e| game_of(&e, &games).map(|g| g.0.clone()));
                    known.insert(p.pid, (p.exe, g));
                }
            }
            let live: HashSet<&String> = known.values().filter_map(|k| k.1.as_ref()).collect();
            let was = playing();
            // the one that runs already stays the one
            let id = was.as_ref().map(|w| &w.0).filter(|w| live.contains(w)).or_else(|| live.iter().min().copied()).cloned();
            // (a PC that slept did not play)
            let gone = tick.elapsed().as_secs_f64().min(40.0) / 60.0;
            tick = Instant::now();
            if let Some(w) = &was {
                let store = shop_of(&w.0);
                kept(|k| add(k.time.entry(w.0.clone()).or_default(), &w.1, store, gone, now()));
                unsaved += gone;
            }
            if was.as_ref().map(|w| &w.0) != id.as_ref() {
                *NOW.guard() = id.as_ref().and_then(|i| games.iter().find(|g| g.0 == *i)).map(|g| (g.0.clone(), g.1.clone(), crate::notes::now()));
                let _ = app.emit("play", json!({"t": "now"}));
                if let Some(w) = was {
                    unsaved = 99.0;
                    if kept(|k| k.copies) {
                        let a = app.clone();
                        // the game's last writes are let through first
                        std::thread::spawn(move || {
                            std::thread::sleep(Duration::from_secs(6));
                            if playing().is_none_or(|p| p.0 != w.0) && saves::copy(&w.0, "auto").is_ok() {
                                let _ = a.emit("play", json!({"t": "saved", "id": w.0}));
                            }
                        });
                    }
                }
            }
            if unsaved > 3.0 {
                change(|_| ());
                unsaved = 0.0;
            }
            std::thread::sleep(Duration::from_secs(if games.is_empty() { 300 } else { 15 }));
        }
    });
}
fn shop_of(id: &str) -> &'static str {
    match id.split(':').next().unwrap_or_default() {
        "steam" => "Steam",
        "epic" => "Epic",
        "gog" => "GOG",
        "ubisoft" => "Ubisoft",
        "ea" => "EA",
        "battlenet" => "Battle.net",
        "riot" => "Riot",
        "xbox" => "Xbox",
        "rockstar" => "Rockstar",
        "amazon" => "Amazon",
        _ => "itch",
    }
}

/// How much lies in a folder; links out of it are not followed, and it is not counted for longer than a second.
fn folder_size(d: &Path) -> u64 {
    let (t0, mut sum, mut todo) = (Instant::now(), 0, vec![d.to_path_buf()]);
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            match e.metadata() {
                Ok(m) if m.is_dir() && !m.is_symlink() => todo.push(e.path()),
                Ok(m) if m.is_file() => sum += m.len(),
                _ => {}
            }
        }
        if t0.elapsed() > Duration::from_secs(1) {
            break;
        }
    }
    sum
}

/* ---------- the window ---------- */

pub fn open(app: &AppHandle) -> Result<(), String> {
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        return Ok(());
    }
    use tauri::utils::config::WindowEffectsConfig;
    let w = tauri::WebviewWindowBuilder::new(app, LABEL, tauri::WebviewUrl::App("play.html".into()))
        .title("MoonPlay")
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
    crate::callapp::dress(&w, &crate::callapp::PLAY);
    Ok(())
}

/* ---------- what the page asks ---------- */

async fn away<R: Send + 'static>(f: impl FnOnce() -> Result<R, String> + Send + 'static) -> Result<R, String> {
    tauri::async_runtime::spawn_blocking(f).await.map_err(|e| e.to_string())?
}
fn find(id: &str) -> Result<Item, String> {
    library(Duration::from_secs(30)).into_iter().find(|i| i.id == id).ok_or_else(|| t("Bu oyun artık listede değil.", "This game is not in the list any more."))
}

#[tauri::command]
pub async fn play_open(app: AppHandle) -> Result<(), String> {
    open(&app)
}

/// The library. Names Steam does not write down are asked for beside it; "play" says when they are there.
#[tauri::command]
pub async fn play_list(app: AppHandle) -> Result<Value, String> {
    away(move || {
        let v = view();
        if v["naming"].as_u64() > Some(0) {
            static ONE: Mutex<Option<Instant>> = Mutex::new(None);
            let mut last = ONE.guard();
            // (without a connection it is not tried with every look)
            if last.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) {
                *last = Some(Instant::now());
                std::thread::spawn(move || {
                    let mut all: Vec<Item> = library(Duration::from_secs(30)).into_iter().filter(|i| i.name.is_empty()).collect();
                    // what was played last is on the first screen
                    all.sort_by_key(|i| std::cmp::Reverse(i.last));
                    learn(all.iter().map(|i| i.id.trim_start_matches("steam:").to_string()).collect(), || drop(app.emit("play", json!({"t": "names"}))));
                });
            }
        }
        Ok(v)
    })
    .await
}

#[tauri::command]
pub async fn play_cover(id: String) -> Result<Option<String>, String> {
    away(move || Ok(find(&id).ok().and_then(|i| cover(&i.id, &i.art)).map(data))).await
}
#[tauri::command]
pub async fn play_hero(id: String) -> Result<Option<String>, String> {
    away(move || Ok(find(&id).ok().and_then(|i| hero(&i.id, &i.name)).map(data))).await
}
/// A picture of a shop's page, by its address: as the shop has it, and not kept on the disk, for there is no end to the shops.
#[tauri::command]
pub async fn play_picture(url: String) -> Result<Option<String>, String> {
    away(move || {
        if !prices::known_host(&url) {
            return Ok(None);
        }
        let b = prices::bytes(&url, 8 << 20)?;
        let kind = match image::guess_format(&b) {
            Ok(image::ImageFormat::Jpeg) => "jpeg",
            Ok(image::ImageFormat::Png) => "png",
            Ok(image::ImageFormat::WebP) => "webp",
            _ => return Ok(None),
        };
        // (a large one is made smaller: hundreds of them stay in the window)
        if b.len() > 200_000 {
            let mut r = image::ImageReader::new(std::io::Cursor::new(&b)).with_guessed_format().map_err(|e| e.to_string())?;
            let mut lim = image::Limits::default();
            (lim.max_image_width, lim.max_image_height) = (Some(6000), Some(6000));
            r.limits(lim);
            let i = r.decode().map_err(|e| e.to_string())?;
            return Ok(jpeg(&if i.width() > 640 { i.thumbnail(640, 960) } else { i }).map(data));
        }
        Ok(Some(format!("data:image/{kind};base64,{}", mooncall::look::b64(&b))))
    })
    .await
}

fn go(target: &str, args: &[String], dir: &Path) -> Result<(), String> {
    if target.is_empty() {
        return Err(t("Bu mağaza bunu dışarıdan yaptırmıyor; kendi uygulamasından yapabilirsin.", "This shop does not let others do that; its own app can."));
    }
    if target.to_lowercase().ends_with(".exe") {
        let mut c = std::process::Command::new(target);
        if dir.is_dir() {
            c.current_dir(dir);
        }
        return c.args(args).spawn().map(drop).map_err(|e| e.to_string());
    }
    crate::shell::open(target, "open")
}

/// The shop's own page for a game it downloads.
pub fn show(id: &str) -> Result<(), String> {
    let i = find(id)?;
    go(if i.store == "Steam" { "steam://open/downloads" } else { &i.get }, &[], Path::new(""))
}

/// "show", "play", "install", "remove", "folder" or "page".
#[tauri::command]
pub async fn play_do(id: String, what: String) -> Result<(), String> {
    away(move || {
        let i = find(&id)?;
        match what.as_str() {
            "play" => go(&i.launch, &i.args, &i.dir),
            "show" => show(&id),
            "install" => go(&i.get, &[], Path::new("")),
            "remove" => go(&i.drop, &[], Path::new("")),
            "folder" if i.dir.is_dir() => crate::shell::reveal(&i.dir),
            "page" if i.page.starts_with("https://") => crate::shell::open_web(&i.page),
            _ => Err(t("Bunun için bir yer yok.", "There is nowhere to go for that.")),
        }?;
        if matches!(what.as_str(), "install" | "remove") {
            *LIB.guard() = None;
        }
        Ok(())
    })
    .await
}

/// `list`: "fav" or "hidden".
#[tauri::command]
pub async fn play_mark(id: String, list: String, on: bool) -> Result<(), String> {
    away(move || {
        change(|k| {
            let l = if list == "fav" { &mut k.fav } else { &mut k.hidden };
            l.retain(|x| *x != id);
            if on {
                l.push(id);
            }
        });
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn play_set(copies: Option<bool>, shared: Option<bool>) -> Result<(), String> {
    away(move || {
        if let Some(c) = copies {
            change(|k| k.copies = c);
        }
        if let Some(s) = shared {
            let mut now = crate::settings::stored();
            now.call_play = s;
            crate::settings::set(now);
        }
        Ok(())
    })
    .await
}

/// The downloads of the shops.
pub fn loads() -> Vec<Load> {
    let mut l = vec![];
    shops::steam_loads(&mut l);
    shops::epic(&mut l);
    l
}
#[tauri::command]
pub async fn play_loads() -> Result<Vec<Load>, String> {
    away(|| Ok(loads())).await
}

#[tauri::command]
pub async fn play_saves(id: String) -> Result<Value, String> {
    away(move || saves::list(&id)).await
}
#[tauri::command]
pub async fn play_save(id: String) -> Result<bool, String> {
    away(move || saves::copy(&id, "hand").map(|x| x.is_some())).await
}
#[tauri::command]
pub async fn play_restore(id: String, file: String) -> Result<(), String> {
    away(move || saves::restore(&id, &file)).await
}
#[tauri::command]
pub async fn play_save_drop(id: String, file: String) -> Result<(), String> {
    away(move || saves::forget(&id, &file)).await
}
/// The folders a game's saves lie in, chosen by hand; none goes back to the ones found.
#[tauri::command]
pub async fn play_place(id: String, dirs: Vec<PathBuf>) -> Result<(), String> {
    away(move || saves::choose(&id, dirs)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_belongs_to_the_game_around_it() {
        let g = |id: &str, d: &str| (id.to_string(), id.to_string(), d.to_string());
        let games = [g("a", r"d:\steam\steamapps\common\portal"), g("b", r"d:\steam\steamapps\common\portal 2"), g("c", r"d:\steam\steamapps\common\portal\mod")];
        let of = |e: &str| game_of(e, &games).map(|g| g.0.as_str());
        assert_eq!(of(r"D:\Steam\steamapps\common\Portal\hl2.exe"), Some("a"));
        assert_eq!(of(r"D:\Steam\steamapps\common\Portal 2\portal2.exe"), Some("b"));
        assert_eq!(of(r"D:\Steam\steamapps\common\Portal\mod\x.exe"), Some("c"));
        assert_eq!(of(r"D:\Steam\steamapps\common\Portal\UnityCrashHandler64.exe"), None);
        assert_eq!(of(r"D:\Steam\steam.exe"), None);
    }

    #[test]
    fn time_goes_onto_the_day_and_old_days_go() {
        let mut t = Time::default();
        let d0 = 100 * 86_400 + 40_000;
        add(&mut t, "Portal", "Steam", 2.0, d0);
        add(&mut t, "Portal", "Steam", 3.5, d0 + 60);
        assert_eq!((t.minutes, t.days.len(), t.days.values().sum::<f64>()), (5.5, 1, 5.5));
        add(&mut t, "Portal", "Steam", 1.0, d0 + 80 * 86_400);
        assert_eq!((t.minutes, t.days.len()), (6.5, 1), "the hours stay, the day does not");
        let mut i = Item { minutes: 4, ..Default::default() };
        t.other.insert("pc2".into(), 10.0);
        counted(&mut i, &t);
        assert_eq!(i.minutes, 17);
        i.minutes = 900;
        counted(&mut i, &t);
        assert_eq!(i.minutes, 900, "Steam's own count is the longer one");
    }

    #[test]
    fn steam_names_a_number() {
        let v = json!({"id": 367520, "type": 0, "name": "Hollow Knight", "assets": {"asset_url_format": "steam/apps/367520/${FILENAME}?t=1", "library_capsule": "ab/library_capsule.jpg"}});
        let (id, n) = named(&v).unwrap();
        assert_eq!((id.as_str(), n.a.as_str(), n.g), ("367520", "steam/apps/367520/ab/library_capsule.jpg?t=1", true));
        assert!(!named(&json!({"id": 5, "success": 15})).unwrap().1.g);
    }
}

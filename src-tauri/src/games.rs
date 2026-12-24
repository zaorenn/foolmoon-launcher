//! Games: what is installed through Epic, Steam and GOG, started through its own store (so
//! sign-in, updates and anti-cheat work as when the user starts it), and brought to its menu:
//! past the splash screens, "press any key" and the news pop-ups, ready to play. One call does
//! all of it, so even a small model can get a game ready while the user steps away, then read
//! and click its menus with the screen tools.

use crate::text::Fold;
use crate::tools::{reg_str, reg_subkeys};
use crate::Lock;
use serde_json::Value;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect};

#[derive(Clone, Debug, PartialEq)]
pub struct Game {
    pub name: String,
    pub store: &'static str,
    /// What opens it: the store's link, or the game's own exe.
    pub launch: String,
    /// Where it is installed: its windows belong to programs in here. Empty when not known.
    pub dir: PathBuf,
}

fn tr() -> bool {
    crate::tools::tr()
}
fn t(a: &str, b: &str) -> String {
    if tr() { a.into() } else { b.into() }
}

/* ---------- what is installed ---------- */

fn epic() -> Vec<Game> {
    let root = std::env::var("PROGRAMDATA").unwrap_or_else(|_| r"C:\ProgramData".into());
    let Ok(rd) = std::fs::read_dir(Path::new(&root).join(r"Epic\EpicGamesLauncher\Data\Manifests")) else { return vec![] };
    rd.flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("item")))
        .filter_map(|e| epic_item(&std::fs::read_to_string(e.path()).ok()?))
        .collect()
}

/// One Epic manifest. Engines, plug-ins, add-ons and unfinished installs are left out.
fn epic_item(text: &str) -> Option<Game> {
    let v: Value = serde_json::from_str(text).ok()?;
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    if v["bIsIncompleteInstall"].as_bool() == Some(true) || v["bIsApplication"].as_bool() == Some(false) {
        return None;
    }
    if v["AppCategories"].as_array().is_some_and(|c| !c.iter().any(|c| c.as_str() == Some("games"))) {
        return None;
    }
    let (name, ns, item, app) = (s("DisplayName"), s("CatalogNamespace"), s("CatalogItemId"), s("AppName"));
    let main = s("MainGameAppName");
    if name.is_empty() || app.is_empty() || (!main.is_empty() && main != app) {
        return None;
    }
    Some(Game { name, store: "Epic", launch: format!("com.epicgames.launcher://apps/{ns}%3A{item}%3A{app}?action=launch&silent=true"), dir: PathBuf::from(s("InstallLocation")) })
}

/// The quoted key/value pairs of Valve's KeyValues text (libraryfolders.vdf, appmanifest_*.acf).
pub(crate) fn vdf_pairs(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let mut parts = Vec::new();
        let mut cur: Option<String> = None;
        let mut chars = line.chars();
        while let Some(c) = chars.next() {
            match (c, cur.as_mut()) {
                ('"', None) => cur = Some(String::new()),
                ('"', Some(_)) => parts.push(cur.take().unwrap_or_default()),
                ('\\', Some(s)) => {
                    if let Some(n) = chars.next() {
                        s.push(n);
                    }
                }
                (c, Some(s)) => s.push(c),
                _ => {}
            }
        }
        if parts.len() == 2 {
            let v = parts.pop().unwrap_or_default();
            out.push((parts.pop().unwrap_or_default().fold(), v));
        }
    }
    out
}

/// Steam's own pieces that are installed like games but are not ones.
pub(crate) const STEAM_TOOLS: [&str; 7] = ["steamworks", "redistributable", "proton", "steam linux runtime", "steamvr", "dedicated server", "soundtrack"];

fn steam_app(text: &str, apps: &Path) -> Option<Game> {
    let kv = vdf_pairs(text);
    let get = |k: &str| kv.iter().find(|(key, _)| key == k).map(|(_, v)| v.clone()).unwrap_or_default();
    let (id, name, dir) = (get("appid"), get("name"), get("installdir"));
    let lower = name.fold();
    let installed = get("stateflags").parse::<u32>().map(|f| f & 4 != 0).unwrap_or(true);
    if id.is_empty() || name.is_empty() || !installed || STEAM_TOOLS.iter().any(|t| lower.contains(t)) {
        return None;
    }
    Some(Game { name, store: "Steam", launch: format!("steam://rungameid/{id}"), dir: apps.join("common").join(dir) })
}

pub(crate) fn steam_root() -> Option<PathBuf> {
    reg_str(HKEY_CURRENT_USER, r"Software\Valve\Steam", Some("SteamPath")).map(|r| PathBuf::from(r.replace('/', "\\")))
}
/// Every folder Steam puts games in.
pub(crate) fn steam_libs(root: &Path) -> Vec<PathBuf> {
    let mut libs = vec![root.to_path_buf()];
    if let Ok(vdf) = std::fs::read_to_string(root.join(r"steamapps\libraryfolders.vdf")) {
        for (k, v) in vdf_pairs(&vdf) {
            let p = PathBuf::from(v);
            if k == "path" && !libs.iter().any(|l| l.to_string_lossy().eq_ignore_ascii_case(&p.to_string_lossy())) {
                libs.push(p);
            }
        }
    }
    libs
}
fn steam() -> Vec<Game> {
    let libs = steam_root().map(|r| steam_libs(&r)).unwrap_or_default();
    let mut out = Vec::new();
    for lib in libs {
        let apps = lib.join("steamapps");
        let Ok(rd) = std::fs::read_dir(&apps) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().fold();
            if n.starts_with("appmanifest_") && n.ends_with(".acf") {
                if let Some(g) = std::fs::read_to_string(e.path()).ok().and_then(|t| steam_app(&t, &apps)) {
                    out.push(g);
                }
            }
        }
    }
    out
}

fn gog() -> Vec<Game> {
    let key = r"SOFTWARE\WOW6432Node\GOG.com\Games";
    reg_subkeys(HKEY_LOCAL_MACHINE, key)
        .into_iter()
        .filter_map(|id| {
            let k = format!(r"{key}\{id}");
            let name = reg_str(HKEY_LOCAL_MACHINE, &k, Some("gameName"))?;
            let exe = reg_str(HKEY_LOCAL_MACHINE, &k, Some("exe"))?;
            let dir = reg_str(HKEY_LOCAL_MACHINE, &k, Some("path")).map(PathBuf::from).or_else(|| Path::new(&exe).parent().map(Path::to_path_buf)).unwrap_or_default();
            Some(Game { name, store: "GOG", launch: exe, dir })
        })
        .collect()
}

static CACHE: Mutex<Option<(Instant, Vec<Game>)>> = Mutex::new(None);

/// Every installed game, by name; read again after a minute.
pub fn installed() -> Vec<Game> {
    if let Some((at, list)) = CACHE.guard().as_ref() {
        if at.elapsed() < Duration::from_secs(60) {
            return list.clone();
        }
    }
    let mut list: Vec<Game> = epic().into_iter().chain(steam()).chain(gog()).collect();
    list.sort_by_key(|g| norm(&g.name));
    list.dedup_by_key(|g| norm(&g.name));
    *CACHE.guard() = Some((Instant::now(), list.clone()));
    list
}

/// Lower case, Turkish letters folded, only letters, digits and single spaces.
pub fn norm(s: &str) -> String {
    let mut out = String::new();
    // "İ" lower-cases to "i" plus a combining dot, which is dropped like every other accent mark
    for c in s.chars().flat_map(char::to_lowercase).filter(|c| !('\u{300}'..='\u{36f}').contains(c)) {
        let c = match c {
            'ı' | 'i' | 'î' | 'ï' => 'i',
            'ş' => 's',
            'ğ' => 'g',
            'ü' | 'û' => 'u',
            'ö' | 'ô' => 'o',
            'ç' => 'c',
            'â' | 'à' | 'á' | 'ä' => 'a',
            'é' | 'è' | 'ê' => 'e',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with(' ') && !out.is_empty() {
            out.push(' ');
        }
    }
    out.trim_end().to_string()
}

/// What people call some games, as words of the game's name.
const ALIASES: [(&str, &str); 12] = [
    ("cs", "counter strike"),
    ("cs2", "counter strike 2"),
    ("csgo", "counter strike"),
    ("gta", "grand theft auto"),
    ("gta 5", "grand theft auto v"),
    ("gta v", "grand theft auto v"),
    ("rdr2", "red dead redemption 2"),
    ("lol", "league of legends"),
    ("valo", "valorant"),
    ("rl", "rocket league"),
    ("pubg", "pubg"),
    ("fn", "fortnite"),
];

/// The best match for a name the user said, if any: the whole name, its start, a part of it,
/// or all of its words.
pub fn pick<'a>(list: &'a [Game], query: &str) -> Option<&'a Game> {
    best(list, query).map(|(_, g)| g)
}

/// The game named `query` exactly (apostrophe endings and the usual short names aside), for the
/// quick path, which must not start the wrong one.
pub fn named<'a>(list: &'a [Game], query: &str) -> Option<&'a Game> {
    best(list, query).filter(|(r, _)| *r == 0).map(|(_, g)| g)
}

fn best<'a>(list: &'a [Game], query: &str) -> Option<(u8, &'a Game)> {
    // "Fortnite'ı", "CS2’yi": what follows the apostrophe is a Turkish suffix, not the name
    let bare: Vec<&str> = query.split_whitespace().map(|w| w.split(['\'', '’']).next().unwrap_or(w)).collect();
    let q = norm(&bare.join(" "));
    let q = ALIASES.iter().find(|(a, _)| *a == q).map(|(_, b)| b.to_string()).unwrap_or(q);
    if q.is_empty() {
        return None;
    }
    let words: Vec<&str> = q.split(' ').collect();
    let rank = |g: &Game| {
        let n = norm(&g.name);
        if n == q {
            Some(0)
        } else if n.starts_with(&q) {
            Some(1)
        } else if n.contains(&q) {
            Some(2)
        } else if words.iter().all(|w| n.split(' ').any(|x| x == *w)) {
            Some(3)
        } else {
            None
        }
    };
    list.iter().filter_map(|g| rank(g).map(|r| (r, g.name.len(), g))).min_by_key(|(r, l, _)| (*r, *l)).map(|(r, _, g)| (r, g))
}

pub fn list_text() -> String {
    let list = installed();
    if list.is_empty() {
        return t("Epic, Steam ya da GOG’dan kurulu oyun bulunamadı. Başka bir yerden kurulan oyun start_game ile adıyla yine açılabilir.", "No games installed through Epic, Steam or GOG were found. A game installed some other way can still be started by name with start_game.");
    }
    let lines: Vec<String> = list.iter().map(|g| format!("{} ({})", g.name, g.store)).collect();
    format!("{} ({}):\n{}", t("Kurulu oyunlar", "Installed games"), list.len(), lines.join("\n"))
}

/* ---------- starting one ---------- */

fn launch(g: &Game) -> Result<(), String> {
    if g.launch.fold().ends_with(".exe") {
        std::process::Command::new(&g.launch).current_dir(&g.dir).spawn().map(|_| ()).map_err(|e| format!("{}: {e}", g.name))
    } else {
        crate::shell::open(&g.launch, "open")
    }
}

/// Store apps, anti-cheat and crash reporters: their windows are never the game.
pub(crate) const NOT_GAME: [&str; 18] = [
    "epicgameslauncher", "steam", "steamwebhelper", "galaxyclient", "riotclientux", "riotclientservices", "battle.net", "eadesktop", "upc", "ubisoftconnect", "launcher", "easyanticheat", "easyanticheat_eos", "beservice", "crashreportclient", "unrealcefsubprocess", "explorer", "foolmoon",
];

fn stem(exe: &str) -> String {
    Path::new(exe).file_stem().map(|s| s.to_string_lossy().fold()).unwrap_or_default()
}

fn rect(hwnd: isize) -> RECT {
    let mut r = RECT::default();
    unsafe {
        let _ = GetWindowRect(HWND(hwnd as _), &mut r);
    }
    r
}

/// A picture of the part of the desktop a window covers, on whichever screen it is: what other
/// windows show around a game that isn't full screen is left out. The left and top it starts at
/// come with it.
fn shoot_window(hwnd: isize) -> Option<(crate::computer::Shot, i32, i32)> {
    let r = rect(hwnd);
    let (w, h) = (r.right - r.left, r.bottom - r.top);
    if w <= 50 || h <= 50 {
        return None;
    }
    crate::computer::capture_rect(r.left, r.top, w, h).ok().map(|s| (s, r.left, r.top))
}

/// The words on a window's picture, placed where they are on the desktop.
fn read_window(s: &crate::computer::Shot, left: i32, top: i32) -> Vec<Vec<crate::computer::Word>> {
    let mut lines = crate::computer::ocr(s).unwrap_or_default();
    for word in lines.iter_mut().flatten() {
        word.x += left as f64;
        word.y += top as f64;
    }
    lines
}

/// The game's own window: big, from a program in the game's folder, or (for a game started some
/// other way, or one with a launcher of its own) a big new window that is no store's.
fn game_window(g: &Game, before: &HashSet<isize>, any_new: bool) -> Option<crate::procs::Win> {
    let (sw, sh) = crate::computer::screen();
    let dir = g.dir.to_string_lossy().fold();
    let wins = crate::procs::windows();
    let big = |w: &crate::procs::Win| {
        let r = rect(w.hwnd);
        (r.right - r.left) * 100 >= sw * 45 && (r.bottom - r.top) * 100 >= sh * 45
    };
    let store = |w: &crate::procs::Win| NOT_GAME.contains(&stem(&w.exe).as_str());
    let own = wins.iter().find(|w| !dir.is_empty() && w.exe.fold().starts_with(&dir) && big(w) && !store(w));
    own.or_else(|| wins.iter().find(|w| any_new && !before.contains(&w.hwnd) && big(w) && !store(w))).cloned()
}

/// A frame that is all black: a game in exclusive full screen, which screenshots can't see.
fn black(s: &crate::computer::Shot) -> bool {
    let px = s.bgra.as_chunks::<4>().0.iter().step_by(97);
    let (mut lit, mut n) = (0usize, 0usize);
    for p in px {
        n += 1;
        if p[0] as u32 + p[1] as u32 + p[2] as u32 > 40 {
            lit += 1;
        }
    }
    n > 0 && lit * 100 < n
}

/// Menu labels that mean the game is ready to play: its main menu or lobby.
const READY: [&str; 34] = [
    "play", "oyna", "play now", "simdi oyna", "start", "baslat", "start game", "oyunu baslat", "new game", "yeni oyun", "continue game", "oyuna devam et", "load game", "oyun yukle", "single player", "singleplayer", "tek oyunculu",
    "multiplayer", "cok oyunculu", "campaign", "find match", "mac bul", "quick play", "hizli oyun", "lobby", "lobi", "item shop", "shop", "magaza", "locker", "dolap", "battle pass", "savas bileti", "matchmaking",
];
/// Labels every main menu has; two of them together mean a menu too.
const MENU: [&str; 18] = ["options", "settings", "ayarlar", "secenekler", "quit", "quit game", "exit", "exit game", "cikis", "oyundan cik", "credits", "emegi gecenler", "extras", "profile", "profil", "news", "haberler", "friends"];
/// "Press any key" and the like: a key gets past them.
const PROMPT: [&str; 12] = ["press any key", "press any button", "press enter", "press start", "press space", "click to continue", "click anywhere", "tap to continue", "herhangi bir tusa", "devam etmek icin", "baslamak icin", "enter tusuna"];
/// Buttons on news and offer pop-ups. Nothing that agrees to terms or buys anything.
const DISMISS: [&str; 18] = ["continue", "devam", "devam et", "close", "kapat", "skip", "atla", "ok", "okay", "tamam", "got it", "anladim", "not now", "simdi degil", "later", "daha sonra", "dismiss", "no thanks"];
/// What a store says while it can't start the game yet.
const STORE_BUSY: [&str; 8] = ["updating", "guncelleniyor", "downloading", "indiriliyor", "verifying", "dogrulaniyor", "installing", "yukleniyor"];
const SIGN_IN: [&str; 5] = ["sign in", "log in", "giris yap", "oturum ac", "login"];

enum Seen {
    Ready,
    Prompt,
    Dismiss(String),
    Nothing,
}

fn read_menu(lines: &[Vec<crate::computer::Word>]) -> Seen {
    let texts: Vec<(String, String)> = lines.iter().map(|l| {
        let raw = l.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
        (norm(&raw), raw)
    }).collect();
    if texts.iter().any(|(n, _)| PROMPT.iter().any(|p| n.contains(p))) {
        return Seen::Prompt;
    }
    let ready = texts.iter().filter(|(n, _)| READY.contains(&n.as_str())).count();
    let menu = texts.iter().filter(|(n, _)| MENU.contains(&n.as_str())).count();
    if ready > 0 || menu >= 2 {
        return Seen::Ready;
    }
    if let Some((_, raw)) = texts.iter().find(|(n, _)| DISMISS.contains(&n.as_str())) {
        return Seen::Dismiss(raw.clone());
    }
    Seen::Nothing
}

fn sleep_or_stop(d: Duration) -> bool {
    let end = Instant::now() + d;
    while Instant::now() < end {
        if crate::moon::cancelled() {
            return false;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    true
}

fn took(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 { t(&format!("{s} sn"), &format!("{s} s")) } else { t(&format!("{} dk {} sn", s / 60, s % 60), &format!("{} min {} s", s / 60, s % 60)) }
}

/// What the model hears at the end: where the game stands, what was got past, what the screen says.
fn finished(name: &str, how: &str, took_: Duration, passed: &[String], summary: &str) -> String {
    let skipped = if passed.is_empty() { String::new() } else { format!(" {}: {}.", t("Geçilen ekranlar", "Got past"), passed.join(", ")) };
    format!(
        "{name} {how} ({}).{skipped}\n{}:\n{summary}\n{}",
        took(took_),
        t("Ekrandaki yazılar", "Text on screen"),
        t("Menüde gezmek için click_text, bakmak için look_at_screen kullan.", "Use click_text to go through its menus and look_at_screen to look."),
    )
}

/// Starts a game and, with `wait`, stays with it until it shows its menu (at most `minutes`).
pub fn start(call_id: &str, name: &str, wait: bool, minutes: u64) -> Result<String, String> {
    let list = installed();
    let found = pick(&list, name).cloned();
    let before: HashSet<isize> = crate::procs::windows().iter().map(|w| w.hwnd).collect();
    let game = match found {
        Some(g) => {
            launch(&g)?;
            g
        }
        // not from a store we know: the Start menu may still have it (Minecraft, Riot, Battle.net...)
        None => {
            let apps = crate::moon::app().and_then(tauri::Manager::try_state::<std::sync::Arc<crate::apps::Apps>>);
            let Some(a) = apps.as_ref().and_then(|apps| apps.find(name)) else {
                let names: Vec<String> = list.iter().take(40).map(|g| g.name.clone()).collect();
                return Err(if names.is_empty() {
                    t(&format!("“{name}” adında bir oyun bulunamadı."), &format!("No game named “{name}” was found."))
                } else {
                    format!("{} “{name}”. {}: {}", t("Bulunamadı:", "Not found:"), t("Kurulu oyunlar", "Installed games"), names.join(", "))
                });
            };
            if let Some(apps) = apps.as_ref() {
                apps.launch(&a.id, false)?;
            }
            Game { name: a.name, store: "", launch: String::new(), dir: PathBuf::new() }
        }
    };
    let via = if game.store.is_empty() { String::new() } else { format!(" ({})", game.store) };
    if !wait {
        return Ok(t(&format!("{}{via} açılıyor.", game.name), &format!("Starting {}{via}.", game.name)));
    }
    // asked now, while the user is still here: on the way to the menu a key or a click may be needed
    let can_act = crate::computer::allow(call_id).is_ok();
    // said once when keys are held back for an anti-cheat that started with the game
    let mut told_blocked = false;
    crate::moon::tool_progress(call_id, &t(&format!("{}{via} açılıyor…", game.name), &format!("Starting {}{via}…", game.name)));
    let limit = Duration::from_secs(minutes.clamp(1, 15) * 60);
    let started = Instant::now();
    let mut window: Option<(isize, Instant)> = None;
    let mut passed: Vec<String> = Vec::new();
    let mut prompts = 0;
    let mut same = (String::new(), 0);
    let mut dark_since: Option<Instant> = None;
    let mut store_note = String::new();
    loop {
        if !sleep_or_stop(Duration::from_secs(2)) {
            return Err(t("Durduruldu.", "Stopped."));
        }
        let elapsed = started.elapsed();
        let any_new = game.dir.as_os_str().is_empty() || elapsed > Duration::from_secs(40);
        let Some(w) = game_window(&game, &before, any_new) else {
            window = None;
            // no game yet: the store may be updating it or want the user to sign in
            if elapsed > Duration::from_secs(30) && elapsed.as_secs() % 10 < 2 {
                if let Ok(lines) = crate::computer::capture_task().and_then(|s| crate::computer::ocr(&s)) {
                    let text = norm(&crate::computer::ocr_text(&lines, 200));
                    if SIGN_IN.iter().any(|s| text.contains(s)) && !text.contains(&norm(&game.name)) {
                        return Ok(t(
                            &format!("{} açılmadı: mağaza önce giriş yapılmasını istiyor. Kullanıcı giriş yapınca yeniden dene.", game.name),
                            &format!("{} did not start: the store wants the user to sign in first. Try again once they have.", game.name),
                        ));
                    }
                    if STORE_BUSY.iter().any(|s| text.contains(s)) {
                        store_note = t(" Mağaza oyunu güncelliyor ya da indiriyor gibi görünüyor.", " The store seems to be updating or downloading the game.");
                        crate::moon::tool_progress(call_id, &t("Mağaza oyunu güncelliyor…", "The store is updating the game…"));
                    }
                }
            }
            if elapsed > limit {
                return Ok(format!("{}{store_note}", t(&format!("{} {} içinde açılmadı.", game.name, took(limit)), &format!("{} did not open within {}.", game.name, took(limit)))));
            }
            continue;
        };
        let since = match window {
            Some((h, at)) if h == w.hwnd => at,
            _ => {
                window = Some((w.hwnd, Instant::now()));
                crate::moon::tool_progress(call_id, &t("Oyun açıldı, menüsü bekleniyor…", "The game is open, waiting for its menu…"));
                Instant::now()
            }
        };
        let up = since.elapsed();
        if up < Duration::from_secs(6) {
            continue;
        }
        let front = unsafe { GetForegroundWindow() }.0 as isize == w.hwnd;
        if !front && can_act {
            crate::procs::bring_front(w.hwnd);
        }
        let Some((shot, left, top)) = shoot_window(w.hwnd) else { continue };
        if black(&shot) {
            let at = *dark_since.get_or_insert_with(Instant::now);
            if at.elapsed() > Duration::from_secs(90) {
                return Ok(t(
                    &format!("{} açık ama tam ekran (exclusive) çalıştığı için ekranı görülemiyor; menüde olup olmadığını bilemiyorum. Oyunun görüntü ayarında “Pencereli tam ekran” seçilirse ekranı okuyabilirim.", game.name),
                    &format!("{} is open, but it runs in exclusive full screen, which screenshots can't see, so I can't tell whether it reached its menu. With “Windowed fullscreen” in its display settings I can read it.", game.name),
                ));
            }
            continue;
        }
        dark_since = None;
        let lines = read_window(&shot, left, top);
        let summary = crate::computer::ocr_text(&lines, 40);
        let done = |how: String, passed: &[String]| Ok(finished(&game.name, &how, started.elapsed(), passed, &summary));
        // The corner stop works here as in any screen work, and keys and clicks only go out while
        // the game itself is in front: an "OK" in some other window is not the game's.
        crate::computer::check()?;
        let blocked = crate::computer::input_blocked();
        if let (Some(why), false) = (&blocked, told_blocked) {
            told_blocked = true;
            crate::moon::tool_progress(call_id, why);
        }
        let can_press = can_act && blocked.is_none() && unsafe { GetForegroundWindow() }.0 as isize == w.hwnd;
        match read_menu(&lines) {
            Seen::Ready => return done(t("hazır, menüsünde", "is ready, at its menu"), &passed),
            Seen::Prompt if can_press && prompts < 6 => {
                prompts += 1;
                let key = ["enter", "space", "enter", "escape", "enter", "space"][prompts - 1];
                let _ = crate::computer::hotkey(key);
                if !passed.iter().any(|p| p.starts_with('“')) {
                    passed.push(t("“bir tuşa bas”", "“press any key”"));
                }
                crate::moon::tool_progress(call_id, &t("“Bir tuşa bas” ekranı geçiliyor…", "Getting past “press any key”…"));
                continue;
            }
            Seen::Dismiss(label) if can_press && prompts < 6 => {
                if let Some((x, y)) = crate::computer::find_text(&lines, &label, 1) {
                    prompts += 1;
                    crate::computer::click(x as i32, y as i32, "left", false);
                    passed.push(format!("“{label}”"));
                    crate::moon::tool_progress(call_id, &t(&format!("“{label}” geçildi…"), &format!("Pressed “{label}”…")));
                    continue;
                }
            }
            _ => {}
        }
        // A screen that stays the same for a while, long after the game opened, is its menu.
        let key = norm(&summary);
        if key == same.0 {
            same.1 += 1;
        } else {
            same = (key, 0);
        }
        if same.1 >= 5 && up > Duration::from_secs(45) && lines.len() >= 3 {
            return done(t("açık ve ekranı durdu, menüsünde görünüyor", "is open and its screen has settled, it looks like its menu"), &passed);
        }
        if started.elapsed() > limit {
            return done(t("açık ama menüsü henüz tanınmadı", "is open, but its menu wasn't recognised yet"), &passed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn g(name: &str) -> Game {
        Game { name: name.into(), store: "Steam", launch: String::new(), dir: PathBuf::new() }
    }

    #[test]
    fn finds_games_by_what_people_call_them() {
        let list = vec![g("Fortnite"), g("Counter-Strike 2"), g("Grand Theft Auto V"), g("Rocket League®"), g("Red Dead Redemption 2"), g("Fall Guys")];
        assert_eq!(pick(&list, "fortnite").map(|g| g.name.as_str()), Some("Fortnite"));
        assert_eq!(pick(&list, "Fortnite'ı").map(|g| g.name.as_str()), Some("Fortnite"), "a Turkish suffix is not part of the name");
        assert_eq!(pick(&list, "CS2’yi").map(|g| g.name.as_str()), Some("Counter-Strike 2"));
        assert_eq!(pick(&list, "FORTNİTE").map(|g| g.name.as_str()), Some("Fortnite"));
        assert_eq!(pick(&list, "cs2").map(|g| g.name.as_str()), Some("Counter-Strike 2"));
        assert_eq!(pick(&list, "gta 5").map(|g| g.name.as_str()), Some("Grand Theft Auto V"));
        assert_eq!(pick(&list, "rocket league").map(|g| g.name.as_str()), Some("Rocket League®"));
        assert_eq!(pick(&list, "red dead").map(|g| g.name.as_str()), Some("Red Dead Redemption 2"));
        assert!(pick(&list, "minecraft").is_none());
        assert!(pick(&list, "").is_none());
    }

    #[test]
    fn reads_store_manifests() {
        let epic = r#"{"DisplayName":"Fortnite","AppName":"Fortnite","CatalogNamespace":"fn","CatalogItemId":"4fe75bbc5a674f4f9b356b5c90567da5","InstallLocation":"C:\\Program Files\\Epic Games\\Fortnite","AppCategories":["public","games","applications"],"bIsIncompleteInstall":false}"#;
        let game = epic_item(epic).unwrap();
        assert_eq!(game.launch, "com.epicgames.launcher://apps/fn%3A4fe75bbc5a674f4f9b356b5c90567da5%3AFortnite?action=launch&silent=true");
        assert_eq!(game.dir, PathBuf::from(r"C:\Program Files\Epic Games\Fortnite"));
        assert!(epic_item(r#"{"DisplayName":"Unreal Engine","AppName":"UE_5.3","AppCategories":["engines"]}"#).is_none());
        assert!(epic_item(r#"{"DisplayName":"Fortnite","AppName":"Fortnite","AppCategories":["games"],"bIsIncompleteInstall":true}"#).is_none());
        let acf = "\"AppState\"\n{\n\t\"appid\"\t\t\"730\"\n\t\"name\"\t\t\"Counter-Strike 2\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"Counter-Strike Global Offensive\"\n}";
        let apps = Path::new(r"D:\SteamLibrary\steamapps");
        let cs = steam_app(acf, apps).unwrap();
        assert_eq!(cs.launch, "steam://rungameid/730");
        assert_eq!(cs.dir, PathBuf::from(r"D:\SteamLibrary\steamapps\common\Counter-Strike Global Offensive"));
        assert!(steam_app(&acf.replace("Counter-Strike 2", "Steamworks Common Redistributables"), apps).is_none());
        let vdf = "\"libraryfolders\"\n{\n\t\"0\"\n\t{\n\t\t\"path\"\t\t\"C:\\\\Program Files (x86)\\\\Steam\"\n\t}\n}";
        assert!(vdf_pairs(vdf).contains(&("path".into(), r"C:\Program Files (x86)\Steam".into())));
    }

    fn line(text: &str) -> Vec<crate::computer::Word> {
        text.split(' ').map(|w| crate::computer::Word { text: w.into(), x: 100.0, y: 100.0, w: 40.0, h: 16.0 }).collect()
    }

    #[test]
    fn tells_a_menu_from_a_prompt_and_a_pop_up() {
        assert!(matches!(read_menu(&[line("PLAY"), line("LOCKER"), line("ITEM SHOP")]), Seen::Ready));
        assert!(matches!(read_menu(&[line("OYNA"), line("LOBİ")]), Seen::Ready));
        assert!(matches!(read_menu(&[line("Continue"), line("Options"), line("Quit")]), Seen::Ready), "a main menu with Continue");
        assert!(matches!(read_menu(&[line("PRESS ANY KEY TO CONTINUE")]), Seen::Prompt));
        assert!(matches!(read_menu(&[line("Devam etmek için herhangi bir tuşa basın")]), Seen::Prompt));
        assert!(matches!(read_menu(&[line("New season, new rewards"), line("CLOSE")]), Seen::Dismiss(l) if l == "CLOSE"));
        assert!(matches!(read_menu(&[line("Loading"), line("Tip: build walls fast")]), Seen::Nothing));
        assert!(matches!(read_menu(&[line("I accept the terms"), line("ACCEPT")]), Seen::Nothing), "never agrees to anything");
    }
}

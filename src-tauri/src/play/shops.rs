//! What every game shop keeps on this PC about its games: which are here, which could be, how long they were played, and what is being
//! downloaded. Only their own files and the registry are read, so nobody signs in anywhere. Nothing of theirs is changed.

use super::Item;
use crate::games::{norm, steam_libs, steam_root, vdf_pairs, STEAM_TOOLS};
use crate::tools::{reg_str, reg_subkeys};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

fn env(k: &str) -> PathBuf {
    std::env::var_os(k).map(PathBuf::from).unwrap_or_default()
}
fn text(p: &Path) -> Option<String> {
    std::fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}
fn files(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect()
}
fn s(v: &Value) -> String {
    v.as_str().unwrap_or_default().to_string()
}

/* ---------- Steam ---------- */

/// Every block with a number for a name inside an "apps" block of Valve's text: what one user has done with each game.
fn app_blocks(text: &str) -> HashMap<u32, HashMap<String, String>> {
    let (mut out, mut path, mut next): (HashMap<u32, HashMap<String, String>>, Vec<String>, String) = Default::default();
    for line in text.lines() {
        match line.trim() {
            "{" => path.push(std::mem::take(&mut next)),
            "}" => {
                path.pop();
            }
            l if l.starts_with('"') => match vdf_pairs(l).pop() {
                Some((k, v)) => {
                    if let [.., apps, id] = path.as_slice() {
                        if let (true, Ok(id)) = (apps.eq_ignore_ascii_case("apps"), id.parse()) {
                            out.entry(id).or_default().insert(k, v);
                        }
                    }
                }
                None => next = l.trim_matches('"').to_string(),
            },
            _ => {}
        }
    }
    out
}

/// How far a download of Steam's is, out of its manifest. None when nothing goes on. Pure.
fn steam_load(kv: &HashMap<String, String>) -> Option<(&'static str, u64, u64)> {
    let n = |k: &str| kv.get(k).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
    let f = n("stateflags");
    let (total, done) = (n("bytestodownload"), n("bytesdownloaded"));
    const HERE: u64 = 4;
    const WANTED: u64 = 2;
    const PAUSED: u64 = 512;
    const LOADS: u64 = 0x10_0000;
    const PUTS: u64 = 0x20_0000 | 0x40_0000;
    if f & HERE != 0 && f & (WANTED | PAUSED | LOADS | PUTS) == 0 {
        return None;
    }
    // (being taken away is no download)
    if f & 0x800 != 0 {
        return None;
    }
    let state = if f & PUTS != 0 {
        "finishing"
    } else if f & PAUSED != 0 && f & LOADS == 0 {
        "paused"
    } else if total > 0 && done >= total {
        "finishing"
    } else if f & LOADS != 0 {
        "active"
    } else {
        "waiting"
    };
    Some((state, done.min(total), total))
}

/// The user of Steam on this PC who used it last.
fn steam_user(root: &Path) -> Option<PathBuf> {
    files(&root.join("userdata")).into_iter().filter(|p| p.file_name().is_some_and(|n| n != "0")).filter_map(|p| Some((std::fs::metadata(p.join(r"config\localconfig.vdf")).ok()?.modified().ok()?, p))).max().map(|x| x.1)
}
/// Where Steam keeps a game's saves for its own cloud.
pub fn steam_saves(id: &str) -> Option<PathBuf> {
    Some(steam_user(&steam_root()?)?.join(id).join("remote"))
}

/// The picture of a game that Steam has on this PC already.
pub fn steam_cover(id: &str) -> Option<PathBuf> {
    steam_picture(id, &["library_600x900.jpg", "library_capsule.jpg"])
}
/// The wide one, to fill a window with.
pub fn steam_hero(id: &str) -> Option<PathBuf> {
    steam_picture(id, &["library_hero.jpg"])
}
fn steam_picture(id: &str, names: &[&str]) -> Option<PathBuf> {
    let dir = steam_root()?.join(r"appcache\librarycache").join(id.parse::<u32>().ok()?.to_string());
    let is = |p: &PathBuf| p.file_name().is_some_and(|n| names.iter().any(|w| n.eq_ignore_ascii_case(w)));
    let near = files(&dir);
    near.iter().find(|p| is(p)).cloned().or_else(|| near.iter().filter(|p| p.is_dir()).flat_map(|p| files(p)).find(is))
}

/// What Steam wrote about each game it has on a disk: the number, the "steamapps" folder it is in, and the words.
fn manifests(root: &Path) -> Vec<(u32, PathBuf, HashMap<String, String>)> {
    let mut out = vec![];
    for lib in steam_libs(root) {
        let apps = lib.join("steamapps");
        for p in files(&apps) {
            let n = p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
            if !n.starts_with("appmanifest_") || !n.ends_with(".acf") {
                continue;
            }
            // only the first of a name counts: the blocks further down have words of the same name
            let mut kv = HashMap::new();
            for (k, v) in text(&p).map(|t| vdf_pairs(&t)).unwrap_or_default() {
                kv.entry(k).or_insert(v);
            }
            if let Some(id) = kv.get("appid").and_then(|v| v.parse().ok()) {
                out.push((id, apps.clone(), kv));
            }
        }
    }
    out
}
fn tool(name: &str) -> bool {
    name.is_empty() || STEAM_TOOLS.iter().any(|t| name.to_lowercase().contains(t))
}
pub fn steam_loads(loads: &mut Vec<super::Load>) {
    for (id, _, kv) in steam_root().map(|r| manifests(&r)).unwrap_or_default() {
        let name = kv.get("name").cloned().unwrap_or_default();
        if let (false, Some((state, done, total))) = (tool(&name), steam_load(&kv)) {
            loads.push(super::Load { id: format!("steam:{id}"), name, store: "Steam", total, done, state, about: false });
        }
    }
}

/// Steam's games. One without a name here is known by its number only (`names` gives it one).
pub fn steam() -> Vec<Item> {
    let Some(root) = steam_root() else { return vec![] };
    let played = steam_user(&root).and_then(|u| text(&u.join(r"config\localconfig.vdf"))).map(|t| app_blocks(&t)).unwrap_or_default();
    let mut out: HashMap<u32, Item> = HashMap::new();
    let mut tools = HashSet::new();
    for (id, apps, kv) in manifests(&root) {
        let get = |k: &str| kv.get(k).cloned().unwrap_or_default();
        let name = get("name");
        if tool(&name) {
            tools.insert(id);
            continue;
        }
        let here = get("stateflags").parse::<u32>().map_or(true, |f| f & 4 != 0);
        out.insert(id, Item { name, installed: here, dir: apps.join("common").join(get("installdir")), size: get("sizeondisk").parse().unwrap_or(0), ..steam_item(id) });
    }
    for id in played.iter().filter(|(_, b)| b.contains_key("playtime") || b.contains_key("lastplayed")).map(|(id, _)| *id) {
        if !tools.contains(&id) {
            out.entry(id).or_insert_with(|| steam_item(id));
        }
    }
    // what it has a cover of is in its library too
    for p in files(&root.join(r"appcache\librarycache")) {
        if let Some(id) = p.file_name().and_then(|n| n.to_str()).and_then(|n| n.parse::<u32>().ok()) {
            if !tools.contains(&id) && !out.contains_key(&id) && steam_cover(&id.to_string()).is_some() {
                out.insert(id, steam_item(id));
            }
        }
    }
    for (id, i) in &mut out {
        let n = |k: &str| played.get(id).and_then(|b| b.get(k)).and_then(|v| v.parse::<u64>().ok()).unwrap_or(0);
        (i.minutes, i.last) = (n("playtime"), n("lastplayed"));
    }
    out.into_values().collect()
}
fn steam_item(id: u32) -> Item {
    Item {
        id: format!("steam:{id}"),
        store: "Steam",
        launch: format!("steam://rungameid/{id}"),
        get: format!("steam://install/{id}"),
        drop: format!("steam://uninstall/{id}"),
        page: format!("https://store.steampowered.com/app/{id}"),
        ..Default::default()
    }
}

/* ---------- Epic ---------- */

/// What Epic's own list says of the games one has: name, picture, and the three names it knows each by. Pure.
fn epic_owned(b: &[u8]) -> Vec<Item> {
    let Some(list) = std::str::from_utf8(b).ok().and_then(|t| mooncall::look::unb64(t.trim())).and_then(|j| serde_json::from_slice::<Value>(&j).ok()) else { return vec![] };
    let is = |v: &Value, w: &str| v["categories"].as_array().is_some_and(|c| c.iter().any(|c| c["path"].as_str() == Some(w)));
    list.as_array()
        .into_iter()
        .flatten()
        .filter(|v| is(v, "games") && !is(v, "addons") && !is(v, "digitalextras") && v["mainGameItem"]["id"].as_str().is_none())
        .filter_map(|v| {
            let app = s(&v["releaseInfo"][0]["appId"]);
            let art = ["DieselGameBoxTall", "OfferImageTall", "DieselStoreFrontTall"].iter().find_map(|w| v["keyImages"].as_array()?.iter().find(|i| i["type"] == *w)).map(|i| s(&i["url"])).unwrap_or_default();
            (!app.is_empty() && v["title"].is_string()).then(|| Item { name: s(&v["title"]), art, ..epic_item(&s(&v["namespace"]), &s(&v["id"]), &app) })
        })
        .collect()
}
fn epic_item(ns: &str, item: &str, app: &str) -> Item {
    let at = format!("com.epicgames.launcher://apps/{ns}%3A{item}%3A{app}");
    Item { id: format!("epic:{app}"), store: "Epic", launch: format!("{at}?action=launch&silent=true"), get: format!("{at}?action=install"), drop: "com.epicgames.launcher://library".into(), ..Default::default() }
}

pub fn epic(loads: &mut Vec<super::Load>) -> Vec<Item> {
    let data = env("PROGRAMDATA").join(r"Epic\EpicGamesLauncher\Data");
    let mut out: HashMap<String, Item> = std::fs::read(data.join(r"Catalog\catcache.bin")).map(|b| epic_owned(&b)).unwrap_or_default().into_iter().map(|i| (i.id.clone(), i)).collect();
    for (p, pending) in files(&data.join("Manifests")).into_iter().map(|p| (p, false)).chain(files(&data.join(r"Manifests\Pending")).into_iter().map(|p| (p, true))) {
        let Some(v) = p.extension().is_some_and(|x| x.eq_ignore_ascii_case("item")).then(|| text(&p)).flatten().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        let half = pending || v["bIsIncompleteInstall"] == true;
        let (name, app, main) = (s(&v["DisplayName"]), s(&v["AppName"]), s(&v["MainGameAppName"]));
        let game = v["AppCategories"].as_array().is_none_or(|c| c.iter().any(|c| c.as_str() == Some("games")));
        if name.is_empty() || app.is_empty() || !game || v["bIsApplication"] == false || (!main.is_empty() && main != app) {
            continue;
        }
        let (dir, size) = (PathBuf::from(s(&v["InstallLocation"])), v["InstallSize"].as_u64().unwrap_or(0));
        if half {
            // (Epic writes nowhere how far it is: what lies in the folder already says it nearly)
            loads.push(super::Load { id: format!("epic:{app}"), name: name.clone(), store: "Epic", total: size, done: super::folder_size(&dir).min(size), state: "active", about: true });
        }
        let was = out.remove(&format!("epic:{app}")).unwrap_or_default();
        out.insert(format!("epic:{app}"), Item { name, art: was.art, installed: !half, dir, size, ..epic_item(&s(&v["CatalogNamespace"]), &s(&v["CatalogItemId"]), &app) });
    }
    out.into_values().collect()
}

/* ---------- GOG ---------- */

fn gog_item(id: &str) -> Item {
    Item { id: format!("gog:{id}"), store: "GOG", launch: format!("goggalaxy://runGame/{id}"), get: format!("goggalaxy://openGameView/{id}"), drop: format!("goggalaxy://openGameView/{id}"), ..Default::default() }
}
pub fn gog() -> Vec<Item> {
    let mut out: HashMap<String, Item> = HashMap::new();
    if let Ok(db) = crate::wpn::open(&env("PROGRAMDATA").join(r"GOG.com\Galaxy\storage\galaxy-2.0.db")) {
        // (Galaxy can list other shops' games as well; those are read from the shops themselves)
        let rows = db.rows(c"SELECT r.releaseKey, t.type, p.value FROM LibraryReleases r JOIN GamePieces p ON p.releaseKey = r.releaseKey JOIN GamePieceTypes t ON t.id = p.gamePieceTypeId WHERE r.releaseKey LIKE 'gog\\_%' ESCAPE '\\' AND t.type IN ('title','originalTitle','originalImages')", 3).unwrap_or_default();
        for r in rows {
            let id = r[0].trim_start_matches("gog_").to_string();
            let i = out.entry(id.clone()).or_insert_with(|| gog_item(&id));
            let v: Value = serde_json::from_str(&r[2]).unwrap_or_default();
            match r[1].as_str() {
                "originalImages" => i.art = s(&v["verticalCover"]),
                kind => {
                    if let Some(t) = v["title"].as_str().filter(|_| i.name.is_empty() || kind == "title") {
                        i.name = t.into();
                    }
                }
            }
        }
        for r in db.rows(c"SELECT releaseKey, minutesInGame FROM GameTimes WHERE releaseKey LIKE 'gog\\_%' ESCAPE '\\'", 2).unwrap_or_default() {
            if let Some(i) = out.get_mut(r[0].trim_start_matches("gog_")) {
                i.minutes = r[1].parse().unwrap_or(0);
            }
        }
    }
    let key = r"SOFTWARE\WOW6432Node\GOG.com\Games";
    for id in reg_subkeys(HKEY_LOCAL_MACHINE, key) {
        let get = |v: &str| reg_str(HKEY_LOCAL_MACHINE, &format!(r"{key}\{id}"), Some(v));
        // (an add-on names the game it belongs to)
        let (Some(name), Some(exe)) = (get("gameName"), get("exe")) else { continue };
        if get("dependsOn").is_some_and(|d| !d.is_empty()) {
            continue;
        }
        let i = out.entry(id.clone()).or_insert_with(|| gog_item(&id));
        i.name = name;
        i.installed = true;
        i.dir = get("path").map(PathBuf::from).or_else(|| Path::new(&exe).parent().map(Path::to_path_buf)).unwrap_or_default();
        i.launch = exe;
    }
    out.into_values().filter(|i| !i.name.is_empty()).collect()
}

/* ---------- the others ---------- */

/// What Windows lists under "installed apps": key, name, folder and what takes it away.
fn uninstalls() -> Vec<(String, String, PathBuf, String)> {
    let mut out = vec![];
    for (root, key) in [(HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall"), (HKEY_LOCAL_MACHINE, r"SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall"), (HKEY_CURRENT_USER, r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall")] {
        for k in reg_subkeys(root, key) {
            let get = |v: &str| reg_str(root, &format!(r"{key}\{k}"), Some(v)).unwrap_or_default();
            let name = get("DisplayName");
            if !name.is_empty() {
                out.push((k.clone(), name, PathBuf::from(get("InstallLocation").trim_matches('"')), get("UninstallString")));
            }
        }
    }
    out
}

fn ubisoft(un: &[(String, String, PathBuf, String)]) -> Vec<Item> {
    let key = r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs";
    reg_subkeys(HKEY_LOCAL_MACHINE, key)
        .into_iter()
        .filter_map(|id| {
            let dir = PathBuf::from(reg_str(HKEY_LOCAL_MACHINE, &format!(r"{key}\{id}"), Some("InstallDir"))?.replace('/', "\\"));
            let name = un.iter().find(|u| u.0 == format!("Uplay Install {id}")).map(|u| u.1.clone()).or_else(|| Some(dir.file_name()?.to_string_lossy().into_owned()))?;
            Some(Item { id: format!("ubisoft:{id}"), name, store: "Ubisoft", installed: dir.is_dir(), launch: format!("uplay://launch/{id}/0"), get: format!("uplay://launch/{id}/0"), drop: format!("uplay://uninstall/{id}"), dir, ..Default::default() })
        })
        .filter(|i| i.installed)
        .collect()
}

/// The numbers EA knows a game by, out of the file beside it. Pure.
fn ea_ids(xml: &str) -> Vec<String> {
    xml.split("<contentID>").skip(1).filter_map(|p| p.split("</contentID>").next()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-:".contains(c))).collect()
}
fn ea() -> Vec<Item> {
    [r"SOFTWARE\WOW6432Node\EA Games", r"SOFTWARE\EA Games", r"SOFTWARE\WOW6432Node\Electronic Arts", r"SOFTWARE\WOW6432Node\Origin Games"]
        .iter()
        .flat_map(|key| reg_subkeys(HKEY_LOCAL_MACHINE, key).into_iter().map(move |k| (format!(r"{key}\{k}"), k)))
        .filter_map(|(key, k)| {
            let dir = PathBuf::from(["Install Dir", "InstallDir"].iter().find_map(|v| reg_str(HKEY_LOCAL_MACHINE, &key, Some(v)))?);
            let ids = ea_ids(&text(&dir.join(r"__Installer\installerdata.xml"))?);
            let name = reg_str(HKEY_LOCAL_MACHINE, &key, Some("DisplayName")).unwrap_or(k);
            let first = ids.first()?.clone();
            Some(Item { id: format!("ea:{first}"), name, store: "EA", installed: true, launch: format!("origin2://game/launch?offerIds={}", ids.join(",")), drop: "ms-settings:appsfeatures".into(), dir, ..Default::default() })
        })
        .collect()
}

/// How the Battle.net app is told which game to start, by a piece of its name.
const BLIZZARD: [(&str, &str); 13] = [
    ("overwatch", "Pro"), ("world of warcraft classic", "WoWC"), ("world of warcraft", "WoW"), ("diablo iv", "Fen"), ("diablo iii", "D3"), ("diablo ii", "OSI"), ("diablo immortal", "ANBS"),
    ("hearthstone", "WTCG"), ("heroes of the storm", "Hero"), ("starcraft ii", "S2"), ("starcraft", "S1"), ("warcraft iii", "W3"), ("call of duty", "AUKS"),
];
fn blizzard(un: &[(String, String, PathBuf, String)]) -> Vec<Item> {
    let Some(app) = un.iter().find(|u| u.1 == "Battle.net").map(|u| u.2.join("Battle.net.exe")) else { return vec![] };
    un.iter()
        .filter(|u| u.1 != "Battle.net" && u.3.to_lowercase().contains(r"battle.net\agent"))
        .filter_map(|u| {
            let code = BLIZZARD.iter().find(|b| u.1.to_lowercase().contains(b.0))?.1;
            Some(Item { id: format!("battlenet:{code}"), name: u.1.clone(), store: "Battle.net", installed: u.2.is_dir(), launch: app.to_string_lossy().into_owned(), args: vec![format!("--exec=launch {code}")], drop: "ms-settings:appsfeatures".into(), dir: u.2.clone(), ..Default::default() })
        })
        .filter(|i| i.installed)
        .collect()
}

/// A value of one line of Riot's settings: `product_install_full_path: "C:/…"`. Pure.
fn yaml(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| l.trim().strip_prefix(key)?.strip_prefix(':')).map(|v| v.trim().trim_matches('"').to_string()).filter(|v| !v.is_empty())
}
fn riot() -> Vec<Item> {
    let root = env("PROGRAMDATA").join("Riot Games");
    let Some(client) = text(&root.join("RiotClientInstalls.json")).and_then(|t| serde_json::from_str::<Value>(&t).ok()).map(|v| s(&v["rc_default"]).replace('/', "\\")).filter(|c| !c.is_empty()) else { return vec![] };
    files(&root.join("Metadata"))
        .into_iter()
        .filter_map(|p| {
            let dir_name = p.file_name()?.to_string_lossy().into_owned();
            let (product, line) = dir_name.split_once('.')?;
            let dir = PathBuf::from(yaml(&text(&p.join(format!("{dir_name}.product_settings.yaml")))?, "product_install_full_path")?.replace('/', "\\"));
            let name = match product { "valorant" => "VALORANT", "league_of_legends" => "League of Legends", "bacon" => "Legends of Runeterra", "lion" => "2XKO", _ => return None };
            Some(Item { id: format!("riot:{product}"), name: name.into(), store: "Riot", installed: dir.is_dir(), launch: client.clone(), args: vec![format!("--launch-product={product}"), format!("--launch-patchline={line}")], drop: "ms-settings:appsfeatures".into(), dir, ..Default::default() })
        })
        .filter(|i| i.installed)
        .collect()
}

/// The folder a drive's Xbox games lie in, out of its `.GamingRoot`. Pure.
fn gaming_root(b: &[u8]) -> Option<String> {
    let rest = b.strip_prefix(b"RGBX")?.get(4..)?;
    let w: Vec<u16> = rest.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|c| *c != 0).collect();
    Some(String::from_utf16_lossy(&w)).filter(|s| !s.is_empty() && !s.contains(".."))
}
/// The value of an XML attribute, wherever it is first. Pure.
fn attr(xml: &str, name: &str) -> Option<String> {
    let at = xml.split(&format!("{name}=\"")).nth(1)?;
    Some(crate::wpn::unescape(&at[..at.find('"')?])).filter(|v| !v.is_empty())
}
fn xbox() -> Vec<Item> {
    ('C'..='Z')
        .map(|d| PathBuf::from(format!(r"{d}:\")))
        .filter_map(|d| Some(d.join(gaming_root(&std::fs::read(d.join(".GamingRoot")).ok()?)?)))
        .flat_map(|d| files(&d))
        .filter_map(|p| {
            let dir = p.join("Content");
            let xml = text(&dir.join("MicrosoftGame.config"))?;
            // (a name can stand for a line in the game's own list of words; then the folder's does)
            let name = attr(&xml, "DefaultDisplayName").filter(|n| !n.starts_with("ms-resource")).or_else(|| Some(p.file_name()?.to_string_lossy().into_owned()))?;
            let id = attr(&xml, "StoreId").or_else(|| xml.split("<StoreId>").nth(1)?.split('<').next().map(str::to_string)).unwrap_or_else(|| norm(&name).replace(' ', "-"));
            let page = if id.starts_with('9') { format!("https://www.xbox.com/games/store/-/{id}") } else { String::new() };
            Some(Item { id: format!("xbox:{id}"), name, store: "Xbox", installed: true, launch: dir.join("gamelaunchhelper.exe").to_string_lossy().into_owned(), drop: "ms-settings:appsfeatures".into(), page, dir, ..Default::default() })
        })
        .collect()
}

fn rockstar() -> Vec<Item> {
    let key = r"SOFTWARE\WOW6432Node\Rockstar Games";
    let get = |k: &str| reg_str(HKEY_LOCAL_MACHINE, &format!(r"{key}\{k}"), Some("InstallFolder")).map(PathBuf::from);
    let Some(app) = get("Launcher").map(|d| d.join("Launcher.exe")) else { return vec![] };
    reg_subkeys(HKEY_LOCAL_MACHINE, key)
        .into_iter()
        .filter(|k| !matches!(k.as_str(), "Launcher" | "Rockstar Games Social Club" | "Rockstar Games Launcher"))
        .filter_map(|k| {
            let dir = get(&k)?;
            Some(Item { id: format!("rockstar:{}", norm(&k).replace(' ', "-")), name: k, store: "Rockstar", installed: dir.is_dir(), launch: app.to_string_lossy().into_owned(), args: vec!["-launchTitleInFolder".into(), dir.to_string_lossy().into_owned()], drop: "ms-settings:appsfeatures".into(), dir, ..Default::default() })
        })
        .filter(|i| i.installed)
        .collect()
}

fn amazon() -> Vec<Item> {
    let Ok(db) = crate::wpn::open(&env("LOCALAPPDATA").join(r"Amazon Games\Data\Games\Sql\GameInstallInfo.sqlite")) else { return vec![] };
    let rows = db.rows(c"SELECT Id, ProductTitle, InstallDirectory FROM DbSet WHERE Installed = 1", 3).unwrap_or_default();
    rows.into_iter().map(|r| Item { id: format!("amazon:{}", r[0]), name: r[1].clone(), store: "Amazon", installed: true, launch: format!("amazon-games://play/{}", r[0]), drop: "ms-settings:appsfeatures".into(), dir: r[2].clone().into(), ..Default::default() }).collect()
}

fn itch() -> Vec<Item> {
    let Ok(db) = crate::wpn::open(&env("APPDATA").join(r"itch\db\butler.db")) else { return vec![] };
    let rows = db.rows(c"SELECT g.id, g.title, COALESCE(g.cover_url,''), COALESCE(MAX(c.id),''), g.url FROM games g LEFT JOIN caves c ON c.game_id = g.id LEFT JOIN download_keys k ON k.game_id = g.id WHERE c.id IS NOT NULL OR k.id IS NOT NULL GROUP BY g.id", 5).unwrap_or_default();
    rows.into_iter()
        .map(|r| {
            let at = format!("itch://games/{}", r[0]);
            Item { id: format!("itch:{}", r[0]), name: r[1].clone(), store: "itch", installed: !r[3].is_empty(), launch: if r[3].is_empty() { at.clone() } else { format!("itch://caves/{}/launch", r[3]) }, get: at.clone(), drop: at, art: r[2].clone(), page: r[4].clone(), ..Default::default() }
        })
        .collect()
}

pub fn others() -> Vec<Item> {
    let un = uninstalls();
    [ubisoft(&un), ea(), blizzard(&un), riot(), xbox(), rockstar(), amazon(), itch()].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steam_tells_how_long_each_game_was_played() {
        let t = "\"UserLocalConfigStore\"\n{\n\t\"friends\"\n\t{\n\t\t\"123\"\n\t\t{\n\t\t\t\"name\"\t\t\"x\"\n\t\t}\n\t}\n\t\"Software\"\n\t{\n\t\t\"Valve\"\n\t\t{\n\t\t\t\"Steam\"\n\t\t\t{\n\t\t\t\t\"apps\"\n\t\t\t\t{\n\t\t\t\t\t\"218\"\n\t\t\t\t\t{\n\t\t\t\t\t\t\"LastPlayed\"\t\t\"1633818666\"\n\t\t\t\t\t\t\"Playtime\"\t\t\"62\"\n\t\t\t\t\t\t\"cloud\"\n\t\t\t\t\t\t{\n\t\t\t\t\t\t\t\"quota\"\t\t\"9\"\n\t\t\t\t\t\t}\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n";
        let b = app_blocks(t);
        assert_eq!(b.len(), 1);
        assert_eq!((b[&218]["playtime"].as_str(), b[&218].contains_key("quota")), ("62", false));
    }

    #[test]
    fn a_download_of_steams_is_told_from_a_game_that_is_here() {
        let of = |f: u64, done: u64, total: u64| steam_load(&HashMap::from([("stateflags".to_string(), f.to_string()), ("bytesdownloaded".into(), done.to_string()), ("bytestodownload".into(), total.to_string())]));
        assert_eq!(of(4, 0, 25_230_320), None, "here, whatever is written about an update that was");
        assert_eq!(of(1_049_602, 40, 100), Some(("active", 40, 100)));
        assert_eq!(of(1026, 40, 100), Some(("waiting", 40, 100)));
        assert_eq!(of(2 | 512 | 1024, 40, 100), Some(("paused", 40, 100)));
        assert_eq!(of(6, 0, 100), Some(("waiting", 0, 100)), "an update is due");
        assert_eq!(of(0x20_0002, 100, 100), Some(("finishing", 100, 100)));
        assert_eq!(of(1574, 100, 100), Some(("paused", 100, 100)), "all of it is here, but it was stopped before it was put in");
        assert_eq!(of(0x800, 0, 0), None);
    }

    #[test]
    fn epics_list_gives_games_and_not_their_add_ons() {
        let j = r#"[{"id":"i1","namespace":"n1","title":"Alan Wake 2","categories":[{"path":"games"}],"releaseInfo":[{"appId":"App1"}],"keyImages":[{"type":"Thumbnail","url":"no"},{"type":"DieselGameBoxTall","url":"https://cdn1.epicgames.com/a.jpg"}]},
            {"id":"i2","namespace":"n1","title":"Skin","categories":[{"path":"addons"},{"path":"games"}],"releaseInfo":[{"appId":"App2"}]},
            {"id":"i3","namespace":"n1","title":"Night Springs","mainGameItem":{"id":"i1"},"categories":[{"path":"games"}],"releaseInfo":[{"appId":"App3"}]},
            {"id":"i4","namespace":"ue","title":"Unreal","categories":[{"path":"engines"}],"releaseInfo":[{"appId":"UE"}]}]"#;
        let l = epic_owned(mooncall::look::b64(j.as_bytes()).as_bytes());
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].name.as_str(), l[0].art.as_str(), l[0].installed), ("Alan Wake 2", "https://cdn1.epicgames.com/a.jpg", false));
        assert_eq!(l[0].get, "com.epicgames.launcher://apps/n1%3Ai1%3AApp1?action=install");
        assert!(epic_owned(b"not base64 !!").is_empty() && epic_owned(b"").is_empty());
    }

    #[test]
    fn the_small_files_of_the_other_shops() {
        assert_eq!(ea_ids("<a><contentIDs><contentID>OFB-EAST:1</contentID><contentID> 1026023 </contentID><contentID>a&b</contentID></contentIDs></a>"), ["OFB-EAST:1", "1026023"]);
        assert_eq!(yaml("x: 1\nproduct_install_full_path: \"C:/Riot Games/VALORANT/live\"\n", "product_install_full_path").unwrap(), "C:/Riot Games/VALORANT/live");
        let mut b = b"RGBX\x01\0\0\0".to_vec();
        b.extend("XboxGames\0junk".encode_utf16().flat_map(u16::to_le_bytes));
        assert_eq!(gaming_root(&b).unwrap(), "XboxGames");
        assert_eq!((gaming_root(b"RGBX"), gaming_root(b"else")), (None, None));
        assert_eq!(attr(r#"<ShellVisuals DefaultDisplayName="Tom &amp; Jerry" X="1"/>"#, "DefaultDisplayName").unwrap(), "Tom & Jerry");
    }

    /// The whole library as the page gets it, with the names asked for (`--ignored`): goes out to Steam's shop.
    #[test]
    #[ignore]
    fn whole_library() {
        let t = std::time::Instant::now();
        let v = super::super::view();
        println!("first look: {} named, {} to ask, {:?}", v["games"].as_array().unwrap().len(), v["naming"], t.elapsed());
        let ids: Vec<String> = steam().iter().filter(|i| i.name.is_empty()).map(|i| i.id.trim_start_matches("steam:").to_string()).collect();
        let t = std::time::Instant::now();
        super::super::learn(ids, || ());
        println!("asked in {:?}", t.elapsed());
        let t = std::time::Instant::now();
        let v = super::super::view();
        let g = v["games"].as_array().unwrap();
        println!("second look: {} games, {} played, {} unsure, {} to ask, {:?}", g.len(), g.iter().filter(|x| x["minutes"].as_u64() > Some(0)).count(), g.iter().filter(|x| x["unsure"] == true).count(), v["naming"], t.elapsed());
        let t = std::time::Instant::now();
        let n = g.iter().filter(|x| x["unsure"] == false).take(60).filter(|x| super::super::cover(x["id"].as_str().unwrap(), &steam_art(x["id"].as_str().unwrap())).is_some()).count();
        println!("{n} of 60 covers in {:?}", t.elapsed());
        for i in super::super::library(std::time::Duration::from_secs(60)).iter().filter(|i| i.installed) {
            println!("{}: saves {:?}", i.name, super::super::saves::list(&i.id).map(|v| v["places"].as_array().map(|p| p.len())));
        }
    }
    fn steam_art(id: &str) -> String {
        super::super::library(std::time::Duration::from_secs(60)).into_iter().find(|i| i.id == id).map(|i| i.art).unwrap_or_default()
    }

    /// What is on this PC, counted (`--ignored`): nothing is written.
    #[test]
    #[ignore]
    fn look_here() {
        let mut l = vec![];
        for (n, v) in [("steam", steam()), ("epic", epic(&mut l)), ("gog", gog()), ("others", others())] {
            println!("{n}: {} games, {} here, {} unnamed, {} played", v.len(), v.iter().filter(|i| i.installed).count(), v.iter().filter(|i| i.name.is_empty()).count(), v.iter().filter(|i| i.minutes > 0).count());
        }
        println!("{l:?}");
    }
}

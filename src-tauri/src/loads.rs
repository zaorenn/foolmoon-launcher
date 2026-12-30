//! Everything that comes in or goes out, in one list for the notch: MoonGet's downloads, the files friends send over MoonCall, and the
//! games the shops are downloading (play/shops.rs; those can only be looked at, their shop does the rest). What MoonBrowser saves by
//! itself it tells in the shared `loads.moonbrowser.json` (never a private page's); that can be looked at and dragged out.
//!
//! A friend's file goes from PC to PC by MoonCall's own sealed way and never through MoonGet; while one moves, MoonGet is told how
//! far it is (its `hd.guest`), so it stands in MoonGet's list as well, and a pause or a cancel pressed there is done here.
//! MoonGet is spoken to on this PC only, with the secret it wrote into the user's own folder. Looking at the list never starts it;
//! adding a link does, and so does a friend's file on its way.

use crate::call::{self, Do};
use crate::tools::t;
use crate::Lock;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long an offer stays in the list.
const DAYS: u64 = 14 * 86_400_000;

#[derive(Deserialize)]
struct Door {
    port: u16,
    token: String,
}

fn data() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("MoonGet")
}

fn door() -> Option<Door> {
    serde_json::from_slice(&std::fs::read(data().join("rpc.json")).ok()?).ok()
}

/// One question to MoonGet.
fn say(method: &str, params: Vec<Value>) -> Result<Value, String> {
    let d = door().ok_or("off")?;
    let agent: ureq::Agent = ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(Duration::from_secs(4))).http_status_as_error(false).proxy(None).build().into();
    let mut all = vec![json!(format!("token:{}", d.token))];
    all.extend(params);
    let mut r = agent
        .post(format!("http://127.0.0.1:{}/jsonrpc", d.port))
        .send_json(json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": all}))
        .map_err(|_| "off".to_string())?;
    let v: Value = r.body_mut().read_json().map_err(|_| "off".to_string())?;
    match v.get("result") {
        Some(x) => Ok(x.clone()),
        None => Err(v["error"]["message"].as_str().unwrap_or("off").to_string()),
    }
}

/// Runs MoonGet when it is installed and does not run yet.
fn started() -> bool {
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.guard();
    if say("aria2.getVersion", vec![]).is_ok() {
        return true;
    }
    let Some(exe) = crate::family::program_of("moonget") else { return false };
    use std::os::windows::process::CommandExt;
    // apart from FoolMoon, without a console
    if std::process::Command::new(exe).arg("serve").creation_flags(0x0800_0000 | 0x0000_0200).spawn().is_err() {
        return false;
    }
    let until = Instant::now() + Duration::from_secs(12);
    while Instant::now() < until {
        std::thread::sleep(Duration::from_millis(200));
        if say("aria2.getVersion", vec![]).is_ok() {
            return true;
        }
    }
    false
}

/* ---------- a friend's file, in MoonGet's list ---------- */

fn files() -> Vec<Value> {
    call::engine().map(|e| e.transfers(mooncall::now().saturating_sub(DAYS))).unwrap_or_default()
}

/// How it stands, in MoonGet's words. None: it is not on its way, and MoonGet has nothing to do with it.
fn state(f: &Value) -> Option<&'static str> {
    match (f["moves"].as_bool()?, f["way"].as_str()?) {
        (true, _) | (_, "asked") => Some("active"),
        (_, "stopped") => Some("paused"),
        (_, "failed") => Some("error"),
        (_, "done") => Some("complete"),
        _ => None,
    }
}

static GOES: AtomicBool = AtomicBool::new(false);

/// A friend's file moves. Nothing runs while none does.
pub fn wake() {
    if GOES.swap(true, Ordering::SeqCst) {
        return;
    }
    let made = std::thread::Builder::new().name("loads".into()).spawn(|| {
        // whatever happens in there, the next file is told of again
        struct Over;
        impl Drop for Over {
            fn drop(&mut self) {
                GOES.store(false, Ordering::SeqCst);
            }
        }
        let _over = Over;
        if started() {
            tell_on();
        } else {
            // (not asked for again with every piece that comes in)
            std::thread::sleep(Duration::from_secs(60));
        }
    });
    if made.is_err() {
        GOES.store(false, Ordering::SeqCst);
    }
}

fn tell_on() {
    let mut told: HashMap<String, (u64, Instant)> = HashMap::new();
    let mut quiet = Instant::now();
    loop {
        let list = files();
        let mut live = false;
        let mut seen = Vec::new();
        for f in &list {
            let (Some(id), Some(st)) = (f["id"].as_str(), state(f)) else { continue };
            // only what moved while MoonGet was told of it: not every old file
            if !told.contains_key(id) && st != "active" {
                continue;
            }
            seen.push(id.to_string());
            let at = f["at"].as_u64().unwrap_or(0);
            let was = told.insert(id.into(), (at, Instant::now()));
            let speed = was.map_or(0, |(a, t)| (at.saturating_sub(a) as f64 / t.elapsed().as_secs_f64().max(0.05)) as u64);
            live |= st == "active";
            let v = json!({"key": id, "app": "MoonCall", "name": f["name"], "from": f["who"], "path": if st == "complete" { f["path"].clone() } else { json!("") }, "total": f["size"], "done": at, "speed": speed, "state": st});
            match say("hd.guest", vec![v]) {
                Ok(r) => {
                    if let Some(w) = r["want"].as_str() {
                        let _ = steer(f, w);
                    }
                }
                // an older MoonGet, or none any more
                Err(_) => return,
            }
            if st == "complete" || st == "error" {
                told.remove(id);
            }
        }
        // sent, refused or taken back
        let gone: Vec<String> = told.keys().filter(|k| !seen.contains(k)).cloned().collect();
        for k in gone {
            told.remove(&k);
            let _ = say("hd.guest", vec![json!({"key": k, "app": "MoonCall", "name": "", "total": 0, "done": 0, "state": "gone"})]);
        }
        if live {
            quiet = Instant::now();
        }
        // a paused one is waited for, so that it can be gone on with from there
        if told.is_empty() && quiet.elapsed() > Duration::from_secs(2) {
            return;
        }
        std::thread::sleep(Duration::from_millis(if live { 700 } else { 2000 }));
    }
}

/// Pause, resume or cancel for one of MoonCall's files.
fn steer(f: &Value, what: &str) -> Result<(), String> {
    let (conv, id) = (f["conv"].as_str().unwrap_or_default().to_string(), f["id"].as_str().unwrap_or_default().to_string());
    let stop = || call::does(Do::Cancel { conv: conv.clone(), id: id.clone() });
    let out = f["out"].as_bool().unwrap_or(false);
    match what {
        // one that goes out is ended by either; the friend can ask for the rest
        "pause" => stop().map(drop),
        "cancel" => {
            stop()?;
            // the first press keeps what came; let go of for good, it is refused
            if !out && files().iter().any(|x| x["id"] == f["id"] && x["way"] == "stopped") {
                stop()?;
            }
            Ok(())
        }
        "resume" if !out => call::does(Do::Take { conv, id }).map(drop),
        _ => Ok(()),
    }
}

/* ---------- the list ---------- */

fn num(v: &Value) -> u64 {
    v.as_str().and_then(|s| s.parse().ok()).or_else(|| v.as_u64()).unwrap_or(0)
}

/// The file, or the folder a torrent of that name came in.
fn whole(path: &str, name: &str) -> String {
    let p = std::path::Path::new(path);
    p.ancestors().find(|a| a.file_name().is_some_and(|f| f == name)).unwrap_or(p).display().to_string()
}

/// One of MoonGet's own, as the notch shows it.
fn own(v: &Value) -> Option<Value> {
    if v["hdKind"] == "guest" {
        return None; // (it is in the list already, from MoonCall itself)
    }
    let path = v["files"][0]["path"].as_str().unwrap_or_default();
    let torrent = v["hdKind"] == "torrent";
    let name = [v["hdTitle"].as_str(), v["bittorrent"]["info"]["name"].as_str()].into_iter().flatten().find(|s| !s.is_empty()).map(str::to_string);
    let name = name.unwrap_or_else(|| std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    let (total, done) = (num(&v["totalLength"]), num(&v["completedLength"]));
    let state = match v["status"].as_str()? {
        "removed" => return None,
        // all of it is here; what goes on is giving it to others
        "active" if torrent && total > 0 && done >= total => "complete",
        s => s,
    };
    Some(json!({"kind": "get", "id": v["gid"], "name": name, "total": total, "done": done, "speed": num(&v["downloadSpeed"]), "state": state, "choice": v["hdChoice"].as_bool().unwrap_or(false), "path": whole(path, &name), "dir": v["dir"], "bad": v["errorMessage"]}))
}

/// MoonBrowser's own, as it last wrote them. One that says it runs but is old was left by a browser that is gone.
pub fn web(now: u64) -> Vec<Value> {
    foolmoon_core::shared::read(&foolmoon_core::shared::path("loads.moonbrowser.json")).map(|v| fresh(&v, now)).unwrap_or_default()
}
fn fresh(v: &Value, now: u64) -> Vec<Value> {
    let old = num(&v["at"]) + 15_000 < now;
    let known = |s: &str| matches!(s, "active" | "paused" | "complete" | "error");
    v["list"].as_array().into_iter().flatten().take(30).filter_map(|l| {
        let state = l["state"].as_str().filter(|s| known(s) && (!old || *s == "complete"))?;
        Some(json!({"kind": "web", "id": l["id"].as_str()?, "name": l["name"].as_str()?, "total": num(&l["total"]), "done": num(&l["done"]), "speed": num(&l["speed"]), "state": state, "path": l["path"].as_str().unwrap_or_default(), "at": num(&l["at"])}))
    }).collect()
}

/// What is on its way, waits or has just come: `get` says whether MoonGet is installed ("none"), rests ("off") or runs ("on").
#[tauri::command]
pub async fn loads_list() -> Value {
    tauri::async_runtime::spawn_blocking(|| {
        let mut list: Vec<Value> = files().iter().map(|f| json!({"kind": "call", "id": f["id"], "conv": f["conv"], "name": f["name"], "total": f["size"], "done": f["at"], "who": f["who"], "out": f["out"], "danger": f["danger"], "path": f["path"], "state": state(f).unwrap_or("offered")})).collect();
        list.extend(crate::play::loads().into_iter().map(|l| json!({"kind": "shop", "id": l.id, "name": l.name, "total": l.total, "done": l.done, "who": l.store, "state": l.state})));
        list.extend(web(crate::notes::now()));
        let mut get = if crate::family::has_app("moonget") { "off" } else { "none" };
        if let Ok(a) = say("aria2.tellActive", vec![]) {
            get = "on";
            for l in [Ok(a), say("aria2.tellWaiting", vec![json!(0), json!(60)]), say("aria2.tellStopped", vec![json!(0), json!(30)])].into_iter().flatten() {
                list.extend(l.as_array().into_iter().flatten().filter_map(own));
            }
        }
        json!({"get": get, "list": list})
    })
    .await
    .unwrap_or_default()
}

/// `what`: "pause", "resume", "cancel", or "forget" for one that ended.
#[tauri::command]
pub async fn loads_do(kind: String, id: String, what: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        if kind == "call" {
            let f = files().into_iter().find(|f| f["id"] == id.as_str()).ok_or("missing")?;
            return steer(&f, &what);
        }
        if kind == "shop" {
            return crate::play::show(&id);
        }
        let method = match what.as_str() {
            "pause" => "aria2.pause",
            "resume" => "aria2.unpause",
            "cancel" => "aria2.remove",
            "forget" => "aria2.removeDownloadResult",
            _ => return Err("missing".into()),
        };
        say(method, vec![json!(id)]).map(drop)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Only web and magnet links; nothing on this PC.
fn addable(url: &str) -> bool {
    let low = url.to_ascii_lowercase();
    url.len() < 8000 && !url.contains(char::is_whitespace) && ["http://", "https://", "magnet:?"].iter().any(|p| low.starts_with(p) && low.len() > p.len())
}

/// A link to download, put in by hand in the notch.
#[tauri::command]
pub async fn loads_add(url: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let url = url.trim();
        if !addable(url) {
            return Err(t("Bu bir indirme bağlantısı değil.", "This is not a link that can be downloaded."));
        }
        if !crate::family::has_app("moonget") {
            return Err(t("Bunun için MoonGet gerekiyor. Uygulamalar sayfasından kurabilirsin.", "This needs MoonGet. You can install it on the Apps page."));
        }
        if !started() {
            return Err(t("MoonGet açılamadı.", "MoonGet could not be started."));
        }
        say("aria2.addUri", vec![json!([url])]).map(drop)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_friends_file_is_in_moongets_list_only_once_it_goes() {
        let f = |moves: bool, way: &str| json!({"moves": moves, "way": way});
        assert_eq!(state(&f(false, "offered")), None);
        assert_eq!(state(&f(true, "offered")), Some("active"), "one that goes out");
        assert_eq!(state(&f(false, "asked")), Some("active"));
        assert_eq!(state(&f(false, "stopped")), Some("paused"));
        assert_eq!(state(&f(false, "done")), Some("complete"));
        assert_eq!(state(&f(false, "refused")), None);
    }

    #[test]
    fn moongets_answers_become_rows() {
        let v = json!({"gid": "1", "status": "active", "totalLength": "200", "completedLength": "50", "downloadSpeed": "7", "files": [{"path": r"C:\D\ay.iso"}], "hdKind": "http", "dir": r"C:\D"});
        let r = own(&v).unwrap();
        assert_eq!((r["name"].as_str(), r["total"].as_u64(), r["done"].as_u64(), r["state"].as_str()), (Some("ay.iso"), Some(200), Some(50), Some("active")));
        let seeds = json!({"gid": "2", "status": "active", "totalLength": "9", "completedLength": "9", "hdKind": "torrent", "hdTitle": "Film"});
        assert_eq!(own(&seeds).unwrap()["state"], "complete");
        assert!(own(&json!({"gid": "3", "status": "active", "hdKind": "guest"})).is_none(), "MoonCall says that one itself");
    }

    #[test]
    fn what_the_browser_saves_is_seen_while_it_is_true() {
        let v = json!({"at": 1000, "list": [{"id": "a", "name": "a.zip", "total": 10, "done": 4, "state": "active"}, {"id": "b", "name": "b.zip", "state": "complete", "path": r"C:\b.zip", "at": 900}, {"id": "c", "name": "c", "state": "odd"}, {"name": "d", "state": "active"}]});
        let ids = |now| fresh(&v, now).iter().map(|l| l["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
        assert_eq!((ids(2000), ids(60_000)), (vec!["a".into(), "b".into()], vec!["b".to_string()]));
        assert_eq!((whole(r"C:\D\Film\1\a.mkv", "Film"), whole(r"C:\D\a.zip", "a.zip"), whole(r"C:\D\a.zip", "x")), (r"C:\D\Film".into(), r"C:\D\a.zip".into(), r"C:\D\a.zip".to_string()));
    }

    #[test]
    fn only_links_are_added() {
        for ok in ["https://a.example/x.zip", "magnet:?xt=urn:btih:abc", "HTTP://A/b"] {
            assert!(addable(ok), "{ok}");
        }
        for no in ["", "file:///C:/x", r"C:\x.exe", "https://", "https://a b", "javascript:1"] {
            assert!(!addable(no), "{no}");
        }
    }
}

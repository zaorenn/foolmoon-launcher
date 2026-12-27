//! Where Luna's models come from: a small store on the internet that asks the account server whether whoever knocks has Luna
//! (it keeps nothing about them), or, while the app is being worked on, a folder of this PC. Nothing here is trusted: pack.rs looks at
//! the signature and at every file again.

use super::pack::{self, Source};
use crate::tools::t;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The store's address; a build can be given another, or an empty one: then there is no store and Luna's page says nothing of one.
const STORE: &str = match option_env!("FOOLMOON_LUNA_URL") {
    Some(u) => u,
    None => "https://luna-models.foolmoon.workers.dev",
};
/// The public half of the key models are signed with. It is not the key of the installers; the private half is with whoever makes FoolMoon.
const KEY: &str = match option_env!("FOOLMOON_LUNA_KEY") {
    Some(k) => k,
    None => "1293b48cf3f2aadbac1f02033106b1a671b67ac276dad1a2aa025b9a60a9c2c7",
};

/// Set in the environment of a copy that is being worked on, never read by one that is given away.
fn trial(name: &str) -> Option<String> {
    if cfg!(all(debug_assertions, not(test))) { std::env::var(name).ok().filter(|v| !v.is_empty()) } else { None }
}
/// How often a copy that is being worked on asks for a newer one, in seconds.
pub fn hurry() -> Option<Duration> {
    trial("FOOLMOON_LUNA_EVERY").and_then(|v| v.parse().ok()).map(Duration::from_secs)
}
pub fn key() -> String {
    trial("FOOLMOON_LUNA_KEY").unwrap_or_else(|| KEY.into())
}
fn base() -> String {
    if let Some(u) = trial("FOOLMOON_LUNA_STORE").filter(|u| u.starts_with("http://127.0.0.1:")) {
        return u;
    }
    if STORE.starts_with("https://") { STORE.trim_end_matches('/').into() } else { String::new() }
}
fn folder() -> Option<PathBuf> {
    trial("FOOLMOON_LUNA_PACKS").map(PathBuf::from)
}
/// Whether there is anywhere to look, and a key to know its models by.
pub fn there() -> bool {
    !key().is_empty() && (folder().is_some() || !base().is_empty())
}
/// `channel`: "deneme" is what the maker tries, "herkes" is what everybody with Luna gets.
pub fn source(channel: &'static str) -> Box<dyn Source> {
    match folder() {
        Some(d) => Box::new(Folder(d)),
        None => Box::new(Net { channel }),
    }
}

/* ---- a folder of this PC ---- */

/// Holds packs in folders named by their number, as they are made.
struct Folder(PathBuf);
impl Folder {
    fn newest(&self) -> Option<PathBuf> {
        let all = std::fs::read_dir(&self.0).ok()?.flatten().filter_map(|e| Some((e.file_name().to_str()?.parse::<u32>().ok()?, e.path())));
        all.filter(|(_, p)| p.join("pack.json").is_file()).max_by_key(|(n, _)| *n).map(|(_, p)| p)
    }
}
impl Source for Folder {
    fn latest(&self) -> Result<Option<(String, String)>, String> {
        let Some(d) = self.newest() else { return Ok(None) };
        let read = |n: &str| std::fs::read_to_string(d.join(n)).map_err(|e| format!("{n}: {e}"));
        Ok(Some((read("pack.json")?, read("pack.json.sig")?)))
    }
    fn file(&self, sha: &str, to: &Path, go: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
        let d = self.newest().ok_or("the folder is gone")?;
        let v: Value = serde_json::from_slice(&std::fs::read(d.join("pack.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        let name = v["files"].as_array().into_iter().flatten().find(|f| f["sha256"] == sha).and_then(|f| f["name"].as_str()).ok_or("not in the list")?;
        let n = std::fs::copy(d.join(name), to).map_err(|e| e.to_string())?;
        if go(n) { Ok(()) } else { Err("cancelled".into()) }
    }
}

/* ---- the store ---- */

/// What the store answered when it gave nothing, in words.
fn said(code: u16) -> String {
    match code {
        401 | 403 => t("Bu hesapta Luna açık görünmüyor. Çıkıp yeniden giriş yapmayı dene.", "Luna does not seem to be open on this account. Try signing out and in again."),
        503 => t("Hesap sunucusu şu an cevap vermiyor. Biraz sonra yeniden dene.", "The account server is not answering right now. Try again in a while."),
        c => t(&format!("Model deposu cevap vermedi (HTTP {c})."), &format!("The model store did not answer (HTTP {c}).")),
    }
}
/// The same, with what the store tells whoever makes FoolMoon alone: that GitHub did not let it in, and with which number.
fn why(code: u16, r: &mut ureq::http::Response<ureq::Body>) -> String {
    let text = r.body_mut().with_config().limit(200).read_to_string().unwrap_or_default();
    match text.strip_prefix("depo ").and_then(|n| n.trim().parse::<u16>().ok()) {
        Some(n) => t(&format!("Model deposu GitHub'a giremedi (HTTP {n}). Kapıdaki GITHUB_TOKEN anahtarını yenile."), &format!("The model store was not let in by GitHub (HTTP {n}). Renew the GITHUB_TOKEN at the gate.")),
        None => said(code),
    }
}
fn pass() -> Result<String, String> {
    match trial("FOOLMOON_LUNA_PASS") {
        Some(p) => Ok(p),
        None => crate::cloud::people::pass(),
    }
}
fn quick() -> ureq::Agent {
    // no redirects: whoever is asked is who was meant
    ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(Duration::from_secs(600))).timeout_connect(Some(Duration::from_secs(15))).timeout_recv_response(Some(Duration::from_secs(60))).max_redirects(0).max_redirects_will_error(false).http_status_as_error(false).build().into()
}
struct Net {
    channel: &'static str,
}
impl Source for Net {
    fn latest(&self) -> Result<Option<(String, String)>, String> {
        let mut r = quick().get(format!("{}/v1/latest?channel={}", base(), self.channel)).header("authorization", format!("Bearer {}", pass()?)).call().map_err(crate::tools::unreached)?;
        match r.status().as_u16() {
            200 => {}
            404 => return Ok(None),
            c => return Err(why(c, &mut r)),
        }
        let v: Value = r.body_mut().with_config().limit(1 << 20).read_json().map_err(|e| e.to_string())?;
        match (v["pack"].as_str(), v["sig"].as_str()) {
            (Some(p), Some(s)) => Ok(Some((p.into(), s.into()))),
            _ => Err(said(200)),
        }
    }
    fn file(&self, sha: &str, to: &Path, go: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
        let stop = AtomicBool::new(false);
        crate::components::fetch_with(&format!("{}/v1/files/{sha}", base()), to, &[("authorization", &format!("Bearer {}", pass()?))], &stop, &mut |done, _| {
            if !go(done) {
                stop.store(true, Ordering::Relaxed);
            }
        })
        .map(drop)
    }
}

/* ---- for whoever makes FoolMoon ---- */

fn put(path: &str, body: &[u8], pass: &str) -> Result<(), String> {
    let mut r = quick().put(format!("{}{path}", base())).header("authorization", format!("Bearer {pass}")).header("content-type", "application/octet-stream").send(body).map_err(crate::tools::unreached)?;
    match r.status().as_u16() {
        200 | 201 => Ok(()),
        409 => Err(t("Bu sürüm numarası depoda zaten var. Yeni bir numarayla paketle.", "The store has a model of this number already. Pack it under a new one.")),
        c => Err(why(c, &mut r)),
    }
}
/// Looks at a pack from every side, brings what the store does not have yet and shows it to the maker alone.
pub fn bring(dir: &Path, tell: &dyn Fn(u64, u64)) -> Result<u32, String> {
    if base().is_empty() {
        return Err(t("Model deposu bu sürümde açık değil.", "The model store is not open in this version."));
    }
    let bad = |e: String| t(&format!("Bu paket yüklenemez: {e}"), &format!("This pack cannot go out: {e}"));
    let text = std::fs::read_to_string(dir.join("pack.json")).map_err(|_| t("Bu klasörde pack.json yok.", "There is no pack.json in this folder."))?;
    let sig = std::fs::read_to_string(dir.join("pack.json.sig")).map_err(|_| t("Bu paket henüz imzalanmamış.", "This pack is not signed yet."))?;
    // (one for a later app is brought all the same: that app may come next week)
    let p = match pack::read(&text, &sig, &key(), "9999.0.0") {
        Ok(Some(p)) => p,
        Ok(None) => return Err(bad(t("bu FoolMoon'un tanımadığı bir tür", "a kind this FoolMoon does not know"))),
        Err(pack::Why::Signature) => return Err(t("İmza tutmuyor: paket imzalandıktan sonra değişmiş ya da başka anahtarla imzalanmış.", "The signature is not right: the pack was changed after it was signed, or signed with another key.")),
        Err(e) => return Err(bad(format!("{e:?}"))),
    };
    if let Some(f) = p.files.iter().find(|f| !pack::is(&dir.join(&f.name), f)) {
        return Err(bad(f.name.clone()));
    }
    let tried = pack::open(dir).and_then(|m| pack::passes(&*m, &std::fs::read_to_string(dir.join("check.jsonl")).map_err(|e| e.to_string())?));
    tried.map_err(bad)?;
    let (all, mut done) = (p.files.iter().map(|f| f.size).sum::<u64>(), 0);
    for f in &p.files {
        tell(done, all);
        let pass = pass()?;
        let at = format!("/v1/files/{}", f.sha256);
        let there = quick().get(format!("{}{at}", base())).header("authorization", format!("Bearer {pass}")).header("range", "bytes=0-0").call().map_err(crate::tools::unreached)?.status().as_u16();
        if !matches!(there, 200 | 206 | 302) {
            put(&at, &std::fs::read(dir.join(&f.name)).map_err(|e| e.to_string())?, &pass)?;
        }
        done += f.size;
    }
    tell(all, all);
    let pass = pass()?;
    put(&format!("/v1/packs/{}", p.version), json!({"pack": text, "sig": sig.trim()}).to_string().as_bytes(), &pass)?;
    put("/v1/channel", json!({"channel": "deneme", "version": p.version}).to_string().as_bytes(), &pass)?;
    Ok(p.version)
}
/// What the maker tried goes out to everybody with Luna.
pub fn share(version: u32) -> Result<(), String> {
    put("/v1/channel", json!({"channel": "herkes", "version": version}).to_string().as_bytes(), &pass()?)
}

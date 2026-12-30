//! Updates from the project's GitHub releases. A minute after start, and every six hours after,
//! FoolMoon asks GitHub for the latest release; a newer one shows at once in the notch and in
//! Settings ▸ About. Update downloads its installer, checks the size and SHA-256 GitHub lists for
//! it and its Ed25519 signature, and runs it in passive mode: the installer closes FoolMoon, puts
//! the new files in place (keeping the shortcuts and the start-up entry) and starts it again. No
//! setup to go through.
//!
//! With the beta channel on (Settings ▸ About) pre-releases count too. A release can also go out
//! gradually: a line in its notes, `<!-- rollout: 25% -->` or `<!-- rollout: 3d -->`, has the
//! automatic check offer it to that share of PCs, or to a tenth at first and to everyone after
//! three days. Each PC's place in the queue comes from a hash of its Windows install id and the
//! version, so nothing is sent anywhere for it. Pressing Check now always finds the release.

use crate::Lock;
use serde::Serialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::cmp::Ordering;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

const LATEST: &str = "https://api.github.com/repos/zaorenn/foolmoon-launcher/releases/latest";
/// Every recent release, pre-releases included, for the beta channel.
const RELEASES: &str = "https://api.github.com/repos/zaorenn/foolmoon-launcher/releases?per_page=20";
const DOWNLOADS: &str = "https://github.com/zaorenn/foolmoon-launcher/releases/download/";

/// An installer name that is just a file name: letters, digits, dots, dashes and underscores,
/// ending in .exe.
pub(crate) fn safe_name(n: &str) -> bool {
    !n.is_empty() && n.len() < 120 && !n.starts_with('.') && n.to_ascii_lowercase().ends_with(".exe") && n.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
}
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

/// The public half of the key every release is signed with (Ed25519, see scripts/sign-update.mjs).
/// The private half lives only in the build's secrets, so an installer swapped on GitHub or on
/// the way here is refused even when the checksum next to it was swapped too.
const UPDATE_KEY: &str = "dddaa1007d26ed9b8606584f2d61b883423fa2689a315d41f5609485fc9895fb";

/// What a release's signature covers: the installer's name (so an older, genuinely signed
/// installer cannot be passed off as a newer one) and its SHA-256.
fn signed_text(name: &str, sha: &str) -> String {
    format!("FoolMoon update\n{name}\n{sha}\n")
}

pub(crate) fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    let s = s.trim();
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut out = [0u8; N];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

pub(crate) fn verify_with(key_hex: &str, name: &str, sha: &str, sig_hex: &str) -> bool {
    use ed25519_dalek::{Signature, VerifyingKey};
    let (Some(key), Some(sig)) = (unhex::<32>(key_hex), unhex::<64>(sig_hex)) else { return false };
    let Ok(key) = VerifyingKey::from_bytes(&key) else { return false };
    key.verify_strict(signed_text(name, sha).as_bytes(), &Signature::from_bytes(&sig)).is_ok()
}

/// The installer `name` with this SHA-256 was signed with FoolMoon's release key.
pub fn signature_ok(name: &str, sha: &str, sig_hex: &str) -> bool {
    verify_with(UPDATE_KEY, name, sha, sig_hex)
}

/// `--update-from <folder>`: the whole update path, but against an installer in a folder instead
/// of GitHub. CI starts the previous version this way to watch it update itself. The installer
/// still needs its .sha256 and a valid signature, so this is no way around the checks.
fn local_feed() -> Option<PathBuf> {
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        if let Some(v) = a.strip_prefix("--update-from=") {
            return Some(v.into());
        }
        if a == "--update-from" {
            return args.next().map(Into::into);
        }
    }
    None
}

/// The installer in a local feed, described the way GitHub describes a release.
fn local_release(dir: &Path) -> Result<Value, String> {
    let setup = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .flatten()
        .map(|e| e.path())
        .find(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.to_lowercase().ends_with("_x64-setup.exe")))
        .ok_or_else(|| format!("no installer in {}", dir.display()))?;
    let name = setup.file_name().and_then(|n| n.to_str()).unwrap_or_default().to_string();
    let version = name.split('_').nth(1).unwrap_or_default();
    let size = std::fs::metadata(&setup).map(|m| m.len()).unwrap_or(0);
    let asset = |p: PathBuf, size: u64| json!({"name": p.file_name().and_then(|n| n.to_str()), "size": size, "browser_download_url": p.display().to_string()});
    Ok(json!({
        "tag_name": format!("v{version}"),
        "body": "",
        "assets": [asset(setup.clone(), size), asset(dir.join(format!("{name}.sha256")), 0), asset(dir.join(format!("{name}.sig")), 0)],
    }))
}

/// A small text file of the release: from the local feed when testing, else from GitHub.
fn fetch_text(url: &str) -> Result<String, String> {
    if local_feed().is_some_and(|d| Path::new(url).starts_with(d)) {
        return std::fs::read_to_string(url).map_err(|e| e.to_string());
    }
    let mut r = crate::components::agent().get(url).header("User-Agent", "FoolMoon").call().map_err(|e| e.to_string())?;
    if r.status().as_u16() != 200 {
        return Err(format!("HTTP {}", r.status().as_u16()));
    }
    r.body_mut().read_to_string().map_err(|e| e.to_string())
}

#[derive(Serialize, Clone, Debug, PartialEq, Default)]
pub struct Update {
    pub version: String,
    pub notes: String,
    pub page: String,
    pub url: String,
    pub name: String,
    pub size: u64,
    /// Lower-case hex; empty when GitHub didn't list one (then the .sha256 file next to it is used).
    pub sha256: String,
    #[serde(skip)]
    pub sha_url: String,
    #[serde(skip)]
    pub sig_url: String,
    /// The same two files at the address GitHub keeps for programs; a private repository answers only there.
    #[serde(skip)]
    pub api: String,
    #[serde(skip)]
    pub sig_api: String,
    /// A pre-release, offered on the beta channel only.
    pub beta: bool,
}

#[derive(Serialize, Clone, Default)]
pub struct Status {
    pub current: &'static str,
    pub latest: Option<Update>,
    pub checking: bool,
    /// 0–1 while the installer downloads.
    pub progress: Option<f64>,
    pub error: String,
    /// When GitHub was last asked, ms since 1970; 0 = not yet.
    pub checked: u64,
    /// A newer version going out gradually that has not reached this PC yet.
    pub held: String,
}

static STATE: Mutex<Option<Status>> = Mutex::new(None);
static APP: OnceLock<AppHandle> = OnceLock::new();

fn with<R>(f: impl FnOnce(&mut Status) -> R) -> R {
    let mut g = STATE.guard();
    f(g.get_or_insert_with(|| Status { current: CURRENT, ..Default::default() }))
}

pub fn status() -> Status {
    with(|s| s.clone())
}

/// "v1.7.0-beta.2+abc" → ([1, 7, 0], ["beta", "2"]).
fn split(v: &str) -> (Vec<u64>, Vec<String>) {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let v = v.split('+').next().unwrap_or_default();
    let (core, pre) = v.split_once('-').unwrap_or((v, ""));
    let nums = core.split('.').map_while(|p| p.parse().ok()).collect();
    let pre = if pre.is_empty() { Vec::new() } else { pre.split('.').map(str::to_string).collect() };
    (nums, pre)
}

/// Version order: the numbers first; a beta of a version comes before the version itself, and
/// betas follow their own parts ("beta.2" < "beta.10" < "rc.1").
pub fn compare(a: &str, b: &str) -> Ordering {
    let ((mut na, pa), (mut nb, pb)) = (split(a), split(b));
    let n = na.len().max(nb.len());
    na.resize(n, 0);
    nb.resize(n, 0);
    na.cmp(&nb).then_with(|| match (pa.is_empty(), pb.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        _ => pa
            .iter()
            .zip(&pb)
            .map(|(x, y)| match (x.parse::<u64>(), y.parse::<u64>()) {
                (Ok(i), Ok(j)) => i.cmp(&j),
                (Ok(_), Err(_)) => Ordering::Less,
                (Err(_), Ok(_)) => Ordering::Greater,
                _ => x.cmp(y),
            })
            .find(|o| o.is_ne())
            .unwrap_or_else(|| pa.len().cmp(&pb.len())),
    })
}

/// Whether `latest` is a later version than `current`.
pub fn newer(latest: &str, current: &str) -> bool {
    !split(latest).0.is_empty() && compare(latest, current) == Ordering::Greater
}

/// A release's notes without the HTML comments that steer it (the rollout line).
fn without_comments(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find("<!--") {
        out.push_str(&rest[..i]);
        rest = rest[i..].find("-->").map_or("", |j| &rest[i + j + 3..]);
    }
    out.push_str(rest);
    out
}

/// The share of PCs the automatic check offers a release to, 0 to 1, from its notes:
/// `rollout: 25%` for a fixed share, `rollout: 3d` for a tenth at first growing to everyone three
/// days after it was published. Without such a line, everyone at once.
fn share(body: &str, published: Option<u64>, now: u64) -> f64 {
    let lower = body.to_ascii_lowercase();
    let Some(i) = lower.find("rollout:") else { return 1.0 };
    let v: String = lower[i + 8..].trim_start().chars().take_while(|c| c.is_ascii_digit() || matches!(c, '.' | '%' | 'd')).collect();
    if let Some(p) = v.strip_suffix('%') {
        return p.parse::<f64>().map_or(1.0, |p| (p / 100.0).clamp(0.0, 1.0));
    }
    match (v.strip_suffix('d').and_then(|d| d.parse::<f64>().ok()), published) {
        (Some(days), Some(p)) if days > 0.0 => (0.1 + 0.9 * now.saturating_sub(p) as f64 / (days * 86_400_000.0)).clamp(0.1, 1.0),
        (Some(days), None) if days > 0.0 => 0.1,
        _ => 1.0,
    }
}

/// This PC's place in a release's queue, 0 to 1: the same for one version on one PC and a new one
/// for every version, so the same PCs are not always first. Worked out here; nothing is sent.
fn place(version: &str) -> f64 {
    let id = crate::procs::reg(r"SOFTWARE\Microsoft\Cryptography", "MachineGuid");
    place_of(&id, version)
}

fn place_of(id: &str, version: &str) -> f64 {
    let mut h = Sha256::new();
    h.update(format!("FoolMoon rollout\n{id}\n{version}").as_bytes());
    u32::from_str_radix(&h.hex()[..8], 16).unwrap_or(0) as f64 / 4_294_967_296.0
}

/// "2026-12-08T13:58:29Z" → ms since 1970.
fn iso_ms(s: &str) -> Option<u64> {
    let n = |a: usize, b: usize| s.get(a..b)?.parse::<i64>().ok();
    let (y, m, d, hh, mm, ss) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19)?);
    // days since 1970 for a date in the proleptic Gregorian calendar
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    u64::try_from((days * 86_400 + hh * 3600 + mm * 60 + ss) * 1000).ok()
}

/// The Windows installer of a release, from GitHub's answer.
pub(crate) fn pick(release: &Value) -> Option<Update> {
    let tag = release["tag_name"].as_str()?;
    let assets = release["assets"].as_array()?;
    let setup = assets.iter().find(|a| a["name"].as_str().is_some_and(|n| n.to_lowercase().ends_with("_x64-setup.exe")))?;
    let name = setup["name"].as_str()?.to_string();
    let version = tag.trim_start_matches(['v', 'V']).to_string();
    // the signature covers the file's name: an old signed setup must not go out under a new version's tag
    // (which program it is, the caller looks at: the other apps come this way too)
    if !name.split_once('_').is_some_and(|(_, rest)| rest.eq_ignore_ascii_case(&format!("{version}_x64-setup.exe"))) {
        return None;
    }
    let next_to = |ext: &str, at: &str| {
        assets
            .iter()
            .find(|a| a["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&format!("{name}.{ext}"))))
            .and_then(|a| a[at].as_str())
            .unwrap_or("")
            .to_string()
    };
    let (sha_url, sig_url) = (next_to("sha256", "browser_download_url"), next_to("sig", "browser_download_url"));
    let notes: String = without_comments(release["body"].as_str().unwrap_or("")).trim().chars().take(1500).collect();
    Some(Update {
        version,
        notes,
        page: release["html_url"].as_str().unwrap_or("").to_string(),
        url: setup["browser_download_url"].as_str()?.to_string(),
        size: setup["size"].as_u64().unwrap_or(0),
        sha256: setup["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).unwrap_or("").to_lowercase(),
        sha_url,
        sig_url,
        api: setup["url"].as_str().unwrap_or("").to_string(),
        sig_api: next_to("sig", "url"),
        beta: release["prerelease"].as_bool().unwrap_or(false),
        name,
    })
}

fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// Why a check failed, in words: no connection and GitHub's limit on questions say so instead of
/// the network library's message; any other answer keeps its HTTP status.
fn plain(e: &str) -> String {
    let tr = crate::tools::tr();
    if e == "HTTP 403" || e == "HTTP 429" {
        return if tr { "GitHub şu an yanıt vermiyor (çok fazla istek); biraz sonra kendiliğinden yeniden denenecek.".into() } else { "GitHub isn't answering right now (too many requests); it will be tried again later by itself.".into() };
    }
    if e.starts_with("HTTP ") {
        return e.into();
    }
    if tr { "GitHub’a ulaşılamadı; internet bağlantısı yok gibi görünüyor.".into() } else { "Couldn’t reach GitHub; there seems to be no internet connection.".into() }
}

/// Whether pre-releases are looked at: with the beta channel on, or on a beta itself unless the user asked to wait for stable. Pure.
fn looks_at_betas_with(channel: bool, current: &str, leave_beta: bool) -> bool {
    channel || (!leave_beta && !split(current).1.is_empty())
}

#[cfg(test)]
fn looks_at_betas(channel: bool, current: &str) -> bool {
    looks_at_betas_with(channel, current, false)
}

/// Asks GitHub for the latest release; tells the windows when it is newer than this one. `asked`:
/// the user pressed Check now (or changed the channel), so a gradual rollout does not hold it back.
pub fn check(app: &AppHandle, asked: bool) -> Status {
    with(|s| {
        s.checking = true;
        s.error.clear();
    });
    let _ = app.emit("update-status", status());
    let stored = crate::settings::stored();
    let beta = stored.update_beta;
    let leave_beta = stored.update_leave_beta;
    let got = if let Some(dir) = local_feed() { local_release(&dir) } else { github(looks_at_betas_with(beta, CURRENT, leave_beta)) };
    let found = got.map(|v| {
        let share = share(v["body"].as_str().unwrap_or(""), v["published_at"].as_str().and_then(iso_ms), now_ms());
        (pick(&v).filter(|u| newer(&u.version, CURRENT)), share)
    });
    let fresh = with(|s| {
        s.checking = false;
        s.checked = now_ms();
        match found {
            Ok((u, share)) => {
                let seen = u.as_ref().is_some_and(|u| s.latest.as_ref().is_some_and(|l| l.version == u.version));
                // going out gradually: until this PC's turn the automatic check keeps quiet
                let wait = !asked && !beta && !seen && u.as_ref().is_some_and(|u| place(&u.version) >= share);
                s.held = if wait { u.as_ref().map(|u| u.version.clone()).unwrap_or_default() } else { String::new() };
                let u = if wait { None } else { u };
                let fresh = u.is_some() && !seen;
                s.latest = u;
                fresh
            }
            Err(e) => {
                s.error = plain(&e);
                false
            }
        }
    });
    let st = status();
    let _ = app.emit("update-status", st.clone());
    if fresh {
        if let Some(u) = &st.latest {
            let _ = app.emit("update-available", u.clone());
        }
    }
    st
}

/// The latest release; on the beta channel the newest one, pre-releases included.
/// When the beta channel is off and the repository only has pre-releases so far, GitHub's
/// `/releases/latest` answers 404 — treat that as "no stable release yet", not an error.
fn github(beta: bool) -> Result<Value, String> {
    let mut r = crate::components::agent()
        .get(if beta { RELEASES } else { LATEST })
        .header("User-Agent", "FoolMoon")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())?;
    let status = r.status().as_u16();
    if status == 404 && !beta {
        return Ok(Value::Null);
    }
    if status != 200 {
        return Err(format!("HTTP {status}"));
    }
    let v = r.body_mut().read_json::<Value>().map_err(|e| e.to_string())?;
    Ok(if beta { newest(&v) } else { v })
}

/// The newest release with an installer in GitHub's list, drafts left out.
fn newest(list: &Value) -> Value {
    list.as_array()
        .into_iter()
        .flatten()
        .filter(|r| !r["draft"].as_bool().unwrap_or(false) && pick(r).is_some())
        .max_by(|a, b| compare(a["tag_name"].as_str().unwrap_or(""), b["tag_name"].as_str().unwrap_or("")))
        .cloned()
        .unwrap_or(Value::Null)
}

/// Checks again at once: the channel changed in Settings.
pub fn recheck() {
    if let Some(app) = APP.get() {
        check(app, true);
    }
}

/// Checks a minute after start and every six hours after, unless turned off in Settings. With a
/// local feed (a test run) it checks at once and installs what it finds.
pub fn start(app: AppHandle) {
    let _ = APP.set(app.clone());
    if local_feed().is_some() {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(8));
            if check(&app, true).latest.is_some() {
                if let Err(e) = install(app.clone()) {
                    crate::logs::write("update", &format!("test run: {e}"));
                }
            }
        });
        return;
    }
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(60));
        loop {
            if !crate::settings::stored().update_off {
                check(&app, false);
                crate::family::check_quietly(&app);
            }
            std::thread::sleep(Duration::from_secs(6 * 3600));
        }
    });
}

/* ---------- SHA-256 (FIPS 180-4) ---------- */

const K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
    0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
    0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
    0xc67178f2,
];

pub(crate) fn sha256_hex(data: &[u8]) -> String {
    let mut s = Sha256::new();
    s.update(data);
    s.hex()
}

/// SHA-256 fed a piece at a time, so a big file need not sit in memory whole.
pub struct Sha256 {
    h: [u32; 8],
    buf: Vec<u8>,
    len: u64,
}

impl Sha256 {
    pub fn new() -> Self {
        Self { h: [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19], buf: Vec::with_capacity(128), len: 0 }
    }

    pub fn update(&mut self, mut data: &[u8]) {
        self.len += data.len() as u64;
        if !self.buf.is_empty() {
            let take = (64 - self.buf.len()).min(data.len());
            self.buf.extend_from_slice(&data[..take]);
            data = &data[take..];
            if self.buf.len() == 64 {
                let b = std::mem::take(&mut self.buf);
                block(&mut self.h, &b);
            }
        }
        let (whole, rest) = data.as_chunks::<64>();
        for b in whole {
            block(&mut self.h, b);
        }
        self.buf.extend_from_slice(rest);
    }

    pub fn hex(mut self) -> String {
        let bits = self.len.wrapping_mul(8);
        let mut tail = std::mem::take(&mut self.buf);
        tail.push(0x80);
        while tail.len() % 64 != 56 {
            tail.push(0);
        }
        tail.extend_from_slice(&bits.to_be_bytes());
        for b in tail.chunks(64) {
            block(&mut self.h, b);
        }
        self.h.iter().map(|x| format!("{x:08x}")).collect()
    }
}

/// The SHA-256 of a file, read in pieces.
pub fn sha256_file(p: &std::path::Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut f = std::fs::File::open(p)?;
    let mut s = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        s.update(&buf[..n]);
    }
    Ok(s.hex())
}

fn block(h: &mut [u32; 8], block: &[u8]) {
    {
        let mut w = [0u32; 64];
        for (i, c) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = *h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh.wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e, f, g, hh]) {
            *x = x.wrapping_add(y);
        }
    }
}

/* ---------- installing ---------- */

pub(crate) fn tr() -> bool {
    crate::tools::tr()
}

/// The hash GitHub lists for the installer, or the one in the .sha256 file published next to it.
fn expected_hash(u: &Update) -> Result<String, String> {
    if !u.sha256.is_empty() {
        return Ok(u.sha256.clone());
    }
    if u.sha_url.is_empty() {
        return Err(if tr() { "Bu sürüm için bir doğrulama özeti yok.".into() } else { "This release lists no checksum.".into() });
    }
    let text = fetch_text(&u.sha_url)?;
    text.split_whitespace().next().filter(|h| h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit())).map(str::to_lowercase).ok_or_else(|| "bad .sha256".into())
}

fn fail(app: &AppHandle, e: String) {
    with(|s| {
        s.progress = None;
        s.error = e;
    });
    let _ = app.emit("update-status", status());
}

/// Downloads the newer version, checks it and hands over to its installer, which closes FoolMoon
/// and starts the new one. Runs in the background; progress comes as "update-status".
pub fn install(app: AppHandle) -> Result<(), String> {
    let Some(u) = status().latest else {
        return Err(if tr() { "Yeni sürüm yok.".into() } else { "There is no newer version.".into() });
    };
    let Some(job) = crate::jobs::start("update", &format!("FoolMoon {}", u.version)) else {
        return Ok(()); // already on its way
    };
    with(|s| {
        s.progress = Some(0.0);
        s.error.clear();
    });
    let _ = app.emit("update-status", status());
    std::thread::spawn(move || {
        let local = local_feed().filter(|d| Path::new(&u.url).starts_with(d)).is_some();
        if !safe_name(&u.name) || !(u.url.starts_with(DOWNLOADS) || local) {
            return fail(&app, if tr() { "Güncelleme beklenmeyen bir yerden geliyor; yapılmadı.".into() } else { "The update comes from an unexpected place, so it wasn't installed.".into() });
        }
        let dir: PathBuf = std::env::temp_dir().join("FoolMoon-update");
        let _ = std::fs::create_dir_all(&dir);
        let dest = dir.join(&u.name);
        let _ = std::fs::remove_file(&dest);
        let mut last = 0.0;
        let mut tick = |done: u64, total: u64| {
            let total = if total > 0 { total } else { u.size.max(1) };
            job.progress(done, total);
            let p = (done as f64 / total as f64).min(1.0);
            if p - last >= 0.02 {
                last = p;
                with(|s| s.progress = Some(p));
                let _ = app.emit("update-status", status());
            }
        };
        let got = if local {
            std::fs::copy(&u.url, &dest).map_err(|e| e.to_string()).inspect(|&n| tick(n, n))
        } else {
            // Verified below against the release's expected SHA-256 and Ed25519 signature.
            crate::components::fetch_with(&u.url, &dest, &[], job.flag(), &mut tick)
        };
        let size = match got {
            Ok(n) => n,
            Err(_) if job.cancelled() => {
                let _ = std::fs::remove_file(&dest);
                return fail(&app, String::new());
            }
            Err(e) => return fail(&app, e),
        };
        job.note(if tr() { "Doğrulanıyor…" } else { "Checking…" });
        let got = match sha256_file(&dest) {
            Ok(h) => h,
            Err(e) => return fail(&app, e.to_string()),
        };
        let want = match expected_hash(&u) {
            Ok(h) => h,
            Err(e) => return fail(&app, e),
        };
        if (u.size > 0 && size != u.size) || got != want {
            let _ = std::fs::remove_file(&dest);
            return fail(&app, if tr() { "İndirilen dosya doğrulanamadı; güncelleme yapılmadı.".into() } else { "The download didn't check out, so nothing was installed.".into() });
        }
        // the signature: made with a key that never leaves the build machine
        let sig = if u.sig_url.is_empty() { Err(String::new()) } else { fetch_text(&u.sig_url) };
        if !sig.is_ok_and(|s| signature_ok(&u.name, &got, &s)) {
            let _ = std::fs::remove_file(&dest);
            crate::logs::write("update", &format!("{}: the signature is missing or does not match", u.version));
            return fail(&app, if tr() { "Güncellemenin imzası doğrulanamadı; güvenliğin için kurulmadı.".into() } else { "The update's signature didn't check out, so it wasn't installed, for your safety.".into() });
        }
        with(|s| s.progress = Some(1.0));
        let _ = app.emit("update-status", status());
        // /P: a progress bar and no questions; /UPDATE: shortcuts and the start-up entry stay;
        // /R: the new FoolMoon starts when it is done. The installer closes this one first, so it
        // is started outside any job FoolMoon runs in, or it could go down with it.
        let run = |flags: u32| {
            use std::os::windows::process::CommandExt;
            // the installer opens the new one itself; one that fails leaves the old one, which is opened again
            let old = std::env::current_exe().unwrap_or_default();
            after(&dest, &old, "/P /UPDATE /R").creation_flags(flags | 0x0800_0000).spawn()
        };
        const BREAKAWAY: u32 = 0x0100_0000; // CREATE_BREAKAWAY_FROM_JOB
        const NEW_GROUP: u32 = 0x0000_0200; // CREATE_NEW_PROCESS_GROUP
        if let Err(e) = run(BREAKAWAY | NEW_GROUP).or_else(|_| run(NEW_GROUP)) {
            return fail(&app, e.to_string());
        }
        job.note(if tr() { "Kuruluyor…" } else { "Installing…" });
        let _ = app.emit("update-installing", json!({"version": u.version}));
        std::thread::sleep(Duration::from_millis(1200));
        app.exit(0);
    });
    Ok(())
}

fn cmd_exe() -> PathBuf {
    std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("cmd.exe")).unwrap_or_else(|| "cmd.exe".into())
}

/// Runs `first` and, when it fails, `then`. The paths go as variables: nothing in them is read as a command.
fn after(first: &std::path::Path, then: &std::path::Path, args: &str) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(cmd_exe());
    c.raw_arg(format!("/d /s /v:off /c \"\"%FM_FIRST%\" {args} || start \"\" \"%FM_THEN%\"\"")).env("FM_FIRST", first).env("FM_THEN", then).current_dir(std::env::temp_dir());
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_one_opens_again_only_when_the_installer_fails() {
        let dir = std::env::temp_dir().join(format!("foolmoon after & (x) {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // (a batch file, unlike a program, is opened by a second cmd, which stumbles over the sign in the folder's name)
        let said = std::env::temp_dir().join(format!("foolmoon-said-{}.txt", std::process::id()));
        let then = said.with_extension("cmd");
        std::fs::write(&then, format!("@echo yes> \"{}\"\r\n@exit\r\n", said.display())).unwrap();
        for (code, opens) in [(0, false), (1, true)] {
            let first = dir.join("first.exe");
            std::fs::copy(cmd_exe(), &first).unwrap();
            assert!(after(&first, &then, &format!("/c exit {code}")).status().is_ok());
            // (a busy PC takes its time to start it)
            let t0 = std::time::Instant::now();
            while t0.elapsed() < Duration::from_millis(if opens { 20_000 } else { 1500 }) && !said.is_file() {
                std::thread::sleep(Duration::from_millis(50));
            }
            assert_eq!(said.is_file(), opens, "{code}");
        }
        let _ = (std::fs::remove_file(&said), std::fs::remove_file(&then));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn compares_versions() {
        assert!(newer("v1.4.0", "1.3.0"));
        assert!(newer("1.10.0", "1.9.9"));
        assert!(newer("2.0", "1.99.99"));
        assert!(!newer("v1.3.0", "1.3.0"));
        assert!(!newer("1.2.9", "1.3.0"));
        assert!(!newer("1.3.0-beta", "1.3.0"));
        assert!(!newer("nightly", "1.3.0"));
        // betas come before their version and after the one before it
        assert!(newer("1.3.0", "1.3.0-beta.2"));
        assert!(newer("1.3.0-beta.1", "1.2.9"));
        assert!(newer("1.3.0-beta.10", "1.3.0-beta.2"));
        assert!(newer("1.3.0-rc.1", "1.3.0-beta.9"));
        assert!(newer("1.3.0-beta.1", "1.3.0-beta"));
        assert!(!newer("v1.3.0-beta.2+build5", "1.3.0-beta.2"));
    }

    #[test]
    fn a_beta_hears_of_the_next_one_with_the_channel_off() {
        assert!(looks_at_betas(false, "0.9.0-beta.34") && looks_at_betas(true, "1.0.0") && !looks_at_betas(false, "1.0.0"));
        assert!(!looks_at_betas_with(false, "0.9.0-beta.34", true));
        assert!(looks_at_betas_with(true, "0.9.0-beta.34", true));
    }

    #[test]
    fn the_beta_channel_takes_the_newest_release() {
        let rel = |tag: &str, pre: bool, draft: bool| serde_json::json!({"tag_name": tag, "prerelease": pre, "draft": draft, "assets": [{"name": format!("FoolMoon_{}_x64-setup.exe", tag.trim_start_matches('v')), "size": 1, "browser_download_url": "https://x/s.exe"}]});
        let list = serde_json::json!([rel("v1.6.0", false, false), rel("v1.7.0-beta.2", true, false), rel("v1.7.0-beta.10", true, false), rel("v1.8.0", false, true), {"tag_name": "v9.0.0", "assets": []}]);
        let u = pick(&newest(&list)).unwrap();
        assert_eq!((u.version.as_str(), u.beta), ("1.7.0-beta.10", true));
        assert_eq!(newest(&serde_json::json!([])), Value::Null);
    }

    #[test]
    fn a_release_can_go_out_gradually() {
        let day = 86_400_000;
        let t0 = iso_ms("2026-12-08T12:00:00Z").unwrap();
        assert_eq!(iso_ms("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(iso_ms("2000-03-01T00:00:00Z"), Some(951_868_800_000));
        assert_eq!(share("Fixes.", Some(t0), t0), 1.0);
        assert_eq!(share("Fixes.\n<!-- rollout: 25% -->", Some(t0), t0), 0.25);
        assert_eq!(share("<!-- Rollout: 3d -->", Some(t0), t0), 0.1);
        assert!((share("<!-- rollout: 3d -->", Some(t0), t0 + 3 * day / 2) - 0.55).abs() < 1e-9);
        assert_eq!(share("<!-- rollout: 3d -->", Some(t0), t0 + 4 * day), 1.0);
        assert_eq!(share("<!-- rollout: soon -->", Some(t0), t0), 1.0);
        // the notes shown leave the line out
        assert_eq!(without_comments("Fixes.\n<!-- rollout: 3d -->\nMore."), "Fixes.\n\nMore.");
        // a PC keeps its place for a version and gets a new one for the next
        let id = "4c4c4544-0044-3510-8052-b7c04f4a3732";
        assert_eq!(place_of(id, "1.7.0"), place_of(id, "1.7.0"));
        assert_ne!(place_of(id, "1.7.0"), place_of(id, "1.8.0"));
        // about a quarter of many PCs fall under a 25% share
        let under = (0..2000).filter(|i| place_of(&format!("pc-{i}"), "1.7.0") < 0.25).count();
        assert!((400..600).contains(&under), "{under}");
    }

    #[test]
    fn finds_the_installer_in_a_release() {
        let rel = serde_json::json!({
            "tag_name": "v1.4.0", "html_url": "https://github.com/zaorenn/foolmoon/releases/tag/v1.4.0", "body": "Notes",
            "assets": [
                {"name": "FoolMoon_1.4.0_x64-setup.exe.sha256", "size": 94, "browser_download_url": "https://x/FoolMoon_1.4.0_x64-setup.exe.sha256"},
                {"name": "FoolMoon_1.4.0_x64-setup.exe", "size": 3408489, "digest": "sha256:ACF923E5", "browser_download_url": "https://x/FoolMoon_1.4.0_x64-setup.exe"}
            ]
        });
        let u = pick(&rel).unwrap();
        assert_eq!(u.version, "1.4.0");
        assert_eq!(u.name, "FoolMoon_1.4.0_x64-setup.exe");
        assert_eq!(u.size, 3408489);
        assert_eq!(u.sha256, "acf923e5");
        assert!(u.sha_url.ends_with(".sha256"));
        assert!(pick(&serde_json::json!({"tag_name": "v1.4.0", "assets": []})).is_none());
    }

    #[test]
    fn hashes_like_sha256() {
        assert_eq!(sha256_hex(b""), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
        assert_eq!(sha256_hex(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let long = vec![b'a'; 1_000_000];
        assert_eq!(sha256_hex(&long), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
        let mut s = Sha256::new();
        for piece in long.chunks(997) {
            s.update(piece);
        }
        assert_eq!(s.hex(), "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0");
    }

    #[test]
    fn only_a_release_signed_with_the_key_installs() {
        // a key made for this test; the real one only signs in CI
        let key = "ea46153f89f0ce2eabf9a13b443c65aa1bb3d037810e00c75811d5dbd7050787";
        let sig = "2600b96a616d6a3ab13327ed4937f1b968d8729134291aaa77fcfae4ffaf6b4b2ac63aff41ba04f47f4b1aa200250b3825f08e8d4ebc0ac8ec6178c421395701";
        let (name, sha) = ("FoolMoon_9.9.9_x64-setup.exe", "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        assert!(verify_with(key, name, sha, sig));
        assert!(verify_with(key, name, sha, &format!(" {sig}\n")), "a line end in the .sig file is fine");
        assert!(!verify_with(key, "FoolMoon_9.9.8_x64-setup.exe", sha, sig), "the name is signed too");
        assert!(!verify_with(key, name, &sha.replace('a', "b"), sig), "a different file");
        assert!(!verify_with(key, name, sha, &sig.replace('2', "3")), "a changed signature");
        assert!(!verify_with(key, name, sha, ""), "no signature");
        assert!(!signature_ok(name, sha, sig), "signed with another key");
        // made by scripts/sign-update.mjs with the release key, for a file holding "MZ test"
        let real = "98792ff880a273beb439a6e90e17bd09cc05e3a6bd6ba1478b99c61f65a9a1715e72957abb082a5603d06450f00a3ba72b87789080f1dc73733d5eeb7e16310e";
        assert!(signature_ok(name, "493e1038e51ce734b5d2b03451bdce046e8802da3e8b85ee23ad0faed6548050", real));
        assert!(unhex::<32>(UPDATE_KEY).is_some_and(|k| ed25519_dalek::VerifyingKey::from_bytes(&k).is_ok()), "the built-in key is a key");
    }

    #[test]
    fn a_folder_reads_like_a_release() {
        let dir = std::env::temp_dir().join(format!("fm-feed-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("FoolMoon_9.1.0_x64-setup.exe"), b"MZ").unwrap();
        let u = pick(&local_release(&dir).unwrap()).unwrap();
        assert_eq!((u.version.as_str(), u.size), ("9.1.0", 2));
        assert!(u.sha_url.ends_with("FoolMoon_9.1.0_x64-setup.exe.sha256") && u.sig_url.ends_with(".sig"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn installer_names_stay_file_names() {
        assert!(safe_name("FoolMoon_1.5.0_x64-setup.exe"));
        assert!(!safe_name("..\\..\\Startup\\x.exe"));
        assert!(!safe_name("a/b.exe"));
        assert!(!safe_name("setup.msi"));
        assert!(!safe_name(""));
    }
}

//! The other FoolMoon apps, for the Apps page: which are here, which version, what they really use
//! in memory, and installing, updating, opening, closing and removing them.
//!
//! An installer is only ever run when it comes from the app's own release on GitHub, is exactly as
//! long as listed, has the listed SHA-256 and carries a signature made with FoolMoon's release key
//! over its name and hash: the same rules the launcher's own updates follow (`updater.rs`). The
//! file is held closed to writers from the check until it has run. Nothing here stops a program by
//! its name: an app is asked to close, then its windows are, and only a second press ends what is
//! left, and only what runs out of that app's own folder.
//!
//! This takes the place of MoonHub, which was a program of its own with a web server in it.

use crate::tools::t;
use crate::updater::{self, Update};
use crate::Lock;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

struct Member {
    id: &'static str,
    name: &'static str,
    repo: &'static str,
    /// Its folder under %LOCALAPPDATA%\FoolMoon.
    dir: &'static str,
    exe: &'static str,
    /// What its installer's name starts with, before "_<version>_x64-setup.exe".
    setup: &'static str,
    license: &'static str,
    /// Programs that may run out of its folder; only these are looked at.
    runs: &'static [&'static str],
}

const FAMILY: &[Member] = &[
    Member { id: "moonfiles", name: "MoonFiles", repo: "zaorenn/moonfiles", dir: "MoonFiles", exe: "moonfiles.exe", setup: "MoonFiles", license: "AGPL-3.0", runs: &["moonfiles.exe", "peek.exe"] },
    Member { id: "moonbrowser", name: "MoonBrowser", repo: "zaorenn/moonbrowser", dir: "MoonBrowser", exe: "moonbrowser.exe", setup: "MoonBrowser", license: "AGPL-3.0 · MPL-2.0", runs: &["moonbrowser.exe", "firefox.exe"] },
    Member { id: "moontask", name: "MoonTask", repo: "zaorenn/moontask", dir: "MoonTask", exe: "moontask.exe", setup: "MoonTask", license: "AGPL-3.0", runs: &["moontask.exe"] },
    Member { id: "moonget", name: "MoonGet", repo: "zaorenn/moonget", dir: "MoonGet", exe: "moonget.exe", setup: "MoonGet", license: "AGPL-3.0", runs: &["moonget.exe"] },
    Member { id: "moonterm", name: "MoonTerm", repo: "zaorenn/moonterm", dir: "MoonTerm", exe: "moonterm.exe", setup: "MoonTerm", license: "AGPL-3.0", runs: &["moonterm.exe"] },
    Member { id: "moonnotes", name: "MoonNotes", repo: "zaorenn/moonnotes", dir: "MoonNotes", exe: "moonnotes-app.exe", setup: "MoonNotes", license: "AGPL-3.0", runs: &["moonnotes-app.exe"] },
];

/// How many of the apps are on this PC.
pub fn count() -> u32 {
    FAMILY.iter().filter(|m| m.program().is_some()).count() as u32
}

pub fn has_app(id: &str) -> bool {
    member(id).is_some_and(|m| m.program().is_some())
}

/// Where an app's program is, when it is on this PC.
pub(crate) fn program_of(id: &str) -> Option<PathBuf> {
    member(id).and_then(Member::program)
}

pub(crate) fn name_of(id: &str) -> &'static str {
    member(id).map(|m| m.name).unwrap_or_default()
}

pub(crate) fn runs(id: &str) -> bool {
    member(id).is_some_and(|m| !running(m, &crate::procs::processes()).is_empty())
}

/// The version of an app that is on this PC, or nothing.
pub fn version_of(id: &str) -> String {
    member(id).filter(|m| m.program().is_some()).map(Member::version).unwrap_or_default()
}

/// A folder of installers built on this PC; only looked at when whoever builds them names it.
fn local_pack_dir() -> Option<PathBuf> {
    std::env::var_os("FOOLMOON_PACK_DIR").filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// Looks for a local installer `{setup}_<ver>_x64-setup.exe` in the verified pack cache.
fn local_installer(m: &Member) -> Option<(PathBuf, String)> {
    let dir = local_pack_dir()?;
    let entries = std::fs::read_dir(dir).ok()?;
    let prefix = format!("{}_", m.setup).to_ascii_lowercase();
    let suffix = "_x64-setup.exe";
    let mut best: Option<(PathBuf, String)> = None;
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let low = name.to_ascii_lowercase();
        if let Some(mid) = low.strip_prefix(&prefix).and_then(|s| s.strip_suffix(suffix)) {
            let ver = name[prefix.len()..name.len() - suffix.len()].to_string();
            if !mid.is_empty() && best.as_ref().is_none_or(|(_, bv)| updater::newer(&ver, bv)) {
                best = Some((p, ver));
            }
        }
    }
    best
}

fn verify_local_sha(exe: &Path) -> Result<(), String> {
    let sha_path = PathBuf::from(format!("{}.sha256", exe.display()));
    if !sha_path.is_file() {
        return Err(t("Yerel kurulumun doğrulama dosyası yok; çalıştırılmadı.", "The local installer has no checksum file; it was not run."));
    }
    let content = std::fs::read_to_string(&sha_path).map_err(|e| e.to_string())?;
    let expected = content.split_whitespace().next().unwrap_or("").trim().to_ascii_lowercase();
    if expected.len() != 64 {
        return Err(t("Yerel kurulum doğrulama dosyası geçersiz.", "Local installer checksum file is invalid."));
    }
    let actual = updater::sha256_file(exe).map_err(|e| e.to_string())?.to_ascii_lowercase();
    if actual != expected {
        return Err(t("Yerel kurulum dosyası doğrulanamadı; çalıştırılmadı.", "Local installer checksum mismatch; aborted."));
    }
    Ok(())
}

/// What this page replaced; shown, while it is still here, only to be removed.
const RETIRED: Member = Member { id: "moonhub", name: "MoonHub", repo: "", dir: "MoonHub", exe: "moonhub.exe", setup: "", license: "", runs: &["moonhub.exe"] };

fn member(id: &str) -> Option<&'static Member> {
    FAMILY.iter().chain([&RETIRED]).find(|m| m.id == id)
}

impl Member {
    fn home(&self) -> PathBuf {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("FoolMoon").join(self.dir)
    }

    /// Its program: where it said it is when it last ran, or where its installer puts it.
    fn program(&self) -> Option<PathBuf> {
        let said = foolmoon_core::apps::find(self.id).map(|a| PathBuf::from(a.exe)).filter(|p| p.file_name().is_some_and(|n| n.eq_ignore_ascii_case(self.exe)));
        said.into_iter().chain([self.home().join(self.exe)]).find(|p| p.is_file())
    }

    /// The version its installer wrote down, or the one it said itself.
    fn version(&self) -> String {
        let v = reg_text(&format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\FoolMoon.{}", self.id), "DisplayVersion");
        v.or_else(|| foolmoon_core::apps::find(self.id).map(|a| a.version)).unwrap_or_default()
    }
}

fn reg_text(key: &str, value: &str) -> Option<String> {
    use windows::core::HSTRING;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};
    let mut buf = [0u16; 512];
    let mut n = (buf.len() * 2) as u32;
    let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, &HSTRING::from(key), &HSTRING::from(value), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut _), Some(&mut n)) };
    r.is_ok().then(|| String::from_utf16_lossy(&buf[..(n as usize / 2).saturating_sub(1)]))
}

/// `p` lies in `dir`, whatever the letter case; not merely in a folder whose name starts the same.
fn inside(p: &Path, dir: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
    let (p, d) = (low(p), low(dir));
    !d.is_empty() && p.strip_prefix(d.trim_end_matches('\\')).is_some_and(|r| r.starts_with('\\'))
}

/// What runs out of a member's folder right now.
fn running(m: &Member, all: &[crate::procs::Proc]) -> Vec<u32> {
    let Some(dir) = m.program().and_then(|p| p.parent().map(Path::to_path_buf)) else { return Vec::new() };
    let mine = |p: &&crate::procs::Proc| m.runs.iter().any(|r| r.eq_ignore_ascii_case(&p.exe)) && crate::procs::exe_path(p.pid).is_some_and(|e| inside(Path::new(&e), &dir));
    all.iter().filter(mine).map(|p| p.pid).collect()
}

/* ---------- what GitHub has ---------- */

#[derive(Clone, Default)]
struct Found {
    release: Option<Update>,
    /// Where the installer, its hash and its signature are read with a key, for a private repository.
    private: bool,
    /// "" fine, "hidden" the repository cannot be seen, "none" nothing released yet, "offline".
    why: &'static str,
}

static FOUND: Mutex<Option<HashMap<&'static str, Found>>> = Mutex::new(None);
static CHECKED: AtomicU64 = AtomicU64::new(0);
static CHECKING: AtomicBool = AtomicBool::new(false);
static FAILED: Mutex<Option<HashMap<&'static str, String>>> = Mutex::new(None);

/// The name in Windows' Credential Manager of the GitHub key, for repositories that are private.
const KEY: &str = "FoolMoon/github";

fn key() -> Option<String> {
    if let Some(k) = crate::servers::cred_read(KEY) {
        return Some(k);
    }
    // MoonHub kept it in a plain file next to the theme: it moves to where keys belong
    let mut old = String::new();
    let _ = foolmoon_core::shared::update(&foolmoon_core::shared::path("hub.json"), |m| match m.get("githubToken").and_then(Value::as_str).map(str::trim) {
        Some(k) if !k.is_empty() && crate::servers::cred_write(KEY, k).is_ok() => {
            old = k.into();
            m.remove("githubToken");
            true
        }
        _ => false,
    });
    (!old.is_empty()).then_some(old)
}

/// Keeps the GitHub key (an empty one forgets it), once GitHub has said it is good.
pub fn set_key(app: &AppHandle, k: &str) -> Result<(), String> {
    let k = k.trim();
    if !k.is_empty() {
        if !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(t("Bu bir GitHub anahtarına benzemiyor.", "That doesn't look like a GitHub key."));
        }
        let r = crate::components::agent().get("https://api.github.com/user").header("User-Agent", "FoolMoon").header("Authorization", &format!("Bearer {k}")).call().map_err(crate::tools::unreached)?;
        if r.status().as_u16() != 200 {
            return Err(t("GitHub bu anahtarı kabul etmedi.", "GitHub didn't accept this key."));
        }
    }
    crate::servers::cred_write(KEY, k)?;
    check(app);
    Ok(())
}

/// The release of a member to offer: the newest one, pre-releases only on the beta channel, for an
/// app that is itself at a pre-release, or when there is nothing else yet.
fn choose(list: &Value, m: &Member, beta: bool) -> Option<Update> {
    let all: Vec<Update> = list.as_array().into_iter().flatten().filter(|r| !r["draft"].as_bool().unwrap_or(false)).filter_map(updater::pick).filter(|u| ours(m, u)).collect();
    let best = |pre: bool| all.iter().filter(|u| pre || !u.beta).max_by(|a, b| updater::compare(&a.version, &b.version)).cloned();
    if beta { best(true) } else { best(false).or_else(|| best(true)) }
}

/// The installer is named for this app and this version, so a signed one of another app or an older
/// version cannot stand in for it.
fn ours(m: &Member, u: &Update) -> bool {
    updater::safe_name(&u.name) && u.name.eq_ignore_ascii_case(&format!("{}_{}_x64-setup.exe", m.setup, u.version))
}

fn ask(m: &'static Member, key: Option<&str>, beta: bool) -> Found {
    let url = format!("https://api.github.com/repos/{}/releases?per_page=20", m.repo);
    let mut r = crate::components::agent().get(&url).header("User-Agent", "FoolMoon").header("Accept", "application/vnd.github+json");
    if let Some(k) = key {
        r = r.header("Authorization", &format!("Bearer {k}"));
    }
    let Ok(mut r) = r.call() else { return Found { why: "offline", ..Found::default() } };
    match r.status().as_u16() {
        200 => {
            let list = r.body_mut().read_json::<Value>().unwrap_or(Value::Null);
            let release = choose(&list, m, beta);
            Found { why: if release.is_some() { "" } else { "none" }, release, private: key.is_some() }
        }
        401 | 404 => Found { why: "hidden", ..Found::default() },
        _ => Found { why: "offline", ..Found::default() },
    }
}

/// Asks GitHub about every app at once. What was known stays when it cannot be reached.
pub fn check(app: &AppHandle) {
    let Some(taken) = crate::Taken::take(&CHECKING) else { return };
    let _ = app.emit("family", ());
    let beta = crate::settings::stored().update_beta;
    let key = key();
    std::thread::scope(|s| {
        let asked: Vec<_> = FAMILY.iter().map(|m| (m.id, s.spawn({ let key = key.as_deref(); move || ask(m, key, beta) }))).collect();
        for (id, h) in asked {
            let Ok(f) = h.join() else { continue };
            let mut g = FOUND.guard();
            let all = g.get_or_insert_with(HashMap::new);
            if f.why == "offline" && all.get(id).is_some_and(|o| o.release.is_some()) {
                continue;
            }
            all.insert(id, f);
        }
    });
    CHECKED.store(foolmoon_core::shared::now_ms(), Ordering::Relaxed);
    drop(taken);
    // each app says it itself too, without looking for updates of its own
    for c in page().apps {
        let _ = foolmoon_core::apps::set_newer(c.id, c.latest.as_ref().filter(|_| c.newer).map(|u| u.version.as_str()));
    }
    let _ = app.emit("family", ());
}

/* ---------- the page ---------- */

#[derive(Serialize, Default, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    id: &'static str,
    name: &'static str,
    repo: &'static str,
    license: &'static str,
    exe: String,
    installed: bool,
    version: String,
    running: bool,
    /// Bytes only this app's processes use, as Task Manager counts them.
    memory: u64,
    latest: Option<Update>,
    newer: bool,
    why: &'static str,
    error: String,
    retired: bool,
}

/// Every app that is here: its id, its programs' names and which of them run.
pub(crate) fn here() -> Vec<(&'static str, &'static [&'static str], Vec<u32>)> {
    let all = crate::procs::processes();
    FAMILY.iter().filter(|m| m.program().is_some()).map(|m| (m.id, m.runs, running(m, &all))).collect()
}

#[derive(Serialize)]
pub struct Page {
    apps: Vec<Card>,
    checking: bool,
    checked: u64,
    key: bool,
    /// Ctrl+Shift+Esc opens MoonTask.
    task: bool,
}

pub fn page() -> Page {
    let all = crate::procs::processes();
    let found = FOUND.guard().clone().unwrap_or_default();
    let failed = FAILED.guard().clone().unwrap_or_default();
    let card = |m: &'static Member| {
        let exe = m.program();
        let version = if exe.is_some() { m.version() } else { String::new() };
        let pids = running(m, &all);
        let f = found.get(m.id).cloned().unwrap_or_default();
        let local = local_installer(m);
        let latest = f.release.clone().or_else(|| {
            local.as_ref().map(|(p, ver)| Update {
                version: ver.clone(),
                name: p.file_name().unwrap_or_default().to_string_lossy().to_string(),
                size: std::fs::metadata(p).map(|m| m.len()).unwrap_or(0),
                ..Update::default()
            })
        });
        Card {
            id: m.id,
            name: m.name,
            repo: m.repo,
            license: m.license,
            installed: exe.is_some(),
            newer: exe.is_some() && latest.as_ref().is_some_and(|u| updater::newer(&u.version, &version)),
            exe: exe.map(|p| p.display().to_string()).unwrap_or_default(),
            version,
            running: !pids.is_empty(),
            memory: pids.iter().filter_map(|p| foolmoon_core::system::memory(*p)).sum(),
            latest,
            why: if local.is_some() && f.release.is_none() { "" } else { f.why },
            error: failed.get(m.id).cloned().unwrap_or_default(),
            retired: m.id == RETIRED.id,
        }
    };
    Page {
        apps: FAMILY.iter().map(card).chain(Some(card(&RETIRED)).filter(|c| c.installed)).collect(),
        checking: CHECKING.load(Ordering::Relaxed),
        checked: CHECKED.load(Ordering::Relaxed),
        key: crate::servers::cred_read(KEY).is_some(),
        task: foolmoon_core::shared::flag("taskMgrReplace").unwrap_or(false),
    }
}

/* ---------- doing ---------- */

fn missing(m: &Member) -> String {
    t(&format!("{} bu bilgisayarda yok.", m.name), &format!("{} isn't on this PC.", m.name))
}

/// Opens an app, or brings the one that runs to the front.
pub fn open(id: &str) -> Result<(), String> {
    let m = member(id).ok_or("?")?;
    let exe = m.program().ok_or_else(|| missing(m))?;
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(windows::Win32::UI::WindowsAndMessaging::ASFW_ANY);
    }
    if foolmoon_core::call::tell(m.id, "show") {
        return Ok(());
    }
    crate::shell::open(&exe.display().to_string(), "open")
}

fn gone(m: &Member, patience: Duration) -> bool {
    let until = Instant::now() + patience;
    loop {
        if running(m, &crate::procs::processes()).is_empty() {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(120));
    }
}

/// Says "quit" until nothing of the app runs, or the time is up. One word wakes one listener only, and an app may be several programs
/// (MoonFiles: the files, the dock and Peek).
fn quits(m: &'static Member, wait: Duration) -> bool {
    let until = Instant::now() + wait;
    loop {
        if !foolmoon_core::call::tell(m.id, "quit") {
            return gone(m, Duration::ZERO);
        }
        if gone(m, Duration::from_millis(400)) {
            return true;
        }
        if Instant::now() >= until {
            return false;
        }
    }
}

/// Before an update. It need not succeed: a program that something starts again at once (MoonFiles' dock, by the guard of the session)
/// is never gone for good, and the update was given up for it each time. The installer goes on without: what still runs steps aside,
/// the new files take its place, and it is asked once more to make way for them.
fn ask_to_close(m: &'static Member) {
    if !quits(m, Duration::from_secs(5)) {
        crate::procs::close_windows(&running(m, &crate::procs::processes()));
        gone(m, Duration::from_secs(2));
    }
}

/// Closes an app: it is asked, then its windows are. `hard` ends what is still there after that,
/// for an app that hangs; unsaved work in it is lost, so only a second press gets here.
pub fn close(id: &str, hard: bool) -> Result<(), String> {
    let m = member(id).ok_or("?")?;
    if gone(m, Duration::ZERO) {
        return Ok(());
    }
    if quits(m, Duration::from_secs(5)) {
        return Ok(());
    }
    let pids = running(m, &crate::procs::processes());
    crate::procs::close_windows(&pids);
    if gone(m, Duration::from_secs(3)) {
        return Ok(());
    }
    if hard {
        for pid in running(m, &crate::procs::processes()) {
            crate::procs::end(pid);
        }
        if gone(m, Duration::from_secs(3)) {
            return Ok(());
        }
    }
    Err("open".into())
}

fn failed(app: &AppHandle, id: &'static str, e: String) {
    if !e.is_empty() {
        crate::logs::write("family", &format!("{id}: {e}"));
    }
    FAILED.guard().get_or_insert_with(HashMap::new).insert(id, e);
    let _ = app.emit("family", ());
}

/// Installs an app or brings it up to date, in the background; progress is the job "app:<id>".
pub fn install(app: AppHandle, id: &str) -> Result<(), String> {
    let m = member(id).filter(|m| m.id != RETIRED.id).ok_or("?")?;
    let f = FOUND.guard().as_ref().and_then(|f| f.get(m.id).cloned()).unwrap_or_default();
    if let Some(u) = f.release.clone() {
        let Some(job) = crate::jobs::start(&format!("app:{}", m.id), &format!("{} {}", m.name, u.version)) else { return Ok(()) };
        failed(&app, m.id, String::new());
        std::thread::spawn(move || {
            let r = put(m, &u, f.private, &job);
            let cancelled = job.cancelled();
            drop(job);
            failed(&app, m.id, r.err().filter(|_| !cancelled).unwrap_or_default());
        });
        return Ok(());
    }
    let (local_exe, ver) = local_installer(m).ok_or_else(|| t("Kurulacak bir sürüm yok.", "There is no version to install."))?;
    let Some(job) = crate::jobs::start(&format!("app:{}", m.id), &format!("{} {}", m.name, ver)) else { return Ok(()) };
    failed(&app, m.id, String::new());
    std::thread::spawn(move || {
        let r = put_local(m, &local_exe, &ver, &job);
        let cancelled = job.cancelled();
        drop(job);
        failed(&app, m.id, r.err().filter(|_| !cancelled).unwrap_or_default());
    });
    Ok(())
}

/// Installs an app from a verified local installer in the pack cache.
fn put_local(m: &'static Member, src: &Path, ver: &str, job: &crate::jobs::Job) -> Result<(), String> {
    job.note(&t("Doğrulanıyor…", "Checking…"));
    let held = hold(src)?;
    if let Err(e) = verify_local_sha(src) {
        drop(held);
        return Err(e);
    }
    if job.cancelled() {
        drop(held);
        return Err(String::new());
    }
    let was = !running(m, &crate::procs::processes()).is_empty();
    if was {
        job.note(&t("Kapatılıyor…", "Closing it…"));
        ask_to_close(m);
    }
    job.note(&t("Kuruluyor…", "Installing…"));
    let done = run(std::process::Command::new(src).arg("/S"), Duration::from_secs(300));
    drop(held);
    back_again(m, was, done)?;
    let exe = m.home().join(m.exe);
    if !exe.is_file() {
        return Err(t("Kurulum bitti ama program yerinde yok.", "The installer finished but the program isn't there."));
    }
    let _ = foolmoon_core::apps::put(m.id, foolmoon_core::apps::App { name: m.name.into(), exe: exe.display().to_string(), version: ver.to_string(), ..foolmoon_core::apps::find(m.id).unwrap_or_default() });
    if was {
        let _ = open(m.id);
    }
    Ok(())
}

/// Fetches a release's installer, checks it and runs it.
fn put(m: &'static Member, u: &Update, private: bool, job: &crate::jobs::Job) -> Result<(), String> {
    let odd = || t("Kurulum dosyası beklenmeyen bir yerden geliyor; kurulmadı.", "The installer comes from an unexpected place, so it wasn't run.");
    if !ours(m, u) {
        return Err(odd());
    }
    // the plain address for everyone; with a key, the one GitHub keeps for programs
    let at = |plain: &str, api: &str| -> Result<String, String> {
        let (got, from) = if private { (api, format!("https://api.github.com/repos/{}/releases/assets/", m.repo)) } else { (plain, format!("https://github.com/{}/releases/download/", m.repo)) };
        if got.starts_with(&from) { Ok(got.to_string()) } else { Err(odd()) }
    };
    let bearer = private.then(key).flatten().map(|k| format!("Bearer {k}"));
    let mut head = vec![("Accept", "application/octet-stream")];
    if let Some(b) = &bearer {
        head.push(("Authorization", b));
    }
    if u.sig_url.is_empty() {
        return Err(t("Bu sürüm imzalanmamış; güvenliğin için kurulmadı.", "This release isn't signed, so it wasn't installed, for your safety."));
    }
    let dir = std::env::temp_dir().join("FoolMoon-update");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let dest = dir.join(&u.name);
    let _ = std::fs::remove_file(&dest);
    let size = crate::components::fetch_with(&at(&u.url, &u.api)?, &dest, &head, job.flag(), &mut |done, total| job.progress(done, if total > 0 { total } else { u.size.max(1) }))?;
    job.note(&t("Doğrulanıyor…", "Checking…"));
    let held = hold(&dest)?;
    let ok = (|| {
        let sha = updater::sha256_file(&dest).map_err(|e| e.to_string())?;
        if (u.size > 0 && size != u.size) || (!u.sha256.is_empty() && u.sha256 != sha) {
            return Err(t("İndirilen dosya doğrulanamadı; kurulmadı.", "The download didn't check out, so nothing was installed."));
        }
        let sig = small(&at(&u.sig_url, &u.sig_api)?, &head)?;
        if !updater::signature_ok(&u.name, &sha, &sig) {
            return Err(t("Kurulum dosyasının imzası doğrulanamadı; güvenliğin için kurulmadı.", "The installer's signature didn't check out, so it wasn't run, for your safety."));
        }
        Ok(())
    })();
    if let Err(e) = ok {
        drop(held);
        let _ = std::fs::remove_file(&dest);
        return Err(e);
    }
    if job.cancelled() {
        return Err(String::new());
    }
    let was = !running(m, &crate::procs::processes()).is_empty();
    if was {
        job.note(&t("Kapatılıyor…", "Closing it…"));
        ask_to_close(m);
    }
    job.note(&t("Kuruluyor…", "Installing…"));
    let done = run(std::process::Command::new(&dest).arg("/S"), Duration::from_secs(300));
    drop(held);
    let _ = std::fs::remove_file(&dest);
    back_again(m, was, done)?;
    let exe = m.home().join(m.exe);
    if !exe.is_file() {
        return Err(t("Kurulum bitti ama program yerinde yok.", "The installer finished but the program isn't there."));
    }
    let _ = foolmoon_core::apps::put(m.id, foolmoon_core::apps::App { name: m.name.into(), exe: exe.display().to_string(), version: u.version.clone(), ..foolmoon_core::apps::find(m.id).unwrap_or_default() });
    if was {
        let _ = open(m.id);
    }
    Ok(())
}

/// An app that was closed for an installer that then failed is opened again, as it was.
fn back_again(m: &'static Member, was: bool, done: Result<(), String>) -> Result<(), String> {
    if done.is_err() && was && running(m, &crate::procs::processes()).is_empty() {
        let _ = open(m.id);
    }
    done
}

/// Opens a file so that nobody can write, rename or replace it until this is dropped.
fn hold(p: &Path) -> Result<std::fs::File, String> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(p).map_err(|e| e.to_string())
}

/// A small text file of a release.
fn small(url: &str, head: &[(&str, &str)]) -> Result<String, String> {
    let mut r = crate::components::agent().get(url).header("User-Agent", "FoolMoon");
    for (k, v) in head {
        r = r.header(*k, *v);
    }
    let mut r = r.call().map_err(crate::tools::unreached)?;
    if r.status().as_u16() != 200 {
        return Err(format!("HTTP {}", r.status().as_u16()));
    }
    r.body_mut().with_config().limit(4096).read_to_string().map_err(|e| e.to_string())
}

/// Runs an installer or uninstaller to its end.
fn run(c: &mut std::process::Command, patience: Duration) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let mut child = c.creation_flags(0x0800_0000).spawn().map_err(|e| e.to_string())?;
    let until = Instant::now() + patience;
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => return Ok(()),
            Ok(Some(s)) if s.code() == Some(5) => return Err(t("Program hâlâ açık ve kapanmadı; işini kaydedip kapat, sonra yeniden dene.", "The program is still open; save your work, close it and try again.")),
            Ok(Some(s)) => return Err(t(&format!("Kurulum tamamlanmadı (kod {}).", s.code().unwrap_or(-1)), &format!("The installer didn't finish (code {}).", s.code().unwrap_or(-1)))),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(150)),
            Ok(None) => return Err(t("Kurulum çok uzun sürdü.", "The installer took too long.")),
            Err(e) => return Err(e.to_string()),
        }
    }
}

/// Removes an app with its own uninstaller. Its settings and files stay.
pub fn remove(app: &AppHandle, id: &str) -> Result<(), String> {
    let m = member(id).ok_or("?")?;
    let dir = m.program().and_then(|p| p.parent().map(Path::to_path_buf)).ok_or_else(|| missing(m))?;
    if !inside(&dir.join("x"), &m.home()) {
        return Err(t("Bu kopya FoolMoon’un klasöründe değil; kendi kaldırıcısıyla kaldır.", "This copy isn't in FoolMoon's folder; remove it with its own uninstaller."));
    }
    let (new, old) = (dir.join("uninstall.exe"), dir.join("uninstall.cmd"));
    if !new.is_file() && !old.is_file() {
        return Err(t("Kaldırıcısı bulunamadı.", "Its uninstaller wasn't found."));
    }
    close(m.id, false).map_err(|_| t(&format!("{} kapanmadı; önce onu kapat.", m.name), &format!("{} didn't close; close it first.", m.name)))?;
    let patience = Duration::from_secs(120);
    // an NSIS uninstaller goes on from a copy of itself unless told where it is, and would be
    // "finished" at once; the batch file of the first releases deletes itself on the way, which
    // cmd reports as a failure
    let r = if new.is_file() {
        use std::os::windows::process::CommandExt;
        run(std::process::Command::new(&new).raw_arg("/S").raw_arg(format!("_?={}", dir.display())), patience)
    } else {
        run(std::process::Command::new("cmd").arg("/c").arg(&old).current_dir(std::env::temp_dir()), patience).or(Ok(()))
    };
    let _ = std::fs::remove_file(&new);
    let _ = std::fs::remove_dir(&dir);
    if m.program().is_some() {
        return r.and(Err(t("Kaldırılamadı.", "It couldn't be removed.")));
    }
    let _ = foolmoon_core::apps::forget(m.id);
    let _ = app.emit("family", ());
    Ok(())
}

/* ---------- Ctrl+Shift+Esc ---------- */

static TASK: AtomicBool = AtomicBool::new(false);

/// Whether Ctrl+Shift+Esc is MoonTask's: chosen, and it is here to answer. Read by the keyboard
/// hook, so it is kept ready rather than looked up.
pub fn has_task_key() -> bool {
    TASK.load(Ordering::Relaxed)
}

pub fn refresh_task_key() {
    let on = foolmoon_core::shared::flag("taskMgrReplace").unwrap_or(false) && member("moontask").is_some_and(|m| m.program().is_some());
    TASK.store(on, Ordering::Relaxed);
    // MoonTask then keeps no keyboard hook of its own for the same key (one hook less on every key press); written only when it
    // changes, so this file's watch does not wake itself
    let _ = foolmoon_core::shared::set_flag("launcherTaskKey", on);
}

pub fn set_task_key(on: bool) -> Result<(), String> {
    foolmoon_core::shared::set_flag("taskMgrReplace", on).map_err(|e| e.to_string())?;
    refresh_task_key();
    Ok(())
}

/// Opens MoonTask without making the keyboard hook wait; Windows' own Task Manager if it will not.
pub fn task_key() {
    std::thread::spawn(|| {
        if open("moontask").is_err() {
            let _ = crate::shell::open("taskmgr.exe", "open");
        }
    });
}

/// For the installed apps, along with the launcher's own check every six hours; says so once.
pub fn check_quietly(app: &AppHandle) {
    if FAMILY.iter().all(|m| m.program().is_none()) {
        return;
    }
    check(app);
    let n: Vec<&str> = page().apps.iter().filter(|c| c.newer).map(|c| c.name).collect();
    if !n.is_empty() {
        let _ = app.emit("family-news", json!(n));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rel(setup: &str, v: &str, pre: bool) -> Value {
        let n = format!("{setup}_{v}_x64-setup.exe");
        let a = |n: String, id: u32| json!({"name": n, "size": 7, "url": format!("https://api.github.com/repos/zaorenn/moonfiles/releases/assets/{id}"), "browser_download_url": format!("https://github.com/zaorenn/moonfiles/releases/download/v{v}/{n}")});
        json!({"tag_name": format!("v{v}"), "prerelease": pre, "assets": [a(n.clone(), 1), a(format!("{n}.sig"), 2)]})
    }

    #[test]
    fn offers_the_right_release() {
        let m = member("moonfiles").unwrap();
        let list = json!([rel("MoonFiles", "1.3.0-beta.2", true), rel("MoonFiles", "1.2.0", false), rel("MoonTask", "9.0.0", false)]);
        let v = |beta| choose(&list, m, beta).map(|u| u.version);
        assert_eq!(v(false).as_deref(), Some("1.2.0"));
        assert_eq!(v(true).as_deref(), Some("1.3.0-beta.2"));
        // only betas so far: better one of them than nothing
        assert_eq!(choose(&json!([rel("MoonFiles", "0.1.0", true)]), m, false).map(|u| u.version).as_deref(), Some("0.1.0"));
        assert!(choose(&json!([rel("MoonTask", "9.0.0", false)]), m, true).is_none(), "another app's installer");
        let u = choose(&list, m, true).unwrap();
        assert!(u.api.ends_with("/assets/1") && u.sig_api.ends_with("/assets/2"));
    }

    #[test]
    fn an_installer_must_carry_its_app_and_version() {
        let m = member("moontask").unwrap();
        let u = |name: &str, version: &str| Update { name: name.into(), version: version.into(), ..Update::default() };
        assert!(ours(m, &u("MoonTask_0.9.0_x64-setup.exe", "0.9.0")));
        assert!(!ours(m, &u("MoonTask_0.8.0_x64-setup.exe", "0.9.0")), "an older one under a new tag");
        assert!(!ours(m, &u("MoonFiles_0.9.0_x64-setup.exe", "0.9.0")));
        assert!(!ours(m, &u(r"..\MoonTask_0.9.0_x64-setup.exe", "0.9.0")));
    }

    #[test]
    fn a_folder_holds_only_what_is_in_it() {
        let d = Path::new(r"C:\Users\a\AppData\Local\FoolMoon\MoonFiles");
        assert!(inside(Path::new(r"c:\users\A\appdata\local\foolmoon\moonfiles\peek.exe"), d));
        assert!(!inside(Path::new(r"C:\Users\a\AppData\Local\FoolMoon\MoonFilesOld\peek.exe"), d));
        assert!(!inside(d, d));
        assert!(!inside(Path::new(r"C:\x\firefox.exe"), Path::new("")));
    }

    #[test]
    fn a_held_file_cannot_be_swapped() {
        let p = std::env::temp_dir().join(format!("fm-hold-{}", std::process::id()));
        std::fs::write(&p, b"one").unwrap();
        let h = hold(&p).unwrap();
        assert!(std::fs::write(&p, b"two").is_err() && std::fs::remove_file(&p).is_err());
        assert_eq!(updater::sha256_file(&p).unwrap().len(), 64, "it can still be read");
        drop(h);
        std::fs::remove_file(&p).unwrap();
    }

    #[test]
    fn installers_are_waited_for() {
        let cmd = |a: &str| { let mut c = std::process::Command::new("cmd"); c.args(["/c", a]); c };
        assert!(run(&mut cmd("exit 0"), Duration::from_secs(10)).is_ok());
        assert!(run(&mut cmd("exit 3"), Duration::from_secs(10)).unwrap_err().contains('3'));
    }

    #[test]
    fn every_app_can_be_told_apart() {
        for (i, m) in FAMILY.iter().enumerate() {
            assert!(m.runs.contains(&m.exe) && m.repo.starts_with("zaorenn/") && !m.license.is_empty());
            assert!(FAMILY[..i].iter().all(|o| o.id != m.id && o.dir != m.dir && o.setup != m.setup));
        }
    }

    /// Asks GitHub itself, without a key, as a fresh install does.
    #[test]
    #[ignore = "needs the network"]
    fn every_app_can_be_installed_from_its_page() {
        let mut missing = Vec::new();
        for m in FAMILY.iter() {
            let f = ask(m, None, false);
            println!("{}: {:?} {}", m.id, f.release.as_ref().map(|u| (&u.version, u.size)), f.why);
            if f.release.is_none() {
                missing.push(m.id);
            }
        }
        assert!(missing.is_empty(), "nothing to install for {missing:?}");
    }
}

//! FoolMoon's own model engine, so MoonAgent works with nothing else installed.
//!
//! The first model download also fetches llama.cpp's llama-server (the Vulkan build when there
//! is a graphics card, the CPU build otherwise) into the app's bin folder; the model itself comes
//! from Hugging Face as a GGUF file, with its vision projector so it can see screenshots. The
//! server starts when MoonAgent needs it, speaks the OpenAI-compatible API on a local port, and
//! stops after a while unused so the graphics card is free for other things again.

use crate::models::{Model, CATALOG};
use crate::Lock;
use serde_json::{json, Value};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, Once, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::core::HSTRING;

pub const KIND: &str = "foolmoon";
const PORT: u16 = 11480;
pub const BASE: &str = "http://127.0.0.1:11480/v1";
const NO_WINDOW: u32 = 0x0800_0000;
const RELEASES: &str = "https://api.github.com/repos/ggml-org/llama.cpp/releases";

struct Server {
    child: Child,
    model: String,
    ctx: u32,
    /// It reads 4096 tokens at a time.
    big: bool,
    /// It was started for writing fast, whether or not its model can.
    fast: bool,
    guesses: bool,
}

static KEY: OnceLock<String> = OnceLock::new();

/// The key the engine asks for, new each time FoolMoon starts, so another program on this PC
/// cannot use the loaded model through the local port.
pub fn key() -> &'static str {
    KEY.get_or_init(|| {
        use std::hash::{BuildHasher, Hasher};
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0) ^ std::process::id() as u64;
        (0..4u64)
            .map(|i| {
                let mut h = std::collections::hash_map::RandomState::new().build_hasher();
                h.write_u64(seed.rotate_left(i as u32 * 16) ^ i);
                format!("{:016x}", h.finish())
            })
            .collect()
    })
}

/// Something already answers on the engine's port while FoolMoon's own server is not running.
fn port_taken() -> bool {
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], PORT));
    std::net::TcpStream::connect_timeout(&addr, Duration::from_millis(300)).is_ok()
}

/// Context window: the size chosen in Settings, or room for the tool list, a screenshot and a
/// long conversation sized to the graphics card (a context that does not fit spills into system
/// memory and every answer crawls).
pub(crate) fn context() -> u32 {
    match crate::settings::stored().moon_ctx {
        0 => match crate::models::pc().vram_mb {
            v if v >= 10_000 => 32_768,
            v if v >= 6_000 => 24_576,
            _ => 16_384,
        },
        n => n.clamp(8_192, 131_072),
    }
}

static SERVER: Mutex<Option<Server>> = Mutex::new(None);
static LAST_USE: AtomicU64 = AtomicU64::new(0);
/// Two models that both need the engine the first time fetch it once, one after the other.
static ENGINE_DL: Mutex<()> = Mutex::new(());
static WATCH: Once = Once::new();

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn bin() -> PathBuf {
    crate::tools::bin_dir().join("llama")
}

pub fn engine_exe() -> Option<PathBuf> {
    crate::components::find_exe(&bin(), "llama-server.exe", 2)
}

fn find(id: &str) -> Option<&'static Model> {
    CATALOG.iter().find(|m| m.id == id)
}

/* ---------- where the models live ---------- */

fn drive_root(p: &Path) -> PathBuf {
    match p.components().next() {
        Some(std::path::Component::Prefix(x)) => PathBuf::from(format!("{}\\", x.as_os_str().to_string_lossy())),
        _ => PathBuf::from("C:\\"),
    }
}

/// Bytes free on the drive that holds `p`, which does not have to exist yet.
pub fn free_bytes(p: &Path) -> u64 {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let mut free = 0u64;
    unsafe {
        let _ = GetDiskFreeSpaceExW(&HSTRING::from(drive_root(p).as_os_str()), Some(&mut free as *mut u64), None, None);
    }
    free
}

fn fixed_drives() -> Vec<PathBuf> {
    use windows::Win32::Storage::FileSystem::{GetDriveTypeW, GetLogicalDrives};
    const DRIVE_FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    (0..26u8)
        .filter(|i| mask & (1 << i) != 0)
        .map(|i| PathBuf::from(format!("{}:\\", (b'A' + i) as char)))
        .filter(|d| unsafe { GetDriveTypeW(&HSTRING::from(d.as_os_str())) } == DRIVE_FIXED)
        .collect()
}

/// The app's data folder, unless its drive is nearly full and another fixed drive has far more room:
/// models are several gigabytes and a full system drive makes Windows itself struggle.
fn auto_dir() -> PathBuf {
    let home = crate::tools::bin_dir().parent().map(|p| p.join("models")).unwrap_or_else(|| PathBuf::from("models"));
    let free = free_bytes(&home);
    if free >= 40_000_000_000 {
        return home;
    }
    match fixed_drives().into_iter().map(|d| (free_bytes(&d), d)).max_by_key(|x| x.0) {
        Some((f, d)) if f > free + 20_000_000_000 => d.join("FoolMoon Models"),
        _ => home,
    }
}

/// Where models are downloaded: the folder chosen in Settings, otherwise picked automatically.
pub fn models_dir() -> PathBuf {
    let s = crate::settings::stored();
    let chosen = s.models_dir.trim();
    if chosen.is_empty() {
        auto_dir()
    } else {
        PathBuf::from(chosen)
    }
}

fn stem(m: &Model) -> String {
    m.id.rsplit('/').next().unwrap_or(m.id).replace(':', "-").to_lowercase()
}
fn gguf_in(dir: &Path, m: &Model) -> PathBuf {
    dir.join(format!("{}.gguf", stem(m)))
}
/// The same model with the layers that guess ahead: its repo and its size in GB. Only those whose files were looked at.
pub fn fast_kind(m: &Model) -> Option<(String, f64)> {
    let gb = match m.id {
        "qwen3.5:2b" => 1.3,
        "qwen3.5:4b" => 2.8,
        "qwen3.5:9b" => 5.9,
        "qwen3.5:27b" => 17.1,
        _ => return None,
    };
    Some((m.hf.replace("-GGUF", "-MTP-GGUF"), gb))
}
/// Kept beside the usual file, so turning fast writing off needs no download.
fn fast_in(dir: &Path, m: &Model) -> PathBuf {
    dir.join(format!("{}.fast.gguf", stem(m)))
}
/// The file of a model that is used: the fast one while that is wanted, and whichever is here when only one is.
fn model_in(dir: &Path, m: &Model, fast: bool) -> Option<PathBuf> {
    let mut l = [gguf_in(dir, m), fast_in(dir, m)];
    if fast {
        l.reverse();
    }
    l.into_iter().find(|p| p.is_file())
}
fn fast_wanted() -> bool {
    crate::settings::stored().engine_fast
}
/// What fast writing needs for a model: "ready", "get" (another file of it has to be downloaded) or "none".
pub fn fast_state(id: &str) -> &'static str {
    let m = find(id);
    let here = match m {
        Some(m) => model_in(&models_dir(), m, true),
        None => crate::lmfiles::find(id).filter(|f| f.why.is_empty()).map(|f| f.path),
    };
    if here.and_then(|p| crate::lmfiles::head_of(&p)).is_some_and(|h| h.guesses) {
        "ready"
    } else if m.is_some_and(|m| fast_kind(m).is_some()) {
        "get"
    } else {
        "none"
    }
}
fn projector_in(dir: &Path, m: &Model) -> PathBuf {
    dir.join(format!("{}.mmproj.gguf", stem(m)))
}

/// The model file is here (the projector is optional: without it the model only reads text).
pub fn has(m: &Model) -> bool {
    model_in(&models_dir(), m, false).is_some()
}

/// How much of a stopped download of this model is on disk, waiting to be continued (or deleted).
pub fn partial(m: &Model) -> u64 {
    let dir = models_dir();
    part_len(&gguf_in(&dir, m)) + part_len(&fast_in(&dir, m)) + part_len(&projector_in(&dir, m))
}

/// The model takes images: its vision projector was downloaded too.
pub fn sees(id: &str) -> bool {
    files(id).is_some_and(|(_, eyes)| eyes.is_some())
}

/// The file of a model the engine can run, and the one that lets it see: one of FoolMoon's own, or of LM Studio's where it lies.
pub fn files(id: &str) -> Option<(PathBuf, Option<PathBuf>)> {
    match find(id) {
        Some(m) => {
            let dir = models_dir();
            model_in(&dir, m, fast_wanted()).map(|f| (f, Some(projector_in(&dir, m)).filter(|p| p.is_file())))
        }
        None => crate::lmfiles::find(id).map(|f| (f.path, f.eyes)),
    }
}

pub fn downloaded() -> Vec<&'static Model> {
    let dir = models_dir();
    CATALOG.iter().filter(|m| model_in(&dir, m, false).is_some()).collect()
}

/// The models being downloaded now.
pub fn pulling() -> Vec<String> {
    crate::jobs::ids("model:")
}

/// FoolMoon as a model provider, once a model has been downloaded with it or with LM Studio. It counts as running: the
/// server is started on demand by [`ensure`].
pub fn provider() -> Option<crate::moon::Provider> {
    let mut models: Vec<String> = downloaded().iter().map(|m| m.id.to_string()).collect();
    models.extend(crate::lmfiles::list().into_iter().filter(|f| f.why.is_empty()).map(|f| f.id));
    if models.is_empty() {
        return None;
    }
    Some(crate::moon::Provider {
        kind: KIND.into(),
        name: "FoolMoon".into(),
        base: BASE.into(),
        models,
        running: engine_exe().is_some(),
        installed: true,
    })
}

/* ---------- downloads ---------- */

fn http() -> ureq::Agent {
    ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_connect(Some(Duration::from_secs(15))).timeout_global(Some(Duration::from_secs(30))).http_status_as_error(false).build().into()
}

fn emit(id: &str, status: &str, done: u64, total: u64) {
    crate::jobs::progress(&format!("model:{id}"), done, total);
    let pct = if total > 0 { done as f64 / total as f64 } else { -1.0 };
    crate::moon::emit("model-pull", json!({"id": id, "status": status, "pct": pct, "done": done, "total": total}));
}

/// File sizes in a Hugging Face repo, so the progress bar covers the whole download and the free
/// space can be checked before anything starts.
fn hf_sizes(repo: &str) -> Result<Vec<(String, u64)>, String> {
    let mut r = http().get(&format!("https://huggingface.co/api/models/{repo}/tree/main")).header("User-Agent", "FoolMoon").call().map_err(crate::tools::unreached)?;
    if r.status().as_u16() != 200 {
        let code = r.status().as_u16();
        return Err(crate::tools::t(&format!("Hugging Face isteği geri çevirdi (HTTP {code})."), &format!("Hugging Face turned the request down (HTTP {code}).")));
    }
    let v: Value = r.body_mut().read_json().map_err(|e| e.to_string())?;
    Ok(v.as_array().map(|a| a.iter().filter_map(|f| Some((f["path"].as_str()?.to_string(), f["size"].as_u64()?))).collect()).unwrap_or_default())
}

const DOWNLOADS: &str = "https://github.com/ggml-org/llama.cpp/releases/download/";

/// The file of a release whose name ends so: its address, its size and its sum.
fn asset_in(rel: &Value, want: &str) -> Option<(String, u64, Option<String>)> {
    let a = rel["assets"].as_array()?.iter().find(|a| a["name"].as_str().is_some_and(|n| n.starts_with("llama-") && n.ends_with(want)))?;
    let url = a["browser_download_url"].as_str().filter(|u| u.starts_with(DOWNLOADS))?;
    Some((url.to_string(), a["size"].as_u64().unwrap_or(0), a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).map(str::to_string)))
}

/// The stable llama.cpp build for this PC: Vulkan runs on NVIDIA, AMD and Intel graphics alike.
fn engine_asset() -> Result<(String, u64, Option<String>), String> {
    let gpu = crate::models::pc().vram_mb > 0;
    let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
    let want = format!("-bin-win-{}-{arch}.zip", if gpu { "vulkan" } else { "cpu" });
    let ask = |at: &str| -> Result<Value, String> {
        let mut r = http().get(&format!("{RELEASES}{at}")).header("User-Agent", "FoolMoon").header("Accept", "application/vnd.github+json").call().map_err(crate::tools::unreached)?;
        let code = r.status().as_u16();
        if code != 200 {
            return Err(crate::tools::t(&format!("GitHub isteği geri çevirdi (HTTP {code})."), &format!("GitHub turned the request down (HTTP {code}).")));
        }
        r.body_mut().read_json().map_err(|e| e.to_string())
    };
    // the stable release names the build it is in a small file of its own; the builds themselves are all marked as early ones
    let latest = ask("/latest")?;
    if let Some(a) = asset_in(&latest, &want) {
        return Ok(a);
    }
    let note = latest["assets"].as_array().into_iter().flatten().find(|a| a["name"] == "nightly-tag.txt").and_then(|a| a["browser_download_url"].as_str()).filter(|u| u.starts_with(DOWNLOADS));
    let tag = note.and_then(|u| http().get(u).header("User-Agent", "FoolMoon").call().ok()?.body_mut().read_to_string().ok()).unwrap_or_default();
    let tag = tag.trim();
    if tag.strip_prefix('b').is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())) {
        if let Some(a) = ask(&format!("/tags/{tag}")).ok().and_then(|r| asset_in(&r, &want)) {
            return Ok(a);
        }
    }
    let rels = ask("?per_page=10")?;
    if let Some(a) = rels.as_array().into_iter().flatten().find_map(|r| asset_in(r, &want)) {
        return Ok(a);
    }
    Err("llama.cpp build not found".into())
}

fn part_len(p: &Path) -> u64 {
    let part = p.with_extension(format!("{}.part", p.extension().and_then(|e| e.to_str()).unwrap_or("")));
    std::fs::metadata(part).map(|m| m.len()).unwrap_or(0)
}

fn gb(b: u64) -> String {
    format!("{:.1}", b as f64 / 1e9)
}

/// Downloads a model (and the engine, the first time), reporting progress as `model-pull`.
pub fn pull(id: &str) -> Result<(), String> {
    let tr = crate::tools::tr();
    let m = find(id).ok_or("unknown model")?;
    let Some(job) = crate::jobs::start(&format!("model:{id}"), m.name) else {
        return Err(if tr { "Bu model zaten iniyor.".into() } else { "This model is already downloading.".into() });
    };
    let r = pull_inner(m, tr, job.flag());
    drop(job);
    match &r {
        Ok(()) => emit(id, "success", 1, 1),
        Err(e) if e == "cancelled" => emit(id, "cancelled", 0, 0),
        Err(e) => crate::moon::emit("model-pull", json!({"id": id, "status": "error", "error": e, "pct": 0, "done": 0, "total": 0})),
    }
    r
}

/// The engine alone, for models that are here already; told as the download of a model called "engine". Takes its place when it is newer.
pub fn pull_engine() -> Result<(), String> {
    let Some(job) = crate::jobs::start("model:engine", "llama.cpp") else { return Err(crate::tools::t("Motor zaten iniyor.", "The engine is already downloading.")) };
    let get = || -> Result<(), String> {
        emit("engine", "engine", 0, 0);
        let (url, size, sum) = engine_asset()?;
        std::fs::create_dir_all(crate::tools::bin_dir()).map_err(|e| e.to_string())?;
        let _engine = ENGINE_DL.guard();
        let zip = bin().with_extension("zip");
        crate::components::fetch_verified(&url, &zip, sum.as_deref(), job.flag(), &mut |done, _| emit("engine", "engine", done.min(size), size))?;
        unpack_engine(&zip)
    };
    let r = get();
    drop(job);
    match &r {
        Ok(()) => emit("engine", "success", 1, 1),
        Err(e) if e == "cancelled" => emit("engine", "cancelled", 0, 0),
        Err(e) => crate::moon::emit("model-pull", json!({"id": "engine", "status": "error", "error": e, "pct": 0, "done": 0, "total": 0})),
    }
    r
}

fn pull_inner(m: &'static Model, tr: bool, cancel: &AtomicBool) -> Result<(), String> {
    // Settle the folder now, so the model does not seem to vanish if the drives fill up later.
    let mut s = crate::settings::get();
    if s.models_dir.trim().is_empty() {
        s.models_dir = auto_dir().display().to_string();
        crate::settings::set(s);
    }
    let dir = models_dir();
    emit(m.id, "starting", 0, 0);
    // with fast writing on, the file that can do it; the projector is the same in both
    let fast = if fast_wanted() { fast_kind(m).map(|f| f.0) } else { None };
    let hf = fast.as_deref().unwrap_or(m.hf);
    let sizes = hf_sizes(hf)?;
    let size_of = |f: &str| sizes.iter().find(|(p, _)| p == f).map(|(_, s)| *s);
    let main = size_of(m.file).ok_or("the model file is missing on Hugging Face")?;
    let proj = if m.sees { size_of(m.mmproj) } else { None };
    // an engine of long ago does not know the models of today: it is renewed with the next model, when nothing runs on it
    let old = engine_old() && SERVER.guard().is_none();
    let engine = if engine_exe().is_none() { Some(engine_asset()?) } else if old { engine_asset().ok() } else { None };

    // (status, url, destination, size, known sha256)
    let mut parts: Vec<(&str, String, PathBuf, u64, Option<String>)> = Vec::new();
    if let Some((url, size, sum)) = &engine {
        parts.push(("engine", url.clone(), bin().with_extension("zip"), *size, sum.clone()));
    }
    let gguf = if fast.is_some() { fast_in(&dir, m) } else { gguf_in(&dir, m) };
    if !gguf.is_file() {
        parts.push(("model", format!("https://huggingface.co/{hf}/resolve/main/{}", m.file), gguf.clone(), main, None));
    }
    if let Some(size) = proj {
        let p = projector_in(&dir, m);
        if !p.is_file() {
            parts.push(("vision", format!("https://huggingface.co/{hf}/resolve/main/{}", m.mmproj), p, size, None));
        }
    }

    // Is there room? Count what is still missing on each drive, plus a little to spare.
    for root in parts.iter().map(|p| drive_root(&p.2)).collect::<std::collections::BTreeSet<_>>() {
        let need: u64 = parts.iter().filter(|p| drive_root(&p.2) == root).map(|p| p.3.saturating_sub(part_len(&p.2))).sum::<u64>() + 500_000_000;
        let free = free_bytes(&root);
        if free < need {
            let d = root.display().to_string();
            return Err(if tr {
                format!("{d} diskinde yer yok: {} GB gerekiyor, {} GB boş. Model klasörünü başka bir diske alıp tekrar dene.", gb(need), gb(free))
            } else {
                format!("Not enough room on {d}: {} GB needed, {} GB free. Move the models folder to another drive and try again.", gb(need), gb(free))
            });
        }
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(crate::tools::bin_dir()).map_err(|e| e.to_string())?;

    let total: u64 = parts.iter().map(|p| p.3).sum();
    let mut before = 0u64;
    for (status, url, dest, size, sum) in &parts {
        // another download may be fetching the engine: wait for it, and skip it if it is there now
        let _engine = (*status == "engine").then(|| ENGINE_DL.lock().unwrap_or_else(|e| e.into_inner()));
        if *status == "engine" && engine_exe().is_some() && !(old && engine_old()) {
            before += size;
            continue;
        }
        let mut last = 0u64;
        crate::components::fetch_verified(url, dest, sum.as_deref(), cancel, &mut |done, _| {
            last = done;
            emit(m.id, status, before + done.min(*size), total);
        })?;
        before += (*size).max(last);
        if *status == "engine" {
            unpack_engine(dest)?;
        }
    }
    if !gguf.is_file() {
        return Err(crate::components::short());
    }
    Ok(())
}

/// The engine was put there more than two months ago.
fn engine_old() -> bool {
    engine_exe().and_then(|p| std::fs::metadata(p).ok()?.created().ok()?.elapsed().ok()).is_some_and(|a| a > Duration::from_secs(60 * 86_400))
}

fn unpack_engine(zip: &Path) -> Result<(), String> {
    let dir = bin();
    // the one that works stays until the new one is whole
    let new = dir.with_extension("new");
    let _ = std::fs::remove_dir_all(&new);
    let st = crate::components::unzip(zip, &new);
    let _ = std::fs::remove_file(zip);
    let whole = st.is_ok() && crate::components::find_exe(&new, "llama-server.exe", 2).is_some();
    if whole {
        stop();
        let _ = std::fs::remove_dir_all(&dir);
    }
    if !whole || std::fs::rename(&new, &dir).is_err() || engine_exe().is_none() {
        let _ = std::fs::remove_dir_all(&new);
        if engine_exe().is_some() {
            return Ok(());
        }
        return Err(crate::tools::t("llama-server.exe indirilen arşivden çıkarılamadı; yeniden dene.", "llama-server.exe could not be unpacked from the download; try again."));
    }
    Ok(())
}

/// Cancels one model's download, or every one when no id is given.
pub fn cancel(id: Option<&str>) {
    match id {
        Some(id) => crate::jobs::cancel(Some(&format!("model:{id}"))),
        None => crate::jobs::cancel(Some("model:")),
    };
}

/// Deletes a downloaded model (stopping the server first if it is the one loaded).
pub fn remove(id: &str) -> Result<(), String> {
    let m = find(id).ok_or("unknown model")?;
    if SERVER.guard().as_ref().is_some_and(|s| s.model == id) {
        stop();
    }
    let dir = models_dir();
    for p in [gguf_in(&dir, m), fast_in(&dir, m), projector_in(&dir, m)] {
        let _ = std::fs::remove_file(p.with_extension("gguf.part"));
        if p.is_file() {
            std::fs::remove_file(&p).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Moves the downloaded models to `to` and keeps them there from now on.
pub fn move_to(to: &Path) -> Result<(), String> {
    if !pulling().is_empty() {
        return Err("busy".into());
    }
    let from = models_dir();
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    // copying gigabytes to another drive at full priority stalls everything else on the PC
    let _quiet = crate::components::Background::begin();
    if from != to {
        stop();
        for e in std::fs::read_dir(&from).into_iter().flatten().flatten() {
            let p = e.path();
            let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            // only FoolMoon's own: another program may keep its models in the same folder
            if !CATALOG.iter().any(|m| gguf_in(&from, m) == p || fast_in(&from, m) == p || projector_in(&from, m) == p) {
                continue;
            }
            let dest = to.join(&name);
            if std::fs::rename(&p, &dest).is_err() {
                // another drive: copied under another name until it is whole, then the original goes
                let half = to.join(format!("{name}.moving"));
                let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                let done = std::fs::copy(&p, &half).map_err(|e| e.to_string()).and_then(|n| if n == size { std::fs::rename(&half, &dest).map_err(|e| e.to_string()) } else { Err(crate::components::short()) });
                if let Err(e) = done {
                    let _ = std::fs::remove_file(&half);
                    return Err(e);
                }
                let _ = std::fs::remove_file(&p);
            }
        }
    }
    let mut s = crate::settings::get();
    s.models_dir = to.display().to_string();
    crate::settings::set(s);
    Ok(())
}

/* ---------- the server ---------- */

/// A job that ends the server together with FoolMoon, even if FoolMoon crashes.
fn job() -> Option<isize> {
    static JOB: OnceLock<Option<isize>> = OnceLock::new();
    *JOB.get_or_init(|| unsafe {
        use windows::Win32::System::JobObjects::*;
        let job = CreateJobObjectW(None, None).ok()?;
        let mut info = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        info.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, &info as *const _ as *const _, std::mem::size_of_val(&info) as u32).ok()?;
        Some(job.0 as isize)
    })
}

pub(crate) fn tie_to_app(child: &Child) {
    use std::os::windows::io::AsRawHandle;
    tie_handle(child.as_raw_handle());
}

/// Puts a process (and everything it starts later) into FoolMoon's job, so it ends with FoolMoon.
pub(crate) fn tie_handle(h: std::os::windows::io::RawHandle) {
    use windows::Win32::Foundation::HANDLE;
    if let Some(j) = job() {
        unsafe {
            let _ = windows::Win32::System::JobObjects::AssignProcessToJobObject(HANDLE(j as *mut _), HANDLE(h as *mut _));
        }
    }
}

/// Whether FoolMoon started this process for itself: what it did is in its job, an app it only opened for the user is not.
pub(crate) fn tied(pid: u32) -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    let Some(j) = job() else { return false };
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return false };
        let mut yes = Default::default();
        let asked = windows::Win32::System::JobObjects::IsProcessInJob(h, Some(HANDLE(j as *mut _)), &mut yes);
        let _ = CloseHandle(h);
        asked.is_ok() && yes.as_bool()
    }
}

/// Ends a process and every process under it. Killing only `cmd.exe` or `powershell.exe` leaves
/// the node.exe or python.exe it started running.
pub(crate) fn kill_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    let _ = std::process::Command::new("taskkill.exe").args(["/T", "/F", "/PID", &pid.to_string()]).creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status();
}

pub fn touch() {
    LAST_USE.store(now(), Ordering::Relaxed);
}

/// The model the server has loaded, if it is running.
pub fn loaded() -> Option<String> {
    let mut g = SERVER.guard();
    let s = g.as_mut()?;
    matches!(s.child.try_wait(), Ok(None)).then(|| s.model.clone())
}

/// The engine runs `id` with the context Settings asks for now.
pub fn ready_for(id: &str) -> bool {
    let mut g = SERVER.guard();
    g.as_mut().is_some_and(|s| s.model == id && s.ctx == context() && matches!(s.child.try_wait(), Ok(None)))
}

pub fn stop() {
    if let Some(mut s) = SERVER.guard().take() {
        let _ = s.child.kill();
        let _ = s.child.wait();
    }
}

/// The 8-bit KV cache (flash attention on, keys and values at q8_0) halves the memory the context
/// takes, so a 9B model gets 32K on an 8 GB card. A GPU or model it doesn't work with makes the
/// server stop at start; it is then started without, for the rest of the session.
static PLAIN_KV: AtomicBool = AtomicBool::new(false);
/// The big batch did not find room here: the usual one for the rest of the session.
static SMALL_BATCH: AtomicBool = AtomicBool::new(false);

/// Guessing ahead made the engine stop: not again in this session.
static NO_GUESS: AtomicBool = AtomicBool::new(false);

/// Whether to write with the model's own guesses. Measured with Qwen3.5 9B wholly on an RTX 4070 Ti SUPER, two words ahead: a talk is
/// written at 116 tokens a second and not 98, a text given back changed at 179 and not 99, the tools at 171 and not 98; a long text is
/// read 15% slower. Only for a model that fits the card: nothing else was measured.
fn guesses(wanted: bool, head: &crate::lmfiles::Head, need_mb: u64, free_mb: u64) -> bool {
    wanted && head.guesses && free_mb >= need_mb
}

/// Whether to read a prompt 4096 tokens at a time. Measured with 16 000 tokens on an RTX 4070 Ti SUPER with 9 GB of it left free: a
/// mixture of experts that does not fit the card (35B-A3B) is read in 6 to 8 s and not in 27 to 35, and writes as fast. One that fits
/// gains nothing from it, and one without experts got slower (9B: 4.0 s and not 3.1).
fn big_batch(moe: bool, need_mb: u64, free_mb: u64) -> bool {
    moe && free_mb > 0 && need_mb > free_mb
}
/// The server stopped by itself while loading (rather than timing out or being stopped).
static DIED: AtomicBool = AtomicBool::new(false);

fn last_log_line() -> String {
    std::fs::read_to_string(bin().join("server.log"))
        .ok()
        .and_then(|t| t.lines().rev().map(str::trim).find(|l| !l.is_empty()).map(String::from))
        .unwrap_or_default()
}

/// Makes sure the server is up with `id` loaded, starting or switching it as needed. Blocks until
/// the model is ready to answer.
pub fn ensure(id: &str) -> Result<(), String> {
    touch();
    let tr = crate::tools::tr();
    let (gguf, eyes) = files(id).ok_or_else(|| if tr { format!("{id} indirilmemiş.") } else { format!("{id} is not downloaded.") })?;
    let exe = engine_exe().ok_or_else(|| if tr { "FoolMoon motoru eksik; modeli Ayarlar ▸ MoonAgent’tan yeniden indir.".to_string() } else { "FoolMoon’s engine is missing; download the model again in Settings ▸ MoonAgent.".to_string() })?;
    {
        let mut g = SERVER.guard();
        let ctx = context();
        let fast = fast_wanted();
        // it stopped by itself while guessing ahead
        if g.as_mut().is_some_and(|s| s.guesses && matches!(s.child.try_wait(), Ok(Some(_)))) && !NO_GUESS.swap(true, Ordering::Relaxed) {
            crate::logs::write("foolmoon", &format!("engine: stopped while guessing ahead ({}); going on without", last_log_line()));
        }
        let alive = g.as_mut().is_some_and(|s| s.model == id && s.ctx == ctx && s.fast == fast && matches!(s.child.try_wait(), Ok(None)));
        if !alive {
            if let Some(mut old) = g.take() {
                let _ = old.child.kill();
                let _ = old.child.wait();
            }
            if port_taken() {
                return Err(if tr { format!("{PORT} numaralı portu başka bir program kullanıyor; o kapanınca model başlayabilir.") } else { format!("Another program is using port {PORT}; the model can start once it is closed.") });
            }
            let size = |p: PathBuf| std::fs::metadata(p).map(|m| m.len() >> 20).unwrap_or(0);
            let head = crate::lmfiles::head_of(&gguf).unwrap_or_default();
            let need = size(gguf.clone()) + eyes.clone().map_or(0, size) + crate::moon::overhead_mb(ctx as u64);
            crate::res::room_for_model(need);
            let log = std::fs::File::create(bin().join("server.log")).map_err(|e| e.to_string())?;
            let mut cmd = Command::new(&exe);
            cmd.arg("-m").arg(&gguf).args(["--host", "127.0.0.1", "--port", &PORT.to_string(), "--api-key", key(), "--alias", id, "-c", &(if head.ctx > 0 { ctx.min(head.ctx) } else { ctx }).to_string(), "-np", "1", "--jinja", "--no-webui"]);
            // a prompt that differs in the middle still reuses what it shares with the last one
            cmd.args(["--cache-reuse", "256"]);
            if !PLAIN_KV.load(Ordering::Relaxed) {
                cmd.args(["-fa", "on", "-ctk", "q8_0", "-ctv", "q8_0"]);
            }
            let free = crate::stats::vram_free_mb().unwrap_or_else(|| crate::models::pc().vram_mb);
            let big = !SMALL_BATCH.load(Ordering::Relaxed) && big_batch(head.moe(), need, free);
            let guess = !NO_GUESS.load(Ordering::Relaxed) && guesses(fast, &head, need, free);
            if guess {
                cmd.args(["--spec-type", "draft-mtp", "--spec-draft-n-max", "2"]);
            }
            if big {
                cmd.args(["-b", "4096", "-ub", "4096"]);
            }
            if let Some(proj) = eyes {
                cmd.arg("--mmproj").arg(proj);
            }
            if let Some(d) = exe.parent() {
                cmd.current_dir(d);
            }
            let err = log.try_clone().map_err(|e| e.to_string())?;
            cmd.stdin(Stdio::null()).stdout(log).stderr(err).creation_flags(NO_WINDOW);
            let child = cmd.spawn().map_err(|e| e.to_string())?;
            tie_to_app(&child);
            *g = Some(Server { child, model: id.to_string(), ctx, big, fast, guesses: guess });
        }
    }
    WATCH.call_once(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_secs(30));
            // without a request for as long as res.rs says, its memory goes back
            if loaded().is_some() && crate::res::model_rests(Duration::from_secs(now().saturating_sub(LAST_USE.load(Ordering::Relaxed)))) {
                stop();
            }
        });
    });
    DIED.store(false, Ordering::Relaxed);
    let (big, guess) = SERVER.guard().as_ref().map_or((false, false), |s| (s.big, s.guesses));
    let r = wait_ready(tr);
    if r.is_err() && guess && DIED.load(Ordering::Relaxed) && !NO_GUESS.swap(true, Ordering::Relaxed) {
        crate::logs::write("foolmoon", &format!("engine: {id} did not start guessing ahead ({}); starting it without", last_log_line()));
        return ensure(id);
    }
    if r.is_err() && big && DIED.load(Ordering::Relaxed) && !SMALL_BATCH.swap(true, Ordering::Relaxed) {
        crate::logs::write("foolmoon", &format!("engine: {id} did not start with the big batch ({}); starting it with the usual one", last_log_line()));
        return ensure(id);
    }
    if r.is_err() && DIED.load(Ordering::Relaxed) && !PLAIN_KV.swap(true, Ordering::Relaxed) {
        crate::logs::write("foolmoon", &format!("engine: {id} did not start with the 8-bit KV cache ({}); starting it without", last_log_line()));
        return ensure(id);
    }
    r
}

fn wait_ready(tr: bool) -> Result<(), String> {
    let quick: ureq::Agent = ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(Duration::from_secs(2))).http_status_as_error(false).build().into();
    let start = Instant::now();
    loop {
        // 503 while the model loads, 200 once it answers
        if quick.get(&format!("http://127.0.0.1:{PORT}/health")).call().is_ok_and(|r| r.status().as_u16() == 200) {
            touch();
            return Ok(());
        }
        {
            let mut g = SERVER.guard();
            let Some(s) = g.as_mut() else {
                return Err("stopped".into());
            };
            if let Ok(Some(_)) = s.child.try_wait() {
                *g = None;
                DIED.store(true, Ordering::Relaxed);
                let why = last_log_line();
                return Err(if tr { format!("Model başlatılamadı. {why}") } else { format!("The model could not start. {why}") });
            }
        }
        if start.elapsed() > Duration::from_secs(240) {
            stop();
            return Err(if tr { "Model yüklenirken zaman aşımı oldu.".into() } else { "The model took too long to load.".into() });
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_big_batch_only_for_experts_that_do_not_fit() {
        assert!(big_batch(true, 16_000, 7_000));
        assert!(!big_batch(true, 6_000, 7_000), "fits");
        assert!(!big_batch(false, 16_000, 7_000), "no experts");
        assert!(!big_batch(true, 16_000, 0), "no graphics card");
    }

    #[test]
    fn it_guesses_ahead_only_when_asked_able_and_fitting() {
        let can = crate::lmfiles::Head { guesses: true, ..Default::default() };
        assert!(guesses(true, &can, 7_000, 9_000));
        assert!(!guesses(false, &can, 7_000, 9_000), "not asked for");
        assert!(!guesses(true, &Default::default(), 7_000, 9_000), "its file cannot");
        assert!(!guesses(true, &can, 7_000, 6_000), "does not fit");
    }

    #[test]
    fn the_fast_file_lies_beside_the_usual_one() {
        let d = std::env::temp_dir().join(format!("fm-fast-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let m = find("qwen3.5:4b").unwrap();
        assert_eq!(model_in(&d, m, true), None);
        std::fs::write(gguf_in(&d, m), b"").unwrap();
        assert_eq!(model_in(&d, m, true), Some(gguf_in(&d, m)), "until it is downloaded");
        std::fs::write(fast_in(&d, m), b"").unwrap();
        assert_eq!((model_in(&d, m, true), model_in(&d, m, false)), (Some(fast_in(&d, m)), Some(gguf_in(&d, m))));
        assert_eq!(fast_kind(m).unwrap().0, "unsloth/Qwen3.5-4B-MTP-GGUF");
        assert!(fast_kind(find("qwen3-vl:4b").unwrap()).is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn the_builds_file_is_found_by_its_end() {
        let f = |n: &str| json!({"name": n, "size": 5, "digest": "sha256:ab", "browser_download_url": format!("{DOWNLOADS}b1/{n}")});
        let r = json!({"assets": [f("cudart-llama-bin-win-vulkan-x64.zip"), f("llama-b1-bin-win-cpu-x64.zip"), f("llama-b1-bin-win-vulkan-x64.zip")]});
        assert_eq!(asset_in(&r, "-bin-win-vulkan-x64.zip"), Some((format!("{DOWNLOADS}b1/llama-b1-bin-win-vulkan-x64.zip"), 5, Some("ab".into()))));
        assert_eq!(asset_in(&json!({"assets": [{"name": "nightly-tag.txt"}]}), "-bin-win-vulkan-x64.zip"), None);
    }

    /// Asks GitHub for the build; nothing is downloaded.
    #[test]
    #[ignore]
    fn the_engine_can_be_had_today() {
        let (url, size, sum) = engine_asset().unwrap();
        println!("{url} {} MB", size >> 20);
        assert!(size > 1 << 20 && sum.is_some());
    }

    /// FM_MODEL: one of LM Studio's, by its name here; the engine has to be in the trial's own folder.
    #[test]
    #[ignore]
    fn a_model_of_lm_studios_answers() {
        let id = std::env::var("FM_MODEL").unwrap();
        // FM_FAST: with fast writing, where the model's file can
        let mut s = crate::settings::stored();
        s.engine_fast = std::env::var_os("FM_FAST").is_some();
        s.models_dir = std::env::var("FM_MODELS").unwrap_or_default();
        crate::settings::put(s);
        let t = Instant::now();
        ensure(&id).unwrap();
        let (big, guess) = SERVER.guard().as_ref().map(|s| (s.big, s.guesses)).unwrap();
        println!("up in {:?}, big batch {big}, guesses {guess}", t.elapsed());
        let ask = json!({"model": id, "max_tokens": 30, "messages": [{"role": "user", "content": "Say only: ready"}], "chat_template_kwargs": {"enable_thinking": false}});
        let v: Value = http().post(&format!("{BASE}/chat/completions")).header("Authorization", &format!("Bearer {}", key())).send_json(ask).unwrap().body_mut().read_json().unwrap();
        stop();
        println!("{}", v["choices"][0]["message"]["content"]);
        assert!(v["choices"][0]["message"]["content"].as_str().is_some_and(|s| s.to_lowercase().contains("ready")));
    }

    #[test]
    fn names_files_per_model() {
        let dir = Path::new("D:\\M");
        let q = find("qwen3.5:9b").unwrap();
        assert_eq!(gguf_in(dir, q), Path::new("D:\\M\\qwen3.5-9b.gguf"));
        assert_eq!(projector_in(dir, q), Path::new("D:\\M\\qwen3.5-9b.mmproj.gguf"));
        let h = find("hf.co/Hcompany/Holo-3.1-35B-A3B-GGUF").unwrap();
        assert_eq!(gguf_in(dir, h), Path::new("D:\\M\\holo-3.1-35b-a3b-gguf.gguf"));
        assert_eq!(drive_root(Path::new("D:\\FoolMoon Models")), Path::new("D:\\"));
        assert!(CATALOG.iter().all(|m| !m.hf.is_empty() && m.file.ends_with(".gguf") && m.mmproj.ends_with(".gguf")));
    }
}

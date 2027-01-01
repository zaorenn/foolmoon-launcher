//! Optional downloads, installed only when the user presses Install in Settings ▸ Components:
//! whisper.cpp's command-line tool and a Whisper model for offline dictation, yt-dlp for the
//! subtitles of YouTube videos in a browser. Everything goes to %APPDATA%\app.foolmoon\bin and
//! can be removed from the same page.

use serde::Serialize;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

thread_local! {
    /// The job running on this thread and its Cancel. Several installs can run at once, each on
    /// its own thread; the job list in jobs.rs keeps them apart.
    static MINE: RefCell<Option<(String, Arc<AtomicBool>)>> = const { RefCell::new(None) };
}
/// Installs that write the same files take turns: whisper.cpp replaces its folder, the Python
/// voices share one Python, and Piper's voices sit in Piper's folder. Whisper models are files of
/// their own and go side by side with anything.
static WHISPER_LANE: Mutex<()> = Mutex::new(());
static PYTHON_LANE: Mutex<()> = Mutex::new(());
static PIPER_LANE: Mutex<()> = Mutex::new(());

fn lane(id: &str) -> Option<&'static Mutex<()>> {
    match id {
        "whisper" => Some(&WHISPER_LANE),
        "kokoro" | "moss" | "chatterbox" => Some(&PYTHON_LANE),
        _ if id == "piper" || id.starts_with("piper:") => Some(&PIPER_LANE),
        _ => None,
    }
}

fn my_cancel() -> Arc<AtomicBool> {
    MINE.with(|m| m.borrow().as_ref().map(|(_, f)| f.clone())).unwrap_or_default()
}

/// Says what the install on this thread is doing, in the job list.
pub(crate) fn note(msg: &str) {
    if let Some(id) = MINE.with(|m| m.borrow().as_ref().map(|(id, _)| id.clone())) {
        crate::jobs::note(&id, msg);
    }
}

fn job_progress(done: u64, total: u64) {
    if let Some(id) = MINE.with(|m| m.borrow().as_ref().map(|(id, _)| id.clone())) {
        crate::jobs::progress(&id, done, total);
    }
}

#[derive(Serialize)]
pub struct Component {
    pub id: &'static str,
    pub name: String,
    pub source: &'static str,
    pub size: &'static str,
    pub installed: bool,
    pub path: String,
    /// The one to pick on this PC (the Whisper model that suits its processor and memory).
    pub recommended: bool,
    /// Installed, but a better build exists for this PC (whisper.cpp for its NVIDIA card).
    pub upgrade: bool,
}

const WHISPER_REPO: &str = "https://github.com/ggml-org/whisper.cpp";
const YTDLP_REPO: &str = "https://github.com/yt-dlp/yt-dlp";
/// What yt-dlp works YouTube's own scripts out with: without it the site gives only some of its qualities, or nothing.
const QJS_EXE: &str = "https://github.com/quickjs-ng/quickjs/releases/download/v0.19.0/qjs-windows-x86_64.exe";
const YTDLP_EXE: &str = "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
const MODELS: &str = "https://huggingface.co/ggerganov/whisper.cpp";

fn bin() -> PathBuf {
    crate::tools::bin_dir()
}

pub(crate) fn find_exe(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        if p.is_file() && p.file_name().is_some_and(|f| f.to_string_lossy().eq_ignore_ascii_case(name)) {
            return Some(p);
        }
    }
    if depth == 0 {
        return None;
    }
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| p.is_dir()).find_map(|p| find_exe(&p, name, depth - 1))
}

fn whisper_exe() -> Option<PathBuf> {
    find_exe(&bin().join("whisper"), "whisper-cli.exe", 3).or_else(|| crate::tools::find_bin("whisper-cli"))
}

/// Whisper models, best first.
const WHISPER_MODELS: [&str; 3] = ["model-turbo", "model-small", "model-base"];

fn model(id: &str) -> PathBuf {
    bin().join(match id {
        // large-v3-turbo, 5-bit: nearly the large model's accuracy at a third of the size
        "model-turbo" => "ggml-large-v3-turbo-q5_0.bin",
        "model-small" => "ggml-small.bin",
        _ => "ggml-base.bin",
    })
}

/// The smallest Whisper model. It only listens for the name, on the processor, so that the big one need not wait on the graphics card.
pub fn ear_file() -> PathBuf {
    bin().join("ggml-tiny-q5_1.bin")
}

/// whisper-cli and the model to listen with: the one picked in Settings ▸ Dictation when it is
/// installed, otherwise the best installed one. large-v3-turbo wants the graphics card: on the
/// processor alone it takes seconds for a short sentence, so a smaller model that is there wins.
pub fn whisper() -> Option<(PathBuf, PathBuf)> {
    let exe = whisper_exe()?;
    let picked = crate::settings::stored().dict_model;
    if WHISPER_MODELS.contains(&picked.as_str()) && model(&picked).is_file() {
        return Some((exe, model(&picked)));
    }
    let have: Vec<PathBuf> = WHISPER_MODELS.into_iter().map(model).filter(|p| p.is_file()).collect();
    let fast = whisper_gpu() || have.len() == 1;
    let m = have.iter().find(|p| fast || **p != model("model-turbo")).or(have.first())?.clone();
    Some((exe, m))
}

/// This PC has an NVIDIA card whisper.cpp can run on.
fn has_gpu() -> bool {
    cfg!(target_arch = "x86_64") && crate::voice::hardware_quick().vram_mb >= 4000
}

/// The installed whisper.cpp is the build that runs on the graphics card.
pub fn whisper_gpu() -> bool {
    whisper_exe().and_then(|e| e.parent().map(|d| d.join("ggml-cuda.dll").is_file())).unwrap_or(false)
}

/// The Whisper model that suits this PC: large-v3-turbo on an NVIDIA card, small on an ordinary
/// multi-core PC, base on a light one.
pub fn suggested_model() -> &'static str {
    let hw = crate::voice::hardware_quick();
    if has_gpu() {
        "model-turbo"
    } else if hw.cores >= 8 {
        "model-small"
    } else {
        "model-base"
    }
}

pub fn list() -> Vec<Component> {
    let tr = crate::tools::tr();
    let exe = whisper_exe();
    let gpu = has_gpu();
    let mut out = vec![Component {
        id: "whisper",
        name: match (tr, gpu) {
            (true, true) => "whisper.cpp (çevrimdışı dikte motoru, ekran kartında)".into(),
            (true, false) => "whisper.cpp (çevrimdışı dikte motoru)".into(),
            (false, true) => "whisper.cpp (offline dictation engine, on the graphics card)".into(),
            (false, false) => "whisper.cpp (offline dictation engine)".into(),
        },
        source: WHISPER_REPO,
        size: if gpu { "≈ 740 MB" } else { "≈ 5 MB" },
        upgrade: gpu && exe.is_some() && !whisper_gpu(),
        installed: exe.is_some(),
        path: exe.map(|p| p.display().to_string()).unwrap_or_default(),
        recommended: false,
    }];
    let best = suggested_model();
    for (id, name, size) in [("model-turbo", "large-v3-turbo", "574 MB"), ("model-small", "ggml-small.bin", "488 MB"), ("model-base", "ggml-base.bin", "148 MB")] {
        let p = model(id);
        let quality = match (id, tr) {
            ("model-turbo", true) => "en doğru, güçlü PC",
            ("model-turbo", false) => "most accurate, strong PC",
            ("model-base", true) => "hızlı",
            ("model-base", false) => "fast",
            (_, true) => "daha doğru",
            _ => "more accurate",
        };
        out.push(Component {
            id,
            name: format!("{} {name} ({quality})", if tr { "Whisper modeli" } else { "Whisper model" }),
            source: MODELS,
            size,
            installed: p.is_file(),
            path: if p.is_file() { p.display().to_string() } else { String::new() },
            recommended: id == best,
            upgrade: false,
        });
    }
    let yt = crate::tools::find_bin("yt-dlp");
    out.push(Component {
        id: "ytdlp",
        name: if tr { "yt-dlp (tarayıcıdaki YouTube videolarının altyazısı söz olarak, video indirme)".into() } else { "yt-dlp (subtitles of YouTube videos in your browser as lyrics, video downloads)".into() },
        source: YTDLP_REPO,
        size: "≈ 20 MB",
        installed: yt.is_some(),
        path: yt.map(|p| p.display().to_string()).unwrap_or_default(),
        recommended: false,
        upgrade: false,
    });
    for (id, name_tr, name_en, source, size) in [
        ("piper", "Piper (hafif doğal sesler; kendi sesini de ekleyebilirsin)", "Piper (light natural voices; add your own too)", "https://github.com/rhasspy/piper", "≈ 25 MB + 60 MB"),
        ("kokoro", "Kokoro (çok doğal İngilizce, her PC)", "Kokoro (very natural English, any PC)", "https://github.com/thewh1teagle/kokoro-onnx", "≈ 250 MB"),
        ("serce", "Serçe (Türkçe, İngilizce ve karışık, tek sesle; en küçüğü)", "Serçe (Turkish, English and both mixed in one voice; the smallest)", "https://github.com/AliEmreSenel/serce", "≈ 15 MB"),
        ("pocket", "Pocket TTS (Türkçe ve 7 dil, klonlama, en hafifi)", "Pocket TTS (Turkish and 7 more languages, cloning, very light)", "https://github.com/kyutai-labs/pocket-tts", "≈ 230–430 MB"),
        ("moss", "MOSS-TTS-Nano (Türkçe, klonlama, işlemcide)", "MOSS-TTS-Nano (Turkish, cloning, on the CPU)", "https://github.com/OpenMOSS/MOSS-TTS-Nano", "≈ 850 MB"),
        ("chatterbox", "Chatterbox Turbo + Multilingual V3 (klonlama, güçlü PC)", "Chatterbox Turbo + Multilingual V3 (cloning, strong PC)", "https://github.com/resemble-ai/chatterbox", "≈ 4–6 GB"),
    ] {
        out.push(Component { id, name: if tr { name_tr.into() } else { name_en.into() }, source, size, installed: crate::voice::installed(id), path: String::new(), recommended: false, upgrade: false });
    }
    out
}

pub(crate) fn agent() -> ureq::Agent {
    // No overall limit (a model can take an hour), but a server that never answers is given up on.
    ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_connect(Some(Duration::from_secs(15))).timeout_recv_response(Some(Duration::from_secs(30))).timeout_global(None).http_status_as_error(false).build().into()
}

/// Streams `url` into `dest`, reporting progress. Writes to a .part file first.
pub(crate) fn download(app: &AppHandle, id: &str, url: &str, dest: &Path) -> Result<u64, String> {
    download_sum(app, id, url, dest, None)
}

/// Streams `url` into `dest` using a known SHA-256 hex digest when the caller already fetched it.
fn download_sum(app: &AppHandle, id: &str, url: &str, dest: &Path, known_sum: Option<&str>) -> Result<u64, String> {
    let done = fetch_verified(url, dest, known_sum, &my_cancel(), &mut |done, total| {
        job_progress(done, total);
        let _ = app.emit("component-progress", json!({"id": id, "done": done, "total": total}));
    })?;
    job_progress(done, done);
    let _ = app.emit("component-progress", json!({"id": id, "done": done, "total": done}));
    Ok(done)
}

/// How a program that installs or unpacks in the background starts: with no console window, and
/// below normal priority, so the PC stays responsive while it uses every core.
pub(crate) const QUIET_WORK: u32 = 0x0800_0000 | 0x0000_4000;

/// While alive, the thread works in Windows' background mode: lower processor, disk and memory
/// priority. A download writing gigabytes at full speed otherwise makes the PC stutter and pushes
/// what the user is doing out of memory. Normal again when dropped, since the thread may be a
/// pooled one that goes on to other work.
pub(crate) struct Background(bool);

impl Background {
    pub(crate) fn begin() -> Self {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_BEGIN};
        // fails when the thread is in background mode already; then the outer one ends it
        Background(unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN) }.is_ok())
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_MODE_BACKGROUND_END};
        if self.0 {
            let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_END) };
        }
    }
}

/// A download that ended before the whole file came.
pub(crate) fn short() -> String {
    crate::tools::t("İndirme yarım kaldı; yeniden denersen kaldığı yerden sürer.", "The download stopped short; trying again continues it.")
}

/// Writing to the disk failed: most often it is full.
fn disk(e: std::io::Error) -> String {
    crate::tools::t(&format!("Diske yazılamadı ({e})."), &format!("Couldn't write to the disk ({e})."))
}

/// Old releases for which GitHub lists no sum: the sums of the files as they were on 2026-12-28.
const PINNED_SUMS: [(&str, &str); 3] = [
    ("https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_windows_amd64.zip", "f3c58906402b24f3a96d92145f58acba6d86c9b5db896d207f78dc80811efcea"),
    ("https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/kokoro-v1.0.int8.onnx", "6e742170d309016e5891a994e1ce1559c702a2ccd0075e67ef7157974f6406cb"),
    ("https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0/voices-v1.0.bin", "bca610b8308e8d99f32e6fe4197e7ec01679264efed0cac9140fe9c29f1fbf7d"),
];

fn pinned_sum(url: &str) -> Option<String> {
    PINNED_SUMS.iter().find(|p| p.0 == url).map(|p| p.1.to_string())
}

/// Programs and model files are refused without a sum. Small text files have none on Hugging Face.
fn needs_verified_sum(dest: &Path) -> bool {
    let ext = dest.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    matches!(ext.as_str(), "exe" | "dll" | "msi" | "zip" | "gguf" | "onnx" | "bin" | "data")
}

/// Streams `url` into `dest` through a .part file, calling `progress(done, total)` a few times a
/// second. A .part left by an earlier try is continued where it stopped when the server allows,
/// so a big model does not start over after a dropped connection. Cancelling keeps the .part.
///
/// What came is held against the sum its home lists for it (GitHub for a release's file, Hugging Face for a model): a piece of another
/// version, a broken disk or a copy changed on the way is thrown away.
#[cfg(test)]
pub(crate) fn fetch(url: &str, dest: &Path, cancel: &AtomicBool, progress: &mut dyn FnMut(u64, u64)) -> Result<u64, String> {
    fetch_verified(url, dest, None, cancel, progress)
}

pub(crate) fn fetch_verified(url: &str, dest: &Path, known_sum: Option<&str>, cancel: &AtomicBool, progress: &mut dyn FnMut(u64, u64)) -> Result<u64, String> {
    let want = known_sum.filter(|s| is_sum(s)).map(str::to_string).or_else(|| pinned_sum(url)).or_else(|| listed_sum(url));
    if want.is_none() && needs_verified_sum(dest) {
        crate::logs::write("foolmoon", &format!("download refused, source did not provide a SHA-256 sum: {url}"));
        return Err(crate::tools::t(
            "İndirilen dosyanın doğrulama özeti (SHA-256) kaynaktan alınamadı; güvenlik için indirme durduruldu. Biraz sonra yeniden dene.",
            "Could not obtain a SHA-256 checksum from the source; download stopped for safety. Try again later.",
        ));
    }
    let n = fetch_with(url, dest, &[], cancel, progress)?;
    if let Some(want) = want {
        let got = crate::updater::sha256_file(dest).map_err(|e| e.to_string())?;
        if !got.eq_ignore_ascii_case(&want) {
            let _ = std::fs::remove_file(dest);
            crate::logs::write("foolmoon", &format!("download thrown away, its sum is {got}, not {want}: {url}"));
            return Err(crate::tools::t("İnen dosya kaynağındakiyle aynı değil; silindi. Yeniden dene.", "What was downloaded is not what its source lists, so it was deleted. Try again."));
        }
    }
    Ok(n)
}

/// Which release a GitHub download belongs to: owner/name, the tag (none: the newest) and the file. Pure.
fn release_of(url: &str) -> Option<(String, Option<String>, String)> {
    let p: Vec<&str> = url.strip_prefix("https://github.com/")?.split('/').collect();
    match p[..] {
        [o, r, "releases", "download", tag, file] => Some((format!("{o}/{r}"), Some(tag.into()), file.into())),
        [o, r, "releases", "latest", "download", file] => Some((format!("{o}/{r}"), None, file.into())),
        _ => None,
    }
}
fn is_sum(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}
/// The SHA-256 the place a file comes from lists for it, when it lists one (older releases and small text files have none).
fn listed_sum(url: &str) -> Option<String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(Duration::from_secs(15))).max_redirects(0).max_redirects_will_error(false).http_status_as_error(false).build().into();
    if let Some((repo, tag, file)) = release_of(url) {
        let at = tag.map_or("latest".to_string(), |t| format!("tags/{t}"));
        let mut r = agent.get(&format!("https://api.github.com/repos/{repo}/releases/{at}")).header("User-Agent", "FoolMoon").header("Accept", "application/vnd.github+json").call().ok()?;
        let v: Value = r.body_mut().read_json().ok()?;
        let d = v["assets"].as_array()?.iter().find(|a| a["name"] == file.as_str())?["digest"].as_str()?.strip_prefix("sha256:")?.to_string();
        return is_sum(&d).then_some(d);
    }
    if url.starts_with("https://huggingface.co/") && url.contains("/resolve/") {
        let r = agent.head(url).header("User-Agent", "FoolMoon").call().ok()?;
        let d = r.headers().get("x-linked-etag")?.to_str().ok()?.trim_matches('"').to_string();
        return is_sum(&d).then_some(d);
    }
    None
}

/// The same, saying more to the server. A key among `head` stays with that server: it is not
/// passed on when the download is sent elsewhere.
pub(crate) fn fetch_with(url: &str, dest: &Path, head: &[(&str, &str)], cancel: &AtomicBool, progress: &mut dyn FnMut(u64, u64)) -> Result<u64, String> {
    let _quiet = Background::begin();
    let part = match dest.extension().and_then(|e| e.to_str()) {
        Some(ext) => dest.with_extension(format!("{ext}.part")),
        None => dest.with_extension("part"),
    };
    // which file the .part is a piece of: "the newest" is another one next week
    let mark = part.with_extension("part-of");
    let have = std::fs::metadata(&part).map(|m| m.len()).unwrap_or(0);
    let mut req = agent().get(url).header("User-Agent", "FoolMoon");
    for (k, v) in head {
        req = req.header(*k, *v);
    }
    if have > 0 {
        req = req.header("Range", &format!("bytes={have}-"));
    }
    let resp = req.call().map_err(crate::tools::unreached)?;
    let code = resp.status().as_u16();
    let tag = resp.headers().get("etag").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let range = resp.headers().get("content-range").and_then(|v| v.to_str().ok()).and_then(content_range);
    if code == 416 && have > 0 {
        // Whole already only when the server says the file is exactly that long; a .part longer
        // than the file (it changed on the server since) starts over.
        if range.is_some_and(|(_, size)| size == Some(have)) {
            let _ = std::fs::remove_file(dest);
            std::fs::rename(&part, dest).map_err(|e| e.to_string())?;
            return Ok(have);
        }
        std::fs::remove_file(&part).map_err(|e| e.to_string())?;
        return fetch_with(url, dest, head, cancel, progress);
    }
    if code != 200 && code != 206 {
        return Err(crate::tools::t(&format!("İndirme sunucusu dosyayı vermedi (HTTP {code})."), &format!("The download server didn't give the file (HTTP {code}).")));
    }
    let another = std::fs::read_to_string(&mark).is_ok_and(|t| !t.is_empty() && !tag.is_empty() && t != tag);
    if code == 206 && (another || range.map(|(start, _)| start) != Some(have)) {
        // a piece from somewhere else than where the .part stops would corrupt the file
        std::fs::remove_file(&part).map_err(|e| e.to_string())?;
        return fetch_with(url, dest, head, cancel, progress);
    }
    let _ = std::fs::write(&mark, &tag);
    let len: u64 = resp.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(0);
    let resumed = code == 206;
    let mut done = if resumed { have } else { 0 };
    let total = if len > 0 { done + len } else { 0 };
    let mut file = if resumed {
        std::fs::OpenOptions::new().append(true).open(&part)
    } else {
        std::fs::File::create(&part)
    }
    .map_err(disk)?;
    // Read on a thread of its own: a connection that goes quiet would otherwise hold this loop
    // (and Cancel with it) in one read for as long as Windows keeps the socket open.
    let mut r = resp.into_body().into_reader();
    let (tx, rx) = std::sync::mpsc::sync_channel::<std::io::Result<Vec<u8>>>(16);
    std::thread::spawn(move || {
        let _quiet = Background::begin();
        let mut buf = vec![0u8; 1 << 17];
        loop {
            let got = r.read(&mut buf).map(|n| buf[..n].to_vec());
            let end = !matches!(&got, Ok(b) if !b.is_empty());
            if tx.send(got).is_err() || end {
                break;
            }
        }
    });
    let mut last = Instant::now();
    let mut heard = Instant::now();
    progress(done, total);
    loop {
        crate::veil::shut()?;
        if cancel.load(Ordering::Relaxed) {
            return Err("cancelled".into());
        }
        let chunk = match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(got) => got.map_err(|e| crate::tools::t(&format!("Bağlantı indirme sırasında koptu; yeniden denersen kaldığı yerden sürer ({e})."), &format!("The connection dropped during the download; trying again continues it ({e}).")))?,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) if heard.elapsed() < STALL => continue,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => return Err(crate::tools::t("İndirme durdu; yeniden denersen kaldığı yerden sürer.", "The download stalled; trying again continues it.")),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Err(crate::tools::t("Bağlantı kapandı; yeniden denersen kaldığı yerden sürer.", "The connection closed; trying again continues it.")),
        };
        if chunk.is_empty() {
            break;
        }
        heard = Instant::now();
        file.write_all(&chunk).map_err(disk)?;
        done += chunk.len() as u64;
        if last.elapsed() > Duration::from_millis(200) {
            last = Instant::now();
            progress(done, total);
        }
    }
    file.flush().map_err(disk)?;
    drop(file);
    if total > 0 && done != total {
        return Err(short());
    }
    let _ = std::fs::remove_file(dest);
    let _ = std::fs::remove_file(&mark);
    std::fs::rename(&part, dest).map_err(|e| e.to_string())?;
    progress(done, done);
    Ok(done)
}

/// How long a download may go without a byte before it is given up (the .part stays for a retry).
const STALL: Duration = Duration::from_secs(60);

/// `Content-Range: bytes 100-199/1000` → (100, Some(1000)); `bytes */1000` → (0, Some(1000)).
fn content_range(v: &str) -> Option<(u64, Option<u64>)> {
    let (span, size) = v.trim().strip_prefix("bytes")?.trim().split_once('/')?;
    let size = size.trim().parse().ok();
    let start = if span.trim() == "*" { 0 } else { span.split_once('-')?.0.trim().parse().ok()? };
    Some((start, size))
}

/// Whether a name inside an archive stays inside the folder it is unpacked into.
fn stays_inside(entry: &str) -> bool {
    let e = entry.trim();
    !e.starts_with(['/', '\\']) && !e.contains(':') && !e.split(['/', '\\']).any(|p| p == "..")
}

/// Unpacks a zip with the tar.exe that ships with Windows 10 1803+, after checking that no
/// file in it would land outside `to`.
pub(crate) fn unzip(zip: &Path, to: &Path) -> Result<(), String> {
    let tar = std::env::var_os("SystemRoot").map(|r| PathBuf::from(r).join("System32").join("tar.exe")).unwrap_or_else(|| PathBuf::from("tar.exe"));
    let list = std::process::Command::new(&tar).arg("-tf").arg(zip).creation_flags(QUIET_WORK).output().map_err(|e| e.to_string())?;
    if !list.status.success() {
        return Err("could not read the download".into());
    }
    if !String::from_utf8_lossy(&list.stdout).lines().all(stays_inside) {
        return Err("the download holds files that would land outside its folder".into());
    }
    std::fs::create_dir_all(to).map_err(|e| e.to_string())?;
    let st = std::process::Command::new(&tar).arg("-xf").arg(zip).arg("-C").arg(to).creation_flags(QUIET_WORK).status().map_err(|e| e.to_string())?;
    if st.success() {
        Ok(())
    } else {
        Err("could not unpack the download".into())
    }
}

/// The Windows build of whisper.cpp for this processor.
fn cpu_asset_name() -> &'static str {
    if cfg!(target_arch = "aarch64") {
        "whisper-bin-win-cpu-arm64.zip"
    } else {
        "whisper-bin-x64.zip"
    }
}

/// The download link and name of the newest whisper.cpp build for Windows: the CUDA 12 build
/// when `gpu`, else the processor one. The tagged releases ("v1.9.6") often carry no files; the
/// builds ("b5907") next to them do, so the newest release that has the file wins.
fn whisper_asset_with_sum(releases: &Value, gpu: bool) -> Option<(String, String, Option<String>)> {
    let cpu = cpu_asset_name();
    let wanted = |name: &str| if gpu { name.starts_with("whisper-bin-win-cuda-12") && name.ends_with("-x64.zip") } else { name == cpu };
    let found = releases.as_array()?.iter().filter(|r| r["draft"].as_bool() != Some(true)).find_map(|r| {
        let a = r["assets"].as_array()?.iter().find(|a| a["name"].as_str().is_some_and(wanted))?;
        let sum = a["digest"].as_str().and_then(|d| d.strip_prefix("sha256:")).filter(|s| is_sum(s)).map(str::to_string);
        Some((a["browser_download_url"].as_str()?.to_string(), a["name"].as_str()?.to_string(), sum))
    });
    if found.is_none() && gpu {
        return whisper_asset_with_sum(releases, false);
    }
    found
}

#[cfg(test)]
fn whisper_asset(releases: &Value, gpu: bool) -> Option<(String, String)> {
    whisper_asset_with_sum(releases, gpu).map(|(u, n, _)| (u, n))
}

fn install_whisper(app: &AppHandle) -> Result<(), String> {
    let mut r = agent().get("https://api.github.com/repos/ggml-org/whisper.cpp/releases?per_page=10").header("User-Agent", "FoolMoon").header("Accept", "application/vnd.github+json").call().map_err(|e| e.to_string())?;
    if r.status().as_u16() != 200 {
        return Err(format!("GitHub HTTP {}", r.status().as_u16()));
    }
    let releases: Value = r.body_mut().read_json().map_err(|e| e.to_string())?;
    let (asset, name, sum) = whisper_asset_with_sum(&releases, has_gpu()).ok_or_else(|| format!("{} was not found in the recent whisper.cpp releases", cpu_asset_name()))?;
    if !asset.starts_with("https://github.com/ggml-org/whisper.cpp/releases/download/") || name.contains(['/', '\\']) {
        return Err("unexpected download location".into());
    }
    std::fs::create_dir_all(bin()).map_err(|e| e.to_string())?;
    // the warm server holds the old build's files open
    crate::whisper::stop();
    let zip = bin().join(&name);
    download_sum(app, "whisper", &asset, &zip, sum.as_deref())?;
    let dir = bin().join("whisper");
    let _ = std::fs::remove_dir_all(&dir);
    let st = unzip(&zip, &dir);
    let _ = std::fs::remove_file(&zip);
    if st.is_err() || whisper_exe().is_none() {
        let _ = std::fs::remove_dir_all(&dir);
        return Err("could not unpack whisper-cli.exe".into());
    }
    Ok(())
}

fn install_ytdlp(app: &AppHandle) -> Result<(), String> {
    std::fs::create_dir_all(bin()).map_err(|e| e.to_string())?;
    let dest = bin().join("yt-dlp.exe");
    let size = download(app, "ytdlp", YTDLP_EXE, &dest)?;
    // the real program is well over ten megabytes; anything tiny is an error page
    if size < 5_000_000 {
        let _ = std::fs::remove_file(&dest);
        return Err("the downloaded yt-dlp looks broken".into());
    }
    // (it does without, less well: no reason to call the whole thing off)
    let qjs = bin().join("qjs.exe");
    if !qjs.is_file() {
        if let Err(e) = download(app, "ytdlp", QJS_EXE, &qjs) {
            crate::logs::write("foolmoon", &format!("yt-dlp: no script engine: {e}"));
        }
    }
    Ok(())
}

fn install_model(app: &AppHandle, id: &str) -> Result<(), String> {
    let dest = model(id);
    let name = dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    std::fs::create_dir_all(bin()).map_err(|e| e.to_string())?;
    let size = download(app, id, &format!("{MODELS}/resolve/main/{name}"), &dest)?;
    // A real model is tens of megabytes; anything tiny is an error page.
    if size < 30_000_000 {
        let _ = std::fs::remove_file(&dest);
        return Err("the downloaded model looks broken".into());
    }
    // the small listener comes along; without it the big one listens, as before
    if !ear_file().is_file() && !cancelled() {
        let _ = install_ear(app);
    }
    Ok(())
}

fn install_ear(app: &AppHandle) -> Result<(), String> {
    std::fs::create_dir_all(bin()).map_err(|e| e.to_string())?;
    if download(app, "ear", &format!("{MODELS}/resolve/main/ggml-tiny-q5_1.bin"), &ear_file())? < 30_000_000 {
        let _ = std::fs::remove_file(ear_file());
        return Err("the downloaded model looks broken".into());
    }
    Ok(())
}

/// Roughly what an install takes on disk, with the Python packages and caches it brings.
fn needs(id: &str) -> u64 {
    match id {
        "whisper" => 60_000_000,
        "ytdlp" => 60_000_000,
        "ear" => 40_000_000,
        "model-base" => 250_000_000,
        "model-small" => 700_000_000,
        "model-turbo" => 800_000_000,
        "piper" => 250_000_000,
        "kokoro" => 1_500_000_000,
        "serce" => 40_000_000,
        "pocket" => 1_000_000_000,
        "moss" => 1_500_000_000,
        "chatterbox" => 10_000_000_000,
        _ => 150_000_000, // one Piper voice
    }
}

/// Bytes free where installs go.
pub fn free() -> u64 {
    crate::engine::free_bytes(&bin())
}

pub fn install(app: &AppHandle, id: &str) -> Result<(), String> {
    let (need, free) = (needs(id), free());
    if free < need + 500_000_000 {
        let gb = |b: u64| format!("{:.1}", b as f64 / 1e9);
        let drive = bin().components().next().map(|c| c.as_os_str().to_string_lossy().into_owned()).unwrap_or_default();
        return Err(if crate::tools::tr() {
            format!("{drive} diskinde yer yok: bu kurulum yaklaşık {} GB istiyor, {} GB boş. Biraz yer açıp tekrar dene.", gb(need), gb(free))
        } else {
            format!("Not enough room on {drive}: this needs about {} GB and {} GB is free. Free some space and try again.", gb(need), gb(free))
        });
    }
    let title = list().into_iter().find(|c| c.id == id).map(|c| c.name).unwrap_or_else(|| id.strip_prefix("piper:").map(|v| format!("Piper: {}", v.trim_end_matches('/').rsplit('/').next().unwrap_or(v))).unwrap_or_else(|| id.into()));
    let Some(job) = crate::jobs::start(&format!("component:{id}"), &title) else {
        return Err("busy".into()); // this one is already on its way
    };
    let flag = job.shared();
    MINE.with(|m| *m.borrow_mut() = Some((format!("component:{id}"), flag.clone())));
    let r = (|| {
        let lane = lane(id);
        let _turn = lane.map(|l| match l.try_lock() {
            Ok(g) => g,
            Err(_) => {
                let msg = if crate::tools::tr() { "Sırada: aynı dosyaları kullanan kurulum bitince başlayacak…" } else { "Queued: starts when the install that uses the same files is done…" };
                job.note(msg);
                let _ = app.emit("component-progress", json!({"id": id, "done": 0, "total": 0, "msg": msg}));
                let g = l.lock().unwrap_or_else(|e| e.into_inner());
                job.note("");
                g
            }
        });
        if flag.load(Ordering::Relaxed) {
            return Err("cancelled".to_string());
        }
        match id {
            "whisper" => install_whisper(app),
            "ytdlp" => install_ytdlp(app),
            "ear" => install_ear(app),
            "model-base" | "model-small" | "model-turbo" => install_model(app, id),
            _ => match id.strip_prefix("piper:") {
                Some(v) if v.starts_with("https://") => crate::voice::piper_link(app, v).map_err(crate::piper_own::words),
                Some(v) => crate::voice::piper_voice(app, v),
                None => crate::voice::install(app, id),
            },
        }
    })();
    MINE.with(|m| *m.borrow_mut() = None);
    drop(job);
    // the wake word moves to Whisper, or to the better model, right away
    if r.is_ok() && (id == "whisper" || id == "ear" || id.starts_with("model-")) {
        std::thread::spawn(crate::wake::restart);
    }
    r
}

/// The install running on this thread was cancelled.
pub(crate) fn cancelled() -> bool {
    my_cancel().load(Ordering::Relaxed)
}

/// Cancels one install, or every one when no id is given.
pub fn cancel(id: Option<&str>) {
    match id {
        Some(id) => crate::jobs::cancel(Some(&format!("component:{id}"))),
        None => crate::jobs::cancel(Some("component:")),
    };
}

/// Downloads stopped part way in the components folder (a Whisper model, a voice engine, the
/// llama.cpp build): Install continues each from where it stopped, and until then they hold space
/// nothing showed. Nothing is counted while something is coming down.
pub fn leftovers() -> u64 {
    if !crate::jobs::list().is_empty() {
        return 0;
    }
    parts(&bin(), 0).iter().map(|(_, n)| n).sum()
}

/// Deletes them; the bytes freed.
pub fn clear_leftovers() -> Result<u64, String> {
    if !crate::jobs::list().is_empty() {
        return Err(if crate::tools::tr() { "Bir indirme sürüyor; bitince tekrar dene.".into() } else { "Something is downloading; try again when it is done.".into() });
    }
    let mut freed = 0;
    for (p, n) in parts(&bin(), 0) {
        if std::fs::remove_file(&p).is_ok() {
            freed += n;
        }
    }
    Ok(freed)
}

/// Every .part file under `dir`, with its size.
fn parts(dir: &Path, depth: u32) -> Vec<(PathBuf, u64)> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(dir) else { return out };
    for e in rd.flatten() {
        let Ok(t) = e.file_type() else { continue };
        let p = e.path();
        if t.is_dir() && depth < 6 {
            out.extend(parts(&p, depth + 1));
        } else if t.is_file() && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("part")) {
            out.push((p, e.metadata().map(|m| m.len()).unwrap_or(0)));
        }
    }
    out
}

pub fn remove(id: &str) -> Result<(), String> {
    match id {
        "whisper" => std::fs::remove_dir_all(bin().join("whisper")).map_err(|e| e.to_string()),
        // only the copy FoolMoon put there; one installed some other way stays
        "ytdlp" => match bin().join("yt-dlp.exe") {
            p if p.is_file() => {
                let _ = std::fs::remove_file(bin().join("qjs.exe"));
                std::fs::remove_file(p).map_err(|e| e.to_string())
            }
            _ => Err(if crate::tools::tr() { "Bu yt-dlp FoolMoon dışında kurulmuş; kurulduğu yerden kaldır.".into() } else { "This yt-dlp was installed outside FoolMoon; remove it where it came from.".into() }),
        },
        "model-base" | "model-small" | "model-turbo" => std::fs::remove_file(model(id)).map_err(|e| e.to_string()),
        _ => crate::voice::remove(id),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_is_needed_for_programs_and_models_only() {
        let need = |name: &str| needs_verified_sum(Path::new(name));
        assert!(need("voice.onnx") && need("ggml-base.bin") && need("a.GGUF") && need("x.exe"));
        assert!(!need("voice.onnx.json") && !need("tokenizer.json") && !need("local.yaml"));
        assert!(PINNED_SUMS.iter().all(|p| pinned_sum(p.0).is_some_and(|s| is_sum(&s))));
    }
    use serde_json::json;

    #[test]
    fn unfinished_downloads_are_found_in_every_folder_and_nothing_else() {
        let d = std::env::temp_dir().join(format!("fm-parts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("voices/kokoro")).unwrap();
        std::fs::write(d.join("ggml-large-v3-turbo.bin.part"), [0u8; 300]).unwrap();
        std::fs::write(d.join("voices/kokoro/model.onnx.PART"), [0u8; 20]).unwrap();
        std::fs::write(d.join("yt-dlp.exe"), [0u8; 999]).unwrap();
        std::fs::write(d.join("voices/notes.part.txt"), [0u8; 7]).unwrap();
        let mut got: Vec<u64> = parts(&d, 0).into_iter().map(|(_, n)| n).collect();
        got.sort();
        assert_eq!(got, [20, 300]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn background_mode_nests_and_ends_with_the_outer_one() {
        std::thread::spawn(|| {
            let outer = Background::begin();
            assert!(outer.0, "a fresh thread goes into background mode");
            assert!(!Background::begin().0, "an inner one leaves it to the outer");
            drop(outer);
            assert!(Background::begin().0, "after the outer one the thread is normal again");
        })
        .join()
        .unwrap();
    }

    #[test]
    fn reads_content_range() {
        assert_eq!(content_range("bytes 100-199/1000"), Some((100, Some(1000))));
        assert_eq!(content_range("bytes */1000"), Some((0, Some(1000))));
        assert_eq!(content_range("bytes 5-9/*"), Some((5, None)));
        assert_eq!(content_range("items 1-2/3"), None);
    }

    #[test]
    fn archive_entries_stay_in_their_folder() {
        assert!(stays_inside("whisper-cli.exe"));
        assert!(stays_inside("Release/ggml.dll"));
        assert!(!stays_inside("../Startup/x.exe"));
        assert!(!stays_inside("a\\..\\..\\x.exe"));
        assert!(!stays_inside("/etc/x"));
        assert!(!stays_inside("C:\\Windows\\x.dll"));
    }

    /// A tagged release without files is skipped for the newest build that has the Windows zip.
    #[test]
    fn picks_the_newest_release_with_the_windows_build() {
        let name = cpu_asset_name();
        let cuda = "whisper-bin-win-cuda-12.4.0-x64.zip";
        let url = |tag: &str, n: &str| format!("https://github.com/ggml-org/whisper.cpp/releases/download/{tag}/{n}");
        let releases = json!([
            {"tag_name": "v1.9.6", "assets": []},
            {"tag_name": "b5907", "assets": [{"name": "whisper-bin-ubuntu-x64.tar.gz", "browser_download_url": "x"}, {"name": name, "browser_download_url": url("b5907", name)}, {"name": cuda, "browser_download_url": url("b5907", cuda)}]},
            {"tag_name": "b5454", "assets": [{"name": name, "browser_download_url": url("b5454", name)}]},
        ]);
        assert_eq!(whisper_asset(&releases, false), Some((url("b5907", name), name.to_string())));
        assert_eq!(whisper_asset(&releases, true), Some((url("b5907", cuda), cuda.to_string())));
        // no CUDA build: the processor one
        let cpu_only = json!([{"tag_name": "b5454", "assets": [{"name": name, "browser_download_url": url("b5454", name)}]}]);
        assert_eq!(whisper_asset(&cpu_only, true), Some((url("b5454", name), name.to_string())));
        assert_eq!(whisper_asset(&json!([{"tag_name": "v1", "assets": []}]), false), None);
    }
}

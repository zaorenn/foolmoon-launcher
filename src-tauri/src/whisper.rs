//! whisper.cpp's server, kept warm while dictation is in use.
//!
//! whisper-cli loads the model again for every recording. The server loads it once, so words can
//! be shown while the key is still held (a quick pass over what was said so far, every half
//! second or so) and the final text comes sooner after the key is let go. It is started when a
//! recording begins and stopped after some idle minutes (Settings picks how many, see res.rs) to
//! give the memory back.

use crate::Lock;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Server {
    child: Child,
    port: u16,
    model: PathBuf,
    used: Instant,
    ready: Arc<AtomicBool>,
}

static SRV: Mutex<Option<Server>> = Mutex::new(None);
/// The smallest model on the processor, which only listens for the name (wake.rs): about 145 MB of memory and nothing of the graphics
/// card, where the big one holds a gigabyte. With the name as its prompt it found it in 32 of 32 clips and took 6 of 48 others for
/// it, all of them nearly the name; the big one reads what it lets through.
static EAR: Mutex<Option<Server>> = Mutex::new(None);

/// It is back in about a second, and starts as soon as a recording does: it does not wait for long, whatever Settings says of the
/// engines that load slowly. (It holds up to a gigabyte of the graphics card.)
const WAITS: Duration = Duration::from_secs(60);

/// How many recordings it is reading now: a long one can take longer than that.
static READING: AtomicU32 = AtomicU32::new(0);

struct Reading;

impl Reading {
    fn new() -> Self {
        READING.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for Reading {
    fn drop(&mut self) {
        // under the lock and after the time is set anew, so that nobody ends it in between
        if let Some(s) = SRV.guard().as_mut() {
            s.used = Instant::now();
        }
        READING.fetch_sub(1, Ordering::SeqCst);
    }
}

fn server_exe(cli: &Path) -> Option<PathBuf> {
    cli.parent().map(|d| d.join("whisper-server.exe")).filter(|p| p.is_file())
}

/// The installed whisper.cpp build has the server (every release since 2023 does).
pub fn server_installed() -> bool {
    crate::components::whisper().is_some_and(|(cli, _)| server_exe(&cli).is_some())
}

fn free_port() -> Option<u16> {
    std::net::TcpListener::bind("127.0.0.1:0").ok()?.local_addr().ok().map(|a| a.port())
}

fn http(timeout: Duration) -> ureq::Agent {
    ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(timeout)).http_status_as_error(false).build().into()
}

/// Starts the server for the installed model unless it already runs. Returns at once; the model
/// loads in the background (about a second for the small one).
pub fn warm() {
    let Some((cli, model)) = crate::components::whisper() else { return };
    let threads = std::thread::available_parallelism().map(|n| n.get().clamp(2, 8)).unwrap_or(4);
    start(&SRV, &cli, model, threads, true);
}

/// The small listener is here, so the big model can rest while the wake word listens.
pub fn ear_there() -> bool {
    crate::components::ear_file().is_file() && server_installed()
}

/// Starts the small listener unless it runs.
pub fn ear_warm() {
    let Some((cli, _)) = crate::components::whisper() else { return };
    start(&EAR, &cli, crate::components::ear_file(), 2, false);
}

/// What the small listener makes of it.
pub fn ear(samples: &[f32], lang: &str, prompt: &str) -> Option<Result<String, String>> {
    let port = port(&EAR, Duration::from_secs(4))?;
    Some(ask(port, samples, lang, true, prompt))
}

fn start(at: &Mutex<Option<Server>>, cli: &Path, model: PathBuf, threads: usize, gpu: bool) {
    let Some(exe) = server_exe(cli) else { return };
    let mut g = at.guard();
    if let Some(s) = g.as_mut() {
        if s.model == model && matches!(s.child.try_wait(), Ok(None)) {
            s.used = Instant::now();
            return;
        }
        let _ = s.child.kill();
        *g = None;
    }
    let Some(port) = free_port() else { return };
    let mut cmd = Command::new(&exe);
    if !gpu {
        // (-ng alone still takes 350 MB of the card)
        cmd.arg("-ng").env("CUDA_VISIBLE_DEVICES", "-1");
    }
    let child = cmd
        .args(["-t", &threads.to_string(), "-nt", "--host", "127.0.0.1", "--port", &port.to_string(), "-m"])
        .arg(&model)
        .current_dir(exe.parent().unwrap_or(Path::new(".")))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn();
    let Ok(child) = child else { return };
    crate::engine::tie_to_app(&child);
    let ready = Arc::new(AtomicBool::new(false));
    let r = ready.clone();
    // The server answers 503 while the model loads, then 200.
    std::thread::spawn(move || {
        let agent = http(Duration::from_millis(800));
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(40) {
            if agent.get(&format!("http://127.0.0.1:{port}/")).call().is_ok_and(|r| r.status().as_u16() == 200) {
                r.store(true, Ordering::Release);
                return;
            }
            std::thread::sleep(Duration::from_millis(80));
        }
    });
    *g = Some(Server { child, port, model, used: Instant::now(), ready });
}

/// A server is up (or loading), so a change of model should restart it now.
pub fn running() -> bool {
    SRV.guard().is_some()
}

/// The server has its model loaded and can take audio now.
pub fn ready() -> bool {
    SRV.guard().as_ref().is_some_and(|s| s.ready.load(Ordering::Acquire))
}

/// The port of a running server, waiting up to `wait` while its model loads.
fn port(at: &Mutex<Option<Server>>, wait: Duration) -> Option<u16> {
    let t0 = Instant::now();
    loop {
        {
            let mut g = at.guard();
            let s = g.as_mut()?;
            if !matches!(s.child.try_wait(), Ok(None)) {
                *g = None;
                return None;
            }
            if s.ready.load(Ordering::Acquire) {
                s.used = Instant::now();
                return Some(s.port);
            }
        }
        if t0.elapsed() >= wait {
            return None;
        }
        std::thread::sleep(Duration::from_millis(40));
    }
}

/// How much of its window Whisper looks at for a quick pass: 50 frames per second of audio, 1500 for the full 30 s. With less than
/// this around a short piece of speech it falls into a loop and writes the same sentence for two or three seconds (measured: 18 of 33
/// pieces with 256 at the least, none with 768), and whoever let the key go waits for that.
fn quick_window(secs: f32) -> u32 {
    ((secs * 50.0) as u32 + 256).clamp(768, 1500)
}

/// Transcribes 16 kHz mono audio. `quick` is for the words shown while the key is held: it only
/// looks at as much audio context as there is speech, which is several times faster. None when
/// there is no server to ask (whisper-cli is the fallback). `prompt` holds words Whisper should
/// expect, so it spells them that way (the wake word's names, the dictation word book).
/// `lang` "auto" lets Whisper find out which language is spoken.
pub fn transcribe_with(samples: &[f32], lang: &str, quick: bool, wait: Duration, prompt: &str) -> Option<Result<String, String>> {
    let _reading = Reading::new();
    let port = port(&SRV, wait)?;
    Some(ask(port, samples, lang, quick, prompt))
}

fn ask(port: u16, samples: &[f32], lang: &str, quick: bool, prompt: &str) -> Result<String, String> {
    let secs = samples.len() as f32 / 16_000.0;
    let ctx = if quick { quick_window(secs) } else { 0 };
    let b = "foolmoonFormBoundary7d1f";
    let mut body = Vec::with_capacity(samples.len() * 2 + 1024);
    body.extend_from_slice(format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\n").as_bytes());
    body.extend_from_slice(&crate::dictation::wav(samples));
    body.extend_from_slice(b"\r\n");
    let mut field = |k: &str, v: &str| body.extend_from_slice(format!("--{b}\r\nContent-Disposition: form-data; name=\"{k}\"\r\n\r\n{v}\r\n").as_bytes());
    // not verbose_json, which would say the language but goes over the audio once more for it
    field("response_format", "json");
    field("temperature", "0.0");
    field("language", lang);
    if ctx > 0 {
        field("audio_ctx", &ctx.to_string());
    }
    if !prompt.is_empty() {
        field("prompt", prompt);
    }
    body.extend_from_slice(format!("--{b}--\r\n").as_bytes());
    let timeout = Duration::from_secs_f32(if quick { 8.0 } else { 20.0 + secs * 0.6 });
    let res = http(timeout)
        .post(&format!("http://127.0.0.1:{port}/inference"))
        .header("Content-Type", &format!("multipart/form-data; boundary={b}"))
        .send(&body[..]);
    let mut r = match res {
        Ok(r) => r,
        Err(e) => return Err(format!("whisper: {e}")),
    };
    if r.status().as_u16() != 200 {
        return Err(format!("whisper: HTTP {}", r.status().as_u16()));
    }
    let v: serde_json::Value = match r.body_mut().read_json() {
        Ok(v) => v,
        Err(e) => return Err(format!("whisper: {e}")),
    };
    Ok(v.get("text").and_then(|t| t.as_str()).unwrap_or_default().to_string())
}

/// Somebody is listening through it, or about to ask it.
fn needed() -> bool {
    (crate::wake::listening() && !ear_there()) || crate::dictation::recording() || crate::barge::running() || READING.load(Ordering::SeqCst) > 0
}

/// Stops a server that has not been used for a while.
pub fn reap() {
    if !crate::wake::listening() {
        end(&EAR);
    }
    if needed() {
        return;
    }
    let Some(idle) = crate::res::idle() else { return };
    let mut g = SRV.guard();
    if g.as_ref().is_some_and(|s| s.used.elapsed() > idle.min(WAITS)) {
        if let Some(mut s) = g.take() {
            let _ = s.child.kill();
        }
    }
}

/// Stops the server when nothing needs it this moment (no recording in the last half minute and no
/// wake word listening through it), so a model about to load gets its memory. True when stopped.
pub fn stop_idle() -> bool {
    if needed() {
        return false;
    }
    let mut g = SRV.guard();
    if g.as_ref().is_some_and(|s| s.used.elapsed() > Duration::from_secs(30)) {
        if let Some(mut s) = g.take() {
            let _ = s.child.kill();
            return true;
        }
    }
    false
}

/// Stops the server now (its files are about to be replaced).
pub fn stop() {
    end(&SRV);
    end(&EAR);
}

fn end(at: &Mutex<Option<Server>>) {
    if let Some(mut s) = at.guard().take() {
        let _ = s.child.kill();
        let _ = s.child.wait();
    }
}

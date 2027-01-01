//! Neural voices for spoken replies, next to the built-in Windows voices in tts.rs.
//!
//! - **Piper**: a small offline engine; one exe, a voice is ~60 MB. FoolMoon lists the voices free for
//!   any use; the user adds others from a file or a link (piper_own.rs).
//! - **Kokoro**: very natural English (and a few other languages) on any CPU, ~200 MB.
//! - **Pocket TTS**: Kyutai's small model, natural English and six more European languages,
//!   fast on any CPU with no GPU at all.
//! - **MOSS-TTS-Nano**: a 100M model on ONNX Runtime that speaks Turkish among many languages and
//!   clones a voice from a short clip, all on the CPU.
//! - **Chatterbox**: Resemble AI's open models, Turbo for English and Multilingual V3 for
//!   Turkish and 21 more languages, with voice cloning from a short clip. Needs a strong PC,
//!   ideally an NVIDIA GPU.
//!
//! Kokoro, Pocket, MOSS and Chatterbox run in Python environments that `uv` builds under
//! %APPDATA%\app.foolmoon\bin\tts the first time the user installs them. A small worker script
//! (py/tts_worker.py) stays running so the model loads once; every sentence is one request.
//! Nothing is downloaded until the user presses Install.

use crate::Lock;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const NO_WINDOW: u32 = 0x0800_0000;
const WORKER: &str = include_str!("../py/tts_worker.py");

const UV_ZIP: &str = "https://github.com/astral-sh/uv/releases/latest/download/uv-x86_64-pc-windows-msvc.zip";
const KOKORO_FILES: &str = "https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.0";
const PIPER_ZIP: &str = "https://github.com/rhasspy/piper/releases/download/2023.11.14-2/piper_windows_amd64.zip";
const PIPER_VOICES: &str = "https://huggingface.co/rhasspy/piper-voices/resolve/main";
/// Pinned so an install today gets the code that was tested, not whatever lands later.
const CHATTERBOX_SRC: &str = "https://github.com/resemble-ai/chatterbox/archive/ab55923c27757c90cfcc407baa57dc25a7d25217.zip";
/// MOSS-TTS-Nano's ONNX runtime: these few files of the repository, at a tested commit.
const MOSS_SRC: &str = "https://raw.githubusercontent.com/OpenMOSS/MOSS-TTS-Nano/dc75ef90620157bc73cd2950614c79b4eba3ee01";
const MOSS_CODE: [&str; 6] = [
    "onnx_tts_runtime.py",
    "ort_cpu_runtime.py",
    "text_normalization_pipeline.py",
    "tts_robust_normalizer_single_script.py",
    "moss_tts_nano/__init__.py",
    "moss_tts_nano/defaults.py",
];
/// Its ONNX weights: the speech model and the audio codec, each at a tested revision.
const MOSS_MODELS: [(&str, &str, &[&str]); 2] = [
    (
        "MOSS-TTS-Nano-100M-ONNX",
        "1a901c370ea95b087bb36ed0b6e227c51c9801ef",
        &[
            "browser_poc_manifest.json",
            "tts_browser_onnx_meta.json",
            "tokenizer.model",
            "moss_tts_prefill.onnx",
            "moss_tts_decode_step.onnx",
            "moss_tts_local_decoder.onnx",
            "moss_tts_local_cached_step.onnx",
            "moss_tts_local_fixed_sampled_frame.onnx",
            "moss_tts_global_shared.data",
            "moss_tts_local_shared.data",
        ],
    ),
    (
        "MOSS-Audio-Tokenizer-Nano-ONNX",
        "ceff0d0749bfb3fa2d61149794ec6feef0d1e1ae",
        &[
            "codec_browser_onnx_meta.json",
            "moss_audio_tokenizer_encode.onnx",
            "moss_audio_tokenizer_encode.data",
            "moss_audio_tokenizer_decode_full.onnx",
            "moss_audio_tokenizer_decode_step.onnx",
            "moss_audio_tokenizer_decode_shared.data",
        ],
    ),
];

pub const ENGINES: [&str; 7] = ["windows", "piper", "kokoro", "serce", "pocket", "moss", "chatterbox"];
/// The engines that run in the Python worker.
const WORKER_ENGINES: [&str; 3] = ["kokoro", "moss", "chatterbox"];

pub(crate) fn dir() -> PathBuf {
    crate::tools::bin_dir().join("tts")
}

fn venv(engine: &str) -> PathBuf {
    dir().join(engine).join("venv")
}

fn python(engine: &str) -> PathBuf {
    venv(engine).join("Scripts").join("python.exe")
}

fn models(engine: &str) -> PathBuf {
    dir().join(engine).join("models")
}

/// Where the engines' Hugging Face downloads go.
fn hf_home() -> PathBuf {
    dir().join("hf")
}

fn piper_dir() -> PathBuf {
    dir().join("piper")
}

fn piper_exe() -> Option<PathBuf> {
    crate::components::find_exe(&piper_dir().join("bin"), "piper.exe", 2)
}

fn clips_dir() -> PathBuf {
    crate::tools::bin_dir().parent().map(Path::to_path_buf).unwrap_or_else(std::env::temp_dir).join("voices")
}

pub fn installed(engine: &str) -> bool {
    match engine {
        "windows" => true,
        "piper" => piper_exe().is_some(),
        "kokoro" => python("kokoro").is_file() && models("kokoro").join("kokoro-v1.0.int8.onnx").is_file() && models("kokoro").join("voices-v1.0.bin").is_file(),
        "pocket" => crate::pocket::installed(),
        "serce" => crate::serce::installed(),
        "chatterbox" | "moss" => python(engine).is_file() && models(engine).join("ready").is_file(),
        _ => false,
    }
}

// ---------------------------------------------------------------------------------------------
// Matching a voice to the language

/// Languages Kokoro has voices for (the first letter of a voice id, see kokoro_lang).
const KOKORO_LANGS: [&str; 8] = ["en", "es", "fr", "hi", "it", "ja", "pt", "zh"];

/// Pocket's voices: (id, language it was recorded in, gender). Every language's model can use
/// every voice. (Two more, cosette and jean, come from recordings not free for any use.)
const POCKET_VOICES: [(&str, &str, &str); 25] = [
    ("alba", "en-GB", "female"),
    ("anna", "en-GB", "female"),
    ("azelma", "en-GB", "female"),
    ("bill_boerst", "en-US", "male"),
    ("caro_davy", "en-US", "female"),
    ("charles", "en-GB", "male"),
    ("eponine", "en-GB", "female"),
    ("eve", "en-GB", "female"),
    ("fantine", "en-GB", "female"),
    ("george", "en-GB", "male"),
    ("jane", "en-GB", "female"),
    ("javert", "en-US", "male"),
    ("marius", "en-US", "male"),
    ("mary", "en-GB", "female"),
    ("michael", "en-GB", "male"),
    ("paul", "en-GB", "male"),
    ("peter_yearsley", "en-US", "male"),
    ("stuart_bell", "en-US", "male"),
    ("vera", "en-GB", "female"),
    ("estelle", "fr-FR", "female"),
    ("juergen", "de-DE", "male"),
    ("rafael", "pt-PT", "male"),
    ("giovanni", "it-IT", "male"),
    ("lola", "es-ES", "female"),
    ("daan", "nl-NL", "male"),
];

/// The built-in MOSS voices offered: its reading voices, not the ones made from a celebrity or
/// from anime characters. Any of them speaks any language; a clip can be cloned as well.
const MOSS_VOICES: [(&str, &str, &str); 9] = [
    ("Ava", "en-US", "female"),
    ("Bella", "en-US", "female"),
    ("Adam", "en-US", "male"),
    ("Nathan", "en-US", "male"),
    ("Junhao", "zh-CN", "male"),
    ("Zhiming", "zh-CN", "male"),
    ("Weiguo", "zh-CN", "male"),
    ("Yuewen", "zh-CN", "female"),
    ("Lingyu", "zh-CN", "female"),
];

/// A voice an engine can use as it is, or "" for its default. For the engines with fixed
/// voices: the chosen id when it is one of them; Pocket and MOSS also take a clip on disk.
fn known_voice(engine: &str, voice: &str) -> String {
    let clip = || in_clips(Path::new(voice)) && Path::new(voice).is_file();
    let ok = match engine {
        "pocket" => POCKET_VOICES.iter().any(|v| v.0 == voice) || clip(),
        "moss" => MOSS_VOICES.iter().any(|v| v.0 == voice) || clip(),
        "serce" => crate::serce::VOICES.iter().any(|v| v.0 == voice),
        _ => true,
    };
    if ok { voice.into() } else { String::new() }
}

/// Piper voices on disk, with their config next to them.
fn piper_on_disk() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(piper_dir().join("voices"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str()?.strip_suffix(".onnx").map(str::to_string))
        .filter(|n| piper_dir().join("voices").join(format!("{n}.onnx.json")).is_file())
        .collect();
    v.sort();
    v
}

/// Better-sounding Piper voices first: high, then medium, then low.
fn piper_rank(id: &str) -> u8 {
    match id.rsplit('-').next() {
        Some("high") => 3,
        Some("medium") => 2,
        Some("low") => 1,
        _ => 0,
    }
}

fn piper_speaks(id: &str, lang: &str) -> bool {
    lang.is_empty() || id.to_lowercase().starts_with(&format!("{lang}_"))
}

/// Does the voice's own licence allow any use? Only those are offered and fetched by FoolMoon itself.
fn piper_free(id: &str) -> bool {
    include_str!("piper_free.txt").lines().any(|l| l == id)
}

/// The voice to fetch for a language nobody has a Piper voice for yet: a medium-quality one from
/// the catalog (good sound at a modest size).
fn piper_default(lang: &str) -> Option<String> {
    let cat = piper_catalog().ok()?;
    let mut ids: Vec<&String> = cat.as_object()?.keys().filter(|id| piper_speaks(id, lang) && piper_free(id)).collect();
    // the language's home region first (tr_TR, de_DE; en_US for English)
    let home = format!("{lang}_{}", if lang == "en" { "US".into() } else { lang.to_uppercase() });
    ids.sort_by_key(|id| (!id.starts_with(&home), piper_rank(id) != 2, std::cmp::Reverse(piper_rank(id)), id.to_string()));
    ids.first().map(|s| s.to_string())
}

/// The Piper voice for `lang`: the chosen one when it speaks it, else the best one on disk that does.
fn piper_fit(voice: &str, lang: &str) -> Option<String> {
    let have = piper_on_disk();
    if have.iter().any(|h| h == voice) && piper_speaks(voice, lang) {
        return Some(voice.into());
    }
    have.into_iter().filter(|h| piper_speaks(h, lang)).max_by_key(|h| piper_rank(h))
}

/// The Kokoro voice for `lang`: the chosen one when it speaks it, else Heart for English or the
/// first female voice of that language.
fn kokoro_fit(voice: &str, lang: &str) -> String {
    let names = npz_names(&models("kokoro").join("voices-v1.0.bin"));
    let speaks = |id: &str| lang.is_empty() || kokoro_lang(id).starts_with(lang);
    if names.iter().any(|n| n == voice) && speaks(voice) {
        return voice.into();
    }
    if lang == "en" && names.iter().any(|n| n == "af_heart") {
        return "af_heart".into();
    }
    names.iter().filter(|n| speaks(n)).min_by_key(|n| n.chars().nth(1) != Some('f')).cloned().unwrap_or_else(|| voice.into())
}

static FETCHING: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The engine and voice that read a sentence in `lang`. The engine is always the one that was chosen: nobody wants to hear their
/// assistant in another voice all of a sudden. Only within it a voice is looked for that speaks the language, where its voices
/// speak one each (Piper, Kokoro); what is missing for that is brought in the background meanwhile. One exception, where the voice stays
/// the same: a voice made from a recording says Turkish wrong with MOSS ("klasöründe" came out as "klasöründü"), and right with Pocket.
pub fn fit(app: &AppHandle, engine: &str, voice: &str, lang: &str) -> (String, String) {
    if engine == "piper" && installed("piper") && !have_lang(&piper_fit(voice, lang), lang) {
        fetch_piper_voice(app, lang);
    }
    if engine == "pocket" && installed("pocket") && crate::pocket::speaks(pocket_lang(lang)) && !crate::pocket::ready(pocket_lang(lang)) {
        fetch_pocket(app, pocket_lang(lang));
    }
    let engine = if engine == "moss" && lang == "tr" && same_in_pocket(voice) && installed("pocket") && crate::pocket::ready("tr") { "pocket" } else { engine };
    (engine.into(), fit_quiet(engine, voice, lang))
}

/// A recording of the user's: Pocket makes the same voice from it.
fn same_in_pocket(voice: &str) -> bool {
    Path::new(voice).is_file() && known_voice("pocket", voice) == voice
}

fn have_lang(v: &Option<String>, lang: &str) -> bool {
    v.as_deref().is_some_and(|v| piper_speaks(v, lang))
}

/// The language Pocket speaks when none is known.
pub(crate) fn pocket_lang(lang: &str) -> &str {
    match lang {
        "" if crate::tools::tr() => "tr",
        "" => "en",
        l => l,
    }
}

/// Brings Pocket's model for `lang` in the background, once per run.
fn fetch_pocket(app: &AppHandle, lang: &str) {
    let mark = format!("pocket:{lang}");
    {
        let mut f = FETCHING.guard();
        if f.contains(&mark) {
            return;
        }
        f.push(mark);
    }
    let (app, lang) = (app.clone(), lang.to_string());
    std::thread::spawn(move || {
        if let Err(e) = crate::pocket::install(&app, &lang) {
            crate::logs::write("foolmoon", &format!("Pocket TTS: the model for {lang} did not come: {e}"));
        }
    });
}

/// Downloads a Piper voice for `lang` in the background, once per run.
fn fetch_piper_voice(app: &AppHandle, lang: &str) {
    if lang.is_empty() || FETCHING.guard().iter().any(|l| l == lang) {
        return;
    }
    FETCHING.guard().push(lang.into());
    let (app, lang) = (app.clone(), lang.to_string());
    std::thread::spawn(move || {
        if let Some(v) = piper_default(&lang) {
            let _ = piper_voice(&app, &v);
        }
    });
}

/// Like `fit`, without downloading.
pub fn fit_quiet(engine: &str, voice: &str, lang: &str) -> String {
    match engine {
        "piper" => piper_fit(voice, lang).or_else(|| piper_fit(voice, "")).unwrap_or_else(|| voice.into()),
        "kokoro" => kokoro_fit(voice, if KOKORO_LANGS.contains(&lang) { lang } else { "" }),
        "pocket" | "moss" | "serce" => known_voice(engine, voice),
        _ => voice.into(),
    }
}

// ---------------------------------------------------------------------------------------------
// Installing

pub(crate) fn progress(app: &AppHandle, id: &str, msg: &str) {
    crate::components::note(msg);
    let _ = app.emit("component-progress", json!({"id": id, "done": 0, "total": 0, "msg": msg}));
}

/// Runs an install step, passing its output lines on as progress. Cancel kills it.
fn run_step(app: &AppHandle, id: &str, mut cmd: Command) -> Result<(), String> {
    crate::veil::shut()?;
    cmd.env("UV_CACHE_DIR", dir().join("cache"))
        .env("UV_PYTHON_INSTALL_DIR", dir().join("python"))
        .env("HF_HOME", hf_home())
        .env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        // uv unpacks on every core at once otherwise; half of them leaves the PC usable
        .env("UV_CONCURRENT_INSTALLS", std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).max(1)).to_string())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(crate::components::QUIET_WORK);
    let mut child = cmd.spawn().map_err(|e| e.to_string())?;
    crate::engine::tie_to_app(&child);
    let tail = std::sync::Arc::new(Mutex::new(String::new()));
    let mut readers = Vec::new();
    for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>)].into_iter().flatten() {
        let (app, id, tail) = (app.clone(), id.to_string(), tail.clone());
        readers.push(std::thread::spawn(move || {
            // uv and tqdm redraw lines with \r, so split on both.
            let mut r = BufReader::new(stream);
            let mut buf = Vec::new();
            let mut byte = [0u8; 1];
            while r.read(&mut byte).map(|n| n > 0).unwrap_or(false) {
                if byte[0] == b'\n' || byte[0] == b'\r' {
                    let line = String::from_utf8_lossy(&buf).trim().to_string();
                    buf.clear();
                    if !line.is_empty() {
                        progress(&app, &id, &line.chars().take(120).collect::<String>());
                        let mut t = tail.guard();
                        t.push_str(&line);
                        t.push('\n');
                        if t.len() > 4000 {
                            let cut = t.len() - 2000;
                            let cut = (cut..t.len()).find(|&i| t.is_char_boundary(i)).unwrap_or(0);
                            t.drain(..cut);
                        }
                    }
                } else {
                    buf.push(byte[0]);
                }
            }
        }));
    }
    let status = loop {
        if crate::components::cancelled() {
            crate::engine::kill_tree(child.id());
            let _ = child.kill();
            return Err("cancelled".into());
        }
        if let Some(s) = child.try_wait().map_err(|e| e.to_string())? {
            break s;
        }
        std::thread::sleep(std::time::Duration::from_millis(150));
    };
    for r in readers {
        let _ = r.join();
    }
    if status.success() {
        Ok(())
    } else {
        let t = tail.guard();
        let last: Vec<&str> = t.lines().rev().take(3).collect();
        Err(last.into_iter().rev().collect::<Vec<_>>().join(" · "))
    }
}

fn unzip(zip: &Path, to: &Path) -> Result<(), String> {
    let r = crate::components::unzip(zip, to);
    let _ = std::fs::remove_file(zip);
    r
}

fn uv(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    let home = dir().join("uv");
    if let Some(p) = crate::components::find_exe(&home, "uv.exe", 2) {
        return Ok(p);
    }
    progress(app, id, "uv");
    std::fs::create_dir_all(&home).map_err(|e| e.to_string())?;
    let zip = home.join("uv.zip");
    crate::components::download(app, id, UV_ZIP, &zip)?;
    unzip(&zip, &home)?;
    crate::components::find_exe(&home, "uv.exe", 2).ok_or_else(|| "uv.exe missing from the download".into())
}

/// The python.exe of the installed CPython 3.11, from its own folder ("cpython-3.11.18-…").
/// uv also makes a "cpython-3.11-…" junction next to it, which some Windows builds will not
/// let uv read through ("Missing expected target directory for Python minor version link"),
/// so the versioned folder is handed to uv by path instead.
fn base_python() -> Option<PathBuf> {
    let mut found: Vec<(u32, PathBuf)> = std::fs::read_dir(dir().join("python"))
        .ok()?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let patch = name.strip_prefix("cpython-3.11.")?.split('-').next()?.parse::<u32>().ok()?;
            let exe = e.path().join("python.exe");
            exe.is_file().then_some((patch, exe))
        })
        .collect();
    found.sort_by_key(|(p, _)| *p);
    found.pop().map(|(_, p)| p)
}

fn make_venv(app: &AppHandle, id: &str, engine: &str) -> Result<PathBuf, String> {
    let uv = uv(app, id)?;
    if !python(engine).is_file() {
        if base_python().is_none() {
            // Kept to FoolMoon's folder: no python.exe on PATH, nothing in the registry.
            let mut c = Command::new(&uv);
            c.args(["python", "install", "3.11", "--no-bin", "--no-registry"]);
            run_step(app, id, c)?;
        }
        let py = base_python().ok_or("Python 3.11 did not install")?;
        let _ = std::fs::remove_dir_all(venv(engine));
        let mut c = Command::new(&uv);
        c.args(["venv", "--seed", "--python"]).arg(py).arg(venv(engine));
        run_step(app, id, c)?;
    }
    Ok(uv)
}

fn install_kokoro(app: &AppHandle) -> Result<(), String> {
    let uv = make_venv(app, "kokoro", "kokoro")?;
    let mut c = Command::new(&uv);
    c.args(["pip", "install", "--python"]).arg(python("kokoro")).args(["kokoro-onnx==0.6.1", "numpy>=2"]);
    run_step(app, "kokoro", c)?;
    let m = models("kokoro");
    std::fs::create_dir_all(&m).map_err(|e| e.to_string())?;
    for f in ["voices-v1.0.bin", "kokoro-v1.0.int8.onnx"] {
        if !m.join(f).is_file() {
            crate::components::download(app, "kokoro", &format!("{KOKORO_FILES}/{f}"), &m.join(f))?;
        }
    }
    Ok(())
}

fn install_chatterbox(app: &AppHandle) -> Result<(), String> {
    let uv = make_venv(app, "chatterbox", "chatterbox")?;
    // The package lists a git-only watermark dependency and the Gradio demo UI. Take the
    // watermarker from PyPI (no git needed) and leave Gradio out. The watermarker still imports
    // pkg_resources, which setuptools dropped in version 81: without it the model will not load.
    let ov = dir().join("chatterbox").join("overrides.txt");
    std::fs::write(&ov, "resemble-perth>=1.0.0\ngradio; sys_platform == 'never'\n").map_err(|e| e.to_string())?;
    let mut c = Command::new(&uv);
    c.args(["pip", "install", "--python"])
        .arg(python("chatterbox"))
        .args(["--torch-backend", "auto", "--overrides"])
        .arg(&ov)
        .arg(format!("chatterbox-tts @ {CHATTERBOX_SRC}"))
        .arg("setuptools<81");
    run_step(app, "chatterbox", c)?;
    prefetch(app, "chatterbox")
}

/// Has the worker load the engine once, fetching whatever weights it still needs, so the first
/// reply does not wait for them; an engine that loads is marked ready.
fn prefetch(app: &AppHandle, engine: &str) -> Result<(), String> {
    let script = dir().join("worker.py");
    std::fs::write(&script, WORKER).map_err(|e| e.to_string())?;
    let m = models(engine);
    std::fs::create_dir_all(&m).map_err(|e| e.to_string())?;
    let mut c = Command::new(python(engine));
    c.arg(&script).arg(engine).arg(&m).arg("--prefetch");
    run_step(app, engine, c)?;
    std::fs::write(m.join("ready"), b"1").map_err(|e| e.to_string())
}

fn install_moss(app: &AppHandle) -> Result<(), String> {
    let uv = make_venv(app, "moss", "moss")?;
    // No torch: the worker reads voice clips with soundfile instead.
    let mut c = Command::new(&uv);
    c.args(["pip", "install", "--python"]).arg(python("moss")).args(["onnxruntime>=1.20", "numpy>=1.24", "sentencepiece>=0.1.99", "soundfile>=0.12"]);
    run_step(app, "moss", c)?;
    let src = dir().join("moss").join("src");
    for f in MOSS_CODE {
        let dest = src.join(f);
        if !dest.is_file() {
            std::fs::create_dir_all(dest.parent().unwrap_or(&src)).map_err(|e| e.to_string())?;
            crate::components::download(app, "moss", &format!("{MOSS_SRC}/{f}"), &dest)?;
        }
    }
    for (repo, rev, files) in MOSS_MODELS {
        let to = models("moss").join(repo);
        std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
        for f in files {
            if !to.join(f).is_file() {
                crate::components::download(app, "moss", &format!("https://huggingface.co/OpenMOSS-Team/{repo}/resolve/{rev}/{f}"), &to.join(f))?;
            }
        }
    }
    prefetch(app, "moss")
}

fn install_piper(app: &AppHandle) -> Result<(), String> {
    let d = piper_dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    if piper_exe().is_none() {
        let zip = d.join("piper.zip");
        crate::components::download(app, "piper", PIPER_ZIP, &zip)?;
        let _ = std::fs::remove_dir_all(d.join("bin"));
        unzip(&zip, &d.join("bin"))?;
    }
    // A voice in the user's language and one in English (replies can be set to English); the
    // rest download from the voice list, or on their own when a reply needs another language.
    let mut langs = vec![if crate::tools::tr() { "tr" } else { "en" }];
    if langs[0] != "en" {
        langs.push("en");
    }
    for l in langs {
        if piper_fit("", l).is_none() {
            // the list itself must be there; a language with no free voice (Turkish) waits for one of the user's
            piper_catalog()?;
            if let Some(v) = piper_default(l) {
                piper_voice(app, &v)?;
            }
        }
    }
    Ok(())
}

pub fn install(app: &AppHandle, id: &str) -> Result<(), String> {
    stop_worker();
    match id {
        "kokoro" => install_kokoro(app),
        "pocket" => {
            // what is on the screen, and what the replies are in when that differs
            crate::pocket::install(app, pocket_lang(""))?;
            match reply_lang() {
                l if l != pocket_lang("") && crate::pocket::speaks(&l) => crate::pocket::install(app, &l),
                _ => Ok(()),
            }
        }
        "moss" => install_moss(app),
        "serce" => crate::serce::install(app),
        "chatterbox" => install_chatterbox(app),
        "piper" => install_piper(app),
        _ => Err(format!("unknown component {id}")),
    }
}

pub fn remove(id: &str) -> Result<(), String> {
    stop_worker();
    let d = if id == "piper" { piper_dir() } else { dir().join(id) };
    std::fs::remove_dir_all(d).map_err(|e| e.to_string())?;
    // The shared Python and cache go when no engine needs them any more.
    if !WORKER_ENGINES.iter().any(|e| python(e).is_file()) {
        for x in ["python", "cache", "uv", "hf"] {
            let _ = std::fs::remove_dir_all(dir().join(x));
        }
    } else if id == "chatterbox" {
        let _ = std::fs::remove_dir_all(dir().join("hf"));
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Piper voices

fn piper_catalog() -> Result<Value, String> {
    let file = piper_dir().join("voices.json");
    if let Some(v) = std::fs::read(&file).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()) {
        let fresh = std::fs::metadata(&file).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs() < 7 * 86400);
        if fresh {
            return Ok(v);
        }
    }
    let mut r = crate::components::agent().get(&format!("{PIPER_VOICES}/voices.json")).header("User-Agent", "FoolMoon").call().map_err(|e| e.to_string())?;
    let v: Value = r.body_mut().with_config().limit(16 << 20).read_json().map_err(|e| e.to_string())?;
    let _ = std::fs::create_dir_all(piper_dir());
    let _ = std::fs::write(&file, serde_json::to_vec(&v).unwrap_or_default());
    Ok(v)
}

fn piper_model(name: &str) -> PathBuf {
    // a voice's name, never a path: "..\x" stays inside the voices folder
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.')).collect();
    let name = name.trim_matches('.');
    piper_dir().join("voices").join(format!("{}.onnx", if name.is_empty() { "none" } else { name }))
}

/// Is this file directly in FoolMoon's own voice-clip folder? Compared without regard to case,
/// as Windows does.
fn in_clips(p: &Path) -> bool {
    let dir = clips_dir().to_string_lossy().to_lowercase();
    p.parent().is_some_and(|d| d.to_string_lossy().to_lowercase().trim_end_matches('\\') == dir.trim_end_matches('\\')) && !p.to_string_lossy().contains("..")
}

/// Downloads one Piper voice (model and its config) if it is not there yet.
pub fn piper_voice(app: &AppHandle, name: &str) -> Result<(), String> {
    if piper_model(name).is_file() {
        return Ok(());
    }
    if !name.chars().all(|c| c.is_ascii_alphanumeric() || "_-".contains(c)) {
        return Err("bad voice name".into());
    }
    let cat = piper_catalog()?;
    let files = cat[name]["files"].as_object().filter(|_| piper_free(name)).ok_or("unknown voice")?;
    std::fs::create_dir_all(piper_dir().join("voices")).map_err(|e| e.to_string())?;
    for path in files.keys() {
        let dest = if path.ends_with(".onnx.json") {
            piper_dir().join("voices").join(format!("{name}.onnx.json"))
        } else if path.ends_with(".onnx") {
            piper_model(name)
        } else {
            continue;
        };
        crate::components::download(app, &format!("piper:{name}"), &format!("{PIPER_VOICES}/{path}"), &dest)?;
    }
    Ok(())
}

/// Adds the voices among `paths` and tries each one out, so that a file Piper cannot read is not kept.
pub fn piper_add(paths: &[String]) -> Result<Vec<String>, String> {
    let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
    let packed = |p: &Path| p.is_file() && [".zip", ".tar.gz", ".tgz"].iter().any(|e| p.to_string_lossy().to_lowercase().ends_with(e));
    let temp = piper_dir().join(format!("in-{:?}", std::thread::current().id()).replace(['(', ')'], ""));
    let _ = std::fs::remove_dir_all(&temp);
    let r = (|| {
        let mut from = Vec::new();
        for (i, p) in paths.into_iter().enumerate() {
            if packed(&p) {
                let to = temp.join(i.to_string());
                crate::components::unzip(&p, &to).map_err(|_| "no-voice".to_string())?;
                from.push(to);
            } else {
                from.push(p);
            }
        }
        piper_keep(&crate::piper_own::find(&from)?)
    })();
    let _ = std::fs::remove_dir_all(&temp);
    r
}

fn piper_keep(found: &[crate::piper_own::Found]) -> Result<Vec<String>, String> {
    let dir = piper_dir().join("voices");
    let (mut ids, mut wrong) = (Vec::new(), None);
    for f in found {
        let id = match crate::piper_own::keep(&dir, f) {
            Ok(id) => id,
            Err(e) => {
                wrong = Some(e);
                continue;
            }
        };
        if piper_exe().is_some() {
            match synth_now("piper", "1, 2, 3.", &id, "", 1.0) {
                Ok((wav, _)) => {
                    let _ = std::fs::remove_file(wav);
                }
                Err(_) => {
                    let _ = piper_remove(&id);
                    wrong = Some("not-piper".into());
                    continue;
                }
            }
        }
        ids.push(id);
    }
    match wrong {
        Some(e) if ids.is_empty() => Err(e),
        _ => Ok(ids),
    }
}

/// Fetches the voice a link leads to, under the install's own progress and Cancel.
pub fn piper_link(app: &AppHandle, url: &str) -> Result<(), String> {
    let id = format!("piper:{url}");
    piper_fetch(url, &|from, to| crate::components::download(app, &id, from, to)).map(|_| ())
}

fn piper_fetch(url: &str, get: &dyn Fn(&str, &Path) -> Result<u64, String>) -> Result<Vec<String>, String> {
    use crate::piper_own::{choose, link, Link};
    // the same link again goes on where it stopped; another one starts afresh
    let temp = piper_dir().join(format!("link-{:x}", url.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))));
    let r = match link(url)? {
        Link::Hub { repo, rev, path } => {
            let dir = if path.ends_with(".onnx") || path.ends_with(".json") { path.rsplit_once('/').map(|x| x.0).unwrap_or("") } else { &path };
            let api = format!("https://huggingface.co/api/models/{repo}/tree/{rev}/{dir}?recursive=true");
            let mut r = crate::components::agent().get(&api).header("User-Agent", "FoolMoon").call().map_err(crate::tools::unreached)?;
            if r.status().as_u16() != 200 {
                return Err("bad-link".into());
            }
            let v: Value = r.body_mut().with_config().limit(16 << 20).read_json().map_err(|e| e.to_string())?;
            let files: Vec<String> = v.as_array().into_iter().flatten().filter(|f| f["type"] == "file").filter_map(|f| f["path"].as_str().map(str::to_string)).collect();
            let (model, config, name) = choose(&files, &repo, &path)?;
            std::fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
            let f = crate::piper_own::Found { model: temp.join("voice.onnx"), config: temp.join("voice.onnx.json"), name };
            let at = |p: &str| format!("https://huggingface.co/{repo}/resolve/{rev}/{}", p.replace(' ', "%20").replace('#', "%23").replace('?', "%3F"));
            get(&at(&config), &f.config)?;
            get(&at(&model), &f.model)?;
            piper_keep(&[f])
        }
        Link::File(from) => {
            std::fs::create_dir_all(&temp).map_err(|e| e.to_string())?;
            let name: String = from.rsplit('/').next().unwrap_or("voice.onnx").replace("%20", " ").chars().filter(|c| !"\\/:*?\"<>|%".contains(*c)).collect();
            let to = temp.join(&name);
            if name.to_lowercase().ends_with(".onnx") {
                get(&format!("{from}.json"), &temp.join(format!("{name}.json"))).map_err(|e| if crate::components::cancelled() { e } else { "needs-json".into() })?;
            }
            get(&from, &to)?;
            piper_add(&[to.to_string_lossy().into_owned()])
        }
    };
    // a finished file is not kept twice; a cancelled one leaves its .part to go on from
    let _ = std::fs::remove_dir_all(&temp);
    r
}

pub fn piper_remove(id: &str) -> Result<(), String> {
    if !piper_on_disk().iter().any(|v| v == id) {
        return Err("unknown voice".into());
    }
    std::fs::remove_file(piper_model(id)).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(piper_dir().join("voices").join(format!("{id}.onnx.json")));
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// Voice lists

#[derive(Serialize, Clone)]
pub struct VoiceInfo {
    pub id: String,
    pub name: String,
    /// BCP-47-ish language ("tr-TR", "en-US").
    pub lang: String,
    /// "female" / "male" / "" when unknown.
    pub gender: String,
    /// Extra detail: quality for Piper ("own" for one the user brought), "clone" for cloned voices.
    pub note: String,
    /// Already on disk (Piper voices download on first use).
    pub ready: bool,
}

/// The names stored in a .npz (zip) file, without the .npy suffix. Reads the zip's central
/// directory only.
fn npz_names(path: &Path) -> Vec<String> {
    let Ok(b) = std::fs::read(path) else { return vec![] };
    let u16_at = |i: usize| b.get(i..i + 2).map(|s| u16::from_le_bytes([s[0], s[1]]) as usize);
    let u32_at = |i: usize| b.get(i..i + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]]) as usize);
    let Some(eocd) = (0..b.len().saturating_sub(21)).rev().take(70_000).find(|&i| u32_at(i) == Some(0x0605_4b50)) else { return vec![] };
    let (Some(count), Some(mut at)) = (u16_at(eocd + 10), u32_at(eocd + 16)) else { return vec![] };
    let mut out = Vec::new();
    for _ in 0..count {
        if u32_at(at) != Some(0x0201_4b50) {
            break;
        }
        let (Some(n), Some(x), Some(c)) = (u16_at(at + 28), u16_at(at + 30), u16_at(at + 32)) else { break };
        if let Some(name) = b.get(at + 46..at + 46 + n) {
            out.push(String::from_utf8_lossy(name).trim_end_matches(".npy").to_string());
        }
        at += 46 + n + x + c;
    }
    out.sort();
    out
}

fn kokoro_lang(id: &str) -> &'static str {
    match id.chars().next() {
        Some('a') => "en-US",
        Some('b') => "en-GB",
        Some('e') => "es-ES",
        Some('f') => "fr-FR",
        Some('h') => "hi-IN",
        Some('i') => "it-IT",
        Some('j') => "ja-JP",
        Some('p') => "pt-BR",
        Some('z') => "zh-CN",
        _ => "",
    }
}

fn title(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

fn fixed_voice(&(id, lang, gender): &(&str, &str, &str)) -> VoiceInfo {
    let name = id.split('_').map(title).collect::<Vec<_>>().join(" ");
    VoiceInfo { id: id.into(), name, lang: lang.into(), gender: gender.into(), note: String::new(), ready: true }
}

fn clip_voice(c: Clip) -> VoiceInfo {
    VoiceInfo { id: c.id, name: c.name, lang: String::new(), gender: String::new(), note: "clone".into(), ready: true }
}

pub fn voices(engine: &str) -> Result<Vec<VoiceInfo>, String> {
    Ok(match engine {
        "windows" => crate::tts::voices()
            .into_iter()
            .map(|v| VoiceInfo { id: v.name.clone(), name: v.name, lang: v.lang, gender: String::new(), note: String::new(), ready: true })
            .collect(),
        "kokoro" => npz_names(&models("kokoro").join("voices-v1.0.bin"))
            .into_iter()
            .map(|id| {
                let gender = match id.chars().nth(1) {
                    Some('f') => "female",
                    Some('m') => "male",
                    _ => "",
                };
                let name = id.split_once('_').map(|(_, n)| title(n)).unwrap_or_else(|| id.clone());
                VoiceInfo { lang: kokoro_lang(&id).into(), gender: gender.into(), name, id, note: String::new(), ready: true }
            })
            .collect(),
        "piper" => {
            let have = piper_on_disk();
            // with no connection the voices that are here still show
            let cat = piper_catalog().or_else(|e| if have.is_empty() { Err(e) } else { Ok(Value::Null) })?;
            let mut v: Vec<VoiceInfo> = cat
                .as_object()
                .map(|m| {
                    m.iter()
                        .filter(|(id, _)| piper_free(id))
                        .map(|(id, x)| VoiceInfo {
                            id: id.clone(),
                            name: title(x["name"].as_str().unwrap_or(id)),
                            lang: x["language"]["code"].as_str().unwrap_or("").replace('_', "-"),
                            gender: String::new(),
                            note: x["quality"].as_str().unwrap_or("").into(),
                            ready: piper_model(id).is_file(),
                        })
                        .collect()
                })
                .unwrap_or_default();
            for id in have {
                if v.iter().any(|x| x.id == id) {
                    continue;
                }
                let mut part = id.split('-');
                let (lang, name) = (part.next().unwrap_or_default().replace('_', "-"), part.next().unwrap_or(&id));
                let name = crate::piper_own::shown(&piper_dir().join("voices"), &id).unwrap_or_else(|| name.replace('_', " "));
                v.push(VoiceInfo { name: title(&name), lang, gender: String::new(), note: "own".into(), ready: true, id });
            }
            v.sort_by(|a, b| a.lang.cmp(&b.lang).then(a.name.cmp(&b.name)));
            v
        }
        "chatterbox" => {
            let tr = crate::tools::tr();
            let mut v = vec![VoiceInfo { id: String::new(), name: if tr { "Varsayılan".into() } else { "Default".into() }, lang: String::new(), gender: String::new(), note: String::new(), ready: true }];
            v.extend(clips().into_iter().map(clip_voice));
            v
        }
        "pocket" => POCKET_VOICES.iter().map(fixed_voice).chain(clips().into_iter().map(clip_voice)).collect(),
        "serce" => crate::serce::VOICES
            .iter()
            .map(|(id, gender)| {
                let (n, woman) = (id.rsplit('-').next().unwrap_or_default(), *gender == "female");
                VoiceInfo { id: id.to_string(), name: crate::tools::t(&format!("{} {n}", if woman { "Kadın" } else { "Erkek" }), &format!("{} {n}", if woman { "Woman" } else { "Man" })), lang: String::new(), gender: gender.to_string(), note: String::new(), ready: true }
            })
            .collect(),
        "moss" => MOSS_VOICES.iter().map(fixed_voice).chain(clips().into_iter().map(clip_voice)).collect(),
        _ => vec![],
    })
}

// ---------------------------------------------------------------------------------------------
// Cloned voices

#[derive(Serialize, Clone)]
pub struct Clip {
    pub id: String,
    pub name: String,
    pub path: String,
    /// Length in seconds when it could be read (WAV), else 0.
    pub secs: f64,
}

const CLIP_EXT: [&str; 5] = ["wav", "mp3", "flac", "ogg", "m4a"];

fn wav_secs(path: &Path) -> f64 {
    wav_ms(path).map(|ms| ms as f64 / 1000.0).unwrap_or(0.0)
}

pub fn clips() -> Vec<Clip> {
    let mut v: Vec<Clip> = std::fs::read_dir(clips_dir())
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| CLIP_EXT.iter().any(|x| e.eq_ignore_ascii_case(x))))
        .map(|p| {
            let name = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            Clip { id: p.display().to_string(), name, path: p.display().to_string(), secs: wav_secs(&p) }
        })
        .collect();
    v.sort_by_key(|c| c.name.to_lowercase());
    v
}

/// Copies a dropped audio file into the voices folder and returns it.
pub fn add_clip(src: &str, name: &str) -> Result<Clip, String> {
    let src = Path::new(src);
    let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !CLIP_EXT.contains(&ext.as_str()) {
        return Err("unsupported".into());
    }
    let meta = std::fs::metadata(src).map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > 50 << 20 {
        return Err("too-big".into());
    }
    if ext == "wav" {
        let s = wav_secs(src);
        if s > 0.0 && s < 5.0 {
            return Err("too-short".into());
        }
    }
    let clean: String = name.chars().filter(|c| !"\\/:*?\"<>|".contains(*c)).collect::<String>().trim().chars().take(40).collect();
    let stem = if clean.is_empty() { src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "voice".into()) } else { clean };
    std::fs::create_dir_all(clips_dir()).map_err(|e| e.to_string())?;
    let mut dest = clips_dir().join(format!("{stem}.{ext}"));
    let mut n = 2;
    while dest.exists() {
        dest = clips_dir().join(format!("{stem} {n}.{ext}"));
        n += 1;
    }
    std::fs::copy(src, &dest).map_err(|e| e.to_string())?;
    Ok(Clip { id: dest.display().to_string(), name: dest.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(), path: dest.display().to_string(), secs: wav_secs(&dest) })
}

pub fn remove_clip(id: &str) -> Result<(), String> {
    let p = Path::new(id);
    // Only files inside our own voices folder.
    if !in_clips(p) {
        return Err("not a voice clip".into());
    }
    crate::pocket::forget(id);
    std::fs::remove_file(p).map_err(|e| e.to_string())
}

// ---------------------------------------------------------------------------------------------
// Hardware hint

#[derive(Serialize)]
pub struct Hardware {
    pub gpu: String,
    pub vram_mb: u64,
    pub ram_mb: u64,
    pub cores: usize,
    /// "pocket" or "piper".
    pub suggest: &'static str,
}

/// The graphics card, its memory, the computer's memory and cores, read once per run (asking
/// nvidia-smi takes a moment).
pub fn hardware_quick() -> Hardware {
    static HW: std::sync::OnceLock<(String, u64, u64, usize)> = std::sync::OnceLock::new();
    let (gpu, vram_mb, ram_mb, cores) = HW
        .get_or_init(|| {
            let mut gpu = String::new();
            let mut vram_mb = 0;
            if let Ok(o) = Command::new("nvidia-smi").args(["--query-gpu=name,memory.total", "--format=csv,noheader,nounits"]).creation_flags(NO_WINDOW).output() {
                let s = String::from_utf8_lossy(&o.stdout);
                if let Some((n, m)) = s.lines().next().and_then(|l| l.rsplit_once(',')) {
                    gpu = n.trim().to_string();
                    vram_mb = m.trim().parse().unwrap_or(0);
                }
            }
            let ram_mb = unsafe {
                use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
                let mut m = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
                if GlobalMemoryStatusEx(&mut m).is_ok() {
                    m.ullTotalPhys / (1 << 20)
                } else {
                    0
                }
            };
            let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(2);
            (gpu, vram_mb, ram_mb, cores)
        })
        .clone();
    Hardware { gpu, vram_mb, ram_mb, cores, suggest: "" }
}

pub fn hardware() -> Hardware {
    let Hardware { gpu, vram_mb, ram_mb, cores, .. } = hardware_quick();
    // Natural, cloning (in Turkish), and next to nothing while it waits: Pocket, wherever it runs.
    let suggest = if ram_mb >= 3500 && crate::pocket::runs_here() {
        "pocket"
    } else {
        "piper"
    };
    Hardware { gpu, vram_mb, ram_mb, cores, suggest }
}

// ---------------------------------------------------------------------------------------------
// Synthesis

struct Worker {
    engine: String,
    child: Child,
    stdin: ChildStdin,
    /// What the worker prints, line by line, read on a thread of its own: a model that hangs must
    /// not hang the reply with it.
    lines: Receiver<String>,
    /// It has made a sentence or loaded its model already; until then a request also waits for
    /// the model to load.
    warm: bool,
    /// Requests in a row that ran out of time. A worker that keeps doing so is started afresh.
    late: u32,
    /// Its last request: a worker unused for a while is stopped to give its memory back (res.rs).
    used: Instant,
    /// It runs on the graphics card.
    gpu: bool,
}

impl Drop for Worker {
    fn drop(&mut self) {
        let _ = WORKER_PID.compare_exchange(self.child.id(), 0, Ordering::SeqCst, Ordering::SeqCst);
        let _ = self.child.kill();
        // waited for, so its files are free to be removed right after
        let _ = self.child.wait();
    }
}

static WORKER_PROC: Mutex<Option<Worker>> = Mutex::new(None);
static CACHE: Mutex<Option<HashMap<String, (PathBuf, u64)>>> = Mutex::new(None);
static PENDING: Mutex<Vec<String>> = Mutex::new(Vec::new());
static FILE_SEQ: AtomicU64 = AtomicU64::new(1);
static REQ_SEQ: AtomicU64 = AtomicU64::new(1);

/// The worker's process, for ending it while a request holds it.
static WORKER_PID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn stop_worker() {
    crate::pocket::stop();
    // one that is busy, or stuck, is not waited for: its program is ended, and whoever waits for its answer hears that it stopped
    if let Ok(mut g) = WORKER_PROC.try_lock() {
        g.take();
        return;
    }
    let pid = WORKER_PID.load(Ordering::SeqCst);
    if pid != 0 {
        crate::engine::kill_tree(pid);
    }
    let until = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until {
        if let Ok(mut g) = WORKER_PROC.try_lock() {
            g.take();
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Stops the worker when it has not spoken for `idle`. One busy with a sentence holds the lock and
/// is left alone. (Pocket goes by itself, pocket.rs.) The next reply starts it again, waiting for the model to load.
pub fn reap_worker(idle: Duration) {
    let Ok(mut slot) = WORKER_PROC.try_lock() else { return };
    if let Some(w) = slot.as_ref().filter(|w| w.used.elapsed() > idle) {
        crate::logs::write("foolmoon", &format!("{} voice unused for {} min, stopped to give its memory back", w.engine, idle.as_secs() / 60));
        *slot = None;
    }
}

/// Stops a voice on the graphics card that is not speaking now, so a model about to load there
/// gets its memory (see res.rs). True when one was stopped; the next reply starts it again.
pub fn stop_idle_gpu_worker() -> bool {
    let Ok(mut slot) = WORKER_PROC.try_lock() else { return false };
    if slot.as_ref().is_some_and(|w| w.gpu && w.used.elapsed() > Duration::from_secs(2)) {
        *slot = None;
        return true;
    }
    false
}

/// Whether a neural voice is loaded right now.
pub fn worker_running() -> bool {
    // (held means it is speaking or loading now)
    WORKER_PROC.try_lock().map_or(true, |g| g.is_some()) || crate::pocket::running()
}

/// The worker's answer to request `id` (any answer for None), waiting at most `limit`. Answers
/// to earlier requests that ran out of time arrive late and are skipped.
fn read_reply(w: &mut Worker, id: Option<u64>, limit: Duration) -> Result<Value, String> {
    let end = Instant::now() + limit;
    loop {
        match w.lines.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok(line) => {
                let Ok(v) = serde_json::from_str::<Value>(line.trim()) else { continue };
                if id.is_none() || v["id"].as_u64() == id {
                    return Ok(v);
                }
            }
            Err(RecvTimeoutError::Timeout) => return Err(TOO_SLOW.into()),
            Err(RecvTimeoutError::Disconnected) => return Err("the speech worker stopped".into()),
        }
    }
}

const TOO_SLOW: &str = "the voice took too long";

/// How long a request may take: a sentence gets time by its length, and the first request of a
/// worker also the time to load the model, which takes minutes on a busy GPU.
fn budget(req: &Value, warm: bool) -> Duration {
    let load = if warm { 0 } else { 240 };
    let work = match req["op"].as_str() {
        Some("say") => (20 + req["text"].as_str().map_or(0, |t| t.chars().count()) as u64 * 35 / 100).min(180),
        Some("load") => 60,
        _ => 30,
    };
    Duration::from_secs(load + work)
}

fn spawn_worker(engine: &str) -> Result<Worker, String> {
    let script = dir().join("worker.py");
    if std::fs::read_to_string(&script).ok().as_deref() != Some(WORKER) {
        std::fs::write(&script, WORKER).map_err(|e| e.to_string())?;
    }
    let mut cmd = Command::new(python(engine));
    // Chatterbox is the one that goes on the graphics card; with no room left there next to the
    // model it speaks from the processor rather than slow both down.
    if engine == "chatterbox" && !crate::res::voice_fits_gpu() {
        crate::logs::write("foolmoon", "chatterbox voice started on the processor: the graphics card has no room for it next to the model");
        cmd.env("FOOLMOON_TTS_DEVICE", "cpu");
    }
    let mut child = cmd
        .arg(&script)
        .arg(engine)
        .arg(models(engine))
        .env("HF_HOME", hf_home())
        .env("HF_HUB_OFFLINE", "1")
        .env("PYTHONIOENCODING", "utf-8")
        // Turkish Windows reads files as cp1254 otherwise, and libraries that open UTF-8 files fail
        .env("PYTHONUTF8", "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW)
        .spawn()
        .map_err(|e| e.to_string())?;
    crate::engine::tie_to_app(&child);
    WORKER_PID.store(child.id(), Ordering::SeqCst);
    let stdin = child.stdin.take().ok_or("no stdin")?;
    let stdout = BufReader::new(child.stdout.take().ok_or("no stdout")?);
    let (tx, lines) = channel();
    std::thread::spawn(move || {
        for line in stdout.lines() {
            let Ok(line) = line else { break };
            if tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut w = Worker { engine: engine.into(), child, stdin, lines, warm: false, late: 0, used: Instant::now(), gpu: false };
    // starting Python with torch can take a while on a busy PC
    let hello = read_reply(&mut w, None, Duration::from_secs(180))?;
    if let Some(e) = hello["error"].as_str() {
        return Err(e.to_string());
    }
    w.gpu = hello["device"] == "cuda";
    Ok(w)
}

fn request(engine: &str, req: &Value) -> Result<Value, String> {
    let mut slot = WORKER_PROC.guard();
    if slot.as_ref().is_none_or(|w| w.engine != engine) {
        *slot = None;
        *slot = Some(spawn_worker(engine)?);
    }
    let w = slot.as_mut().ok_or("no worker")?;
    let id = REQ_SEQ.fetch_add(1, Ordering::Relaxed);
    let mut req = req.clone();
    req["id"] = json!(id);
    let limit = budget(&req, w.warm);
    w.used = Instant::now();
    let sent = writeln!(w.stdin, "{req}").and_then(|_| w.stdin.flush());
    let r = sent.map_err(|e| e.to_string()).and_then(|_| read_reply(w, Some(id), limit));
    match &r {
        Ok(_) => {
            w.warm = true;
            w.late = 0;
            w.used = Instant::now();
        }
        // Too slow once: the sentence is given up (another voice reads it) but the model stays
        // loaded. Twice in a row, or a worker that died: start a fresh one next time.
        Err(e) if e == TOO_SLOW && w.late == 0 => w.late = 1,
        Err(_) => *slot = None,
    }
    let v = r?;
    match v["error"].as_str() {
        Some(e) => Err(e.to_string()),
        None => Ok(v),
    }
}

fn out_file() -> PathBuf {
    let d = std::env::temp_dir().join("foolmoon-tts");
    let _ = std::fs::create_dir_all(&d);
    d.join(format!("{}-{}.wav", std::process::id(), FILE_SEQ.fetch_add(1, Ordering::Relaxed)))
}

/// Length of a PCM WAV file in milliseconds, from its header.
pub fn wav_ms(path: &Path) -> Option<u64> {
    let mut f = std::fs::File::open(path).ok()?;
    let mut head = vec![0u8; 4096];
    let n = f.read(&mut head).ok()?;
    head.truncate(n);
    if head.get(0..4)? != b"RIFF" || head.get(8..12)? != b"WAVE" {
        return None;
    }
    let total = std::fs::metadata(path).ok()?.len();
    let (mut i, mut byte_rate) = (12usize, 0u64);
    while i + 8 <= head.len() {
        let id = &head[i..i + 4];
        let size = u32::from_le_bytes([head[i + 4], head[i + 5], head[i + 6], head[i + 7]]) as u64;
        if id == b"fmt " {
            byte_rate = u32::from_le_bytes(head.get(i + 16..i + 20)?.try_into().ok()?) as u64;
        } else if id == b"data" {
            let size = if size == 0 || size == u32::MAX as u64 { total.saturating_sub(i as u64 + 8) } else { size };
            return (byte_rate > 0).then(|| size * 1000 / byte_rate);
        }
        i += 8 + size as usize + (size as usize & 1);
    }
    None
}

fn key(engine: &str, voice: &str, lang: &str, speed: f64, text: &str) -> String {
    format!("{engine}\u{1}{voice}\u{1}{lang}\u{1}{speed:.2}\u{1}{text}")
}

fn synth_now(engine: &str, text: &str, voice: &str, lang: &str, speed: f64) -> Result<(PathBuf, u64), String> {
    let out = out_file();
    match engine {
        "piper" => {
            let exe = piper_exe().ok_or("Piper is not installed")?;
            let model = piper_model(voice);
            if !model.is_file() {
                return Err("voice not downloaded".into());
            }
            let mut child = Command::new(exe)
                .arg("-m")
                .arg(&model)
                .arg("-f")
                .arg(&out)
                .arg("--length_scale")
                .arg(format!("{:.2}", 1.0 / speed.clamp(0.5, 2.0)))
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(NO_WINDOW)
                .spawn()
                .map_err(|e| e.to_string())?;
            if let Some(mut i) = child.stdin.take() {
                let _ = i.write_all(text.replace('\n', " ").as_bytes());
            }
            let st = child.wait().map_err(|e| e.to_string())?;
            if !st.success() {
                return Err("Piper failed".into());
            }
        }
        "pocket" => crate::pocket::say(text, voice, pocket_lang(lang), &out)?,
        "serce" => crate::serce::say(&if lang == "tr" { crate::tr_words::read(text) } else { text.to_string() }, voice, speed, &out)?,
        e if WORKER_ENGINES.contains(&e) => {
            // (given "14:30" it says something else altogether in Turkish)
            let text = if lang == "tr" { crate::tr_words::read(text) } else { text.to_string() };
            request(engine, &json!({"op": "say", "text": text, "voice": voice, "lang": lang, "speed": speed, "out": out}))?;
        }
        _ => return Err(format!("unknown engine {engine}")),
    }
    let ms = wav_ms(&out).ok_or("no audio")?;
    Ok((out, ms))
}

/// The WAV for a sentence, from the cache when `prepare` already made (or is making) it.
pub fn synth(engine: &str, text: &str, voice: &str, lang: &str, speed: f64) -> Result<(PathBuf, u64), String> {
    let k = key(engine, voice, lang, speed, text);
    let t0 = std::time::Instant::now();
    while PENDING.guard().contains(&k) && t0.elapsed().as_secs() < 120 {
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    if let Some(hit) = CACHE.guard().as_mut().and_then(|c| c.remove(&k)).filter(|(p, _)| p.is_file()) {
        return Ok(hit);
    }
    synth_now(engine, text, voice, lang, speed)
}

/// It is made already, or being made.
pub fn coming(engine: &str, text: &str, voice: &str, lang: &str, speed: f64) -> bool {
    let k = key(engine, voice, lang, speed, text);
    PENDING.guard().contains(&k) || CACHE.guard().as_ref().is_some_and(|c| c.contains_key(&k))
}

/// Makes the next sentence while the current one plays, so there is no gap between them.
pub fn prepare(engine: &str, text: &str, voice: &str, lang: &str, speed: f64) {
    if engine == "windows" {
        return;
    }
    let k = key(engine, voice, lang, speed, text);
    {
        let mut p = PENDING.guard();
        if p.contains(&k) || CACHE.guard().as_ref().is_some_and(|c| c.contains_key(&k)) {
            return;
        }
        p.push(k.clone());
    }
    let (engine, text, voice, lang) = (engine.to_string(), text.to_string(), voice.to_string(), lang.to_string());
    std::thread::spawn(move || {
        if let Ok(hit) = synth_now(&engine, &text, &voice, &lang, speed) {
            let mut c = CACHE.guard();
            let m = c.get_or_insert_with(HashMap::new);
            if m.len() > 16 {
                for (_, (p, _)) in m.drain() {
                    let _ = std::fs::remove_file(p);
                }
            }
            m.insert(k.clone(), hit);
        }
        PENDING.guard().retain(|x| x != &k);
    });
}

/// The language replies are usually in.
fn reply_lang() -> String {
    match crate::settings::stored().reply_lang {
        l if l.is_empty() => if crate::tools::tr() { "tr" } else { "en" }.into(),
        l => l.get(..2).unwrap_or("en").to_lowercase(),
    }
}

/// Loads the model in the background, for the language replies are usually in, so the first
/// reply does not wait minutes for it.
pub fn warm(engine: &str) {
    if engine == "pocket" && installed(engine) {
        // the languages that will be spoken: a model that is not here yet comes now, not at the first sentence in it
        let own = [reply_lang(), pocket_lang("").to_string(), crate::dictation::lang_now().to_string()];
        if let Some(app) = crate::moon::app() {
            own.iter().filter(|l| crate::pocket::speaks(l) && !crate::pocket::ready(l)).for_each(|l| fetch_pocket(app, l));
        }
        std::thread::spawn(|| {
            let voice = known_voice("pocket", &crate::settings::stored().speech().1);
            let _ = crate::pocket::warm(&voice, pocket_lang(&reply_lang()));
        });
    } else if WORKER_ENGINES.contains(&engine) && installed(engine) {
        let engine = engine.to_string();
        std::thread::spawn(move || {
            let _ = request(&engine, &json!({"op": "load", "lang": reply_lang()}));
        });
    }
}

/// Removes WAV files left by earlier runs.
pub fn clean_temp() {
    let d = std::env::temp_dir().join("foolmoon-tts");
    for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
        let _ = std::fs::remove_file(e.path());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_wav_length() {
        let p = std::env::temp_dir().join("fm-test-len.wav");
        let rate = 24_000u32;
        let data = vec![0u8; (rate * 2 * 3 / 2) as usize]; // 1.5 s of 16-bit mono
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&[1, 0, 1, 0]);
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * 2).to_le_bytes());
        b.extend_from_slice(&[2, 0, 16, 0]);
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
        b.extend_from_slice(&data);
        std::fs::write(&p, b).unwrap();
        assert_eq!(wav_ms(&p), Some(1500));
        let _ = std::fs::remove_file(p);
    }

    /// Asks Hugging Face for real; the model itself is not fetched:
    /// A voice from the internet is added and speaks. APPDATA=<a folder with only Piper in it> cargo test --lib real_voice_speaks -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_voice_speaks() {
        assert!(piper_exe().is_some() && piper_on_disk().is_empty());
        let get = |from: &str, to: &Path| crate::components::fetch(from, to, &Default::default(), &mut |_, _| ());
        let ids = piper_fetch("https://huggingface.co/dcx514ai/piper-tr-turkish-tts-high", &get).unwrap();
        let (wav, ms) = synth_now("piper", "Kendi sesimi ekledim ve konuşuyor.", &ids[0], "tr", 1.0).unwrap();
        println!("{ids:?} {} {ms} ms", wav.display());
        assert!(ms > 1000);
        if let Some(to) = std::env::var_os("FM_OUT") {
            std::fs::copy(&wav, Path::new(&to).join("piper.wav")).unwrap();
        }
        piper_remove(&ids[0]).unwrap();
        assert!(piper_on_disk().is_empty());
    }

    /// APPDATA=<an empty folder> cargo test --lib real_voice_links -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_voice_links_are_understood() {
        let get = |from: &str, to: &Path| -> Result<u64, String> {
            if to.extension().is_some_and(|e| e == "onnx") {
                std::fs::write(to, from.repeat(2000 / from.len() + 1)).map_err(|e| e.to_string())?;
                return Ok(1);
            }
            crate::components::fetch(from, to, &Default::default(), &mut |_, _| ())
        };
        assert!(piper_exe().is_none(), "APPDATA is not an empty folder");
        for (link, id) in [
            ("https://huggingface.co/dcx514ai/piper-tr-turkish-tts-high", "tr_TR-tr_turkish_tts-high"),
            ("https://huggingface.co/dcx514ai/piper-tr-turkish-tts-high/blob/main/last.q8.onnx", "tr_TR-tr_turkish_tts_2-high"),
            ("https://huggingface.co/speaches-ai/piper-tr_TR-fahrettin-medium", "tr_TR-fahrettin-medium"),
            ("https://huggingface.co/speaches-ai/piper-tr_TR-fettah-medium/tree/main", "tr_TR-fettah-medium"),
            ("https://huggingface.co/rhasspy/piper-voices/tree/main/en/en_US/ljspeech/high", "en_US-ljspeech-high"),
        ] {
            assert_eq!(piper_fetch(link, &get).as_deref(), Ok(&[id.to_string()][..]), "{link}");
        }
        assert_eq!(piper_fetch("https://huggingface.co/rhasspy/piper-voices", &get).unwrap_err(), "many");
        assert_eq!(piper_fetch("https://huggingface.co/zaorenn/there-is-no-such-voice", &get).unwrap_err(), "bad-link");
        let list = voices("piper").unwrap();
        assert!(list.iter().any(|v| v.id == "tr_TR-fettah-medium" && v.note == "own" && v.name == "Fettah" && v.lang == "tr-TR"));
        assert!(!list.iter().any(|v| v.id == "tr_TR-dfki-medium"));
        piper_remove("tr_TR-fettah-medium").unwrap();
        assert!(!piper_on_disk().contains(&"tr_TR-fettah-medium".to_string()));
    }

    #[test]
    fn only_voices_free_for_any_use_are_offered() {
        assert!(piper_free("en_US-ljspeech-medium") && piper_free("de_DE-thorsten-medium"));
        for closed in ["tr_TR-dfki-medium", "en_US-ryan-high", "en_US-lessac-medium", "zh_CN-xiao_ya-medium", "", "# Not here"] {
            assert!(!piper_free(closed), "{closed}");
        }
    }

    #[test]
    fn fixed_voices_are_checked() {
        assert_eq!(known_voice("pocket", "alba"), "alba");
        assert_eq!(known_voice("pocket", "af_heart"), "");
        assert_eq!((known_voice("serce", "man-1"), known_voice("serce", "alba")), ("man-1".into(), String::new()));
        assert_eq!(known_voice("pocket", "cosette"), "");
        assert_eq!(known_voice("pocket", "C:/Windows/win.ini"), "");
        assert_eq!(known_voice("moss", "Ava"), "Ava");
        assert!(!same_in_pocket("Ava") && !same_in_pocket("") && !same_in_pocket("C:\\Windows\\win.ini"));
        assert_eq!(known_voice("moss", "Trump"), "");
        assert_eq!(fixed_voice(&POCKET_VOICES[3]).name, "Bill Boerst");
    }

    #[test]
    fn kokoro_voice_languages() {
        assert_eq!(kokoro_lang("af_heart"), "en-US");
        assert_eq!(kokoro_lang("bm_george"), "en-GB");
        assert_eq!(kokoro_lang("zf_xiaoxiao"), "zh-CN");
    }
}

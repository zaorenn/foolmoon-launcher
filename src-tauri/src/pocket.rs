//! Kyutai's Pocket TTS as its own small program (pocket-tts.exe, no Python): a natural voice made on two processor
//! threads, about ten times faster than it is spoken, in some 230 MB. A model is loaded in half a second and takes no
//! processor time while it waits. Turkish comes from alperiox/pocket-tts-turkish, which also clones a voice from a clip.

use crate::Lock;
use sha2::{Digest, Sha256};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::AppHandle;

const NO_WINDOW: u32 = 0x0800_0000;
const ZIP: &str = "https://github.com/kyutai-labs/pocket-tts/releases/download/v4.0.1/pocket-tts-3.3.0-x86_64-pc-windows-msvc.zip";
const ZIP_SHA: &str = "98753041f2e65744b989776f87bccb93f1f574a08afe1890c5427ec94cd6309c";
const TR: &str = "https://huggingface.co/alperiox/pocket-tts-turkish/resolve/13d9b4ad051ce9d5ef5bfb8af9724be01ad2fd31";
/// The Turkish model's files, each as it was tested.
const TR_FILES: [(&str, &str); 3] = [
    ("tokenizer.json", "abd4272fd33108095272c2658121427dbcb758e965e7c63e0b514149e213e619"),
    ("turkish_6l.yaml", "f926ae771dcd90c2e9d2bc3e226fe5d06b774d9f9bca9c3e62aeb251ea93c1a1"),
    ("model.safetensors", "2aec0b6b675ee0c368e2a9692b63c74dec9ddb426a182d8a93df163e27de20e7"),
];
/// Recordings of the built-in voices, which the Turkish model clones (its maker gives none of its own).
const RECORDED: &str = "hf://kyutai/tts-voices/";
const RECORDED_AT: &str = "323332d33f997de8394f24a193e1a76df720e01a";

/// The languages it speaks: (code, the program's name for it, the voice it is shown with).
const LANGS: [(&str, &str, &str); 8] = [
    ("en", "english", "alba"), ("tr", "", "alba"), ("fr", "french", "estelle"), ("de", "german", "juergen"), ("pt", "portuguese", "rafael"),
    ("it", "italian", "giovanni"), ("es", "spanish", "lola"), ("nl", "dutch", "daan"),
];

/// It is loaded only around the time it speaks: gone this long after the last word,
const AFTER: Duration = Duration::from_secs(3);
/// and this long after it was made ready for an answer that was not spoken.
const WAITS: Duration = Duration::from_secs(45);

/// How much of a recording the voice is learned from.
const CLIP_SECS: u32 = 12;

pub fn speaks(lang: &str) -> bool {
    LANGS.iter().any(|l| l.0 == lang)
}

/// The program is built for processors with AVX2 (since 2013).
pub fn runs_here() -> bool {
    cfg!(target_arch = "x86_64") && is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma") && is_x86_feature_detected!("bmi2")
}

fn dir() -> PathBuf {
    crate::voice::dir().join("pocket")
}

fn exe() -> PathBuf {
    dir().join("pocket-tts.exe")
}

pub fn installed() -> bool {
    exe().is_file() && LANGS.iter().any(|l| ready(l.0))
}

/// Is the model of `lang` on disk, whole?
pub fn ready(lang: &str) -> bool {
    dir().join(format!("ready-{lang}")).is_file()
}

fn whole(file: &Path, sha: &str) -> bool {
    let Ok(mut f) = std::fs::File::open(file) else { return false };
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        match std::io::Read::read(&mut f, &mut buf) {
            Ok(0) => break,
            Ok(n) => h.update(&buf[..n]),
            Err(_) => return false,
        }
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() == sha
}

pub type Get<'a> = &'a dyn Fn(&str, &Path) -> Result<u64, String>;

pub fn fetch(get: Get, url: &str, to: &Path, sha: &str) -> Result<(), String> {
    if whole(to, sha) {
        return Ok(());
    }
    get(url, to)?;
    if whole(to, sha) {
        return Ok(());
    }
    let _ = std::fs::remove_file(to);
    Err(crate::tools::t("İnen dosya bozuk geldi; yeniden dene.", "The download came damaged; try again."))
}

fn command() -> Command {
    let mut c = Command::new(exe());
    if crate::veil::closed() {
        c.env("HF_HUB_OFFLINE", "1");
    }
    c.env("HF_HOME", dir().join("hf"))
        // nothing of the user's is sent along, not even a key another program left on this PC
        .env("HF_HUB_DISABLE_IMPLICIT_TOKEN", "1")
        .env_remove("HF_TOKEN")
        .env("RAYON_NUM_THREADS", "2")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(NO_WINDOW);
    c
}

/// The arguments that pick the model of `lang`.
fn model(lang: &str) -> Vec<String> {
    match LANGS.iter().find(|l| l.0 == lang) {
        Some((_, name, _)) if !name.is_empty() => vec!["--language".into(), name.to_string()],
        _ => vec!["--config".into(), dir().join("tr").join("local.yaml").display().to_string()],
    }
}

/// Runs the program to its end, or until the install is cancelled.
fn run(mut c: Command, limit: Duration) -> Result<(), String> {
    let mut child = c.spawn().map_err(|e| e.to_string())?;
    crate::engine::tie_to_app(&child);
    let end = Instant::now() + limit;
    loop {
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) if s.success() => return Ok(()),
            Some(_) => return Err("Pocket TTS failed".into()),
            None if crate::components::cancelled() || Instant::now() > end => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(if crate::components::cancelled() { "cancelled".into() } else { "Pocket TTS took too long".into() });
            }
            None => std::thread::sleep(Duration::from_millis(50)),
        }
    }
}

/// Brings the program and the model of `lang`, and has it say a word.
pub fn install(app: &AppHandle, lang: &str) -> Result<(), String> {
    bring(&|url, to| crate::components::download(app, "pocket", url, to), &|m| crate::voice::progress(app, "pocket", m), lang)
}

fn bring(get: Get, says: &dyn Fn(&str), lang: &str) -> Result<(), String> {
    if !runs_here() {
        return Err(crate::tools::t("Pocket TTS, AVX2 bilen bir işlemci ister; bu bilgisayarda Piper'ı kullan.", "Pocket TTS needs a processor with AVX2; use Piper on this PC."));
    }
    static ONE: Mutex<()> = Mutex::new(());
    let _one = ONE.guard();
    let lang = if speaks(lang) { lang } else { "en" };
    if ready(lang) && exe().is_file() {
        return Ok(());
    }
    let d = dir();
    std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
    // its older self here was a Python program of its own, about 2 GB
    for old in ["venv", "models"] {
        let _ = std::fs::remove_dir_all(d.join(old));
    }
    if !exe().is_file() {
        let (zip, bin) = (d.join("pocket.zip"), d.join("bin"));
        fetch(get, ZIP, &zip, ZIP_SHA)?;
        let r = crate::components::unzip(&zip, &bin);
        let _ = std::fs::remove_file(&zip);
        r?;
        let from = crate::components::find_exe(&bin, "pocket-tts.exe", 2).ok_or("pocket-tts.exe missing from the download")?;
        std::fs::rename(from, exe()).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_dir_all(&bin);
    }
    if lang == "tr" {
        let to = d.join("tr");
        std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
        for (f, sha) in TR_FILES {
            fetch(get, &format!("{TR}/{f}"), &to.join(f), sha)?;
        }
        let here = to.display().to_string().replace('\\', "/");
        let y = std::fs::read_to_string(to.join("turkish_6l.yaml")).map_err(|e| e.to_string())?;
        std::fs::write(to.join("local.yaml"), local(&y, &here)).map_err(|e| e.to_string())?;
    }
    // (any other model the program fetches by itself, at the version it was made with)
    says(&crate::tools::t("Ses modeli hazırlanıyor…", "Getting the voice model ready…"));
    prepare(lang)?;
    once_only(&d.join("hf").join("hub"));
    std::fs::write(d.join(format!("ready-{lang}")), b"1").map_err(|e| e.to_string())
}

/// The model's description with its files taken from `here`, quoted: a user's folder may hold any letter.
fn local(yaml: &str, here: &str) -> String {
    yaml.lines()
        .map(|l| match l.split_once("hf://alperiox/pocket-tts-turkish/") {
            Some((head, file)) => format!("{head}'{}/{}'\n", here.replace('\'', "''"), file.trim()),
            None => format!("{l}\n"),
        })
        .collect()
}

/// The downloads are kept twice where Windows gives no links (most PCs): the spare copy goes.
fn once_only(hub: &Path) {
    fn linked(d: &Path) -> bool {
        std::fs::read_dir(d).into_iter().flatten().flatten().any(|e| e.file_type().is_ok_and(|t| t.is_symlink() || t.is_dir() && linked(&e.path())))
    }
    for repo in std::fs::read_dir(hub).into_iter().flatten().flatten().map(|e| e.path()) {
        if repo.join("snapshots").is_dir() && !linked(&repo.join("snapshots")) {
            let _ = std::fs::remove_dir_all(repo.join("blobs"));
        }
    }
}

fn prepare(lang: &str) -> Result<(), String> {
    let voice = voice_for("", lang)?;
    let out = dir().join("try.wav");
    let mut c = command();
    c.args(["generate", "-q", "--quantize", "--text", if lang == "tr" { "Merhaba." } else { "Hello." }, "--voice"]).arg(&voice).args(model(lang)).arg("--output-path").arg(&out);
    let r = run(c, Duration::from_secs(1800));
    let _ = std::fs::remove_file(&out);
    r
}

/// Where the recording of a built-in voice is. All of them are CC BY 4.0 or CC0; those with none like that take the first.
fn recording(voice: &str) -> &'static str {
    match voice {
        "anna" => "vctk/p228_023_enhanced.wav",
        "azelma" => "vctk/p303_023_enhanced.wav",
        "charles" => "vctk/p254_023_enhanced.wav",
        "eponine" => "vctk/p262_023_enhanced.wav",
        "eve" => "vctk/p361_023_enhanced.wav",
        "fantine" => "vctk/p244_023_enhanced.wav",
        "george" => "vctk/p315_023_enhanced.wav",
        "jane" => "vctk/p339_023_enhanced.wav",
        "mary" => "vctk/p333_023_enhanced.wav",
        "michael" => "vctk/p360_023_enhanced.wav",
        "paul" => "vctk/p259_023_enhanced.wav",
        "vera" => "vctk/p229_023_enhanced.wav",
        "bill_boerst" => "voice-zero/bill_boerst.wav",
        "caro_davy" => "voice-zero/caro_davy.wav",
        "peter_yearsley" => "voice-zero/peter_yearsley.wav",
        "stuart_bell" => "voice-zero/stuart_bell.wav",
        "javert" => "voice-donations/Butter.wav",
        "marius" => "voice-donations/Selfie.wav",
        "estelle" => "unmute-prod-website/developpeuse-3.wav",
        _ => "alba-mackenna/casual.wav",
    }
}

/// The first `secs` seconds of an Ogg file (Vorbis or Opus), which Windows does not open on every PC: the file is a row of
/// pages, each telling the time it ends at, so it is cut between two of them.
fn ogg_start(b: &[u8], secs: u32) -> Option<&[u8]> {
    let (mut at, mut rate) = (0, 0u64);
    while let Some(head) = b.get(at..at + 27).filter(|h| h.starts_with(b"OggS")) {
        let table = b.get(at + 27..at + 27 + head[26] as usize)?;
        let body = at + 27 + table.len();
        let end = body + table.iter().map(|&n| n as usize).sum::<usize>();
        if at == 0 {
            rate = match b.get(body..body + 16)? {
                h if h.starts_with(b"OpusHead") => 48_000,
                h if h.starts_with(b"\x01vorbis") => u32::from_le_bytes(h[12..16].try_into().ok()?).into(),
                _ => return None,
            };
        }
        let time = i64::from_le_bytes(head[6..14].try_into().ok()?);
        if time >= 0 && time as u64 > u64::from(secs) * rate {
            return b.get(..end).or(Some(b));
        }
        at = end;
    }
    (rate > 0).then_some(b)
}

/// The name a clip's learned voice is kept under: another recording, even in the same place, gets another.
fn clip_name(clip: &str) -> Result<String, String> {
    let m = std::fs::metadata(clip).map_err(|e| e.to_string())?;
    let when = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis());
    let id = Sha256::digest(format!("{clip}|{}|{when}", m.len()).as_bytes()).iter().take(10).map(|b| format!("{b:02x}")).collect::<String>();
    Ok(format!("clip-{id}"))
}

/// A clip is about to be deleted: what was learned from it goes too.
pub fn forget(clip: &str) {
    if let Ok(name) = clip_name(clip) {
        let _ = std::fs::remove_file(dir().join("tr").join("voices").join(format!("{name}.safetensors")));
    }
}

/// What to give the program as the voice. Turkish clones: a clip of the user's, or the recording of a built-in voice; what it
/// learned is kept, so this is done once. The other languages have the built-in voices alone.
fn voice_for(voice: &str, lang: &str) -> Result<String, String> {
    let clip = Path::new(voice).is_absolute();
    let home = LANGS.iter().find(|l| l.0 == lang).map_or("alba", |l| l.2);
    if lang != "tr" {
        return Ok(if voice.is_empty() || clip { home.into() } else { voice.into() });
    }
    let (from, name) = if clip {
        (voice.to_string(), clip_name(voice)?)
    } else {
        (format!("{RECORDED}{}@{RECORDED_AT}", recording(voice)), if voice.is_empty() { home.into() } else { voice.to_string() })
    };
    let to = dir().join("tr").join("voices");
    let file = to.join(format!("{name}.safetensors"));
    if !file.is_file() {
        std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
        // under another name until it is whole
        let ogg = clip && from.to_lowercase().ends_with(".ogg");
        let (part, cut) = (to.join(format!("new-{name}.safetensors")), to.join(format!("cut-{name}.{}", if ogg { "ogg" } else { "wav" })));
        // more than some fifteen seconds of a recording, and the model says nothing that can be understood
        let short = || match std::fs::read(&from).ok().and_then(|b| ogg_start(&b, CLIP_SECS).map(<[u8]>::to_vec)) {
            Some(b) => std::fs::write(&cut, b).map_err(|e| e.to_string()),
            None => crate::remake::opening(Path::new(&from), &cut, CLIP_SECS),
        };
        let from = match clip.then(short) {
            Some(Ok(())) => cut.display().to_string(),
            Some(Err(e)) => {
                crate::logs::write("foolmoon", &format!("Pocket TTS: the clip is taken as it is ({e})"));
                from
            }
            None => from,
        };
        let mut c = command();
        c.arg("export-voice").arg("-q").arg(&from).arg(&part).args(model(lang));
        let r = run(c, Duration::from_secs(120)).and_then(|_| std::fs::rename(&part, &file).map_err(|e| e.to_string()));
        let _ = std::fs::remove_file(&part);
        let _ = std::fs::remove_file(&cut);
        r?;
    }
    Ok(file.display().to_string())
}

/// The program, loaded with one language and one voice.
struct Server {
    lang: String,
    voice: String,
    child: Child,
    port: u16,
    used: Instant,
    /// It has said something since it was loaded.
    spoke: bool,
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

static SERVER: Mutex<Option<Server>> = Mutex::new(None);

pub fn stop() {
    SERVER.guard().take();
}

pub fn running() -> bool {
    SERVER.guard().is_some()
}

/// Time to let it go? Not while a sentence of it still plays: the next one is made meanwhile.
fn over(spoke: bool, quiet: Duration, playing: bool) -> bool {
    !playing && quiet > if spoke { AFTER } else { WAITS }
}

/// Lives as long as the program it watches, and ends it once it has nothing more to say. The next sentence starts it again, in
/// about a second at the most. ("Never" in Settings keeps it.)
fn watch(port: u16) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        let playing = crate::tts::busy();
        let keep = crate::res::idle().is_none();
        let mut slot = match SERVER.try_lock() {
            Ok(s) => s,
            Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
            Err(std::sync::TryLockError::WouldBlock) => continue, // it is making a sentence
        };
        let Some(s) = slot.as_mut().filter(|s| s.port == port) else { return };
        if playing {
            s.used = Instant::now();
        } else if !keep && over(s.spoke, s.used.elapsed(), playing) {
            *slot = None;
            return;
        }
    });
}

fn agent(limit: Duration) -> ureq::Agent {
    ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(limit)).proxy(None).build().into()
}

fn start(lang: &str, voice: &str) -> Result<Server, String> {
    // a free port of this PC alone, a new one each time
    let port = std::net::TcpListener::bind("127.0.0.1:0").and_then(|l| l.local_addr()).map_err(|e| e.to_string())?.port();
    let mut c = command();
    c.args(["serve", "--quantize", "--host", "127.0.0.1", "--port", &port.to_string(), "--default-voice", voice]).args(model(lang));
    let child = c.spawn().map_err(|e| e.to_string())?;
    crate::engine::tie_to_app(&child);
    let mut s = Server { lang: lang.into(), voice: voice.into(), child, port, used: Instant::now(), spoke: false };
    let end = Instant::now() + Duration::from_secs(60);
    let a = agent(Duration::from_secs(2));
    loop {
        if a.get(format!("http://127.0.0.1:{port}/health")).call().is_ok() {
            return Ok(s);
        }
        if s.child.try_wait().ok().flatten().is_some() {
            return Err("Pocket TTS could not start".into());
        }
        if Instant::now() > end {
            return Err("Pocket TTS took too long to start".into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Loads the model and the voice, so the first sentence does not wait for them.
pub fn warm(voice: &str, lang: &str) -> Result<(), String> {
    with(voice, lang, |_| Ok(()))
}

fn with<T>(voice: &str, lang: &str, f: impl FnOnce(&mut Server) -> Result<T, String>) -> Result<T, String> {
    if !ready(lang) {
        return Err(crate::tools::t("Bu dilin ses modeli iniyor. Gelene kadar yanıtı yazıyla gösteriyorum.", "The voice model of this language is on its way. Until it is here, the answer is only written."));
    }
    let mut slot = SERVER.guard();
    let voice = voice_for(voice, lang)?;
    let same = slot.as_mut().is_some_and(|s| s.lang == lang && s.voice == voice && s.child.try_wait().is_ok_and(|x| x.is_none()));
    if !same {
        *slot = None;
        let s = start(lang, &voice)?;
        watch(s.port);
        *slot = Some(s);
    }
    let s = slot.as_mut().ok_or("no server")?;
    let r = f(s);
    s.used = Instant::now();
    if r.is_err() {
        *slot = None; // whatever it was, the next sentence gets a fresh one
    }
    r
}

/// The words as the program is given them. It makes the first letter a capital, the English way: a Turkish "i" becomes an "I", which
/// the voice does not know, and "indirme bitti" came out as "Delta bitti". With a breath before it the letter stays as it is.
fn as_read(text: &str, lang: &str) -> String {
    if lang != "tr" {
        return text.to_string();
    }
    let t = crate::tr_words::read(text);
    let t = t.trim_start();
    if t.starts_with(['i', 'ı']) { format!("... {t}") } else { t.to_string() }
}

/// How a stream begins: the header of a WAV, then 24000 mono 16-bit samples a second.
pub const HEAD: usize = 44;
pub const RATE: u32 = 24_000;

/// Says `text` piece by piece: `more` gets the sound as it is made, and tells whether to go on.
pub fn stream(text: &str, voice: &str, lang: &str, more: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), String> {
    use std::io::Read;
    let text = as_read(text, lang);
    let limit = Duration::from_secs((15 + text.chars().count() as u64 / 5).min(180));
    with(voice, lang, |s| {
        s.spoke = true;
        let r = agent(limit).post(format!("http://127.0.0.1:{}/tts", s.port)).send_form([("text", text.as_str())]).map_err(|e| e.to_string())?;
        let mut from = r.into_body().into_reader();
        let mut head = [0u8; HEAD];
        from.read_exact(&mut head).map_err(|e| e.to_string())?;
        if &head[..4] != b"RIFF" || &head[36..40] != b"data" || head[24..28] != RATE.to_le_bytes() {
            return Err("no audio".into());
        }
        let (mut buf, mut any) = ([0u8; 4800], false);
        loop {
            match from.read(&mut buf).map_err(|e| e.to_string())? {
                0 if any => return Ok(()),
                0 => return Err("no audio".into()),
                n if !more(&buf[..n]) => return Ok(()),
                _ => any = true,
            }
        }
    })
}

/// Writes `text`, said by `voice` in `lang`, to `out` as a WAV.
pub fn say(text: &str, voice: &str, lang: &str, out: &Path) -> Result<(), String> {
    let text = as_read(text, lang);
    let limit = Duration::from_secs((15 + text.chars().count() as u64 / 5).min(180));
    let mut wav = with(voice, lang, |s| {
        s.spoke = true;
        let mut r = agent(limit).post(format!("http://127.0.0.1:{}/tts", s.port)).send_form([("text", text.as_str())]).map_err(|e| e.to_string())?;
        r.body_mut().with_config().limit(256 << 20).read_to_vec().map_err(|e| e.to_string())
    })?;
    sized(&mut wav)?;
    std::fs::write(out, wav).map_err(|e| e.to_string())
}

/// The program streams its sound, so the header cannot know the length: written in here, or players take it for hours.
fn sized(wav: &mut [u8]) -> Result<(), String> {
    if wav.len() <= 44 || &wav[..4] != b"RIFF" || &wav[36..40] != b"data" {
        return Err("no audio".into());
    }
    let n = wav.len() as u32;
    wav[4..8].copy_from_slice(&(n - 8).to_le_bytes());
    wav[40..44].copy_from_slice(&(n - 44).to_le_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Everything for real: the downloads, the Turkish voice, a clone, English beside it, and the server going away.
    /// APPDATA=<an empty folder> FM_CLIPS=<recordings, ;> FM_OUT=<folder> cargo test --lib pocket_for_real -- --ignored --nocapture
    #[test]
    #[ignore]
    fn pocket_for_real() {
        let get = |from: &str, to: &Path| crate::components::fetch(from, to, &Default::default(), &mut |_, _| ());
        let out = PathBuf::from(std::env::var("FM_OUT").unwrap());
        for l in ["tr", "en"] {
            let t = Instant::now();
            bring(&get, &|m| println!("{m}"), l).unwrap();
            println!("{l} here in {:?}", t.elapsed());
        }
        assert!(installed() && ready("tr") && !ready("de"));
        assert!(say("Hallo", "", "de", &out.join("x.wav")).is_err());
        let one = |name: &str, text: &str, voice: &str, lang: &str| {
            let t = Instant::now();
            let to = out.join(format!("{name}.wav"));
            let r = say(text, voice, lang, &to);
            println!("{name}: {:?} in {:?}, {:?} ms of sound", r, t.elapsed(), crate::voice::wav_ms(&to));
            r.is_ok()
        };
        assert!(one("tr1", "Sesi %30'a indirdim.", "", "tr"));
        assert!(one("tr2", "Saat 14:30, akşam 7'de toplantınız var.", "", "tr"));
        assert!(one("tr3", "Diskte 9,4 GB boş yer kaldı. İSTANBUL'da hava 12°C.", "michael", "tr"));
        assert!(one("en1", "I turned the volume down to 30%.", "", "en"));
        assert!(one("long", &"Bugün hava çok güzel, dışarı çıkıp biraz yürüyelim. ".repeat(12), "", "tr"));
        let cut = out.join("cut.wav");
        for (i, c) in std::env::var("FM_CLIPS").unwrap_or_default().split(';').filter(|c| !c.is_empty()).enumerate() {
            let r = crate::remake::opening(Path::new(c), &cut, CLIP_SECS);
            println!("{c}: {r:?}, {:?} ms", crate::voice::wav_ms(&cut));
            one(&format!("clone{i}"), "Işıkları kapattım, iyi geceler.", c, "tr");
            one(&format!("clone{i}b"), "Zamanlayıcı kuruldu: 5 dakika.", c, "tr");
            forget(c);
        }
        assert!(!std::fs::read_dir(dir().join("tr/voices")).unwrap().flatten().any(|f| f.file_name().to_string_lossy().contains("clip-")));
        stop();
    }

    /// It leaves by itself, with a language that is already on this PC. APPDATA=<a folder with app.foolmoon/bin/tts/pocket in it>
    /// cargo test --lib pocket_leaves_for_real -- --ignored --nocapture
    #[test]
    #[ignore]
    fn pocket_leaves_for_real() {
        let to = std::env::temp_dir().join("foolmoon-pocket.wav");
        let one = |what: &str| {
            let t = Instant::now();
            say("Toplantı cuma günü saat ona alındı.", "", "tr", &to).unwrap();
            println!("{what}: {:?}", t.elapsed());
        };
        one("cold");
        assert!(running());
        std::thread::sleep(AFTER - Duration::from_secs(1));
        one("while it is still here");
        std::thread::sleep(AFTER + Duration::from_secs(3));
        assert!(!running());
        warm("", "tr").unwrap();
        std::thread::sleep(AFTER + Duration::from_secs(3));
        assert!(running()); // made ready, the answer is still on its way
        one("made ready before");
        std::thread::sleep(AFTER + Duration::from_secs(3));
        assert!(!running());
        let _ = std::fs::remove_file(to);
    }

    #[test]
    fn a_first_letter_the_program_would_spoil_is_kept() {
        assert_eq!(as_read("İndirme bitti.", "tr"), "... indirme bitti.");
        assert_eq!(as_read("Işıkları kapattım.", "tr"), "... ışıkları kapattım.");
        assert_eq!(as_read("Tamam, 5 dakika.", "tr"), "Tamam, beş dakika.");
        assert_eq!(as_read("I did it.", "en"), "I did it.");
    }

    #[test]
    fn it_goes_when_it_has_nothing_more_to_say() {
        let s = Duration::from_secs;
        assert!(over(true, s(4), false) && !over(true, s(2), false));
        assert!(!over(true, s(600), true)); // a long sentence still plays
        assert!(!over(false, s(20), false) && over(false, s(46), false)); // made ready, and nothing came
    }

    #[test]
    fn an_ogg_is_cut_between_pages() {
        let page = |time: i64, body: &[u8]| {
            let mut p = b"OggS\0\0".to_vec();
            p.extend(time.to_le_bytes());
            p.extend([0u8; 12]);
            p.extend([1, body.len() as u8]);
            p.extend(body);
            p
        };
        let mut f = page(0, b"OpusHead\x01\x01\0\0\0\0\0\0\0\0\0");
        let head = f.len();
        for s in 1..=30 {
            f.extend(page(s * 48_000, &[7; 50]));
        }
        assert_eq!(ogg_start(&f, 12).unwrap().len(), head + 13 * 78);
        assert_eq!(ogg_start(&f, 60).unwrap().len(), f.len());
        assert_eq!(ogg_start(&f[..head + 100], 60).unwrap().len(), head + 100);
        assert!(ogg_start(b"RIFF", 12).is_none() && ogg_start(b"OggS", 12).is_none() && ogg_start(&page(0, &[0; 40]), 12).is_none());
    }

    #[test]
    fn the_header_gets_its_length() {
        let mut w = b"RIFF\xff\xff\xff\xffWAVEfmt \x10\0\0\0\x01\0\x01\0\xc0\x5d\0\0\x80\xbb\0\0\x02\0\x10\0data\xff\xff\xff\xff".to_vec();
        assert!(sized(&mut w.clone()).is_err());
        w.extend([0u8; 480]);
        sized(&mut w).unwrap();
        assert_eq!((&w[4..8], &w[40..44]), (&516u32.to_le_bytes()[..], &480u32.to_le_bytes()[..]));
        assert!(sized(&mut [0u8; 100]).is_err());
    }

    #[test]
    fn the_description_points_at_this_pc() {
        let y = local("weights_path: hf://alperiox/pocket-tts-turkish/model.safetensors\n  dtype: float32", "C:/Users/O'Neil Şen/tr");
        assert_eq!(y, "weights_path: 'C:/Users/O''Neil Şen/tr/model.safetensors'\n  dtype: float32\n");
    }

    #[test]
    fn a_language_has_a_voice() {
        assert!(speaks("tr") && speaks("en") && !speaks("ja") && !speaks(""));
        assert_eq!(voice_for("", "de").unwrap(), "juergen");
        assert_eq!(voice_for("C:\\clip.wav", "en").unwrap(), "alba");
        assert_eq!(voice_for("marius", "en").unwrap(), "marius");
    }
}

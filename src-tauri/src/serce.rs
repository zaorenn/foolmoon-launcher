//! Serçe: one voice for Turkish, English and sentences of both, changing language in the middle of a word ("settings'i açtım"). A small
//! program of its own beside FoolMoon (native/serce, made from Serçe's code) speaks a sentence and is gone, so it takes nothing while it
//! waits. Measured here (Whisper's and another recogniser's letters wrong, on 42 sentences): Turkish 2%, English 2%, mixed 6%, where
//! Pocket's Turkish voice had 3%, 22% and 9%; a sentence of three to four seconds takes 0.2 to 0.4 s on one core, loading included.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The model and its voices, as they were on the day they were measured. CC BY 4.0.
const FROM: &str = "https://huggingface.co/aliemresenel/serce/resolve/a84eb2a07a5fefa201feeaf5c42c6f7a2698cf7a";
const FILES: [(&str, &str); 6] = [
    ("serce.weights", "db67969acded8a09553a396822b3cabd8f948e556dbd6182d91b5c6d80d45c5a"),
    ("lexicon.tsv", "65d8b84ac41e93001c6c447fbc462db5593bda7942f3f415e35ca815978fdd21"),
    ("voices/woman-1.bin", "5b525dd90e1ec91cc11ac83f960c7548b4587193b10c3e24d49c2b2abe38fa15"),
    ("voices/woman-2.bin", "74a695030221b24004d1c5cf6ba2605fee86057f6854f25496af0ba182b16130"),
    ("voices/woman-3.bin", "e2900def3f85873c6ad1fa114b56e7e296aaa9c03bc56d0040c892bf7860d396"),
    ("voices/man-1.bin", "4dd03acf8b9a9438ea376cbb40bc36a911e4bcb54eff598d2df98b8dad58c024"),
];
pub const VOICES: [(&str, &str); 4] = [("woman-1", "female"), ("woman-2", "female"), ("woman-3", "female"), ("man-1", "male")];
const RATE: u32 = 24_000;

fn dir() -> PathBuf {
    crate::voice::dir().join("serce")
}

/// Beside FoolMoon in `find\`, where the installer puts the small programs, or where SERCE_EXE says.
fn exe() -> Option<PathBuf> {
    let p = std::env::var_os("SERCE_EXE").map(PathBuf::from).or_else(|| Some(std::env::current_exe().ok()?.parent()?.join("find").join("serce.exe")))?;
    p.is_file().then_some(p)
}

pub fn installed() -> bool {
    dir().join("ready").is_file() && exe().is_some()
}

pub fn install(app: &tauri::AppHandle) -> Result<(), String> {
    bring(&|url, to| crate::components::download(app, "serce", url, to))
}

fn bring(get: crate::pocket::Get) -> Result<(), String> {
    if !crate::pocket::runs_here() {
        return Err(crate::tools::t("Serçe, AVX2 bilen bir işlemci ister; bu bilgisayarda Piper'ı kullan.", "Serçe needs a processor with AVX2; use Piper on this PC."));
    }
    let d = dir();
    std::fs::create_dir_all(d.join("voices")).map_err(|e| e.to_string())?;
    for (f, sha) in FILES {
        crate::pocket::fetch(get, &format!("{FROM}/{f}"), &d.join(f), sha)?;
    }
    speak("Merhaba.", "", 1.0)?;
    std::fs::write(d.join("ready"), b"1").map_err(|e| e.to_string())
}

/// Its sound, 24 kHz 16-bit mono.
fn speak(text: &str, voice: &str, speed: f64) -> Result<Vec<u8>, String> {
    use std::os::windows::process::CommandExt;
    let voice = if voice.is_empty() { VOICES[0].0 } else { voice };
    // (from its own folder: its C library cannot open a path with every letter a user's name may have)
    let mut child = Command::new(exe().ok_or("serce.exe is missing")?)
        .args(["serce.weights", voice, &format!("{:.2}", speed.clamp(0.5, 2.0))])
        .current_dir(dir())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(|e| e.to_string())?;
    crate::engine::tie_to_app(&child);
    if let Some(mut i) = child.stdin.take() {
        let _ = i.write_all(text.replace('\n', " ").as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if !out.status.success() || out.stdout.len() < 2 {
        return Err("Serçe did not speak".into());
    }
    Ok(out.stdout)
}

pub fn say(text: &str, voice: &str, speed: f64, to: &Path) -> Result<(), String> {
    let pcm = speak(text, voice, speed)?;
    let n = pcm.len() as u32;
    let mut w = b"RIFF".to_vec();
    w.extend((36 + n).to_le_bytes());
    w.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    w.extend(RATE.to_le_bytes());
    w.extend((RATE * 2).to_le_bytes());
    w.extend(b"\x02\0\x10\0data");
    w.extend(n.to_le_bytes());
    w.extend(pcm);
    std::fs::write(to, w).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Downloads the model into the test's own folder (APPDATA) and speaks a sentence of both languages with every voice. SERCE_EXE
    /// says where the program is.
    #[test]
    #[ignore]
    fn it_speaks_two_languages_in_one_sentence() {
        bring(&|url, to| {
            let mut r = crate::components::agent().get(url).call().map_err(|e| e.to_string())?;
            std::io::copy(&mut r.body_mut().as_reader(), &mut std::fs::File::create(to).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
        })
        .unwrap();
        assert!(installed());
        let out = std::env::temp_dir().join("serce-try.wav");
        for (v, _) in VOICES {
            let t = std::time::Instant::now();
            say("Chrome'da settings'i açtım, saat 14:30'da meeting var.", v, 1.0, &out).unwrap();
            let ms = crate::voice::wav_ms(&out).unwrap();
            println!("{v}: {ms} ms of speech in {} ms", t.elapsed().as_millis());
            assert!((2500..9000).contains(&ms));
        }
        let (slow, fast) = (1.0, 1.5);
        say("Merhaba, nasılsın?", "", slow, &out).unwrap();
        let a = crate::voice::wav_ms(&out).unwrap();
        say("Merhaba, nasılsın?", "", fast, &out).unwrap();
        assert!(crate::voice::wav_ms(&out).unwrap() < a);
        let _ = std::fs::remove_file(out);
    }
}

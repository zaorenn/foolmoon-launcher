//! Files, friend to friend. Nothing moves until the receiver says yes, and the receiver's own PC
//! holds every limit: the size that was offered, the largest there may be, the free place on the
//! disk. A broken transfer goes on where it stopped, the whole is checked at the end, nothing is
//! opened, and Windows knows it came from outside.

use iroh::endpoint::{RecvStream, SendStream};
use std::path::{Path, PathBuf};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};

/// The largest file, straight between two PCs.
pub const LARGEST: u64 = 10 * 1024 * 1024 * 1024;
/// The largest through a helper server, which others share.
pub const LARGEST_HELPED: u64 = 25 * 1024 * 1024;
const STEP: usize = 64 * 1024;

/// Kinds that run, install or change something when they are opened.
const RISKY: &[&str] = &[
    "exe", "msi", "msix", "msixbundle", "appx", "appxbundle", "appinstaller", "bat", "cmd", "com", "scr", "pif", "ps1", "psm1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "reg", "lnk", "url",
    "jar", "dll", "sys", "cpl", "msc", "inf", "iso", "img", "vhd", "vhdx", "application", "gadget", "scf", "chm", "docm", "xlsm", "pptm", "xll", "one", "py", "sh", "ahk", "library-ms", "search-ms", "settingcontent-ms", "diagcab", "rdp",
];

pub fn risky(name: &str) -> bool {
    let n = name.trim_end_matches(['.', ' ']).to_ascii_lowercase();
    n.rsplit_once('.').is_some_and(|(_, e)| RISKY.contains(&e))
}

/// A name another PC sent, as a file of this one: only a name, never a place.
pub fn safe_name(s: &str) -> String {
    let s: String = crate::wire::text(s).replace('\n', " ");
    let last = s.rsplit(['/', '\\']).next().unwrap_or("");
    let s: String = last.chars().map(|c| if "<>:\"|?*".contains(c) { '_' } else { c }).collect();
    let s = s.trim_start().trim_end_matches(['.', ' ']);
    let (stem, ext) = match s.rsplit_once('.') {
        Some((a, b)) if !a.is_empty() && b.chars().count() <= 20 => (a, format!(".{b}")),
        _ => (s, String::new()),
    };
    let stem: String = stem.chars().take(120).collect();
    let stem = stem.trim();
    let base = stem.split('.').next().unwrap_or("").trim().to_ascii_uppercase();
    let device = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$") || (base.chars().count() == 4 && (base.starts_with("COM") || base.starts_with("LPT")));
    let stem = if stem.is_empty() { "file".to_string() } else if device { format!("_{stem}") } else { stem.to_string() };
    stem + &ext
}

/// A name in the folder nobody has yet: "photo.png", then "photo (2).png".
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let (stem, ext) = match name.rsplit_once('.') {
        Some((a, b)) if !a.is_empty() => (a, format!(".{b}")),
        _ => (name, String::new()),
    };
    (1..).map(|i| dir.join(if i == 1 { name.to_string() } else { format!("{stem} ({i}){ext}") })).find(|p| !p.exists()).unwrap()
}

/// Marks a file as one from outside, as a browser does, so Windows warns before it runs.
pub fn from_outside(path: &Path) {
    #[cfg(windows)]
    {
        let mut p = path.as_os_str().to_owned();
        p.push(":Zone.Identifier");
        let _ = std::fs::write(p, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    #[cfg(not(windows))]
    let _ = path;
}

/// When the file was last changed, to notice that it is another one by now.
pub fn stamp(path: &Path) -> Option<(u64, u64)> {
    let m = std::fs::metadata(path).ok()?;
    if !m.is_file() {
        return None;
    }
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as u64;
    Some((m.len(), t))
}

/// Sends a file from a byte on, then the fingerprint of the whole of it.
pub async fn send(path: &Path, size: u64, from: u64, out: &mut SendStream, mut moved: impl FnMut(u64)) -> Result<(), String> {
    let mut f = tokio::fs::File::open(path).await.map_err(|_| "missing")?;
    let (mut hash, mut at, mut b) = (blake3::Hasher::new(), 0u64, vec![0; STEP]);
    while at < size {
        let n = f.read(&mut b).await.map_err(|_| "missing")?;
        if n == 0 {
            return Err("changed".into());
        }
        let n = n.min((size - at) as usize);
        hash.update(&b[..n]);
        // what the other side already has is only read for the fingerprint
        let skip = from.saturating_sub(at).min(n as u64) as usize;
        if skip < n {
            out.write_all(&b[skip..n]).await.map_err(|_| "stopped")?;
        }
        at += n as u64;
        moved(at);
    }
    out.write_all(hash.finalize().as_bytes()).await.map_err(|_| "stopped")?;
    out.finish().map_err(|_| "stopped")?;
    let _ = out.stopped().await;
    Ok(())
}

/// Takes a file into `part`, after whatever is in it already. Never more than was offered. Gives the fingerprint of the whole.
pub async fn take(part: &Path, size: u64, from: u64, src: &mut RecvStream, mut moved: impl FnMut(u64)) -> Result<blake3::Hash, String> {
    let mut f = tokio::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(part).await.map_err(|_| "disk")?;
    let (mut hash, mut at, mut b) = (blake3::Hasher::new(), 0u64, vec![0; STEP]);
    while at < from {
        let want = STEP.min((from - at) as usize);
        let n = f.read(&mut b[..want]).await.map_err(|_| "disk")?;
        if n == 0 {
            return Err("disk".into());
        }
        hash.update(&b[..n]);
        at += n as u64;
    }
    f.set_len(from).await.map_err(|_| "disk")?;
    f.seek(std::io::SeekFrom::Start(from)).await.map_err(|_| "disk")?;
    while at < size {
        let want = STEP.min((size - at) as usize);
        let n = match src.read(&mut b[..want]).await {
            Ok(Some(n)) => n,
            _ => {
                let _ = f.flush().await;
                return Err("stopped".into());
            }
        };
        hash.update(&b[..n]);
        f.write_all(&b[..n]).await.map_err(|_| "disk")?;
        at += n as u64;
        moved(at);
    }
    f.sync_all().await.map_err(|_| "disk")?;
    drop(f);
    let mut sum = [0; 32];
    src.read_exact(&mut sum).await.map_err(|_| "stopped")?;
    let hash = hash.finalize();
    if blake3::Hash::from_bytes(sum) != hash {
        let _ = tokio::fs::remove_file(part).await;
        return Err("broken".into());
    }
    Ok(hash)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_from_outside_stays_a_name() {
        for (from, to) in [
            ("photo.png", "photo.png"),
            ("../../Startup/x.bat", "x.bat"),
            ("C:\\Windows\\system32\\a.dll", "a.dll"),
            ("a:b.txt", "a_b.txt"),
            ("con", "_con"),
            ("NUL.txt", "_NUL.txt"),
            ("com1.tar.gz", "_com1.tar.gz"),
            ("evil\u{202e}gnp.exe", "evilgnp.exe"),
            ("x.exe. . ", "x.exe"),
            ("..", "file"),
            ("", "file"),
            (".gitignore", ".gitignore"),
            ("çok güzel fotoğraf.jpeg", "çok güzel fotoğraf.jpeg"),
        ] {
            assert_eq!(safe_name(from), to, "{from}");
        }
        assert!(safe_name(&"a".repeat(400)).len() <= 120);
        assert!(safe_name(&format!("{}.pdf", "ğ".repeat(400))).ends_with(".pdf"));
    }

    #[test]
    fn what_can_run_is_pointed_out() {
        for n in ["a.exe", "A.EXE", "photo.jpg.scr", "x.lnk", "run.ps1 ", "a.bat."] {
            assert!(risky(n), "{n}");
        }
        for n in ["a.jpg", "exe", "notes.txt", "film.mp4", "a.exe.txt"] {
            assert!(!risky(n), "{n}");
        }
    }
}

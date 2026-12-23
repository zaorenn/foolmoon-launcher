//! What is let go on MoonCall or the notch to be sent, made into something that can be: a friend may take it only later, and by then
//! a file out of an archive, a browser or a mail program is long gone (it lies in the temporary folder, and whoever put it there
//! clears it away as soon as it was let go). Those get a place of their own first. A folder is packed into one file.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// More than this is not packed: it could not be sent.
const MOST: u64 = 10 * 1024 * 1024 * 1024;

fn home() -> PathBuf {
    let home = std::env::var("USERPROFILE").map(PathBuf::from).unwrap_or_else(|_| std::env::temp_dir());
    home.join("Downloads").join("MoonCall").join(if crate::tools::tr() { "Gönderilenler" } else { "Sent" })
}

/// Whether a file lies where nothing stays.
fn passing(p: &Path, temp: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().trim_start_matches(r"\\?\").replace('/', "\\").to_lowercase();
    let (p, t) = (low(p), low(temp));
    let t = t.trim_end_matches('\\');
    !t.is_empty() && p.starts_with(&format!("{t}\\"))
}

/// Gives what is only passing a place that stays. Done while it is let go: a moment later it can be gone.
pub fn keep(paths: &[PathBuf]) -> Vec<String> {
    // (the short form of the name, C:\Users\ABCDEF~1, is made long)
    let temp = std::env::temp_dir();
    let long = std::fs::canonicalize(&temp).unwrap_or_else(|_| temp.clone());
    paths.iter().map(|p| if passing(p, &temp) || passing(p, &long) { stay(p, &home()).unwrap_or_else(|| p.clone()) } else { p.clone() }).map(|p| p.display().to_string()).collect()
}

fn stay(p: &Path, dir: &Path) -> Option<PathBuf> {
    let name = p.file_name()?.to_str()?;
    std::fs::create_dir_all(dir).ok()?;
    if p.is_dir() {
        return pack(p, dir).ok();
    }
    let to = mooncall::files::free_name(dir, name);
    // the same file under a second name takes no time and no room; on another disk it is copied
    std::fs::hard_link(p, &to).or_else(|_| std::fs::copy(p, &to).map(drop)).ok()?;
    Some(to)
}

/// What is really offered for a path: the file itself, or a folder packed into one. The error is one of MoonCall's words.
pub fn ready(path: &str) -> Result<String, String> {
    let p = Path::new(path);
    if p.is_dir() {
        return pack(p, &home()).map(|p| p.display().to_string());
    }
    Ok(path.to_string())
}

/// Every file under a folder, with its name inside the archive. Links are not followed: they could lead anywhere.
fn under(dir: &Path, name: &str, out: &mut Vec<(PathBuf, String)>, sum: &mut u64) -> Result<(), String> {
    for e in std::fs::read_dir(dir).map_err(|_| "denied")?.flatten() {
        let Ok(kind) = e.file_type() else { continue };
        let inner = format!("{name}/{}", e.file_name().to_string_lossy());
        if kind.is_dir() {
            under(&e.path(), &inner, out, sum)?;
        } else if kind.is_file() {
            *sum += e.metadata().map(|m| m.len()).unwrap_or(0);
            if *sum > MOST {
                return Err("large".into());
            }
            out.push((e.path(), inner));
        }
    }
    Ok(())
}

fn pack(dir: &Path, into: &Path) -> Result<PathBuf, String> {
    let name = dir.file_name().map(|n| n.to_string_lossy().into_owned()).ok_or("folder")?;
    let (mut all, mut sum) = (Vec::new(), 0);
    under(dir, &name, &mut all, &mut sum)?;
    if all.is_empty() {
        return Err("empty".into());
    }
    std::fs::create_dir_all(into).map_err(|_| "disk")?;
    let to = mooncall::files::free_name(into, &format!("{name}.zip"));
    let made = write(&to, &all);
    if made.is_err() {
        let _ = std::fs::remove_file(&to);
    }
    made.map(|()| to).map_err(|_| "pack".to_string())
}

fn write(to: &Path, all: &[(PathBuf, String)]) -> std::io::Result<()> {
    let mut z = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(to)?));
    let mut b = vec![0; 256 * 1024];
    for (p, name) in all {
        // what is packed already is not packed again
        let kind = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let still = ["zip", "7z", "rar", "gz", "jpg", "jpeg", "png", "webp", "heic", "mp4", "mkv", "mov", "webm", "mp3", "m4a", "ogg", "flac", "docx", "xlsx", "pptx"].contains(&kind.as_str());
        let o = zip::write::SimpleFileOptions::default().compression_method(if still { zip::CompressionMethod::Stored } else { zip::CompressionMethod::Deflated }).compression_level(if still { None } else { Some(3) }).large_file(true);
        z.start_file(name.as_str(), o)?;
        let mut f = std::fs::File::open(p)?;
        loop {
            let n = f.read(&mut b)?;
            if n == 0 {
                break;
            }
            z.write_all(&b[..n])?;
        }
    }
    z.finish()?.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fm-giving-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn only_what_lies_in_the_temporary_folder_is_passing() {
        let t = Path::new(r"C:\Users\Ay\AppData\Local\Temp\");
        assert!(passing(Path::new(r"C:\Users\ay\AppData\Local\temp\7zO1\ay.png"), t));
        assert!(passing(Path::new(r"\\?\C:\Users\Ay\AppData\Local\Temp\x"), t));
        assert!(!passing(Path::new(r"C:\Users\Ay\AppData\Local\Temporary\x"), t));
        assert!(!passing(Path::new(r"D:\Resim\ay.png"), t));
    }

    #[test]
    fn a_file_that_is_cleared_away_after_it_was_let_go_is_still_there_to_send() {
        let (d, to) = (place("from"), place("to"));
        let f = d.join("ay.png");
        std::fs::write(&f, b"moon").unwrap();
        let kept = stay(&f, &to).unwrap();
        std::fs::remove_file(&f).unwrap();
        assert_eq!(std::fs::read(&kept).unwrap(), b"moon");
        let _ = (std::fs::remove_dir_all(&d), std::fs::remove_dir_all(&to));
    }

    #[test]
    fn a_folder_becomes_one_file_with_all_of_it_in_it() {
        let (d, to) = (place("folder").join("Tatil İzmir"), place("zip"));
        std::fs::create_dir_all(d.join("içinde")).unwrap();
        std::fs::write(d.join("a.txt"), b"bir").unwrap();
        std::fs::write(d.join("içinde").join("ş.jpg"), b"iki").unwrap();
        let p = pack(&d, &to).unwrap();
        assert_eq!(p.file_name().unwrap().to_str(), Some("Tatil İzmir.zip"));
        let mut z = zip::ZipArchive::new(std::fs::File::open(&p).unwrap()).unwrap();
        let mut s = String::new();
        z.by_name("Tatil İzmir/içinde/ş.jpg").unwrap().read_to_string(&mut s).unwrap();
        assert_eq!((z.len(), s.as_str()), (2, "iki"));
        std::fs::create_dir_all(to.join("boş")).unwrap();
        assert_eq!(pack(&to.join("boş"), &to).unwrap_err(), "empty");
        let _ = (std::fs::remove_dir_all(d.parent().unwrap()), std::fs::remove_dir_all(&to));
    }
}

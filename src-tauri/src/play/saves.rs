//! Copies of a game's saves, on this PC, and the way back to an older one. A copy is whole or it is not made; going back first copies
//! what is there now, and puts the old folder back when anything goes wrong on the way.

use super::{change, dir, find, kept, playing, Item};
use crate::games::norm;
use crate::tools::t;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// More than this is no save.
const LARGEST: u64 = 600 << 20;
const MOST: usize = 20_000;
/// Copies made by themselves, and those made before going back.
const KEEP: [(&str, usize); 2] = [("auto", 10), ("before", 3)];
/// What games put beside their saves that is not one.
const JUNK: [&str; 12] = ["cache", "caches", "crash", "crashes", "crashdumps", "crashpad", "log", "logs", "webcache", "shadercache", "gpucache", "temp"];

fn plain(s: &str) -> String {
    norm(s).replace(' ', "")
}

/// The folders in which programs keep things.
fn roots() -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    let docs = crate::tools::documents();
    let home = env("USERPROFILE");
    [Some(docs.join("My Games")), Some(docs), home.as_ref().map(|h| h.join("Saved Games")), env("APPDATA"), env("LOCALAPPDATA"), home.map(|h| h.join(r"AppData\LocalLow"))].into_iter().flatten().collect()
}

/// Folders of this game's name in `roots`, themselves or inside a publisher's folder. What the inner ones of a program are called is
/// not looked at. Pure but for the folders.
fn guess(roots: &[PathBuf], names: &[String]) -> Vec<PathBuf> {
    let dirs = |d: &Path| std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|e| e.path()).collect::<Vec<_>>();
    let is = |p: &Path| p.file_name().is_some_and(|n| names.contains(&plain(&n.to_string_lossy())));
    let mut out: Vec<PathBuf> = vec![];
    for r in roots {
        for d in dirs(r) {
            if is(&d) {
                out.push(d);
            } else {
                out.extend(dirs(&d).into_iter().filter(|p| is(p)));
            }
        }
    }
    let mut out: Vec<PathBuf> = out
        .into_iter()
        // an engine's own layout: only the saves of it, not what it can make again
        .map(|p| [r"Saved\SaveGames", "SaveGames", "Saves", "Save"].iter().map(|s| p.join(s)).find(|s| s.is_dir()).unwrap_or(p))
        .filter(|p| walk(p).is_ok_and(|w| !w.is_empty()))
        .collect();
    out.sort();
    out.dedup();
    // (Documents holds "My Games": the same folder is found once)
    let all = out.clone();
    out.retain(|p| !all.iter().any(|o| o != p && p.starts_with(o)));
    out
}

/// Every file of a folder as (path inside it, length, changed).
fn walk(d: &Path) -> Result<Vec<(PathBuf, u64, u64)>, String> {
    let (mut out, mut todo, mut sum) = (vec![], vec![PathBuf::new()], 0);
    while let Some(at) = todo.pop() {
        for e in std::fs::read_dir(d.join(&at)).map_err(|e| e.to_string())? {
            let e = e.map_err(|e| e.to_string())?;
            let (k, p) = (e.file_type().map_err(|e| e.to_string())?, at.join(e.file_name()));
            if k.is_dir() {
                if !JUNK.contains(&e.file_name().to_string_lossy().to_lowercase().as_str()) {
                    todo.push(p);
                }
            } else if k.is_file() {
                let m = e.metadata().map_err(|e| e.to_string())?;
                sum += m.len();
                out.push((p, m.len(), m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64)));
            }
            if sum > LARGEST || out.len() > MOST {
                return Err(t("Bu klasör bir oyun kaydı için çok büyük; kayıt klasörünü kendin seç.", "This folder is too large for a game's saves; choose the folder yourself."));
            }
        }
    }
    out.sort();
    Ok(out)
}

fn places(i: &Item) -> (Vec<PathBuf>, bool) {
    if let Some(p) = kept(|k| k.places.get(&i.id).cloned()).filter(|p| !p.is_empty()) {
        return (p, true);
    }
    let mut names: Vec<String> = [Some(i.name.clone()), i.dir.file_name().map(|n| n.to_string_lossy().into_owned())].into_iter().flatten().map(|n| plain(&n)).filter(|n| n.len() > 2 && n != "content").collect();
    names.dedup();
    let mut out = guess(&roots(), &names);
    if let Some(p) = i.id.strip_prefix("steam:").and_then(super::shops::steam_saves).filter(|p| walk(p).is_ok_and(|w| !w.is_empty())) {
        out.push(p);
    }
    (out, false)
}

fn home(id: &str) -> PathBuf {
    dir().join("saves").join(id.chars().map(|c| if c.is_ascii_alphanumeric() || "-_".contains(c) { c } else { '_' }).collect::<String>())
}

#[derive(Serialize, Deserialize, Default)]
struct Note {
    name: String,
    /// What was in it, to tell whether anything changed.
    mark: String,
    places: Vec<PathBuf>,
}

fn copies(id: &str) -> Vec<(String, u64, String, u64)> {
    let mut l: Vec<_> = std::fs::read_dir(home(id)).into_iter().flatten().flatten().filter_map(|e| {
        let f = e.file_name().to_string_lossy().into_owned();
        let (at, kind) = f.strip_suffix(".zip")?.split_once('-')?;
        Some((f.clone(), at.parse().ok()?, kind.to_string(), e.metadata().ok()?.len()))
    }).collect();
    l.sort_by_key(|x| std::cmp::Reverse(x.1));
    l
}
fn note(file: &Path) -> Option<Note> {
    let mut z = zip::ZipArchive::new(std::fs::File::open(file).ok()?).ok()?;
    let mut s = String::new();
    z.by_name("moonplay.json").ok()?.take(1 << 20).read_to_string(&mut s).ok()?;
    serde_json::from_str(&s).ok()
}

pub fn list(id: &str) -> Result<Value, String> {
    let i = find(id)?;
    let (p, own) = places(&i);
    let list: Vec<Value> = copies(id).into_iter().map(|(f, at, kind, size)| json!({"file": f, "at": at, "kind": kind, "size": size})).collect();
    Ok(json!({"places": p, "own": own, "list": list}))
}

/// Copies the saves. None: nothing changed since the last one.
pub fn copy(id: &str, kind: &str) -> Result<Option<String>, String> {
    let i = find(id)?;
    let (p, _) = places(&i);
    pack(&home(id), &i.name, &p, kind)
}

fn pack(home: &Path, name: &str, places: &[PathBuf], kind: &str) -> Result<Option<String>, String> {
    let mut all = vec![];
    let mut mark = blake3::Hasher::new();
    let there: Vec<PathBuf> = places.iter().filter(|p| p.is_dir()).cloned().collect();
    for (n, p) in there.iter().enumerate() {
        mark.update(p.to_string_lossy().as_bytes());
        for (f, len, at) in walk(p)? {
            mark.update(format!("|{}|{len}|{at}", f.display()).as_bytes());
            all.push((n, p.join(&f), f));
        }
    }
    if all.is_empty() {
        return Err(t("Bu oyunun kayıt klasörü bulunamadı. Klasörü kendin seçebilirsin.", "The folder this game saves in was not found. You can choose it yourself."));
    }
    let mark = mark.finalize().to_hex().to_string();
    let id_like = home.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let have = std::fs::read_dir(home).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "zip")).max();
    if have.and_then(|p| note(&p)).is_some_and(|n| n.mark == mark) {
        return Ok(None);
    }
    std::fs::create_dir_all(home).map_err(|e| e.to_string())?;
    let file = format!("{}-{kind}.zip", crate::notes::now());
    let half = home.join("half.tmp");
    let write = || -> std::io::Result<()> {
        let mut z = zip::ZipWriter::new(std::io::BufWriter::new(std::fs::File::create(&half)?));
        let o = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).compression_level(Some(3)).large_file(true);
        z.start_file("moonplay.json", o)?;
        z.write_all(&serde_json::to_vec(&Note { name: name.into(), mark, places: there.clone() })?)?;
        for (n, from, inside) in &all {
            z.start_file(format!("{n}/{}", inside.to_string_lossy().replace('\\', "/")), o)?;
            std::io::copy(&mut std::fs::File::open(from)?, &mut z)?;
        }
        z.finish()?.flush()
    };
    let done = write().and_then(|()| std::fs::rename(&half, home.join(&file)));
    if let Err(e) = done {
        let _ = std::fs::remove_file(&half);
        crate::logs::write("foolmoon", &format!("saves of {id_like}: {e}"));
        return Err(t("Kayıtlar kopyalanamadı; oyun açıksa kapatıp yeniden dene.", "The saves could not be copied; if the game is open, close it and try again."));
    }
    for (kind, n) in KEEP {
        let mut old: Vec<PathBuf> = std::fs::read_dir(home).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.to_string_lossy().ends_with(&format!("-{kind}.zip"))).collect();
        old.sort();
        for p in old.iter().rev().skip(n) {
            let _ = std::fs::remove_file(p);
        }
    }
    Ok(Some(file))
}

fn file_of(id: &str, file: &str) -> Result<PathBuf, String> {
    copies(id).into_iter().find(|c| c.0 == file).map(|c| home(id).join(c.0)).ok_or_else(|| t("Bu kopya artık yok.", "This copy is not there any more."))
}

pub fn restore(id: &str, file: &str) -> Result<(), String> {
    if playing().is_some_and(|p| p.0 == id) {
        return Err(t("Önce oyunu kapat.", "Close the game first."));
    }
    let (from, i) = (file_of(id, file)?, find(id)?);
    unpack(&from, |places| pack(&home(id), &i.name, places, "before").map(drop))
}

/// Puts a copy back. `before` is given the folders that are about to change, and stops everything when it fails.
fn unpack(from: &Path, before: impl FnOnce(&[PathBuf]) -> Result<(), String>) -> Result<(), String> {
    let bad = || t("Bu kopya bozuk; hiçbir şey değişmedi.", "This copy is damaged; nothing was changed.");
    let n = note(from).ok_or_else(bad)?;
    // only below the user's own folders and never one of those itself
    if n.places.is_empty() || n.places.iter().any(|p| !p.is_absolute() || p.components().count() < 3 || p.components().any(|c| c == std::path::Component::ParentDir)) {
        return Err(bad());
    }
    let side = |p: &Path, w: &str| PathBuf::from(format!("{}.{w}", p.display()));
    let news: Vec<PathBuf> = n.places.iter().map(|p| side(p, "moonplay-new")).collect();
    let olds: Vec<PathBuf> = n.places.iter().map(|p| side(p, "moonplay-old")).collect();
    let clean = || news.iter().for_each(|p| drop(std::fs::remove_dir_all(p)));
    clean();
    // all of it is unpacked beside its place first (the checksum of every file is looked at with it)
    let lay = || -> Option<()> {
        let mut z = zip::ZipArchive::new(std::fs::File::open(from).ok()?).ok()?;
        for d in &news {
            std::fs::create_dir_all(d).ok()?;
        }
        for k in 0..z.len() {
            let mut f = z.by_index(k).ok()?;
            let name = f.enclosed_name()?;
            if name == Path::new("moonplay.json") {
                continue;
            }
            let mut c = name.components();
            let at = news.get(c.next()?.as_os_str().to_str()?.parse::<usize>().ok()?)?.join(c.as_path());
            std::fs::create_dir_all(at.parent()?).ok()?;
            std::io::copy(&mut f, &mut std::fs::File::create(at).ok()?).ok()?;
        }
        Some(())
    };
    if lay().is_none() {
        clean();
        return Err(bad());
    }
    let here: Vec<PathBuf> = n.places.iter().filter(|p| walk(p).is_ok_and(|w| !w.is_empty())).cloned().collect();
    if !here.is_empty() {
        if let Err(e) = before(&here) {
            clean();
            return Err(e);
        }
    }
    let mut moved = vec![];
    for ((p, new), old) in n.places.iter().zip(&news).zip(&olds) {
        let had = p.is_dir();
        // (one left from a run that was cut off: the place itself is whole again, or it would not be there)
        if had && old.is_dir() {
            let _ = std::fs::remove_dir_all(old);
        }
        let ok = (!had || std::fs::rename(p, old).is_ok()) && {
            let _ = p.parent().map(std::fs::create_dir_all);
            std::fs::rename(new, p).is_ok()
        };
        if had && old.is_dir() {
            moved.push((p, old));
        }
        if !ok {
            for (p, old) in moved.iter().rev() {
                if p.is_dir() {
                    let _ = std::fs::remove_dir_all(p);
                }
                let _ = std::fs::rename(old, p);
            }
            clean();
            return Err(t("Kayıtlar yerine konamadı; eskisi duruyor. Oyun ya da mağazası açıksa kapatıp yeniden dene.", "The saves could not be put back; the old ones are still there. If the game or its shop is open, close it and try again."));
        }
    }
    for (_, old) in moved {
        let _ = std::fs::remove_dir_all(old);
    }
    Ok(())
}

pub fn forget(id: &str, file: &str) -> Result<(), String> {
    std::fs::remove_file(file_of(id, file)?).map_err(|e| e.to_string())
}

pub fn choose(id: &str, dirs: Vec<PathBuf>) -> Result<(), String> {
    for d in &dirs {
        // a drive or one of the user's main folders is never a save folder
        if !d.is_dir() || d.components().count() < 4 || roots().iter().any(|r| r.starts_with(d)) {
            return Err(t("Oyunun kendi kayıt klasörünü seç.", "Choose the game's own save folder."));
        }
        walk(d)?;
    }
    change(|k| {
        if dirs.is_empty() {
            k.places.remove(id);
        } else {
            k.places.insert(id.into(), dirs);
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fm-saves-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    fn put(p: PathBuf, s: &str) {
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, s).unwrap();
    }

    #[test]
    fn a_games_saves_are_found_by_its_name() {
        let r = place("find");
        put(r.join(r"Team Cherry\Hollow Knight\user1.dat"), "x");
        put(r.join(r"Other\thing.txt"), "x");
        put(r.join(r"HollowKnight\Saved\SaveGames\a.sav"), "x");
        put(r.join(r"HollowKnight\Saved\big.bin"), "x");
        std::fs::create_dir_all(r.join(r"Empty\Hollow Knight")).unwrap();
        let l = guess(std::slice::from_ref(&r), &[plain("Hollow Knight")]);
        assert_eq!(l, [r.join(r"HollowKnight\Saved\SaveGames"), r.join(r"Team Cherry\Hollow Knight")]);
    }

    #[test]
    fn a_copy_goes_back_whole_and_what_was_there_is_kept_first() {
        let r = place("back");
        let (game, home) = (r.join("game"), r.join("copies"));
        put(game.join("a.sav"), "one");
        put(game.join(r"slot\b.sav"), "two");
        put(game.join(r"Logs\x.log"), "no");
        let places = [game.clone()];
        let first = pack(&home, "G", &places, "hand").unwrap().unwrap();
        assert_eq!(pack(&home, "G", &places, "auto").unwrap(), None, "nothing changed");
        put(game.join("a.sav"), "newer");
        put(game.join("c.sav"), "third");
        std::thread::sleep(std::time::Duration::from_millis(3));
        unpack(&home.join(&first), |p| pack(&home, "G", p, "before").map(drop)).unwrap();
        let read = |f: &str| std::fs::read_to_string(game.join(f)).ok();
        assert_eq!((read("a.sav").as_deref(), read(r"slot\b.sav").as_deref(), read("c.sav")), (Some("one"), Some("two"), None));
        // and forth again
        let before = std::fs::read_dir(&home).unwrap().flatten().find(|e| e.file_name().to_string_lossy().ends_with("-before.zip")).unwrap().path();
        unpack(&before, |_| Ok(())).unwrap();
        assert_eq!((read("a.sav").as_deref(), read("c.sav").as_deref()), (Some("newer"), Some("third")));
        assert_eq!(std::fs::read_dir(&r).unwrap().count(), 2, "nothing is left beside it");
    }

    #[test]
    fn a_damaged_copy_or_a_failed_one_changes_nothing() {
        let r = place("bad");
        let (game, home) = (r.join("game"), r.join("copies"));
        put(game.join("a.sav"), &(0..900).map(|n| (n * 7919 % 1013).to_string()).collect::<String>());
        let f = home.join(pack(&home, "G", std::slice::from_ref(&game), "hand").unwrap().unwrap());
        put(game.join("a.sav"), "now");
        assert!(unpack(&f, |_| Err("full".into())).is_err());
        assert_eq!(std::fs::read_to_string(game.join("a.sav")).unwrap(), "now");
        let mut b = std::fs::read(&f).unwrap();
        let mid = b.windows(7).position(|w| w == b"0/a.sav").unwrap() + 300;
        b[mid] ^= 0xff;
        std::fs::write(&f, b).unwrap();
        assert!(unpack(&f, |_| Ok(())).is_err());
        assert_eq!(std::fs::read_to_string(game.join("a.sav")).unwrap(), "now");
        assert_eq!(std::fs::read_dir(&r).unwrap().count(), 2);
    }

    #[test]
    fn a_copy_cannot_write_outside_its_folder() {
        let r = place("out");
        let f = r.join("x.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&f).unwrap());
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("moonplay.json", o).unwrap();
        z.write_all(&serde_json::to_vec(&Note { places: vec![r.join("game")], ..Default::default() }).unwrap()).unwrap();
        z.start_file("0/../../evil.txt", o).unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
        assert!(unpack(&f, |_| Ok(())).is_err());
        assert!(!r.join("evil.txt").exists() && !r.join("game").exists());
    }
}

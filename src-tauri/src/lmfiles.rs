//! The models LM Studio downloaded, run by FoolMoon's own engine from where they lie: nothing is copied, moved or deleted.
//! What a file is stands in the beginning of it; one the engine cannot open is listed with the reason.

use crate::Lock;
use serde::Serialize;
use std::collections::HashMap;
use std::io::{BufReader, Read, Seek};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// What the beginning of a GGUF file says about the model.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Head {
    pub arch: String,
    pub kind: String,
    /// The longest context it was made for.
    pub ctx: u32,
    pub experts: u32,
    /// It has layers that guess the next words, so the engine writes faster (multi-token prediction).
    pub guesses: bool,
}
impl Head {
    /// A mixture of experts: most of it can wait in the PC's memory.
    pub fn moe(&self) -> bool {
        self.experts > 0
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Found {
    /// The name the engine serves it under.
    pub id: String,
    #[serde(skip)]
    pub path: PathBuf,
    #[serde(skip)]
    pub eyes: Option<PathBuf>,
    pub size: u64,
    pub sees: bool,
    /// Why the engine cannot open it; empty when it can.
    pub why: String,
    /// It can write fast ([`Head::guesses`]).
    pub fast: bool,
}

fn read<const N: usize>(r: &mut impl Read) -> Option<[u8; N]> {
    let mut b = [0; N];
    r.read_exact(&mut b).ok()?;
    Some(b)
}
fn text(r: &mut impl Read, most: u64) -> Option<String> {
    let n = u64::from_le_bytes(read(r)?);
    (n <= most).then_some(())?;
    let mut b = vec![0; n as usize];
    r.read_exact(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into_owned())
}

/// Reads the names and numbers before the word list, which is megabytes long and not needed.
pub fn head(r: &mut (impl Read + Seek)) -> Option<Head> {
    (&read::<4>(r)? == b"GGUF" && matches!(u32::from_le_bytes(read(r)?), 2 | 3)).then_some(())?;
    read::<8>(r)?;
    let n = u64::from_le_bytes(read(r)?).min(4096);
    let mut h = Head::default();
    for _ in 0..n {
        let key = text(r, 65_535)?;
        if key.starts_with("tokenizer.") {
            break;
        }
        let ty = u32::from_le_bytes(read(r)?);
        let size = |t: u32| match t {
            0 | 1 | 7 => Some(1u64),
            2 | 3 => Some(2),
            4..=6 => Some(4),
            10..=12 => Some(8),
            _ => None,
        };
        match ty {
            8 => {
                let s = text(r, 1 << 20)?;
                match key.as_str() {
                    "general.architecture" => h.arch = s,
                    "general.type" => h.kind = s,
                    _ => {}
                }
            }
            9 => {
                let of = u32::from_le_bytes(read(r)?);
                let len = u64::from_le_bytes(read(r)?);
                if of == 8 {
                    for _ in 0..len.min(1 << 20) {
                        text(r, 1 << 20)?;
                    }
                } else {
                    r.seek_relative(i64::try_from(size(of)?.checked_mul(len)?).ok()?).ok()?;
                }
            }
            4 | 5 => {
                let v = u32::from_le_bytes(read(r)?);
                if key.ends_with(".expert_count") {
                    h.experts = v;
                } else if key.ends_with(".nextn_predict_layers") {
                    h.guesses = v > 0;
                } else if key.ends_with(".context_length") {
                    h.ctx = v;
                }
            }
            t => {
                r.seek_relative(size(t)? as i64).ok()?;
            }
        }
    }
    (!h.arch.is_empty()).then_some(h)
}

/// Kept while the file stays as it is: the list is asked for often.
pub fn head_of(p: &Path) -> Option<Head> {
    type Seen = HashMap<PathBuf, (u64, Option<std::time::SystemTime>, Option<Head>)>;
    static SEEN: Mutex<Option<Seen>> = Mutex::new(None);
    let m = std::fs::metadata(p).ok()?;
    let as_is = (m.len(), m.modified().ok());
    if let Some((l, t, h)) = SEEN.guard().get_or_insert_with(HashMap::new).get(p) {
        if (*l, *t) == as_is {
            return h.clone();
        }
    }
    let h = std::fs::File::open(p).ok().and_then(|f| head(&mut BufReader::new(f)));
    SEEN.guard().get_or_insert_with(HashMap::new).insert(p.to_path_buf(), (as_is.0, as_is.1, h.clone()));
    h
}

/// LM Studio's folders of models: the one chosen in it, and the two it has used by itself.
fn folders() -> Vec<PathBuf> {
    let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) else { return vec![] };
    let own = home.join(".lmstudio");
    let chosen = std::fs::read_to_string(own.join("settings.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).and_then(|v| v["downloadsFolder"].as_str().map(PathBuf::from));
    let mut l: Vec<PathBuf> = Vec::new();
    for d in chosen.into_iter().chain([own.join("models"), home.join(".cache").join("lm-studio").join("models")]) {
        if d.is_dir() && !l.iter().any(|x| x.as_os_str().eq_ignore_ascii_case(d.as_os_str())) {
            l.push(d);
        }
    }
    l
}

fn name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// "x-00002-of-00003.gguf" is the second of three.
fn piece(n: &str) -> Option<(u32, u32)> {
    let s = n.strip_suffix(".gguf")?;
    let (rest, all) = s.rsplit_once("-of-")?;
    Some((rest.rsplit_once('-')?.1.parse().ok()?, all.parse().ok()?))
}

/// Every model in a folder. `knows` says whether the engine knows a kind of model; None when that cannot be told.
fn in_folder(root: &Path, knows: &dyn Fn(&str) -> Option<bool>) -> Vec<Found> {
    let t = crate::tools::t;
    let mut out = Vec::new();
    let mut dirs = vec![(root.to_path_buf(), 0)];
    while let Some((d, deep)) = dirs.pop() {
        let (mut files, mut other) = (Vec::new(), 0u64);
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                if deep < 5 {
                    dirs.push((p, deep + 1));
                }
            } else if name(&p).ends_with(".gguf") {
                files.push(p);
            } else if name(&p).ends_with(".safetensors") {
                other += e.metadata().map(|m| m.len()).unwrap_or(0);
            }
        }
        files.sort();
        let (eyes, main): (Vec<PathBuf>, Vec<PathBuf>) = files.into_iter().partition(|p| name(p).contains("mmproj"));
        if main.is_empty() && other > 0 {
            out.push(Found { id: name(&d), path: d.clone(), eyes: None, size: other, sees: false, why: t("Motorun okuduğu biçimde (GGUF) değil.", "Not in the format the engine reads (GGUF)."), fast: false });
        }
        for p in &main {
            let n = name(p);
            let part = piece(&n);
            if part.is_some_and(|(i, _)| i != 1) {
                continue;
            }
            let own = |x: &&PathBuf| match part {
                Some((_, all)) => piece(&name(x)).is_some_and(|(_, a)| a == all) && name(x).split("-0").next() == n.split("-0").next(),
                None => *x == p,
            };
            let parts: Vec<_> = main.iter().filter(own).collect();
            let size = parts.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
            let why = match head_of(p) {
                None => t("Dosya okunamadı; yarım inmiş ya da bozuk olabilir.", "The file could not be read; it may be unfinished or damaged."),
                Some(_) if part.is_some_and(|(_, all)| parts.len() != all as usize) => t("Parçalarından biri eksik.", "One of its parts is missing."),
                // what turns text into numbers, or adds to another model, holds no conversation
                Some(h) if !(h.kind.is_empty() || h.kind == "model") || h.arch.contains("bert") || n.contains("embed") || n.contains("rerank") => continue,
                Some(h) if knows(&h.arch) == Some(false) => t(&format!("Motorun bu sürümü “{}” türünü tanımıyor.", h.arch), &format!("This version of the engine does not know the kind “{}”.", h.arch)),
                Some(_) => String::new(),
            };
            let stem = n.trim_end_matches(".gguf");
            let id = stem.split("-00001-of-").next().unwrap_or(stem).to_string();
            out.push(Found { id, path: p.clone(), eyes: eyes.first().cloned(), size, sees: !eyes.is_empty(), why, fast: head_of(p).is_some_and(|h| h.guesses) });
        }
    }
    out
}

/// Whether the engine on this PC knows a kind of model: the names of all it knows stand in its library.
fn known(arch: &str) -> Option<bool> {
    type Known = (PathBuf, Option<std::time::SystemTime>, HashMap<String, bool>);
    static LIB: Mutex<Option<Known>> = Mutex::new(None);
    let p = crate::engine::engine_exe()?.parent()?.join("llama.dll");
    let at = std::fs::metadata(&p).ok()?.modified().ok();
    let mut g = LIB.guard();
    if g.as_ref().is_none_or(|(q, t, _)| *q != p || *t != at) {
        *g = Some((p.clone(), at, HashMap::new()));
    }
    let seen = &mut g.as_mut()?.2;
    if let Some(k) = seen.get(arch) {
        return Some(*k);
    }
    let lib = std::fs::read(&p).ok()?;
    let has = |s: &str| {
        let want = format!("\0{s}\0");
        lib.windows(want.len()).any(|w| w == want.as_bytes())
    };
    // (a library that does not show even this one keeps its names another way, and then nothing is said)
    if !has("qwen2moe") {
        return None;
    }
    let k = has(arch);
    seen.insert(arch.to_string(), k);
    Some(k)
}

/// All of LM Studio's models, those the engine opens first. Two files of one name are told apart by their folder.
pub fn list() -> Vec<Found> {
    let mut l: Vec<Found> = folders().iter().flat_map(|d| in_folder(d, &known)).collect();
    let ids: Vec<String> = l.iter().map(|f| f.id.clone()).collect();
    for f in &mut l {
        if ids.iter().filter(|i| **i == f.id).count() > 1 {
            f.id = format!("{}/{}", f.path.parent().map(name).unwrap_or_default(), f.id);
        }
    }
    l.sort_by(|a, b| (!a.why.is_empty(), &a.id).cmp(&(!b.why.is_empty(), &b.id)));
    l
}

pub fn find(id: &str) -> Option<Found> {
    list().into_iter().find(|f| f.id == id && f.why.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &str) -> Vec<u8> {
        [&(v.len() as u64).to_le_bytes()[..], v.as_bytes()].concat()
    }
    fn gguf(arch: &str, kind: &str, experts: u32) -> Vec<u8> {
        let mut b = b"GGUF".to_vec();
        b.extend(3u32.to_le_bytes());
        b.extend(1u64.to_le_bytes());
        b.extend(7u64.to_le_bytes());
        for (k, v) in [("general.architecture", arch), ("general.type", kind)] {
            b.extend([s(k), 8u32.to_le_bytes().to_vec(), s(v)].concat());
        }
        // a list of words and one of numbers are stepped over
        b.extend([s("general.tags"), 9u32.to_le_bytes().to_vec(), 8u32.to_le_bytes().to_vec(), 2u64.to_le_bytes().to_vec(), s("a"), s("bc")].concat());
        b.extend([s("x.sections"), 9u32.to_le_bytes().to_vec(), 5u32.to_le_bytes().to_vec(), 2u64.to_le_bytes().to_vec(), vec![0; 8]].concat());
        b.extend([s(&format!("{arch}.context_length")), 4u32.to_le_bytes().to_vec(), 8192u32.to_le_bytes().to_vec()].concat());
        b.extend([s(&format!("{arch}.expert_count")), 4u32.to_le_bytes().to_vec(), experts.to_le_bytes().to_vec()].concat());
        b.extend([s("tokenizer.ggml.model"), vec![9]].concat());
        b
    }

    #[test]
    fn the_beginning_of_a_file_is_read() {
        let h = head(&mut std::io::Cursor::new(gguf("qwen35moe", "model", 64))).unwrap();
        assert!(h.moe() && h.ctx == 8192 && h.arch == "qwen35moe");
        assert_eq!(head(&mut std::io::Cursor::new(b"GGUF\x03\0\0\0".to_vec())), None);
        assert_eq!(head(&mut std::io::Cursor::new(b"<html>".to_vec())), None);
        // a length that is a lie ends the reading, it does not fill the memory
        let mut b = gguf("x", "model", 0);
        b[24..32].copy_from_slice(&u64::MAX.to_le_bytes());
        assert_eq!(head(&mut std::io::Cursor::new(b)), None);
    }

    #[test]
    fn a_folder_of_models_is_listed_with_what_cannot_be_opened() {
        let d = std::env::temp_dir().join(format!("fm-lm-{}", std::process::id()));
        let put = |p: &str, b: &[u8]| {
            let p = d.join(p);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b).unwrap();
        };
        put("a/Qwen-GGUF/Qwen-9B.gguf", &gguf("qwen35", "model", 0));
        put("a/Qwen-GGUF/mmproj-Qwen-9B.gguf", &gguf("clip", "mmproj", 0));
        put("a/Big/Big-00001-of-00002.gguf", &gguf("qwen35moe", "model", 8));
        put("a/Big/Big-00002-of-00002.gguf", b"GGUF");
        put("a/Torn/Torn-00001-of-00003.gguf", &gguf("qwen35", "model", 0));
        put("a/New/New.gguf", &gguf("tomorrow", "model", 0));
        put("a/Half/Half.gguf", b"");
        put("a/Mlx/model.safetensors", b"x");
        put("a/Nomic/nomic-embed-text.gguf", &gguf("nomic-bert", "model", 0));
        let l = in_folder(&d, &|a| Some(a != "tomorrow"));
        let _ = std::fs::remove_dir_all(&d);
        let of = |id: &str| l.iter().find(|f| f.id == id).unwrap_or_else(|| panic!("{id} in {l:?}"));
        assert_eq!(l.len(), 6, "{l:?}");
        assert!(of("qwen-9b").sees && of("qwen-9b").why.is_empty());
        assert!(of("big").why.is_empty() && !of("big").sees);
        for bad in ["torn-00001-of-00003".split("-00001").next().unwrap(), "new", "half", "mlx"] {
            assert!(!of(bad).why.is_empty(), "{bad}");
        }
    }

    /// LM Studio's models on this PC, only read.
    #[test]
    #[ignore]
    fn this_pc() {
        let t = std::time::Instant::now();
        let l = list();
        println!("{} in {:?}", l.len(), t.elapsed());
        for f in &l {
            println!("{} {} MB sees {} moe {} {}", f.id, f.size >> 20, f.sees, head_of(&f.path).is_some_and(|h| h.moe()), f.why);
        }
        let t = std::time::Instant::now();
        list();
        println!("again in {:?}", t.elapsed());
    }
}

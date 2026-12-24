//! Piper voices the user brings along: files dropped on Settings ▸ Speech (the .onnx with its .json, a folder
//! or a packed one), or a link to one. FoolMoon's own list holds only voices free for any use (piper_free.txt).
//! A voice is kept as "tr_TR-name-medium", like Piper's own, so its language is read off its name.

use crate::tools::t;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const MAX: u64 = 1 << 30;

/// One voice found: its model, its settings and what it is called.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    pub model: PathBuf,
    pub config: PathBuf,
    pub name: String,
}

fn lower(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn stem(p: &Path) -> String {
    let n = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    n.get(..n.len().saturating_sub(5)).unwrap_or(&n).to_string()
}

/// What the settings of `model` ("voice.onnx") may be called, the surest first.
fn config_names(model: &str) -> Vec<String> {
    let base = model.get(..model.len().saturating_sub(5)).unwrap_or(model);
    let mut v = vec![format!("{model}.json"), format!("{base}.json")];
    if let Some((first, _)) = base.rsplit_once('.') {
        v.push(format!("{first}.onnx.json")); // a smaller copy ("x.q8.onnx") shares the settings of the whole one
    }
    v.push("config.json".into());
    v
}

fn walk(p: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if out.len() > 4000 {
        return;
    }
    if p.is_dir() {
        if depth < 5 {
            for e in std::fs::read_dir(p).into_iter().flatten().flatten() {
                walk(&e.path(), depth + 1, out);
            }
        }
    } else if p.is_file() {
        out.push(p.to_path_buf());
    }
}

/// The voices in what was dropped. A model without its settings beside it or in the drop is an error that says so.
pub fn find(paths: &[PathBuf]) -> Result<Vec<Found>, String> {
    let mut files = Vec::new();
    for p in paths {
        walk(p, 0, &mut files);
    }
    // the .json alone: its model is beside it
    for f in files.clone() {
        if let Some(m) = f.to_str().and_then(|s| s.strip_suffix(".json")).map(PathBuf::from).filter(|m| lower(m).ends_with(".onnx") && m.is_file()) {
            if !files.contains(&m) {
                files.push(m);
            }
        }
    }
    let models: Vec<PathBuf> = files.iter().filter(|p| lower(p).ends_with(".onnx")).cloned().collect();
    let jsons: Vec<PathBuf> = files.iter().filter(|p| lower(p).ends_with(".json")).cloned().collect();
    if models.is_empty() {
        return Err("no-voice".into());
    }
    let mut out = Vec::new();
    for m in &models {
        let names = config_names(&m.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        let beside = names.iter().map(|n| m.with_file_name(n)).find(|p| p.is_file());
        let given = || names.iter().find_map(|n| jsons.iter().find(|j| lower(j) == n.to_lowercase()).cloned());
        // one model and one .json dropped together belong together whatever they are called
        let only = || (models.len() == 1 && jsons.len() == 1).then(|| jsons[0].clone());
        if let Some(config) = beside.or_else(given).or_else(only) {
            out.push(Found { model: m.clone(), config, name: stem(m) });
        }
    }
    if out.is_empty() {
        return Err("needs-json".into());
    }
    Ok(out)
}

/// "tr" → "tr_TR", "en-gb" → "en_GB".
fn lang_code(s: &str) -> Option<String> {
    let mut p = s.split(['_', '-']);
    let l = p.next()?.to_ascii_lowercase();
    if !(2..=3).contains(&l.len()) || !l.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let r = p.next().filter(|r| r.len() == 2 && r.chars().all(|c| c.is_ascii_alphabetic())).map(str::to_ascii_uppercase);
    Some(format!("{l}_{}", r.unwrap_or_else(|| if l == "en" { "US".into() } else { l.to_ascii_uppercase() })))
}

/// Letters a voice's file may hold: Piper is given the path, and it reads only plain ones for sure.
fn plain(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        let c = match c {
            'ç' | 'Ç' => 'c', 'ğ' | 'Ğ' => 'g', 'ı' | 'İ' => 'i', 'ö' | 'Ö' => 'o', 'ş' | 'Ş' => 's', 'ü' | 'Ü' => 'u',
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase(),
            _ => '_',
        };
        if c != '_' || !(out.is_empty() || out.ends_with('_')) {
            out.push(c);
        }
    }
    out.chars().take(40).collect::<String>().trim_matches('_').to_string()
}

/// (its id, the name shown) of a voice called `name` with these settings.
fn naming(name: &str, config: &Value) -> Result<(String, String), String> {
    if config["audio"]["sample_rate"].as_u64().is_none() || !config["phoneme_id_map"].is_object() {
        return Err("not-piper".into());
    }
    let mut parts: Vec<&str> = name.split('-').collect();
    let quality = match parts.last().map(|q| q.to_lowercase()) {
        Some(q) if parts.len() > 1 && ["x_low", "low", "medium", "high"].contains(&q.as_str()) => {
            parts.pop();
            q
        }
        _ => config["audio"]["quality"].as_str().filter(|q| ["x_low", "low", "medium", "high"].contains(q)).unwrap_or("medium").to_string(),
    };
    let named = (parts.len() > 1 && parts[0].len() == 5 && parts[0].contains('_')).then(|| lang_code(parts[0])).flatten();
    if named.is_some() {
        parts.remove(0);
    }
    let lang = config["language"]["code"].as_str().and_then(lang_code).or(named).or_else(|| config["espeak"]["voice"].as_str().and_then(lang_code)).ok_or("not-piper")?;
    let shown = parts.join(" ").replace(['_', '.'], " ");
    let shown = shown.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(40).collect::<String>();
    let file = match plain(&shown) {
        f if f.is_empty() => "voice".to_string(),
        f => f,
    };
    Ok((format!("{lang}-{file}-{quality}"), if shown.is_empty() { "Voice".into() } else { shown }))
}

/// Copies one voice into `dir`; its id there. The same voice again takes its own place; another one of the
/// same name gets a number.
pub fn keep(dir: &Path, f: &Found) -> Result<String, String> {
    let size = std::fs::metadata(&f.model).map_err(|e| e.to_string())?.len();
    if size > MAX {
        return Err("too-big".into());
    }
    if size < 1000 || std::fs::metadata(&f.config).map_err(|e| e.to_string())?.len() > 8 << 20 {
        return Err("not-piper".into());
    }
    let text = std::fs::read_to_string(&f.config).map_err(|e| e.to_string())?;
    let mut config: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|_| "not-piper")?;
    let (first, shown) = naming(&f.name, &config)?;
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let (head, quality) = first.rsplit_once('-').unwrap_or((&first, "medium"));
    let id = (1..)
        .map(|n| if n == 1 { first.clone() } else { format!("{head}_{n}-{quality}") })
        .find(|id| std::fs::metadata(dir.join(format!("{id}.onnx"))).map(|m| m.len() == size).unwrap_or(true))
        .unwrap_or(first);
    // Piper reads a sound of one letter only, and turns a whole voice down for a longer one ("aɪ"), which it could never say anyway
    if let Some(map) = config["phoneme_id_map"].as_object_mut() {
        map.retain(|k, _| k.chars().count() == 1);
    }
    config["foolmoon_name"] = json!(shown);
    let (to, part) = (dir.join(format!("{id}.onnx")), dir.join(format!("{id}.onnx.new")));
    if to != f.model {
        std::fs::copy(&f.model, &part).and_then(|_| std::fs::rename(&part, &to)).map_err(|e| {
            let _ = std::fs::remove_file(&part);
            e.to_string()
        })?;
    }
    std::fs::write(dir.join(format!("{id}.onnx.json")), serde_json::to_vec(&config).unwrap_or_default()).map_err(|e| e.to_string())?;
    Ok(id)
}

/// The name the user's voice came with.
pub fn shown(dir: &Path, id: &str) -> Option<String> {
    let v: Value = serde_json::from_slice(&std::fs::read(dir.join(format!("{id}.onnx.json"))).ok()?).ok()?;
    v["foolmoon_name"].as_str().map(str::to_string)
}

/// Where a link leads: a place in a Hugging Face repository, or a file anywhere else.
#[derive(Debug, PartialEq)]
pub enum Link {
    Hub { repo: String, rev: String, path: String },
    File(String),
}

pub fn link(s: &str) -> Result<Link, String> {
    let s = s.trim().split(['?', '#']).next().unwrap_or_default().trim_end_matches('/');
    let rest = s.strip_prefix("https://").ok_or("bad-link")?;
    if rest.contains("..") || rest.contains(char::is_whitespace) || rest.contains(['"', '\\', '@']) {
        return Err("bad-link".into());
    }
    let (host, path) = rest.split_once('/').ok_or("bad-link")?;
    if ["huggingface.co", "www.huggingface.co", "hf.co"].contains(&host.to_lowercase().as_str()) {
        let p: Vec<&str> = path.split('/').collect();
        if p.len() < 2 || ["datasets", "spaces", "models", "docs"].contains(&p[0]) {
            return Err("bad-link".into());
        }
        let deep = p.len() > 3 && ["blob", "resolve", "tree", "raw"].contains(&p[2]);
        let rev = if deep || p.len() == 4 { p[3] } else { "main" };
        return Ok(Link::Hub { repo: format!("{}/{}", p[0], p[1]), rev: rev.into(), path: if deep { p[4..].join("/") } else { String::new() } });
    }
    let l = path.to_lowercase();
    if l.ends_with(".onnx") || l.ends_with(".zip") || l.ends_with(".tar.gz") {
        return Ok(Link::File(s.into()));
    }
    Err("bad-link".into())
}

/// The model, its settings and a name, out of a repository's files; `path` is what the link pointed at.
pub fn choose(files: &[String], repo: &str, path: &str) -> Result<(String, String, String), String> {
    let path = path.strip_suffix(".json").filter(|p| p.ends_with(".onnx")).unwrap_or(path);
    let has = |f: &String| files.contains(f);
    let config = |m: &str| {
        let (dir, file) = m.rsplit_once('/').map(|(d, f)| (format!("{d}/"), f)).unwrap_or((String::new(), m));
        config_names(file).into_iter().map(|n| format!("{dir}{n}")).find(has)
    };
    let models: Vec<&String> = files.iter().filter(|f| f.ends_with(".onnx")).filter(|f| path.is_empty() || *f == path || f.starts_with(&format!("{path}/"))).collect();
    let mut with: Vec<(&String, String)> = models.iter().filter_map(|m| config(m).map(|c| (*m, c))).collect();
    if with.len() > 1 {
        // smaller copies of the one whole voice leave it the only one
        let whole: Vec<_> = with.iter().filter(|(m, c)| *c == format!("{m}.json")).cloned().collect();
        if whole.len() == 1 && with.iter().all(|(_, c)| *c == whole[0].1) {
            with = whole;
        }
    }
    match with.as_slice() {
        [] => Err(if models.is_empty() { "no-voice" } else { "needs-json" }.into()),
        [(m, c)] => {
            let file = m.rsplit('/').next().unwrap_or(m);
            let own = file.trim_end_matches(".onnx");
            // "model.onnx" and the like say nothing: the repository's name does
            let bare = ["model", "last", "best", "voice", "final"].iter().any(|b| own == *b || own.strip_prefix(b).is_some_and(|r| r.starts_with('.'))) || own.starts_with("epoch");
            let repo = repo.rsplit('/').next().unwrap_or(repo);
            Ok((m.to_string(), c.clone(), if bare { repo.strip_prefix("piper-").unwrap_or(repo).to_string() } else { own.to_string() }))
        }
        _ => Err("many".into()),
    }
}

/// What went wrong with a voice, in words (the drop's own page has the short ones).
pub fn words(e: String) -> String {
    match e.as_str() {
        "no-voice" => t("Bunda Piper sesi yok. Ses, .onnx uzantılı bir dosyadır.", "There is no Piper voice in it. A voice is a file ending in .onnx."),
        "needs-json" => t("Sesin yanında .json dosyası da gerekiyor.", "The voice needs the .json file that comes with it."),
        "not-piper" => t("Bu bir Piper sesi değil ya da bozuk.", "This isn't a Piper voice, or it is damaged."),
        "too-big" => t("Dosya 1 GB'tan büyük.", "The file is larger than 1 GB."),
        "bad-link" => t("Bu bağlantı bir sese gitmiyor. Hugging Face'teki sesin sayfasını ya da .onnx dosyasının bağlantısını yapıştır.", "This link doesn't lead to a voice. Paste the voice's page on Hugging Face, or the link of its .onnx file."),
        "many" => t("Burada birden çok ses var. İstediğin sesin dosyasını aç, onun bağlantısını yapıştır.", "There is more than one voice here. Open the file of the one you want and paste its link."),
        _ => e,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(extra: Value) -> Value {
        let mut v = json!({"audio": {"sample_rate": 22050}, "phoneme_id_map": {"_": [0]}});
        v.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        v
    }

    fn folder(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("fm-own-voice-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn a_dropped_voice_finds_its_settings() {
        let d = folder("find");
        std::fs::create_dir_all(d.join("in")).unwrap();
        let (m, j) = (d.join("in/tr_TR-ayla-medium.onnx"), d.join("in/tr_TR-ayla-medium.onnx.json"));
        std::fs::write(&m, vec![1u8; 2000]).unwrap();
        assert_eq!(find(std::slice::from_ref(&m)).unwrap_err(), "needs-json");
        std::fs::write(&j, "{}").unwrap();
        // the model alone, the settings alone, both, or the folder: the same one voice
        for drop in [vec![m.clone()], vec![j.clone()], vec![m.clone(), j.clone()], vec![d.clone()]] {
            let f = find(&drop).unwrap();
            assert_eq!((f.len(), &f[0].model, &f[0].config), (1, &m, &j));
        }
        // from two folders, called differently
        std::fs::remove_file(&j).unwrap();
        let other = d.join("settings.json");
        std::fs::write(&other, "{}").unwrap();
        assert_eq!(find(&[m.clone(), other.clone()]).unwrap()[0].config, other);
        assert_eq!(find(&[other]).unwrap_err(), "no-voice");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_voice_is_kept_under_its_language() {
        let n = |name: &str, v: Value| naming(name, &config(v)).map(|x| x.0);
        assert_eq!(n("tr_TR-fahrettin-medium", json!({"espeak": {"voice": "tr"}})).unwrap(), "tr_TR-fahrettin-medium");
        assert_eq!(n("Ayşe'nin sesi", json!({"language": {"code": "tr_TR"}})).unwrap(), "tr_TR-ayse_nin_sesi-medium");
        assert_eq!(n("bob", json!({"espeak": {"voice": "en-gb"}, "audio": {"sample_rate": 1, "quality": "high"}})).unwrap(), "en_GB-bob-high");
        assert_eq!(n("声", json!({"espeak": {"voice": "zh"}})).unwrap(), "zh_ZH-voice-medium");
        assert_eq!(n("x", json!({})).unwrap_err(), "not-piper");
        assert_eq!(naming("x", &json!({"model_type": "bert"})).unwrap_err(), "not-piper");
        assert_eq!(naming("Ayşe", &config(json!({"espeak": {"voice": "tr"}}))).unwrap().1, "Ayşe");
    }

    #[test]
    fn the_same_voice_twice_is_one_and_another_gets_a_number() {
        let d = folder("keep");
        let (m, j) = (d.join("a.onnx"), d.join("a.onnx.json"));
        std::fs::write(&m, vec![1u8; 2000]).unwrap();
        std::fs::write(&j, config(json!({"espeak": {"voice": "tr"}})).to_string()).unwrap();
        let f = find(std::slice::from_ref(&m)).unwrap().remove(0);
        let to = d.join("voices");
        assert_eq!(keep(&to, &f).unwrap(), "tr_TR-a-medium");
        assert_eq!(keep(&to, &f).unwrap(), "tr_TR-a-medium");
        std::fs::write(&m, vec![1u8; 3000]).unwrap();
        assert_eq!(keep(&to, &f).unwrap(), "tr_TR-a_2-medium");
        assert_eq!(shown(&to, "tr_TR-a_2-medium").as_deref(), Some("a"));
        std::fs::write(&j, "not json").unwrap();
        assert_eq!(keep(&to, &f).unwrap_err(), "not-piper");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn links_lead_to_a_voice() {
        let hub = |rev: &str, path: &str| Link::Hub { repo: "a/b".into(), rev: rev.into(), path: path.into() };
        assert_eq!(link("https://huggingface.co/a/b").unwrap(), hub("main", ""));
        assert_eq!(link(" https://huggingface.co/a/b/tree/main/tr/x?a=1 ").unwrap(), hub("main", "tr/x"));
        assert_eq!(link("https://huggingface.co/a/b/blob/v1/x.onnx").unwrap(), hub("v1", "x.onnx"));
        assert_eq!(link("https://example.com/v/x.onnx?download=1").unwrap(), Link::File("https://example.com/v/x.onnx".into()));
        for bad in ["http://huggingface.co/a/b", "https://huggingface.co/datasets/a/b", "https://example.com/x.exe", "file:///c:/x.onnx", "https://huggingface.co/a/b/tree/main/../x", "hello"] {
            assert_eq!(link(bad).unwrap_err(), "bad-link", "{bad}");
        }
    }

    #[test]
    fn a_repository_gives_its_one_voice() {
        let f = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        let one = f(&["README.md", "last.onnx", "last.onnx.json", "last.q8.onnx"]);
        assert_eq!(choose(&one, "x/piper-cem", "").unwrap(), ("last.onnx".into(), "last.onnx.json".into(), "cem".into()));
        assert_eq!(choose(&one, "x/piper-cem", "last.q8.onnx").unwrap().1, "last.onnx.json");
        assert_eq!(choose(&f(&["model.onnx", "config.json"]), "s/piper-tr_TR-fahrettin-medium", "").unwrap().2, "tr_TR-fahrettin-medium");
        let two = f(&["tr/a.onnx", "tr/a.onnx.json", "en/b.onnx", "en/b.onnx.json"]);
        assert_eq!(choose(&two, "x/y", "").unwrap_err(), "many");
        assert_eq!(choose(&two, "x/y", "tr").unwrap().2, "a");
        assert_eq!(choose(&two, "x/y", "en/b.onnx.json").unwrap().0, "en/b.onnx");
        assert_eq!(choose(&f(&["a.onnx"]), "x/y", "").unwrap_err(), "needs-json");
        assert_eq!(choose(&f(&["a.safetensors"]), "x/y", "").unwrap_err(), "no-voice");
    }
}

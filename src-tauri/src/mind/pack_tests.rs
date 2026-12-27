//! With a stand-in for the engine (its words.bin is a list "sentence => job") and for the store.
use super::*;
use crate::Lock;
use ed25519_dalek::{Signer, SigningKey};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Mutex;

struct Fake(Vec<(String, String)>);
impl Mind for Fake {
    fn ask(&self, say: &str, _: &[Job]) -> Answer {
        match self.0.iter().find(|(s, _)| s == say).map(|(_, j)| j.as_str()) {
            Some("panic") => panic!("the engine has a mistake"),
            Some(j) if !j.is_empty() => Answer { jobs: vec![Job { id: j.into(), parts: vec![("app".into(), Part::Said("Spotify'ı".into()))] }], sure: 0.9 },
            _ => Answer { jobs: vec![], sure: 0.9 },
        }
    }
}
fn fake(dir: &Path) -> Result<Arc<dyn Mind>, String> {
    let t = std::fs::read_to_string(dir.join("words.bin")).map_err(|e| e.to_string())?;
    if t.starts_with("broken") {
        return Err("not of a model".into());
    }
    Ok(Arc::new(Fake(t.lines().filter_map(|l| l.split_once(" => ")).map(|(a, b)| (a.into(), b.into())).collect())))
}

const CHECK: &str = "{\"say\":\"kapat\",\"before\":[],\"jobs\":[{\"job\":\"app.close\",\"parts\":{\"app\":\"Spotify'ı\"}}]}\n{\"say\":\"naber\",\"before\":[],\"jobs\":[]}\n";
const GOOD: &str = "kapat => app.close\nnaber => ";

#[derive(Default)]
struct Shop {
    list: Mutex<Option<(String, String)>>,
    files: Mutex<BTreeMap<String, Vec<u8>>>,
    /// The sums of what was fetched, in order.
    fetched: Mutex<Vec<String>>,
    /// The connection ends after so many bytes of this file, once.
    drops: Mutex<Option<(String, usize)>>,
}
fn signer() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}
fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}
fn key() -> String {
    hex(signer().verifying_key().as_bytes())
}
fn sign(text: &str) -> String {
    hex(&signer().sign(format!("FoolMoon update\n{SIGNED}\n{}\n", updater::sha256_hex(text.as_bytes())).as_bytes()).to_bytes())
}
impl Shop {
    fn list(&self, v: Value) {
        let t = v.to_string();
        *self.list.guard() = Some((t.clone(), sign(&t)));
    }
    /// Puts a whole pack on the shelf and gives its list back, to be spoilt.
    fn put(&self, version: u32, files: &[(&str, &str)]) -> Value {
        let files: Vec<Value> = files.iter().map(|(n, b)| {
            let sha = updater::sha256_hex(b.as_bytes());
            self.files.guard().insert(sha.clone(), b.as_bytes().to_vec());
            json!({"name": n, "size": b.len(), "sha256": sha})
        }).collect();
        let v = json!({"pack": 1, "version": version, "engine": 1, "minApp": "0.9.0-beta.27", "files": files, "marks": {"right": 90, "wrong": 1}, "notes": {"tr": "yeni", "en": "new"}});
        self.list(v.clone());
        v
    }
    fn usual(&self, version: u32) -> Value {
        self.put(version, &[("words.bin", GOOD), ("weights-1.bin", "the same numbers"), ("weights-2.bin", &format!("numbers of {version}")), ("check.jsonl", CHECK)])
    }
}
impl Source for Shop {
    fn latest(&self) -> Result<Option<(String, String)>, String> {
        Ok(self.list.guard().clone())
    }
    fn file(&self, sha: &str, to: &Path, go: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
        let b = self.files.guard().get(sha).cloned().ok_or("HTTP 404")?;
        self.fetched.guard().push(sha.into());
        let part = part_of(to);
        let mut have = std::fs::read(&part).unwrap_or_default();
        while have.len() < b.len() {
            have.push(b[have.len()]);
            std::fs::write(&part, &have).unwrap();
            let mut d = self.drops.guard();
            if d.as_ref().is_some_and(|(s, n)| s == sha && *n == have.len()) {
                *d = None;
                return Err("the connection dropped".into());
            }
            drop(d);
            if !go(have.len() as u64) {
                return Err("cancelled".into());
            }
        }
        std::fs::rename(part, to).map_err(|e| e.to_string())
    }
}

struct Pc(PathBuf);
impl Pc {
    fn new(name: &str) -> Pc {
        let d = std::env::temp_dir().join("foolmoon-tests").join(format!("mind-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Pc(d)
    }
    fn go(&self, shop: &Shop, asked: bool) -> Result<Option<u32>, Why> {
        self.with(shop, asked, u64::MAX / 2, &|| true)
    }
    fn with(&self, shop: &Shop, asked: bool, free: u64, may: &dyn Fn() -> bool) -> Result<Option<u32>, Why> {
        Shelf { root: &self.0, key: &key(), app: "0.9.0-beta.27", from: shop, open: &fake, free: &|| free, may, tell: &|_, _| {} }.renew(asked)
    }
    fn kept(&self) -> Kept {
        Kept::read(&self.0)
    }
    fn there(&self) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(&self.0).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n != "state.json").collect();
        v.sort();
        v
    }
}
impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_new_model_takes_the_place_of_the_old_and_one_is_kept_to_go_back_to() {
    let (pc, shop) = (Pc::new("swap"), Shop::default());
    assert_eq!(pc.go(&shop, false), Ok(None), "nothing there yet");
    shop.usual(1);
    assert_eq!(pc.go(&shop, false), Ok(Some(1)));
    assert_eq!((pc.kept().now, pc.kept().before, pc.there()), (1, 0, vec!["1".to_string()]));
    assert_eq!(shop.fetched.guard().len(), 4);
    shop.usual(2);
    assert_eq!(pc.go(&shop, false), Ok(Some(2)));
    assert_eq!(shop.fetched.guard().len(), 5, "only the piece that changed was fetched again");
    assert_eq!((pc.kept().now, pc.kept().before), (2, 1));
    assert_eq!(std::fs::read_to_string(pc.0.join("2/weights-1.bin")).unwrap(), "the same numbers");
    shop.usual(3);
    assert_eq!(pc.go(&shop, false), Ok(Some(3)));
    assert_eq!(pc.there(), ["2", "3"], "the one before the last is gone");
    assert_eq!(std::fs::read_to_string(pc.0.join("3/weights-1.bin")).unwrap(), "the same numbers", "it was shared with the one that is gone");
    assert_eq!(pc.go(&shop, false), Ok(None));
    // an older list, rightly signed once, is no way back
    shop.usual(2);
    assert_eq!(pc.go(&shop, true), Ok(None));
    assert_eq!(pc.kept().now, 3);
}

#[test]
fn a_newer_one_is_seen_by_its_list_alone_and_only_when_it_would_be_taken() {
    let (pc, shop) = (Pc::new("peek"), Shop::default());
    let peek = |app: &str| peek(&pc.0, &key(), app, &shop).map(|p| p.map(|p| p.version));
    assert_eq!(peek("0.9.0-beta.27"), Ok(None), "nothing was given out");
    shop.usual(1);
    pc.go(&shop, false).unwrap();
    assert_eq!(peek("0.9.0-beta.27"), Ok(None), "it is in use already");
    let (fetched, kept) = (shop.fetched.guard().len(), pc.kept());
    let mut v = shop.usual(2);
    assert_eq!(peek("0.9.0-beta.27"), Ok(Some(2)));
    assert_eq!((shop.fetched.guard().len(), pc.kept()), (fetched, kept), "looking fetches and changes nothing");
    assert_eq!(peek("0.9.0-beta.26"), Ok(None), "it is for a later app");
    // gone back from, or deleted: not told of again
    pc.go(&shop, false).unwrap();
    let mut k = pc.kept();
    k.back();
    k.save(&pc.0).unwrap();
    assert_eq!(peek("0.9.0-beta.27"), Ok(None));
    shop.usual(3);
    assert_eq!(peek("0.9.0-beta.27"), Ok(Some(3)));
    k.off = true;
    k.save(&pc.0).unwrap();
    assert_eq!(peek("0.9.0-beta.27"), Ok(None));
    // a list nobody signed is no news
    v["version"] = json!(9);
    *shop.list.guard() = Some((v.to_string(), sign("something else")));
    assert_eq!(peek("0.9.0-beta.27"), Err(Why::Signature));
}

#[test]
fn going_back_lasts_until_there_is_something_newer_or_it_is_asked_for() {
    let (pc, shop) = (Pc::new("back"), Shop::default());
    for v in 1..=2 {
        shop.usual(v);
        pc.go(&shop, false).unwrap();
    }
    let mut k = pc.kept();
    assert!(k.back());
    k.save(&pc.0).unwrap();
    assert_eq!((k.now, k.before, k.left), (1, 2, 2));
    assert_eq!(pc.go(&shop, false), Ok(None), "what was gone back from does not come by itself");
    assert_eq!(pc.go(&shop, true), Ok(Some(2)));
    assert_eq!((pc.kept().now, pc.kept().before, pc.kept().left), (2, 1, 0));
    // it breaks down later: the one before is back, and that one is not fetched again
    let mut k = pc.kept();
    k.broke(&pc.0);
    k.save(&pc.0).unwrap();
    assert_eq!((k.now, k.before, pc.there()), (1, 0, vec!["1".to_string()]));
    assert_eq!(pc.go(&shop, false), Ok(None));
    shop.usual(3);
    assert_eq!(pc.go(&shop, false), Ok(Some(3)));
    // deleted: none comes by itself
    let mut k = pc.kept();
    k.broke(&pc.0);
    k.off = true;
    k.save(&pc.0).unwrap();
    shop.usual(4);
    assert_eq!(pc.go(&shop, false), Ok(None));
    assert_eq!(pc.go(&shop, true), Ok(Some(4)));
    assert!(!pc.kept().off);
    assert!(!Kept::default().back());
}

#[test]
fn only_what_is_signed_for_a_model_is_taken() {
    let (pc, shop) = (Pc::new("signed"), Shop::default());
    shop.usual(1);
    let (text, sig) = shop.list.guard().clone().unwrap();
    let put = |t: &str, s: &str| *shop.list.guard() = Some((t.into(), s.into()));
    for (t, s) in [
        (text.replace("\"version\":1", "\"version\":9"), sig.clone()),
        (text.clone(), sig.replace('a', "b")),
        (text.clone(), String::new()),
        // the same key, but for an installer of that sum
        (text.clone(), hex(&signer().sign(format!("FoolMoon update\nFoolMoon_9.9.9_x64-setup.exe\n{}\n", updater::sha256_hex(text.as_bytes())).as_bytes()).to_bytes())),
        (text.clone(), hex(&SigningKey::from_bytes(&[8; 32]).sign(format!("FoolMoon update\n{SIGNED}\n{}\n", updater::sha256_hex(text.as_bytes())).as_bytes()).to_bytes())),
    ] {
        put(&t, &s);
        assert_eq!(pc.go(&shop, true), Err(Why::Signature));
    }
    assert!(shop.fetched.guard().is_empty() && pc.there().is_empty(), "nothing was fetched for them");
    put(&text, &format!("{sig}\n"));
    assert_eq!(pc.go(&shop, false), Ok(Some(1)));
}

#[test]
fn a_list_for_a_later_app_is_passed_over_and_one_with_wrong_names_refused() {
    let (pc, shop) = (Pc::new("list"), Shop::default());
    shop.usual(1);
    pc.go(&shop, false).unwrap();
    let good = shop.usual(2);
    let but = |k: &str, v: Value| { let mut g = good.clone(); g[k] = v; g };
    for v in [but("pack", json!(2)), but("engine", json!(99)), but("minApp", json!("0.9.0")), json!({"pack": 7, "engine": 1, "files": "otherwise"})] {
        shop.list(v);
        assert_eq!(pc.go(&shop, true), Ok(None));
    }
    assert_eq!(pc.kept().highest, 1, "one that is not for this app says nothing about what is newest");
    for n in ["../words.bin", "..", "a\\b", "C:x", "/etc", "con", "NUL.bin", "com1.txt", ".hidden", "pack.json", "Pack.JSON", "a b", "x.bin.part", "end.", "", "WORDS.bin", "ş.bin"] {
        let mut v = good.clone();
        v["files"].as_array_mut().unwrap().push(json!({"name": n, "size": 1, "sha256": "0".repeat(64)}));
        shop.list(v);
        assert!(matches!(pc.go(&shop, true), Err(Why::Broken(_))), "{n:?}");
    }
    let mut v = good.clone();
    v["files"][0]["size"] = json!(1u64 << 40);
    shop.list(v);
    assert!(matches!(pc.go(&shop, true), Err(Why::Broken(_))));
    let mut v = good.clone();
    v["files"][0]["sha256"] = json!("../../x");
    shop.list(v);
    assert!(matches!(pc.go(&shop, true), Err(Why::Broken(_))));
    let mut v = good.clone();
    v["files"].as_array_mut().unwrap().pop();
    shop.list(v);
    assert!(matches!(pc.go(&shop, true), Err(Why::Broken(_))), "without sentences to check it with");
    assert_eq!((pc.kept().now, pc.there()), (1, vec!["1".to_string()]));
    shop.list(good);
    assert_eq!(pc.go(&shop, false), Ok(Some(2)));
}

#[test]
fn a_file_that_is_missing_or_changed_leaves_the_old_model_in_use() {
    let (pc, shop) = (Pc::new("file"), Shop::default());
    shop.usual(1);
    pc.go(&shop, false).unwrap();
    let v = shop.usual(2);
    let sha = v["files"][2]["sha256"].as_str().unwrap().to_string();
    let right = shop.files.guard().remove(&sha).unwrap();
    assert_eq!(pc.go(&shop, false), Err(Why::Away("HTTP 404".into())));
    for wrong in [&b"numbers of X"[..], b"short"] {
        shop.files.guard().insert(sha.clone(), wrong.to_vec());
        assert_eq!(pc.go(&shop, false), Err(Why::Broken("weights-2.bin".into())));
    }
    shop.files.guard().insert(sha.clone(), vec![b'x'; 500]);
    assert!(pc.go(&shop, false).is_err(), "more than the list says");
    assert_eq!(pc.kept().now, 1);
    // right again: it comes by itself, for nothing was wrong with the model
    shop.files.guard().insert(sha, right);
    assert_eq!(pc.go(&shop, false), Ok(Some(2)));
    // a file somebody put beside the others is not taken along
    assert!(!pc.0.join("2/evil.bin").exists());
}

#[test]
fn a_model_that_misses_one_of_its_sentences_is_thrown_away() {
    let (pc, shop) = (Pc::new("check"), Shop::default());
    shop.usual(1);
    pc.go(&shop, false).unwrap();
    let mut v = 1;
    for words in ["kapat => app.open\nnaber => ", "kapat => \nnaber => ", "kapat => app.close\nnaber => app.close", "broken", "kapat => panic"] {
        v += 1;
        shop.put(v, &[("words.bin", words), ("weights-1.bin", "x"), ("check.jsonl", CHECK)]);
        assert!(matches!(pc.go(&shop, false), Err(Why::Failed(_))), "{words}");
        assert_eq!((pc.kept().now, pc.there()), (1, vec!["1".to_string()]));
        let n = shop.fetched.guard().len();
        assert_eq!(pc.go(&shop, false), Ok(None), "not again by itself");
        assert_eq!(shop.fetched.guard().len(), n);
    }
    for check in ["", "nonsense", "{\"say\":\"kapat\",\"jobs\":[{\"id\":\"app.close\"}]}"] {
        v += 1;
        shop.put(v, &[("words.bin", GOOD), ("weights-1.bin", "x"), ("check.jsonl", check)]);
        let r = pc.go(&shop, false);
        assert!(matches!(r, Err(Why::Failed(_) | Why::Broken(_))), "{check}: {r:?}");
    }
}

#[test]
fn a_download_that_was_broken_off_goes_on_where_it_stopped() {
    let (pc, shop) = (Pc::new("half"), Shop::default());
    let v = shop.usual(1);
    let sha = v["files"][1]["sha256"].as_str().unwrap().to_string();
    *shop.drops.guard() = Some((sha.clone(), 5));
    assert!(matches!(pc.go(&shop, false), Err(Why::Away(_))));
    assert_eq!(std::fs::read(pc.0.join("1.part/weights-1.bin.part")).unwrap(), b"the s");
    assert_eq!(pc.kept().now, 0, "half a model is none");
    // a game starts in the middle of it
    let n = std::cell::Cell::new(0);
    assert_eq!(pc.with(&shop, false, u64::MAX / 2, &|| { n.set(n.get() + 1); n.get() < 5 }), Err(Why::Later));
    assert!(pc.0.join("1.part/words.bin").exists());
    assert_eq!(pc.go(&shop, false), Ok(Some(1)));
    assert_eq!(shop.fetched.guard().iter().filter(|s| **s == updater::sha256_hex(GOOD.as_bytes())).count(), 1, "what was there is not fetched again");
    assert_eq!(pc.there(), ["1"]);
    assert!(!pc.0.join("1/weights-1.bin.part").exists());
}

#[test]
fn a_full_disk_or_the_end_of_luna_stops_it_before_anything_is_fetched() {
    let (pc, shop) = (Pc::new("room"), Shop::default());
    shop.usual(1);
    assert!(matches!(pc.with(&shop, true, ROOM, &|| true), Err(Why::Room(n)) if n > 0));
    assert_eq!(pc.with(&shop, true, u64::MAX / 2, &|| false), Err(Why::Later));
    assert!(shop.fetched.guard().is_empty());
    assert_eq!(pc.go(&shop, false), Ok(Some(1)));
}

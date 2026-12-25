//! A PC is wiped, and everything comes back from a friend who cannot read it.

use mooncall::back::Back;
use mooncall::seal::Proof;
use mooncall::server::{Server, Setup};
use mooncall::store::{Disk, Helpers};
use mooncall::{boxes, Config, Engine};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

fn disk(dir: &Path) -> Disk {
    Disk { dir: dir.into(), read: |p| std::fs::read(p).ok(), write: |p, b| std::fs::write(p, b) }
}
fn folder(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mooncall-b-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}
async fn boot(dir: &Path, name: &str) -> Arc<Engine> {
    if !dir.join("book.json").exists() {
        std::fs::write(dir.join("book.json"), format!(r#"{{"name":"{name}","helpers":"off"}}"#)).unwrap();
    }
    Engine::start(Config { hide: false, disk: disk(dir), downloads: dir.join("down"), name: name.into(), sink: Box::new(|_| {}) }).await.unwrap()
}
async fn until(what: &str, f: impl Fn() -> bool) {
    for _ in 0..800 {
        if f() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("waited too long for: {what}");
}
fn live(e: &Engine, id: &str) -> bool {
    e.here(id)
}
async fn friends(a: &Engine, b: &Engine) {
    b.join(&a.invite().unwrap()).unwrap();
    until("friends", || live(a, b.id()) && live(b, a.id())).await;
}
fn texts(e: &Engine, conv: &str) -> Vec<String> {
    e.page(conv, None).iter().map(|m| m.text.clone()).collect()
}
fn keep(e: &Engine) -> Value {
    e.snapshot()["keep"].clone()
}
/// Every byte a PC has in a folder.
fn all(dir: &Path) -> Vec<u8> {
    let mut out = vec![];
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if e.path().is_dir() { out.extend(all(&e.path())) } else { out.extend(std::fs::read(e.path()).unwrap()) }
    }
    out
}
fn says(b: &[u8], what: &str) -> bool {
    b.windows(what.len()).any(|w| w == what.as_bytes())
}
async fn back(key: &str, code: &str) -> Arc<Back> {
    let b = Back::start(key, Helpers::Off, "", Box::new(|_| {})).await.unwrap();
    b.code(code).unwrap();
    b
}
/// A line that breaks just then is tried again, as the app does by itself.
async fn round(e: &Arc<Engine>) {
    for _ in 0..20 {
        if e.keep_round().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
}
async fn found(b: &Back, n: usize) {
    until("somebody who has it", || b.snapshot()["found"].as_array().unwrap().len() == n).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn after_a_wipe_everything_comes_back_from_a_friend() {
    let (da, db, dc) = (folder("ada"), folder("bora"), folder("can"));
    let (a, b, c) = (boot(&da, "Ada").await, boot(&db, "Bora").await, boot(&dc, "Can").await);
    friends(&a, &b).await;
    friends(&a, &c).await;
    let (ia, ib) = (a.id().to_string(), b.id().to_string());
    let jpeg = [&[0xff, 0xd8, 0xff, 0xc0, 0, 17, 8, 0, 9, 0, 7][..], &[0; 20]].concat();
    a.set_look(mooncall::look::Look { about: "gizli bahçe".into(), ..Default::default() }, Some(jpeg), None).unwrap();
    a.friend_nick(&ib, "Boracık");
    for i in 0..450 {
        a.say(&ib, &format!("gizli söz {i}"), None).unwrap();
    }
    until("all arrived", || texts(&b, &ia).last().is_some_and(|t| t == "gizli söz 449")).await;
    b.say(&ia, "cevap", None).unwrap();
    until("the answer", || texts(&a, &ib).last().is_some_and(|t| t == "cevap")).await;

    // nothing leaves before the key was written down
    round(&a).await;
    assert!(keep(&b)["held"].as_array().unwrap().is_empty());
    let key = a.keep_key();
    a.keep_saved_key();
    round(&a).await;
    assert_eq!(keep(&a)["with"].as_array().unwrap().len(), 2, "{}", keep(&a));
    assert_eq!((keep(&b)["held"][0]["name"].as_str(), keep(&c)["held"].as_array().unwrap().len()), (Some("Ada"), 1));
    // whoever keeps it finds nothing in it
    let box_ = all(&dc.join("kept"));
    assert!(box_.len() > 8000 && !says(&box_, "gizli") && !says(&box_, "Bora") && !says(&box_, &key) && !says(&box_, &std::fs::read_to_string(da.join("key.json")).unwrap()));

    // only what changed goes: one more message is one page and the book
    let pieces = |d: &Path| std::fs::read_dir(d.join("kept").join(&ia)).unwrap().flatten().map(|e| (e.file_name(), e.metadata().unwrap().modified().unwrap())).filter(|e| e.0.to_string_lossy().ends_with(".piece")).collect::<Vec<_>>();
    let was = pieces(&dc);
    a.say(&ib, "son söz", None).unwrap();
    until("it arrived", || texts(&b, &ia).last().is_some_and(|t| t == "son söz")).await;
    round(&a).await;
    let is = pieces(&dc);
    assert_eq!(is.len(), was.len());
    assert!(is.iter().filter(|p| !was.contains(p)).count() <= 2, "{was:?} {is:?}");

    // the PC is wiped
    a.stop().await;
    std::fs::remove_dir_all(&da).unwrap();
    std::fs::create_dir_all(&da).unwrap();

    // another key finds nothing, and a made-up one is told apart at once
    let n = back(&mooncall::seal::new_key(), &c.invite().unwrap()).await;
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(n.snapshot()["found"].as_array().unwrap().is_empty());
    assert!(n.fetch(&Proof::default()).await.is_err_and(|e| e == "nobody"));
    n.stop().await;
    assert!(Back::start("MOONKEY-0000", Helpers::Off, "", Box::new(|_| {})).await.is_err_and(|e| e == "key"));

    let r = back(&key, &c.invite().unwrap()).await;
    found(&r, 1).await;
    assert_eq!(r.snapshot()["found"][0]["name"], "Can");
    assert!(r.snapshot()["second"].is_null());
    let got = r.fetch(&Proof::default()).await.unwrap();
    r.stop().await;
    assert_eq!(got.put(&disk(&da)).unwrap(), 452);
    assert_eq!(c.snapshot()["friends"].as_array().unwrap().len(), 1, "whoever came back is nobody new");

    // the same person again, for everybody
    let a = boot(&da, "somebody").await;
    assert_eq!(a.id(), ia);
    until("bora is here", || live(&a, &ib)).await;
    let s = a.snapshot();
    assert_eq!((s["me"]["name"].as_str(), s["me"]["look"]["about"].as_str()), (Some("Ada"), Some("gizli bahçe")));
    assert!(a.picture(s["me"]["look"]["pic"].as_str().unwrap()).is_some());
    assert!(s["friends"].as_array().unwrap().iter().any(|f| f["nick"] == "Boracık"));
    assert_eq!(texts(&a, &ib).last().unwrap(), "son söz");
    b.say(&ia, "hoş geldin", None).unwrap();
    until("a new word", || texts(&a, &ib).last().is_some_and(|t| t == "hoş geldin")).await;
    // the same key goes on, and those who kept it take it from here on
    assert_eq!((a.keep_key(), keep(&a)["saved"].as_bool()), (key, Some(true)));
    until("can is here", || live(&a, c.id())).await;
    round(&a).await;
    assert_eq!((keep(&a)["with"].as_array().unwrap().len(), keep(&a)["other"].as_str()), (2, Some("")));

    // no longer friends: what was kept goes
    c.friend_remove(&ia);
    assert!(all(&dc.join("kept")).is_empty());
    b.keep_hold(false);
    assert!(all(&db.join("kept")).is_empty());
    for e in [a, b, c] {
        e.stop().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_of_ones_own_keeps_it_when_no_friend_does() {
    let (da, ds) = (folder("fuat"), folder("server"));
    let at = |d: &Path| Setup { dir: d.into(), name: "Şirket".into(), relay: Some(String::new()), port: 0, room: 1 << 20 };
    let s = Server::start(at(&ds)).await.unwrap();
    let a = boot(&da, "Fuat").await;
    a.keep_friends(false);
    a.keep_saved_key();
    assert_eq!(a.keep_server("MOON-X").unwrap_err(), "code");
    // the right server, the wrong word
    let mut wrong = mooncall::code::Code::read(&s.code()).unwrap();
    wrong.secret = [1; 16];
    a.keep_server(&wrong.write()).unwrap();
    round(&a).await;
    assert_eq!((keep(&a)["server"]["bad"].as_str(), s.holds().0), (Some("no"), 0));
    a.keep_server(&s.code()).unwrap();
    round(&a).await;
    assert_eq!((keep(&a)["server"]["bad"].as_str(), s.holds().0), (Some(""), 1), "{}", keep(&a));
    assert!(!says(&all(&ds), "Fuat"));
    let (key, id) = (a.keep_key(), a.id().to_string());
    a.stop().await;

    // the server starts again and is still the same one
    let code = s.code();
    s.stop().await;
    drop(s);
    let s = Server::start(at(&ds)).await.unwrap();
    let who = |c: &str| mooncall::code::Code::read(c).map(|c| (c.id, c.secret));
    assert_eq!((who(&s.code()), s.holds().0), (who(&code), 1));
    let r = back(&key, &s.code()).await;
    found(&r, 1).await;
    assert_eq!(r.snapshot()["found"][0]["name"], "Şirket");
    let dn = folder("fuat-new");
    r.fetch(&Proof::default()).await.unwrap().put(&disk(&dn)).unwrap();
    r.stop().await;
    let a = boot(&dn, "x").await;
    assert_eq!(a.id(), id);
    assert!(keep(&a)["server"].is_object() && keep(&a)["friends"] == false);
    a.stop().await;
    s.stop().await;
    std::fs::write(ds.join("server.json"), "{").unwrap();
    assert!(Server::start(at(&ds)).await.is_err(), "a broken file is not written over");
}

/// Over the real helper servers, with no code and no way in the same network: the friend finds whoever is back by themselves.
/// Not run by itself, because it needs the internet: cargo test --test back -- --ignored
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn a_friend_far_away_finds_the_new_pc_by_themselves() {
    let (da, db) = (folder("gul"), folder("hale"));
    for (d, n) in [(&da, "Gul"), (&db, "Hale")] {
        std::fs::write(d.join("book.json"), format!(r#"{{"name":"{n}","helpers":"free","hide":true}}"#)).unwrap();
    }
    let (a, b) = (boot(&da, "").await, boot(&db, "").await);
    for _ in 0..80 {
        if a.snapshot()["online"] == true && b.snapshot()["online"] == true { break; }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }
    friends(&a, &b).await;
    a.keep_saved_key();
    round(&a).await;
    let key = a.keep_key();
    assert_eq!(keep(&b)["held"].as_array().unwrap().len(), 1, "{}", keep(&a));
    a.stop().await;
    let r = Back::start(&key, Helpers::Free, "", Box::new(|_| {})).await.unwrap();
    let t = std::time::Instant::now();
    while r.snapshot()["found"].as_array().unwrap().is_empty() {
        assert!(t.elapsed().as_secs() < 200, "nobody came");
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    println!("found after {:?}", t.elapsed());
    r.fetch(&Proof::default()).await.unwrap().put(&disk(&folder("gul-new"))).unwrap();
    r.stop().await;
    b.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_second_step_a_new_key_and_two_pcs_at_once() {
    let (da, db) = (folder("deniz"), folder("ece"));
    let (a, b) = (boot(&da, "Deniz").await, boot(&db, "Ece").await);
    friends(&a, &b).await;
    let (ia, ib) = (a.id().to_string(), b.id().to_string());
    a.say(&ib, "merhaba", None).unwrap();
    a.keep_saved_key();
    assert_eq!(a.keep_passkey("abc", "Phone", "x").unwrap_err(), "late");
    let code = a.keep_second_new();
    a.keep_second_on().unwrap();
    let answer = mooncall::look::b64(&[9; 32]);
    a.keep_passkey("abc", "Phone", &answer).unwrap();
    round(&a).await;
    let old = a.keep_key();

    let r = back(&old, &b.invite().unwrap()).await;
    found(&r, 1).await;
    assert_eq!(r.snapshot()["second"][0]["name"], "Phone");
    assert!(r.fetch(&Proof::default()).await.is_err_and(|e| e == "second"));
    assert!(r.fetch(&Proof { code: "AAAA-AAAA-AAAA-AAAA-AAAA".into(), ..Default::default() }).await.is_err_and(|e| e == "second"));
    r.fetch(&Proof { passkey: "abc".into(), answer, ..Default::default() }).await.unwrap();
    let got = r.fetch(&Proof { code, ..Default::default() }).await.unwrap();
    r.stop().await;

    // another PC takes over while this one still runs: this one notices and stops writing over it
    let dn = folder("deniz-new");
    got.put(&disk(&dn)).unwrap();
    a.stop().await;
    let n = boot(&dn, "x").await;
    until("ece is here", || live(&n, &ib)).await;
    round(&n).await;
    assert!(!keep(&n)["second"].is_null() && keep(&n)["with"].as_array().unwrap().len() == 1, "{}", keep(&n));
    n.stop().await;
    let a = boot(&da, "Deniz").await;
    until("ece is here", || live(&a, &ib) && live(&b, &ia)).await;
    a.say(&ib, "eski", None).unwrap();
    round(&a).await;
    assert_eq!(keep(&a)["other"], "Ece");
    a.keep_here();
    round(&a).await;
    assert_eq!(keep(&a)["other"], "");

    // a new key: the old one finds nothing any more
    let new = a.keep_new_key();
    assert_ne!(new, old);
    a.keep_second_off();
    a.keep_saved_key();
    round(&a).await;
    let (r, s) = (back(&new, &b.invite().unwrap()).await, back(&old, &b.invite().unwrap()).await);
    found(&r, 1).await;
    assert!(r.fetch(&Proof::default()).await.is_ok());
    assert!(s.snapshot()["found"].as_array().unwrap().is_empty());
    r.stop().await;
    s.stop().await;

    // no longer with friends: they are told
    a.keep_friends(false);
    round(&a).await;
    until("it is gone there", || keep(&b)["held"].as_array().unwrap().is_empty()).await;
    a.stop().await;
    b.stop().await;
    assert_eq!(boxes::ALPN, b"foolmoon/keep/1");
}

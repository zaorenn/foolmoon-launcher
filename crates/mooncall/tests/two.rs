//! Whole engines talking to each other on this PC, with no helper server.

use mooncall::store::{Disk, Message, Way};
use mooncall::{Config, Engine};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Pc {
    e: Arc<Engine>,
    heard: Arc<Mutex<Vec<Value>>>,
    dir: PathBuf,
}

fn disk(dir: &std::path::Path) -> Disk {
    Disk { dir: dir.into(), read: |p| std::fs::read(p).ok(), write: |p, b| std::fs::write(p, b) }
}

async fn boot(dir: PathBuf, name: &str) -> Pc {
    let heard = Arc::new(Mutex::new(vec![]));
    let h = heard.clone();
    let e = Engine::start(Config { disk: disk(&dir), downloads: dir.join("down"), name: name.into(), sink: Box::new(move |v| h.lock().unwrap().push(v)) }).await.unwrap();
    Pc { e, heard, dir }
}

async fn pc(test: &str, name: &str) -> Pc {
    let dir = std::env::temp_dir().join(format!("mooncall-t-{}-{test}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("book.json"), format!(r#"{{"name":"{name}","helpers":"off"}}"#)).unwrap();
    boot(dir, name).await
}

impl Pc {
    async fn until(&self, what: &str, f: impl Fn(&Pc) -> bool) {
        for _ in 0..600 {
            if f(self) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("waited too long for: {what}\n{:#}", self.e.snapshot());
    }
    async fn event(&self, t: &str) -> Value {
        let find = |p: &Pc| p.heard.lock().unwrap().iter().position(|v| v["t"] == t);
        self.until(t, |p| find(p).is_some()).await;
        let at = find(self).unwrap();
        self.heard.lock().unwrap().remove(at)
    }
    fn live(&self, id: &str) -> bool {
        self.e.snapshot()["friends"].as_array().unwrap().iter().any(|f| f["id"] == id && !f["live"].is_null())
    }
    fn texts(&self, conv: &str) -> Vec<String> {
        self.e.page(conv, None).iter().filter(|m| m.call.is_none()).map(|m| m.text.clone()).collect()
    }
    fn msg(&self, conv: &str, id: &str) -> Message {
        self.e.page(conv, None).into_iter().find(|m| m.id == id).expect("the message is there")
    }
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn friends(a: &Pc, b: &Pc) {
    b.e.join(&a.e.invite().unwrap()).unwrap();
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());
    a.until("b is online", |p| p.live(&ib)).await;
    b.until("a is online", |p| p.live(&ia)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_code_makes_two_friends_once() {
    let (a, b, c) = (pc("code", "Ada").await, pc("code", "Bora").await, pc("code", "Can").await);
    let code = a.e.invite().unwrap();
    b.e.join(&code).unwrap();
    assert_eq!(b.e.join("MOON-NOTHING").unwrap_err(), "code");
    assert_eq!(a.e.join(&code).unwrap_err(), "self");
    assert_eq!(a.event("friend").await["name"], "Bora");
    assert_eq!(b.event("friend").await["name"], "Ada");
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());
    b.until("a is online", |p| p.live(&ia)).await;
    a.until("the way is known", |p| p.e.snapshot()["friends"][0]["live"]["way"] == "home").await;
    assert_eq!(a.e.check_words(&ib), b.e.check_words(&ia));
    assert_eq!(a.e.check_words(&ib).len(), 35);

    // the same code opens nothing for the next one, who learns nothing either
    c.e.join(&code).unwrap();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(a.e.snapshot()["friends"].as_array().unwrap().len() == 1);
    assert!(c.e.snapshot()["friends"].as_array().unwrap().is_empty());
    assert_eq!(c.e.snapshot()["waiting"].as_array().unwrap().len(), 1);

    // a new name is seen by the friend
    a.e.set_me("Ada L.", 200);
    b.until("the new name", |p| p.e.snapshot()["friends"][0]["name"] == "Ada L.").await;

    // blocked: gone for the other, and no way back in
    a.e.friend_block(&ib, true);
    b.until("a is gone", |p| !p.live(&ia)).await;
    b.e.say(&ia, "hey?", None).unwrap();
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert!(a.texts(&ib).is_empty() && !b.live(&ia));
    a.e.friend_block(&ib, false);
    a.until("what waited arrives", |p| p.texts(&ib) == ["hey?"]).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn messages_arrive_wait_and_are_taken_back() {
    let (a, b) = (pc("talk", "Ada").await, pc("talk", "Bora").await);
    friends(&a, &b).await;
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());
    let m = a.e.say(&ib, "  hello\nthere ", None).unwrap();
    b.until("hello", |p| p.texts(&ia) == ["hello\nthere"]).await;
    a.until("it arrived", |p| p.msg(&ib, &m.id).got == [ib.clone()]).await;
    assert_eq!(b.e.snapshot()["friends"][0]["unread"], 1);
    b.e.read(&ia);
    a.until("it was seen", |p| p.msg(&ib, &m.id).seen == [ib.clone()]).await;
    assert_eq!(b.e.snapshot()["friends"][0]["unread"], 0);
    b.e.react(&ia, &m.id, "🌙");
    a.until("a moon", |p| p.msg(&ib, &m.id).react.get(&ib).is_some_and(|r| r == "🌙")).await;
    b.e.react(&ia, &m.id, "<b>");
    a.until("no moon", |p| p.msg(&ib, &m.id).react.is_empty()).await;
    a.e.typing(&ib);
    assert_eq!(b.event("typing").await["conv"], ia.as_str());

    // b goes away; a writes, thinks again about one of them, and both wait
    let dir = b.dir.clone();
    b.e.stop().await;
    a.until("b is gone", |p| !p.live(&ib)).await;
    for i in 0..250 {
        a.e.say(&ib, &format!("while away {i}"), None).unwrap();
    }
    a.e.take_back(&ib, &m.id);
    let b2 = boot(dir, "Bora").await;
    b2.until("all of it, in order", |p| p.texts(&ia).last().is_some_and(|t| t == "while away 249")).await;
    b2.until("the first is taken back", |p| p.e.page(&ia, None).len() == 60 && {
        let mut all = vec![];
        let mut before: Option<String> = None;
        loop {
            let page = p.e.page(&ia, before.as_deref());
            if page.is_empty() { break; }
            before = Some(page[0].id.clone());
            all.splice(0..0, page);
        }
        all.len() == 251 && all[0].gone && all[0].text.is_empty() && (0..250).all(|i| all[i + 1].text == format!("while away {i}"))
    }).await;

    // someone else's message cannot be taken back for them
    let t = b2.e.say(&ia, "mine", None).unwrap();
    a.until("mine", |p| p.texts(&ib).last().is_some_and(|t| t == "mine")).await;
    a.e.take_back(&ib, &t.id);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(b2.msg(&ia, &t.id).text, "mine");
    assert_eq!(a.e.say(&ib, " \u{200b} ", None).unwrap_err(), "empty");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_file_moves_only_after_a_yes_and_goes_on_after_a_break() {
    let (a, b) = (pc("file", "Ada").await, pc("file", "Bora").await);
    friends(&a, &b).await;
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());
    let src = a.dir.join("film.scr");
    let bytes: Vec<u8> = (0..40_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
    std::fs::write(&src, &bytes).unwrap();
    let m = a.e.offer(&ib, src.to_str().unwrap()).unwrap();
    b.until("the offer", |p| !p.e.page(&ia, None).is_empty()).await;
    let f = b.msg(&ia, &m.id).file.unwrap();
    assert_eq!((f.name.as_str(), f.size, f.danger, f.way, f.path), ("film.scr", 40_000_000, true, Way::Offered, None));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!b.dir.join("down").exists(), "nothing is written before the yes");

    b.e.take(&ia, &m.id).unwrap();
    b.until("some of it", |p| p.e.snapshot()["moving"][0]["at"].as_u64().unwrap_or(0) > 1_000_000).await;
    // the connection breaks in the middle, twice; it goes on by itself
    let dir = b.dir.clone();
    b.e.stop().await;
    let part = std::fs::metadata(dir.join(format!("down/{}.moonpart", m.id))).map(|m| m.len());
    let b2 = boot(dir.clone(), "Bora").await;
    b2.until("the whole of it", |p| p.msg(&ia, &m.id).file.unwrap().way == Way::Done).await;
    let to = PathBuf::from(b2.msg(&ia, &m.id).file.unwrap().path.unwrap());
    assert_eq!(to, dir.join("down/film.scr"));
    assert!(std::fs::read(&to).unwrap() == bytes, "the same file ({part:?} had arrived before the break)");
    #[cfg(windows)]
    assert!(std::fs::read_to_string(format!("{}:Zone.Identifier", to.display())).unwrap().contains("ZoneId=3"));
    a.until("the sender knows", |p| p.msg(&ib, &m.id).file.unwrap().taken == [ib.clone()]).await;
    assert_eq!(b2.e.take(&ia, &m.id).unwrap_err(), "done");

    // the same name again stands beside the first; a changed file is not sent as the offered one
    let again = a.e.offer(&ib, src.to_str().unwrap()).unwrap();
    b2.until("offer 2", |p| p.e.page(&ia, None).len() == 2).await;
    std::fs::write(&src, b"something else").unwrap();
    b2.e.take(&ia, &again.id).unwrap();
    b2.until("it failed", |p| p.msg(&ia, &again.id).file.unwrap().way == Way::Failed).await;
    // refused
    let small = a.e.offer(&ib, src.to_str().unwrap()).unwrap();
    b2.until("offer 3", |p| p.e.page(&ia, None).len() == 3).await;
    b2.e.file_cancel(&ia, &small.id);
    assert_eq!(a.event("refused").await["id"], small.id.as_str());
    assert_eq!(b2.msg(&ia, &small.id).file.unwrap().way, Way::Refused);
    // and taken after all
    b2.e.take(&ia, &small.id).unwrap();
    b2.until("the small one", |p| p.msg(&ia, &small.id).file.unwrap().way == Way::Done).await;
    assert!(dir.join("down/film (2).scr").exists());
    assert_eq!(a.e.offer(&ib, a.dir.to_str().unwrap()).unwrap_err(), "missing");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_call_rings_connects_carries_and_ends() {
    let (a, b) = (pc("call", "Ada").await, pc("call", "Bora").await);
    friends(&a, &b).await;
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());
    // said no
    a.e.call_start(&ib).unwrap();
    b.until("it rings", |p| p.e.snapshot()["ringing"]["from"] == ia.as_str()).await;
    assert_eq!(a.e.call_start(&ib).unwrap_err(), "busy");
    b.e.call_answer(false).unwrap();
    assert_eq!(a.event("call-over").await["why"], "declined");
    // given up before the answer
    a.e.call_start(&ib).unwrap();
    b.until("it rings again", |p| !p.e.snapshot()["ringing"].is_null()).await;
    a.e.call_leave();
    b.until("it stops", |p| p.e.snapshot()["ringing"].is_null()).await;
    assert_eq!(b.e.call_answer(true).unwrap_err(), "over");
    let kinds: Vec<String> = b.e.page(&ia, None).into_iter().filter_map(|m| m.call.map(|c| c.kind)).collect();
    assert_eq!(kinds, ["declined", "missed"]);

    // both at the same moment: one call
    let (x, y) = (a.e.clone(), b.e.clone());
    let (p, q) = (ib.clone(), ia.clone());
    let _ = tokio::join!(tokio::spawn(async move { x.call_start(&p) }), tokio::spawn(async move { y.call_start(&q) }));
    if !b.e.snapshot()["ringing"].is_null() {
        b.e.call_answer(true).unwrap();
    } else if !a.e.snapshot()["ringing"].is_null() {
        a.e.call_answer(true).unwrap();
    }
    a.until("in it", |p| p.e.snapshot()["call"]["peers"][0] == ib.as_str()).await;
    b.until("in it", |p| p.e.snapshot()["call"]["peers"][0] == ia.as_str()).await;
    a.until("one id", |p| p.e.snapshot()["call"]["id"] == b.e.snapshot()["call"]["id"]).await;

    // what the pages say to each other, without addresses
    a.e.rtc(&ib, serde_json::json!({"type": "offer", "sdp": "v=0\r\na=candidate:1 1 udp 1 203.0.113.5 9 typ host\r\na=mid:0\r\n"})).unwrap();
    assert_eq!(b.event("rtc").await["data"]["sdp"], "v=0\r\na=mid:0\r\n");

    // and their packets, both ways, also ones larger than a datagram
    let (ipa, pa) = a.e.media(&ib).await.unwrap();
    let (ipb, pb) = b.e.media(&ia).await.unwrap();
    let (sa, sb) = (tokio::net::UdpSocket::bind((ipa.as_str(), 0)).await.unwrap(), tokio::net::UdpSocket::bind((ipb.as_str(), 0)).await.unwrap());
    let big: Vec<u8> = (0..1400).map(|i| (i % 251) as u8).collect();
    let mut buf = [0u8; 2000];
    let mut came = (0, 0);
    for _ in 0..200 {
        sa.send_to(&big, (ipa.as_str(), pa)).await.unwrap();
        sb.send_to(b"small", (ipb.as_str(), pb)).await.unwrap();
        while let Ok(Ok(n)) = tokio::time::timeout(Duration::from_millis(5), sb.recv(&mut buf)).await {
            assert_eq!(&buf[..n], &big[..]);
            came.0 += 1;
        }
        while let Ok(Ok(n)) = tokio::time::timeout(Duration::from_millis(5), sa.recv(&mut buf)).await {
            assert_eq!(&buf[..n], b"small");
            came.1 += 1;
        }
        if came.0 > 50 && came.1 > 50 {
            break;
        }
    }
    assert!(came.0 > 50 && came.1 > 50, "{came:?}");
    b.e.call_leave();
    a.until("over", |p| p.e.snapshot()["call"].is_null()).await;
    assert_eq!(a.e.media(&ib).await.unwrap_err(), "over");
    assert_eq!(a.e.page(&ib, None).last().unwrap().call.as_ref().unwrap().kind, "talked");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_group_introduces_its_members_and_rings_them_all() {
    let (a, b, c) = (pc("room", "Ada").await, pc("room", "Bora").await, pc("room", "Can").await);
    friends(&a, &b).await;
    friends(&a, &c).await;
    let (ia, ib, ic) = (a.e.id().to_string(), b.e.id().to_string(), c.e.id().to_string());
    let g = a.e.room_new("Moon crew", &[ib.clone(), ic.clone()]).unwrap();
    assert_eq!(b.event("room").await["room"], "Moon crew");
    c.event("room").await;
    b.e.room_answer(&g, true);
    c.e.room_answer(&g, true);
    let up = |id: String| move |p: &Pc| p.e.snapshot()["groups"][0]["members"].as_array().is_some_and(|m| m.iter().any(|m| m["id"] == id.as_str() && !m["live"].is_null()));
    b.until("b sees c, who is no friend", up(ic.clone())).await;
    c.until("c sees b", up(ib.clone())).await;
    c.e.say(&g, "hi all", None).unwrap();
    a.until("a has it", |p| p.texts(&g) == ["hi all"]).await;
    b.until("b has it", |p| p.texts(&g) == ["hi all"]).await;
    // knowing someone from a group is not being friends
    assert_eq!(b.e.say(&ic, "psst", None).unwrap_err(), "nobody");

    b.e.call_start(&g).unwrap();
    a.until("a rings", |p| !p.e.snapshot()["ringing"].is_null()).await;
    c.until("c rings", |p| !p.e.snapshot()["ringing"].is_null()).await;
    a.e.call_answer(true).unwrap();
    c.e.call_answer(true).unwrap();
    for (p, x, y) in [(&a, &ib, &ic), (&b, &ia, &ic), (&c, &ia, &ib)] {
        p.until("everyone is in", |p| {
            let v = p.e.snapshot()["call"]["peers"].clone();
            v.as_array().is_some_and(|v| v.len() == 2 && v.iter().any(|i| i == x.as_str()) && v.iter().any(|i| i == y.as_str()))
        })
        .await;
    }
    b.e.call_leave();
    a.until("b left, the call goes on", |p| p.e.snapshot()["call"]["peers"].as_array().is_some_and(|v| v.len() == 1)).await;
    // b still sees that it goes on, and comes back to the same one without ringing anybody
    let id = a.e.snapshot()["call"]["id"].clone();
    assert_eq!(b.e.snapshot()["groups"][0]["going"], 2);
    assert_eq!(b.e.call_start(&g).unwrap(), id.as_str().unwrap());
    b.until("b is back", |p| p.e.snapshot()["call"]["peers"].as_array().is_some_and(|v| v.len() == 2) && p.e.snapshot()["call"]["since"] != 0).await;
    a.until("a has b again", |p| p.e.snapshot()["call"]["peers"].as_array().is_some_and(|v| v.len() == 2)).await;
    assert_eq!(b.e.snapshot()["groups"][0]["going"], 0);
    b.e.call_leave();
    // one who was away hears of it when they come
    c.e.call_leave();
    a.until("a is alone", |p| p.e.snapshot()["call"].is_null()).await;
    b.until("nothing goes on", |p| p.e.snapshot()["groups"][0]["going"] == 0).await;
    a.e.call_start(&g).unwrap();
    c.until("c rings again", |p| !p.e.snapshot()["ringing"].is_null()).await;
    b.e.stop().await;
    c.e.call_answer(true).unwrap();
    a.until("a and c talk", |p| p.e.snapshot()["call"]["peers"].as_array().is_some_and(|v| v.len() == 1)).await;
    let b = boot(b.dir.clone(), "Bora").await;
    b.until("b hears of the call", |p| p.e.snapshot()["groups"][0]["going"].as_u64() > Some(0)).await;
    assert!(b.e.snapshot()["ringing"].is_null(), "nothing rings for it");
    a.e.call_leave();
    b.until("nothing goes on any more", |p| p.e.snapshot()["groups"][0]["going"] == 0).await;
    c.until("over", |p| p.e.snapshot()["call"].is_null()).await;

    // taken out: no way to talk to the ones only the group had in common
    a.e.room_member(&g, &ib, false).unwrap();
    c.until("c no longer has b", |p| p.e.snapshot()["groups"][0]["members"].as_array().unwrap().len() == 2).await;
    b.until("b is alone in it", |p| p.e.say(&g, "still here?", None).is_err()).await;
    assert!(b.texts(&g).contains(&"hi all".to_string()), "what was written stays readable");
}

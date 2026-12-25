//! Whole engines talking to each other on this PC, with no helper server.

use mooncall::side::Gift;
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
    let e = Engine::start(Config { hide: false, disk: disk(&dir), downloads: dir.join("down"), name: name.into(), sink: Box::new(move |v| h.lock().unwrap().push(v)) }).await.unwrap();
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
    fn pool(&self, conv: &str) -> Vec<Value> {
        self.e.pool_list(conv).as_array().unwrap().clone()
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

/// The code a yes to somebody found by @name hands over: good for a friend, and not shown among those one gives away.
#[tokio::test(flavor = "multi_thread")]
async fn a_yes_to_an_ask_makes_a_friend() {
    let (a, b) = (pc("yes", "Ay").await, pc("yes", "Can").await);
    let code = a.e.invite_answer().unwrap();
    assert!(a.e.snapshot()["invites"].as_array().unwrap().is_empty());
    b.e.join(&code).unwrap();
    let ib = b.e.id().to_string();
    a.until("b is a friend", |p| p.live(&ib)).await;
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
async fn a_file_for_one_who_is_away_waits_for_both_of_them() {
    let (a, b) = (pc("later", "Ada").await, pc("later", "Bora").await);
    friends(&a, &b).await;
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());
    let dir = b.dir.clone();
    b.e.stop().await;
    a.until("b is gone", |p| !p.live(&ib)).await;
    let src = a.dir.join("plan.pdf");
    std::fs::write(&src, vec![7u8; 300_000]).unwrap();
    let m = a.e.offer(&ib, src.to_str().unwrap()).unwrap();
    // it is there when b comes, still only offered
    let b2 = boot(dir.clone(), "Bora").await;
    b2.until("the offer", |p| p.e.page(&ia, None).iter().any(|x| x.id == m.id)).await;
    assert_eq!(b2.msg(&ia, &m.id).file.unwrap().way, Way::Offered);
    // b says yes while a is away; it comes once a is back
    let home = a.dir.clone();
    a.e.stop().await;
    b2.until("a is gone", |p| !p.live(&ia)).await;
    b2.e.take(&ia, &m.id).unwrap();
    assert_eq!(b2.msg(&ia, &m.id).file.unwrap().way, Way::Asked);
    let a2 = boot(home, "Ada").await;
    b2.until("the file", |p| p.msg(&ia, &m.id).file.unwrap().way == Way::Done).await;
    assert_eq!(std::fs::metadata(dir.join("down/plan.pdf")).unwrap().len(), 300_000);
    a2.until("the sender knows", |p| p.msg(&ib, &m.id).file.unwrap().taken == [ib.clone()]).await;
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

#[tokio::test(flavor = "multi_thread")]
async fn a_code_opens_a_group_for_many_and_its_pool_is_handed_on() {
    let (a, b, c) = (pc("pool", "Ada").await, pc("pool", "Bora").await, pc("pool", "Can").await);
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());
    // a group with nobody in it yet, and a code anyone may use
    let g = a.e.room_new("Moon makers", &[]).unwrap();
    let code = a.e.room_code(&g, false).unwrap();
    assert_eq!(a.e.room_code(&g, false).unwrap(), code, "one code stays the code");
    b.e.join(&code).unwrap();
    c.e.join(&code).unwrap();
    for p in [&b, &c] {
        assert_eq!(p.event("room-open").await["conv"], g.as_str());
        p.until("everyone sees everyone", |p| p.e.snapshot()["groups"][0]["members"].as_array().is_some_and(|m| m.len() == 3 && m.iter().filter(|m| !m["live"].is_null()).count() == 2)).await;
        assert!(p.e.snapshot()["friends"].as_array().unwrap().is_empty(), "the code of a group makes no friends");
        assert_eq!(p.e.snapshot()["groups"][0]["name"], "Moon makers");
    }
    assert_eq!(b.e.room_code(&g, false).unwrap_err(), "owner");

    // a file, a link and a look
    let src = a.dir.join("wall.png");
    let bytes: Vec<u8> = (0..3_000_000u32).map(|i| (i.wrapping_mul(2654435761) >> 11) as u8).collect();
    std::fs::write(&src, &bytes).unwrap();
    let id = a.e.pool_add(&g, "file", "", "the red one", src.to_str().unwrap()).unwrap();
    assert_eq!(a.e.pool_add(&g, "file", "", "", src.to_str().unwrap()).unwrap_err(), "already");
    assert_eq!(a.e.pool_add(&g, "link", "x", "", "javascript:alert(1)").unwrap_err(), "empty");
    b.e.pool_add(&g, "look", "Ay ışığı", "", "FM1-abc").unwrap();
    for p in [&a, &b, &c] {
        p.until("both are in the pool", |p| p.pool(&g).len() == 2).await;
    }
    assert_eq!(c.e.snapshot()["groups"][0]["pool"]["new"], 2);
    assert_eq!(c.event("pool-new").await["room"], "Moon makers");
    c.e.pool_seen(&g);
    assert_eq!(c.e.snapshot()["groups"][0]["pool"]["new"], 0);

    // b takes it, a goes away, and c still gets it: from b
    let one = |p: &Pc| p.pool(&g).into_iter().find(|i| i["id"] == id.as_str()).unwrap();
    b.e.pool_take(&g, &id).unwrap();
    b.until("b has the file", |p| one(p)["path"].is_string()).await;
    assert_eq!(std::fs::read(one(&b)["path"].as_str().unwrap()).unwrap(), bytes);
    assert!(one(&b)["path"].as_str().unwrap().contains("Moon makers"));
    c.until("c hears that b has it too", |p| one(p)["has"].as_array().unwrap().len() == 2).await;
    a.e.stop().await;
    c.until("only b is there", |p| one(p)["has"].as_array().unwrap().len() == 1).await;
    c.e.pool_take(&g, &id).unwrap();
    c.until("c has it from b", |p| one(p)["path"].is_string()).await;
    assert_eq!(std::fs::read(one(&c)["path"].as_str().unwrap()).unwrap(), bytes);

    // only who made an entry takes it out, or who made the group; who was away hears of it
    assert_eq!(c.e.pool_remove(&g, &id).unwrap_err(), "owner");
    let look = b.pool(&g).into_iter().find(|i| i["kind"] == "look").unwrap()["id"].as_str().unwrap().to_string();
    b.e.pool_remove(&g, &look).unwrap();
    c.until("the look is gone", |p| p.pool(&g).len() == 1).await;
    let a = boot(a.dir.clone(), "Ada").await;
    a.until("gone for a too", |p| p.pool(&g).len() == 1).await;
    a.e.pool_remove(&g, &id).unwrap();
    for p in [&b, &c] {
        p.until("all of it is gone", |p| p.pool(&g).is_empty()).await;
    }
    assert_ne!(ia, ib);
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_speaks_for_another_in_a_pool() {
    use mooncall::pool::Item;
    let (a, b) = (pc("forge", "Ada").await, pc("forge", "Bora").await);
    friends(&a, &b).await;
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());
    a.e.pool_add(&ib, "note", "", "", "buy the \u{202e}bread").unwrap();
    b.until("the note", |p| p.pool(&ia).len() == 1).await;
    assert_eq!(b.pool(&ia)[0]["code"], "buy the bread");
    assert_eq!(b.pool(&ia)[0]["who"], "Ada");
    // b's own disk says a wrote something else: the signature no longer fits, and a does not take it back
    let saved: mooncall::pool::Pool = serde_json::from_slice(&std::fs::read(b.dir.join("pools").join(format!("{ia}.json"))).unwrap()).unwrap();
    let forged = Item { code: "buy a car".into(), ..saved.items[0].clone() };
    assert!(b.e.say(&ia, &serde_json::to_string(&forged).unwrap(), None).is_ok());
    let dir = b.dir.clone();
    b.e.stop().await;
    let bad = mooncall::pool::Pool { items: vec![Item { id: "00".repeat(16), ..forged.clone() }, forged], ..Default::default() };
    std::fs::write(dir.join("pools").join(format!("{ia}.json")), serde_json::to_vec(&bad).unwrap()).unwrap();
    let b = boot(dir, "Bora").await;
    b.until("a is back", |p| p.live(&ia)).await;
    tokio::time::sleep(Duration::from_millis(900)).await;
    assert_eq!(a.pool(&ib).len(), 1);
    assert_eq!(a.pool(&ib)[0]["code"], "buy the bread");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_status_a_push_and_a_gift() {
    use mooncall::side::Gift;
    use mooncall::wire::Doing;
    let (a, b) = (pc("side", "Ada").await, pc("side", "Bora").await);
    friends(&a, &b).await;
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());
    a.e.set_status("☕", "coffee\nbreak", 0);
    let status = |p: &Pc| p.e.snapshot()["friends"][0]["status"].clone();
    b.until("the status", |p| status(p)["line"] == "coffee break" && status(p)["mood"] == "☕").await;
    a.e.set_doing(Some(Doing { kind: "music".into(), a: "Song".into(), b: "Band".into(), until: 0 }));
    b.until("the song", |p| status(p)["doing"]["a"] == "Song" && status(p)["line"] == "coffee break").await;
    a.e.set_status("", "", 0);
    a.e.set_doing(None);
    b.until("nothing any more", |p| status(p)["doing"].is_null() && status(p)["line"].is_null()).await;

    b.e.nudge(&ia, "wave").unwrap();
    let n = a.event("nudge").await;
    assert_eq!((n["name"].as_str(), n["kind"].as_str()), (Some("Bora"), Some("wave")));
    assert_eq!(b.e.nudge(&ia, "wave").unwrap_err(), "soon");
    assert_eq!(b.e.nudge(&ia, "bomb").unwrap_err(), "empty");

    let m = a.e.give(&ib, Gift { kind: "look".into(), name: "Kan ayı".into(), code: "FM1-abc".into() }).unwrap();
    b.until("the gift", |p| !p.e.page(&ia, None).is_empty()).await;
    let got = b.msg(&ia, &m.id);
    assert_eq!(got.gift, Some(Gift { kind: "look".into(), name: "Kan ayı".into(), code: "FM1-abc".into() }));
    assert_eq!(got.text, "Kan ayı", "an older MoonCall shows the name");
    assert_eq!(a.e.give(&ib, Gift { kind: "exe".into(), name: "x".into(), code: "y".into() }).unwrap_err(), "empty");
    // a status is told again to one who comes back
    a.e.set_status("🌙", "", 0);
    let dir = b.dir.clone();
    b.e.stop().await;
    let b = boot(dir, "Bora").await;
    b.until("the moon", |p| status(p)["mood"] == "🌙").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_friend_listens_along() {
    use mooncall::side::Song;
    let (a, b) = (pc("hear", "Ada").await, pc("hear", "Bora").await);
    friends(&a, &b).await;
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());

    b.e.hear(&ia, true).unwrap();
    let h = a.event("hear").await;
    assert_eq!((h["from"].as_str().unwrap(), h["name"].as_str().unwrap(), h["on"].as_bool().unwrap()), (ib.as_str(), "Bora", true));

    // what cannot be a video is not passed on as one, and a name stays on its line
    assert!(a.e.song(&ib, Some(Song { id: "../../evil".into(), a: "Uzun\nİnce".into(), b: "Veysel".into(), dur: 200_000, pos: 41_000, on: true })));
    let s = b.event("song").await;
    assert_eq!((s["from"].as_str().unwrap(), s["song"]["a"].as_str().unwrap(), s["song"]["pos"].as_u64().unwrap()), (ia.as_str(), "Uzun İnce", 41_000));
    assert!(s["song"].get("id").is_none());
    a.e.song(&ib, None);
    assert!(b.event("song").await["song"].is_null());

    // somebody who is not here cannot be listened along with, and the one who leaves is said to be gone
    assert_eq!(b.e.hear("nobody", true).unwrap_err(), "offline");
    b.e.stop().await;
    assert_eq!(a.event("gone").await["from"].as_str().unwrap(), ib);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_friend_looks_the_way_they_chose_also_while_they_are_away() {
    use mooncall::look::Look;
    let (a, b) = (pc("look", "Ada").await, pc("look", "Bora").await);
    friends(&a, &b).await;
    // one that comes in several pieces
    let gif = |n: usize| [b"GIF89a".as_slice(), &[160, 0, 160, 0, 0, 0, 0], &vec![7; n]].concat();
    a.e.set_look(Look { hue2: Some(42), cover: "stars".into(), about: "Hi".into(), ..Default::default() }, Some(gif(400_000)), None).unwrap();
    let look = |p: &Pc| p.e.snapshot()["friends"][0]["look"].clone();
    b.until("the look", |p| look(p)["cover"] == "stars" && look(p)["pic"].as_str().is_some_and(|x| x.len() == 32)).await;
    let id = look(&b)["pic"].as_str().unwrap().to_string();
    assert_eq!(b.e.picture(&id), a.e.picture(&id));
    assert!(b.e.picture(&id).is_some_and(|p| p.starts_with("R0lGOD")));
    // changed without a word about the picture, that stays; another one behind the name comes too
    a.e.set_look(Look { cover: "own".into(), ..Default::default() }, None, Some(gif(90))).unwrap();
    b.until("the cover", |p| look(p)["cover"] == "own" && look(p)["back"].as_str().is_some_and(|x| x.len() == 32)).await;
    assert_eq!(look(&b)["pic"], id.as_str());
    assert_eq!(a.e.set_look(Look::default(), Some(b"<svg>".to_vec()), None).unwrap_err(), "picture");
    let dir = b.dir.clone();
    b.e.stop().await;
    // taken away while the friend was not there; until they meet again it is as it was
    a.e.set_look(Look::default(), Some(vec![]), Some(vec![])).unwrap();
    let b = boot(dir.clone(), "Bora").await;
    b.until("nothing any more", |p| look(p)["cover"] == "" && look(p)["pic"] == "").await;
    b.e.stop().await;
    assert_eq!(std::fs::read_dir(dir.join("looks")).unwrap().count(), 0, "a picture nobody wears is let go of");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_voice_a_poll_and_what_is_kept_above() {
    let (a, b) = (pc("pin", "Ada").await, pc("pin", "Bora").await);
    friends(&a, &b).await;
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());
    let give = |kind: &str, code: String| a.e.give(&ib, Gift { kind: kind.into(), name: format!("a {kind}"), code });
    // the longest voice gets through whole, a longer one is refused here
    let voice = give("voice", "A".repeat(180 * 1024)).unwrap();
    let poll = give("poll", "Pizza%0AKebap".into()).unwrap();
    assert_eq!(give("voice", "A".repeat(180 * 1024 + 1)).unwrap_err(), "large");
    assert!(give("poll", "a b".into()).is_err());
    b.until("both", |p| p.e.page(&ia, None).len() == 2).await;
    assert_eq!(b.msg(&ia, &voice.id).gift.unwrap().code.len(), 180 * 1024);
    assert_eq!(b.e.snapshot()["friends"][0]["last"]["gift"], serde_json::json!({"kind": "poll", "name": "a poll", "code": ""}), "the list does not carry it");
    // a vote is a sign of one's own on it; another one takes its place
    for v in ["①", "②"] {
        b.e.react(&ia, &poll.id, v);
        a.until("the vote", |p| p.msg(&ib, &poll.id).react.get(&ib).is_some_and(|r| r == v)).await;
    }
    // either of them keeps a message above, and lets go of it, also while the other is away
    b.e.pin(&ia, &poll.id, true);
    a.until("it is kept", |p| p.e.pins(&ib).iter().map(|m| m.id.clone()).eq([poll.id.clone()])).await;
    let dir = b.dir.clone();
    b.e.stop().await;
    a.until("b is away", |p| p.e.snapshot()["friends"][0]["live"].is_null()).await;
    a.e.pin(&ib, &voice.id, true);
    a.e.pin(&ib, &poll.id, false);
    let b2 = boot(dir, "Bora").await;
    b2.until("the voice instead", |p| p.e.pins(&ia).iter().map(|m| m.id.clone()).eq([voice.id.clone()])).await;
    // what is taken back is kept nowhere
    a.e.take_back(&ib, &voice.id);
    assert!(a.e.pins(&ib).is_empty());
    b2.until("nothing", |p| p.e.pins(&ia).is_empty()).await;
    a.e.pin(&ib, &voice.id, true);
    assert!(a.e.pins(&ib).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn written_anew_sent_on_found_and_gone_by_itself() {
    let (a, b, c) = (pc("anew", "Ada").await, pc("anew", "Bora").await, pc("anew", "Can").await);
    friends(&a, &b).await;
    friends(&a, &c).await;
    let (ia, ib, ic) = (a.e.id().to_string(), b.e.id().to_string(), c.e.id().to_string());
    let m = a.e.say(&ib, "Yarin gorusuruz", None).unwrap();
    b.until("it", |p| p.texts(&ia).len() == 1).await;
    a.e.reword(&ib, &m.id, "Yarın görüşürüz").unwrap();
    b.until("the new words", |p| p.msg(&ia, &m.id).text == "Yarın görüşürüz" && p.msg(&ia, &m.id).edited > 0).await;
    // nobody writes for another
    assert_eq!(b.e.reword(&ia, &m.id, "x").unwrap_err(), "owner");
    // written anew while the other is away
    let dir = b.dir.clone();
    b.e.stop().await;
    a.until("b is away", |p| !p.live(&ib)).await;
    let w = a.e.say(&ib, "bir", None).unwrap();
    a.e.reword(&ib, &w.id, "iki").unwrap();
    a.e.reword(&ib, &m.id, "Bugün IŞIK").unwrap();
    let b = boot(dir, "Bora").await;
    b.until("both", |p| p.texts(&ia) == ["Bugün IŞIK", "iki"]).await;

    let on = b.e.forward(&ia, &m.id, &ia).unwrap();
    a.until("sent on", |p| p.texts(&ib).len() == 3).await;
    assert!(a.msg(&ib, &on.id).fwd && !a.msg(&ib, &m.id).fwd);
    for i in 0..900 {
        a.e.say(&ic, &format!("no {i}"), None).unwrap();
    }
    a.e.say(&ic, "ışıklar", None).unwrap();
    let found = |conv: Option<&str>, w: &str| a.e.find(conv, w, 50).iter().map(|v| v["msg"]["text"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(found(Some(&ib), "isik"), ["Bugün IŞIK", "Bugün IŞIK"]);
    assert_eq!(found(None, "isik").len(), 3);
    assert_eq!(found(Some(&ic), "NO 7").len(), 50);
    assert!(found(None, " ").is_empty() && found(None, "nowhere").is_empty());
    // an old one is found on the disk, and the conversation shown from there
    c.until("all", |p| p.texts(&ia).last().is_some_and(|t| t == "ışıklar")).await;
    let dir = c.dir.clone();
    c.e.stop().await;
    let c = boot(dir, "Can").await;
    let old = c.e.find(Some(&ia), "no 5", 1000).last().unwrap()["msg"].clone();
    assert_eq!(old["text"], "no 5");
    let from = c.e.since(&ia, old["id"].as_str().unwrap());
    assert_eq!((from.len(), from[5].text.as_str(), from.last().unwrap().text.as_str()), (901, "no 5", "ışıklar"));

    // those that go by themselves
    a.e.set_fade(&ib, 1).unwrap();
    b.until("b knows", |p| p.e.snapshot()["friends"][0]["fade"] == 1).await;
    let s = b.e.say(&ia, "short", None).unwrap();
    a.until("short", |p| p.texts(&ib).last().is_some_and(|t| t == "short")).await;
    b.until("it arrived", |p| !p.msg(&ia, &s.id).got.is_empty()).await;
    tokio::time::sleep(Duration::from_millis(1300)).await;
    for (p, conv) in [(&a, &ib), (&b, &ia)] {
        p.e.time_due();
        assert!(!p.texts(conv).contains(&"short".to_string()));
        assert_eq!(p.event("drop").await["ids"][0], s.id.as_str());
    }
    // one nobody could fetch yet is not taken from them
    b.e.stop().await;
    a.until("b is away", |p| !p.live(&ib)).await;
    a.e.say(&ib, "wait", None).unwrap();
    tokio::time::sleep(Duration::from_millis(1300)).await;
    a.e.time_due();
    assert_eq!(a.texts(&ib).last().unwrap(), "wait");
    a.e.set_fade(&ib, 0).unwrap();

    // and those that are sent later
    let soon = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as u64 + 700;
    a.e.later(&ic, "later", soon, None).unwrap();
    a.e.later(&ic, "never", soon + 1, None).unwrap();
    assert_eq!(a.e.later(&ic, "x", 5, None).unwrap_err(), "old");
    let id = a.e.snapshot()["later"][1]["id"].as_str().unwrap().to_string();
    assert_eq!(a.e.later_drop(&id).unwrap().text, "never");
    a.e.time_due();
    assert_eq!(a.texts(&ic).last().unwrap(), "ışıklar");
    tokio::time::sleep(Duration::from_millis(800)).await;
    a.e.time_due();
    assert_eq!(a.texts(&ic).last().unwrap(), "later");
    assert_eq!(a.e.snapshot()["later"], serde_json::json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_letter_waits_for_one_who_is_away() {
    let (a, b) = (pc("post", "Ada").await, pc("post", "Bora").await);
    friends(&a, &b).await;
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());
    let first = b.e.say(&ia, "first", None).unwrap();
    a.until("first", |p| p.texts(&ib).len() == 1).await;
    a.e.set_post(true);
    b.e.set_post(true);
    a.until("a knows", |p| p.e.snapshot()["friends"][0]["post"] == true).await;
    b.until("b knows", |p| p.e.snapshot()["friends"][0]["post"] == true).await;
    let (da, db) = (a.dir.clone(), b.dir.clone());
    b.e.stop().await;
    a.until("b is away", |p| !p.live(&ib)).await;
    let m = a.e.say(&ib, "gizli söz", None).unwrap();
    a.e.react(&ib, &first.id, "🌙");
    assert!(a.e.letters().iter().all(|l| !l.to.is_empty()));
    tokio::time::sleep(Duration::from_millis(8200)).await;
    let l = a.e.letters();
    assert_eq!(l.len(), 1);
    let (address, body) = (l[0].address.clone(), l[0].body.clone());
    for l in l {
        a.e.posted(l);
    }
    assert!(a.e.letters().is_empty(), "it lies there once");
    // the two are never here at the same time
    a.e.stop().await;
    let b = boot(db, "Bora").await;
    let words = b.e.letter_words();
    assert_eq!((words.len(), words[0].1.as_str()), (1, ia.as_str()));
    assert_ne!(words[0].0, address);
    b.e.set_post(true);
    assert!(!b.e.letter_in(&ia, "bm8="));
    assert!(b.e.letter_in(&ia, &body) && b.e.letter_in(&ia, &body));
    assert_eq!(b.texts(&ia), ["first", "gizli söz"]);
    assert_eq!(b.msg(&ia, &first.id).react.get(&ia).unwrap(), "🌙");
    b.e.read(&ia);
    let back = b.e.letters();
    assert_eq!(back.len(), 1);
    b.e.stop().await;
    let a = boot(da, "Ada").await;
    assert!(a.e.letter_in(&ib, &back[0].body));
    let m = a.msg(&ib, &m.id);
    assert_eq!((m.got, m.seen), (vec![ib.clone()], vec![ib.clone()]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_group_has_channels_and_those_who_look_after_it() {
    use mooncall::wire::Act;
    let (a, b, c) = (pc("chan", "Ada").await, pc("chan", "Bora").await, pc("chan", "Can").await);
    friends(&a, &b).await;
    friends(&a, &c).await;
    let (ia, ib, ic) = (a.e.id().to_string(), b.e.id().to_string(), c.e.id().to_string());
    let g = a.e.room_new("Crew", &[ib.clone(), ic.clone()]).unwrap();
    for p in [&b, &c] {
        p.event("room").await;
        p.e.room_answer(&g, true);
    }
    let group = |p: &Pc| p.e.snapshot()["groups"][0].clone();
    a.until("both are in", |p| group(p)["members"].as_array().unwrap().iter().all(|m| m["joined"] == true)).await;
    assert_eq!(b.e.room_act(&g, Act::Name { name: "Mine".into() }).unwrap_err(), "owner");
    a.e.room_act(&g, Act::Channel { id: String::new(), name: "news".into(), quiet: true }).unwrap();
    a.e.room_act(&g, Act::Mod { who: ib.clone(), on: true }).unwrap();
    b.until("b looks after it", |p| group(p)["mods"][0] == ib.as_str() && group(p)["channels"].as_array().unwrap().len() == 1).await;
    // b's wish is done by a, and everybody hears of it
    b.e.room_act(&g, Act::Channel { id: String::new(), name: "talk".into(), quiet: false }).unwrap();
    b.e.room_act(&g, Act::Name { name: "Moon crew".into() }).unwrap();
    c.until("two channels", |p| group(p)["channels"].as_array().unwrap().len() == 2 && group(p)["name"] == "Moon crew").await;
    let id = |n: usize| group(&c)["channels"][n]["id"].as_str().unwrap().to_string();
    let (news, talk) = (id(0), id(1));
    assert_eq!(c.e.say(&news, "me too", None).unwrap_err(), "quiet");
    b.e.say(&news, "big news", None).unwrap();
    let rude = c.e.say(&talk, "rude", None).unwrap();
    a.until("each in its own", |p| p.texts(&news) == ["big news"] && p.texts(&talk) == ["rude"] && p.texts(&g).is_empty()).await;
    b.until("b has it", |p| p.texts(&talk) == ["rude"]).await;
    // whoever looks after it takes back what others wrote; nobody else does
    c.e.take_back(&news, &b.e.page(&news, None)[0].id);
    b.e.take_back(&talk, &rude.id);
    for p in [&a, &c] {
        p.until("it is gone", |p| p.msg(&talk, &rude.id).gone).await;
    }
    assert_eq!(a.texts(&news), ["big news"]);
    // a channel has a call of its own
    a.e.call_start(&talk).unwrap();
    c.until("c rings", |p| p.e.snapshot()["ringing"]["conv"] == talk.as_str()).await;
    a.e.call_leave();
    // gone, with what was in it
    let short = talk[35..].to_string();
    b.e.room_act(&g, Act::ChannelDrop { id: short }).unwrap();
    c.until("one channel", |p| group(p)["channels"].as_array().unwrap().len() == 1).await;
    assert!(c.e.page(&talk, None).is_empty() && c.e.say(&talk, "x", None).is_err());
    // a helper cannot send its maker away, but can send others
    b.e.room_act(&g, Act::Out { who: ia.clone() }).unwrap();
    b.e.room_act(&g, Act::Out { who: ic.clone() }).unwrap();
    b.until("c is out", |p| group(p)["members"].as_array().unwrap().len() == 2).await;
    assert_eq!(group(&a)["owner"], ia.as_str());
    b.e.set_fade(&g, 60).unwrap();
    a.until("a knows", |p| group(p)["fade"] == 60).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn one_who_is_not_to_be_seen_is_here_all_the_same() {
    let (a, b) = (pc("unseen", "Ada").await, pc("unseen", "Bora").await);
    friends(&a, &b).await;
    let (ia, ib) = (a.e.id().to_string(), b.e.id().to_string());
    a.e.set_status("🌙", "hi", 0);
    b.until("a is seen", |p| p.live(&ia) && p.e.snapshot()["friends"][0]["status"]["line"] == "hi").await;
    a.e.set_unseen(true);
    b.until("no longer", |p| !p.live(&ia) && !p.e.here(&ia) && p.e.snapshot()["friends"][0]["status"].is_null()).await;
    let m = b.e.say(&ia, "are you there", None).unwrap();
    a.until("it comes", |p| p.texts(&ib).len() == 1).await;
    b.until("it is there", |p| !p.msg(&ia, &m.id).got.is_empty()).await;
    a.e.typing(&ib);
    a.e.read(&ib);
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(b.msg(&ia, &m.id).seen.is_empty() && !b.heard.lock().unwrap().iter().any(|v| v["t"] == "typing"));
    // also after a restart, and never for a moment in between
    let dir = a.dir.clone();
    a.e.stop().await;
    b.heard.lock().unwrap().clear();
    let a = boot(dir, "Ada").await;
    a.until("b is here", |p| p.live(&ib)).await;
    a.e.say(&ib, "boo", None).unwrap();
    b.until("boo", |p| p.texts(&ia).last().is_some_and(|t| t == "boo")).await;
    assert!(!b.live(&ia));
    a.e.set_unseen(false);
    b.until("seen again", |p| p.live(&ia) && p.e.snapshot()["friends"][0]["status"]["line"] == "hi").await;
    // here, but what is read is nobody's business; then it is again
    a.e.set_quiet_read(true);
    let m = b.e.say(&ia, "read this", None).unwrap();
    a.until("it comes", |p| p.texts(&ib).last().is_some_and(|t| t == "read this")).await;
    a.e.read(&ib);
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert!(b.msg(&ia, &m.id).seen.is_empty());
    a.e.set_quiet_read(false);
    let m = b.e.say(&ia, "and this", None).unwrap();
    a.until("it comes too", |p| p.texts(&ib).last().is_some_and(|t| t == "and this")).await;
    a.e.read(&ib);
    b.until("it was read", |p| !p.msg(&ia, &m.id).seen.is_empty()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_was_said_before_the_others_knew_of_it_comes_after_all() {
    let (a, b, c) = (pc("early", "Ada").await, pc("early", "Bora").await, pc("early", "Can").await);
    friends(&a, &b).await;
    friends(&a, &c).await;
    friends(&b, &c).await;
    let (ib, ic) = (b.e.id().to_string(), c.e.id().to_string());
    let g = a.e.room_new("Moon crew", &[ib.clone(), ic.clone()]).unwrap();
    b.event("room").await;
    c.event("room").await;
    b.e.room_answer(&g, true);
    b.until("b is in", |p| p.e.snapshot()["groups"][0]["joined"] == true).await;
    // c writes the moment it is in: b, who has a way to c all along, hears of that only later, from a
    c.e.room_answer(&g, true);
    c.until("c may write", |p| p.e.say(&g, "early", None).is_ok()).await;
    b.until("b has it", |p| p.texts(&g).first().is_some_and(|t| t == "early")).await;
    a.until("a has it", |p| p.texts(&g).first().is_some_and(|t| t == "early")).await;
    assert_eq!(b.texts(&g), ["early"], "once");
}

//! Who somebody is in MoonCall, to take along to another PC: the key, the friends, the groups and the profile. Conversations,
//! codes given out and addresses stay behind. It is read from the disk and put there, so the engine has to rest while it is put.

use crate::look::{b64, fine, unb64, Look};
use crate::store::{plain_id, Book, Disk, Message};
use serde_json::{json, Value};

/// The picture and the cover, each as its hash and its bytes.
pub type Pictures = [Option<(String, Vec<u8>)>; 2];

fn stays(mut b: Book) -> Book {
    (b.invites, b.waiting, b.room_codes) = Default::default();
    (b.owed, b.read, b.status) = Default::default();
    for f in &mut b.friends {
        f.addrs.clear();
        f.seen = 0;
    }
    b
}

/// The book for a backup of everything: what was read and what is still owed stays in it. The same book always gives the same words.
pub(crate) fn whole(b: &Book) -> Value {
    fn sorted(v: Value) -> Value {
        match v {
            Value::Object(o) => o.into_iter().map(|(k, v)| (k, sorted(v))).collect::<std::collections::BTreeMap<_, _>>().into_iter().collect::<serde_json::Map<_, _>>().into(),
            Value::Array(a) => a.into_iter().map(sorted).collect(),
            v => v,
        }
    }
    let mut c = stays(b.clone());
    (c.owed, c.read, c.status) = (b.owed.clone(), b.read.clone(), b.status.clone());
    sorted(json!(c))
}

/// None when MoonCall was never used here.
pub fn pack(disk: &Disk) -> Option<(Value, Pictures)> {
    let key: String = disk.load("key.json")?;
    let book = stays(disk.load("book.json")?);
    let look: Look = disk.load::<Value>("looks.json").and_then(|l| serde_json::from_value(l["me"].clone()).ok()).unwrap_or_default();
    let pic = |id: &str| disk.load::<String>(&crate::look::file(id)).and_then(|s| unb64(&s)).map(|b| (id.to_string(), b));
    let pics = [pic(&look.pic), pic(&look.back)];
    let mut all = json!({"key": key, "book": book, "look": look});
    // the personal key somebody wrote down goes on opening their backup
    if let Some(k) = disk.load::<crate::keep::Mine>("keep.json").filter(|k| k.saved) {
        all["keep"] = json!(k.still());
    }
    Some((all, pics))
}

/// Whether there is somebody here who would be lost.
pub fn known(disk: &Disk) -> bool {
    disk.load::<Book>("book.json").is_some_and(|b| !b.friends.is_empty() || !b.rooms.is_empty())
}

/// Puts it on this disk. What was here is kept beside it under another name.
pub fn unpack(disk: &Disk, from: &Value, pics: Pictures) -> Result<(), String> {
    let key = from["key"].as_str().filter(|k| crate::unhex::<32>(k).is_some()).ok_or("broken")?;
    let book: Book = serde_json::from_value(from["book"].clone()).map_err(|_| "broken")?;
    let mut look: Look = crate::look::tidy(serde_json::from_value(from["look"].clone()).unwrap_or_default());
    let keep = serde_json::from_value::<crate::keep::Mine>(from["keep"].clone()).ok().filter(|k| crate::seal::read_key(&k.key).is_some()).map(crate::keep::Mine::moved);
    if disk.load::<String>("key.json").is_some_and(|k| k != key) {
        for f in ["key", "book", "looks", "keep"] {
            if let Some(v) = disk.load::<Value>(&format!("{f}.json")) {
                if !disk.save(&format!("{f}.old.json"), &v) {
                    return Err("disk".into());
                }
            }
        }
    }
    for (p, id) in pics.into_iter().zip([&mut look.pic, &mut look.back]) {
        match p {
            Some((_, b)) if fine(&b) && crate::look::hash(&b) == *id && disk.save(&crate::look::file(id), &b64(&b)) => {}
            _ => id.clear(),
        }
    }
    if let Some(k) = keep {
        if !disk.save("keep.json", &k) {
            return Err("disk".into());
        }
    }
    let friends = disk.load::<Value>("looks.json").map(|l| l["friends"].clone()).filter(Value::is_object).unwrap_or(json!({}));
    let ok = disk.save("looks.json", &json!({"me": look, "friends": friends})) && disk.save("book.json", &stays(book)) && disk.save("key.json", &key);
    ok.then_some(()).ok_or_else(|| "disk".into())
}

/// The pages of the conversations, the newest first: "chat/<conversation>/<number>", each with its size and time.
pub fn pages(disk: &Disk) -> Vec<(String, (u64, u64))> {
    let mut out = vec![];
    for d in std::fs::read_dir(disk.dir.join("chats")).into_iter().flatten().flatten() {
        let Some(c) = d.file_name().to_str().filter(|c| plain_id(c)).map(String::from) else { continue };
        for f in std::fs::read_dir(d.path()).into_iter().flatten().flatten() {
            let Some(n) = f.file_name().to_str().and_then(|n| n.strip_suffix(".json")).and_then(|n| n.parse::<u32>().ok()) else { continue };
            let Ok(m) = f.metadata() else { continue };
            let at = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as u64);
            out.push((format!("chat/{c}/{n}"), (m.len(), at)));
        }
    }
    out.sort_by(|a, b| b.1 .1.cmp(&a.1 .1).then(a.0.cmp(&b.0)));
    out
}
fn place(name: &str) -> Option<String> {
    match name.split('/').collect::<Vec<_>>()[..] {
        ["chat", c, n] if plain_id(c) && n.parse::<u32>().is_ok_and(|x| x.to_string() == n) => Some(format!("chats/{c}/{n}.json")),
        _ => None,
    }
}
pub fn page(disk: &Disk, name: &str) -> Option<Vec<u8>> {
    (disk.read)(&disk.dir.join(place(name)?))
}
/// Conversations this PC's user took away, the newest last: only those may go where copies are kept. A page that is merely missing here does not say so.
pub fn gone(disk: &Disk) -> Vec<String> {
    disk.load("gone.json").unwrap_or_default()
}
pub(crate) fn let_go(disk: &Disk, conv: &str) {
    let mut g = gone(disk);
    g.retain(|c| c != conv);
    g.push(conv.into());
    let n = g.len().saturating_sub(500);
    disk.save("gone.json", &g[n..].to_vec());
}
/// Puts pages from elsewhere on this disk, with the engine at rest. What was here is kept beside them; pages only this PC has stay.
/// `false`: one of them could not be written.
#[must_use]
pub fn put_pages(disk: &Disk, pages: Vec<(String, Vec<u8>)>) -> bool {
    let pages: Vec<(String, Vec<Message>)> = pages.into_iter().filter_map(|(n, b)| Some((place(&n)?, serde_json::from_slice(&b).ok()?))).collect();
    let mut all = true;
    for (at, p) in pages {
        if disk.dir.join(&at).exists() {
            let to = disk.dir.join(at.replacen("chats", "chats.old", 1));
            let _ = to.parent().map(std::fs::create_dir_all);
            let _ = std::fs::copy(disk.dir.join(&at), to);
        }
        all &= disk.save(&at, &p);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{scratch, Friend};

    #[test]
    fn conversations_go_along_page_by_page() {
        let (a, b) = (scratch("pages-a"), scratch("pages-b"));
        let m = |t: &str| vec![Message { id: t.into(), text: t.into(), ..Default::default() }];
        a.save("chats/f1/0.json", &m("one"));
        a.save("chats/f1/1.json", &m("two"));
        let all = pages(&a);
        assert_eq!(all.len(), 2);
        let words: Vec<_> = all.iter().map(|p| (p.0.clone(), page(&a, &p.0).unwrap())).collect();
        b.save("chats/f1/0.json", &m("older"));
        b.save("chats/f2/0.json", &m("only here"));
        assert!(put_pages(&b, [words, vec![("chat/../0".into(), b"[]".to_vec()), ("chat/f3/00".into(), b"[]".to_vec()), ("chat/f3/0".into(), b"no".to_vec())]].concat()));
        let_go(&b, "f1");
        let_go(&b, "f2");
        let_go(&b, "f1");
        assert_eq!(gone(&b), ["f2", "f1"]);
        assert_eq!(pages(&b).len(), 3);
        assert_eq!((b.load("chats/f1/0.json"), b.load("chats.old/f1/0.json"), b.load("chats/f2/0.json")), (Some(m("one")), Some(m("older")), Some(m("only here"))));
    }

    #[test]
    fn who_i_am_goes_along_and_what_belongs_to_a_pc_stays() {
        let (a, b) = (scratch("carry-a"), scratch("carry-b"));
        assert!(pack(&a).is_none());
        let jpeg = [&[0xff, 0xd8, 0xff, 0xc0, 0, 17, 8, 0, 9, 0, 7][..], &[0; 20]].concat();
        let id = crate::look::hash(&jpeg);
        let key = "ab".repeat(32);
        a.save("key.json", &key);
        let book = Book { name: "Elif".into(), friends: vec![Friend { id: "f1".into(), addrs: vec!["1.2.3.4:5".into()], seen: 9, ..Default::default() }], owed: [("f1".into(), vec![json!(1)])].into(), ..Default::default() };
        a.save("book.json", &book);
        a.save("looks.json", &json!({"me": {"about": "hi", "pic": id}, "friends": {}}));
        a.save(&crate::look::file(&id), &b64(&jpeg));
        let (v, pics) = pack(&a).unwrap();
        assert!(!v.to_string().contains("1.2.3.4"));

        b.save("key.json", &"cd".repeat(32));
        b.save("book.json", &Book { name: "Old".into(), ..Default::default() });
        assert!(!known(&b));
        unpack(&b, &v, pics).unwrap();
        assert!(known(&b));
        assert_eq!(b.load::<Book>("book.old.json").unwrap().name, "Old");
        let (w, p) = pack(&b).unwrap();
        assert_eq!((&w, p[0].as_ref().map(|p| p.1.clone())), (&v, Some(jpeg)));
        // a picture that is not the one named is left out, and what is no key is refused
        unpack(&b, &v, [Some((id, vec![1, 2])), None]).unwrap();
        assert_eq!(pack(&b).unwrap().0["look"]["pic"], Value::Null);
        assert!(unpack(&b, &json!({"key": "x", "book": {}}), [None, None]).is_err());
    }
}

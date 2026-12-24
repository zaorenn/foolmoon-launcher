//! What this PC (or a server) keeps for others: for each of them a head and its pieces, all of it noise to whoever keeps it.
//! And the few words it takes to put something there and to get it back, over a connection of their own.

use crate::store::Disk;
use crate::{hex, id_of, seal, unhex};
use iroh::endpoint::{Connection, RecvStream, SendStream};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Mutex;
use std::time::Duration;

pub const ALPN: &[u8] = b"foolmoon/keep/1";
/// The largest piece, and the most of them somebody may have.
pub const PIECE: u64 = 8 * 1024 * 1024;
pub const PIECES: usize = 5000;
/// What a friend keeps for a friend.
pub const ROOM: u64 = 64 * 1024 * 1024;
const LONGEST: usize = 4 * 1024 * 1024;
/// How long either side may think.
const PAUSE: Duration = Duration::from_secs(60);
/// How long somebody who came back may take to find their code.
const VISIT: Duration = Duration::from_secs(3600);

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// Who may fetch it, besides its owner.
    pub back: String,
    /// The PC that put it here.
    pc: String,
    pub at: u64,
    pub parts: Vec<(String, u64)>,
    /// As base64.
    head: String,
}
impl Kept {
    pub fn size(&self) -> u64 {
        self.parts.iter().map(|p| p.1).sum()
    }
}

pub struct Boxes {
    disk: Disk,
    room: u64,
    pub all: HashMap<String, Kept>,
}
impl Boxes {
    /// `disk` is a folder of its own.
    pub fn open(disk: Disk, room: u64) -> Boxes {
        let all = std::fs::read_dir(&disk.dir).into_iter().flatten().flatten().filter_map(|e| e.file_name().into_string().ok()).filter(|n| unhex::<32>(n).is_some()).filter_map(|n| Some((n.clone(), disk.load(&format!("{n}/box.json"))?))).collect();
        Boxes { disk, room, all }
    }
    fn at(&self, owner: &str, id: &str) -> std::path::PathBuf {
        self.disk.dir.join(owner).join(format!("{id}.piece"))
    }
    fn whose(&self, back: &str) -> Option<String> {
        self.all.iter().find(|b| b.1.back == back).map(|b| b.0.clone())
    }
    fn missing(&self, owner: &str, parts: &[(String, u64)]) -> Vec<String> {
        let mut seen = HashSet::new();
        parts.iter().filter(|p| seen.insert(&p.0) && !self.at(owner, &p.0).is_file()).map(|p| p.0.clone()).collect()
    }
    fn add(&self, owner: &str, id: &str, b: &[u8]) -> bool {
        let to = self.at(owner, id);
        seal::name(b) == id && to.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && (self.disk.write)(&to, b).is_ok()
    }
    /// All of it is here: from now on this is the one, and pieces it does not have go.
    fn put(&mut self, owner: &str, kept: Kept) -> bool {
        if !self.missing(owner, &kept.parts).is_empty() || !self.disk.save(&format!("{owner}/box.json"), &kept) {
            return false;
        }
        let of: HashSet<String> = kept.parts.iter().map(|p| format!("{}.piece", p.0)).collect();
        for e in std::fs::read_dir(self.disk.dir.join(owner)).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.ends_with(".piece") && !of.contains(&n) {
                let _ = std::fs::remove_file(e.path());
            }
        }
        self.all.insert(owner.into(), kept);
        true
    }
    pub fn drop_of(&mut self, owner: &str) {
        if unhex::<32>(owner).is_some() {
            self.all.remove(owner);
            let _ = std::fs::remove_dir_all(self.disk.dir.join(owner));
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case")]
pub(crate) enum Ask {
    /// Keep this for me. `proof`: the one who may fetch it is me as well. `mine`: also when another PC put the last one here.
    Put { back: String, proof: String, pc: String, mine: bool, at: u64, parts: Vec<(String, u64)>, head: String, #[serde(default)] pass: String },
    /// Do not keep it any longer.
    Drop,
    /// I am back.
    Get,
    Piece { id: String },
}
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "kebab-case")]
pub(crate) enum Answer {
    No { why: String },
    /// These are not here yet; each comes as it is, in this order.
    Need { ids: Vec<String> },
    Done,
    /// Who keeps it, and the head.
    Box { name: String, head: String },
    /// So many bytes follow.
    Piece { size: u64 },
}

pub(crate) async fn say<T: Serialize>(to: &mut SendStream, what: &T) -> Result<(), String> {
    let b = serde_json::to_vec(what).map_err(|e| e.to_string())?;
    to.write_all(&(b.len() as u32).to_le_bytes()).await.map_err(|e| e.to_string())?;
    to.write_all(&b).await.map_err(|e| e.to_string())
}
pub(crate) async fn hear<T: DeserializeOwned>(from: &mut RecvStream, wait: Duration) -> Result<T, String> {
    let read = async {
        let mut n = [0; 4];
        from.read_exact(&mut n).await.map_err(|e| e.to_string())?;
        let n = u32::from_le_bytes(n) as usize;
        if n > LONGEST {
            return Err("too long".to_string());
        }
        raw(from, n as u64).await.and_then(|b| serde_json::from_slice(&b).map_err(|e| e.to_string()))
    };
    tokio::time::timeout(wait, read).await.map_err(|_| "slow".to_string())?
}
/// So many bytes, as long as they keep coming.
pub(crate) async fn raw(from: &mut RecvStream, size: u64) -> Result<Vec<u8>, String> {
    let mut out = vec![];
    while (out.len() as u64) < size {
        let mut b = vec![0; (size as usize - out.len()).min(64 * 1024)];
        tokio::time::timeout(PAUSE, from.read_exact(&mut b)).await.map_err(|_| "slow".to_string())?.map_err(|e| e.to_string())?;
        out.extend(b);
    }
    Ok(out)
}

/// The words a box is tied to its owner with.
pub(crate) fn tie(owner: &str) -> Vec<u8> {
    format!("FoolMoon MoonCall keep {owner}").into_bytes()
}

/// Answers somebody who came with a backup, or for one. `may`: whether this one may leave something here, given the word they said.
pub async fn serve(conn: &Connection, boxes: &Mutex<Boxes>, name: &str, may: impl Fn(&str, &str) -> bool, changed: impl Fn()) -> Result<(), String> {
    let peer = id_of(&conn.remote_id());
    let (mut tx, mut rx) = tokio::time::timeout(PAUSE, conn.accept_bi()).await.map_err(|_| "slow".to_string())?.map_err(|e| e.to_string())?;
    let no = |why: &str| Answer::No { why: why.into() };
    let mut whose = None;
    loop {
        match hear::<Ask>(&mut rx, if whose.is_some() { VISIT } else { PAUSE }).await? {
            Ask::Put { back, proof, pc, mine, at, parts, head, pass } => {
                if !may(&peer, &pass) {
                    say(&mut tx, &no("no")).await?;
                    continue;
                }
                let new = Kept { back, pc, at, parts, head };
                let sane = new.parts.len() <= PIECES && new.parts.iter().all(|p| seal::is_name(&p.0) && (1..=PIECE).contains(&p.1)) && new.pc.len() <= 64;
                if !sane || !crate::pool::signed(&new.back, &tie(&peer), &proof) {
                    say(&mut tx, &no("bad")).await?;
                    continue;
                }
                let need = {
                    let b = boxes.lock().unwrap_or_else(|e| e.into_inner());
                    if new.size() > b.room {
                        Err("room")
                    } else if !mine && b.all.get(&peer).is_some_and(|k| k.pc != new.pc) {
                        Err("other")
                    } else {
                        Ok(b.missing(&peer, &new.parts))
                    }
                };
                let need = match need {
                    Ok(n) => n,
                    Err(why) => {
                        say(&mut tx, &no(why)).await?;
                        continue;
                    }
                };
                say(&mut tx, &Answer::Need { ids: need.clone() }).await?;
                for id in need {
                    let size = new.parts.iter().find(|p| p.0 == id).map_or(0, |p| p.1);
                    let b = raw(&mut rx, size).await?;
                    if !boxes.lock().unwrap_or_else(|e| e.into_inner()).add(&peer, &id, &b) {
                        say(&mut tx, &no("disk")).await?;
                        return Err("disk".into());
                    }
                }
                let ok = boxes.lock().unwrap_or_else(|e| e.into_inner()).put(&peer, new);
                say(&mut tx, &if ok { Answer::Done } else { no("disk") }).await?;
                changed();
            }
            Ask::Drop => {
                boxes.lock().unwrap_or_else(|e| e.into_inner()).drop_of(&peer);
                say(&mut tx, &Answer::Done).await?;
                changed();
            }
            Ask::Get => {
                let found = {
                    let b = boxes.lock().unwrap_or_else(|e| e.into_inner());
                    b.whose(&peer).and_then(|o| Some((b.all.get(&o)?.head.clone(), o)))
                };
                let a = match found {
                    Some((head, o)) => {
                        whose = Some(o);
                        Answer::Box { name: name.into(), head }
                    }
                    None => no("nothing"),
                };
                say(&mut tx, &a).await?;
            }
            Ask::Piece { id } => {
                let b = {
                    let b = boxes.lock().unwrap_or_else(|e| e.into_inner());
                    whose.as_ref().filter(|o| b.all.get(*o).is_some_and(|k| k.parts.iter().any(|p| p.0 == id))).and_then(|o| (b.disk.read)(&b.at(o, &id)))
                };
                match b {
                    Some(b) => {
                        say(&mut tx, &Answer::Piece { size: b.len() as u64 }).await?;
                        tx.write_all(&b).await.map_err(|e| e.to_string())?;
                    }
                    None => say(&mut tx, &no("nothing")).await?,
                }
            }
        }
    }
}

/// What is to be kept somewhere.
pub(crate) struct Load {
    pub pc: String,
    pub mine: bool,
    pub at: u64,
    pub parts: Vec<(String, u64)>,
    pub head: String,
    pub pass: String,
}
/// Leaves it with them. `piece` gives the bytes of one that is not there yet; how many went is returned.
pub(crate) async fn leave(conn: &Connection, me: &str, back: &iroh::SecretKey, l: Load, piece: impl Fn(&str) -> Option<Vec<u8>>) -> Result<usize, String> {
    let (mut tx, mut rx) = conn.open_bi().await.map_err(|e| e.to_string())?;
    let ask = Ask::Put { back: id_of(&back.public()), proof: hex(&back.sign(&tie(me)).to_bytes()), pc: l.pc, mine: l.mine, at: l.at, parts: l.parts, head: l.head, pass: l.pass };
    say(&mut tx, &ask).await?;
    let ids = match hear(&mut rx, PAUSE).await? {
        Answer::Need { ids } => ids,
        Answer::No { why } => return Err(why),
        _ => return Err("bad".into()),
    };
    for id in &ids {
        let b = piece(id).ok_or("changed")?;
        tx.write_all(&b).await.map_err(|e| e.to_string())?;
    }
    match hear(&mut rx, PAUSE * 2).await? {
        Answer::Done => Ok(ids.len()),
        Answer::No { why } => Err(why),
        _ => Err("bad".into()),
    }
}
pub(crate) async fn take_away(conn: &Connection) -> Result<(), String> {
    let (mut tx, mut rx) = conn.open_bi().await.map_err(|e| e.to_string())?;
    say(&mut tx, &Ask::Drop).await?;
    hear::<Answer>(&mut rx, PAUSE).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_counts_when_all_of_it_is_here_and_lets_old_pieces_go() {
        let d = crate::store::scratch("boxes");
        let mut b = Boxes::open(d.clone(), 1000);
        let who = "ab".repeat(32);
        let (x, y) = (vec![1u8; 30], vec![2u8; 40]);
        let part = |p: &Vec<u8>| (seal::name(p), p.len() as u64);
        let two = Kept { back: "b".into(), parts: vec![part(&x), part(&y), part(&x)], ..Default::default() };
        assert_eq!(b.missing(&who, &two.parts).len(), 2);
        assert!(b.add(&who, &part(&x).0, &x) && !b.add(&who, &part(&y).0, &x));
        assert!(!b.put(&who, two.clone()));
        assert!(b.add(&who, &part(&y).0, &y) && b.put(&who, two));
        assert_eq!(b.whose("b"), Some(who.clone()));
        assert!(b.put(&who, Kept { back: "c".into(), parts: vec![part(&y)], ..Default::default() }));
        assert!(!b.at(&who, &part(&x).0).exists());
        // it is there after a restart
        let mut b = Boxes::open(d.clone(), 1000);
        assert_eq!((b.whose("c"), b.all[&who].size()), (Some(who.clone()), 40));
        b.drop_of("..");
        b.drop_of(&who);
        assert!(Boxes::open(d, 1000).all.is_empty());
    }
}

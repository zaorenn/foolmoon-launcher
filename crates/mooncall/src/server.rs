//! A server that keeps backups for a company, a school or anybody who would rather not leave them with friends. It speaks what
//! friends speak (boxes.rs), is always there, and sees as little: pieces of noise, whose they are and how large. It is
//! known by one code, which carries the word that lets people leave something here.

use crate::boxes::{self, Boxes};
use crate::code::Code;
use crate::store::Disk;
use crate::{endpoint, hex, random, same, unhex};
use iroh::endpoint::RelayMode;
use iroh::{Endpoint, RelayMap, RelayUrl, SecretKey};
use serde_json::{json, Value};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;

pub struct Setup {
    pub dir: std::path::PathBuf,
    /// What people read when they get their backup from here.
    pub name: String,
    /// None: the free helper servers. Empty: none at all.
    pub relay: Option<String>,
    /// 0: any.
    pub port: u16,
    /// How much one person may leave here, in bytes.
    pub room: u64,
}

pub struct Server {
    ep: Endpoint,
    boxes: Mutex<Boxes>,
    name: String,
    pass: [u8; 16],
    over: watch::Sender<bool>,
}

/// Written whole or not at all.
fn write(p: &Path, b: &[u8]) -> std::io::Result<()> {
    let new = p.with_extension("new");
    std::fs::write(&new, b)?;
    std::fs::rename(&new, p)
}

impl Server {
    pub async fn start(s: Setup) -> Result<Arc<Server>, String> {
        std::fs::create_dir_all(&s.dir).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&s.dir, std::fs::Permissions::from_mode(0o700));
        }
        let disk = Disk { dir: s.dir.clone(), read: |p| std::fs::read(p).ok(), write };
        // a file that is there but cannot be read is not written over: with it the code everybody has would be gone
        let v: Value = if s.dir.join("server.json").exists() {
            disk.load("server.json").ok_or("server.json cannot be read")?
        } else {
            let v = json!({"key": hex(&random::<32>()), "pass": hex(&random::<16>())});
            if !disk.save("server.json", &v) {
                return Err("the folder cannot be written to".into());
            }
            v
        };
        let part = |k: &str| v[k].as_str().unwrap_or_default().to_string();
        let (key, pass) = (unhex::<32>(&part("key")).ok_or("server.json is broken")?, unhex::<16>(&part("pass")).ok_or("server.json is broken")?);
        let mode = match s.relay.as_deref() {
            None => RelayMode::Default,
            Some("") => RelayMode::Disabled,
            Some(u) => RelayMode::Custom(RelayMap::from(u.parse::<RelayUrl>().map_err(|_| "that is no address of a helper server")?)),
        };
        let mut b = endpoint(SecretKey::from_bytes(&key), vec![boxes::ALPN.to_vec()], mode, false);
        if s.port > 0 {
            b = b.bind_addr(("0.0.0.0", s.port)).map_err(|e| e.to_string())?;
        }
        let ep = b.bind().await.map_err(|e| e.to_string())?;
        if s.relay.as_deref() != Some("") {
            let _ = tokio::time::timeout(Duration::from_secs(12), ep.online()).await;
        }
        let me = Arc::new(Server { ep, boxes: Mutex::new(Boxes::open(Disk { dir: s.dir.join("kept"), ..disk }, s.room)), name: crate::wire::name(&s.name), pass, over: watch::channel(false).0 });
        tokio::spawn(me.clone().accept());
        Ok(me)
    }

    /// What people paste into MoonCall. It stays good as long as the folder does.
    pub fn code(&self) -> String {
        let a = self.ep.addr();
        let c = Code { id: *self.ep.id().as_bytes(), secret: self.pass, until: u32::MAX, relay: a.relay_urls().next().map(|u| u.to_string()), addrs: a.ip_addrs().copied().take(4).collect() };
        c.write()
    }
    /// How many people, and how much.
    pub fn holds(&self) -> (usize, u64) {
        let b = self.boxes.lock().unwrap_or_else(|e| e.into_inner());
        (b.all.len(), b.all.values().map(|k| k.size()).sum())
    }
    pub async fn stop(&self) {
        let _ = self.over.send(true);
        let _ = tokio::time::timeout(Duration::from_secs(3), self.ep.close()).await;
    }

    async fn accept(self: Arc<Self>) {
        let room = Arc::new(tokio::sync::Semaphore::new(256));
        let mut over = self.over.subscribe();
        loop {
            let inc = tokio::select! { i = self.ep.accept() => i, _ = over.wait_for(|o| *o) => return };
            let Some(inc) = inc else { return };
            let Ok(place) = room.clone().try_acquire_owned() else {
                inc.refuse();
                continue;
            };
            let s = self.clone();
            tokio::spawn(async move {
                let Ok(c) = inc.accept() else { return };
                if let Ok(Ok(c)) = tokio::time::timeout(Duration::from_secs(12), c).await {
                    let pass = hex(&s.pass);
                    let may = |_: &str, said: &str| same(said, &pass);
                    tokio::select! { _ = boxes::serve(&c, &s.boxes, &s.name, may, || {}) => {}, _ = c.closed() => {} }
                    c.close(0u32.into(), b"");
                }
                drop(place);
            });
        }
    }
}

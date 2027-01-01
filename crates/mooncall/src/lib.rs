//! MoonCall's engine: friends by invite code, messages, files and calls, straight from one PC to
//! the other over one encrypted connection each.
//!
//! * There is no account and no server that keeps anything. A PC is known by its own key; a friend
//!   is a key this PC has let in, with a code that works once. Everybody else is turned away
//!   without a word about who is here.
//! * Two PCs reach each other directly. A helper server only introduces them, and carries what is
//!   already encrypted when there is no direct way; the user may name their own, or none.
//! * What is written to a friend who is away waits on this PC and goes out when both are there; or it is left with the account
//!   service as a sealed letter (letters.rs), when both are signed in to one.
//!
//! The app around it hands in a `Disk` that seals files and a function that takes events; it asks
//! for everything else through `Engine`'s methods. No method waits for the network unless it is
//! `async`.

pub mod boxes;
pub mod carry;
pub mod code;
pub mod files;
mod keep;
pub mod letters;
mod link;
pub mod back;
pub mod look;
pub mod media;
pub mod pool;
mod rooms;
mod calls;
pub mod seal;
pub mod server;
pub mod store;
mod share;
pub mod side;
mod talk;
pub mod wire;

use code::Code;
use iroh::endpoint::{presets, Connection, QuicTransportConfig, RelayMode, VarInt};
use iroh::{Endpoint, EndpointId, RelayMap, RelayUrl, SecretKey, Watcher};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use store::{Book, Chat, Disk, Helpers, Invite, Waiting};
use tokio::sync::{mpsc, watch, Notify};
use wire::{Frame, Status};

const ALPN: &[u8] = b"foolmoon/call/1";
/// How long a code opens the door.
const INVITE: u64 = 24 * 3600 * 1000;
/// One made for somebody who asked by @name: they may switch their PC on only days later.
const ANSWER: u64 = 30 * INVITE;
/// The most friends and codes there can be, so nothing grows without end.
const MOST: usize = 200;

pub type Sink = Box<dyn Fn(Value) + Send + Sync>;

pub struct Config {
    pub disk: Disk,
    /// Where files arrive.
    pub downloads: PathBuf,
    /// The name friends see, until one is chosen.
    pub name: String,
    /// Where this PC is stays hidden for now, whatever was chosen; needs a helper, as hiding always does.
    pub hide: bool,
    pub sink: Sink,
}

struct Live {
    conn: Connection,
    tx: mpsc::Sender<Frame>,
    /// Dialled by the PC with the smaller key: of two connections at once, both keep this one.
    low: bool,
    boot: u64,
    /// Messages on their way over this connection.
    /// Said and not yet confirmed: when the last time, and how often before that.
    flying: HashMap<String, (Instant, u32)>,
    /// What had to be told and went out lately: told again when this connection breaks on the way.
    told: Vec<(Instant, Value)>,
    /// This PC and the friend's are in one network, straight, or helped; and how long the way is.
    way: &'static str,
    ms: u64,
}

struct Dial {
    next: Instant,
    wait: Duration,
    busy: bool,
}

#[derive(Clone)]
struct Call {
    id: String,
    conv: String,
    /// Those in it now, besides this PC.
    peers: BTreeSet<String>,
    asked: BTreeSet<String>,
    /// A big group's: it stands open while nobody else is in it, and rang nobody.
    open: bool,
    /// When the first of them came.
    since: u64,
    mine: bool,
}

#[derive(Clone)]
struct Ringing {
    id: String,
    conv: String,
    from: String,
}

/// A call that goes on in a group without this PC, and who is known to be in it.
struct Going {
    call: String,
    who: BTreeSet<String>,
}

struct Moving {
    peer: String,
    /// Where it goes on this PC, for one that arrives.
    part: Option<PathBuf>,
    at: u64,
    size: u64,
    stop: watch::Sender<bool>,
    told: Instant,
    /// The conversation whose pool it belongs to; None for a file of a message.
    pool: Option<String>,
}

#[derive(Default)]
struct State {
    book: Book,
    /// Who may wear the maker's tag: prints of their ids, as the server says ([`look::print_of`]).
    makers: HashSet<String>,
    /// Hidden for now, though the book does not say so.
    veil: bool,
    chats: HashMap<String, Chat>,
    links: HashMap<String, Live>,
    dial: HashMap<String, Dial>,
    call: Option<Call>,
    ringing: Option<Ringing>,
    /// By group.
    going: HashMap<String, Going>,
    /// By message, and by peer for one that goes out.
    moving: HashMap<(String, String), Moving>,
    relay: Option<String>,
    addrs: Vec<String>,
    /// Those in the call whose connection broke, and until when they are waited for.
    gone: HashMap<String, (String, Instant)>,
    /// How each friend who is here says they are.
    status: HashMap<String, Status>,
    looks: look::Looks,
    /// Which files of which pool each of them can hand out.
    have: HashMap<String, HashMap<String, HashSet<String>>>,
    /// When a friend was pushed last, and (with a <) when they pushed.
    pushed: HashMap<String, Instant>,
    /// This PC fetches letters from the account service.
    post: bool,
}

pub struct Engine {
    disk: Disk,
    downloads: PathBuf,
    sink: Sink,
    ep: Endpoint,
    me: String,
    key: SecretKey,
    boot: u64,
    st: Mutex<State>,
    /// By conversation, read when first needed.
    pools: Mutex<HashMap<String, pool::Pool>>,
    media: Mutex<HashMap<String, Arc<media::Shim>>>,
    wake: Notify,
    save: Notify,
    broken: Notify,
    over: watch::Sender<bool>,
    keep: keep::Keep,
}

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn random<const N: usize>() -> [u8; N] {
    let mut b = [0; N];
    getrandom::fill(&mut b).expect("Windows gives random numbers");
    b
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex<const N: usize>(s: &str) -> Option<[u8; N]> {
    if s.len() != N * 2 || !s.is_ascii() {
        return None;
    }
    let mut out = [0; N];
    for (i, o) in out.iter_mut().enumerate() {
        *o = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

/// The same question for a wrong secret takes the same time wherever it is wrong.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
}

fn id_of(e: &EndpointId) -> String {
    hex(e.as_bytes())
}

fn endpoint_of(id: &str) -> Option<EndpointId> {
    EndpointId::from_bytes(&unhex::<32>(id)?).ok()
}

/// A message's id: when it was written, so they sort, and enough chance to be the only one.
fn new_id() -> String {
    format!("{:x}-{}", now(), hex(&random::<8>()))
}

fn relay_mode(b: &Book) -> RelayMode {
    match b.helpers {
        Helpers::Free => RelayMode::Default,
        Helpers::Own => match b.own.trim().parse::<RelayUrl>() {
            Ok(u) => RelayMode::Custom(RelayMap::from(u)),
            Err(_) => RelayMode::Disabled,
        },
        Helpers::Off => RelayMode::Disabled,
    }
}

/// How this PC is reached, the same for everything that comes online here.
fn endpoint(key: SecretKey, alpns: Vec<Vec<u8>>, mode: RelayMode, hide: bool) -> iroh::endpoint::Builder {
    let transport = QuicTransportConfig::builder()
        .keep_alive_interval(Duration::from_secs(15))
        .max_idle_timeout(Some(VarInt::from_u32(40_000).into()))
        .max_concurrent_bidi_streams(VarInt::from_u32(2))
        .max_concurrent_uni_streams(VarInt::from_u32(4))
        .datagram_receive_buffer_size(Some(1024 * 1024))
        // a call's picture that cannot go out in time is better dropped than late
        // (a whole picture of a game has to fit: cut off, it was asked for again, and again)
        .datagram_send_buffer_size(512 * 1024)
        .build();
    let b = Endpoint::builder(presets::Minimal).secret_key(key).alpns(alpns).relay_mode(mode).transport_config(transport);
    if hide {
        b.clear_ip_transports()
    } else {
        // PCs in the same network find each other without any server
        // (left alone it calls into the network every 0.7 s, all day, for friends who are found within seconds all the same)
        b.address_lookup(iroh_mdns_address_lookup::MdnsAddressLookup::builder().service_name("mooncall").discovery_cadence(Duration::from_secs(5)))
    }
}

impl Engine {
    /// Comes online with what the disk knows.
    pub async fn start(cfg: Config) -> Result<Arc<Engine>, String> {
        // a new key would make this PC a stranger to every friend, and an empty list would take the place of the friends: rather not at all now
        if ["key.json", "book.json", "keep.json", "looks.json"].iter().any(|f| cfg.disk.held(f)) {
            return Err("held".into());
        }
        let key = match cfg.disk.load::<String>("key.json").and_then(|s| unhex::<32>(&s)) {
            Some(k) => k,
            None => {
                let k = random::<32>();
                if !cfg.disk.save("key.json", &hex(&k)) {
                    return Err("disk".into());
                }
                k
            }
        };
        let key = SecretKey::from_bytes(&key);
        let looks = Engine::looks_open(&cfg.disk);
        let mut book: Book = cfg.disk.load("book.json").unwrap_or_default();
        if book.name.is_empty() {
            book.name = wire::name(&cfg.name);
            book.hue = u16::from_be_bytes(random::<2>()) % 360;
        }
        // hidden without a helper there would be no way at all
        if book.helpers == Helpers::Off {
            book.hide = false;
        }

        let veil = cfg.hide && book.helpers != Helpers::Off;

        let keep = keep::Keep::open(&cfg.disk)?;
        let ep = endpoint(key.clone(), vec![ALPN.to_vec()], relay_mode(&book), book.hide || veil).bind().await.map_err(|e| e.to_string())?;

        let me = id_of(&ep.id());
        let e = Arc::new(Engine {
            disk: cfg.disk,
            downloads: cfg.downloads,
            sink: cfg.sink,
            ep,
            me,
            key,
            pools: Mutex::new(HashMap::new()),
            boot: u64::from_be_bytes(random()),
            st: Mutex::new(State { book, looks, veil, ..Default::default() }),
            media: Mutex::new(HashMap::new()),
            wake: Notify::new(),
            save: Notify::new(),
            broken: Notify::new(),
            over: watch::channel(false).0,
            keep,
        });
        {
            let mut st = e.st();
            let convs = st.convs(false);
            for c in convs {
                let chat = Chat::open(&e.disk, &c);
                st.chats.insert(c, chat);
            }
            e.where_now(&mut st);
        }
        e.touch();
        tokio::spawn(e.clone().keep_saved());
        tokio::spawn(e.clone().keep_accepting());
        tokio::spawn(e.clone().keep_dialling());
        tokio::spawn(e.clone().watch_place());
        tokio::spawn(e.clone().keep_calls());
        tokio::spawn(e.clone().keep_backed());
        Ok(e)
    }

    /// Says goodbye and goes offline. What is still to be saved is saved.
    pub async fn stop(&self) {
        self.call_leave();
        let _ = self.over.send(true);
        tokio::time::sleep(Duration::from_millis(60)).await;
        self.flush_disk();
        let _ = tokio::time::timeout(Duration::from_secs(3), self.ep.close()).await;
    }

    fn st(&self) -> MutexGuard<'_, State> {
        self.st.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn tell(&self, v: Value) {
        (self.sink)(v);
    }

    /// Something the overview shows has changed.
    fn changed(&self) {
        self.tell(json!({"t": "state"}));
    }

    fn touch(&self) {
        self.save.notify_one();
    }

    /// Resolves when the engine is stopped.
    async fn over(&self) {
        let mut r = self.over.subscribe();
        let _ = r.wait_for(|o| *o).await;
    }

    async fn keep_saved(self: Arc<Self>) {
        loop {
            tokio::select! { _ = self.save.notified() => {}, _ = self.over() => return }
            // a burst of messages is one write
            tokio::select! { _ = tokio::time::sleep(Duration::from_millis(400)) => {}, _ = self.over() => return }
            let e = self.clone();
            let _ = tokio::task::spawn_blocking(move || e.flush_disk()).await;
        }
    }

    fn flush_disk(&self) {
        let mut st = self.st();
        self.disk.save("book.json", &st.book);
        self.looks_save(&mut st.looks);
        for c in st.chats.values_mut().filter(|c| c.dirty()) {
            c.save(&self.disk);
        }
    }

    /// Where this PC can be reached right now, for friends to remember.
    fn where_now(&self, st: &mut State) -> bool {
        let a = self.ep.addr();
        let relay = a.relay_urls().next().map(|u| u.to_string());
        let hidden = st.hidden();
        let addrs: Vec<String> = if hidden { vec![] } else { a.ip_addrs().map(|a| a.to_string()).take(8).collect() };
        if hidden {
            for m in st.book.rooms.iter_mut().flat_map(|r| r.group.members.iter_mut()).filter(|m| m.id == self.me) {
                m.addrs.clear();
            }
        }
        let new = relay != st.relay || addrs != st.addrs;
        st.relay = relay;
        st.addrs = addrs;
        new
    }

    /// Another network, another address: friends hear of it, and those away are looked for again.
    async fn watch_place(self: Arc<Self>) {
        let mut w = self.ep.watch_addr();
        loop {
            tokio::select! { r = w.updated() => if r.is_err() { return }, _ = self.over() => return }
            let all: Vec<String> = {
                let mut st = self.st();
                if !self.where_now(&mut st) {
                    continue;
                }
                st.dial.clear();
                st.links.keys().cloned().collect()
            };
            for p in all {
                let f = self.whereabouts();
                self.send(&p, f);
            }
            self.wake.notify_one();
            self.changed();
        }
    }

    fn whereabouts(&self) -> Frame {
        let st = self.st();
        Frame::Where { relay: st.relay.clone(), addrs: st.addrs.clone() }
    }

    // ---- about this PC ----

    pub fn id(&self) -> &str {
        &self.me
    }

    /// True when direct IP addresses and mDNS are suppressed (relay-only mode).
    pub fn is_hidden(&self) -> bool {
        self.st().hidden()
    }

    pub fn set_me(&self, name: &str, hue: u16) {
        let (name, all) = {
            let mut st = self.st();
            st.book.name = wire::name(name);
            st.book.hue = hue % 360;
            (st.book.name.clone(), st.links.keys().cloned().collect::<Vec<_>>())
        };
        for p in all {
            self.send(&p, Frame::Me { name: name.clone(), hue: hue % 360 });
        }
        self.touch();
        self.changed();
    }

    /// How PCs are found. The app starts the engine again for it to count.
    pub fn set_ways(&self, helpers: Helpers, own: &str, hide: bool) -> Result<(), String> {
        let own = own.trim();
        if helpers == Helpers::Own && !own.parse::<RelayUrl>().is_ok_and(|u| u.scheme() == "https" && u.host_str().is_some()) {
            return Err("address".into());
        }
        {
            let mut st = self.st();
            st.book.helpers = helpers;
            st.book.own = own.chars().take(200).collect();
            st.book.hide = hide && helpers != Helpers::Off;
        }
        self.flush_disk();
        Ok(())
    }

    // ---- invites ----

    /// A new code. It lets in one person, once, within a day.
    pub fn invite(&self) -> Result<String, String> {
        self.invite_until(INVITE, false)
    }
    /// The code for one who asked to be a friend and got a yes.
    pub fn invite_answer(&self) -> Result<String, String> {
        self.invite_until(ANSWER, true)
    }
    fn invite_until(&self, span: u64, answer: bool) -> Result<String, String> {
        let mut st = self.st();
        let t = now();
        st.book.invites.retain(|i| i.until > t);
        if st.book.invites.iter().filter(|i| i.answer == answer).count() >= if answer { 60 } else { 20 } {
            return Err("many".into());
        }
        let secret = random::<16>();
        let until = t + span;
        self.where_now(&mut st);
        // (this one lies on a server for a while: where this PC is stays out of it, the helpers find it)
        let bare = answer && st.book.helpers != Helpers::Off;
        let code = self.code_for(&st, secret, until, !bare);
        st.book.invites.push(Invite { secret: hex(&secret), code: code.clone(), until, answer });
        drop(st);
        self.touch();
        self.changed();
        Ok(code)
    }

    fn code_for(&self, st: &State, secret: [u8; 16], until: u64, addrs: bool) -> String {
        Code {
            id: *self.ep.id().as_bytes(),
            secret,
            until: (until / 1000) as u32,
            // the usual helpers are known to every MoonCall
            relay: if st.book.helpers == Helpers::Own { st.relay.clone() } else { None },
            addrs: st.addrs.iter().filter(|_| addrs).filter_map(|a| a.parse().ok()).take(4).collect(),
        }
        .write()
    }

    pub fn invite_cancel(&self, code: &str) {
        self.st().book.invites.retain(|i| i.code != code);
        self.touch();
        self.changed();
    }

    /// Uses someone's code. They become a friend as soon as both PCs are online.
    pub fn join(&self, text: &str) -> Result<(), String> {
        let c = Code::read(text).ok_or("code")?;
        let id = hex(&c.id);
        if id == self.me {
            return Err("self".into());
        }
        endpoint_of(&id).ok_or("code")?;
        let until = c.until as u64 * 1000;
        if until <= now() {
            return Err("old".into());
        }
        {
            let mut st = self.st();
            if let Some(f) = st.book.friends.iter_mut().find(|f| f.id == id) {
                // using a code is asking for them again
                if f.blocked {
                    f.blocked = false;
                } else {
                    return Err("already".into());
                }
            }
            if st.book.friends.len() >= MOST || st.book.waiting.len() >= 20 {
                return Err("many".into());
            }
            st.book.waiting.retain(|w| w.id != id);
            st.book.waiting.push(Waiting { id: id.clone(), secret: hex(&c.secret), relay: c.relay, addrs: c.addrs.iter().map(|a| a.to_string()).collect(), until });
            st.dial.remove(&id);
        }
        self.touch();
        self.wake.notify_one();
        self.changed();
        Ok(())
    }

    pub fn join_cancel(&self, id: &str) {
        self.st().book.waiting.retain(|w| w.id != id);
        self.touch();
        self.changed();
    }

    // ---- friends ----

    pub fn friend_nick(&self, id: &str, nick: &str) {
        if let Some(f) = self.st().book.friends.iter_mut().find(|f| f.id == id) {
            f.nick = if nick.trim().is_empty() { String::new() } else { wire::name(nick) };
        }
        self.touch();
        self.changed();
    }

    pub fn mute(&self, conv: &str, on: bool) {
        {
            let mut st = self.st();
            if let Some(f) = st.book.friends.iter_mut().find(|f| f.id == conv) {
                f.muted = on;
            } else if let Some(r) = st.book.rooms.iter_mut().find(|r| r.group.id == base(conv)) {
                r.muted = on;
            }
        }
        self.touch();
        self.changed();
    }

    /// A blocked friend finds nobody here: not online, not in a group both are in, no answer.
    pub fn friend_block(&self, id: &str, on: bool) {
        let link = {
            let mut st = self.st();
            if let Some(f) = st.book.friends.iter_mut().find(|f| f.id == id) {
                f.blocked = on;
            }
            st.dial.remove(id);
            if on { st.links.remove(id) } else { None }
        };
        if let Some(l) = link {
            self.lost(id, true);
            l.conn.close(link::BYE, b"");
        }
        self.touch();
        self.wake.notify_one();
        self.changed();
    }

    /// Takes a friend out of the book, with the conversation.
    pub fn friend_remove(&self, id: &str) {
        let link = {
            let mut st = self.st();
            st.book.friends.retain(|f| f.id != id);
            st.book.owed.remove(id);
            st.book.read.remove(id);
            st.forget(id);
            if st.looks.friends.remove(id).is_some() {
                st.looks.new = true;
            }
            st.chats.remove(id);
            // still someone in a group both are in
            if st.known(id) { None } else { st.links.remove(id) }
        };
        if let Some(l) = link {
            self.lost(id, true);
            l.conn.close(link::BYE, b"");
        }
        self.forget(id);
        self.touch();
        self.changed();
    }

    fn forget(&self, conv: &str) {
        if store::plain_id(conv) {
            carry::let_go(&self.disk, conv);
            let _ = std::fs::remove_dir_all(self.disk.dir.join("chats").join(conv));
        }
        self.pool_forget(conv);
    }

    /// Thirty digits both friends see the same, to read to each other when they want to be sure
    /// nobody stands between them.
    pub fn check_words(&self, id: &str) -> String {
        let (a, b) = if self.me.as_str() < id { (self.me.as_str(), id) } else { (id, self.me.as_str()) };
        let h = blake3::derive_key("FoolMoon MoonCall 2026 numbers two friends compare", format!("{a}{b}").as_bytes());
        h.chunks(4).take(6).map(|c| format!("{:05}", u32::from_be_bytes(c.try_into().unwrap()) % 100_000)).collect::<Vec<_>>().join(" ")
    }

    /// Friends and groups that can be written to, by the names shown here.
    pub fn names(&self) -> Vec<(String, String)> {
        let st = self.st();
        let friends = st.book.friends.iter().filter(|f| !f.blocked).map(|f| (f.id.clone(), st.name_of(&f.id)));
        friends.chain(st.book.rooms.iter().filter(|r| r.joined).map(|r| (r.group.id.clone(), r.group.name.clone()))).collect()
    }

    /// The friends alone, by the names shown here.
    pub fn friends(&self) -> Vec<(String, String)> {
        let st = self.st();
        st.book.friends.iter().filter(|f| !f.blocked).map(|f| (f.id.clone(), st.name_of(&f.id))).collect()
    }

    /// Whether this friend is online, and does not mind that one knows.
    pub fn here(&self, id: &str) -> bool {
        let st = self.st();
        st.links.contains_key(id) && !st.unseen(id)
    }

    // ---- the overview ----

    pub fn snapshot(&self) -> Value {
        let convs: Vec<String> = {
            let st = self.st();
            st.convs(false)
        };
        // before the state is held: the two are never held at once
        let pools: HashMap<String, (usize, usize)> = convs.into_iter().map(|c| { let n = self.pool_new(&c); (c, n) }).collect();
        let pool = |c: &str| pools.get(c).map(|n| json!({"n": n.0, "new": n.1}));
        let keep = self.keep_snapshot();
        let st = self.st();
        let t = now();
        let live = |id: &str| st.links.get(id).filter(|_| !st.unseen(id)).map(|l| json!({"way": l.way, "ms": l.ms}));
        let last = |c: &str| st.chats.get(c).and_then(|c| c.recent().next_back().cloned()).map(|mut m| {
            // (only its name is shown in the list, and a voice is long)
            if let Some(g) = &mut m.gift {
                g.code.clear();
            }
            m
        });
        let unread = |c: &str| {
            let read = st.book.read.get(c).copied().unwrap_or(0);
            st.chats.get(c).map_or(0, |c| c.recent().rev().take_while(|m| m.at > read).filter(|m| !m.from.is_empty() && !m.gone).count())
        };
        let fade = |c: &str| st.book.fade.get(c).copied().unwrap_or(0);
        json!({
            "later": st.book.later,
            "post": st.post,
            "me": {"id": self.me, "name": st.book.name, "hue": st.book.hue, "status": st.book.status, "unseen": st.book.unseen, "quietRead": st.book.quiet_read, "look": look::brief(&st.looks.me, &st.looks.here, st.makers.contains(&look::print_of(&self.me)))},
            "ways": {"helpers": st.book.helpers, "own": st.book.own, "hide": st.book.hide},
            "online": st.relay.is_some(),
            "keep": keep,
            "friends": st.book.friends.iter().map(|f| json!({
                "id": f.id, "name": f.name, "nick": f.nick, "hue": f.hue, "seen": f.seen, "blocked": f.blocked, "muted": f.muted,
                "live": live(&f.id), "last": last(&f.id), "unread": unread(&f.id), "fade": fade(&f.id), "post": st.post && st.book.post.contains(&f.id), "status": st.status.get(&f.id).filter(|s| !s.unseen), "pool": pool(&f.id), "look": st.looks.friends.get(&f.id).map(|l| look::brief(l, &st.looks.here, st.makers.contains(&look::print_of(&f.id)))),
            })).collect::<Vec<_>>(),
            "groups": st.book.rooms.iter().map(|r| json!({
                "id": r.group.id, "name": r.group.name, "owner": r.group.owner, "joined": r.joined, "muted": r.muted, "mods": r.group.mods, "fade": fade(&r.group.id),
                "channels": r.group.channels.iter().map(|c| { let id = channel(&r.group.id, &c.id); json!({
                    "id": id, "name": c.name, "quiet": c.quiet, "last": last(&id), "unread": unread(&id), "pool": pool(&id), "fade": fade(&id), "going": st.going.get(&id).map_or(0, |g| g.who.len()),
                }) }).collect::<Vec<_>>(),
                "members": r.group.members.iter().map(|m| json!({"id": m.id, "name": st.name_of(&m.id), "hue": m.hue, "joined": m.joined, "live": live(&m.id)})).collect::<Vec<_>>(),
                "last": last(&r.group.id), "unread": unread(&r.group.id), "pool": pool(&r.group.id),
                "code": st.book.room_codes.iter().find(|c| c.room == r.group.id && c.until > t).map(|c| json!({"code": c.code, "until": c.until})), "going": st.going.get(&r.group.id).map_or(0, |g| g.who.len()),
            })).collect::<Vec<_>>(),
            "invites": st.book.invites.iter().filter(|i| i.until > t && !i.answer).map(|i| json!({"code": i.code, "until": i.until})).collect::<Vec<_>>(),
            "waiting": st.book.waiting.iter().filter(|w| w.until > t).map(|w| json!({"id": w.id, "until": w.until})).collect::<Vec<_>>(),
            "call": st.call.as_ref().map(|c| json!({"id": c.id, "conv": c.conv, "peers": c.peers, "asked": c.asked, "since": c.since})),
            "ringing": st.ringing.as_ref().map(|r| json!({"id": r.id, "conv": r.conv, "from": r.from, "name": st.name_of(&r.from)})),
            "moving": st.moving.iter().map(|((id, _), m)| {
                let said = m.pool.is_none().then(|| st.chats.iter().find_map(|(c, l)| l.recent().find(|x| x.id == *id).and_then(|x| x.file.as_ref()).map(|f| (c.clone(), f.name.clone())))).flatten();
                let (conv, name) = said.unwrap_or_else(|| (m.pool.clone().unwrap_or_default(), String::new()));
                json!({"id": id, "peer": m.peer, "at": m.at, "size": m.size, "out": m.part.is_none(), "conv": conv, "name": name, "pool": m.pool.is_some()})
            }).collect::<Vec<_>>(),
        })
    }
}

/// A group's own id, out of the id of one of its channels.
fn base(conv: &str) -> &str {
    conv.get(..34).filter(|_| conv.starts_with("g-")).unwrap_or(conv)
}

/// What the conversation of a channel is called by.
fn channel(group: &str, id: &str) -> String {
    format!("{group}-{id}")
}

impl State {
    /// The group a conversation is, or is a channel of.
    fn room(&self, conv: &str) -> Option<&store::Room> {
        self.book.rooms.iter().find(|r| r.group.id == base(conv))
    }

    fn channel(&self, conv: &str) -> Option<&wire::Channel> {
        self.room(conv)?.group.channels.iter().find(|c| conv.get(35..) == Some(&c.id))
    }

    fn room_name(&self, conv: &str) -> Option<String> {
        let r = self.room(conv)?;
        Some(self.channel(conv).map_or_else(|| r.group.name.clone(), |c| format!("{} · {}", r.group.name, c.name)))
    }

    /// Whether this one looks after the group.
    fn leads(&self, who: &str, conv: &str) -> bool {
        self.room(conv).is_some_and(|r| r.group.owner == who || r.group.mods.iter().any(|m| m == who))
    }

    /// Whether they may write there.
    fn may_write(&self, who: &str, conv: &str) -> bool {
        self.channel(conv).is_none_or(|c| !c.quiet) || self.leads(who, conv)
    }

    /// Every conversation there is; `joined`: without groups that only asked so far.
    fn convs(&self, joined: bool) -> Vec<String> {
        let rooms = self.book.rooms.iter().filter(|r| r.joined || !joined).flat_map(|r| std::iter::once(r.group.id.clone()).chain(r.group.channels.iter().map(|c| channel(&r.group.id, &c.id))));
        self.book.friends.iter().map(|f| f.id.clone()).chain(rooms).collect()
    }

    fn unseen(&self, id: &str) -> bool {
        self.status.get(id).is_some_and(|s| s.unseen)
    }

    /// A conversation that ends takes along what was set for it.
    fn forget(&mut self, conv: &str) {
        self.chats.remove(conv);
        let b = &mut self.book;
        b.read.remove(conv);
        b.pins.remove(conv);
        b.fade.remove(conv);
        b.fading.retain(|f| f.0 != conv);
        b.later.retain(|l| l.conv != conv);
        if !conv.starts_with("g-") {
            b.post.remove(conv);
            b.posted.remove(conv);
        }
    }

    fn hidden(&self) -> bool {
        self.book.hide || self.veil
    }
    /// Whether this PC talks with that one at all.
    fn known(&self, id: &str) -> bool {
        match self.book.friends.iter().find(|f| f.id == id) {
            Some(f) => !f.blocked,
            None => self.book.rooms.iter().any(|r| r.joined && r.group.members.iter().any(|m| m.id == id)),
        }
    }

    fn friend(&self, id: &str) -> bool {
        self.book.friends.iter().any(|f| f.id == id && !f.blocked)
    }

    fn name_of(&self, id: &str) -> String {
        if let Some(f) = self.book.friends.iter().find(|f| f.id == id) {
            return if f.nick.is_empty() { f.name.clone() } else { f.nick.clone() };
        }
        self.book.rooms.iter().flat_map(|r| &r.group.members).find(|m| m.id == id).map(|m| m.name.clone()).unwrap_or_default()
    }

    /// Who a conversation is with, besides this PC.
    fn people(&self, me: &str, conv: &str) -> Vec<String> {
        if self.book.friends.iter().any(|f| f.id == conv) {
            return if self.friend(conv) { vec![conv.to_string()] } else { vec![] };
        }
        let Some(r) = self.room(conv).filter(|r| r.joined && (conv == r.group.id || self.channel(conv).is_some())) else { return vec![] };
        let blocked = |id: &str| self.book.friends.iter().any(|f| f.id == id && f.blocked);
        r.group.members.iter().filter(|m| m.joined && m.id != me && !blocked(&m.id)).map(|m| m.id.clone()).collect()
    }

    /// The conversation a frame from this person belongs to, when they may write there.
    fn conv(&self, me: &str, from: &str, group: Option<&str>) -> Option<String> {
        match group {
            None => self.friend(from).then(|| from.to_string()),
            Some(g) => self.people(me, g).iter().any(|p| p == from).then(|| g.to_string()),
        }
    }

    fn convs_with(&self, me: &str, peer: &str) -> Vec<String> {
        let mut v: Vec<String> = self.friend(peer).then(|| peer.to_string()).into_iter().collect();
        v.extend(self.convs(true).into_iter().filter(|c| c.starts_with("g-") && self.people(me, c).iter().any(|p| p == peer)));
        v
    }

    fn muted(&self, conv: &str) -> bool {
        self.book.friends.iter().any(|f| f.id == conv && f.muted) || self.room(conv).is_some_and(|r| r.muted)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_there_and_back() {
        assert_eq!(unhex::<3>(&hex(&[0, 171, 255])), Some([0, 171, 255]));
        assert_eq!(unhex::<3>("00abf"), None);
        assert_eq!(unhex::<3>("00abfg"), None);
        assert!(same("ab", "ab") && !same("ab", "ac") && !same("ab", "abc"));
        assert!(store::plain_id(&new_id()));
    }
}

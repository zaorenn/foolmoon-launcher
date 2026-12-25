//! Model Context Protocol client: connected services as MoonAgent tools.
//!
//! Servers are listed in %APPDATA%\app.foolmoon\mcp.json in the same shape Claude Desktop and
//! most MCP docs use ({"mcpServers": {"github": {"url": …}, "files": {"command": "npx", …}}}),
//! so a snippet from any server's README can be pasted in. Local servers run over stdio; remote
//! ones over streamable HTTP. Their tools reach the model as "mcp__<server>__<tool>". A tool that
//! may change something asks the user every time; what any tool returns is treated as text from
//! outside (see guard.rs).

use crate::Lock;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const NO_WINDOW: u32 = 0x0800_0000;
const PROTOCOL: &str = "2025-06-18";

/// One server as written in mcp.json.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Config {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub command: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub args: Vec<String>,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub env: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
    #[serde(default, skip_serializing_if = "HashMap::is_empty")]
    pub headers: HashMap<String, String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub disabled: bool,
}

#[derive(Clone, Debug)]
struct Tool {
    name: String,
    description: String,
    schema: Value,
    read_only: bool,
}

/// What Settings shows for a server.
#[derive(Serialize, Clone, Debug)]
pub struct Info {
    pub name: String,
    pub config: Config,
    /// "off", "connecting", "ready" or "error".
    pub state: String,
    pub error: String,
    pub tools: Vec<String>,
}

/// Requests waiting for the server's answer, by id: the answer or the server's error.
type Pending = Arc<Mutex<HashMap<u64, Sender<Result<Value, Value>>>>>;

enum Link {
    Stdio { stdin: Arc<Mutex<ChildStdin>>, child: Mutex<Child>, pending: Pending },
    Http { url: String, headers: HashMap<String, String>, session: Mutex<Option<String>> },
}

struct Server {
    link: Link,
    next: AtomicU64,
    tools: Mutex<Vec<Tool>>,
    log: Arc<Mutex<Vec<String>>>,
}

#[derive(Default)]
struct Slot {
    state: String,
    error: String,
    server: Option<Arc<Server>>,
}

static SLOTS: Mutex<Option<HashMap<String, Slot>>> = Mutex::new(None);
static DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

fn file() -> PathBuf {
    DIR.guard().clone().unwrap_or_else(crate::store::dir).join("mcp.json")
}

/// The servers in mcp.json, in file order, with their secrets filled back in.
pub fn configs() -> Vec<(String, Config)> {
    let Some(v) = crate::store::bytes(&file()).and_then(|b| serde_json::from_slice::<Value>(&b).ok()) else { return Vec::new() };
    let mut plain = false;
    let list: Vec<(String, Config)> = v["mcpServers"]
        .as_object()
        .map(|m| {
            m.iter()
                .filter_map(|(k, c)| {
                    let mut c: Config = serde_json::from_value(c.clone()).ok()?;
                    plain |= hide_needed(&c);
                    reveal(&mut c);
                    Some((k.clone(), c))
                })
                .collect()
        })
        .unwrap_or_default();
    // a file from an older version, or edited by hand, gets its secrets moved out once
    static MOVED: std::sync::Once = std::sync::Once::new();
    if plain && !cfg!(test) {
        MOVED.call_once(|| {
            let _ = write_configs(&list);
        });
    }
    list
}

fn hide_needed(c: &Config) -> bool {
    let plain = |v: &String| !v.is_empty() && !v.starts_with(SECRET);
    plain(&c.url) || c.headers.values().any(plain) || c.env.iter().any(|(k, v)| secret_env(k) && plain(v))
}

/* ---------- secrets ---------- */
//
// Tokens in headers, secret-looking environment values and a remote server's address (Zapier's
// and others' carry the key in the URL) are kept in Windows' Credential Manager. mcp.json holds
// "credential:<name>" in their place, so the file can be shared or backed up without them.

const SECRET: &str = "credential:";

fn secret_env(key: &str) -> bool {
    let k = key.to_ascii_uppercase();
    ["KEY", "TOKEN", "SECRET", "PASSWORD", "PASS", "PAT", "AUTH", "CREDENTIAL"].iter().any(|w| k.contains(w))
}

fn reveal(c: &mut Config) {
    let get = |v: &mut String| {
        if let Some(t) = v.strip_prefix(SECRET) {
            *v = crate::servers::cred_read(t).unwrap_or_default();
        }
    };
    get(&mut c.url);
    c.headers.values_mut().for_each(get);
    c.env.values_mut().for_each(get);
}

/// The config as it is written to mcp.json: secrets moved to the Credential Manager.
fn hide(name: &str, c: &Config) -> Config {
    let mut c = c.clone();
    if cfg!(test) {
        return c;
    }
    let base = format!("FoolMoon/mcp/{}", name.chars().filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_')).collect::<String>());
    let keep = |field: &str, v: &mut String| {
        if v.is_empty() || v.starts_with(SECRET) {
            return;
        }
        let t = format!("{base}/{field}");
        if crate::servers::cred_write(&t, v).is_ok() {
            *v = format!("{SECRET}{t}");
        }
    };
    keep("url", &mut c.url);
    for (k, v) in c.headers.iter_mut() {
        keep(&format!("h/{k}"), v);
    }
    for (k, v) in c.env.iter_mut().filter(|(k, _)| secret_env(k)) {
        keep(&format!("e/{k}"), v);
    }
    c
}

/// Removes a server's secrets from the Credential Manager.
fn forget_secrets(c: &Config) {
    for v in std::iter::once(&c.url).chain(c.headers.values()).chain(c.env.values()) {
        if let Some(t) = v.strip_prefix(SECRET) {
            let _ = crate::servers::cred_write(t, "");
        }
    }
}

fn write_configs(list: &[(String, Config)]) -> Result<(), String> {
    // other keys in the file (written by hand or another app) are kept, and a file with a mistake
    // in it is left alone rather than replaced by only what FoolMoon knows of it
    let mut root = match crate::store::bytes(&file()).map(|b| serde_json::from_slice::<Value>(&b)) {
        Some(Err(e)) => {
            let (l, c) = (e.line(), e.column());
            return Err(if crate::tools::tr() { format!("mcp.json dosyasında {l}. satır, {c}. sütunda bir yanlış var. Düzelt ya da dosyayı başka yere taşı, sonra yeniden dene.") } else { format!("mcp.json has a mistake on line {l}, column {c}. Fix it or move the file elsewhere, then try again.") });
        }
        Some(Ok(v)) if v.is_object() => v,
        _ => json!({}),
    };
    // secrets of servers that are gone, or that changed, are taken out of the Credential Manager
    if let Some(old) = root["mcpServers"].as_object() {
        for (k, c) in old {
            if let Ok(c) = serde_json::from_value::<Config>(c.clone()) {
                if !list.iter().any(|(n, _)| n == k) {
                    forget_secrets(&c);
                }
            }
        }
    }
    let mut servers = Map::new();
    for (k, c) in list {
        servers.insert(k.clone(), serde_json::to_value(hide(k, c)).map_err(|e| e.to_string())?);
    }
    root["mcpServers"] = Value::Object(servers);
    let path = file();
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
    }
    crate::store::write(&path, &serde_json::to_vec_pretty(&root).unwrap_or_default()).map_err(|e| e.to_string())
}

/// A server name as it may appear inside a tool name.
fn slug(s: &str) -> String {
    let s: String = s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' { c.to_ascii_lowercase() } else { '_' }).collect();
    s.trim_matches('_').chars().take(20).collect()
}

fn tool_name(server: &str, tool: &str) -> String {
    let t: String = tool.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    format!("mcp__{}__{t}", slug(server)).chars().take(64).collect()
}

impl Server {
    fn request(&self, method: &str, params: Value, wait: Duration) -> Result<Value, String> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let msg = json!({"jsonrpc":"2.0","id":id,"method":method,"params":params});
        let r = match &self.link {
            Link::Stdio { stdin, pending, .. } => {
                let (tx, rx) = channel();
                pending.guard().insert(id, tx);
                if let Err(e) = send_line(stdin, &msg) {
                    pending.guard().remove(&id);
                    return Err(format!("{method}: {e}"));
                }
                let r = rx.recv_timeout(wait);
                pending.guard().remove(&id);
                r.map_err(|_| format!("{method}: no answer"))?
            }
            Link::Http { .. } => self.post(&msg, Some(id), wait)?,
        };
        r.map_err(|e| e["message"].as_str().map(str::to_string).unwrap_or_else(|| e.to_string()))
    }

    fn notify(&self, method: &str) {
        let msg = json!({"jsonrpc":"2.0","method":method});
        match &self.link {
            Link::Stdio { stdin, .. } => {
                let _ = send_line(stdin, &msg);
            }
            Link::Http { .. } => {
                let _ = self.post(&msg, None, Duration::from_secs(10));
            }
        }
    }

    /// One JSON-RPC message over streamable HTTP; the answer comes as JSON or as an event stream.
    fn post(&self, msg: &Value, id: Option<u64>, wait: Duration) -> Result<Result<Value, Value>, String> {
        let Link::Http { url, headers, session } = &self.link else { unreachable!() };
        let agent: ureq::Agent = ureq::Agent::config_builder().middleware(crate::veil::gate).timeout_global(Some(wait)).http_status_as_error(false).build().into();
        let mut req = agent.post(url).header("Content-Type", "application/json").header("Accept", "application/json, text/event-stream").header("MCP-Protocol-Version", PROTOCOL);
        for (k, v) in headers {
            req = req.header(k, v);
        }
        if let Some(s) = session.guard().clone() {
            req = req.header("Mcp-Session-Id", &s);
        }
        let resp = req.send(msg.to_string()).map_err(|e| e.to_string())?;
        let code = resp.status().as_u16();
        if let Some(s) = resp.headers().get("mcp-session-id").and_then(|v| v.to_str().ok()) {
            *session.guard() = Some(s.to_string());
        }
        let kind = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
        let mut body = resp.into_body();
        if code == 401 || code == 403 {
            return Err(if crate::tools::tr() { "Sunucu girişi kabul etmedi (token ya da adres yanlış ya da süresi dolmuş).".into() } else { "The server refused the sign-in (wrong or expired token or address).".into() });
        }
        if code >= 400 {
            let t = body.read_to_string().unwrap_or_default();
            return Err(format!("HTTP {code}: {}", t.chars().take(200).collect::<String>()));
        }
        let Some(id) = id else { return Ok(Ok(Value::Null)) };
        let pick = |v: &Value| -> Option<Result<Value, Value>> {
            (v["id"].as_u64() == Some(id)).then(|| match v.get("error") {
                Some(e) => Err(e.clone()),
                None => Ok(v.get("result").cloned().unwrap_or(Value::Null)),
            })
        };
        if kind.starts_with("text/event-stream") {
            let reader = BufReader::new(body.into_reader());
            let mut data = String::new();
            for line in reader.lines() {
                let line = line.map_err(|e| e.to_string())?;
                if let Some(d) = line.strip_prefix("data:") {
                    data.push_str(d.trim_start());
                } else if line.is_empty() && !data.is_empty() {
                    if let Some(r) = serde_json::from_str::<Value>(&data).ok().as_ref().and_then(pick) {
                        return Ok(r);
                    }
                    data.clear();
                }
            }
            return Err("the event stream ended without an answer".into());
        }
        let v: Value = body.read_json().map_err(|e| e.to_string())?;
        pick(&v).ok_or_else(|| "an answer to another request".to_string())
    }

    fn list_tools(&self) -> Result<Vec<Tool>, String> {
        let mut out = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..10 {
            let params = cursor.as_ref().map(|c| json!({"cursor": c})).unwrap_or_else(|| json!({}));
            let r = self.request("tools/list", params, Duration::from_secs(30))?;
            for t in r["tools"].as_array().into_iter().flatten() {
                let Some(name) = t["name"].as_str() else { continue };
                let mut schema = t["inputSchema"].clone();
                if !schema.is_object() {
                    schema = json!({"type":"object","properties":{}});
                }
                out.push(Tool {
                    name: name.to_string(),
                    description: t["description"].as_str().unwrap_or("").chars().take(300).collect(),
                    schema,
                    read_only: t["annotations"]["readOnlyHint"].as_bool() == Some(true),
                });
            }
            cursor = r["nextCursor"].as_str().map(str::to_string);
            if cursor.is_none() {
                break;
            }
        }
        Ok(out)
    }

    fn stop(&self) {
        if let Link::Stdio { child, .. } = &self.link {
            let mut c = child.guard();
            // cmd.exe /C npx … : the server itself is a grandchild
            crate::engine::kill_tree(c.id());
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

/// Writes one message as a line. The lock is taken once: taking it again for the flush in the
/// same statement would wait for itself forever.
fn send_line(stdin: &Mutex<ChildStdin>, msg: &Value) -> std::io::Result<()> {
    let mut w = stdin.guard();
    w.write_all(format!("{msg}\n").as_bytes())?;
    w.flush()
}

/// Starts a local server and wires its output to the pending requests.
fn spawn(cfg: &Config, log: Arc<Mutex<Vec<String>>>) -> Result<Link, String> {
    crate::veil::shut()?;
    // npx and other npm shims are .cmd files, which only cmd.exe runs
    let mut c = Command::new("cmd.exe");
    c.arg("/C").arg(&cfg.command).args(&cfg.args).envs(&cfg.env);
    c.current_dir(std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".into()));
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(NO_WINDOW);
    let mut child = c.spawn().map_err(|e| format!("{}: {e}", cfg.command))?;
    crate::engine::tie_to_app(&child);
    let stdin = Arc::new(Mutex::new(child.stdin.take().ok_or("no stdin")?));
    let stdout = child.stdout.take().ok_or("no stdout")?;
    let stderr = child.stderr.take().ok_or("no stderr")?;
    let pending: Pending = Arc::new(Mutex::new(HashMap::new()));
    std::thread::spawn(move || {
        for l in BufReader::new(stderr).lines().map_while(Result::ok) {
            let mut g = log.guard();
            g.push(l);
            let n = g.len();
            if n > 30 {
                g.drain(..n - 30);
            }
        }
    });
    let (p, out) = (pending.clone(), stdin.clone());
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
            match (msg["method"].as_str(), msg.get("id")) {
                // an answer: to whoever waits for it
                (None, Some(id)) => {
                    if let Some(tx) = id.as_u64().and_then(|id| p.guard().remove(&id)) {
                        let _ = tx.send(match msg.get("error") {
                            Some(e) => Err(e.clone()),
                            None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
                        });
                    }
                }
                // the few things a server may ask: a plain answer
                (Some(m), Some(id)) => {
                    let reply = match m {
                        "ping" => json!({"jsonrpc":"2.0","id":id,"result":{}}),
                        "roots/list" => json!({"jsonrpc":"2.0","id":id,"result":{"roots":[]}}),
                        _ => json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"not supported"}}),
                    };
                    let _ = send_line(&out, &reply);
                }
                _ => {}
            }
        }
        p.guard().clear();
    });
    Ok(Link::Stdio { stdin, child: Mutex::new(child), pending })
}

fn set_slot(name: &str, state: &str, error: &str, server: Option<Arc<Server>>) {
    let mut g = SLOTS.guard();
    let slots = g.get_or_insert_with(HashMap::new);
    let slot = slots.entry(name.to_string()).or_default();
    if let Some(old) = slot.server.take() {
        if server.as_ref().is_none_or(|s| !Arc::ptr_eq(s, &old)) {
            old.stop();
        }
    }
    slot.state = state.into();
    slot.error = error.into();
    slot.server = server;
    drop(g);
    crate::moon::emit("mcp-changed", Value::Null);
}

/// Connects one server: start (or reach) it, shake hands, read its tools.
fn connect(name: &str, cfg: &Config) {
    if cfg.disabled {
        set_slot(name, "off", "", None);
        return;
    }
    set_slot(name, "connecting", "", None);
    let log = Arc::new(Mutex::new(Vec::new()));
    let link = if !cfg.url.is_empty() {
        Ok(Link::Http { url: cfg.url.clone(), headers: cfg.headers.clone(), session: Mutex::new(None) })
    } else if !cfg.command.is_empty() {
        spawn(cfg, log.clone())
    } else {
        Err("no command or url".into())
    };
    let server = match link {
        Ok(link) => Arc::new(Server { link, next: AtomicU64::new(1), tools: Mutex::new(Vec::new()), log: log.clone() }),
        Err(e) => return set_slot(name, "error", &e, None),
    };
    // npx may download the server first, so the handshake gets time
    let hello = json!({"protocolVersion": PROTOCOL, "capabilities": {}, "clientInfo": {"name": "FoolMoon", "version": env!("CARGO_PKG_VERSION")}});
    let r = server.request("initialize", hello, Duration::from_secs(90)).and_then(|_| {
        server.notify("notifications/initialized");
        server.list_tools()
    });
    match r {
        Ok(tools) => {
            *server.tools.guard() = tools;
            set_slot(name, "ready", "", Some(server));
        }
        Err(e) => {
            let tail = server.log.guard().iter().rev().take(3).rev().cloned().collect::<Vec<_>>().join(" | ");
            server.stop();
            set_slot(name, "error", &if tail.is_empty() { e } else { format!("{e} ({tail})") }, None);
        }
    }
}

/// Connects every server in mcp.json, each on its own thread.
pub fn start() {
    for (name, cfg) in configs() {
        std::thread::spawn(move || connect(&name, &cfg));
    }
}

/// The connected servers, by name: always in the same order, so the tool list a request carries
/// stays the same from one to the next and the model server can reuse its processing.
fn ready() -> Vec<(String, Arc<Server>)> {
    let mut list: Vec<(String, Arc<Server>)> = SLOTS.guard().as_ref().map(|m| m.iter().filter_map(|(k, s)| Some((k.clone(), s.server.clone()?))).collect()).unwrap_or_default();
    list.sort_by(|a, b| a.0.cmp(&b.0));
    list
}

/// The tools of every connected server, for the model.
pub fn schema() -> Vec<Value> {
    let mut out = Vec::new();
    for (name, s) in ready() {
        for t in s.tools.guard().iter() {
            out.push(json!({"type":"function","function":{"name": tool_name(&name, &t.name), "description": format!("[{name}] {}", t.description), "parameters": t.schema}}));
        }
    }
    out
}

fn find(exposed: &str) -> Option<(String, Arc<Server>, Tool)> {
    ready().into_iter().find_map(|(name, s)| {
        let t = s.tools.guard().iter().find(|t| tool_name(&name, &t.name) == exposed).cloned()?;
        Some((name, s, t))
    })
}

/// Is this a tool that only reads (its server says so)?
pub fn read_only(exposed: &str) -> bool {
    find(exposed).is_some_and(|(_, _, t)| t.read_only)
}

/// Step title for the notch: "GitHub: create_issue".
pub fn describe(exposed: &str) -> Option<(String, &'static str)> {
    let (name, _, t) = find(exposed)?;
    Some((format!("{name}: {}", t.name.replace('_', " ")), if t.read_only { "read" } else { "execute" }))
}

/// Runs a tool. One that may change something asks the user first, every time.
pub fn run(call_id: &str, exposed: &str, args: &Value) -> Result<String, String> {
    let tr = crate::tools::tr();
    let Some((name, server, tool)) = find(exposed) else {
        return Err(if tr { "Bu bağlantı şu an hazır değil (Ayarlar ▸ Bağlantılar).".into() } else { "That connection is not ready (Settings ▸ Connections).".into() });
    };
    if !tool.read_only {
        let shown: String = args.to_string().chars().take(160).collect();
        let title = format!("{name}: {} {shown}", tool.name.replace('_', " "));
        if !crate::moon::ask_permission(call_id, &title, "execute", args) {
            return Err(if tr { "Kullanıcı izin vermedi.".into() } else { "The user denied permission.".into() });
        }
    }
    let args = if args.is_object() { args.clone() } else { json!({}) };
    let r = server.request("tools/call", json!({"name": tool.name, "arguments": args}), Duration::from_secs(180))?;
    let mut text = String::new();
    for c in r["content"].as_array().into_iter().flatten() {
        match c["type"].as_str() {
            Some("text") => text.push_str(c["text"].as_str().unwrap_or("")),
            Some("resource") => text.push_str(c["resource"]["text"].as_str().unwrap_or("")),
            Some(other) => text.push_str(&format!("[{other}]")),
            None => {}
        }
        text.push('\n');
    }
    if text.trim().is_empty() {
        if let Some(s) = r.get("structuredContent") {
            text = s.to_string();
        }
    }
    let text = text.trim().to_string();
    if r["isError"].as_bool() == Some(true) {
        Err(if text.is_empty() { "the tool failed".into() } else { text })
    } else {
        Ok(if text.is_empty() { "(ok)".into() } else { text })
    }
}

/// Every server with its state, for Settings.
pub fn list() -> Vec<Info> {
    let slots = SLOTS.guard();
    configs()
        .into_iter()
        .map(|(name, config)| {
            let slot = slots.as_ref().and_then(|m| m.get(&name));
            let tools = slot.and_then(|s| s.server.as_ref()).map(|s| s.tools.guard().iter().map(|t| t.name.clone()).collect()).unwrap_or_default();
            let state = slot.map(|s| s.state.clone()).unwrap_or_else(|| if config.disabled { "off".into() } else { "connecting".into() });
            Info { name, state, error: slot.map(|s| s.error.clone()).unwrap_or_default(), tools, config }
        })
        .collect()
}

/// Adds or replaces a server and connects it.
pub fn save(name: &str, cfg: Config) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("name".into());
    }
    if cfg.command.trim().is_empty() && cfg.url.trim().is_empty() {
        return Err(if crate::tools::tr() { "Komut ya da adres gerekli.".into() } else { "A command or an address is needed.".into() });
    }
    let mut list = configs();
    match list.iter_mut().find(|(k, _)| k == name) {
        Some(e) => e.1 = cfg.clone(),
        None => list.push((name.to_string(), cfg.clone())),
    }
    write_configs(&list)?;
    let name = name.to_string();
    std::thread::spawn(move || connect(&name, &cfg));
    Ok(())
}

/// Ends every connected service; each starts again when it is next asked.
pub fn stop_all() {
    for s in SLOTS.guard().take().into_iter().flatten().filter_map(|(_, s)| s.server) {
        s.stop();
    }
}

pub fn remove(name: &str) -> Result<(), String> {
    let mut list = configs();
    list.retain(|(k, _)| k != name);
    write_configs(&list)?;
    set_slot(name, "off", "", None);
    SLOTS.guard().as_mut().map(|m| m.remove(name));
    crate::moon::emit("mcp-changed", Value::Null);
    Ok(())
}

pub fn set_enabled(name: &str, on: bool) -> Result<(), String> {
    let mut cfg = configs().into_iter().find(|(k, _)| k == name).map(|x| x.1).ok_or("no such server")?;
    cfg.disabled = !on;
    save(name, cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_tools_the_way_models_accept() {
        assert_eq!(tool_name("GitHub", "create_issue"), "mcp__github__create_issue");
        assert_eq!(tool_name("My Mail!", "read.inbox"), "mcp__my_mail__read_inbox");
        assert!(tool_name(&"x".repeat(80), &"y".repeat(80)).len() <= 64);
    }

    #[test]
    fn reads_and_writes_claude_desktop_config() {
        let dir = std::env::temp_dir().join(format!("fm-mcp-{}", std::process::id()));
        *DIR.guard() = Some(dir.clone());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(file(), r#"{"keep": 1, "mcpServers": {"files": {"command": "npx", "args": ["-y", "@modelcontextprotocol/server-filesystem", "C:\\Users"]}}}"#).unwrap();
        assert_eq!(configs()[0].1.command, "npx");
        let mut list = configs();
        list.push(("github".into(), Config { url: "https://api.githubcopilot.com/mcp/".into(), headers: HashMap::from([("Authorization".into(), "Bearer x".into())]), ..Default::default() }));
        write_configs(&list).unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(file()).unwrap()).unwrap();
        assert_eq!(v["keep"], 1);
        assert_eq!(v["mcpServers"]["github"]["url"], "https://api.githubcopilot.com/mcp/");
        assert!(v["mcpServers"]["github"].get("command").is_none());
        // a file with a mistake made by hand is not replaced by what could be read of it
        let broken = "{\"mcpServers\": {\"files\": {\"command\": \"npx\",}}}";
        std::fs::write(file(), broken).unwrap();
        assert!(write_configs(&list).unwrap_err().contains('1'));
        assert_eq!(std::fs::read_to_string(file()).unwrap(), broken);
        let _ = std::fs::remove_dir_all(dir);
    }
}

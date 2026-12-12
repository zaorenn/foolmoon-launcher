//! Agent Client Protocol client. FoolMoon spawns agents that speak ACP over stdio
//! (`hermes acp`, `openclaw acp`, `opencode acp`), sends them prompts, and streams everything
//! they do (plan, tool calls, message chunks) to the notch. The agent can ask FoolMoon to read
//! and write files and to run terminal commands; permission requests go to the user.
//! MoonAgent can also hand a task to one of them (ask_agent) and read back its answer.

use crate::Lock;
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, watch, Mutex as AMutex};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Serialize, Clone)]
pub struct AgentInfo {
    pub id: String,
    pub name: String,
    pub installed: bool,
}

/// Agents FoolMoon knows how to start: the commands each has gone by, newest first, what starts
/// it speaking ACP, and its name. `cmd /C` covers npm shims (.cmd) as well as .exe files. Claude's
/// adapter was `claude-code-acp` before it became `claude-agent-acp`; one installed under the old
/// name still starts.
fn spec(id: &str) -> Option<(&'static [&'static str], Vec<&'static str>, &'static str)> {
    match id {
        "hermes" => Some((&["hermes"], vec!["acp"], "Hermes Agent")),
        "openclaw" => Some((&["openclaw"], vec!["acp"], "OpenClaw")),
        "opencode" => Some((&["opencode"], vec!["acp"], "opencode")),
        "claude" => Some((&["claude-agent-acp", "claude-code-acp"], vec![], "Claude Code")),
        "gemini" => Some((&["gemini"], vec!["--acp"], "Gemini CLI")),
        "codex" => Some((&["codex-acp"], vec![], "Codex")),
        _ => None,
    }
}

fn on_path(bin: &str) -> bool {
    use std::os::windows::process::CommandExt;
    // No console window: without the flag every lookup flashes one in the release build.
    std::process::Command::new("where.exe")
        .arg(bin)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

/// The first of an agent's commands that is installed.
fn found(bins: &'static [&'static str]) -> Option<&'static str> {
    bins.iter().copied().find(|b| on_path(b))
}

/// Gemini CLI starts speaking ACP with `--acp`; versions before that know only
/// `--experimental-acp`, which later ones are dropping. Its help says which one it takes.
fn acp_flag(help: &str) -> &'static str {
    if !help.contains("--acp") && help.contains("--experimental-acp") {
        "--experimental-acp"
    } else {
        "--acp"
    }
}

/// The flag the installed Gemini CLI takes, asked once a run.
async fn gemini_flag() -> &'static str {
    static FLAG: Mutex<Option<&'static str>> = Mutex::new(None);
    if let Some(f) = *FLAG.guard() {
        return f;
    }
    let help = Command::new("cmd.exe")
        .args(["/C", "gemini", "--help"])
        .current_dir(home())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    // not known this time (slow to answer): the current flag, and asked again next time
    let Ok(Ok(out)) = tokio::time::timeout(Duration::from_secs(15), help).await else { return "--acp" };
    let flag = acp_flag(&(String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr)));
    *FLAG.guard() = Some(flag);
    flag
}

const IDS: [&str; 6] = ["hermes", "openclaw", "opencode", "claude", "gemini", "codex"];

/// The installed agents.
pub fn installed() -> Vec<AgentInfo> {
    available().into_iter().filter(|a| a.installed).collect()
}

/// Every agent FoolMoon knows, with whether it is on PATH. Looked up at most once a minute:
/// each lookup starts where.exe once per agent, and the launcher asks every time it opens.
pub fn available() -> Vec<AgentInfo> {
    static SEEN: Mutex<Option<(std::time::Instant, Vec<AgentInfo>)>> = Mutex::new(None);
    if let Some((at, list)) = SEEN.guard().as_ref() {
        if at.elapsed() < std::time::Duration::from_secs(60) {
            return list.clone();
        }
    }
    let list: Vec<AgentInfo> = IDS
        .iter()
        .filter_map(|id| {
            let (bins, _, name) = spec(id)?;
            Some(AgentInfo { id: id.to_string(), name: name.to_string(), installed: found(bins).is_some() })
        })
        .collect();
    *SEEN.guard() = Some((std::time::Instant::now(), list.clone()));
    list
}

fn home() -> String {
    std::env::var("USERPROFILE").unwrap_or_else(|_| "C:\\".into())
}

struct Term {
    out: Arc<Mutex<String>>,
    limit: usize,
    exit: watch::Receiver<Option<i32>>,
    kill: Mutex<Option<oneshot::Sender<()>>>,
}

pub struct Conn {
    id: String,
    stdin: AMutex<ChildStdin>,
    next: AtomicU64,
    pending: Mutex<HashMap<u64, oneshot::Sender<Result<Value, Value>>>>,
    session: Mutex<Option<String>>,
    perms: Mutex<Vec<Value>>,
    terms: Mutex<HashMap<String, Arc<Term>>>,
    term_seq: AtomicU64,
    /// The answers each open question of the agent offers, by its id, so an answer's kind is known.
    options: Mutex<HashMap<String, Vec<(String, String)>>>,
    /// When the user last allowed something the agent asked; the next write or command it runs
    /// uses that answer instead of asking again.
    approved: Mutex<Option<Instant>>,
    /// The user chose "always allow" in one of the agent's own questions.
    always: AtomicBool,
    /// While MoonAgent asks this agent something, its answer is collected here instead of being
    /// spoken in the notch as if it were MoonAgent's.
    capture: Mutex<Option<String>>,
    _child: AMutex<Child>,
}

impl Conn {
    async fn send(&self, msg: Value) -> Result<(), String> {
        let mut line = serde_json::to_vec(&msg).map_err(|e| e.to_string())?;
        line.push(b'\n');
        let mut w = self.stdin.lock().await;
        w.write_all(&line).await.map_err(|e| e.to_string())?;
        w.flush().await.map_err(|e| e.to_string())
    }

    async fn request(&self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending.guard().insert(id, tx);
        self.send(json!({"jsonrpc":"2.0","id":id,"method":method,"params":params})).await?;
        match rx.await {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(e)) => Err(e.get("message").and_then(|m| m.as_str()).unwrap_or("agent error").to_string() + &code_hint(&e)),
            Err(_) => Err("agent exited".into()),
        }
    }

    async fn reply(&self, id: Value, result: Result<Value, (i64, String)>) {
        let msg = match result {
            Ok(r) => json!({"jsonrpc":"2.0","id":id,"result":r}),
            Err((code, m)) => json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":m}}),
        };
        let _ = self.send(msg).await;
    }
}

fn code_hint(e: &Value) -> String {
    match e.get("code").and_then(|c| c.as_i64()) {
        Some(-32000) => " (auth_required)".into(),
        _ => String::new(),
    }
}

pub struct Acp {
    app: AppHandle,
    conns: AMutex<HashMap<String, Arc<Conn>>>,
}

impl Acp {
    pub fn new(app: AppHandle) -> Self {
        Acp { app, conns: AMutex::new(HashMap::new()) }
    }

    fn status(&self, agent: &str, state: &str, detail: &str) {
        let _ = self.app.emit("acp-status", json!({"agent":agent,"state":state,"detail":detail}));
    }

    async fn ensure(&self, agent: &str) -> Result<Arc<Conn>, String> {
        let mut conns = self.conns.lock().await;
        if let Some(c) = conns.get(agent) {
            return Ok(c.clone());
        }
        let (bins, mut args, _) = spec(agent).ok_or("unknown agent")?;
        self.status(agent, "starting", "");
        let bin = tokio::task::spawn_blocking(move || found(bins)).await.ok().flatten().unwrap_or(bins[0]);
        if agent == "gemini" {
            args = vec![gemini_flag().await];
        }
        let mut child = Command::new("cmd.exe")
            .arg("/C")
            .arg(bin)
            .args(&args)
            .current_dir(home())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("{bin}: {e}"))?;
        if let Some(h) = child.raw_handle() {
            crate::engine::tie_handle(h);
        }
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let stderr = child.stderr.take().ok_or("no stderr")?;
        let conn = Arc::new(Conn {
            id: agent.to_string(),
            stdin: AMutex::new(stdin),
            next: AtomicU64::new(1),
            pending: Mutex::new(HashMap::new()),
            session: Mutex::new(None),
            perms: Mutex::new(Vec::new()),
            terms: Mutex::new(HashMap::new()),
            term_seq: AtomicU64::new(1),
            options: Mutex::new(HashMap::new()),
            approved: Mutex::new(None),
            always: AtomicBool::new(false),
            capture: Mutex::new(None),
            _child: AMutex::new(child),
        });

        // stderr: keep the last lines for error messages
        let app = self.app.clone();
        let name = agent.to_string();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stderr).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let _ = app.emit("acp-log", json!({"agent":name,"line":l}));
            }
        });

        // stdout: newline-delimited JSON-RPC
        let reader = conn.clone();
        let app = self.app.clone();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let Ok(msg) = serde_json::from_str::<Value>(&l) else { continue };
                let method = msg.get("method").and_then(|m| m.as_str()).map(str::to_string);
                match (method, msg.get("id").cloned()) {
                    (None, Some(id)) => {
                        if let Some(n) = id.as_u64() {
                            if let Some(tx) = reader.pending.guard().remove(&n) {
                                let r = match msg.get("error") {
                                    Some(e) => Err(e.clone()),
                                    None => Ok(msg.get("result").cloned().unwrap_or(Value::Null)),
                                };
                                let _ = tx.send(r);
                            }
                        }
                    }
                    (Some(m), Some(id)) => {
                        let c = reader.clone();
                        let a = app.clone();
                        let params = msg.get("params").cloned().unwrap_or(Value::Null);
                        tokio::spawn(async move { handle_request(&a, &c, &m, id, params).await });
                    }
                    (Some(m), None) if m == "session/update" => {
                        let update = msg["params"]["update"].clone();
                        if update["sessionUpdate"] == "agent_message_chunk" {
                            if let Some(buf) = reader.capture.guard().as_mut() {
                                buf.push_str(update["content"]["text"].as_str().unwrap_or(""));
                                continue;
                            }
                        }
                        let _ = app.emit("acp-update", json!({"agent":reader.id,"update":update}));
                    }
                    _ => {}
                }
            }
            reader.pending.guard().clear();
            let _ = app.emit("acp-status", json!({"agent":reader.id,"state":"exited","detail":""}));
        });

        // an agent that never answers must not hold every other agent's start behind it
        let slow = || format!("{agent} did not start in time");
        let init = tokio::time::timeout(
            Duration::from_secs(90),
            conn.request(
                "initialize",
                json!({
                    "protocolVersion": 1,
                    "clientCapabilities": {"fs": {"readTextFile": true, "writeTextFile": true}, "terminal": true},
                    "clientInfo": {"name": "foolmoon", "title": "FoolMoon", "version": env!("CARGO_PKG_VERSION")}
                }),
            ),
        )
        .await
        .map_err(|_| slow())??;
        let s = tokio::time::timeout(Duration::from_secs(90), conn.request("session/new", json!({"cwd": home(), "mcpServers": []}))).await.map_err(|_| slow())??;
        let sid = s.get("sessionId").and_then(|v| v.as_str()).ok_or("no sessionId")?.to_string();
        *conn.session.guard() = Some(sid);
        let title = init["agentInfo"]["title"].as_str().or(init["agentInfo"]["name"].as_str()).unwrap_or(agent).to_string();
        self.status(agent, "ready", &title);
        conns.insert(agent.to_string(), conn.clone());
        Ok(conn)
    }

    pub async fn prompt(&self, agent: &str, text: &str) -> Result<String, String> {
        let conn = match self.ensure(agent).await {
            Ok(c) => c,
            Err(e) => {
                self.conns.lock().await.remove(agent);
                return Err(e);
            }
        };
        let sid = conn.session.guard().clone().ok_or("no session")?;
        let r = conn.request("session/prompt", json!({"sessionId": sid, "prompt": [{"type":"text","text":text}]})).await;
        if r.is_err() {
            self.conns.lock().await.remove(agent);
        }
        Ok(r?.get("stopReason").and_then(|s| s.as_str()).unwrap_or("end_turn").to_string())
    }

    /// Hands a task to an agent for MoonAgent and returns what it answered. Its steps still show
    /// in the notch; its words come back here.
    pub async fn ask(&self, agent: &str, text: &str) -> Result<String, String> {
        let conn = match self.ensure(agent).await {
            Ok(c) => c,
            Err(e) => {
                self.conns.lock().await.remove(agent);
                return Err(e);
            }
        };
        let sid = conn.session.guard().clone().ok_or("no session")?;
        *conn.capture.guard() = Some(String::new());
        let r = conn.request("session/prompt", json!({"sessionId": sid, "prompt": [{"type":"text","text":text}]})).await;
        let said = conn.capture.guard().take().unwrap_or_default();
        if r.is_err() {
            self.conns.lock().await.remove(agent);
        }
        r?;
        Ok(said.trim().to_string())
    }

    pub async fn cancel(&self, agent: &str) {
        let Some(conn) = self.conns.lock().await.get(agent).cloned() else { return };
        let pending: Vec<Value> = std::mem::take(&mut *conn.perms.guard());
        for id in pending {
            conn.reply(id, Ok(json!({"outcome":{"outcome":"cancelled"}}))).await;
        }
        let sid = conn.session.guard().clone();
        if let Some(sid) = sid {
            let _ = conn.send(json!({"jsonrpc":"2.0","method":"session/cancel","params":{"sessionId":sid}})).await;
        }
    }

    pub async fn permission(&self, agent: &str, id: Value, option: Option<String>) {
        let Some(conn) = self.conns.lock().await.get(agent).cloned() else { return };
        conn.perms.guard().retain(|p| p != &id);
        let offered = conn.options.guard().remove(&id.to_string()).unwrap_or_default();
        let kind = option.as_ref().and_then(|o| offered.iter().find(|(i, _)| i == o)).map(|(_, k)| k.clone()).unwrap_or_default();
        if kind.starts_with("allow") {
            *conn.approved.guard() = Some(Instant::now());
        }
        if kind == "allow_always" {
            conn.always.store(true, Ordering::Relaxed);
        }
        let outcome = match option {
            Some(o) => json!({"outcome":{"outcome":"selected","optionId":o}}),
            None => json!({"outcome":{"outcome":"cancelled"}}),
        };
        conn.reply(id, Ok(outcome)).await;
    }
}

/// Has the user agreed to what the agent is about to do? An answer the user just gave to the
/// agent's own question counts, once, unless the target is sensitive; otherwise FoolMoon asks.
async fn host_ok(c: &Arc<Conn>, what: String, input: Value, sensitive: bool) -> bool {
    if !sensitive && (c.always.load(Ordering::Relaxed) || c.approved.guard().take().is_some_and(|t| t.elapsed() < Duration::from_secs(120))) {
        return true;
    }
    let call = format!("{}-host-{}", c.id, c.term_seq.fetch_add(1, Ordering::Relaxed));
    tokio::task::spawn_blocking(move || crate::moon::ask_permission(&call, &what, "execute", &input)).await.unwrap_or(false)
}

async fn handle_request(app: &AppHandle, c: &Arc<Conn>, method: &str, id: Value, p: Value) {
    let s = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    match method {
        "session/request_permission" => {
            c.perms.guard().push(id.clone());
            let offered = p["options"].as_array().map(|a| a.iter().map(|o| (o["optionId"].as_str().unwrap_or("").to_string(), o["kind"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
            c.options.guard().insert(id.to_string(), offered);
            let _ = app.emit("acp-permission", json!({"agent":c.id,"id":id,"toolCall":p["toolCall"],"options":p["options"]}));
        }
        "fs/read_text_file" => {
            if tokio::fs::metadata(s("path")).await.is_ok_and(|m| m.len() > 20 << 20) {
                return c.reply(id, Err((-32002, "file too large (over 20 MB)".into()))).await;
            }
            let r = tokio::fs::read_to_string(s("path")).await.map(|text| {
                let line = p.get("line").and_then(|v| v.as_u64()).unwrap_or(1).max(1) as usize;
                let limit = p.get("limit").and_then(|v| v.as_u64()).map(|v| v as usize);
                if line == 1 && limit.is_none() {
                    text
                } else {
                    let it = text.lines().skip(line - 1);
                    match limit { Some(n) => it.take(n).collect::<Vec<_>>().join("\n"), None => it.collect::<Vec<_>>().join("\n") }
                }
            });
            c.reply(id, r.map(|t| json!({"content":t})).map_err(|e| (-32002, e.to_string()))).await;
        }
        "fs/write_text_file" => {
            let path = s("path");
            // FoolMoon's own settings, Startup, scripts and programs ask every time; other files
            // were asked about by the agent itself, or ask here
            let tr = crate::tools::tr();
            let who = crate::tools::agent_name(&c.id);
            let what = if tr { format!("{who} bu dosyaya yazmak istiyor") } else { format!("{who} wants to write this file") };
            let sensitive = crate::tools::runs_on_its_own(std::path::Path::new(&path));
            let preview = json!({"path": path, "content": s("content")});
            if !host_ok(c, what, preview, sensitive).await {
                return c.reply(id, Err((-32000, "The user denied permission".into()))).await;
            }
            if let Some(dir) = std::path::Path::new(&path).parent() {
                let _ = tokio::fs::create_dir_all(dir).await;
            }
            let r = tokio::fs::write(&path, s("content")).await;
            c.reply(id, r.map(|_| json!({})).map_err(|e| (-32603, e.to_string()))).await;
        }
        "terminal/create" => {
            let args: Vec<String> = p.get("args").and_then(|a| a.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
            let tr = crate::tools::tr();
            let who = crate::tools::agent_name(&c.id);
            let what = if tr { format!("{who} bir komut çalıştırmak istiyor") } else { format!("{who} wants to run a command") };
            let line = std::iter::once(s("command")).chain(args.iter().cloned()).collect::<Vec<_>>().join(" ");
            if !host_ok(c, what, json!({"script": line}), false).await {
                return c.reply(id, Err((-32000, "The user denied permission".into()))).await;
            }
            let mut cmd = Command::new(s("command"));
            cmd.args(&args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).creation_flags(CREATE_NO_WINDOW).kill_on_drop(true);
            let cwd = s("cwd");
            cmd.current_dir(if cwd.is_empty() { home() } else { cwd });
            if let Some(env) = p.get("env").and_then(|e| e.as_array()) {
                for kv in env {
                    if let (Some(k), Some(v)) = (kv["name"].as_str(), kv["value"].as_str()) {
                        cmd.env(k, v);
                    }
                }
            }
            match cmd.spawn() {
                Err(e) => c.reply(id, Err((-32603, e.to_string()))).await,
                Ok(mut child) => {
                    if let Some(h) = child.raw_handle() {
                        crate::engine::tie_handle(h);
                    }
                    let pid = child.id();
                    let out = Arc::new(Mutex::new(String::new()));
                    for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stderr.take().map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)].into_iter().flatten() {
                        let out = out.clone();
                        tokio::spawn(async move {
                            let mut pipe = pipe;
                            let mut buf = [0u8; 4096];
                            while let Ok(n) = pipe.read(&mut buf).await {
                                if n == 0 { break; }
                                out.guard().push_str(&String::from_utf8_lossy(&buf[..n]));
                            }
                        });
                    }
                    let (etx, erx) = watch::channel(None);
                    let (ktx, krx) = oneshot::channel::<()>();
                    tokio::spawn(async move {
                        let code = tokio::select! {
                            st = child.wait() => st.ok().and_then(|s| s.code()).unwrap_or(-1),
                            _ = krx => {
                                if let Some(pid) = pid {
                                    crate::engine::kill_tree(pid);
                                }
                                let _ = child.kill().await;
                                -1
                            }
                        };
                        let _ = etx.send(Some(code));
                    });
                    let tid = format!("term_{}", c.term_seq.fetch_add(1, Ordering::Relaxed));
                    let limit = p.get("outputByteLimit").and_then(|v| v.as_u64()).unwrap_or(1 << 20) as usize;
                    c.terms.guard().insert(tid.clone(), Arc::new(Term { out, limit, exit: erx, kill: Mutex::new(Some(ktx)) }));
                    c.reply(id, Ok(json!({"terminalId":tid}))).await;
                }
            }
        }
        "terminal/output" | "terminal/wait_for_exit" | "terminal/kill" | "terminal/release" => {
            let tid = s("terminalId");
            let Some(t) = c.terms.guard().get(&tid).cloned() else {
                return c.reply(id, Err((-32002, "unknown terminal".into()))).await;
            };
            match method {
                "terminal/output" => {
                    let mut o = t.out.guard().clone();
                    let truncated = o.len() > t.limit;
                    if truncated {
                        let mut cut = o.len() - t.limit;
                        while !o.is_char_boundary(cut) { cut += 1; }
                        o = o[cut..].to_string();
                    }
                    let exit = *t.exit.borrow();
                    let mut r = json!({"output":o,"truncated":truncated});
                    if let Some(code) = exit {
                        r["exitStatus"] = json!({"exitCode":code,"signal":null});
                    }
                    c.reply(id, Ok(r)).await;
                }
                "terminal/wait_for_exit" => {
                    let mut rx = t.exit.clone();
                    let code = loop {
                        if let Some(code) = *rx.borrow() { break code; }
                        if rx.changed().await.is_err() { break -1; }
                    };
                    c.reply(id, Ok(json!({"exitCode":code,"signal":null}))).await;
                }
                _ => {
                    if let Some(k) = t.kill.guard().take() {
                        let _ = k.send(());
                    }
                    if method == "terminal/release" {
                        c.terms.guard().remove(&tid);
                    }
                    c.reply(id, Ok(json!({}))).await;
                }
            }
        }
        _ => c.reply(id, Err((-32601, format!("method not found: {method}")))).await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gemini_is_started_with_the_flag_its_version_takes() {
        let now = "Options:\n      --acp                 Starts the agent in ACP mode  [boolean]\n      --experimental-acp    [deprecated: Use --acp]  [boolean]";
        let before = "Options:\n      --experimental-acp    Starts the agent in ACP mode  [boolean]";
        assert_eq!(acp_flag(now), "--acp");
        assert_eq!(acp_flag(before), "--experimental-acp");
        // a help that says neither: the current one
        assert_eq!(acp_flag(""), "--acp");
    }

    #[test]
    fn claude_starts_under_its_new_name_or_its_old_one() {
        let (bins, args, _) = spec("claude").unwrap();
        assert_eq!(bins, ["claude-agent-acp", "claude-code-acp"]);
        assert!(args.is_empty());
        assert!(IDS.iter().all(|id| spec(id).is_some_and(|(b, _, _)| !b.is_empty())));
    }
}

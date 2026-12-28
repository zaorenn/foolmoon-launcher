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
use tauri::{AppHandle, Emitter, Manager};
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
        "opencode" => Some((&["opencode"], vec!["acp"], "OpenCode")),
        "claude" => Some((&["claude-agent-acp", "claude-code-acp"], vec![], "Claude Code")),
        "gemini" => Some((&["gemini"], vec!["--acp"], "Gemini CLI")),
        "codex" => Some((&["codex-acp"], vec![], "Codex")),
        // the same program, signed in with ChatGPT, only to talk (see CHAT)
        CHAT => Some((&["codex-acp"], vec![], "ChatGPT")),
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

/// ChatGPT as a chat and nothing else: it has no tools here, may not touch files or run anything, and is not told what the user has
/// open or said to MoonAgent before.
pub const CHAT: &str = "chatgpt";

const IDS: [&str; 7] = [CHAT, "hermes", "openclaw", "opencode", "claude", "gemini", "codex"];

/// The installed agents.
pub fn installed() -> Vec<AgentInfo> {
    available().into_iter().filter(|a| a.installed && a.id != CHAT).collect()
}

static SEEN: Mutex<Option<(Instant, Vec<AgentInfo>)>> = Mutex::new(None);

/// What npm calls the program an agent is started by. Nothing else is ever installed from here.
fn package(id: &str) -> Option<&'static str> {
    Some(match id {
        "claude" => "@agentclientprotocol/claude-agent-acp",
        "gemini" => "@google/gemini-cli",
        "codex" => "@agentclientprotocol/codex-acp",
        "opencode" => "opencode-ai",
        "openclaw" => "openclaw",
        _ => return None,
    })
}

/// Installs an agent with npm, when the user presses for it. Blocking, for as long as the download takes.
pub fn install(id: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    use crate::tools::t;
    crate::veil::shut()?;
    let what = package(id).ok_or("unknown agent")?;
    if !on_path("npm") {
        return Err(t("Önce Node.js gerekiyor: nodejs.org adresinden kur, sonra yeniden dene.", "Node.js is needed first: install it from nodejs.org, then try again."));
    }
    let out = std::process::Command::new("cmd.exe")
        .args(["/C", "npm", "install", "--global", "--no-fund", "--no-audit", what])
        .current_dir(home())
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| e.to_string())?;
    *SEEN.guard() = None;
    if out.status.success() && available().iter().any(|a| a.id == id && a.installed) {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    crate::logs::write("foolmoon", &format!("install {id}: {}", err.trim()));
    let why = err.lines().map(str::trim).find(|l| !l.is_empty() && !l.contains("npm warn")).unwrap_or("npm").chars().take(160).collect::<String>();
    Err(t(&format!("Kurulamadı: {why}"), &format!("It could not be installed: {why}")))
}

/// Every agent FoolMoon knows, with whether it is on PATH. Looked up at most once a minute:
/// each lookup starts where.exe once per agent, and the launcher asks every time it opens.
pub fn available() -> Vec<AgentInfo> {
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

/// The empty folder ChatGPT is started in.
fn chat_dir() -> String {
    let d = crate::store::dir().join("chatgpt");
    let _ = std::fs::create_dir_all(&d);
    d.to_string_lossy().into_owned()
}

fn dir_for(agent: &str) -> String {
    if agent == CHAT { chat_dir() } else { home() }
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
    /// The conversation in FoolMoon that session belongs to.
    chat: Mutex<String>,
    /// What it said it can do.
    can: Mutex<Value>,
    /// How the user signs in to it from here, when it can.
    login: Mutex<Option<String>>,
    /// It has not been told yet who it is here.
    untold: AtomicBool,
    /// What it said in this turn.
    heard: Mutex<String>,
    /// Its calls of FoolMoon's own tools, which FoolMoon shows and asks about itself.
    ours: Mutex<Vec<String>>,
    perms: Mutex<Vec<Value>>,
    terms: Mutex<HashMap<String, Arc<Term>>>,
    term_seq: AtomicU64,
    /// The answers each open question of the agent offers, by its id, so an answer's kind is known.
    options: Mutex<HashMap<String, Vec<(String, String)>>>,
    /// What each open question of the agent was about, by its id: its kind, and every word of it.
    asked: Mutex<HashMap<String, (String, String)>>,
    /// What the user last allowed the agent; that very write or command, when it comes, is not asked about again.
    approved: Mutex<Option<(Instant, String)>>,
    /// What the user chose "always allow" for: files, or commands of one program ("edit", "run git").
    always: Mutex<Vec<String>>,
    /// While MoonAgent asks this agent something, its answer is collected here instead of being
    /// spoken in the notch as if it were MoonAgent's.
    capture: Mutex<Option<String>>,
    /// Its program ended: nothing it is asked is answered any more.
    gone: AtomicBool,
    child: Option<Child>,
}

impl Drop for Conn {
    /// The agent goes with its connection, and so does what it started (it runs under cmd.exe).
    fn drop(&mut self) {
        if let Some(child) = self.child.take() {
            std::thread::spawn(move || {
                if let Some(pid) = child.id() {
                    crate::engine::kill_tree(pid);
                }
                drop(child);
            });
        }
    }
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
        if self.gone.load(Ordering::SeqCst) {
            self.pending.guard().remove(&id);
            return Err("agent exited".into());
        }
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

/// In the error of an agent the user is not signed in to.
const NOT_IN: &str = "auth_required";

fn code_hint(e: &Value) -> String {
    match e.get("code").and_then(|c| c.as_i64()) {
        Some(-32000) => format!(" ({NOT_IN})"),
        _ => String::new(),
    }
}

pub struct Acp {
    app: AppHandle,
    conns: AMutex<HashMap<String, Arc<Conn>>>,
    /// Each agent's own turn at being started, and the word that calls it off.
    starts: Mutex<HashMap<String, Starting>>,
}
type Starting = (Arc<AMutex<()>>, Arc<tokio::sync::Notify>);

impl Acp {
    pub fn new(app: AppHandle) -> Self {
        Acp { app, conns: AMutex::new(HashMap::new()), starts: Mutex::new(HashMap::new()) }
    }

    fn status(&self, agent: &str, state: &str, detail: &str) {
        let _ = self.app.emit("acp-status", json!({"agent":crate::moon::order::shown_as(agent),"state":state,"detail":detail}));
    }

    /// Ends every agent that runs.
    pub async fn stop_all(&self) {
        self.starts.guard().values().for_each(|(_, off)| off.notify_waiters());
        self.conns.lock().await.clear();
    }

    /// The one that runs, if it still does.
    async fn running(&self, agent: &str) -> Option<Arc<Conn>> {
        self.conns.lock().await.get(agent).filter(|c| !c.gone.load(Ordering::SeqCst)).cloned()
    }

    async fn ensure(&self, agent: &str) -> Result<Arc<Conn>, String> {
        crate::veil::shut()?;
        if let Some(c) = self.running(agent).await {
            return Ok(c);
        }
        // starting may take minutes: only this agent's next question waits for it, and "stop" ends it
        let (turn, off) = self.starts.guard().entry(agent.to_string()).or_default().clone();
        let _turn = turn.lock().await;
        if let Some(c) = self.running(agent).await {
            return Ok(c);
        }
        let conn = tokio::select! {
            r = self.begin(agent) => r?,
            _ = off.notified() => return Err(crate::tools::t("Durduruldu.", "Stopped.")),
        };
        // (the new moon may have come up meanwhile)
        crate::veil::shut()?;
        self.conns.lock().await.insert(agent.to_string(), conn.clone());
        Ok(conn)
    }

    /// Starts an agent and shakes hands with it.
    async fn begin(&self, agent: &str) -> Result<Arc<Conn>, String> {
        let (bins, mut args, _) = spec(agent).ok_or("unknown agent")?;
        self.status(agent, "starting", "");
        let bin = tokio::task::spawn_blocking(move || found(bins)).await.ok().flatten().unwrap_or(bins[0]);
        if agent == "gemini" {
            args = vec![gemini_flag().await];
        }
        let mut cmd = Command::new("cmd.exe");
        // it may read; whatever it would write or run comes to the user as a question. Left alone it answers its own questions, and
        // the folder it works in is the user's own
        if agent == CHAT || agent == "codex" {
            cmd.env("INITIAL_AGENT_MODE", "read-only");
        }
        let mut child = cmd
            .arg("/C")
            .arg(bin)
            .args(&args)
            .current_dir(dir_for(agent))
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
            chat: Mutex::new(String::new()),
            can: Mutex::new(Value::Null),
            login: Mutex::new(None),
            untold: AtomicBool::new(true),
            heard: Mutex::new(String::new()),
            ours: Mutex::new(Vec::new()),
            perms: Mutex::new(Vec::new()),
            terms: Mutex::new(HashMap::new()),
            term_seq: AtomicU64::new(1),
            options: Mutex::new(HashMap::new()),
            asked: Mutex::new(HashMap::new()),
            approved: Mutex::new(None),
            always: Mutex::new(Vec::new()),
            capture: Mutex::new(None),
            gone: AtomicBool::new(false),
            child: Some(child),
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
        // (it does not hold the connection: one that nobody holds any more ends, and its program with it)
        let held = Arc::downgrade(&conn);
        let app = self.app.clone();
        let id = agent.to_string();
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(l)) = lines.next_line().await {
                let Some(reader) = held.upgrade() else { break };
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
                            reader.heard.guard().push_str(update["content"]["text"].as_str().unwrap_or(""));
                        }
                        if matches!(update["sessionUpdate"].as_str(), Some("tool_call" | "tool_call_update")) {
                            let id = update["toolCallId"].as_str().unwrap_or("").to_string();
                            let mut ours = reader.ours.guard();
                            if ours.contains(&id) {
                                continue;
                            }
                            if crate::moon::outside::is_ours(update["title"].as_str().unwrap_or("")) {
                                ours.push(id);
                                continue;
                            }
                        }
                        if update["sessionUpdate"] == "tool_call" {
                            crate::moon::order::acted();
                        }
                        if from_outside(&update) {
                            let mut words = String::new();
                            words_in(&update["content"], &mut words);
                            words_in(&update["rawOutput"], &mut words);
                            crate::guard::came(&words);
                        }
                        let _ = app.emit("acp-update", json!({"agent":crate::moon::order::shown_as(&reader.id),"update":update}));
                    }
                    _ => {}
                }
            }
            // one that ended by itself is not asked again: the next question starts a new one
            if let Some(c) = held.upgrade() {
                c.gone.store(true, Ordering::SeqCst);
                c.pending.guard().clear();
                if let Some(acp) = app.try_state::<Arc<Acp>>().map(|a| a.inner().clone()) {
                    let mut conns = acp.conns.lock().await;
                    if conns.get(&id).is_some_and(|x| Arc::ptr_eq(x, &c)) {
                        conns.remove(&id);
                    }
                }
            }
            // (asked for MoonAgent, its end is not the turn's: the next one is asked)
            if !crate::moon::order::stands_in(&id) {
                let _ = app.emit("acp-status", json!({"agent":id,"state":"exited","detail":""}));
            }
        });

        // an agent that never answers must not hold every other agent's start behind it
        let slow = || format!("{agent} did not start in time");
        let init = tokio::time::timeout(
            Duration::from_secs(90),
            conn.request(
                "initialize",
                json!({
                    "protocolVersion": 1,
                    "clientCapabilities": {"fs": {"readTextFile": agent != CHAT, "writeTextFile": agent != CHAT}, "terminal": agent != CHAT},
                    "clientInfo": {"name": "foolmoon", "title": "FoolMoon", "version": env!("CARGO_PKG_VERSION")}
                }),
            ),
        )
        .await
        .map_err(|_| slow())??;
        *conn.can.guard() = init["agentCapabilities"].clone();
        *conn.login.guard() = init["authMethods"].as_array().and_then(|l| l.iter().find(|m| m["id"] == "chat-gpt")).map(|_| "chat-gpt".to_string());
        match tokio::time::timeout(Duration::from_secs(90), open_session(&conn)).await.map_err(|_| slow())? {
            // signing in takes as long as the user does, and happens before the question is asked (see sign_in)
            Err(e) if e.contains(NOT_IN) && conn.login.guard().is_some() => {}
            r => r?,
        }
        let title = init["agentInfo"]["title"].as_str().or(init["agentInfo"]["name"].as_str()).unwrap_or(agent).to_string();
        self.status(agent, "ready", &title);
        Ok(conn)
    }

    /// One message from the user: how the turn ended, and what was said.
    pub async fn prompt(&self, agent: &str, text: &str) -> Result<(String, String), String> {
        let conn = match self.ensure(agent).await {
            Ok(c) => c,
            Err(e) => {
                self.conns.lock().await.remove(agent);
                return Err(e);
            }
        };
        // a new conversation in FoolMoon is a new one for the agent too
        let other = *conn.chat.guard() != crate::moon::outside::conversation();
        if other || conn.session.guard().is_none() {
            match open_session(&conn).await {
                Err(e) if e.contains(NOT_IN) => {
                    self.sign_in(&conn).await?;
                    open_session(&conn).await?;
                }
                r => r?,
            }
        }
        let sid = conn.session.guard().clone().ok_or("no session")?;
        let mut said = if agent == CHAT { text.to_string() } else { crate::moon::outside::message(text) };
        if conn.untold.swap(false, Ordering::Relaxed) {
            said = format!("<instructions from=\"FoolMoon, the program you run in\">\n{}\n</instructions>\n\n{said}", crate::moon::outside::preface(agent));
        }
        conn.heard.guard().clear();
        conn.ours.guard().clear();
        let r = {
            let asked = conn.request("session/prompt", json!({"sessionId": sid, "prompt": [{"type":"text","text":said}]}));
            tokio::pin!(asked);
            // stopped from outside (another request took its place): the agent is told, and still ends its turn itself
            let mut stopped = false;
            loop {
                tokio::select! {
                    r = &mut asked => break r,
                    _ = tokio::time::sleep(Duration::from_millis(150)), if !stopped => {
                        if crate::moon::cancelled() {
                            stopped = true;
                            self.cancel(agent).await;
                        }
                    }
                }
            }
        };
        if r.is_err() {
            self.conns.lock().await.remove(agent);
        }
        let end = r?.get("stopReason").and_then(|s| s.as_str()).unwrap_or("end_turn").to_string();
        let heard = std::mem::take(&mut *conn.heard.guard());
        Ok((end, heard.trim().to_string()))
    }

    /// The user signs in on the service's own page, in their own browser; FoolMoon sees no password. Waits for it, five minutes at
    /// most, and stops when the user does.
    async fn sign_in(&self, conn: &Arc<Conn>) -> Result<(), String> {
        let t = crate::tools::t;
        let Some(how) = conn.login.guard().clone() else { return Err(NOT_IN.to_string()) };
        self.status(&conn.id, "starting", &t("Tarayıcıda açılan sayfada ChatGPT hesabınla giriş yap.", "Sign in with your ChatGPT account on the page that opened in your browser."));
        let asked = conn.request("authenticate", json!({"methodId": how}));
        tokio::pin!(asked);
        let from = Instant::now();
        loop {
            tokio::select! {
                r = &mut asked => return r.map(|_| ()).map_err(|e| t(&format!("Giriş yapılamadı: {e}"), &format!("Could not sign in: {e}"))),
                _ = tokio::time::sleep(Duration::from_millis(200)) => {
                    if crate::moon::cancelled() || from.elapsed() > Duration::from_secs(300) {
                        // the page still open would sign in a program that no longer waits for it
                        self.conns.lock().await.remove(&conn.id);
                        return Err(t("Giriş tamamlanmadı.", "Signing in was not finished."));
                    }
                }
            }
        }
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
        if conn.session.guard().is_none() {
            self.sign_in(&conn).await?;
            open_session(&conn).await?;
        }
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
        let start = self.starts.guard().get(agent).cloned();
        if let Some((_, off)) = start {
            off.notify_waiters();
        }
        let Some(conn) = self.conns.lock().await.get(agent).cloned() else { return };
        let pending: Vec<Value> = std::mem::take(&mut *conn.perms.guard());
        for id in pending {
            let _ = self.app.emit("acp-permission-done", json!({"agent": agent, "id": id}));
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
        let (what, words) = conn.asked.guard().remove(&id.to_string()).unwrap_or_default();
        if kind == "allow_always" {
            conn.always.guard().push(what);
        }
        if kind.starts_with("allow") {
            *conn.approved.guard() = Some((Instant::now(), words));
        }
        let outcome = match option {
            Some(o) => json!({"outcome":{"outcome":"selected","optionId":o}}),
            None => json!({"outcome":{"outcome":"cancelled"}}),
        };
        conn.reply(id, Ok(outcome)).await;
    }
}

/// Opens a conversation with the agent: with FoolMoon's tools, and with who it is here where it takes that as its instructions.
async fn open_session(conn: &Arc<Conn>) -> Result<(), String> {
    let mut p = json!({"cwd": dir_for(&conn.id), "mcpServers": if conn.id == CHAT { json!([]) } else { crate::moon::outside::servers() }});
    let chat = crate::moon::outside::conversation();
    let told = takes_instructions(&conn.can.guard());
    if told {
        p["systemPrompt"] = json!({"mode": "append", "content": [{"type": "text", "text": crate::moon::outside::preface(&conn.id)}]});
    }
    let s = conn.request("session/new", p).await?;
    let sid = s.get("sessionId").and_then(|v| v.as_str()).ok_or("no sessionId")?.to_string();
    *conn.session.guard() = Some(sid);
    *conn.chat.guard() = chat;
    conn.untold.store(!told, Ordering::Relaxed);
    Ok(())
}

fn takes_instructions(can: &Value) -> bool {
    can["sessionCapabilities"]["systemPrompt"].is_object()
}

/// Text as it is compared: without the marks a command line or JSON adds.
fn squeezed(t: &str) -> String {
    t.chars().filter(|c| !c.is_whitespace() && !matches!(c, '"' | '\'' | '\\' | '/')).flat_map(char::to_lowercase).collect()
}
/// Every piece of text in what an agent asked about.
fn words_in(v: &Value, out: &mut String) {
    match v {
        Value::String(s) => out.push_str(s),
        Value::Array(a) => a.iter().for_each(|x| words_in(x, out)),
        Value::Object(o) => o.values().for_each(|x| words_in(x, out)),
        _ => {}
    }
}
/// The program a command line runs, for "always allow": "git status" is git. A line that runs several,
/// or runs an interpreter/downloader/script host that can execute arbitrary code, is none.
fn program_of(line: &str) -> Option<String> {
    if line.contains(['&', '|', ';', '>', '<', '`', '$', '\n', '(']) {
        return None;
    }
    let first = line.split_whitespace().next()?.trim_matches(['"', '\'']);
    let name = std::path::Path::new(first).file_stem()?.to_string_lossy().to_lowercase();
    (!matches!(
        name.as_str(),
        "cmd" | "powershell" | "pwsh" | "bash" | "sh" | "wsl" | "env"
            | "python" | "python3" | "py" | "node" | "deno" | "bun" | "ruby" | "perl" | "php" | "lua"
            | "rundll32" | "regsvr32" | "mshta" | "cscript" | "wscript"
            | "certutil" | "bitsadmin" | "curl" | "wget" | "ssh" | "scp" | "sftp"
            | "msiexec" | "schtasks" | "reg"
    )).then(|| format!("run {name}"))
}

/// Only the specific command or path that an approval prompt asked about, never file contents.
fn approved_scope(call: &Value) -> String {
    let raw = &call["rawInput"];
    match call["kind"].as_str().unwrap_or("") {
        "execute" => {
            if let Some(cmd) = raw["command"].as_str() {
                let mut parts = vec![cmd.to_string()];
                if let Some(args) = raw["args"].as_array() {
                    parts.extend(args.iter().filter_map(|a| a.as_str().map(String::from)));
                }
                return candidate_of(&parts);
            }
            if let Some(script) = raw["script"].as_str() {
                return squeezed(script);
            }
            String::new()
        }
        "edit" | "delete" | "move" => {
            let mut paths = Vec::new();
            if let Some(p) = raw["path"].as_str().filter(|p| !p.trim().is_empty()) {
                paths.push(squeezed(p));
            }
            for c in call["content"].as_array().into_iter().flatten() {
                if let Some(p) = c["path"].as_str().filter(|p| !p.trim().is_empty()) {
                    paths.push(squeezed(p));
                }
            }
            for l in call["locations"].as_array().into_iter().flatten() {
                if let Some(p) = l["path"].as_str().filter(|p| !p.trim().is_empty()) {
                    paths.push(squeezed(p));
                }
            }
            paths.sort();
            paths.dedup();
            paths.join("\n")
        }
        _ => String::new(),
    }
}

fn is_shell_prefix(p: &str) -> bool {
    let stem = std::path::Path::new(p).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
    matches!(stem.as_str(), "cmd" | "powershell" | "pwsh" | "bash" | "sh")
        || matches!(p.to_lowercase().as_str(), "-lc" | "-c" | "/c" | "/d" | "/s" | "/d /s /c" | "-command" | "-noprofile" | "-noninteractive")
}

/// Normalizes a command after stripping a leading shell wrapper (e.g. `bash -lc`).
fn candidate_of(parts: &[String]) -> String {
    let mut it = parts.iter().map(|s| s.as_str()).filter(|s| !s.trim().is_empty()).peekable();
    if let Some(first) = it.peek() {
        let stem = std::path::Path::new(first).file_stem().map(|s| s.to_string_lossy().to_lowercase()).unwrap_or_default();
        if matches!(stem.as_str(), "cmd" | "powershell" | "pwsh" | "bash" | "sh") {
            it.next();
            while it.peek().is_some_and(|p| is_shell_prefix(p)) {
                it.next();
            }
        }
    }
    let joined: String = it.collect::<Vec<_>>().join(" ");
    squeezed(&joined)
}

fn is_sensitive_read(path: &std::path::Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    matches!(
        name.as_str(),
        ".env" | ".npmrc" | ".pypirc" | ".netrc" | "id_rsa" | "id_ed25519" | "id_ecdsa" | "credentials.json" | "auth.json"
    ) || name.starts_with(".env.")
}
fn kind_of(call: &Value) -> String {
    match call["kind"].as_str().unwrap_or("") {
        k @ ("edit" | "delete" | "move") => k.to_string(),
        "execute" => call["rawInput"]["command"].as_str().and_then(program_of).unwrap_or_default(),
        _ => String::new(),
    }
}

/// Has the user agreed to what the agent is about to do? A yes to the agent's own question counts once and only for what the question was
/// about: `parts` must all stand in it. Otherwise FoolMoon asks.
async fn host_ok(c: &Arc<Conn>, what: String, input: Value, sensitive: bool, kind: Option<String>, parts: &[String]) -> bool {
    if !sensitive {
        if kind.is_some_and(|k| c.always.guard().contains(&k)) && !crate::guard::suspect() {
            return true;
        }
        let mut yes = c.approved.guard();
        if yes.as_ref().is_some_and(|(t, words)| t.elapsed() < Duration::from_secs(120) && covers(words, parts)) {
            *yes = None;
            return true;
        }
    }
    let call = format!("{}-host-{}", c.id, c.term_seq.fetch_add(1, Ordering::Relaxed));
    tokio::task::spawn_blocking(move || crate::moon::ask_permission(&call, &what, "execute", &input)).await.unwrap_or(false)
}

/// Only an exact normalized command or approved path matches: unrelated or shortened commands do not.
fn covers(words: &str, parts: &[String]) -> bool {
    let want = candidate_of(parts);
    !want.is_empty() && words.split('\n').any(|w| !w.is_empty() && w == want)
}

async fn handle_request(app: &AppHandle, c: &Arc<Conn>, method: &str, id: Value, p: Value) {
    let s = |k: &str| p.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    // only a chat: whatever it would do on this PC is refused, without asking the user
    if c.id == CHAT {
        let no = p["options"].as_array().and_then(|a| a.iter().find(|o| o["kind"].as_str().is_some_and(|k| k.starts_with("reject"))));
        return match (method, no) {
            ("session/request_permission", Some(o)) => c.reply(id, Ok(json!({"outcome":{"outcome":"selected","optionId":o["optionId"]}}))).await,
            ("session/request_permission", None) => c.reply(id, Ok(json!({"outcome":{"outcome":"cancelled"}}))).await,
            _ => c.reply(id, Err((-32601, "not in this chat".into()))).await,
        };
    }
    match method {
        "session/request_permission" => {
            // one of FoolMoon's own tools: it asks by itself, when it has to
            let call = &p["toolCall"];
            if crate::moon::outside::is_ours(call["title"].as_str().unwrap_or("")) || call["toolCallId"].as_str().is_some_and(|i| c.ours.guard().iter().any(|o| o == i)) {
                let once = p["options"].as_array().and_then(|a| a.iter().find(|o| o["kind"] == "allow_once"));
                if let Some(o) = once {
                    return c.reply(id, Ok(json!({"outcome":{"outcome":"selected","optionId":o["optionId"]}}))).await;
                }
            }
            c.perms.guard().push(id.clone());
            let offered = p["options"].as_array().map(|a| a.iter().map(|o| (o["optionId"].as_str().unwrap_or("").to_string(), o["kind"].as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
            c.options.guard().insert(id.to_string(), offered);
            let scope = approved_scope(call);
            c.asked.guard().insert(id.to_string(), (kind_of(call), scope));
            // the title is the agent's own word for it; the card also has what would really be done
            let mut call = call.clone();
            if let Some(d) = whole_of(&call) {
                call["detail"] = json!(d);
            }
            let _ = app.emit("acp-permission", json!({"agent":c.id,"id":id,"toolCall":call,"options":p["options"]}));
        }
        "fs/read_text_file" => {
            let path = s("path");
            let fp = std::path::Path::new(&path);
            if crate::tools::runs_on_its_own(fp) || is_sensitive_read(fp) {
                let tr = crate::tools::tr();
                let who = crate::tools::agent_name(&c.id);
                let what = if tr { format!("{who} bu dosyayı okumak istiyor") } else { format!("{who} wants to read this file") };
                if !host_ok(c, what, json!({"path": path}), true, None, &[]).await {
                    return c.reply(id, Err((-32000, "The user denied permission".into()))).await;
                }
            }
            if tokio::fs::metadata(&path).await.is_ok_and(|m| m.len() > 20 << 20) {
                return c.reply(id, Err((-32002, "file too large (over 20 MB)".into()))).await;
            }
            let r = tokio::fs::read_to_string(&path).await.map(|text| {
                crate::guard::came(&text);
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
            if !host_ok(c, what, preview, sensitive, Some("edit".into()), std::slice::from_ref(&path)).await {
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
            let parts: Vec<String> = std::iter::once(s("command")).chain(args.iter().cloned()).collect();
            if !host_ok(c, what, json!({"script": line}), false, program_of(&line), &parts).await {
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
                    let limit = p.get("outputByteLimit").and_then(|v| v.as_u64()).unwrap_or(1 << 20) as usize;
                    let cap = limit.max(64 << 10).saturating_mul(2).min(4 << 20);
                    let out = Arc::new(Mutex::new(String::new()));
                    for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>), child.stderr.take().map(|p| Box::new(p) as Box<dyn tokio::io::AsyncRead + Unpin + Send>)].into_iter().flatten() {
                        let out = out.clone();
                        tokio::spawn(async move {
                            let mut pipe = pipe;
                            let mut buf = [0u8; 4096];
                            while let Ok(n) = pipe.read(&mut buf).await {
                                if n == 0 { break; }
                                let chunk = String::from_utf8_lossy(&buf[..n]);
                                let mut g = out.guard();
                                g.push_str(&chunk);
                                if g.len() > cap {
                                    let mut drop = g.len() - cap;
                                    while !g.is_char_boundary(drop) { drop += 1; }
                                    g.drain(..drop);
                                }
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

/// The whole of what a question is about: the command or the file with what goes in, and where.
fn whole_of(call: &Value) -> Option<String> {
    if let Some(d) = crate::moon::permission_detail(&call["rawInput"]) {
        return Some(d);
    }
    let raw = &call["rawInput"];
    if let Some(c) = raw["command"].as_str() {
        return Some(c.to_string());
    }
    let mut out = String::new();
    for c in call["content"].as_array().into_iter().flatten() {
        if c["type"] == "diff" {
            let side = |k: &str, m: &str| c[k].as_str().unwrap_or("").lines().map(|l| format!("{m} {l}\n")).collect::<String>();
            out.push_str(&format!("{}\n\n{}{}\n", c["path"].as_str().unwrap_or(""), side("oldText", "-"), side("newText", "+")));
        }
    }
    if out.is_empty() && raw.as_object().is_some_and(|o| !o.is_empty()) {
        out = serde_json::to_string_pretty(raw).unwrap_or_default();
    }
    (!out.trim().is_empty()).then_some(out)
}

/// A step of an agent's that brought in what somebody else wrote: a page, a search of the web, a file.
fn from_outside(update: &Value) -> bool {
    matches!(update["kind"].as_str(), Some("fetch" | "read"))
        || ["title", "rawInput", "locations"].iter().any(|k| {
            let mut w = String::new();
            words_in(&update[*k], &mut w);
            let w = w.to_lowercase();
            w.contains("http://") || w.contains("https://") || w.contains("web search") || w.contains("websearch") || w.contains("web_search")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_yes_counts_for_what_was_asked_and_nothing_else() {
        let call = json!({"kind": "execute", "title": "Run tests", "rawInput": {"command": "npm test -- --run", "cwd": "C:\\x"}});
        let w = approved_scope(&call);
        let p = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert!(covers(&w, &p(&["bash", "-lc", "npm test -- --run"])));
        assert!(covers(&w, &p(&["npm", "test", "--", "--run"])));
        assert!(!covers(&w, &p(&["npm", "test"])));
        assert!(!covers(&w, &p(&["bash", "-lc", "rm -rf /"])));
        assert!(!covers(&w, &p(&["bash", "-lc"])));
        let edit_call = json!({"kind": "edit", "rawInput": {"path": "notes.txt", "content": "rm -rf /"}});
        let ew = approved_scope(&edit_call);
        assert!(covers(&ew, &p(&["notes.txt"])));
        assert!(!covers(&ew, &p(&["rm", "-rf", "/"])));
        assert_eq!(kind_of(&call), "run npm");
        assert_eq!(program_of("git status && del x"), None);
        assert_eq!(program_of("powershell -c x"), None);
        assert_eq!(program_of("python app.py"), None);
        assert_eq!(program_of("node x.js"), None);
        assert_eq!(program_of("curl https://example.com"), None);
        assert_eq!(program_of("rundll32 a,b"), None);
        assert_eq!(whole_of(&call).unwrap(), "npm test -- --run");
        let edit = json!({"content": [{"type": "diff", "path": "a.txt", "oldText": "x", "newText": "y"}]});
        assert_eq!(whole_of(&edit).unwrap().trim(), "a.txt\n\n- x\n+ y");
        assert!(from_outside(&json!({"kind": "fetch"})) && from_outside(&json!({"title": "Fetch https://x.y"})) && !from_outside(&json!({"kind": "edit", "title": "a.txt"})));
    }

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

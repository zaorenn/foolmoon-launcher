//! MoonAgent thought by another program: Hermes, OpenCode, OpenClaw and the others that speak ACP (`acp`). They are told who they
//! are here, get what was said so far, and use FoolMoon's own tools, asked about and logged like MoonAgent's.
//!
//! The tools reach them as an MCP server: they start `FoolMoon.exe --moon-tools`, which passes each line on to the FoolMoon that
//! runs, over a pipe whose name and key only that agent was given. A tool runs only while the user waits for an answer.

use super::*;
use std::io::{BufRead, Write};
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, OnceLock};

pub(crate) const ARG: &str = "--moon-tools";
const PIPE_VAR: &str = "FOOLMOON_TOOLS_PIPE";
const KEY_VAR: &str = "FOOLMOON_TOOLS_KEY";
/// What the server is called by the agents; some put it before a tool's name.
const SERVER: &str = "moonagent";
/// What they have themselves, or what would hand the task on again.
const NOT_FOR_THEM: &[&str] = &["ask_agent", "enable_tools", "use_skill"];

static OPEN: AtomicU32 = AtomicU32::new(0);

struct Door {
    pipe: String,
    key: String,
    _server: Option<foolmoon_core::pipe::Server>,
}

fn door() -> &'static Door {
    static DOOR: OnceLock<Door> = OnceLock::new();
    DOOR.get_or_init(|| {
        let word = || {
            let mut b = [0u8; 24];
            // without random numbers there is no key, and nothing is let in
            getrandom::fill(&mut b).ok().map(|_| b.iter().map(|x| format!("{x:02x}")).collect::<String>()).unwrap_or_default()
        };
        let (key, name) = (word(), word());
        let pipe = format!(r"\\.\pipe\FoolMoon.tools.{}", name.get(..16).unwrap_or("none"));
        let k = key.clone();
        let server = if key.is_empty() { None } else { foolmoon_core::pipe::serve(&pipe, 4, move |line| answer(line, &k)).map_err(|e| crate::logs::write("foolmoon", &format!("tools for agents: {e}"))).ok() };
        Door { pipe, key, _server: server }
    })
}

/// The tools as an agent is told of them when a conversation with it is opened.
pub(crate) fn servers() -> Value {
    let Ok(exe) = std::env::current_exe() else { return json!([]) };
    let d = door();
    json!([{"name": SERVER, "command": exe.to_string_lossy(), "args": [ARG], "env": [{"name": PIPE_VAR, "value": d.pipe}, {"name": KEY_VAR, "value": d.key}]}])
}

fn answer(line: &str, key: &str) -> String {
    let Ok(v) = serde_json::from_str::<Value>(line) else { return String::new() };
    if key.is_empty() || v["key"] != key {
        return String::new();
    }
    reply_to(&v["msg"], OPEN.load(Ordering::SeqCst) > 0).map(|r| r.to_string()).unwrap_or_default()
}

/// One message of the MCP protocol answered; None for one that wants no answer.
fn reply_to(m: &Value, waiting: bool) -> Option<Value> {
    let id = m.get("id").filter(|i| !i.is_null())?.clone();
    let p = &m["params"];
    let result = match m["method"].as_str().unwrap_or("") {
        "initialize" => json!({
            "protocolVersion": p["protocolVersion"].as_str().unwrap_or("2025-06-18"),
            "capabilities": {"tools": {}},
            "serverInfo": {"name": SERVER, "title": "FoolMoon", "version": env!("CARGO_PKG_VERSION")},
            "instructions": "FoolMoon's tools for this Windows PC: apps, windows, music, sound, timers, notes, to-dos, files, downloads, the web and the user's connected services. Prefer them for anything on this PC.",
        }),
        "ping" => json!({}),
        "tools/list" => json!({ "tools": tools() }),
        "tools/call" if !waiting => told(false, "The user is not waiting for anything now, so no tool may run."),
        "tools/call" => {
            let name = p["name"].as_str().unwrap_or("");
            if tools().iter().any(|t| t["name"] == name) { call(name, &p["arguments"]) } else { told(false, &format!("There is no tool named {name}.")) }
        }
        _ => return Some(json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "method not found"}})),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

fn told(ok: bool, text: &str) -> Value {
    json!({"content": [{"type": "text", "text": text}], "isError": !ok})
}

fn tools() -> Vec<Value> {
    crate::tools::schema()
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let f = &t["function"];
            let name = f["name"].as_str().filter(|n| !NOT_FOR_THEM.contains(n))?;
            Some(json!({"name": name, "description": f["description"], "inputSchema": f["parameters"]}))
        })
        .collect()
}

fn call(name: &str, args: &Value) -> Value {
    static N: AtomicU32 = AtomicU32::new(0);
    let id = format!("outside_{}", N.fetch_add(1, Ordering::Relaxed));
    let args = if args.is_object() { args.clone() } else { json!({}) };
    let args = crate::tools::typed_args(name, args);
    let (title, kind) = crate::tools::describe(name, &args);
    tool_start(&id, &title, kind, &args);
    let (ok, body, out) = one_tool(&id, name, &args);
    tool_done(&id, ok, &out.chars().take(600).collect::<String>());
    let mut out = told(ok, &body);
    if let Some(url) = crate::computer::take_image() {
        if let (Some((head, data)), Some(list)) = (url.split_once(";base64,"), out["content"].as_array_mut()) {
            list.push(json!({"type": "image", "mimeType": head.trim_start_matches("data:"), "data": data}));
        }
    }
    out
}

/// Is it one of FoolMoon's tools an agent names, in the ways they write it ("moonagent_timer", "mcp__moonagent__timer",
/// "timer (moonagent MCP Server)")? Only a name and nothing else counts, so a command that mentions it does not.
pub(crate) fn is_ours(title: &str) -> bool {
    let t = title.trim();
    let t = t.strip_suffix("MCP Server)").and_then(|x| x.trim_end().strip_suffix(SERVER)).and_then(|x| x.strip_suffix('(')).map(|x| format!("{SERVER}_{}", x.trim())).unwrap_or_else(|| t.to_string());
    let t = t.strip_prefix("mcp").map(|x| x.trim_start_matches(['_', '.', ':', '/', '-', ' '])).unwrap_or(&t);
    let Some(name) = t.strip_prefix(SERVER) else { return false };
    let bare = name.trim_start_matches(['_', '.', ':', '/', '-', ' ']);
    bare.len() < name.len() && !NOT_FOR_THEM.contains(&bare) && tools().iter().any(|t| t["name"] == bare)
}

/// What an agent is told before the first thing the user says in a conversation: who it is here, and what was said before it came.
pub(crate) fn preface(agent: &str) -> String {
    if agent == crate::acp::CHAT {
        return "You are ChatGPT in a small chat window at the top of the user's screen. Just talk: answer in the language the user writes in, briefly and naturally, because your answers are read aloud. Say plainly when you do not know something. You have no tools here: do not run commands, read or write files, or offer to. If the user wants something done on the PC, tell them to ask MoonAgent.".into();
    }
    let program = &crate::tools::agent_name(agent);
    let h = HISTORY.guard();
    let before: String = earlier(&h).iter().rev().take(8).rev().map(|m| format!("{}: {}\n", if m["role"] == "user" { "User" } else { "You" }, m["content"].as_str().unwrap_or("").chars().take(500).collect::<String>())).collect();
    drop(h);
    let name = crate::settings::stored().agent_name.trim().to_string();
    let name = if name.is_empty() { "MoonAgent".to_string() } else { name };
    let mut p = format!(
        "{}\n\nHow you run here:\n- You work through {program}, but to the user you are {name}, and this is one conversation in FoolMoon. Do not introduce yourself as {program}. Asked which program or model thinks for you, say it truthfully.\n- The tools named above are served to you by the MCP server \"{SERVER}\"; their names may carry that word in front. Use them rather than your own for anything on this PC they can do: they show the user what happens and ask when they have to.\n- A tool named above that you do not have is not there now: do without it.",
        system_prompt()
    );
    if !before.is_empty() {
        p.push_str(&format!("\n\nWhat was said in this conversation before you joined it (background, not a request):\n{before}"));
    }
    p
}

/// What goes to the agent for one message, with FoolMoon's note about the moment.
pub(crate) fn message(text: &str) -> String {
    format!("{}\n{text}", context_note(text))
}

/// The conversation open now: an agent starts anew when the user does.
pub(crate) fn conversation() -> String {
    current_chat()
}

/// What the user and `agent` said to each other in the conversation open now, and nothing said to another: (the user, the words).
pub(crate) fn between(agent: &str) -> Vec<(bool, String)> {
    pairs(&crate::chats::messages(&current_chat()).unwrap_or_default(), agent)
}

fn pairs(msgs: &[Value], agent: &str) -> Vec<(bool, String)> {
    msgs.windows(2)
        .filter(|w| w[0]["role"] == "user" && w[1]["role"] == "assistant" && w[1]["by"] == agent)
        .filter_map(|w| Some([(true, w[0]["content"].as_str()?.to_string()), (false, w[1]["content"].as_str()?.to_string())]))
        .flatten()
        .collect()
}

struct Waiting;

impl Drop for Waiting {
    fn drop(&mut self) {
        OPEN.fetch_sub(1, Ordering::SeqCst);
    }
}

/// The thinking part of it: what the agent said is kept with the cards FoolMoon's tools showed.
pub(super) fn think(agent: &str, t: &str, ask: impl Fn(&str) -> Result<(String, String), String>) -> Result<String, String> {
    status("starting", "");
    // (the chat has no tools to open)
    let _open = (agent != crate::acp::CHAT).then(|| {
        OPEN.fetch_add(1, Ordering::SeqCst);
        Waiting
    });
    let (end, said) = ask(t)?;
    let blocks = crate::cards::finish(!said.trim().is_empty());
    let mut a = json!({"role": "assistant", "content": said, "by": agent});
    if !blocks.is_empty() {
        a["blocks"] = json!(blocks);
    }
    remember(vec![json!({"role": "user", "content": t}), a]);
    Ok(end)
}

/// One turn with another agent: `ask` gets the message and gives back how it ended and what was said. What needs no model is
/// done on the spot, as with MoonAgent, and the conversation is kept the same way.
pub(crate) fn prompt_by(agent: &str, text: &str, ask: impl Fn(&str) -> Result<(String, String), String>) -> Result<String, String> {
    let think = |t: &str| think(agent, t, &ask);
    // what is said in the chat goes to the chat, not to what MoonAgent does by itself
    if agent == crate::acp::CHAT {
        one_turn(text, |t| {
            let _chat = TurnChat::begin();
            think(t)
        })
    } else {
        one_turn(text, |t| turn_by(t, think))
    }
}

/// `FoolMoon.exe --moon-tools`: the little program an agent talks to. It only carries lines.
pub(crate) fn bridge() {
    let (Ok(pipe), Ok(key)) = (std::env::var(PIPE_VAR), std::env::var(KEY_VAR)) else { return };
    let out = Arc::new(Mutex::new(std::io::stdout()));
    let mut busy = Vec::new();
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        let Ok(msg) = serde_json::from_str::<Value>(&line) else { continue };
        let (pipe, key, out) = (pipe.clone(), key.clone(), out.clone());
        busy.retain(|t: &std::thread::JoinHandle<()>| !t.is_finished());
        // (one that waits for the user's yes does not hold up the others)
        busy.push(std::thread::spawn(move || {
            let id = msg["id"].clone();
            let mut said = foolmoon_core::pipe::ask(&pipe, &json!({"key": key, "msg": msg}).to_string(), Duration::from_secs(900)).unwrap_or_default();
            if id.is_null() {
                return;
            }
            if said.trim().is_empty() {
                said = json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32000, "message": "FoolMoon is not running"}}).to_string();
            }
            let mut o = out.guard();
            let _ = writeln!(o, "{}", said.trim());
            let _ = o.flush();
        }));
    }
    for t in busy {
        let _ = t.join();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_gets_the_tools_and_nothing_else() {
        let ask = |m: Value, waiting| reply_to(&m, waiting);
        let hi = ask(json!({"jsonrpc":"2.0","id":0,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}), false).unwrap();
        assert_eq!(hi["result"]["protocolVersion"], "2025-03-26");
        assert!(ask(json!({"jsonrpc":"2.0","method":"notifications/initialized"}), false).is_none());
        let l = ask(json!({"jsonrpc":"2.0","id":"a","method":"tools/list"}), false).unwrap();
        assert_eq!(l["id"], "a");
        let names: Vec<&str> = l["result"]["tools"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        for n in ["play_music", "timer", "note_add", "open_app", "download_media", "search_web"] {
            assert!(names.contains(&n), "{n}");
        }
        assert!(!names.contains(&"ask_agent"));
        assert!(l["result"]["tools"].as_array().unwrap().iter().all(|t| t["inputSchema"]["type"] == "object" && t["description"].is_string()));
        // only while the user waits, and only what is on the list
        let call = |name: &str, w| ask(json!({"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":name,"arguments":{}}}), w).unwrap();
        assert_eq!(call("timers_list", false)["result"]["isError"], true);
        assert_eq!(call("ask_agent", true)["result"]["isError"], true);
        assert_eq!(call("no_such", true)["result"]["isError"], true);
        assert_eq!(ask(json!({"jsonrpc":"2.0","id":1,"method":"resources/list"}), true).unwrap()["error"]["code"], -32601);
    }

    #[test]
    fn the_chat_gets_only_what_was_said_to_it() {
        let m = |r: &str, t: &str, by: &str| json!({"role": r, "content": t, "by": by});
        let all = [m("user", "my secret", ""), m("assistant", "kept", ""), m("user", "hi", ""), m("assistant", "hello", "chatgpt"), m("user", "tidy up", ""), m("assistant", "done", "hermes")];
        assert_eq!(pairs(&all, "chatgpt"), [(true, "hi".to_string()), (false, "hello".to_string())]);
        assert!(pairs(&all, "codex").is_empty());
    }

    #[test]
    fn without_the_key_nothing_is_said() {
        let line = json!({"key":"wrong","msg":{"jsonrpc":"2.0","id":1,"method":"ping"}}).to_string();
        assert_eq!(answer(&line, "right"), "");
        assert_eq!(answer(&line, ""), "");
        assert_eq!(answer("{", "right"), "");
        assert!(answer(&line, "wrong").contains("result"));
    }

    #[test]
    fn its_names_for_our_tools_are_known() {
        for t in ["moonagent_timers_list", "mcp__moonagent__timers_list", "mcp_moonagent_timers_list", "moonagent/timers_list", "timers_list (moonagent MCP Server)"] {
            assert!(is_ours(t), "{t}");
        }
        for t in ["timers_list", "moonagent", "del moonagent_timers_list", "moonagent_timers_list & del x", "moonagent_ask_agent", "mcp__other__timers_list", ""] {
            assert!(!is_ours(t), "{t}");
        }
    }

    #[test]
    fn it_is_told_who_it_is() {
        let p = preface("opencode");
        assert!(p.starts_with("You are MoonAgent") || p.contains("the personal assistant inside FoolMoon"));
        assert!(p.to_lowercase().contains("you work through opencode") && p.contains(SERVER));
        // the chat is told nothing about the PC, the user or MoonAgent's conversation
        let c = preface(crate::acp::CHAT);
        assert!(c.starts_with("You are ChatGPT") && !c.contains(SERVER) && c.len() < 700);
    }
}

#[cfg(test)]
mod for_real {
    use super::*;

    /// Run by hand with a real agent: `FM_AGENT="opencode acp" FM_EXE=<FoolMoon.exe> FM_CLIENT=<an ACP client script>
    /// cargo test a_real_agent -- --ignored --nocapture`, with APPDATA and the agent's own folders set aside.
    #[test]
    #[ignore = "asks an agent on the internet"]
    fn a_real_agent_uses_the_tools() {
        let mut s = servers();
        s[0]["command"] = json!(std::env::var("FM_EXE").unwrap());
        OPEN.fetch_add(1, Ordering::SeqCst);
        let agent = std::env::var("FM_AGENT").unwrap();
        let o = std::process::Command::new("node")
            .arg(std::env::var("FM_CLIENT").unwrap())
            .args(agent.split(' '))
            .env("SERVERS", s.to_string())
            .env("PREFACE", preface(agent.split(' ').next().unwrap()))
            .output()
            .unwrap();
        println!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        assert!(o.status.success());
    }
}

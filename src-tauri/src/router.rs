//! OpenRouter connected with one press: the user agrees on OpenRouter's own page, in their own browser, and a key made for FoolMoon comes
//! back. It is kept and used like one pasted by hand (`servers`); the user can end it on OpenRouter's page at any time.

use crate::cloud_way::{Came, Door};
use crate::servers::{self, Server};
use crate::tools::{enc, t};
use serde::Serialize;
use serde_json::{json, Value};
use std::time::Duration;
use tauri::{AppHandle, Manager};

const SITE: &str = "https://openrouter.ai";
const BASE: &str = "https://openrouter.ai/api/v1";

/// Added, with the models it offers: the page picks one when none was chosen before.
#[derive(Serialize)]
pub struct Joined {
    server: Server,
    models: Vec<String>,
}
/// How the connection stands. Dollars; `left` only where the key has a limit.
#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Stand {
    id: String,
    model: String,
    month: Option<f64>,
    left: Option<f64>,
    /// Why it does not work now.
    problem: String,
}

fn page(door: &Door) -> String {
    // (OpenRouter's word for this PC is "localhost", on any port)
    let back = format!("http://localhost:{}{}", door.port(), door.path());
    format!("{SITE}/auth?callback_url={}&code_challenge={}&code_challenge_method=S256&key_label=FoolMoon", enc(&back), door.challenge())
}

/// The key for the code the browser brought.
fn exchange(base: &str, code: &str, secret: &str) -> Result<String, String> {
    let mut r = servers::agent_for(base, Duration::from_secs(20))
        .post(&format!("{base}/auth/keys"))
        .send_json(json!({"code": code, "code_verifier": secret, "code_challenge_method": "S256"}))
        .map_err(|e| t(&format!("OpenRouter'a ulaşılamadı: {e}"), &format!("Could not reach OpenRouter: {e}")))?;
    let v: Value = r.body_mut().read_json().unwrap_or(Value::Null);
    match v["key"].as_str().filter(|k| !k.is_empty()) {
        Some(k) => Ok(k.to_string()),
        None => {
            let why = v["error"]["message"].as_str().map(String::from).unwrap_or_else(|| format!("HTTP {}", r.status().as_u16()));
            Err(t(&format!("OpenRouter bağlanamadı: {why}"), &format!("OpenRouter could not be connected: {why}")))
        }
    }
}

fn mine() -> Option<Server> {
    servers::all().into_iter().find(|s| s.base == BASE)
}

/// Opens the browser and waits for it to come back. `null`: the wait was given up.
#[tauri::command]
pub async fn router_connect(app: AppHandle) -> Result<Option<Joined>, String> {
    if !crate::luna::has() {
        return Err(t("OpenRouter tek tık bağlantı Luna'da.", "One-click OpenRouter connection comes with Luna."));
    }
    let r = tauri::async_runtime::spawn_blocking(|| {
        crate::veil::shut()?;
        let door = Door::open().map_err(|e| e.to_string())?;
        crate::shell::open_web(&page(&door))?;
        let code = match door.wait(crate::tools::tr()) {
            Came::Code(c) => c,
            Came::No(why) => return Err(t(&format!("OpenRouter izin vermedi: {why}"), &format!("OpenRouter did not allow it: {why}"))),
            Came::GivenUp => return Ok(None),
            Came::TooLate => return Err(t("Tarayıcıdan yanıt gelmedi. Yeniden dene.", "Nothing came back from the browser. Try again.")),
        };
        let key = exchange(BASE, &code, &door.secret)?;
        let was = mine().unwrap_or_else(|| Server { name: "OpenRouter".into(), base: BASE.into(), ..Default::default() });
        let server = servers::save(was, Some(key.clone()))?;
        Ok(Some(Joined { server, models: servers::probe(BASE, Some(&key)).models }))
    })
    .await
    .map_err(|e| e.to_string())?;
    if !matches!(r, Ok(None)) {
        if let Some(w) = app.get_webview_window("settings") {
            let _ = w.set_focus();
        }
    }
    r
}

/// Stops waiting for the browser, whichever account it was opened for.
#[tauri::command]
pub fn account_stop() {
    crate::cloud_way::give_up();
}

fn stand(v: &Value, s: Server) -> Stand {
    let d = &v["data"];
    Stand { id: s.id, model: s.model, month: d["usage_monthly"].as_f64(), left: d["limit_remaining"].as_f64(), problem: String::new() }
}
/// Null while OpenRouter is not connected.
#[tauri::command]
pub async fn router_state() -> Option<Stand> {
    tauri::async_runtime::spawn_blocking(|| {
        let s = mine()?;
        let key = servers::key(&s.id)?;
        let r = servers::agent_for(BASE, Duration::from_secs(8)).get(&format!("{BASE}/key")).header("Authorization", &format!("Bearer {key}")).call();
        Some(match r {
            Ok(mut r) if r.status().is_success() => stand(&r.body_mut().read_json().unwrap_or(Value::Null), s),
            Ok(r) if matches!(r.status().as_u16(), 401 | 403) => Stand { id: s.id, model: s.model, problem: t("Anahtar artık geçerli değil. Yeniden bağla.", "The key is no longer valid. Connect again."), ..Default::default() },
            // (not known now: no sums, and nothing wrong said of the connection)
            _ => Stand { id: s.id, model: s.model, ..Default::default() },
        })
    })
    .await
    .ok()
    .flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    #[test]
    fn the_code_becomes_a_key_and_the_secret_goes_only_with_it() {
        let _turn = crate::cloud_way::turn();
        let door = Door::open().unwrap();
        let p = page(&door);
        assert!(p.starts_with("https://openrouter.ai/auth?callback_url=http%3A%2F%2Flocalhost%3A") && p.contains("code_challenge_method=S256") && !p.contains(&door.secret), "{p}");

        let answer = |status: &'static str, body: &'static str| {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let at = format!("http://{}/api/v1", l.local_addr().unwrap());
            let h = std::thread::spawn(move || {
                let (mut c, _) = l.accept().unwrap();
                let (mut got, mut b) = (String::new(), [0; 4096]);
                while !got.ends_with('}') {
                    let n = c.read(&mut b).unwrap();
                    if n == 0 {
                        break;
                    }
                    got.push_str(&String::from_utf8_lossy(&b[..n]));
                }
                write!(c, "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len()).unwrap();
                got
            });
            (at, h)
        };
        let (at, h) = answer("200 OK", r#"{"key":"sk-or-v1-x","user_id":null}"#);
        assert_eq!(exchange(&at, "c1", "s1").unwrap(), "sk-or-v1-x");
        let got: String = h.join().unwrap().split_whitespace().collect();
        assert!(got.starts_with("POST/api/v1/auth/keysHTTP") && got.contains(r#""code":"c1""#) && got.contains(r#""code_verifier":"s1""#), "{got}");
        let (at, h) = answer("403 Forbidden", r#"{"error":{"code":403,"message":"Authorization code expired"}}"#);
        assert!(exchange(&at, "c1", "s1").unwrap_err().contains("Authorization code expired"));
        h.join().unwrap();
    }

    #[test]
    fn what_was_spent_is_told_as_the_service_tells_it() {
        let s = || Server { id: "a".into(), model: "m".into(), ..Default::default() };
        let v = json!({"data": {"usage_monthly": 1.25, "limit": null, "limit_remaining": null}});
        assert_eq!(stand(&v, s()), Stand { id: "a".into(), model: "m".into(), month: Some(1.25), left: None, problem: String::new() });
        assert_eq!(stand(&Value::Null, s()).month, None);
    }
}

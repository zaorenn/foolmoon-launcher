//! Secure email-verified FoolMoon account & cloud backup sync.
//!
//! Security rules:
//! - Only the **publishable** key is ever embedded in the desktop client. The secret/service_role
//!   key must never be placed in client code or shipped binaries.
//! - Access/refresh tokens are sealed at rest with Windows' data protection (`crate::vault`).
//! - Email confirmation is enforced: unverified accounts must verify via 6-digit code or email link.
//! - Database access runs under strict row-level ownership (`(select auth.uid()) = user_id`).

use crate::{backup, store, tools, vault};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::time::Duration;

/// Public client key (safe for desktop clients; protected by row-level access policies).
pub const DEFAULT_PUBLISHABLE_KEY: &str = "sb_publishable_D6Cl-2i1ciEWPdMNAmquKA_q72RZdSr";

/// Default cloud endpoint supplied at build time via `FOOLMOON_CLOUD_URL` (never exposed in UI).
pub const DEFAULT_PROJECT_URL: &str = match option_env!("FOOLMOON_CLOUD_URL") {
    Some(u) => u,
    None => "",
};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct CloudState {
    #[serde(default)]
    project_url: String,
    #[serde(default)]
    access_token: String,
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    expires_at: u64,
    #[serde(default)]
    user_id: String,
    #[serde(default)]
    email: String,
    #[serde(default)]
    username: String,
    #[serde(default)]
    display_name: String,
    #[serde(default)]
    email_verified: bool,
    #[serde(default)]
    last_sync_ms: u64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub configured: bool,
    pub project_url: String,
    pub signed_in: bool,
    pub email: String,
    pub username: String,
    pub display_name: String,
    pub email_verified: bool,
    pub last_sync_ms: u64,
}

fn state_path() -> PathBuf {
    store::dir().join("cloud.vault")
}

fn load() -> CloudState {
    vault::read(&state_path())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save(st: &CloudState) -> Result<(), String> {
    let bytes = serde_json::to_vec(st).map_err(|e| e.to_string())?;
    vault::write(&state_path(), &bytes).map_err(|e| e.to_string())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn effective_url(st: &CloudState) -> String {
    if !st.project_url.trim().is_empty() {
        st.project_url.trim().trim_end_matches('/').to_string()
    } else {
        DEFAULT_PROJECT_URL.trim().trim_end_matches('/').to_string()
    }
}

/// Validates and normalizes a cloud endpoint URL.
pub fn normalize_project_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let low = trimmed.to_ascii_lowercase();
    if !low.starts_with("https://") {
        return Err(if tools::tr() {
            "Bulut adresi https:// ile başlamalı.".into()
        } else {
            "Cloud endpoint must start with https://.".into()
        });
    }
    let host = low["https://".len()..].split('/').next().unwrap_or("");
    if host.is_empty() || host.contains(' ') || !host.contains('.') {
        return Err(if tools::tr() {
            "Geçerli bir bulut adresi gir.".into()
        } else {
            "Enter a valid cloud endpoint.".into()
        });
    }
    Ok(trimmed.to_string())
}

/// Validates and normalizes a FoolMoon username (3–24 chars: a-z, 0-9, `.`, `_`, `-`).
pub fn normalize_username(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_start_matches('@').to_ascii_lowercase();
    let len = trimmed.len();
    let valid_chars = trimmed
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_' || b == b'-');
    if !(3..=24).contains(&len) || !valid_chars || trimmed.starts_with('.') || trimmed.ends_with('.') {
        return Err(if tools::tr() {
            "Kullanıcı adı 3–24 karakter olmalı ve yalnızca harf, rakam, nokta, alt çizgi veya tire içermeli.".into()
        } else {
            "Username must be 3–24 characters using letters, numbers, dots, underscores, or hyphens.".into()
        });
    }
    Ok(trimmed)
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .new_agent()
}

/// Turns authentication and storage errors into friendly Turkish/English messages
/// without leaking backend provider names.
/// Words of the service's inside; a message with one of them is about the server, not the person.
const NOT_FOR_PEOPLE: [&str; 4] = ["postgrest", "gotrue", "schema", "database"];

pub fn friendly_error(status: u16, body: &str, tr: bool) -> String {
    let parsed: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let msg = parsed["msg"]
        .as_str()
        .or_else(|| parsed["error_description"].as_str())
        .or_else(|| parsed["message"].as_str())
        .or_else(|| parsed["error"].as_str())
        .unwrap_or("")
        .to_string();
    let low = msg.to_ascii_lowercase();
    if low.contains("email not confirmed") {
        return if tr {
            "E-posta adresin henüz doğrulanmamış. Gelen kutunu (ve spam klasörünü) kontrol edip kodu gir veya bağlantıya tıkla.".into()
        } else {
            "Your email address is not verified yet. Check your inbox (and spam folder) and enter the code or click the link.".into()
        };
    }
    if low.contains("invalid login credentials") {
        return if tr {
            "E-posta veya şifre hatalı.".into()
        } else {
            "Invalid email or password.".into()
        };
    }
    if low.contains("token has expired") || low.contains("otp") || (low.contains("invalid") && low.contains("token")) {
        return if tr {
            "Doğrulama kodu geçersiz veya süresi dolmuş. Yeni bir kod isteyebilirsin.".into()
        } else {
            "Verification code is invalid or expired. Request a new code and try again.".into()
        };
    }
    if low.contains("not authorized") && low.contains("email") {
        return if tr {
            "Bu adrese henüz e-posta gönderemiyoruz. Lütfen daha sonra tekrar dene.".into()
        } else {
            "We cannot send email to this address yet. Please try again later.".into()
        };
    }
    if low.contains("different from the old password") {
        return if tr {
            "Yeni şifre eskisinden farklı olmalı.".into()
        } else {
            "The new password has to differ from the old one.".into()
        };
    }
    if low.contains("already registered") || low.contains("already exists") {
        return if tr {
            "Bu e-posta adresiyle zaten bir hesap var. Giriş yapabilir veya şifreni sıfırlayabilirsin.".into()
        } else {
            "An account with this email already exists. Try signing in or resetting your password.".into()
        };
    }
    if low.contains("rate limit") || status == 429 {
        return if tr {
            "Çok sık deneme yapıldı. Lütfen biraz bekleyip tekrar dene.".into()
        } else {
            "Too many attempts. Please wait a moment and try again.".into()
        };
    }
    if low.contains("user_backups") && (low.contains("does not exist") || low.contains("could not find")) {
        return if tr {
            "Bulut depolama alanı henüz hazır değil. Lütfen biraz sonra tekrar dene.".into()
        } else {
            "Cloud storage is not ready yet. Please try again shortly.".into()
        };
    }
    if !msg.is_empty() && !NOT_FOR_PEOPLE.iter().any(|w| low.contains(w)) {
        msg
    } else if tr {
        format!("İşlem tamamlanamadı (hata {status}). Lütfen tekrar dene.")
    } else {
        format!("Something went wrong (error {status}). Please try again.")
    }
}

fn send_json(resp: &mut ureq::http::Response<ureq::Body>) -> Result<(u16, String), String> {
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    Ok((status, text))
}

fn clear_session(st: &mut CloudState) {
    st.access_token.clear();
    st.refresh_token.clear();
    st.expires_at = 0;
    st.user_id.clear();
    st.email.clear();
    st.username.clear();
    st.display_name.clear();
    st.email_verified = false;
}

fn apply_session(st: &mut CloudState, v: &Value) {
    if let Some(tok) = v["access_token"].as_str() {
        st.access_token = tok.to_string();
    }
    if let Some(rt) = v["refresh_token"].as_str() {
        st.refresh_token = rt.to_string();
    }
    let exp_in = v["expires_in"].as_u64().unwrap_or(3600);
    st.expires_at = v["expires_at"].as_u64().unwrap_or_else(|| now_secs() + exp_in);
    let user = &v["user"];
    if let Some(id) = user["id"].as_str() {
        st.user_id = id.to_string();
    }
    if let Some(email) = user["email"].as_str() {
        st.email = email.to_string();
    }
    let meta = &user["user_metadata"];
    if let Some(u) = meta["username"].as_str() {
        st.username = u.to_string();
    }
    if let Some(d) = meta["display_name"].as_str() {
        st.display_name = d.to_string();
    }
    st.email_verified = user["email_confirmed_at"].is_string() || user["confirmed_at"].is_string();
}

fn require_url(st: &CloudState) -> Result<String, String> {
    let u = effective_url(st);
    if u.is_empty() {
        return Err(if tools::tr() {
            "FoolMoon Bulut bağlantısı bu kurulumda henüz etkin değil.".into()
        } else {
            "FoolMoon Cloud is not active in this build yet.".into()
        });
    }
    Ok(u)
}

fn ensure_fresh_token(st: &mut CloudState) -> Result<String, String> {
    if st.access_token.is_empty() {
        return Err(if tools::tr() {
            "Önce hesabına giriş yap.".into()
        } else {
            "Sign in to your account first.".into()
        });
    }
    if st.expires_at > now_secs() + 60 {
        return Ok(st.access_token.clone());
    }
    if st.refresh_token.is_empty() {
        return Ok(st.access_token.clone());
    }
    let url = format!("{}/auth/v1/token?grant_type=refresh_token", require_url(st)?);
    let body = json!({ "refresh_token": st.refresh_token });
    let mut resp = agent()
        .post(&url)
        .header("apikey", DEFAULT_PUBLISHABLE_KEY)
        .header("content-type", "application/json")
        .send_json(body)
        .map_err(|e| e.to_string())?;
    let (status, text) = send_json(&mut resp)?;
    if status >= 400 {
        return Err(friendly_error(status, &text, tools::tr()));
    }
    let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    apply_session(st, &v);
    save(st)?;
    Ok(st.access_token.clone())
}

fn status_of(st: &CloudState) -> Status {
    let url = effective_url(st);
    Status {
        configured: !url.is_empty(),
        project_url: url,
        signed_in: !st.access_token.is_empty() && !st.user_id.is_empty(),
        email: st.email.clone(),
        username: st.username.clone(),
        display_name: st.display_name.clone(),
        email_verified: st.email_verified,
        last_sync_ms: st.last_sync_ms,
    }
}

#[tauri::command]
pub fn cloud_status() -> Status {
    status_of(&load())
}

#[tauri::command]
pub fn cloud_set_url(url: String) -> Result<Status, String> {
    let norm = normalize_project_url(&url)?;
    let mut st = load();
    if st.project_url != norm {
        st.project_url = norm;
        clear_session(&mut st);
    }
    save(&st)?;
    Ok(status_of(&st))
}

#[tauri::command]
pub async fn cloud_signup(
    email: String,
    password: String,
    username: String,
    display_name: String,
) -> Result<Value, String> {
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let e = email.trim();
        let dname = display_name.trim();
        let uname = normalize_username(&username)?;
        if !e.contains('@') || password.len() < 8 {
            return Err(if tr {
                "Geçerli bir e-posta ve en az 8 karakterli bir şifre gir.".into()
            } else {
                "Enter a valid email and a password of at least 8 characters.".into()
            });
        }
        let mut st = load();
        let url = format!("{}/auth/v1/signup", require_url(&st)?);
        let payload = json!({
            "email": e,
            "password": password,
            "data": {
                "username": uname,
                "display_name": dname,
            }
        });
        let mut resp = agent()
            .post(&url)
            .header("apikey", DEFAULT_PUBLISHABLE_KEY)
            .header("content-type", "application/json")
            .send_json(&payload)
            .map_err(|err| err.to_string())?;
        let (status, text) = send_json(&mut resp)?;
        if status >= 400 {
            return Err(friendly_error(status, &text, tr));
        }
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        // an address that already has an account is answered like a new one, with no way to sign in listed
        if v["identities"].as_array().is_some_and(|a| a.is_empty()) {
            return Err(friendly_error(422, r#"{"msg":"User already registered"}"#, tr));
        }
        let has_session = v["access_token"].is_string();
        if has_session {
            apply_session(&mut st, &v);
            if st.username.is_empty() {
                st.username = uname;
            }
            if st.display_name.is_empty() {
                st.display_name = dname.to_string();
            }
            save(&st)?;
        }
        Ok(json!({
            "needsConfirm": !has_session || !st.email_verified,
            "status": status_of(&st),
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cloud_verify_otp(email: String, token: String) -> Result<Status, String> {
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let e = email.trim();
        let code: String = token.chars().filter(|c| c.is_ascii_digit()).collect();
        if !e.contains('@') || code.len() < 6 {
            return Err(if tr {
                "Geçerli bir e-posta ve 6 haneli doğrulama kodunu gir.".into()
            } else {
                "Enter a valid email and the 6-digit verification code.".into()
            });
        }
        let mut st = load();
        let url = format!("{}/auth/v1/verify", require_url(&st)?);
        let mut resp = agent()
            .post(&url)
            .header("apikey", DEFAULT_PUBLISHABLE_KEY)
            .header("content-type", "application/json")
            .send_json(json!({ "type": "signup", "email": e, "token": code }))
            .map_err(|err| err.to_string())?;
        let (status, text) = send_json(&mut resp)?;
        if status >= 400 {
            return Err(friendly_error(status, &text, tr));
        }
        let v: Value = serde_json::from_str(&text).map_err(|err| err.to_string())?;
        apply_session(&mut st, &v);
        st.email_verified = true;
        save(&st)?;
        Ok(status_of(&st))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cloud_resend(email: String) -> Result<(), String> {
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let st = load();
        let url = format!("{}/auth/v1/resend", require_url(&st)?);
        let mut resp = agent()
            .post(&url)
            .header("apikey", DEFAULT_PUBLISHABLE_KEY)
            .header("content-type", "application/json")
            .send_json(json!({ "type": "signup", "email": email.trim() }))
            .map_err(|e| e.to_string())?;
        let (status, text) = send_json(&mut resp)?;
        if status >= 400 {
            return Err(friendly_error(status, &text, tr));
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cloud_signin(email: String, password: String) -> Result<Status, String> {
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let mut st = load();
        let url = format!("{}/auth/v1/token?grant_type=password", require_url(&st)?);
        let mut resp = agent()
            .post(&url)
            .header("apikey", DEFAULT_PUBLISHABLE_KEY)
            .header("content-type", "application/json")
            .send_json(json!({ "email": email.trim(), "password": password }))
            .map_err(|e| e.to_string())?;
        let (status, text) = send_json(&mut resp)?;
        if status >= 400 {
            return Err(friendly_error(status, &text, tr));
        }
        let v: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        apply_session(&mut st, &v);
        if !st.email_verified {
            return Err(if tr {
                "Giriş yapmadan önce e-posta adresini doğrulamalısın.".into()
            } else {
                "Please verify your email address before signing in.".into()
            });
        }
        save(&st)?;
        Ok(status_of(&st))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cloud_recover(email: String) -> Result<(), String> {
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let st = load();
        let url = format!("{}/auth/v1/recover", require_url(&st)?);
        let mut resp = agent()
            .post(&url)
            .header("apikey", DEFAULT_PUBLISHABLE_KEY)
            .header("content-type", "application/json")
            .send_json(json!({ "email": email.trim() }))
            .map_err(|e| e.to_string())?;
        let (status, text) = send_json(&mut resp)?;
        if status >= 400 {
            return Err(friendly_error(status, &text, tr));
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Sets a new password with the code that was emailed, and signs in with it.
#[tauri::command]
pub async fn cloud_reset(email: String, token: String, password: String) -> Result<Status, String> {
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let e = email.trim();
        let code: String = token.chars().filter(|c| c.is_ascii_digit()).collect();
        // looked at before the code is used up: it works once
        if !e.contains('@') || code.len() < 6 || password.len() < 8 {
            return Err(if tr {
                "E-postana gelen kodu ve en az 8 karakterli yeni bir şifre gir.".into()
            } else {
                "Enter the code from the email and a new password of at least 8 characters.".into()
            });
        }
        let mut st = load();
        let base = require_url(&st)?;
        let mut resp = agent()
            .post(&format!("{base}/auth/v1/verify"))
            .header("apikey", DEFAULT_PUBLISHABLE_KEY)
            .header("content-type", "application/json")
            .send_json(json!({ "type": "recovery", "email": e, "token": code }))
            .map_err(|err| err.to_string())?;
        let (status, text) = send_json(&mut resp)?;
        if status >= 400 {
            return Err(friendly_error(status, &text, tr));
        }
        let v: Value = serde_json::from_str(&text).map_err(|err| err.to_string())?;
        let access = v["access_token"].as_str().unwrap_or_default();
        let mut resp = agent()
            .put(&format!("{base}/auth/v1/user"))
            .header("apikey", DEFAULT_PUBLISHABLE_KEY)
            .header("authorization", &format!("Bearer {access}"))
            .header("content-type", "application/json")
            .send_json(json!({ "password": password }))
            .map_err(|err| err.to_string())?;
        let (status, text) = send_json(&mut resp)?;
        if status >= 400 {
            return Err(friendly_error(status, &text, tr));
        }
        apply_session(&mut st, &v);
        save(&st)?;
        Ok(status_of(&st))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cloud_signout() -> Result<Status, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut st = load();
        let base = effective_url(&st);
        if !base.is_empty() && !st.access_token.is_empty() {
            let url = format!("{base}/auth/v1/logout");
            let _ = agent()
                .post(&url)
                .header("apikey", DEFAULT_PUBLISHABLE_KEY)
                .header("authorization", &format!("Bearer {}", st.access_token))
                .send_empty();
        }
        clear_session(&mut st);
        save(&st)?;
        Ok(status_of(&st))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cloud_push(prefs: Map<String, Value>) -> Result<Status, String> {
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let mut st = load();
        let token = ensure_fresh_token(&mut st)?;
        if !st.email_verified {
            return Err(if tr {
                "Yedeklemek için e-posta adresin doğrulanmış olmalı.".into()
            } else {
                "Your email address must be verified before backing up.".into()
            });
        }
        let payload = backup::make(&prefs);
        let url = format!("{}/rest/v1/user_backups?on_conflict=user_id", require_url(&st)?);
        let body = json!({
            "user_id": st.user_id,
            "payload": payload,
            "app_version": env!("CARGO_PKG_VERSION"),
        });
        let mut resp = agent()
            .post(&url)
            .header("apikey", DEFAULT_PUBLISHABLE_KEY)
            .header("authorization", &format!("Bearer {token}"))
            .header("prefer", "resolution=merge-duplicates,return=minimal")
            .header("content-type", "application/json")
            .send_json(&body)
            .map_err(|e| e.to_string())?;
        let (status, text) = send_json(&mut resp)?;
        if status >= 400 {
            return Err(friendly_error(status, &text, tr));
        }
        st.last_sync_ms = crate::chats::now_ms();
        save(&st)?;
        Ok(status_of(&st))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn cloud_pull() -> Result<Value, String> {
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let mut st = load();
        let token = ensure_fresh_token(&mut st)?;
        let url = format!(
            "{}/rest/v1/user_backups?select=payload,updated_at&user_id=eq.{}",
            require_url(&st)?,
            st.user_id
        );
        let mut resp = agent()
            .get(&url)
            .header("apikey", DEFAULT_PUBLISHABLE_KEY)
            .header("authorization", &format!("Bearer {token}"))
            .call()
            .map_err(|e| e.to_string())?;
        let (status, text) = send_json(&mut resp)?;
        if status >= 400 {
            return Err(friendly_error(status, &text, tr));
        }
        let rows: Vec<Value> = serde_json::from_str(&text).unwrap_or_default();
        let Some(first) = rows.first() else {
            return Err(if tr {
                "Bulutta henüz kayıtlı bir yedek bulunamadı.".into()
            } else {
                "No backup has been saved to the cloud yet.".into()
            });
        };
        let (prefs, n) = backup::restore(&first["payload"], tr)?;
        crate::moon::emit("settings-changed", Value::Null);
        st.last_sync_ms = crate::chats::now_ms();
        save(&st)?;
        Ok(json!({
            "prefs": prefs,
            "items": n,
            "status": status_of(&st),
        }))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_project_url() {
        assert_eq!(normalize_project_url("https://abc123.example.com/").unwrap(), "https://abc123.example.com");
        assert_eq!(normalize_project_url("  ").unwrap(), "");
        assert!(normalize_project_url("http://abc123.example.com").is_err());
        assert!(normalize_project_url("https://localhost").is_err());
    }

    #[test]
    fn validates_and_normalizes_usernames() {
        assert_eq!(normalize_username("  @Moon_Dev ").unwrap(), "moon_dev");
        assert_eq!(normalize_username("moon.user-01").unwrap(), "moon.user-01");
        assert!(normalize_username("ab").is_err());
        assert!(normalize_username("bad name!").is_err());
        assert!(normalize_username(".leading").is_err());
    }

    #[test]
    fn effective_url_uses_saved_or_default() {
        let empty = CloudState::default();
        assert_eq!(effective_url(&empty), DEFAULT_PROJECT_URL.trim().trim_end_matches('/'));
        let custom = CloudState {
            project_url: "https://cloud.example.com/".into(),
            ..Default::default()
        };
        assert_eq!(effective_url(&custom), "https://cloud.example.com");
    }

    #[test]
    fn translates_errors_without_leaking_provider_name() {
        let cases = [
            (400, r#"{"msg":"Email not confirmed"}"#),
            (400, r#"{"error_description":"Invalid login credentials"}"#),
            (400, r#"{"msg":"Token has expired or is invalid"}"#),
            (404, r#"{"message":"Could not find the table public.user_backups"}"#),
            (429, "{}"),
            (500, r#"{"message":"PostgREST internal error"}"#),
        ];
        for (status, body) in cases {
            let tr_msg = friendly_error(status, body, true);
            let en_msg = friendly_error(status, body, false);
            assert!(!tr_msg.to_ascii_lowercase().contains("postgrest"), "leaked in TR: {tr_msg}");
            assert!(!en_msg.to_ascii_lowercase().contains("postgrest"), "leaked in EN: {en_msg}");
        }
        assert!(friendly_error(400, r#"{"msg":"Email not confirmed"}"#, true).contains("doğrulanmamış"));
        assert!(friendly_error(400, r#"{"msg":"Token has expired or is invalid"}"#, true).contains("Doğrulama kodu"));
        assert!(friendly_error(429, "{}", true).contains("Çok sık"));
        assert!(DEFAULT_PUBLISHABLE_KEY.starts_with("sb_publishable_"));
    }
}

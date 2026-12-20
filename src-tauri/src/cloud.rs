//! Secure email-verified FoolMoon account & cloud backup sync backed by Supabase.
//!
//! Security rules:
//! - Only the **publishable** key is ever embedded in the desktop client. The secret/service_role
//!   key must never be placed in client code or shipped binaries.
//! - Access/refresh tokens are sealed at rest using Windows DPAPI (`crate::vault`).
//! - Email confirmation is enforced: unverified accounts are told to confirm their email first.
//! - Database access goes through Supabase PostgREST under strict RLS (`(select auth.uid()) = user_id`).

use crate::{backup, store, tools, vault};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::time::Duration;

/// Public Supabase publishable key (safe for desktop clients; protected by RLS).
pub const DEFAULT_PUBLISHABLE_KEY: &str = "sb_publishable_D6Cl-2i1ciEWPdMNAmquKA_q72RZdSr";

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

/// Validates and normalizes a Supabase project URL (`https://<ref>.supabase.co`).
pub fn normalize_project_url(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let low = trimmed.to_ascii_lowercase();
    if !low.starts_with("https://") {
        return Err(if tools::tr() {
            "Supabase adresi https:// ile başlamalı.".into()
        } else {
            "Supabase Project URL must start with https://.".into()
        });
    }
    let host = low["https://".len()..].split('/').next().unwrap_or("");
    if host.is_empty() || host.contains(' ') || !host.contains('.') {
        return Err(if tools::tr() {
            "Geçerli bir Supabase proje adresi gir (ör. https://xxxx.supabase.co).".into()
        } else {
            "Enter a valid Supabase Project URL (e.g. https://xxxx.supabase.co).".into()
        });
    }
    Ok(trimmed.to_string())
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(15)))
        .build()
        .new_agent()
}

/// Turns Supabase Auth/REST errors into clear Turkish/English messages.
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
            "E-posta adresin henüz doğrulanmamış. Gelen kutunu (ve spam klasörünü) kontrol edip doğrulama bağlantısına tıkla.".into()
        } else {
            "Your email address is not verified yet. Check your inbox (and spam folder) and click the verification link.".into()
        };
    }
    if low.contains("invalid login credentials") {
        return if tr {
            "E-posta veya şifre hatalı.".into()
        } else {
            "Invalid email or password.".into()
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
            "Supabase tablosu henüz oluşturulmamış. SQL Editor'de supabase/schema.sql dosyasını çalıştır.".into()
        } else {
            "Supabase table is not set up yet. Run supabase/schema.sql in the SQL Editor.".into()
        };
    }
    if !msg.is_empty() {
        msg
    } else {
        format!("HTTP {status}")
    }
}

fn send_json(resp: &mut ureq::http::Response<ureq::Body>) -> Result<(u16, String), String> {
    let status = resp.status().as_u16();
    let text = resp.body_mut().read_to_string().map_err(|e| e.to_string())?;
    Ok((status, text))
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
    st.email_verified = user["email_confirmed_at"].is_string() || user["confirmed_at"].is_string();
}

fn require_url(st: &CloudState) -> Result<String, String> {
    if st.project_url.is_empty() {
        return Err(if tools::tr() {
            "Önce Supabase Project URL adresini girip kaydet.".into()
        } else {
            "Enter and save your Supabase Project URL first.".into()
        });
    }
    Ok(st.project_url.clone())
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
        .send_json(&body)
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
    Status {
        configured: !st.project_url.is_empty(),
        project_url: st.project_url.clone(),
        signed_in: !st.access_token.is_empty() && !st.user_id.is_empty(),
        email: st.email.clone(),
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
        st.access_token.clear();
        st.refresh_token.clear();
        st.expires_at = 0;
        st.user_id.clear();
        st.email.clear();
        st.email_verified = false;
    }
    save(&st)?;
    Ok(status_of(&st))
}

#[tauri::command]
pub async fn cloud_signup(email: String, password: String) -> Result<Value, String> {
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let e = email.trim();
        if !e.contains('@') || password.len() < 8 {
            return Err(if tr {
                "Geçerli bir e-posta ve en az 8 karakterli bir şifre gir.".into()
            } else {
                "Enter a valid email and a password of at least 8 characters.".into()
            });
        }
        let mut st = load();
        let url = format!("{}/auth/v1/signup", require_url(&st)?);
        let mut resp = agent()
            .post(&url)
            .header("apikey", DEFAULT_PUBLISHABLE_KEY)
            .header("content-type", "application/json")
            .send_json(&json!({ "email": e, "password": password }))
            .map_err(|err| err.to_string())?;
        let (status, text) = send_json(&mut resp)?;
        if status >= 400 {
            return Err(friendly_error(status, &text, tr));
        }
        let v: Value = serde_json::from_str(&text).unwrap_or(Value::Null);
        let has_session = v["access_token"].is_string();
        if has_session {
            apply_session(&mut st, &v);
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
pub async fn cloud_resend(email: String) -> Result<(), String> {
    let tr = tools::tr();
    tauri::async_runtime::spawn_blocking(move || {
        let st = load();
        let url = format!("{}/auth/v1/resend", require_url(&st)?);
        let mut resp = agent()
            .post(&url)
            .header("apikey", DEFAULT_PUBLISHABLE_KEY)
            .header("content-type", "application/json")
            .send_json(&json!({ "type": "signup", "email": email.trim() }))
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
            .send_json(&json!({ "email": email.trim(), "password": password }))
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
            .send_json(&json!({ "email": email.trim() }))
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
pub async fn cloud_signout() -> Result<Status, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut st = load();
        if !st.project_url.is_empty() && !st.access_token.is_empty() {
            let url = format!("{}/auth/v1/logout", st.project_url);
            let _ = agent()
                .post(&url)
                .header("apikey", DEFAULT_PUBLISHABLE_KEY)
                .header("authorization", &format!("Bearer {}", st.access_token))
                .send_empty();
        }
        st.access_token.clear();
        st.refresh_token.clear();
        st.expires_at = 0;
        st.user_id.clear();
        st.email.clear();
        st.email_verified = false;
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
    fn validates_supabase_project_url() {
        assert_eq!(normalize_project_url("https://abc123.supabase.co/").unwrap(), "https://abc123.supabase.co");
        assert_eq!(normalize_project_url("  ").unwrap(), "");
        assert!(normalize_project_url("http://abc123.supabase.co").is_err());
        assert!(normalize_project_url("https://localhost").is_err());
    }

    #[test]
    fn translates_supabase_auth_errors() {
        assert!(friendly_error(400, r#"{"msg":"Email not confirmed"}"#, true).contains("doğrulanmamış"));
        assert!(friendly_error(400, r#"{"error_description":"Invalid login credentials"}"#, false).contains("Invalid email"));
        assert!(friendly_error(429, "{}", true).contains("Çok sık"));
        assert!(DEFAULT_PUBLISHABLE_KEY.starts_with("sb_publishable_"));
    }
}

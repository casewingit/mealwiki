use std::collections::HashMap;
use std::time::{Duration, Instant};

use axum::http::HeaderMap;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use hmac::{Hmac, Mac};
use reqwest::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::config::AppConfig;
use crate::db;

pub const SESSION_COOKIE_NAME: &str = "mw_session";
pub const OAUTH_STATE_COOKIE_NAME: &str = "mw_oauth_state";
pub const SESSION_TTL_DAYS: i64 = 14;

type HmacSha256 = Hmac<Sha256>;

pub struct PendingOAuth {
    pub code_verifier: String,
    pub created_at: Instant,
}

pub struct OAuthStateStore {
    entries: HashMap<String, PendingOAuth>,
}

impl OAuthStateStore {
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }

    pub fn insert(&mut self, state: String, code_verifier: String) {
        let now = Instant::now();
        self.entries
            .retain(|_, v| now.duration_since(v.created_at) < Duration::from_secs(600));
        // Prevent unbounded memory growth under abuse
        if self.entries.len() > 2000 {
            self.entries.clear();
        }
        self.entries.insert(
            state,
            PendingOAuth {
                code_verifier,
                created_at: now,
            },
        );
    }

    pub fn take(&mut self, state: &str) -> Option<PendingOAuth> {
        let entry = self.entries.remove(state)?;
        if Instant::now().duration_since(entry.created_at) < Duration::from_secs(600) {
            Some(entry)
        } else {
            None
        }
    }
}

/// Computes an irreversible keyed hash of Google's opaque `sub` identifier.
/// Even if the database is leaked, raw Google IDs cannot be recovered.
pub fn derive_user_key(pepper: &str, provider_sub: &str) -> String {
    let mut mac =
        HmacSha256::new_from_slice(pepper.as_bytes()).expect("HMAC accepts keys of any size");
    mac.update(b"google:");
    mac.update(provider_sub.as_bytes());
    hex::encode(mac.finalize().into_bytes())
}

/// Computes SHA-256 hex digest of the raw session cookie token.
/// Only the digest is ever persisted in SQLite.
pub fn hash_session_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn pkce_challenge_s256(code_verifier: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(code_verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(hasher.finalize())
}

pub fn extract_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    let raw = headers.get(axum::http::header::COOKIE)?.to_str().ok()?;
    for part in raw.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == name {
                let val = v.trim();
                if !val.is_empty() && val.len() <= 256 {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

pub fn build_session_cookie(raw_token: &str, is_https: bool) -> String {
    let max_age = SESSION_TTL_DAYS * 24 * 3600;
    let secure = if is_https { "; Secure" } else { "" };
    format!(
        "{SESSION_COOKIE_NAME}={raw_token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}{secure}"
    )
}

pub fn clear_session_cookie(is_https: bool) -> String {
    let secure = if is_https { "; Secure" } else { "" };
    format!("{SESSION_COOKIE_NAME}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0{secure}")
}

pub fn build_oauth_state_cookie(state: &str, is_https: bool) -> String {
    let secure = if is_https { "; Secure" } else { "" };
    format!(
        "{OAUTH_STATE_COOKIE_NAME}={state}; Path=/api/auth/google; HttpOnly; SameSite=Lax; Max-Age=600{secure}"
    )
}

pub fn clear_oauth_state_cookie(is_https: bool) -> String {
    let secure = if is_https { "; Secure" } else { "" };
    format!(
        "{OAUTH_STATE_COOKIE_NAME}=; Path=/api/auth/google; HttpOnly; SameSite=Lax; Max-Age=0{secure}"
    )
}

pub fn constant_time_eq(a: &str, b: &str) -> bool {
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff: u8 = 0;
    for (&x, &y) in ab.iter().zip(bb.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub fn build_google_authorize_url(
    cfg: &AppConfig,
    state: &str,
    code_challenge: &str,
) -> Result<String, String> {
    let client_id = cfg
        .google_client_id
        .as_deref()
        .ok_or_else(|| "Google OAuth가 아직 설정되지 않았습니다.".to_string())?;
    let redirect_uri = format!("{}/api/auth/google/callback", cfg.public_base_url);

    // Request standard `openid email profile` so users see their familiar Google profile
    // while our DB still protects privacy by storing only a masked email hint and HMAC user_key.
    let mut url = url::Url::parse("https://accounts.google.com/o/oauth2/v2/auth")
        .map_err(|e| e.to_string())?;
    url.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", &redirect_uri)
        .append_pair("response_type", "code")
        .append_pair("scope", "openid email profile")
        .append_pair("state", state)
        .append_pair("code_challenge", code_challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("prompt", "select_account");
    Ok(url.to_string())
}

#[derive(Deserialize)]
struct GoogleTokenResponse {
    access_token: String,
}

#[derive(Deserialize)]
struct GoogleUserInfoRaw {
    sub: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    picture: Option<String>,
    #[serde(default)]
    email: Option<String>,
}

#[derive(Clone, Debug)]
pub struct GoogleProfile {
    pub sub: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub email_masked: Option<String>,
}

/// Masks an email address so users can identify which Google account is signed in
/// without persisting raw email addresses in SQLite (e.g. `hyojin@gmail.com` -> `hy***@gmail.com`).
pub fn mask_email(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let (local, domain) = trimmed.split_once('@')?;
    if local.is_empty() || domain.is_empty() || domain.len() > 120 {
        return None;
    }
    let chars: Vec<char> = local.chars().collect();
    let prefix: String = if chars.len() <= 2 {
        chars.iter().take(1).collect()
    } else {
        chars.iter().take(2).collect()
    };
    Some(format!("{prefix}***@{domain}"))
}

fn sanitize_avatar_url(raw: Option<String>) -> Option<String> {
    let val = raw?.trim().to_string();
    if val.starts_with("https://") && val.len() <= 512 && !val.contains(char::is_whitespace) {
        Some(val)
    } else {
        None
    }
}

fn sanitize_display_name(raw: Option<String>) -> Option<String> {
    let val = raw?.trim().to_string();
    if val.is_empty() {
        return None;
    }
    Some(val.chars().take(24).collect())
}

/// Exchanges the OAuth authorization code + PKCE verifier with Google and fetches minimal profile info.
/// Access tokens and raw emails are dropped immediately at the end of this function and never logged or persisted.
pub async fn exchange_google_code_for_profile(
    http: &Client,
    cfg: &AppConfig,
    code: &str,
    code_verifier: &str,
) -> Result<GoogleProfile, String> {
    let client_id = cfg
        .google_client_id
        .as_deref()
        .ok_or_else(|| "Google OAuth 미설정".to_string())?;
    let client_secret = cfg
        .google_client_secret
        .as_deref()
        .ok_or_else(|| "Google OAuth 미설정".to_string())?;
    let redirect_uri = format!("{}/api/auth/google/callback", cfg.public_base_url);

    let token_resp = http
        .post("https://oauth2.googleapis.com/token")
        .form(&[
            ("code", code),
            ("client_id", client_id),
            ("client_secret", client_secret),
            ("redirect_uri", redirect_uri.as_str()),
            ("grant_type", "authorization_code"),
            ("code_verifier", code_verifier),
        ])
        .send()
        .await
        .map_err(|_| "Google 인증 서버 연결에 실패했습니다.".to_string())?;

    if !token_resp.status().is_success() {
        return Err("Google 인증 코드 교환에 실패했습니다.".to_string());
    }

    let token_body: GoogleTokenResponse = token_resp
        .json()
        .await
        .map_err(|_| "Google 토큰 응답 파싱에 실패했습니다.".to_string())?;

    let userinfo_resp = http
        .get("https://openidconnect.googleapis.com/v1/userinfo")
        .bearer_auth(&token_body.access_token)
        .send()
        .await
        .map_err(|_| "Google 사용자 정보 조회에 실패했습니다.".to_string())?;

    if !userinfo_resp.status().is_success() {
        return Err("Google 사용자 정보 검증에 실패했습니다.".to_string());
    }

    let info: GoogleUserInfoRaw = userinfo_resp
        .json()
        .await
        .map_err(|_| "Google 사용자 응답 파싱에 실패했습니다.".to_string())?;

    if info.sub.trim().is_empty() || info.sub.len() > 255 {
        return Err("유효하지 않은 Google 식별자입니다.".to_string());
    }

    Ok(GoogleProfile {
        sub: info.sub,
        display_name: sanitize_display_name(info.name),
        avatar_url: sanitize_avatar_url(info.picture),
        email_masked: info.email.as_deref().and_then(mask_email),
    })
}

pub fn generate_oauth_pair() -> (String, String, String) {
    let state = db::random_id(24);
    let code_verifier = db::random_id(32);
    let code_challenge = pkce_challenge_s256(&code_verifier);
    (state, code_verifier, code_challenge)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_key_is_deterministic_and_non_reversible() {
        let k1 = derive_user_key("super-secret-pepper-32-chars-minimum", "10987654321");
        let k2 = derive_user_key("super-secret-pepper-32-chars-minimum", "10987654321");
        let k3 = derive_user_key("another-secret-pepper-32-chars-min", "10987654321");
        assert_eq!(k1, k2);
        assert_ne!(k1, k3);
        assert_eq!(k1.len(), 64);
        assert!(!k1.contains("10987654321"));
    }

    #[test]
    fn constant_time_compare_works() {
        assert!(constant_time_eq("abc123", "abc123"));
        assert!(!constant_time_eq("abc123", "abc124"));
        assert!(!constant_time_eq("abc", "abcd"));
    }

    #[test]
    fn mask_email_hides_full_address() {
        assert_eq!(mask_email("hyojin@gmail.com").as_deref(), Some("hy***@gmail.com"));
        assert_eq!(mask_email("ab@example.co.kr").as_deref(), Some("a***@example.co.kr"));
        assert_eq!(mask_email("invalid-email"), None);
    }
}

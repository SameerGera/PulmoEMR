use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use rand::RngCore;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;
use url::Url;

use crate::error::AppError;
use crate::state::{CachedToken, CloudAuthCache};

const KEYRING_SERVICE: &str = "com.pulmoemr.desktop";
const REFRESH_USER: &str = "google_drive_refresh_token";
const PASSPHRASE_USER: &str = "backup_passphrase";
const AUTH_URL: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
const USERINFO_URL: &str = "https://openidconnect.googleapis.com/v1/userinfo";
const REVOKE_URL: &str = "https://oauth2.googleapis.com/revoke";
const SCOPE: &str = "https://www.googleapis.com/auth/drive.file openid email";

#[derive(Clone)]
pub struct OAuthClient {
    pub client_id: String,
    pub client_secret: String,
}

#[derive(Deserialize)]
struct InstalledFile {
    installed: InstalledCreds,
}

#[derive(Deserialize)]
struct InstalledCreds {
    client_id: String,
    client_secret: String,
}

#[derive(Deserialize)]
struct TokenResponse {
    access_token: String,
    expires_in: Option<i64>,
    refresh_token: Option<String>,
}

#[derive(Deserialize)]
struct TokenError {
    error: Option<String>,
}

#[derive(Deserialize)]
struct UserInfo {
    email: Option<String>,
}

pub fn load_client(root: &Path) -> Result<OAuthClient, AppError> {
    let env_id = option_env!("PULMOEMR_GOOGLE_CLIENT_ID").unwrap_or("").trim();
    let env_secret = option_env!("PULMOEMR_GOOGLE_CLIENT_SECRET").unwrap_or("").trim();
    if !env_id.is_empty() && !env_secret.is_empty() {
        return Ok(OAuthClient {
            client_id: env_id.to_string(),
            client_secret: env_secret.to_string(),
        });
    }
    let path = root.join("google_oauth.json");
    let raw = std::fs::read_to_string(&path).map_err(|_| missing_oauth())?;
    let raw = raw.trim_start_matches('\u{feff}');
    let parsed: InstalledFile = serde_json::from_str(raw).map_err(|_| missing_oauth())?;
    let client_id = parsed.installed.client_id.trim().to_string();
    let client_secret = parsed.installed.client_secret.trim().to_string();
    if client_id.is_empty() || client_secret.is_empty() {
        return Err(missing_oauth());
    }
    Ok(OAuthClient {
        client_id,
        client_secret,
    })
}

pub fn has_oauth_config(root: &Path) -> bool {
    load_client(root).is_ok()
}

fn missing_oauth() -> AppError {
    AppError::validation(
        "Google OAuth is not configured. Place google_oauth.json in %LOCALAPPDATA%\\PulmoEMR\\ with {\"installed\":{\"client_id\":\"...\",\"client_secret\":\"...\"}}.",
    )
}

pub fn read_refresh_token() -> Result<Option<String>, AppError> {
    read_secret(REFRESH_USER)
}

pub fn store_refresh_token(token: &str) -> Result<(), AppError> {
    write_secret(REFRESH_USER, token)
}

pub fn delete_refresh_token() -> Result<(), AppError> {
    delete_secret(REFRESH_USER)
}

pub fn read_passphrase() -> Result<Option<String>, AppError> {
    read_secret(PASSPHRASE_USER)
}

pub fn store_passphrase(passphrase: &str) -> Result<(), AppError> {
    write_secret(PASSPHRASE_USER, passphrase)
}

pub fn delete_passphrase() -> Result<(), AppError> {
    delete_secret(PASSPHRASE_USER)
}

fn read_secret(user: &str) -> Result<Option<String>, AppError> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, user).map_err(|err| AppError::io(err.to_string()))?;
    match entry.get_password() {
        Ok(value) => Ok(Some(value)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(AppError::io(err.to_string())),
    }
}

fn write_secret(user: &str, value: &str) -> Result<(), AppError> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, user).map_err(|err| AppError::io(err.to_string()))?;
    entry.set_password(value).map_err(|err| AppError::io(err.to_string()))
}

fn delete_secret(user: &str) -> Result<(), AppError> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, user).map_err(|err| AppError::io(err.to_string()))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(AppError::io(err.to_string())),
    }
}

pub fn clear_cache(cache: &CloudAuthCache) -> Result<(), AppError> {
    let mut slot = cache.0.lock().map_err(|_| AppError::io("cloud auth cache lock poisoned"))?;
    *slot = None;
    Ok(())
}

pub fn cached_access_token(cache: &CloudAuthCache) -> Result<Option<String>, AppError> {
    let slot = cache.0.lock().map_err(|_| AppError::io("cloud auth cache lock poisoned"))?;
    let now = chrono::Utc::now().timestamp();
    Ok(slot.as_ref().and_then(|token| {
        if token.expires_at > now + 60 {
            Some(token.access_token.clone())
        } else {
            None
        }
    }))
}

pub fn store_access_token(cache: &CloudAuthCache, access_token: String, expires_in: i64) -> Result<(), AppError> {
    let mut slot = cache.0.lock().map_err(|_| AppError::io("cloud auth cache lock poisoned"))?;
    *slot = Some(CachedToken {
        access_token,
        expires_at: chrono::Utc::now().timestamp() + expires_in.max(60),
    });
    Ok(())
}

pub async fn connect(app: &AppHandle, root: &Path, cache: &CloudAuthCache) -> Result<String, AppError> {
    let client = load_client(root)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let port = listener.local_addr()?.port();
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let state = random_token(32);
    let verifier = random_token(64);
    let challenge = pkce_challenge(&verifier);

    let mut auth = Url::parse(AUTH_URL).map_err(|err| AppError::io(err.to_string()))?;
    auth.query_pairs_mut()
        .append_pair("client_id", &client.client_id)
        .append_pair("redirect_uri", &redirect)
        .append_pair("response_type", "code")
        .append_pair("scope", SCOPE)
        .append_pair("access_type", "offline")
        .append_pair("prompt", "select_account consent")
        .append_pair("state", &state)
        .append_pair("code_challenge", &challenge)
        .append_pair("code_challenge_method", "S256");

    app.opener()
        .open_url(auth.as_str(), None::<&str>)
        .map_err(|err| AppError::io(err.to_string()))?;

    let expected_state = state.clone();
    let code = tauri::async_runtime::spawn_blocking(move || wait_for_callback(listener, &expected_state))
        .await
        .map_err(|err| AppError::io(err.to_string()))??;

    let token = exchange_code(&client, &code, &verifier, &redirect).await?;
    let refresh = token.refresh_token.ok_or_else(|| {
        AppError::validation("Google did not return a refresh token. Disconnect PulmoEMR in the Google account and connect again.")
    })?;
    store_refresh_token(&refresh)?;
    store_access_token(cache, token.access_token.clone(), token.expires_in.unwrap_or(3600))?;
    fetch_email(&token.access_token).await
}

pub async fn access_token(root: &Path, cache: &CloudAuthCache) -> Result<String, AppError> {
    if let Some(token) = cached_access_token(cache)? {
        return Ok(token);
    }
    let refresh = read_refresh_token()?.ok_or_else(|| AppError::validation("Google Drive is not connected."))?;
    let client = load_client(root)?;
    let http = reqwest::Client::new();
    let response = http
        .post(TOKEN_URL)
        .form(&[
            ("client_id", client.client_id.as_str()),
            ("client_secret", client.client_secret.as_str()),
            ("refresh_token", refresh.as_str()),
            ("grant_type", "refresh_token"),
        ])
        .send()
        .await
        .map_err(|err| AppError::io(err.to_string()))?;
    if !response.status().is_success() {
        let body = response.text().await.unwrap_or_default();
        if body.contains("invalid_grant") {
            return Err(AppError::validation("invalid_grant"));
        }
        return Err(AppError::io(format!("Google token refresh failed: {body}")));
    }
    let token: TokenResponse = response.json().await.map_err(|err| AppError::io(err.to_string()))?;
    store_access_token(cache, token.access_token.clone(), token.expires_in.unwrap_or(3600))?;
    Ok(token.access_token)
}

pub async fn revoke_refresh_token() {
    let Ok(Some(token)) = read_refresh_token() else {
        return;
    };
    let http = reqwest::Client::new();
    let _ = http.post(REVOKE_URL).form(&[("token", token.as_str())]).send().await;
}

async fn exchange_code(
    client: &OAuthClient,
    code: &str,
    verifier: &str,
    redirect: &str,
) -> Result<TokenResponse, AppError> {
    let http = reqwest::Client::new();
    let response = http
        .post(TOKEN_URL)
        .form(&[
            ("code", code),
            ("client_id", client.client_id.as_str()),
            ("client_secret", client.client_secret.as_str()),
            ("redirect_uri", redirect),
            ("grant_type", "authorization_code"),
            ("code_verifier", verifier),
        ])
        .send()
        .await
        .map_err(|err| AppError::io(err.to_string()))?;
    if !response.status().is_success() {
        let body = response.text().await.unwrap_or_default();
        let parsed: TokenError = serde_json::from_str(&body).unwrap_or(TokenError { error: None });
        return Err(AppError::validation(format!(
            "Google sign-in failed{}",
            parsed.error.map(|value| format!(": {value}")).unwrap_or_default()
        )));
    }
    response.json().await.map_err(|err| AppError::io(err.to_string()))
}

async fn fetch_email(access_token: &str) -> Result<String, AppError> {
    let http = reqwest::Client::new();
    let response = http
        .get(USERINFO_URL)
        .bearer_auth(access_token)
        .send()
        .await
        .map_err(|err| AppError::io(err.to_string()))?;
    if !response.status().is_success() {
        return Err(AppError::io("Could not read the Google account email"));
    }
    let info: UserInfo = response.json().await.map_err(|err| AppError::io(err.to_string()))?;
    info.email
        .filter(|email| !email.trim().is_empty())
        .ok_or_else(|| AppError::validation("Google did not return an account email"))
}

fn wait_for_callback(listener: TcpListener, expected_state: &str) -> Result<String, AppError> {
    listener.set_nonblocking(true)?;
    let deadline = Instant::now() + Duration::from_secs(180);
    loop {
        if Instant::now() > deadline {
            return Err(AppError::validation("Google sign-in timed out. Try Connect again."));
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                stream.set_nonblocking(false)?;
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut buf = [0u8; 8192];
                let read = stream.read(&mut buf).unwrap_or(0);
                let request = String::from_utf8_lossy(&buf[..read]);
                let path = request.lines().next().and_then(|line| line.split_whitespace().nth(1)).unwrap_or("/");
                if !path.starts_with("/callback") {
                    let _ = write_http(&mut stream, "404 Not Found", "Not found");
                    continue;
                }
                let url = Url::parse(&format!("http://127.0.0.1{path}")).map_err(|err| AppError::io(err.to_string()))?;
                if let Some(error) = url.query_pairs().find(|(key, _)| key == "error").map(|(_, value)| value.into_owned()) {
                    let _ = write_http(&mut stream, "200 OK", "Google Drive connection was cancelled. You can close this tab.");
                    return Err(AppError::validation(format!("Google sign-in was cancelled ({error}).")));
                }
                let state = url.query_pairs().find(|(key, _)| key == "state").map(|(_, value)| value.into_owned());
                let code = url.query_pairs().find(|(key, _)| key == "code").map(|(_, value)| value.into_owned());
                if state.as_deref() != Some(expected_state) {
                    let _ = write_http(&mut stream, "400 Bad Request", "Sign-in state did not match. You can close this tab.");
                    return Err(AppError::validation("Google sign-in state did not match. Try Connect again."));
                }
                let Some(code) = code.filter(|value| !value.is_empty()) else {
                    let _ = write_http(&mut stream, "400 Bad Request", "Google did not return an authorization code.");
                    return Err(AppError::validation("Google did not return an authorization code."));
                };
                let _ = write_http(
                    &mut stream,
                    "200 OK",
                    "Google Drive connected to PulmoEMR — you can close this tab",
                );
                return Ok(code);
            }
            Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(err) => return Err(err.into()),
        }
    }
}

fn write_http(stream: &mut std::net::TcpStream, status: &str, body: &str) -> std::io::Result<()> {
    let html = format!(
        "<!doctype html><html><body style=\"font-family:Segoe UI,sans-serif;padding:24px;color:#0f172a\"><p>{body}</p></body></html>"
    );
    let response = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
        html.len()
    );
    stream.write_all(response.as_bytes())
}

fn random_token(len: usize) -> String {
    const CHARSET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~";
    let mut bytes = vec![0u8; len];
    rand::thread_rng().fill_bytes(&mut bytes);
    bytes.iter().map(|byte| CHARSET[(*byte as usize) % CHARSET.len()] as char).collect()
}

fn pkce_challenge(verifier: &str) -> String {
    let digest = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

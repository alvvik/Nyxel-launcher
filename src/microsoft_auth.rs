use crate::events::{LauncherEvent, LogLevel};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use std::env;
use std::fmt;
use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use base64::{
    engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD},
    Engine as _,
};
use rand::RngCore;
use sha2::{Digest, Sha256};

const AUTH_BASE_URL: &str = "https://login.microsoftonline.com";
const OAUTH_SCOPE: &str = "XboxLive.signin offline_access";

const SUCCESS_HTML: &str = r#"<!DOCTYPE html>
<html lang="pl">
<head>
  <meta charset="utf-8" />
  <title>Nyxel Launcher</title>
  <style>
    * { box-sizing: border-box; margin: 0; padding: 0; }
    body {
      font-family: system-ui, -apple-system, sans-serif;
      background: #14141b;
      color: #e6e6f0;
      display: flex;
      align-items: center;
      justify-content: center;
      height: 100vh;
    }
    .card {
      background: #1e1e2a;
      border: 1px solid #2e2e42;
      border-radius: 16px;
      padding: 36px 44px;
      text-align: center;
      max-width: 420px;
      box-shadow: 0 20px 40px rgba(0,0,0,0.45);
    }
    .icon {
      width: 52px;
      height: 52px;
      margin: 0 auto 18px;
      border-radius: 50%;
      background: rgba(74, 222, 128, 0.15);
      color: #4ade80;
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 26px;
    }
    h1 { font-size: 20px; margin-bottom: 8px; }
    p { font-size: 14px; color: #9a9ab3; line-height: 1.5; }
  </style>
</head>
<body>
  <div class="card">
    <div class="icon">✓</div>
    <h1>Zalogowano pomyślnie</h1>
    <p>Możesz już zamknąć tę kartę i wrócić do <strong>Nyxel Launcher</strong>.</p>
  </div>
</body>
</html>"#;

fn error_html(message: &str) -> String {
    let escaped = message
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;");

    format!(
        r#"<!DOCTYPE html>
<html lang="pl">
<head>
  <meta charset="utf-8" />
  <title>Nyxel Launcher — Błąd</title>
  <style>
    * {{ box-sizing: border-box; margin: 0; padding: 0; }}
    body {{
      font-family: system-ui, -apple-system, sans-serif;
      background: #14141b;
      color: #e6e6f0;
      display: flex;
      align-items: center;
      justify-content: center;
      height: 100vh;
    }}
    .card {{
      background: #1e1e2a;
      border: 1px solid #422e36;
      border-radius: 16px;
      padding: 36px 44px;
      text-align: center;
      max-width: 460px;
      box-shadow: 0 20px 40px rgba(0,0,0,0.45);
    }}
    .icon {{
      width: 52px;
      height: 52px;
      margin: 0 auto 18px;
      border-radius: 50%;
      background: rgba(248, 113, 113, 0.15);
      color: #f87171;
      display: flex;
      align-items: center;
      justify-content: center;
      font-size: 26px;
    }}
    h1 {{ font-size: 20px; margin-bottom: 8px; }}
    p {{ font-size: 14px; color: #b4a8b0; line-height: 1.5; word-break: break-word; }}
  </style>
</head>
<body>
  <div class="card">
    <div class="icon">!</div>
    <h1>Logowanie nieudane</h1>
    <p>{escaped}</p>
  </div>
</body>
</html>"#
    )
}

#[derive(Clone, Debug)]
pub(crate) struct MinecraftAuthData {
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: &'static str,
}

#[allow(dead_code)]
impl MinecraftAuthData {
    /// Builds an offline (legacy) auth entry for local/dev testing.
    /// The UUID is deterministic: SHA-256("OfflinePlayer:<username>") truncated
    /// to 16 bytes, formatted as a 32-hex UUID without dashes (Minecraft format).
    pub fn offline(username: &str) -> Self {
        let input = format!("OfflinePlayer:{username}");
        let hash = Sha256::digest(input.as_bytes());
        let mut digest = [0u8; 16];
        digest.copy_from_slice(&hash[..16]);
        digest[6] = (digest[6] & 0x0f) | 0x30; // version 3
        digest[8] = (digest[8] & 0x3f) | 0x80; // RFC 4122 variant
        let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
        Self {
            username: username.to_string(),
            uuid: hex,
            access_token: "0".to_string(),
            user_type: "legacy",
        }
    }
}

#[derive(Debug, Deserialize)]
struct OAuthTokenResponse {
    access_token: String,
    refresh_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct DisplayClaims {
    xui: Vec<Xui>,
}

#[derive(Debug, Deserialize)]
struct Xui {
    uhs: String,
}

#[derive(Debug, Deserialize)]
struct MinecraftProfileResponse {
    id: String,
    name: String,
}

#[derive(Serialize, Deserialize)]
struct MsTokenCache {
    refresh_token: String,
}

#[derive(Debug)]
pub(crate) enum AuthError {
    Cancelled,
    Http(String),
    Protocol(String),
}

impl fmt::Display for AuthError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AuthError::Cancelled => write!(f, "cancelled"),
            AuthError::Http(s) | AuthError::Protocol(s) => write!(f, "{s}"),
        }
    }
}

impl From<reqwest::Error> for AuthError {
    fn from(value: reqwest::Error) -> Self {
        AuthError::Http(value.to_string())
    }
}

#[allow(dead_code)]
fn jwt_claim_preview(access_token: &str) -> Option<String> {
    let parts: Vec<&str> = access_token.split('.').collect();
    if parts.len() < 2 {
        return None;
    }

    let payload_b64 = parts[1];
    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload_b64)
        .or_else(|_| URL_SAFE.decode(payload_b64))
        .ok()?;
    let payload_str = std::str::from_utf8(&payload_bytes).ok()?;
    let v: serde_json::Value = serde_json::from_str(payload_str).ok()?;

    let aud = v.get("aud").and_then(|x| x.as_str()).unwrap_or("<no aud>");
    let iss = v.get("iss").and_then(|x| x.as_str()).unwrap_or("<no iss>");
    let scp = v.get("scp").and_then(|x| x.as_str()).unwrap_or("<no scp>");

    Some(format!("aud={aud}, iss={iss}, scp={scp}"))
}

fn map_err(e: AuthError) -> String {
    e.to_string()
}

fn resolve_client_id() -> String {
    env::var("NYXEL_MS_CLIENT_ID")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_CLIENT_ID.to_string())
}

const DEFAULT_CLIENT_ID: &str = "870f572d-0182-4127-9ea2-c828be8deb36";

fn cache_path(root_dir: &Path) -> PathBuf {
    root_dir.join("ms_tokens.json")
}

fn load_cache(root_dir: &Path) -> Option<MsTokenCache> {
    let path = cache_path(root_dir);
    if !path.exists() {
        return None;
    }
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn save_cache(root_dir: &Path, cache: &MsTokenCache) -> Result<(), String> {
    let path = cache_path(root_dir);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp_path = path.with_extension("json.tmp");
    let data = serde_json::to_string_pretty(cache).map_err(|e| e.to_string())?;
    fs::write(&tmp_path, data).map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, &path).map_err(|e| e.to_string())?;
    Ok(())
}

fn pkce_verifier() -> String {
    let mut bytes = [0u8; 32];
    rand::thread_rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

fn pkce_challenge(verifier: &str) -> String {
    let hash = Sha256::digest(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(hash)
}

fn encode_query_component(s: &str) -> String {
    urlencoding::encode(s).into_owned()
}

fn send_http_response(
    stream: &mut std::net::TcpStream,
    status: &str,
    content_type: &str,
    body: &str,
) {
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

fn wait_for_auth_code(
    listener: &TcpListener,
    cancel: &AtomicBool,
    expected_state: &str,
) -> Result<String, AuthError> {
    listener
        .set_nonblocking(true)
        .map_err(|e| AuthError::Protocol(e.to_string()))?;

    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(AuthError::Cancelled);
        }

        match listener.accept() {
            Ok((mut stream, _addr)) => {
                let mut buf = [0u8; 8192];
                let n = stream
                    .read(&mut buf)
                    .map_err(|e| AuthError::Protocol(e.to_string()))?;
                let req = String::from_utf8_lossy(&buf[..n]);

                let first_line = req.lines().next().unwrap_or("");
                let mut parts = first_line.split_whitespace();
                let method = parts.next().unwrap_or("");
                let target = parts.next().unwrap_or("");

                if method != "GET" {
                    send_http_response(
                        &mut stream,
                        "405 Method Not Allowed",
                        "text/plain; charset=utf-8",
                        "Method not allowed",
                    );
                    continue;
                }

                let path_only = target.split('?').next().unwrap_or("");
                if path_only == "/favicon.ico" {
                    send_http_response(&mut stream, "204 No Content", "text/plain", "");
                    continue;
                }
                if path_only != "/auth/callback" {
                    send_http_response(&mut stream, "404 Not Found", "text/plain", "Not found");
                    continue;
                }

                let code = extract_query_param_optional(target, "code");
                let state = extract_query_param_optional(target, "state");

                if code.is_none() {
                    let err = extract_query_param_optional(target, "error");
                    let desc = extract_query_param_optional(target, "error_description");

                    let msg = match (err, desc) {
                        (Some(e), Some(d)) => format!("Microsoft auth error: {e}: {d}"),
                        (Some(e), None) => format!("Microsoft auth error: {e}"),
                        (None, Some(d)) => format!("Microsoft auth failed: {d}"),
                        (None, None) => "Microsoft auth failed (missing code)".to_string(),
                    };

                    let body = error_html(&msg);
                    send_http_response(
                        &mut stream,
                        "400 Bad Request",
                        "text/html; charset=utf-8",
                        &body,
                    );
                    return Err(AuthError::Protocol(msg));
                }

                let code = code.unwrap();
                let state =
                    state.ok_or_else(|| AuthError::Protocol("Missing auth state".to_string()))?;

                if state != expected_state {
                    let msg = "Invalid auth state";
                    let body = error_html(msg);
                    send_http_response(
                        &mut stream,
                        "400 Bad Request",
                        "text/html; charset=utf-8",
                        &body,
                    );
                    return Err(AuthError::Protocol(msg.to_string()));
                }

                send_http_response(
                    &mut stream,
                    "200 OK",
                    "text/html; charset=utf-8",
                    SUCCESS_HTML,
                );
                return Ok(code);
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            }
            Err(e) => return Err(AuthError::Protocol(e.to_string())),
        }
    }
}

fn extract_query_param(target: &str, key: &str) -> Result<String, AuthError> {
    let qpos = target
        .find('?')
        .ok_or_else(|| AuthError::Protocol("No query".to_string()))?;
    let query = &target[qpos + 1..];

    for pair in query.split('&') {
        let mut kv = pair.splitn(2, '=');
        let k = kv.next().unwrap_or("");
        let v = kv.next().unwrap_or("");
        if k == key {
            return urlencoding::decode(v)
                .map(|cow| cow.into_owned())
                .map_err(|e| AuthError::Protocol(e.to_string()));
        }
    }

    Err(AuthError::Protocol(format!("Missing query param: {key}")))
}

fn extract_query_param_optional(target: &str, key: &str) -> Option<String> {
    extract_query_param(target, key).ok()
}

fn read_error_body(resp: reqwest::blocking::Response) -> String {
    let status = resp.status();
    let content_type = resp
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("<no content-type>")
        .to_string();
    let text = resp
        .text()
        .unwrap_or_else(|_| "<unreadable body>".to_string());
    let preview: String = text.chars().take(400).collect();
    format!("HTTP {status} ({content_type}): {preview}")
}

fn exchange_code_for_tokens(
    client: &Client,
    tenant_id: &str,
    client_id: &str,
    redirect_uri: &str,
    code: &str,
    code_verifier: &str,
) -> Result<OAuthTokenResponse, AuthError> {
    let url = format!("{AUTH_BASE_URL}/{tenant_id}/oauth2/v2.0/token");

    let params = [
        ("client_id", client_id),
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("code_verifier", code_verifier),
        ("scope", OAUTH_SCOPE),
    ];

    let resp = client.post(&url).form(&params).send()?;
    if !resp.status().is_success() {
        return Err(AuthError::Protocol(format!(
            "Token exchange failed: {}",
            read_error_body(resp)
        )));
    }

    Ok(resp.json::<OAuthTokenResponse>()?)
}

fn refresh_access_token(
    client: &Client,
    tenant_id: &str,
    client_id: &str,
    refresh_token: &str,
) -> Result<OAuthTokenResponse, AuthError> {
    let url = format!("{AUTH_BASE_URL}/{tenant_id}/oauth2/v2.0/token");

    let params = [
        ("client_id", client_id),
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("scope", OAUTH_SCOPE),
    ];

    let resp = client.post(&url).form(&params).send()?;
    if !resp.status().is_success() {
        return Err(AuthError::Protocol(format!(
            "Refresh failed: {}",
            read_error_body(resp)
        )));
    }

    Ok(resp.json::<OAuthTokenResponse>()?)
}

fn xbl_auth(client: &Client, ms_access_token: &str) -> Result<String, AuthError> {
    let url = "https://user.auth.xboxlive.com/user/authenticate";
    let body = serde_json::json!({
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT",
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={ms_access_token}")
        }
    });

    let resp = client.post(url).json(&body).send()?;
    if !resp.status().is_success() {
        let ms_dots = ms_access_token.matches('.').count();
        let ms_len = ms_access_token.len();
        let ms_prefix: String = ms_access_token.chars().take(24).collect();
        let ms_claims = jwt_claim_preview(ms_access_token)
            .unwrap_or_else(|| "<claims unavailable>".to_string());

        return Err(AuthError::Protocol(format!(
            "XBL auth failed: {}. MS token shape: dots={ms_dots}, len={ms_len}, prefix={ms_prefix}. MS JWT claims: {ms_claims}",
            read_error_body(resp)
        )));
    }

    #[derive(Deserialize)]
    struct Resp {
        #[serde(rename = "Token")]
        token: String,
    }

    let r = resp.json::<Resp>()?;
    Ok(r.token)
}

fn xsts_auth(client: &Client, xbox_token: &str) -> Result<(String, String), AuthError> {
    let url = "https://xsts.auth.xboxlive.com/xsts/authorize";
    let body = serde_json::json!({
        "RelyingParty": "rp://api.minecraftservices.com/",
        "TokenType": "JWT",
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbox_token]
        }
    });

    let resp = client.post(url).json(&body).send()?;
    if !resp.status().is_success() {
        return Err(AuthError::Protocol(format!(
            "XSTS auth failed: {}",
            read_error_body(resp)
        )));
    }

    #[derive(Deserialize)]
    struct Resp {
        #[serde(rename = "Token")]
        token: String,
        #[serde(rename = "DisplayClaims")]
        display_claims: DisplayClaims,
    }

    let r = resp.json::<Resp>()?;
    let uhs = r
        .display_claims
        .xui
        .first()
        .ok_or_else(|| AuthError::Protocol("Missing xui[0] uhs".to_string()))?
        .uhs
        .clone();

    Ok((r.token, uhs))
}

fn minecraft_login(client: &Client, xsts_token: &str, uhs: &str) -> Result<String, AuthError> {
    let url = "https://api.minecraftservices.com/authentication/login_with_xbox";
    let identity_token = format!("XBL3.0 x={uhs};{xsts_token}");

    let body = serde_json::json!({
        "identityToken": identity_token
    });

    let resp = client.post(url).json(&body).send()?;
    if !resp.status().is_success() {
        return Err(AuthError::Protocol(format!(
            "Minecraft login failed: {}",
            read_error_body(resp)
        )));
    }

    #[derive(Deserialize)]
    struct Resp {
        access_token: String,
    }

    let r = resp.json::<Resp>()?;
    Ok(r.access_token)
}

fn minecraft_profile(
    client: &Client,
    mc_access_token: &str,
) -> Result<(String, String), AuthError> {
    let url = "https://api.minecraftservices.com/minecraft/profile";

    let resp = client.get(url).bearer_auth(mc_access_token).send()?;
    if !resp.status().is_success() {
        return Err(AuthError::Protocol(format!(
            "Minecraft profile failed: {}",
            read_error_body(resp)
        )));
    }

    let raw = resp.json::<MinecraftProfileResponse>()?;
    Ok((raw.name, raw.id))
}

fn interactive_microsoft_login(
    client: &Client,
    tenant_id: &str,
    client_id: &str,
    redirect_uri: &str,
    root_dir: &Path,
    cancel: &AtomicBool,
    event_cb: &impl Fn(LauncherEvent),
) -> Result<OAuthTokenResponse, AuthError> {
    event_cb(LauncherEvent::Log {
        level: LogLevel::Info,
        message: "Logowanie Microsoft: otwieram przeglądarkę...".to_string(),
    });

    let listener = TcpListener::bind("127.0.0.1:53212")
        .map_err(|e| AuthError::Protocol(format!("Cannot bind redirect listener: {e}")))?;

    event_cb(LauncherEvent::Log {
        level: LogLevel::Info,
        message: "Oczekuję na callback OAuth na http://127.0.0.1:53212/auth/callback..."
            .to_string(),
    });

    let code_verifier = pkce_verifier();
    let code_challenge = pkce_challenge(&code_verifier);
    let state: String = {
        let mut bytes = [0u8; 16];
        rand::thread_rng().fill_bytes(&mut bytes);
        URL_SAFE_NO_PAD.encode(bytes)
    };

    let auth_url = format!(
        "{AUTH_BASE_URL}/{tenant_id}/oauth2/v2.0/authorize?client_id={client_id}&response_type=code&redirect_uri={redirect_uri_enc}&response_mode=query&scope={scope_enc}&state={state_enc}&code_challenge={challenge_enc}&code_challenge_method=S256",
        redirect_uri_enc = encode_query_component(redirect_uri),
        scope_enc = encode_query_component(OAUTH_SCOPE),
        state_enc = encode_query_component(&state),
        challenge_enc = encode_query_component(&code_challenge),
    );

    let _ = webbrowser::open(&auth_url);

    let code = wait_for_auth_code(&listener, cancel, &state)?;

    if cancel.load(Ordering::Relaxed) {
        return Err(AuthError::Cancelled);
    }

    let tokens = exchange_code_for_tokens(
        client,
        tenant_id,
        client_id,
        redirect_uri,
        &code,
        &code_verifier,
    )?;

    if let Some(refresh) = &tokens.refresh_token {
        let cache = MsTokenCache {
            refresh_token: refresh.clone(),
        };
        let _ = save_cache(root_dir, &cache);
    }

    Ok(tokens)
}

pub(crate) fn get_minecraft_auth(
    root_dir: &Path,
    cancel: &AtomicBool,
    event_cb: &impl Fn(LauncherEvent),
) -> Result<MinecraftAuthData, String> {
    let tenant_id = "consumers";
    let client_id = resolve_client_id();
    let redirect_uri = "http://127.0.0.1:53212/auth/callback";

    let client = Client::new();

    if cancel.load(Ordering::Relaxed) {
        return Err("cancelled".to_string());
    }

    let tokens = if let Some(cache) = load_cache(root_dir) {
        event_cb(LauncherEvent::Log {
            level: LogLevel::Info,
            message: "Odświeżam token Microsoft...".to_string(),
        });
        match refresh_access_token(&client, tenant_id, &client_id, &cache.refresh_token) {
            Ok(t) => t,
            Err(e) => {
                event_cb(LauncherEvent::Log {
                    level: LogLevel::Warn,
                    message: format!("Refresh nieudany, logowanie ponownie: {e}"),
                });
                interactive_microsoft_login(
                    &client,
                    tenant_id,
                    &client_id,
                    redirect_uri,
                    root_dir,
                    cancel,
                    event_cb,
                )
                .map_err(map_err)?
            }
        }
    } else {
        interactive_microsoft_login(
            &client,
            tenant_id,
            &client_id,
            redirect_uri,
            root_dir,
            cancel,
            event_cb,
        )
        .map_err(map_err)?
    };

    if let Some(refresh) = &tokens.refresh_token {
        let cache = MsTokenCache {
            refresh_token: refresh.clone(),
        };
        let _ = save_cache(root_dir, &cache);
    }

    event_cb(LauncherEvent::Log {
        level: LogLevel::Info,
        message: "Wymiana tokenów (Xbox Live -> XSTS -> Minecraft)...".to_string(),
    });

    let xbl_token = xbl_auth(&client, &tokens.access_token).map_err(map_err)?;
    let (xsts_token, uhs) = xsts_auth(&client, &xbl_token).map_err(map_err)?;
    let mc_access_token = minecraft_login(&client, &xsts_token, &uhs).map_err(map_err)?;
    let (username, uuid) = minecraft_profile(&client, &mc_access_token).map_err(map_err)?;

    Ok(MinecraftAuthData {
        username,
        uuid,
        access_token: mc_access_token,
        user_type: "msa",
    })
}

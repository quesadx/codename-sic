//! PKCE authorization-code flow with a loopback redirect and Google endpoints.
//!
//! The flow is deliberately small: bind one loopback port, open the system browser,
//! accept exactly one matching callback, then exchange the code. Tokens never appear in
//! `Debug`, errors or settings. D-0033 records the scopes and token policy.

use std::fmt;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use jiff::{SignedDuration, Timestamp};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use ring::rand::SystemRandom;
use ring::{digest, rand::SecureRandom};

/// Google's authorization endpoint.
pub const GOOGLE_AUTHORIZE_ENDPOINT: &str = "https://accounts.google.com/o/oauth2/v2/auth";
/// Google's token endpoint.
pub const GOOGLE_TOKEN_ENDPOINT: &str = "https://oauth2.googleapis.com/token";
/// Non-sensitive scope: files the app creates or the user picks for it.
pub const GOOGLE_SCOPE: &str = "https://www.googleapis.com/auth/drive.file";

const CALLBACK_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const REFRESH_MARGIN_SECONDS: i64 = 60;
/// Percent-encode everything except RFC 3986 unreserved characters.
const QUERY_VALUE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// A token response. `Debug` redacts both token values.
#[derive(Clone, PartialEq, Eq)]
pub struct OAuthToken {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_at: Timestamp,
}

impl OAuthToken {
    /// True when the access token is expired or within a minute of expiry.
    pub fn needs_refresh(&self, now: Timestamp) -> bool {
        self.expires_at.as_second() - now.as_second() <= REFRESH_MARGIN_SECONDS
    }
}

impl fmt::Debug for OAuthToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("OAuthToken")
            .field("access_token", &"***")
            .field("refresh_token", &self.refresh_token.as_ref().map(|_| "***"))
            .field("expires_at", &self.expires_at)
            .finish()
    }
}

/// The provider-specific parts of the flow.
pub trait OAuthProvider {
    fn authorize_url(&self, redirect_uri: &str, code_challenge: &str, state: &str) -> String;
    fn exchange(
        &self,
        code: &str,
        redirect_uri: &str,
        code_verifier: &str,
    ) -> Result<OAuthToken, OAuthError>;
    fn refresh(&self, refresh_token: &str) -> Result<OAuthToken, OAuthError>;
}

#[derive(Debug, thiserror::Error)]
pub enum OAuthError {
    #[error("cannot use system randomness: {0}")]
    Random(String),
    #[error("cannot bind the loopback callback listener: {0}")]
    Listener(String),
    #[error("cannot open a browser ({reason}); authorization URL: {url}")]
    BrowserUnavailable { url: String, reason: String },
    #[error("authorization timed out after {seconds} seconds")]
    Timeout { seconds: u64 },
    #[error("the authorization callback did not match this request; nothing was stored")]
    StateMismatch,
    #[error("authorization was denied: {0}")]
    Denied(String),
    #[error("invalid authorization callback: {0}")]
    Callback(String),
    #[error("the PKCE verifier must be 43-128 unreserved characters")]
    InvalidVerifier,
    #[error("the token endpoint rejected the request: {0}")]
    Token(String),
    #[error("the refresh token was rejected; authorize again")]
    InvalidGrant,
}

/// A verifier and its S256 challenge.
pub struct Pkce {
    verifier: String,
    challenge: String,
}

impl fmt::Debug for Pkce {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Pkce")
            .field("challenge", &self.challenge)
            .finish()
    }
}

impl Pkce {
    /// A fresh 32-byte verifier (43 base64url characters).
    pub fn generate() -> Result<Self, OAuthError> {
        Self::from_verifier(&random_base64url(32)?)
    }

    /// Build from an existing verifier, validating the RFC 7636 alphabet and length.
    pub fn from_verifier(verifier: &str) -> Result<Self, OAuthError> {
        let valid = (43..=128).contains(&verifier.len())
            && verifier.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
            });
        if !valid {
            return Err(OAuthError::InvalidVerifier);
        }
        let digest = digest::digest(&digest::SHA256, verifier.as_bytes());
        Ok(Self {
            verifier: verifier.to_owned(),
            challenge: base64url(digest.as_ref()),
        })
    }

    pub fn challenge(&self) -> &str {
        &self.challenge
    }

    fn verifier(&self) -> &str {
        &self.verifier
    }
}

/// Google authorization-code provider with an optional client secret.
pub struct GoogleOAuth {
    client_id: String,
    client_secret: Option<String>,
    authorize_endpoint: String,
    token_endpoint: String,
}

impl GoogleOAuth {
    pub fn new(client_id: &str, client_secret: Option<&str>) -> Self {
        Self {
            client_id: client_id.to_owned(),
            client_secret: client_secret.map(str::to_owned),
            authorize_endpoint: GOOGLE_AUTHORIZE_ENDPOINT.to_owned(),
            token_endpoint: GOOGLE_TOKEN_ENDPOINT.to_owned(),
        }
    }

    /// Override both endpoints, for tests and self-hosted token services.
    pub fn with_endpoints(mut self, authorize: &str, token: &str) -> Self {
        self.authorize_endpoint = authorize.to_owned();
        self.token_endpoint = token.to_owned();
        self
    }

    fn request_token(&self, form: &str) -> Result<OAuthToken, OAuthError> {
        crate::crypto::install_ring_provider();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| {
                OAuthError::Token(format!("cannot start the token runtime: {error}"))
            })?;
        let (status, body) = runtime.block_on(async {
            let client = reqwest::Client::builder()
                .tls_backend_rustls()
                .connect_timeout(Duration::from_secs(10))
                .timeout(Duration::from_secs(30))
                .build()
                .map_err(|error| OAuthError::Token(error.to_string()))?;
            let response = client
                .post(&self.token_endpoint)
                .header(
                    reqwest::header::CONTENT_TYPE,
                    "application/x-www-form-urlencoded",
                )
                .body(form.to_owned())
                .send()
                .await
                .map_err(|error| OAuthError::Token(error.to_string()))?;
            let status = response.status();
            let body = response
                .text()
                .await
                .map_err(|error| OAuthError::Token(error.to_string()))?;
            Ok::<_, OAuthError>((status, body))
        })?;

        let value: serde_json::Value =
            serde_json::from_str(&body).unwrap_or(serde_json::Value::Null);
        if !status.is_success() {
            let error = value["error"].as_str().unwrap_or("token_request_failed");
            if error == "invalid_grant" {
                return Err(OAuthError::InvalidGrant);
            }
            let description = value["error_description"].as_str().unwrap_or(error);
            return Err(OAuthError::Token(description.to_owned()));
        }
        let access_token = value["access_token"]
            .as_str()
            .ok_or_else(|| OAuthError::Token("the response has no access_token".to_owned()))?;
        let expires_in = value["expires_in"].as_u64().unwrap_or(3600).min(86_400);
        let expires_at = Timestamp::now()
            .checked_add(SignedDuration::from_secs(expires_in as i64))
            .map_err(|error| OAuthError::Token(error.to_string()))?;
        Ok(OAuthToken {
            access_token: access_token.to_owned(),
            refresh_token: value["refresh_token"].as_str().map(str::to_owned),
            expires_at,
        })
    }
}

impl fmt::Debug for GoogleOAuth {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("GoogleOAuth")
            .field("client_id", &self.client_id)
            .field("client_secret", &self.client_secret.as_ref().map(|_| "***"))
            .finish()
    }
}

impl OAuthProvider for GoogleOAuth {
    fn authorize_url(&self, redirect_uri: &str, code_challenge: &str, state: &str) -> String {
        let mut url = format!("{}?", self.authorize_endpoint);
        param(&mut url, "client_id", &self.client_id);
        param(&mut url, "redirect_uri", redirect_uri);
        param(&mut url, "response_type", "code");
        param(&mut url, "scope", GOOGLE_SCOPE);
        param(&mut url, "code_challenge", code_challenge);
        param(&mut url, "code_challenge_method", "S256");
        param(&mut url, "state", state);
        param(&mut url, "access_type", "offline");
        param(&mut url, "prompt", "consent");
        url
    }

    fn exchange(
        &self,
        code: &str,
        redirect_uri: &str,
        code_verifier: &str,
    ) -> Result<OAuthToken, OAuthError> {
        let mut form = String::new();
        param(&mut form, "grant_type", "authorization_code");
        param(&mut form, "code", code);
        param(&mut form, "redirect_uri", redirect_uri);
        param(&mut form, "client_id", &self.client_id);
        param(&mut form, "code_verifier", code_verifier);
        if let Some(secret) = &self.client_secret {
            param(&mut form, "client_secret", secret);
        }
        self.request_token(&form)
    }

    fn refresh(&self, refresh_token: &str) -> Result<OAuthToken, OAuthError> {
        let mut form = String::new();
        param(&mut form, "grant_type", "refresh_token");
        param(&mut form, "refresh_token", refresh_token);
        param(&mut form, "client_id", &self.client_id);
        if let Some(secret) = &self.client_secret {
            param(&mut form, "client_secret", secret);
        }
        self.request_token(&form)
    }
}

/// Run the loopback flow with the default 5-minute timeout and system browser.
pub fn authorize(provider: &dyn OAuthProvider) -> Result<OAuthToken, OAuthError> {
    authorize_with(provider, open_browser, CALLBACK_TIMEOUT)
}

/// Run the loopback flow. `open` receives the authorization URL; when it fails, the URL
/// is returned in the error so the user can see what could not be opened.
pub fn authorize_with(
    provider: &dyn OAuthProvider,
    open: impl FnOnce(&str) -> Result<(), String>,
    timeout: Duration,
) -> Result<OAuthToken, OAuthError> {
    let listener = TcpListener::bind(("127.0.0.1", 0))
        .map_err(|error| OAuthError::Listener(error.to_string()))?;
    listener
        .set_nonblocking(true)
        .map_err(|error| OAuthError::Listener(error.to_string()))?;
    let port = listener
        .local_addr()
        .map_err(|error| OAuthError::Listener(error.to_string()))?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{port}/callback");
    let pkce = Pkce::generate()?;
    let state = random_base64url(32)?;
    let url = provider.authorize_url(&redirect_uri, pkce.challenge(), &state);
    if let Err(reason) = open(&url) {
        return Err(OAuthError::BrowserUnavailable { url, reason });
    }
    let code = wait_for_callback(&listener, &state, timeout)?;
    provider.exchange(&code, &redirect_uri, pkce.verifier())
}

fn wait_for_callback(
    listener: &TcpListener,
    expected_state: &str,
    timeout: Duration,
) -> Result<String, OAuthError> {
    let deadline = Instant::now() + timeout;
    loop {
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_nonblocking(false);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                let request = read_request(&mut stream)?;
                match callback_code(&request, expected_state) {
                    Ok(Some(code)) => {
                        respond(&mut stream, "200 OK", DONE_PAGE);
                        return Ok(code);
                    }
                    Ok(None) => respond(&mut stream, "404 Not Found", NOT_FOUND_PAGE),
                    Err(error) => {
                        respond(&mut stream, "400 Bad Request", FAILED_PAGE);
                        return Err(error);
                    }
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err(OAuthError::Timeout {
                        seconds: timeout.as_secs(),
                    });
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(error) => return Err(OAuthError::Listener(error.to_string())),
        }
    }
}

fn read_request(stream: &mut TcpStream) -> Result<String, OAuthError> {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 1024];
    loop {
        let read = stream
            .read(&mut chunk)
            .map_err(|error| OAuthError::Callback(error.to_string()))?;
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
        if buffer.windows(4).any(|window| window == b"\r\n\r\n") || buffer.len() > 16 * 1024 {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&buffer).into_owned())
}

/// `Ok(None)` means "not the callback path"; the listener keeps waiting.
fn callback_code(request: &str, expected_state: &str) -> Result<Option<String>, OAuthError> {
    let Some(target) = request.lines().next().and_then(request_target) else {
        return Ok(None);
    };
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    if path != "/callback" {
        return Ok(None);
    }
    let params = parse_query(query);
    let state = params
        .iter()
        .find(|(key, _)| key == "state")
        .map(|(_, value)| value.as_str());
    if state != Some(expected_state) {
        return Err(OAuthError::StateMismatch);
    }
    if let Some((_, error)) = params.iter().find(|(key, _)| key == "error") {
        return Err(OAuthError::Denied(error.clone()));
    }
    params
        .iter()
        .find(|(key, _)| key == "code")
        .map(|(_, code)| code.clone())
        .map(Some)
        .ok_or_else(|| OAuthError::Callback("the callback has no code".to_owned()))
}

fn request_target(line: &str) -> Option<&str> {
    let mut parts = line.split_whitespace();
    if parts.next()? != "GET" {
        return None;
    }
    parts.next()
}

fn parse_query(query: &str) -> Vec<(String, String)> {
    query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (
                percent_decode(key),
                percent_decode(&value.replace('+', " ")),
            )
        })
        .collect()
}

fn percent_decode(value: &str) -> String {
    percent_decode_str(value).decode_utf8_lossy().into_owned()
}

fn param(output: &mut String, key: &str, value: &str) {
    if !output.ends_with('?') && !output.is_empty() {
        output.push('&');
    }
    output.push_str(key);
    output.push('=');
    output.push_str(&utf8_percent_encode(value, QUERY_VALUE).to_string());
}

fn respond(stream: &mut TcpStream, status: &str, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\nCache-Control: no-store\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.flush();
}

/// Open the authorization URL with the platform's default browser.
pub fn open_browser(url: &str) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    let mut command = Command::new("xdg-open");
    #[cfg(target_os = "macos")]
    let mut command = Command::new("open");
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = Command::new("cmd");
        command.args(["/C", "start", "", url]);
        command
    };
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        let _ = url;
        return Err("no browser launcher for this platform".to_owned());
    }
    #[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
    {
        #[cfg(not(target_os = "windows"))]
        command.arg(url);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|error| error.to_string())
            .and_then(|status| {
                status
                    .success()
                    .then_some(())
                    .ok_or_else(|| status.to_string())
            })
    }
}

fn random_base64url(bytes: usize) -> Result<String, OAuthError> {
    let mut buffer = vec![0_u8; bytes];
    SystemRandom::new()
        .fill(&mut buffer)
        .map_err(|error| OAuthError::Random(error.to_string()))?;
    Ok(base64url(&buffer))
}

/// Unpadded base64url, RFC 4648 §5.
fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut output = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let first = chunk[0] as u32;
        let second = chunk.get(1).copied().unwrap_or(0) as u32;
        let third = chunk.get(2).copied().unwrap_or(0) as u32;
        let combined = (first << 16) | (second << 8) | third;
        output.push(ALPHABET[(combined >> 18) as usize & 63] as char);
        output.push(ALPHABET[(combined >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            output.push(ALPHABET[(combined >> 6) as usize & 63] as char);
        }
        if chunk.len() > 2 {
            output.push(ALPHABET[combined as usize & 63] as char);
        }
    }
    output
}

const DONE_PAGE: &str =
    "<!doctype html><title>ksic</title><p>Authorization complete. You can close this window.";
const FAILED_PAGE: &str = "<!doctype html><title>ksic</title><p>Authorization failed. You can close this window and try again in ksic.";
const NOT_FOUND_PAGE: &str = "<!doctype html><title>ksic</title><p>Not found.";

#[cfg(test)]
mod tests {
    use std::net::TcpListener as StdListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;

    use super::*;

    struct FakeProvider {
        exchanges: Arc<AtomicUsize>,
    }

    impl OAuthProvider for FakeProvider {
        fn authorize_url(&self, redirect: &str, challenge: &str, state: &str) -> String {
            format!("{redirect}?code_challenge={challenge}&state={state}")
        }

        fn exchange(
            &self,
            code: &str,
            _redirect: &str,
            verifier: &str,
        ) -> Result<OAuthToken, OAuthError> {
            self.exchanges.fetch_add(1, Ordering::SeqCst);
            assert_eq!(code, "good-code");
            assert!(!verifier.is_empty());
            Ok(OAuthToken {
                access_token: "access-value-123".to_owned(),
                refresh_token: Some("refresh-value-456".to_owned()),
                expires_at: Timestamp::now() + SignedDuration::from_secs(3600),
            })
        }

        fn refresh(&self, _refresh_token: &str) -> Result<OAuthToken, OAuthError> {
            unreachable!("the fake flow never refreshes")
        }
    }

    fn fake_provider() -> (FakeProvider, Arc<AtomicUsize>) {
        let exchanges = Arc::new(AtomicUsize::new(0));
        (
            FakeProvider {
                exchanges: exchanges.clone(),
            },
            exchanges,
        )
    }

    fn state_from(url: &str) -> String {
        url.split_once("state=")
            .map(|(_, rest)| rest.split('&').next().unwrap_or_default())
            .expect("state in URL")
            .to_owned()
    }

    fn send_callback(port: u16, query: &str) {
        let Ok(mut stream) = TcpStream::connect(("127.0.0.1", port)) else {
            return;
        };
        let _ = stream.set_write_timeout(Some(Duration::from_secs(5)));
        let _ = write!(
            stream,
            "GET /callback?{query} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n"
        );
        let _ = stream.flush();
        let mut response = String::new();
        let _ = stream.read_to_string(&mut response);
    }

    fn callback_port(url: &str) -> u16 {
        url.split("//")
            .nth(1)
            .and_then(|rest| rest.split('/').next())
            .and_then(|authority| authority.split(':').nth(1))
            .and_then(|port| port.parse().ok())
            .expect("loopback port in authorization URL")
    }

    fn run_with_callback(
        response: &'static str,
        timeout: Duration,
    ) -> (Arc<AtomicUsize>, Result<OAuthToken, OAuthError>) {
        let (provider, exchanges) = fake_provider();
        let opener = move |url: &str| {
            let state = state_from(url);
            let port = callback_port(url);
            thread::spawn(move || send_callback(port, &response.replace("STATE", &state)));
            Ok(())
        };
        let result = authorize_with(&provider, opener, timeout);
        (exchanges, result)
    }

    #[test]
    fn base64url_matches_rfc_4648_vectors() {
        for (input, expected) in [
            ("", ""),
            ("f", "Zg"),
            ("fo", "Zm8"),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg"),
            ("fooba", "Zm9vYmE"),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64url(input.as_bytes()), expected, "{input:?}");
        }
    }

    #[test]
    fn pkce_matches_the_rfc_7636_vector() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        let pkce = Pkce::from_verifier(verifier).expect("vector verifier");
        assert_eq!(
            pkce.challenge(),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert!(!format!("{pkce:?}").contains(verifier));
    }

    #[test]
    fn generated_verifiers_are_unreserved_and_unique() {
        let first = Pkce::generate().expect("first verifier");
        let second = Pkce::generate().expect("second verifier");
        assert_eq!(first.verifier().len(), 43);
        assert_ne!(first.verifier(), second.verifier());
        for byte in first.verifier().bytes() {
            assert!(
                byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~'),
                "{byte}"
            );
        }
        assert!(Pkce::from_verifier("too-short").is_err());
        assert!(Pkce::from_verifier(&"a".repeat(129)).is_err());
        assert!(Pkce::from_verifier(&"a".repeat(128)).is_ok());
    }

    #[test]
    fn google_authorize_url_carries_pkce_state_and_offline_access() {
        let provider = GoogleOAuth::new("client-id", Some("secret"));
        let url =
            provider.authorize_url("http://127.0.0.1:1234/callback", "challenge", "state-token");
        assert!(url.starts_with(GOOGLE_AUTHORIZE_ENDPOINT), "{url}");
        assert!(url.contains("code_challenge=challenge"), "{url}");
        assert!(url.contains("code_challenge_method=S256"), "{url}");
        assert!(url.contains("state=state-token"), "{url}");
        assert!(url.contains("access_type=offline"), "{url}");
        assert!(url.contains("prompt=consent"), "{url}");
        assert!(url.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A1234%2Fcallback"));
        assert!(url.contains("scope=https%3A%2F%2Fwww.googleapis.com%2Fauth%2Fdrive.file"));
        assert!(!format!("{provider:?}").contains("client-secret"));
    }

    #[test]
    fn the_loopback_flow_exchanges_the_code() {
        let (exchanges, result) =
            run_with_callback("code=good-code&state=STATE", Duration::from_secs(5));
        let token = result.expect("token");
        assert_eq!(token.access_token, "access-value-123");
        assert_eq!(token.refresh_token.as_deref(), Some("refresh-value-456"));
        assert_eq!(exchanges.load(Ordering::SeqCst), 1);
        assert!(!format!("{token:?}").contains("access-value-123"));
        assert!(!format!("{token:?}").contains("refresh-value-456"));
    }

    #[test]
    fn the_full_flow_uses_the_local_token_endpoint() {
        let (token_url, server) = token_server(
            "200 OK",
            r#"{"access_token":"e2e-access","refresh_token":"e2e-refresh","expires_in":3600}"#,
        );
        let provider = GoogleOAuth::new("client-id", Some("client-secret"))
            .with_endpoints("http://auth.example/authorize", &token_url);
        let opener = |url: &str| {
            let state = state_from(url);
            let redirect = url
                .split_once("redirect_uri=")
                .and_then(|(_, rest)| rest.split('&').next())
                .map(percent_decode)
                .expect("redirect_uri in the authorization URL");
            let port = callback_port(&redirect);
            thread::spawn(move || {
                send_callback(port, &format!("code=e2e-code&state={state}"));
            });
            Ok(())
        };
        let token =
            authorize_with(&provider, opener, Duration::from_secs(5)).expect("end-to-end token");
        assert_eq!(token.access_token, "e2e-access");
        assert_eq!(token.refresh_token.as_deref(), Some("e2e-refresh"));

        let request = server.join().expect("token server");
        assert!(request.contains("code=e2e-code"), "{request}");
        assert!(request.contains("code_verifier="), "{request}");
    }

    #[test]
    fn a_state_mismatch_leaves_no_token() {
        let (exchanges, result) =
            run_with_callback("code=good-code&state=wrong", Duration::from_secs(5));
        assert!(matches!(result, Err(OAuthError::StateMismatch)));
        assert_eq!(exchanges.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_denial_leaves_no_token() {
        let (exchanges, result) = run_with_callback(
            "error=access_denied&error_description=denied&state=STATE",
            Duration::from_secs(5),
        );
        assert!(matches!(result, Err(OAuthError::Denied(_))));
        assert_eq!(exchanges.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn an_unrelated_request_is_not_the_callback() {
        assert_eq!(
            callback_code("GET /favicon.ico HTTP/1.1\r\n\r\n", "state").expect("ignored"),
            None
        );
        assert!(matches!(
            callback_code("GET /callback?state=other HTTP/1.1\r\n\r\n", "state"),
            Err(OAuthError::StateMismatch)
        ));
        assert!(matches!(
            callback_code("GET /callback HTTP/1.1\r\n\r\n", "state"),
            Err(OAuthError::StateMismatch)
        ));
    }

    #[test]
    fn exactly_one_duplicate_callback_is_processed() {
        let (provider, exchanges) = fake_provider();
        let opener = |url: &str| {
            let state = state_from(url);
            let port = callback_port(url);
            thread::spawn(move || {
                send_callback(port, &format!("code=good-code&state={state}"));
                send_callback(port, &format!("code=good-code&state={state}"));
            });
            Ok(())
        };
        let _ = authorize_with(&provider, opener, Duration::from_secs(5));
        assert_eq!(exchanges.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn a_missing_callback_times_out() {
        let (provider, exchanges) = fake_provider();
        let result = authorize_with(&provider, |_| Ok(()), Duration::from_millis(120));
        assert!(matches!(result, Err(OAuthError::Timeout { .. })));
        assert_eq!(exchanges.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_failed_browser_reports_the_authorization_url() {
        let (provider, _) = fake_provider();
        let result = authorize_with(
            &provider,
            |_| Err("no browser".to_owned()),
            CALLBACK_TIMEOUT,
        );
        match result {
            Err(OAuthError::BrowserUnavailable { url, reason }) => {
                assert_eq!(reason, "no browser");
                assert!(url.contains("code_challenge="), "{url}");
            }
            other => panic!("unexpected result: {other:?}"),
        }
    }

    /// One request, then the server closes. Returns the raw request text.
    fn token_server(status: &str, body: &str) -> (String, thread::JoinHandle<String>) {
        let listener = StdListener::bind(("127.0.0.1", 0)).expect("token listener");
        let address = listener.local_addr().expect("token address");
        let body = body.to_owned();
        let status = status.to_owned();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("token request");
            stream
                .set_read_timeout(Some(Duration::from_secs(5)))
                .expect("read timeout");
            let mut request = Vec::new();
            let mut chunk = [0_u8; 2048];
            loop {
                let read = stream.read(&mut chunk).expect("read token request");
                if read == 0 {
                    break;
                }
                request.extend_from_slice(&chunk[..read]);
                if request.windows(4).any(|window| window == b"\r\n\r\n") {
                    break;
                }
            }
            let response = format!(
                "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream
                .write_all(response.as_bytes())
                .expect("token response");
            String::from_utf8_lossy(&request).into_owned()
        });
        (format!("http://{address}/token"), handle)
    }

    #[test]
    fn exchange_sends_the_code_verifier_and_parses_tokens() {
        let (token_url, server) = token_server(
            "200 OK",
            r#"{"access_token":"new-access","refresh_token":"new-refresh","expires_in":3600}"#,
        );
        let provider = GoogleOAuth::new("client-id", Some("client-secret"))
            .with_endpoints("http://auth.example/authorize", &token_url);
        let token = provider
            .exchange("the-code", "http://127.0.0.1:1234/callback", "the-verifier")
            .expect("exchange");
        assert_eq!(token.access_token, "new-access");
        assert_eq!(token.refresh_token.as_deref(), Some("new-refresh"));
        assert!(!token.needs_refresh(Timestamp::now()));

        let request = server.join().expect("token server");
        assert!(
            request.contains("grant_type=authorization_code"),
            "{request}"
        );
        assert!(request.contains("code=the-code"), "{request}");
        assert!(request.contains("code_verifier=the-verifier"), "{request}");
        assert!(request.contains("client_id=client-id"), "{request}");
        assert!(request.contains("client_secret=client-secret"), "{request}");
        assert!(
            request.contains("redirect_uri=http%3A%2F%2F127.0.0.1%3A1234%2Fcallback"),
            "{request}"
        );
    }

    #[test]
    fn refresh_uses_the_refresh_grant() {
        let (token_url, server) =
            token_server("200 OK", r#"{"access_token":"fresh","expires_in":120}"#);
        let provider = GoogleOAuth::new("client-id", None)
            .with_endpoints("http://auth.example/authorize", &token_url);
        let token = provider.refresh("stored-refresh").expect("refresh");
        assert_eq!(token.access_token, "fresh");
        assert_eq!(token.refresh_token, None);
        assert!(!token.needs_refresh(Timestamp::now()));

        let request = server.join().expect("token server");
        assert!(request.contains("grant_type=refresh_token"), "{request}");
        assert!(
            request.contains("refresh_token=stored-refresh"),
            "{request}"
        );
        assert!(!request.contains("client_secret="), "{request}");
    }

    #[test]
    fn refresh_reports_a_rejected_grant() {
        let (token_url, server) = token_server("400 Bad Request", r#"{"error":"invalid_grant"}"#);
        let provider = GoogleOAuth::new("client-id", None)
            .with_endpoints("http://auth.example/authorize", &token_url);
        let result = provider.refresh("stale");
        assert!(matches!(result, Err(OAuthError::InvalidGrant)));
        server.join().expect("token server");
    }

    #[test]
    fn expiry_has_a_one_minute_margin() {
        let now = Timestamp::now();
        let mut token = OAuthToken {
            access_token: "access-value-123".to_owned(),
            refresh_token: None,
            expires_at: now + SignedDuration::from_secs(59),
        };
        assert!(token.needs_refresh(now));
        assert!(token.needs_refresh(now + SignedDuration::from_secs(1)));
        token.expires_at = now + SignedDuration::from_secs(61);
        assert!(!token.needs_refresh(now));
    }
}

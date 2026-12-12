// Copyright 2026 Muvon Un Limited
//
// Licensed under the Apache License, Version 2.0 (the "License");
// you may not use this file except in compliance with the License.
// You may obtain a copy of the License at
//
//     http://www.apache.org/licenses/LICENSE-2.0
//
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS,
// WITHOUT WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.
// See the License for the specific language governing permissions and
// limitations under the License.

use super::super::NOTHING_LISTENS;
use super::*;

fn test_config() -> OAuthConfig {
	OAuthConfig::new(
		"flow-test-client".to_string(),
		String::new(),
		"https://auth.example.com/oauth/authorize".to_string(),
		"https://auth.example.com/oauth/token".to_string(),
		"http://localhost:34567/oauth/callback".to_string(),
		vec!["read".to_string(), "write".to_string()],
	)
}

fn now_secs() -> u64 {
	SystemTime::now()
		.duration_since(SystemTime::UNIX_EPOCH)
		.unwrap()
		.as_secs()
}

fn query_params(url: &str) -> std::collections::HashMap<String, String> {
	Url::parse(url)
		.unwrap()
		.query_pairs()
		.map(|(k, v)| (k.to_string(), v.to_string()))
		.collect()
}

// ------------------------------------------------------------------
// PKCE + state generation
// ------------------------------------------------------------------

#[test]
fn pkce_pair_has_cryptographic_verifier() {
	let pair = generate_pkce_pair();
	// 64 random bytes, base64url without padding → 86 chars
	assert_eq!(pair.code_verifier.len(), 86);
	let decoded = URL_SAFE_NO_PAD.decode(pair.code_verifier.as_bytes()).unwrap();
	assert_eq!(decoded.len(), PKCE_CODE_VERIFIER_LENGTH);
	// Verifier must be URL-safe (RFC 7636 unreserved charset)
	assert!(pair
		.code_verifier
		.chars()
		.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
}

#[test]
fn pkce_challenge_is_s256_of_verifier() {
	let pair = generate_pkce_pair();
	// SHA-256 digest is 32 bytes → 43 base64url chars
	assert_eq!(pair.code_challenge.len(), 43);
	let decoded = URL_SAFE_NO_PAD.decode(pair.code_challenge.as_bytes()).unwrap();
	assert_eq!(decoded.len(), 32);
	assert_eq!(
		pair.code_challenge,
		URL_SAFE_NO_PAD.encode(Sha256::digest(pair.code_verifier.as_bytes()))
	);
}

#[test]
fn pkce_pairs_are_unique() {
	let a = generate_pkce_pair();
	let b = generate_pkce_pair();
	assert_ne!(a.code_verifier, b.code_verifier);
	assert_ne!(a.code_challenge, b.code_challenge);
}

#[test]
fn generate_state_is_unique_uuid() {
	let a = generate_state();
	let b = generate_state();
	assert!(!a.is_empty());
	assert_ne!(a, b);
	assert!(Uuid::parse_str(&a).is_ok(), "state should be a UUID: {a}");
}

// ------------------------------------------------------------------
// build_authorization_url
// ------------------------------------------------------------------

#[test]
fn build_authorization_url_contains_required_params() {
	let url = build_authorization_url(
		&test_config(),
		"test-challenge",
		"test-state",
		"http://localhost:34567/oauth/callback",
	);
	let parsed = Url::parse(&url).unwrap();
	assert_eq!(parsed.scheme(), "https");
	assert_eq!(parsed.host_str(), Some("auth.example.com"));
	assert_eq!(parsed.path(), "/oauth/authorize");

	let params = query_params(&url);
	assert_eq!(params.get("client_id").unwrap(), "flow-test-client");
	assert_eq!(
		params.get("redirect_uri").unwrap(),
		"http://localhost:34567/oauth/callback"
	);
	assert_eq!(params.get("response_type").unwrap(), "code");
	assert_eq!(params.get("code_challenge").unwrap(), "test-challenge");
	assert_eq!(params.get("code_challenge_method").unwrap(), "S256");
	assert_eq!(params.get("state").unwrap(), "test-state");
	// Scopes are joined with spaces
	assert_eq!(params.get("scope").unwrap(), "read write");
	assert!(!params.contains_key("resource"), "resource omitted when unset");
}

#[test]
fn build_authorization_url_appends_resource_when_set() {
	let mut config = test_config();
	config.resource = Some("https://api.example.com".to_string());
	let url = build_authorization_url(&config, "c", "s", "http://localhost:1/cb");
	let params = query_params(&url);
	assert_eq!(params.get("resource").unwrap(), "https://api.example.com");
}

// ------------------------------------------------------------------
// Token expiry helpers
// ------------------------------------------------------------------

#[test]
fn is_token_expired_past_and_future() {
	let now = now_secs();
	assert!(is_token_expired(now - 3600, 0), "past expiry is expired");
	assert!(is_token_expired(now, 0), "expiring now counts as expired (>=)");
	assert!(
		!is_token_expired(now + 3600, 60),
		"future expiry with small buffer is valid"
	);
}

#[test]
fn is_token_expired_respects_buffer() {
	let now = now_secs();
	// The buffer pulls the effective expiry earlier: now+1000 with a
	// 2000s buffer is already inside the refresh window.
	assert!(is_token_expired(now + 1000, 2000));
	// Far-future expiry stays valid under the same buffer
	assert!(!is_token_expired(now + 10_000, 2000));
}

#[test]
fn seconds_until_expiry_future_and_elapsed() {
	let now = now_secs();
	let remaining = seconds_until_expiry(now + 1000);
	// A second may tick between now_secs() and the call
	assert!((990..=1000).contains(&remaining), "remaining: {remaining}");
	assert_eq!(seconds_until_expiry(now - 1000), 0);
	assert_eq!(seconds_until_expiry(now), 0);
}

// ------------------------------------------------------------------
// OAuthTokenResponse deserialization
// ------------------------------------------------------------------

#[test]
fn token_response_parses_standard_json() {
	let response: OAuthTokenResponse = serde_json::from_str(
		r#"{"access_token":"at","token_type":"Bearer","expires_in":3600,"refresh_token":"rt","scope":["read","write"]}"#,
	)
	.unwrap();
	assert_eq!(response.access_token, "at");
	assert_eq!(response.token_type, "Bearer");
	assert_eq!(response.expires_in, 3600);
	assert_eq!(response.refresh_token.as_deref(), Some("rt"));
	assert_eq!(response.scope, Some(vec!["read".to_string(), "write".to_string()]));
}

#[test]
fn token_response_parses_github_style_defaults() {
	// GitHub omits token_type/expires_in and returns a comma-separated
	// scope string.
	let response: OAuthTokenResponse =
		serde_json::from_str(r#"{"access_token":"gho_at","scope":"repo, user"}"#).unwrap();
	assert_eq!(response.token_type, "");
	assert_eq!(response.expires_in, 0);
	assert_eq!(response.refresh_token, None);
	assert_eq!(response.scope, Some(vec!["repo".to_string(), "user".to_string()]));
}

#[test]
fn token_response_scope_edge_cases() {
	// Absent scope → None
	let absent: OAuthTokenResponse = serde_json::from_str(r#"{"access_token":"at"}"#).unwrap();
	assert_eq!(absent.scope, None);

	// Explicit null → None
	let null: OAuthTokenResponse = serde_json::from_str(r#"{"access_token":"at","scope":null}"#).unwrap();
	assert_eq!(null.scope, None);

	// Comma string: whitespace trimmed, empty segments dropped
	let messy: OAuthTokenResponse = serde_json::from_str(r#"{"access_token":"at","scope":" a , ,b "}"#).unwrap();
	assert_eq!(messy.scope, Some(vec!["a".to_string(), "b".to_string()]));

	// Array with non-string entries: only strings kept
	let mixed: OAuthTokenResponse = serde_json::from_str(r#"{"access_token":"at","scope":["read", 42]}"#).unwrap();
	assert_eq!(mixed.scope, Some(vec!["read".to_string()]));
}

#[test]
fn token_response_requires_access_token() {
	assert!(serde_json::from_str::<OAuthTokenResponse>(r#"{"token_type":"Bearer"}"#).is_err());
}

#[test]
fn oauth_error_response_deserializes() {
	let minimal: OAuthErrorResponse = serde_json::from_str(r#"{"error":"invalid_grant"}"#).unwrap();
	assert_eq!(minimal.error, "invalid_grant");
	assert_eq!(minimal.error_description, None);

	let full: OAuthErrorResponse =
		serde_json::from_str(r#"{"error":"invalid_grant","error_description":"code expired"}"#).unwrap();
	assert_eq!(full.error_description.as_deref(), Some("code expired"));
}

// ------------------------------------------------------------------
// Debug log redaction for token responses
// ------------------------------------------------------------------

#[derive(Clone, Default)]
struct LogBuffer(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

impl std::io::Write for LogBuffer {
	fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
		self.0.lock().unwrap().extend_from_slice(buf);
		Ok(buf.len())
	}

	fn flush(&mut self) -> std::io::Result<()> {
		Ok(())
	}
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for LogBuffer {
	type Writer = LogBuffer;

	fn make_writer(&'a self) -> Self::Writer {
		self.clone()
	}
}

impl LogBuffer {
	fn contents(&self) -> String {
		String::from_utf8_lossy(&self.0.lock().unwrap()).into_owned()
	}
}

#[tokio::test]
async fn exchange_code_for_token_redacts_tokens_in_debug_log() {
	enable_debug_logging();
	let log_buf = LogBuffer::default();
	let subscriber = tracing_subscriber::fmt()
		.with_max_level(tracing::Level::DEBUG)
		.with_ansi(false)
		.with_writer(log_buf.clone())
		.finish();
	let _guard = tracing::subscriber::set_default(subscriber);

	// 1. JSON token response
	let (token_url, json_endpoint) = spawn_token_endpoint(
		"200 OK",
		"application/json",
		r#"{"access_token":"secret-at-json-123","refresh_token":"secret-rt-json-456","id_token":"secret-id-json-789","token_type":"Bearer","expires_in":3600}"#,
	)
	.await;
	let mut oauth_cfg = test_config();
	oauth_cfg.token_url = token_url;

	let tok = exchange_code_for_token(
		&oauth_cfg,
		"auth-code",
		"verifier",
		"http://localhost:34567/oauth/callback",
	)
	.await
	.unwrap();
	assert_eq!(tok.access_token, "secret-at-json-123");
	assert_eq!(tok.refresh_token.as_deref(), Some("secret-rt-json-456"));
	json_endpoint.await.expect("token request served");

	// 2. URL-encoded token response (GitHub-style)
	let (form_url, form_endpoint) = spawn_token_endpoint(
		"200 OK",
		"application/x-www-form-urlencoded",
		"access_token=secret-at-form-123&refresh_token=secret-rt-form-456&token_type=bearer&scope=repo",
	)
	.await;
	oauth_cfg.token_url = form_url;

	let form_tok = exchange_code_for_token(
		&oauth_cfg,
		"auth-code",
		"verifier",
		"http://localhost:34567/oauth/callback",
	)
	.await
	.unwrap();
	assert_eq!(form_tok.access_token, "secret-at-form-123");
	assert_eq!(form_tok.refresh_token.as_deref(), Some("secret-rt-form-456"));
	form_endpoint.await.expect("token request served");

	let logs = log_buf.contents();
	assert!(
		logs.contains("Token exchange response"),
		"expected debug log line, got: {logs}"
	);
	assert!(
		!logs.contains("secret-at-json-123"),
		"JSON access_token leaked in debug log: {logs}"
	);
	assert!(
		!logs.contains("secret-rt-json-456"),
		"JSON refresh_token leaked in debug log: {logs}"
	);
	assert!(
		!logs.contains("secret-id-json-789"),
		"JSON id_token leaked in debug log: {logs}"
	);
	assert!(
		!logs.contains("secret-at-form-123"),
		"form access_token leaked in debug log: {logs}"
	);
	assert!(
		!logs.contains("secret-rt-form-456"),
		"form refresh_token leaked in debug log: {logs}"
	);
	assert!(
		logs.contains("[REDACTED]"),
		"expected [REDACTED] marker in debug log: {logs}"
	);
}

// ------------------------------------------------------------------
// exchange_code_for_token against a local token endpoint
// ------------------------------------------------------------------

/// Enable debug logging on this thread so `log_debug!` arguments are evaluated
/// (they sit behind `is_debug_enabled()`).
fn enable_debug_logging() {
	let mut config: crate::config::Config =
		toml::from_str(include_str!("../../../config-templates/default.toml")).expect("parse default config template");
	config.log_level = crate::config::LogLevel::Debug;
	crate::config::set_thread_config(&config);
}

/// Read one complete HTTP request (headers plus body) from `sock`.
async fn read_request(sock: &mut tokio::net::TcpStream) -> String {
	use tokio::io::AsyncReadExt;
	let mut buf = Vec::new();
	let mut tmp = [0u8; 4096];
	let header_end = loop {
		let n = sock.read(&mut tmp).await.expect("read request headers");
		assert!(n > 0, "client closed before sending headers");
		buf.extend_from_slice(&tmp[..n]);
		if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
			break pos + 4;
		}
	};
	let headers = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
	let content_length: usize = headers
		.lines()
		.find_map(|line| line.strip_prefix("content-length:"))
		.and_then(|value| value.trim().parse().ok())
		.expect("token request carries content-length");
	while buf.len() < header_end + content_length {
		let n = sock.read(&mut tmp).await.expect("read request body");
		assert!(n > 0, "client closed mid-body");
		buf.extend_from_slice(&tmp[..n]);
	}
	String::from_utf8_lossy(&buf[header_end..header_end + content_length]).into_owned()
}

/// One-shot token endpoint: answers the single request it receives with `status`
/// and `body`, and hands back the request body it was sent.
async fn spawn_token_endpoint(
	status: &'static str,
	content_type: &'static str,
	body: &'static str,
) -> (String, tokio::task::JoinHandle<String>) {
	use tokio::io::AsyncWriteExt;
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind token listener");
	let addr = listener.local_addr().expect("token listener address");
	let handle = tokio::spawn(async move {
		let (mut sock, _) = listener.accept().await.expect("accept token request");
		// Drain the whole request before answering: closing a socket with unread
		// data makes Windows send RST and the client never sees the response.
		let request_body = read_request(&mut sock).await;
		let response = format!(
			"HTTP/1.1 {status}\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
			body.len()
		);
		sock.write_all(response.as_bytes()).await.expect("write token response");
		sock.flush().await.expect("flush token response");
		request_body
	});
	(format!("http://{addr}/token"), handle)
}

#[tokio::test]
async fn token_exchange_posts_the_form_encoded_grant() {
	enable_debug_logging();
	let (url, endpoint) = spawn_token_endpoint(
		"200 OK",
		"application/json",
		r#"{"access_token":"at","token_type":"Bearer","expires_in":3600}"#,
	)
	.await;
	let mut config = test_config();
	config.token_url = url;
	config.client_secret = "shhh".to_string();
	config.resource = Some("https://api.example.com".to_string());

	let token = exchange_code_for_token(&config, "the-code", "the-verifier", "http://127.0.0.1:1/cb")
		.await
		.expect("token exchange");

	assert_eq!(token.access_token, "at");
	assert_eq!(token.token_type, "Bearer");
	assert_eq!(token.expires_in, 3600);

	let body = endpoint.await.expect("token request served");
	let params: std::collections::HashMap<String, String> = serde_urlencoded::from_str(&body).expect("form body");
	assert_eq!(params["grant_type"], "authorization_code");
	assert_eq!(params["client_id"], "flow-test-client");
	assert_eq!(params["code"], "the-code");
	assert_eq!(params["redirect_uri"], "http://127.0.0.1:1/cb");
	assert_eq!(params["code_verifier"], "the-verifier");
	assert_eq!(params["resource"], "https://api.example.com");
	assert_eq!(params["client_secret"], "shhh");
}

#[tokio::test]
async fn token_exchange_omits_secret_and_resource_for_a_public_client() {
	let (url, endpoint) = spawn_token_endpoint("200 OK", "application/json", r#"{"access_token":"at"}"#).await;
	let mut config = test_config();
	config.token_url = url;

	let token = exchange_code_for_token(&config, "c", "v", "http://127.0.0.1:1/cb")
		.await
		.expect("token exchange");

	assert_eq!(token.access_token, "at");
	assert_eq!(token.token_type, "");
	assert_eq!(token.expires_in, 0);

	let body = endpoint.await.expect("token request served");
	let params: std::collections::HashMap<String, String> = serde_urlencoded::from_str(&body).expect("form body");
	assert!(!params.contains_key("client_secret"), "public client sends no secret");
	assert!(!params.contains_key("resource"), "no resource configured, none sent");
}

#[tokio::test]
async fn token_exchange_reports_an_oauth_error_response() {
	let (url, endpoint) = spawn_token_endpoint(
		"400 Bad Request",
		"application/json",
		r#"{"error":"invalid_grant","error_description":"code expired"}"#,
	)
	.await;
	let mut config = test_config();
	config.token_url = url;

	let err = exchange_code_for_token(&config, "c", "v", "http://127.0.0.1:1/cb")
		.await
		.expect_err("rejected exchange");

	assert_eq!(err, "invalid_grant - code expired");
	endpoint.await.expect("token request served");
}

#[tokio::test]
async fn token_exchange_reports_an_oauth_error_without_description() {
	let (url, endpoint) =
		spawn_token_endpoint("401 Unauthorized", "application/json", r#"{"error":"invalid_client"}"#).await;
	let mut config = test_config();
	config.token_url = url;

	let err = exchange_code_for_token(&config, "c", "v", "http://127.0.0.1:1/cb")
		.await
		.expect_err("rejected exchange");

	assert_eq!(err, "invalid_client");
	endpoint.await.expect("token request served");
}

#[test]
fn render_oauth_error_drops_a_description_that_says_nothing() {
	assert_eq!(render_oauth_error("invalid_client", None), "invalid_client");
	assert_eq!(render_oauth_error("invalid_client", Some("   ")), "invalid_client");
	assert_eq!(
		render_oauth_error("invalid_client", Some("client unknown")),
		"invalid_client - client unknown"
	);
}

#[tokio::test]
async fn token_exchange_reports_a_body_that_is_not_an_oauth_error() {
	let (url, endpoint) = spawn_token_endpoint("500 Internal Server Error", "text/plain", "boom").await;
	let mut config = test_config();
	config.token_url = url;

	let err = exchange_code_for_token(&config, "c", "v", "http://127.0.0.1:1/cb")
		.await
		.expect_err("failed exchange");

	assert_eq!(err, "Token request failed: 500 Internal Server Error - boom");
	endpoint.await.expect("token request served");
}

#[tokio::test]
async fn token_exchange_accepts_a_url_encoded_response() {
	enable_debug_logging();
	let (url, endpoint) = spawn_token_endpoint(
		"200 OK",
		"application/x-www-form-urlencoded",
		"access_token=gh_at&token_type=bearer&expires_in=3600&refresh_token=gh_rt&scope=repo%2C+user",
	)
	.await;
	let mut config = test_config();
	config.token_url = url;

	let token = exchange_code_for_token(&config, "c", "v", "http://127.0.0.1:1/cb")
		.await
		.expect("token exchange");

	assert_eq!(token.access_token, "gh_at");
	assert_eq!(token.token_type, "bearer");
	assert_eq!(token.expires_in, 3600);
	assert_eq!(token.refresh_token.as_deref(), Some("gh_rt"));
	assert_eq!(token.scope, Some(vec!["repo".to_string(), "user".to_string()]));
	endpoint.await.expect("token request served");
}

#[tokio::test]
async fn token_exchange_url_encoded_response_defaults_missing_fields() {
	let (url, endpoint) =
		spawn_token_endpoint("200 OK", "application/x-www-form-urlencoded", "access_token=only").await;
	let mut config = test_config();
	config.token_url = url;

	let token = exchange_code_for_token(&config, "c", "v", "http://127.0.0.1:1/cb")
		.await
		.expect("token exchange");

	assert_eq!(token.access_token, "only");
	assert_eq!(token.token_type, "Bearer");
	assert_eq!(token.expires_in, 0);
	assert_eq!(token.refresh_token, None);
	assert_eq!(token.scope, None);
	endpoint.await.expect("token request served");
}

#[tokio::test]
async fn token_exchange_url_encoded_response_ignores_an_unparsable_expires_in() {
	let (url, endpoint) = spawn_token_endpoint(
		"200 OK",
		"application/x-www-form-urlencoded",
		"access_token=at&expires_in=soon",
	)
	.await;
	let mut config = test_config();
	config.token_url = url;

	let token = exchange_code_for_token(&config, "c", "v", "http://127.0.0.1:1/cb")
		.await
		.expect("token exchange");

	assert_eq!(token.expires_in, 0);
	endpoint.await.expect("token request served");
}

#[tokio::test]
async fn token_exchange_url_encoded_response_without_access_token_is_an_error() {
	let (url, endpoint) =
		spawn_token_endpoint("200 OK", "application/x-www-form-urlencoded", "token_type=bearer").await;
	let mut config = test_config();
	config.token_url = url;

	let err = exchange_code_for_token(&config, "c", "v", "http://127.0.0.1:1/cb")
		.await
		.expect_err("response without an access token");

	assert_eq!(err, "Missing access_token in response: token_type=bearer");
	endpoint.await.expect("token request served");
}

#[tokio::test]
async fn token_exchange_reports_a_network_failure() {
	let mut config = test_config();
	config.token_url = format!("{}/token", NOTHING_LISTENS);

	let err = exchange_code_for_token(&config, "c", "v", "http://127.0.0.1:1/cb")
		.await
		.expect_err("unreachable token endpoint");

	assert!(err.starts_with("Network error: "), "{err}");
}

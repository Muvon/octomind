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

//! External unit tests for OAuth flow orchestration: `get_access_token`
//! token-store integration (valid / expired / force-refresh / refresh-token
//! paths) and `start_oauth_flow` config validation. Complements the inline
//! `mod tests` (which covers `OAuthConfig` construction, validation, and serde).

use super::token_store::{clear_token, save_token, TokenMetadata};
use super::*;
use rmcp::model::{ElicitRequestParams, ElicitResult, ElicitationAction};
use serial_test::serial;

// ------------------------------------------------------------------
// Helpers
// ------------------------------------------------------------------

fn valid_config() -> OAuthConfig {
	OAuthConfig::new(
		"client-123".to_string(),
		String::new(),
		"https://auth.example.com/oauth/authorize".to_string(),
		"https://auth.example.com/oauth/token".to_string(),
		"http://localhost:34567/oauth/callback".to_string(),
		vec!["mcp:read".to_string()],
	)
}

fn invalid_config() -> OAuthConfig {
	// Empty client_id fails validate() before any server is bound or
	// browser opened — the flow aborts deterministically.
	let mut config = valid_config();
	config.client_id = String::new();
	config
}

fn now_secs() -> u64 {
	std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.unwrap()
		.as_secs()
}

fn unique_server(prefix: &str) -> String {
	format!("{prefix}-{}", uuid::Uuid::new_v4())
}

async fn store_token(server: &str, access_token: &str, expires_at: u64) {
	save_token(
		server,
		&TokenMetadata {
			server_name: server.to_string(),
			access_token: access_token.to_string(),
			refresh_token: None,
			expires_at,
			scopes: vec!["mcp:read".to_string()],
		},
	)
	.await
	.expect("save token");
}

// ------------------------------------------------------------------
// get_access_token — token store integration
// ------------------------------------------------------------------

#[serial]
#[tokio::test]
async fn get_access_token_returns_stored_valid_token_without_flow() {
	let server = unique_server("oauth-valid");
	store_token(&server, "stored-access-token", now_secs() + 3600).await;

	let token = get_access_token(&server, TokenMode::AllowSignIn, || async { Ok(valid_config()) })
		.await
		.expect("valid stored token must be returned");
	assert_eq!(token.as_deref(), Some("stored-access-token"));

	clear_token(&server, false, None, None, None).await.unwrap();
}

/// Agent processes that start together all ask for the token at once. With a
/// valid one stored, none of them waits for the lock or the network.
#[serial]
#[tokio::test]
async fn get_access_token_returns_valid_token_while_the_server_lock_is_held() {
	const NO_WAIT: std::time::Duration = std::time::Duration::from_secs(5);
	let server = unique_server("oauth-valid-locked");
	store_token(&server, "stored-access-token", now_secs() + 3600).await;
	let _held = token_store::lock_server(&server).await.expect("hold the server lock");

	// A failed discovery reads as "no token", so the assertion below also proves
	// discovery was never asked.
	let lookup = get_access_token(&server, TokenMode::AllowSignIn, || async {
		Err::<OAuthConfig, _>(anyhow::anyhow!("a valid stored token needs no discovery"))
	});
	let token = tokio::time::timeout(NO_WAIT, lookup)
		.await
		.expect("a valid stored token must not wait for the lock")
		.expect("valid stored token must be returned");
	assert_eq!(token.as_deref(), Some("stored-access-token"));

	clear_token(&server, false, None, None, None).await.unwrap();
}

/// Callers that find the token inside its refresh window share one renewal. The
/// first one asks the server; the rest wait for it and ask nothing, discovery included.
#[serial]
#[tokio::test]
async fn callers_inside_the_refresh_window_share_one_renewal() {
	use std::sync::atomic::{AtomicUsize, Ordering};
	const CALLERS: usize = 14;
	let server = unique_server("oauth-shared-renewal");
	store_refreshable_token(&server, now_secs() + 60).await;
	let (token_url, requests) = spawn_counting_token_endpoint(
		"200 OK",
		r#"{"access_token":"refreshed-token","token_type":"Bearer","expires_in":3600}"#,
	)
	.await;
	let mut config = valid_config();
	config.token_url = token_url;
	let discoveries = AtomicUsize::new(0);

	let lookups = (0..CALLERS).map(|_| {
		get_access_token(&server, TokenMode::RefreshOnly, || async {
			discoveries.fetch_add(1, Ordering::SeqCst);
			Ok(config.clone())
		})
	});
	for token in futures::future::join_all(lookups).await {
		assert_eq!(token.unwrap().as_deref(), Some("refreshed-token"));
	}
	assert_eq!(requests.load(Ordering::SeqCst), 1, "one renewal for all callers");
	assert_eq!(
		discoveries.load(Ordering::SeqCst),
		1,
		"only the renewing caller discovers"
	);

	clear_token(&server, false, None, None, None).await.unwrap();
}
#[serial]
#[tokio::test]
async fn get_access_token_expired_token_falls_through_to_flow() {
	let server = unique_server("oauth-expired");
	// Expired well beyond the 300s refresh buffer.
	store_token(&server, "stale-token", now_secs() - 3600).await;

	// Flow starts (no valid token) and aborts on the invalid config —
	// proving the expired token was NOT returned.
	let err = get_access_token(&server, TokenMode::AllowSignIn, || async { Ok(invalid_config()) })
		.await
		.unwrap_err();
	assert!(err.to_string().contains("OAuth config validation failed"), "{err}");

	clear_token(&server, false, None, None, None).await.unwrap();
}

#[serial]
#[tokio::test]
async fn get_access_token_force_refresh_skips_valid_stored_token() {
	let server = unique_server("oauth-force");
	store_token(&server, "still-valid-token", now_secs() + 3600).await;

	// force_refresh bypasses the token check and goes straight to the flow,
	// which aborts on the invalid config instead of returning the token.
	let err = get_access_token(&server, TokenMode::ForceRefresh, || async { Ok(invalid_config()) })
		.await
		.unwrap_err();
	assert!(err.to_string().contains("OAuth config validation failed"), "{err}");

	clear_token(&server, false, None, None, None).await.unwrap();
}

#[serial]
#[tokio::test]
async fn get_access_token_missing_token_starts_flow() {
	let server = unique_server("oauth-missing");

	let err = get_access_token(&server, TokenMode::AllowSignIn, || async { Ok(invalid_config()) })
		.await
		.unwrap_err();
	assert!(err.to_string().contains("OAuth config validation failed"), "{err}");
}

// ------------------------------------------------------------------
// get_access_token — refresh-token grant
// ------------------------------------------------------------------

/// Consume the complete POST before replying: closing with unread request bytes can reset the connection.
async fn read_token_request(sock: &mut tokio::net::TcpStream) -> String {
	use tokio::io::AsyncReadExt;
	let mut buf = Vec::new();
	let mut tmp = [0u8; 4096];
	let header_end = loop {
		let n = sock.read(&mut tmp).await.expect("read");
		assert!(n > 0, "client closed before sending headers");
		buf.extend_from_slice(&tmp[..n]);
		if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
			break pos + 4;
		}
	};
	let headers = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
	let content_length: usize = headers
		.lines()
		.find_map(|l| l.strip_prefix("content-length:"))
		.and_then(|v| v.trim().parse().ok())
		.expect("content-length header");
	while buf.len() < header_end + content_length {
		let n = sock.read(&mut tmp).await.expect("read body");
		assert!(n > 0, "client closed mid-body");
		buf.extend_from_slice(&tmp[..n]);
	}
	String::from_utf8_lossy(&buf[header_end..header_end + content_length]).into_owned()
}

/// One-shot token endpoint: answers the first request with `status` + `body`
/// and hands back the request body it received.
async fn spawn_token_endpoint(status: &'static str, body: String) -> (String, tokio::task::JoinHandle<String>) {
	use tokio::io::AsyncWriteExt;
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind token stub");
	let url = format!("http://{}/oauth/token", listener.local_addr().expect("addr"));
	let handle = tokio::spawn(async move {
		let (mut sock, _) = listener.accept().await.expect("accept");
		let request_body = read_token_request(&mut sock).await;
		let response = format!(
			"HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
			body.len()
		);
		sock.write_all(response.as_bytes()).await.expect("write response");
		request_body
	});
	(url, handle)
}

async fn store_refreshable_token(server: &str, expires_at: u64) {
	save_token(
		server,
		&TokenMetadata {
			server_name: server.to_string(),
			access_token: "near-expiry-token".to_string(),
			refresh_token: Some("stored-refresh-token".to_string()),
			expires_at,
			scopes: vec!["mcp:read".to_string()],
		},
	)
	.await
	.expect("save token");
}

#[serial]
#[tokio::test]
async fn get_access_token_renews_near_expiry_token_with_refresh_token() {
	let server = unique_server("oauth-refresh");
	// Inside the 300s refresh buffer: no longer "valid", but refreshable.
	store_refreshable_token(&server, now_secs() + 60).await;
	let (token_url, endpoint) = spawn_token_endpoint(
		"200 OK",
		r#"{"access_token":"refreshed-token","token_type":"Bearer","expires_in":3600}"#.to_string(),
	)
	.await;
	let mut config = valid_config();
	config.token_url = token_url;

	let token = get_access_token(&server, TokenMode::AllowSignIn, || async { Ok(config.clone()) })
		.await
		.expect("refresh must succeed without a browser flow");
	assert_eq!(token.as_deref(), Some("refreshed-token"));

	let request: std::collections::HashMap<String, String> =
		serde_urlencoded::from_str(&endpoint.await.expect("endpoint")).expect("form body");
	assert_eq!(request["grant_type"], "refresh_token");
	assert_eq!(request["refresh_token"], "stored-refresh-token");
	assert!(
		!request.contains_key("client_secret"),
		"public client must not send a secret"
	);

	// The renewed token is persisted; the non-rotated refresh token is kept.
	let stored = token_store::load_token(&server).await.unwrap().expect("stored token");
	assert_eq!(stored.access_token, "refreshed-token");
	assert_eq!(stored.refresh_token.as_deref(), Some("stored-refresh-token"));
	assert!(stored.expires_at > now_secs() + 3000, "expiry must move forward");

	clear_token(&server, false, None, None, None).await.unwrap();
}

#[serial]
#[tokio::test]
async fn get_access_token_rejected_refresh_falls_back_to_sign_in() {
	let server = unique_server("oauth-refresh-rejected");
	store_refreshable_token(&server, now_secs() + 60).await;
	let (token_url, endpoint) =
		spawn_token_endpoint("400 Bad Request", r#"{"error":"invalid_grant"}"#.to_string()).await;
	// Empty client_id: the refresh request still goes out, then the sign-in
	// flow aborts at validation — proving the fallback was reached.
	let mut config = invalid_config();
	config.token_url = token_url;

	let err = get_access_token(&server, TokenMode::AllowSignIn, || async { Ok(config.clone()) })
		.await
		.unwrap_err();
	assert!(err.to_string().contains("OAuth config validation failed"), "{err}");
	let request = endpoint.await.expect("refresh was attempted first");
	assert!(request.contains("refresh_token"), "{request}");

	clear_token(&server, false, None, None, None).await.unwrap();
}

// ------------------------------------------------------------------
// RefreshOnly — never reaches the browser flow
// ------------------------------------------------------------------

#[serial]
#[tokio::test]
async fn non_interactive_token_renews_near_expiry_token() {
	let server = unique_server("oauth-noninteractive-refresh");
	store_refreshable_token(&server, now_secs() + 60).await;
	let (token_url, endpoint) = spawn_token_endpoint(
		"200 OK",
		r#"{"access_token":"refreshed-token","refresh_token":"rotated-refresh-token","expires_in":3600}"#.to_string(),
	)
	.await;
	let mut config = valid_config();
	config.token_url = token_url;

	let token = get_access_token(&server, TokenMode::RefreshOnly, || async { Ok(config.clone()) })
		.await
		.expect("refresh");
	assert_eq!(token.as_deref(), Some("refreshed-token"));
	endpoint.await.expect("refresh request served");
	// A rotated refresh token replaces the stored one.
	let stored = token_store::load_token(&server).await.unwrap().expect("stored token");
	assert_eq!(stored.refresh_token.as_deref(), Some("rotated-refresh-token"));

	clear_token(&server, false, None, None, None).await.unwrap();
}

#[serial]
#[tokio::test]
async fn non_interactive_token_rejected_refresh_yields_none_without_sign_in() {
	let server = unique_server("oauth-noninteractive-rejected");
	store_refreshable_token(&server, now_secs() + 60).await;
	let (token_url, endpoint) =
		spawn_token_endpoint("400 Bad Request", r#"{"error":"invalid_grant"}"#.to_string()).await;
	// Empty client_id: reaching the sign-in flow would fail validation with an
	// Err, so Ok(None) proves the browser flow was never entered.
	let mut config = invalid_config();
	config.token_url = token_url;

	let token = get_access_token(&server, TokenMode::RefreshOnly, || async { Ok(config.clone()) })
		.await
		.expect("rejection is Ok(None), not an error");
	assert_eq!(token, None);
	let request = endpoint.await.expect("refresh was attempted");
	assert!(request.contains("refresh_token"), "{request}");

	clear_token(&server, false, None, None, None).await.unwrap();
}

// ------------------------------------------------------------------
// start_oauth_flow — validation gate
// ------------------------------------------------------------------

#[tokio::test]
async fn start_oauth_flow_rejects_invalid_config_before_binding() {
	let err = start_oauth_flow(&invalid_config(), "never-started").await.unwrap_err();
	let msg = err.to_string();
	assert!(msg.contains("OAuth config validation failed"), "{msg}");
	assert!(msg.contains("client_id"), "{msg}");
}

// ------------------------------------------------------------------
// start_oauth_flow — sign-in needs someone to answer the session
// ------------------------------------------------------------------

#[tokio::test]
async fn start_oauth_flow_without_session_fails_fast() {
	let err = start_oauth_flow(&valid_config(), "no-session").await.unwrap_err();
	assert!(err.to_string().contains("needs an OAuth sign-in"), "{err}");
}

#[tokio::test]
async fn start_oauth_flow_session_without_answerer_fails_fast() {
	let session_id = unique_server("oauth-no-answerer");
	let err = crate::session::context::with_session_id(session_id, start_oauth_flow(&valid_config(), "srv"))
		.await
		.unwrap_err();
	assert!(err.to_string().contains("needs an OAuth sign-in"), "{err}");
}

#[tokio::test]
async fn start_oauth_flow_non_interactive_scope_fails_fast_despite_answerer() {
	let session_id = unique_server("oauth-non-interactive");
	crate::mcp::elicitation::set_answerer(&session_id, Some(crate::mcp::elicitation::Answerer::Terminal));
	let err = crate::session::context::with_session_id(
		session_id.clone(),
		crate::agent::inputs::with_non_interactive(start_oauth_flow(&valid_config(), "srv")),
	)
	.await
	.unwrap_err();
	crate::mcp::elicitation::set_answerer(&session_id, None);
	assert!(err.to_string().contains("needs an OAuth sign-in"), "{err}");
}

#[tokio::test]
async fn sign_in_unavailable_is_reported_for_a_session_nobody_answers_only() {
	// A piped run's session has no answerer: the user must learn why the server's
	// tools are missing. Sessionless startup and health checks stay quiet.
	let unanswered = unique_server("srv-unanswered");
	let sessionless = unique_server("srv-sessionless");
	crate::session::context::with_session_id(
		unique_server("oauth-report"),
		start_oauth_flow(&valid_config(), &unanswered),
	)
	.await
	.unwrap_err();
	start_oauth_flow(&valid_config(), &sessionless).await.unwrap_err();

	let reported = SIGN_IN_REPORTED.lock().unwrap();
	assert!(reported.contains(&unanswered));
	assert!(!reported.contains(&sessionless));
}

// ------------------------------------------------------------------
// is_authenticated — stored token state
// ------------------------------------------------------------------

#[serial]
#[tokio::test]
async fn is_authenticated_reflects_stored_token_lifecycle() {
	let server = unique_server("oauth-authed");
	assert!(
		!is_authenticated(&server).await,
		"unknown server must be unauthenticated"
	);

	store_token(&server, "live-token", now_secs() + 3600).await;
	assert!(is_authenticated(&server).await, "valid stored token must authenticate");

	clear_token(&server, false, None, None, None).await.unwrap();
	assert!(!is_authenticated(&server).await, "cleared token must deauthenticate");
}

// ------------------------------------------------------------------
// refresh rejection — stored credentials
// ------------------------------------------------------------------

/// Token endpoint that answers every request and counts them.
async fn spawn_counting_token_endpoint(
	status: &'static str,
	body: &'static str,
) -> (String, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
	use tokio::io::AsyncWriteExt;
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind token stub");
	let url = format!("http://{}/oauth/token", listener.local_addr().expect("addr"));
	let requests = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
	let counter = requests.clone();
	tokio::spawn(async move {
		while let Ok((mut sock, _)) = listener.accept().await {
			counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
			read_token_request(&mut sock).await;
			let response = format!(
				"HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
				body.len()
			);
			let _ = sock.write_all(response.as_bytes()).await;
		}
	});
	(url, requests)
}

#[serial]
#[tokio::test]
async fn rejected_refresh_deletes_token_and_is_not_retried() {
	let server = unique_server("oauth-refresh-dead");
	store_refreshable_token(&server, now_secs() + 60).await;
	let (token_url, requests) = spawn_counting_token_endpoint("400 Bad Request", r#"{"error":"invalid_grant"}"#).await;
	let mut config = valid_config();
	config.token_url = token_url;

	let token = get_access_token(&server, TokenMode::RefreshOnly, || async { Ok(config.clone()) })
		.await
		.unwrap();
	assert_eq!(token, None);
	assert_eq!(requests.load(std::sync::atomic::Ordering::SeqCst), 1);
	assert!(token_store::load_token(&server).await.unwrap().is_none());

	let token = get_access_token(&server, TokenMode::RefreshOnly, || async { Ok(config.clone()) })
		.await
		.unwrap();
	assert_eq!(token, None);
	assert_eq!(
		requests.load(std::sync::atomic::Ordering::SeqCst),
		1,
		"the dead refresh token must not be sent again"
	);
}

#[serial]
#[tokio::test]
async fn rejected_refresh_keeps_token_another_process_renewed() {
	use tokio::io::AsyncWriteExt;
	let server = unique_server("oauth-refresh-raced");
	store_refreshable_token(&server, now_secs() + 60).await;
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind token stub");
	let token_url = format!("http://{}/oauth/token", listener.local_addr().expect("addr"));
	let renewed_elsewhere = server.clone();
	tokio::spawn(async move {
		let (mut sock, _) = listener.accept().await.expect("accept");
		read_token_request(&mut sock).await;
		// Another octomind process spent the single-use refresh token first and
		// stored its replacement while this request was in flight.
		save_token(
			&renewed_elsewhere,
			&TokenMetadata {
				server_name: renewed_elsewhere.clone(),
				access_token: "renewed-elsewhere".to_string(),
				refresh_token: Some("rotated-refresh-token".to_string()),
				expires_at: now_secs() + 3600,
				scopes: vec!["mcp:read".to_string()],
			},
		)
		.await
		.expect("save replacement");
		let body = r#"{"error":"invalid_grant"}"#;
		let response = format!(
			"HTTP/1.1 400 Bad Request\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
			body.len()
		);
		let _ = sock.write_all(response.as_bytes()).await;
	});
	let mut config = valid_config();
	config.token_url = token_url;

	let token = get_access_token(&server, TokenMode::RefreshOnly, || async { Ok(config.clone()) })
		.await
		.unwrap();

	assert_eq!(token.as_deref(), Some("renewed-elsewhere"));
	let stored = token_store::load_token(&server)
		.await
		.unwrap()
		.expect("the replacement must survive the rejected refresh");
	assert_eq!(stored.refresh_token.as_deref(), Some("rotated-refresh-token"));

	clear_token(&server, false, None, None, None).await.unwrap();
}

#[serial]
#[tokio::test]
async fn server_error_on_refresh_keeps_token() {
	let server = unique_server("oauth-refresh-5xx");
	store_refreshable_token(&server, now_secs() + 60).await;
	let (token_url, requests) =
		spawn_counting_token_endpoint("503 Service Unavailable", r#"{"error":"temporarily_unavailable"}"#).await;
	let mut config = valid_config();
	config.token_url = token_url;

	let error = get_access_token(&server, TokenMode::AllowSignIn, || async { Ok(config.clone()) })
		.await
		.unwrap_err();
	assert!(
		format!("{error:#}").contains("503"),
		"must report the refresh failure, not start sign-in: {error}"
	);
	assert_eq!(requests.load(std::sync::atomic::Ordering::SeqCst), 1);
	let stored = token_store::load_token(&server).await.unwrap().expect("token kept");
	assert_eq!(stored.refresh_token.as_deref(), Some("stored-refresh-token"));

	clear_token(&server, false, None, None, None).await.unwrap();
}

#[serial]
#[tokio::test]
async fn invalid_scope_on_refresh_keeps_token() {
	let server = unique_server("oauth-refresh-invalid-scope");
	store_refreshable_token(&server, now_secs() + 60).await;
	let (url, endpoint) = spawn_token_endpoint("400 Bad Request", r#"{"error":"invalid_scope"}"#.into()).await;
	let mut config = valid_config();
	config.token_url = url;
	assert!(
		get_access_token(&server, TokenMode::RefreshOnly, || async { Ok(config.clone()) })
			.await
			.is_err()
	);
	endpoint.await.unwrap();
	assert_eq!(
		load_token(&server)
			.await
			.unwrap()
			.expect("credential retained")
			.refresh_token
			.as_deref(),
		Some("stored-refresh-token")
	);
	clear_token(&server, false, None, None, None).await.unwrap();
}

#[serial]
#[tokio::test]
async fn invalid_client_on_refresh_deletes_registration() {
	let server = unique_server("oauth-refresh-invalid-client");
	store_refreshable_token(&server, now_secs() + 60).await;
	token_store::save_registration(
		&server,
		&token_store::ClientRegistration {
			client_id: "forgotten-client".to_string(),
			client_secret: None,
			registration_endpoint: "https://auth.example.com/register".to_string(),
			redirect_uri: "http://localhost:34567/oauth/callback".to_string(),
		},
	)
	.await
	.unwrap();
	let (token_url, _requests) =
		spawn_counting_token_endpoint("401 Unauthorized", r#"{"error":"invalid_client"}"#).await;
	let mut config = valid_config();
	config.token_url = token_url;

	let token = get_access_token(&server, TokenMode::RefreshOnly, || async { Ok(config.clone()) })
		.await
		.unwrap();
	assert_eq!(token, None);
	assert!(token_store::load_registration(&server).await.unwrap().is_none());
	assert!(token_store::load_token(&server).await.unwrap().is_none());
}

/// Launch a second copy of this test in a different cwd, sharing only the fake keystore.
#[tokio::test]
async fn processes_share_one_refresh() {
	const SERVER: &str = "cross-process-rotation";
	const ENDPOINT: &str = "OCTOMIND_TEST_REFRESH_ENDPOINT";
	let mut config = valid_config();
	if let Ok(url) = std::env::var(ENDPOINT) {
		config.token_url = url;
		let token = get_access_token(SERVER, TokenMode::AllowSignIn, || async { Ok(config.clone()) })
			.await
			.unwrap();
		assert_eq!(token.as_deref(), Some("renewed"));
		return;
	}

	use tokio::io::AsyncWriteExt;
	store_refreshable_token(SERVER, 1).await;
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
	config.token_url = format!("http://{}/token", listener.local_addr().unwrap());
	let cwd = tempfile::tempdir().unwrap();
	let mut child = tokio::process::Command::new(std::env::current_exe().unwrap())
		.args(["--exact", "mcp::oauth::mod_tests::processes_share_one_refresh"])
		.env("OCTOMIND_TEST_KEYSTORE_PID", std::process::id().to_string())
		.env(ENDPOINT, &config.token_url)
		.current_dir(cwd.path())
		.kill_on_drop(true)
		.spawn()
		.unwrap();

	let (mut request, _) = tokio::time::timeout(std::time::Duration::from_secs(10), listener.accept())
		.await
		.expect("child must refresh")
		.unwrap();
	read_token_request(&mut request).await;
	// Poll the parent's lookup while the child's refresh request is still in flight.
	let lookup = get_access_token(SERVER, TokenMode::RefreshOnly, || async { Ok(config.clone()) });
	tokio::pin!(lookup);
	let duplicate = tokio::time::timeout(std::time::Duration::from_millis(150), async {
		tokio::select! {
			_ = listener.accept() => panic!("both processes spent the same refresh token"),
			_ = &mut lookup => panic!("parent returned before renewal"),
		}
	})
	.await;
	assert!(duplicate.is_err());
	let body = r#"{"access_token":"renewed","refresh_token":"rotated","token_type":"Bearer","expires_in":3600}"#;
	request
		.write_all(
			format!(
				"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
				body.len()
			)
			.as_bytes(),
		)
		.await
		.unwrap();
	drop(request);
	drop(listener);
	assert_eq!(lookup.await.unwrap().as_deref(), Some("renewed"));
	assert!(child.wait().await.unwrap().success());
	assert_eq!(
		load_token(SERVER).await.unwrap().unwrap().refresh_token.as_deref(),
		Some("rotated")
	);
}

// ------------------------------------------------------------------
// Client-answered sign-in — the browser flow driven end to end
// ------------------------------------------------------------------

/// Upper bound for any single await — a hang fails fast.
const WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// Enable debug logging on this thread so `log_debug!` arguments are evaluated
/// (they sit behind `is_debug_enabled()`).
fn enable_debug_logging() {
	let mut config: crate::config::Config =
		toml::from_str(include_str!("../../../config-templates/default.toml")).expect("parse default config template");
	config.log_level = crate::config::LogLevel::Debug;
	crate::config::set_thread_config(&config);
}

/// A session answered by a client, with the channel its frames arrive on.
fn client_session(session: &str) -> tokio::sync::mpsc::UnboundedReceiver<crate::protocol::ServerMessage> {
	let (frames_tx, frames) = tokio::sync::mpsc::unbounded_channel();
	crate::session::context::set_notification_sender_for_session(&session.to_string(), frames_tx);
	crate::mcp::elicitation::set_answerer(session, Some(crate::mcp::elicitation::Answerer::Client));
	frames
}

fn forget(session: &str) {
	crate::session::context::clear_notification_sender_for_session(&session.to_string());
	crate::mcp::elicitation::clear_session(session);
}

async fn next_question(
	frames: &mut tokio::sync::mpsc::UnboundedReceiver<crate::protocol::ServerMessage>,
) -> crate::protocol::ElicitationPayload {
	match tokio::time::timeout(WAIT, frames.recv()).await {
		Ok(Some(crate::protocol::ServerMessage::Elicitation(question))) => question,
		other => panic!("expected an elicitation frame, got {other:?}"),
	}
}

/// Act as the browser: send the callback request the authorization server redirects to.
async fn send_callback(callback_url: &str, query: &str) -> String {
	use tokio::io::{AsyncReadExt, AsyncWriteExt};
	let url = Url::parse(callback_url).expect("callback url");
	let addr = format!("{}:{}", url.host_str().expect("host"), url.port().expect("port"));
	let mut client = tokio::net::TcpStream::connect(&addr)
		.await
		.expect("connect to the callback server");
	let request = format!("GET {}{} HTTP/1.1\r\nHost: {addr}\r\n\r\n", url.path(), query);
	client
		.write_all(request.as_bytes())
		.await
		.expect("write callback request");
	let mut buf = vec![0u8; 8192];
	let n = client.read(&mut buf).await.expect("read callback response");
	String::from_utf8_lossy(&buf[..n]).into_owned()
}

/// The authorization URL a client was shown, with the state its callback must echo back.
fn sign_in_url(question: &crate::protocol::ElicitationPayload) -> (String, HashMap<String, String>) {
	let url = match &question.params {
		ElicitRequestParams::UrlElicitationParams { url, message, .. } => {
			assert!(message.contains(&question.server), "{message}");
			url.clone()
		}
		other => panic!("expected a URL elicitation, got {other:?}"),
	};
	let parsed = Url::parse(&url).expect("authorization url");
	let params: HashMap<String, String> = parsed
		.query_pairs()
		.map(|(key, value)| (key.to_string(), value.to_string()))
		.collect();
	(url, params)
}

#[serial]
#[tokio::test]
async fn get_access_token_signs_in_when_the_client_accepts() {
	let server = unique_server("oauth-signin");
	let session = unique_server("oauth-signin-session");
	let (token_url, endpoint) = spawn_token_endpoint(
		"200 OK",
		r#"{"access_token":"signed-in-token","token_type":"Bearer","expires_in":3600}"#.to_string(),
	)
	.await;
	let mut config = valid_config();
	config.token_url = token_url;
	// Port 0: the callback server binds whatever the OS gives it and the
	// authorization URL carries that real address.
	config.callback_url = "http://127.0.0.1:0/oauth/callback".to_string();

	let mut frames = client_session(&session);
	let flow = crate::session::context::with_session_id(
		session.clone(),
		get_access_token(&server, TokenMode::AllowSignIn, || async { Ok(config.clone()) }),
	);
	let browser = async {
		let question = next_question(&mut frames).await;
		let (url, params) = sign_in_url(&question);
		assert!(url.starts_with("https://auth.example.com/oauth/authorize"), "{url}");
		let callback_url = params["redirect_uri"].clone();
		assert_ne!(callback_url, config.callback_url, "the bound port must replace port 0");
		assert_eq!(params["code_challenge_method"], "S256");
		assert!(crate::mcp::elicitation::resolve(
			&session,
			&question.id,
			ElicitResult::new(ElicitationAction::Accept)
		));
		send_callback(&callback_url, &format!("?code=the-code&state={}", params["state"])).await
	};

	let (flow_result, page) = tokio::join!(flow, browser);

	assert!(page.contains("OK - Authorization Successful"), "{page}");
	let token = flow_result.expect("sign-in").expect("token");
	assert_eq!(token, "signed-in-token");

	// The exchanged token is stored under the server name the lookups use.
	let stored = token_store::load_token(&server).await.unwrap().expect("token stored");
	assert_eq!(stored.access_token, "signed-in-token");
	endpoint.await.expect("token exchange served");

	clear_token(&server, false, None, None, None).await.unwrap();
	forget(&session);
}

#[serial]
#[tokio::test]
async fn get_access_token_reports_an_error_callback() {
	let server = unique_server("oauth-signin-error");
	let session = unique_server("oauth-signin-error-session");
	let mut config = valid_config();
	config.callback_url = "http://127.0.0.1:0/oauth/callback".to_string();

	let mut frames = client_session(&session);
	let flow = crate::session::context::with_session_id(
		session.clone(),
		get_access_token(&server, TokenMode::AllowSignIn, || async { Ok(config.clone()) }),
	);
	let browser = async {
		let question = next_question(&mut frames).await;
		let (_, params) = sign_in_url(&question);
		assert!(crate::mcp::elicitation::resolve(
			&session,
			&question.id,
			ElicitResult::new(ElicitationAction::Accept)
		));
		send_callback(&params["redirect_uri"], "?error=access_denied&error_description=Nope").await
	};

	let (flow_result, page) = tokio::join!(flow, browser);

	assert!(page.contains("ERROR - Authorization Failed"), "{page}");
	let err = flow_result.expect_err("a denied authorization is an error");
	assert_eq!(err.to_string(), "OAuth failed: access_denied - Nope");
	assert_eq!(token_store::load_token(&server).await.unwrap(), None);

	forget(&session);
}

#[serial]
#[tokio::test]
async fn get_access_token_reports_an_error_callback_without_a_description() {
	let server = unique_server("oauth-signin-error-nodesc");
	let session = unique_server("oauth-signin-error-nodesc-session");
	let mut config = valid_config();
	config.callback_url = "http://127.0.0.1:0/oauth/callback".to_string();

	let mut frames = client_session(&session);
	let flow = crate::session::context::with_session_id(
		session.clone(),
		get_access_token(&server, TokenMode::AllowSignIn, || async { Ok(config.clone()) }),
	);
	let browser = async {
		let question = next_question(&mut frames).await;
		let (_, params) = sign_in_url(&question);
		assert!(crate::mcp::elicitation::resolve(
			&session,
			&question.id,
			ElicitResult::new(ElicitationAction::Accept)
		));
		// RFC 6749 §5.2 makes error_description optional: the code stands alone.
		send_callback(&params["redirect_uri"], "?error=access_denied").await
	};

	let (flow_result, page) = tokio::join!(flow, browser);

	assert!(page.contains("ERROR - Authorization Failed"), "{page}");
	let err = flow_result.expect_err("a denied authorization is an error");
	assert_eq!(err.to_string(), "OAuth failed: access_denied");
	assert_eq!(token_store::load_token(&server).await.unwrap(), None);

	forget(&session);
}

#[serial]
#[tokio::test]
async fn get_access_token_reports_an_error_callback_with_an_empty_description() {
	let server = unique_server("oauth-signin-error-emptydesc");
	let session = unique_server("oauth-signin-error-emptydesc-session");
	let mut config = valid_config();
	config.callback_url = "http://127.0.0.1:0/oauth/callback".to_string();

	let mut frames = client_session(&session);
	let flow = crate::session::context::with_session_id(
		session.clone(),
		get_access_token(&server, TokenMode::AllowSignIn, || async { Ok(config.clone()) }),
	);
	let browser = async {
		let question = next_question(&mut frames).await;
		let (_, params) = sign_in_url(&question);
		assert!(crate::mcp::elicitation::resolve(
			&session,
			&question.id,
			ElicitResult::new(ElicitationAction::Accept)
		));
		// The callback server yields `Some("")` for a present but empty value,
		// which says nothing the code does not.
		send_callback(&params["redirect_uri"], "?error=access_denied&error_description=").await
	};

	let (flow_result, page) = tokio::join!(flow, browser);

	assert!(page.contains("ERROR - Authorization Failed"), "{page}");
	let err = flow_result.expect_err("a denied authorization is an error");
	assert_eq!(err.to_string(), "OAuth failed: access_denied");
	assert_eq!(token_store::load_token(&server).await.unwrap(), None);

	forget(&session);
}

#[serial]
#[tokio::test]
async fn get_access_token_returns_none_when_the_client_declines() {
	let server = unique_server("oauth-signin-declined");
	let session = unique_server("oauth-signin-declined-session");
	let mut config = valid_config();
	config.callback_url = "http://127.0.0.1:0/oauth/callback".to_string();

	let mut frames = client_session(&session);
	let flow = crate::session::context::with_session_id(
		session.clone(),
		get_access_token(&server, TokenMode::AllowSignIn, || async { Ok(config.clone()) }),
	);
	let client = async {
		let question = next_question(&mut frames).await;
		assert!(crate::mcp::elicitation::resolve(
			&session,
			&question.id,
			ElicitResult::new(ElicitationAction::Decline)
		));
	};

	let (flow_result, ()) = tokio::join!(flow, client);

	assert_eq!(flow_result.expect("a declined sign-in is not an error"), None);
	assert_eq!(token_store::load_token(&server).await.unwrap(), None);

	forget(&session);
}

#[tokio::test]
async fn start_oauth_flow_uses_the_terminal_channel_for_an_interactive_session() {
	let session = unique_server("oauth-terminal-session");
	crate::mcp::elicitation::set_answerer(&session, Some(crate::mcp::elicitation::Answerer::Terminal));
	// The callback port is already taken: the flow picks the terminal channel and
	// then fails to bind — before any browser is opened.
	let taken = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
	let port = taken.local_addr().expect("address").port();
	let mut config = valid_config();
	config.callback_url = format!("http://127.0.0.1:{port}/oauth/callback");

	let err = crate::session::context::with_session_id(session.clone(), start_oauth_flow(&config, "srv"))
		.await
		.expect_err("the callback port is taken");

	// An interactive session with a terminal answerer goes ahead instead of refusing.
	assert!(!is_sign_in_unavailable(&err), "{err}");
	assert!(!err.to_string().contains("callback_url"), "{err}");
	crate::mcp::elicitation::clear_session(&session);
	drop(taken);
}

#[serial]
#[tokio::test]
async fn get_access_token_returns_stored_token_with_debug_logging_enabled() {
	enable_debug_logging();
	let server = unique_server("oauth-valid-debug");
	store_token(&server, "debug-stored-token", now_secs() + 3600).await;

	let token = get_access_token(&server, TokenMode::AllowSignIn, || async { Ok(valid_config()) })
		.await
		.expect("valid stored token must be returned");
	assert_eq!(token.as_deref(), Some("debug-stored-token"));

	clear_token(&server, false, None, None, None).await.unwrap();
}

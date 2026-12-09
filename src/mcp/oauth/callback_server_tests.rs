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

//! External unit tests for the OAuth callback HTTP server: URL validation in
//! `start_callback_server`, request parsing and response rendering in
//! `handle_request`, the accept loop in `run_http_server`, and the remaining
//! `process_callback` query-shapes. Complements the inline `mod tests`.

use super::super::NOTHING_LISTENS;
use super::*;
use crate::mcp::oauth::token_store::{clear_token, load_token};
use serial_test::serial;

// ------------------------------------------------------------------
// Helpers
// ------------------------------------------------------------------

fn state_with(auth_state: Option<&str>, token_url: &str) -> CallbackServerState {
	CallbackServerState {
		auth_state: Arc::new(Mutex::new(auth_state.map(|s| s.to_string()))),
		result_tx: Arc::new(Mutex::new(None)),
		shutdown: Arc::new(AtomicBool::new(false)),
		config: OAuthConfig::new(
			"cb-ext-test-client".to_string(),
			String::new(),
			"https://auth.example.com/oauth/authorize".to_string(),
			token_url.to_string(),
			"http://127.0.0.1:34567/oauth/callback".to_string(),
			vec!["mcp:read".to_string()],
		),
		server_name: format!("cb-ext-{}", uuid::Uuid::new_v4()),
		code_verifier: "test-verifier".to_string(),
		redirect_uri: "http://127.0.0.1:34567/oauth/callback".to_string(),
	}
}

fn config_with_callback(callback_url: &str) -> OAuthConfig {
	OAuthConfig::new(
		"cb-ext-test-client".to_string(),
		String::new(),
		"https://auth.example.com/oauth/authorize".to_string(),
		"https://auth.example.com/oauth/token".to_string(),
		callback_url.to_string(),
		vec!["mcp:read".to_string()],
	)
}

/// Minimal loopback HTTP stub answering the token exchange POST with `body`.
async fn spawn_token_stub(body: &'static str) -> String {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
	let addr = listener.local_addr().unwrap();
	tokio::spawn(async move {
		loop {
			let Ok((mut sock, _)) = listener.accept().await else {
				break;
			};
			tokio::spawn(async move {
				let mut buf = vec![0u8; 8192];
				let Ok(n) = sock.read(&mut buf).await else {
					return;
				};
				if n == 0 {
					return;
				}
				let response = format!(
					"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
					body.len(),
					body
				);
				let _ = sock.write_all(response.as_bytes()).await;
			});
		}
	});
	format!("http://{addr}/oauth/token")
}

/// A connected loopback TCP pair for feeding `handle_request` directly.
async fn tcp_pair() -> (tokio::net::TcpStream, tokio::net::TcpStream) {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
	let client = tokio::net::TcpStream::connect(listener.local_addr().unwrap())
		.await
		.unwrap();
	let (server, _) = listener.accept().await.unwrap();
	(server, client)
}

async fn send_and_read(client: &mut tokio::net::TcpStream, request: &str) -> String {
	client.write_all(request.as_bytes()).await.unwrap();
	let mut buf = vec![0u8; 8192];
	let n = client.read(&mut buf).await.unwrap();
	String::from_utf8_lossy(&buf[..n]).to_string()
}

// ------------------------------------------------------------------
// start_callback_server — callback_url validation (fails before binding)
// ------------------------------------------------------------------

#[tokio::test]
async fn start_callback_server_rejects_unparseable_url() {
	let config = config_with_callback("not a url");
	let err = start_callback_server(
		&config,
		"srv",
		"state".to_string(),
		"verifier".to_string(),
		SignInChannel::Terminal,
	)
	.await
	.unwrap_err();
	assert!(err.to_string().contains("Invalid callback_url"), "{err}");
}

#[tokio::test]
async fn start_callback_server_rejects_url_without_host() {
	// Scheme-only URL: parses, but has no host component.
	let config = config_with_callback("unix:/run/missing-host");
	let err = start_callback_server(
		&config,
		"srv",
		"state".to_string(),
		"verifier".to_string(),
		SignInChannel::Terminal,
	)
	.await
	.unwrap_err();
	assert!(err.to_string().contains("must have a host"), "{err}");
}

#[tokio::test]
async fn start_callback_server_rejects_url_without_port() {
	// Non-HTTP scheme has no default port mapping.
	let config = config_with_callback("ftp://localhost/oauth/callback");
	let err = start_callback_server(
		&config,
		"srv",
		"state".to_string(),
		"verifier".to_string(),
		SignInChannel::Terminal,
	)
	.await
	.unwrap_err();
	assert!(err.to_string().contains("must have a valid port"), "{err}");
}

#[tokio::test]
async fn start_callback_server_fails_when_port_is_already_bound() {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
	let port = listener.local_addr().unwrap().port();
	let config = config_with_callback(&format!("http://127.0.0.1:{port}/oauth/callback"));
	let err = start_callback_server(
		&config,
		"srv",
		"state".to_string(),
		"verifier".to_string(),
		SignInChannel::Terminal,
	)
	.await
	.unwrap_err();
	// URL parsing succeeded — the failure comes from the bind itself.
	assert!(!err.to_string().contains("callback_url"), "{err}");
}

// ------------------------------------------------------------------
// handle_request — HTTP request parsing and response rendering
// ------------------------------------------------------------------

#[tokio::test]
async fn handle_request_returns_404_for_non_callback_paths() {
	let (server, mut client) = tcp_pair().await;
	let state = state_with(Some("s1"), "https://auth.example.com/oauth/token");
	let handler = tokio::spawn(async move { handle_request(server, state).await });
	let response = send_and_read(&mut client, "GET /favicon.ico HTTP/1.1\r\nHost: localhost\r\n\r\n").await;
	handler.await.unwrap().unwrap();
	assert!(response.starts_with("HTTP/1.1 404"), "{response}");
	assert!(response.contains("404 Not Found"), "{response}");
}

#[tokio::test]
async fn handle_request_error_callback_renders_error_page_and_delivers_result() {
	let (server, mut client) = tcp_pair().await;
	let state = state_with(Some("s1"), "https://auth.example.com/oauth/token");
	let (tx, rx) = tokio::sync::oneshot::channel();
	*state.result_tx.lock().await = Some(tx);
	let handler = tokio::spawn(async move { handle_request(server, state).await });
	let response = send_and_read(
		&mut client,
		"GET /oauth/callback?error=access_denied&error_description=Nope&state=s1 HTTP/1.1\r\nHost: localhost\r\n\r\n",
	)
	.await;
	handler.await.unwrap().unwrap();
	assert!(response.starts_with("HTTP/1.1 200"), "{response}");
	assert!(response.contains("ERROR - Authorization Failed"), "{response}");
	assert!(response.contains("access_denied"), "{response}");
	match rx.await.unwrap() {
		OAuthCallbackResult::Error { error, description } => {
			assert_eq!(error, "access_denied");
			assert_eq!(description.as_deref(), Some("Nope"));
		}
		other => panic!("expected Error, got {other:?}"),
	}
}

#[serial]
#[tokio::test]
async fn handle_request_success_callback_renders_ok_page_and_delivers_token() {
	let token_url = spawn_token_stub(
		r#"{"access_token":"ext-ok-token","token_type":"bearer","expires_in":3600,"refresh_token":"ext-refresh","scope":["mcp:read"]}"#,
	)
	.await;
	let (server, mut client) = tcp_pair().await;
	let state = state_with(Some("s1"), &token_url);
	let server_name = state.server_name.clone();
	let (tx, rx) = tokio::sync::oneshot::channel();
	*state.result_tx.lock().await = Some(tx);
	let handler = tokio::spawn(async move { handle_request(server, state).await });
	let response = send_and_read(
		&mut client,
		"GET /oauth/callback?code=abc&state=s1 HTTP/1.1\r\nHost: localhost\r\n\r\n",
	)
	.await;
	handler.await.unwrap().unwrap();
	assert!(response.contains("OK - Authorization Successful"), "{response}");
	match rx.await.unwrap() {
		OAuthCallbackResult::Success {
			access_token,
			refresh_token,
			expires_in,
			scopes,
		} => {
			assert_eq!(access_token, "ext-ok-token");
			assert_eq!(refresh_token.as_deref(), Some("ext-refresh"));
			assert_eq!(expires_in, 3600);
			assert_eq!(scopes, vec!["mcp:read".to_string()]);
		}
		other => panic!("expected Success, got {other:?}"),
	}
	clear_token(&server_name, false, None, None, None).await.unwrap();
}

#[tokio::test]
async fn handle_request_tolerates_immediate_disconnect() {
	let (server, client) = tcp_pair().await;
	drop(client); // close without sending anything
	let state = state_with(Some("s1"), "https://auth.example.com/oauth/token");
	handle_request(server, state).await.expect("zero-byte read is a no-op");
}

// ------------------------------------------------------------------
// run_http_server — accept loop lifecycle
// ------------------------------------------------------------------

#[tokio::test]
async fn run_http_server_serves_requests_until_shutdown_flag_set() {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
	let addr = listener.local_addr().unwrap();
	let state = state_with(Some("s1"), "https://auth.example.com/oauth/token");
	let (tx, rx) = tokio::sync::oneshot::channel();
	*state.result_tx.lock().await = Some(tx);
	let shutdown = state.shutdown.clone();
	let server_task = tokio::spawn(async move { run_http_server(&listener, state).await });

	let mut client = tokio::net::TcpStream::connect(addr).await.unwrap();
	let response = send_and_read(
		&mut client,
		"GET /oauth/callback?error=temporarily_unavailable&state=s1 HTTP/1.1\r\n\r\n",
	)
	.await;
	assert!(response.contains("ERROR - Authorization Failed"), "{response}");
	match rx.await.unwrap() {
		OAuthCallbackResult::Error { error, .. } => assert_eq!(error, "temporarily_unavailable"),
		other => panic!("expected Error, got {other:?}"),
	}

	shutdown.store(true, Ordering::Relaxed);
	tokio::time::timeout(std::time::Duration::from_secs(3), server_task)
		.await
		.expect("server must observe shutdown within one accept tick")
		.unwrap();
}

// ------------------------------------------------------------------
// process_callback — remaining query shapes
// ------------------------------------------------------------------

#[tokio::test]
async fn process_callback_skips_malformed_and_unknown_pairs() {
	let state = state_with(Some("s1"), "https://auth.example.com/oauth/token");
	// "novalue" has no '=' and is skipped; unknown keys are ignored.
	match process_callback("novalue&foo=bar&error=access_denied&state=s1", &state).await {
		OAuthCallbackResult::Error { error, .. } => assert_eq!(error, "access_denied"),
		other => panic!("expected access_denied, got {other:?}"),
	}
}

#[tokio::test]
async fn process_callback_state_matching_trims_surrounding_whitespace() {
	let state = state_with(Some("s1"), "https://auth.example.com/oauth/token");
	// URL-encoded spaces around the state still match after trim; the request
	// then fails on the missing code — proving the state check passed.
	match process_callback("state=%20s1%20", &state).await {
		OAuthCallbackResult::Error { error, .. } => assert_eq!(error, "missing_code"),
		other => panic!("expected missing_code, got {other:?}"),
	}
}

#[tokio::test]
async fn process_callback_token_exchange_failure_is_reported() {
	// Token endpoint nothing listens on → exchange fails → token_exchange_failed.
	let state = state_with(Some("s1"), &format!("{}/oauth/token", NOTHING_LISTENS));
	match process_callback("code=abc&state=s1", &state).await {
		OAuthCallbackResult::Error { error, description } => {
			assert_eq!(error, "token_exchange_failed");
			assert!(description.unwrap().contains("Failed to exchange code"));
		}
		other => panic!("expected token_exchange_failed, got {other:?}"),
	}
}

// ------------------------------------------------------------------
// start_callback_server + present_sign_in — a client-answered sign-in
// ------------------------------------------------------------------

/// Upper bound for any single await — a hang fails fast.
const WAIT: std::time::Duration = std::time::Duration::from_secs(10);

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
	let url = Url::parse(callback_url).expect("callback url");
	let addr = format!("{}:{}", url.host_str().expect("host"), url.port().expect("port"));
	let mut client = tokio::net::TcpStream::connect(&addr)
		.await
		.expect("connect to the callback server");
	send_and_read(
		&mut client,
		&format!("GET {}{} HTTP/1.1\r\nHost: {addr}\r\n\r\n", url.path(), query),
	)
	.await
}

#[serial]
#[tokio::test]
async fn start_callback_server_completes_a_client_accepted_sign_in() {
	let server_name = format!("cb-flow-{}", uuid::Uuid::new_v4());
	let session = format!("cb-flow-session-{}", uuid::Uuid::new_v4());
	let token_url = spawn_token_stub(
		r#"{"access_token":"flow-token","token_type":"bearer","expires_in":3600,"refresh_token":"flow-refresh","scope":["mcp:read"]}"#,
	)
	.await;
	// Port 0: the server binds whatever the OS gives it and the authorization
	// URL carries that real address.
	let mut config = config_with_callback("http://127.0.0.1:0/oauth/callback");
	config.token_url = token_url;

	let mut frames = client_session(&session);
	let flow_config = config.clone();
	let flow_server = server_name.clone();
	let flow_session = session.clone();
	let flow = tokio::spawn(async move {
		start_callback_server(
			&flow_config,
			&flow_server,
			"flow-state".to_string(),
			"flow-verifier".to_string(),
			SignInChannel::Client {
				session_id: flow_session,
			},
		)
		.await
	});

	let question = next_question(&mut frames).await;
	let url = match &question.params {
		ElicitRequestParams::UrlElicitationParams { url, message, .. } => {
			assert!(message.contains(&server_name), "{message}");
			Url::parse(url).expect("authorization url")
		}
		other => panic!("expected a URL elicitation, got {other:?}"),
	};
	let params: std::collections::HashMap<String, String> = url
		.query_pairs()
		.map(|(key, value)| (key.to_string(), value.to_string()))
		.collect();
	assert_eq!(params["state"], "flow-state");
	let callback_url = &params["redirect_uri"];
	assert_ne!(callback_url, &config.callback_url, "the bound port must replace port 0");
	assert_eq!(params["code_challenge_method"], "S256");
	assert!(!params["code_challenge"].is_empty());
	assert!(crate::mcp::elicitation::resolve(
		&session,
		&question.id,
		rmcp::model::ElicitResult::new(ElicitationAction::Accept)
	));

	let response = send_callback(callback_url, "?code=flow-code&state=flow-state").await;
	assert!(response.contains("OK - Authorization Successful"), "{response}");

	let result = flow.await.expect("flow task").expect("callback result");
	match result {
		OAuthCallbackResult::Success {
			access_token,
			refresh_token,
			expires_in,
			scopes,
		} => {
			assert_eq!(access_token, "flow-token");
			assert_eq!(refresh_token.as_deref(), Some("flow-refresh"));
			assert_eq!(expires_in, 3600);
			assert_eq!(scopes, vec!["mcp:read".to_string()]);
		}
		other => panic!("expected Success, got {other:?}"),
	}

	// The token is stored under the server name — the key get_valid_token looks up.
	let stored = load_token(&server_name).await.unwrap().expect("token stored");
	assert_eq!(stored.access_token, "flow-token");
	clear_token(&server_name, false, None, None, None).await.unwrap();
	forget(&session);
}

#[serial]
#[tokio::test]
async fn start_callback_server_cancels_when_the_client_declines() {
	let server_name = format!("cb-decline-{}", uuid::Uuid::new_v4());
	let session = format!("cb-decline-session-{}", uuid::Uuid::new_v4());
	let config = config_with_callback("http://127.0.0.1:0/oauth/callback");

	let mut frames = client_session(&session);
	let flow_config = config.clone();
	let flow_server = server_name.clone();
	let flow_session = session.clone();
	let flow = tokio::spawn(async move {
		start_callback_server(
			&flow_config,
			&flow_server,
			"declined-state".to_string(),
			"verifier".to_string(),
			SignInChannel::Client {
				session_id: flow_session,
			},
		)
		.await
	});

	let question = next_question(&mut frames).await;
	assert!(crate::mcp::elicitation::resolve(
		&session,
		&question.id,
		rmcp::model::ElicitResult::new(ElicitationAction::Decline)
	));

	let result = flow.await.expect("flow task").expect("callback result");
	assert!(matches!(result, OAuthCallbackResult::Cancelled), "{result:?}");
	assert_eq!(load_token(&server_name).await.unwrap(), None);
	forget(&session);
}

#[tokio::test]
async fn handle_request_accepts_a_request_line_without_a_protocol_version() {
	let (server, mut client) = tcp_pair().await;
	let state = state_with(Some("s1"), "https://auth.example.com/oauth/token");
	let (tx, rx) = tokio::sync::oneshot::channel();
	*state.result_tx.lock().await = Some(tx);
	let handler = tokio::spawn(async move { handle_request(server, state).await });

	// No " HTTP/1.1" after the query: the whole remainder is the query string.
	let response = send_and_read(&mut client, "GET /oauth/callback?error=access_denied&state=s1\r\n\r\n").await;
	handler.await.unwrap().unwrap();

	assert!(response.contains("ERROR - Authorization Failed"), "{response}");
	match rx.await.unwrap() {
		OAuthCallbackResult::Error { error, .. } => assert_eq!(error, "access_denied"),
		other => panic!("expected Error, got {other:?}"),
	}
}

#[tokio::test]
async fn handle_request_without_a_query_reports_a_missing_state() {
	let (server, mut client) = tcp_pair().await;
	let state = state_with(Some("s1"), "https://auth.example.com/oauth/token");
	let (tx, rx) = tokio::sync::oneshot::channel();
	*state.result_tx.lock().await = Some(tx);
	let handler = tokio::spawn(async move { handle_request(server, state).await });

	let response = send_and_read(&mut client, "GET /oauth/callback HTTP/1.1\r\nHost: localhost\r\n\r\n").await;
	handler.await.unwrap().unwrap();

	assert!(response.contains("ERROR - Authorization Failed"), "{response}");
	match rx.await.unwrap() {
		OAuthCallbackResult::Error { error, description } => {
			assert_eq!(error, "missing_state");
			assert_eq!(description.as_deref(), Some("State parameter missing from callback"));
		}
		other => panic!("expected Error, got {other:?}"),
	}
}

#[tokio::test]
async fn handle_request_matches_configured_callback_path_and_rejects_prefix_lookalikes() {
	let mut state = state_with(Some("s1"), "https://auth.example.com/oauth/token");
	state.config.callback_url = "http://127.0.0.1:34567/custom/cb".to_string();
	state.redirect_uri = "http://127.0.0.1:34567/custom/cb".to_string();
	let (tx, rx) = tokio::sync::oneshot::channel();
	*state.result_tx.lock().await = Some(tx);

	// Prefix lookalikes must return 404 without consuming auth_state or result_tx.
	for lookalike in [
		"GET /custom/cb/extra?code=abc&state=s1 HTTP/1.1\r\nHost: localhost\r\n\r\n",
		"GET /custom/cb2?code=abc&state=s1 HTTP/1.1\r\nHost: localhost\r\n\r\n",
		"POST /custom/cb?code=abc&state=s1 HTTP/1.1\r\nHost: localhost\r\n\r\n",
	] {
		let (server, mut client) = tcp_pair().await;
		let state_clone = state.clone();
		let handler = tokio::spawn(async move { handle_request(server, state_clone).await });
		let response = send_and_read(&mut client, lookalike).await;
		handler.await.unwrap().unwrap();
		assert!(response.starts_with("HTTP/1.1 404"), "for {lookalike:?}: {response}");
	}

	// Exact configured path succeeds and delivers the callback result.
	let (server, mut client) = tcp_pair().await;
	let handler = tokio::spawn(async move { handle_request(server, state).await });
	let response = send_and_read(
		&mut client,
		"GET /custom/cb?error=access_denied&state=s1 HTTP/1.1\r\nHost: localhost\r\n\r\n",
	)
	.await;
	handler.await.unwrap().unwrap();
	assert!(response.starts_with("HTTP/1.1 200"), "{response}");
	match rx.await.unwrap() {
		OAuthCallbackResult::Error { error, .. } => assert_eq!(error, "access_denied"),
		other => panic!("expected Error, got {other:?}"),
	}
}

#[tokio::test]
async fn process_callback_decodes_form_urlencoded_plus_as_space() {
	let state = state_with(Some("s1"), "https://auth.example.com/oauth/token");
	match process_callback(
		"error=access_denied&error_description=The+user+denied+a%2Bb+access&state=s1",
		&state,
	)
	.await
	{
		OAuthCallbackResult::Error { error, description } => {
			assert_eq!(error, "access_denied");
			assert_eq!(description.as_deref(), Some("The user denied a+b access"));
		}
		other => panic!("expected access_denied, got {other:?}"),
	}
}

#[serial]
#[tokio::test]
async fn handle_request_reads_long_callback_request_lines_beyond_4kib() {
	let token_url = spawn_token_stub(
		r#"{"access_token":"long-code-token","token_type":"bearer","expires_in":3600,"scope":["mcp:read"]}"#,
	)
	.await;
	let (server, mut client) = tcp_pair().await;
	let state = state_with(Some("long-state"), &token_url);
	let server_name = state.server_name.clone();
	let (tx, rx) = tokio::sync::oneshot::channel();
	*state.result_tx.lock().await = Some(tx);

	let long_code = "a".repeat(5200);
	let request = format!("GET /oauth/callback?code={long_code}&state=long-state HTTP/1.1\r\nHost: localhost\r\n\r\n");
	let handler = tokio::spawn(async move { handle_request(server, state).await });
	let response = send_and_read(&mut client, &request).await;
	handler.await.unwrap().unwrap();

	assert!(response.contains("OK - Authorization Successful"), "{response}");
	match rx.await.unwrap() {
		OAuthCallbackResult::Success { access_token, .. } => assert_eq!(access_token, "long-code-token"),
		other => panic!("expected Success, got {other:?}"),
	}
	clear_token(&server_name, false, None, None, None).await.unwrap();
}

#[tokio::test]
async fn handle_request_escapes_html_in_error_page() {
	let (server, mut client) = tcp_pair().await;
	let state = state_with(Some("s1"), "https://auth.example.com/oauth/token");
	let (tx, rx) = tokio::sync::oneshot::channel();
	*state.result_tx.lock().await = Some(tx);
	let handler = tokio::spawn(async move { handle_request(server, state).await });
	let response = send_and_read(
		&mut client,
		"GET /oauth/callback?error=invalid%3Creq%3E&error_description=Bad+%3Cscope%3E+%26+%22quote%22&state=s1 HTTP/1.1\r\nHost: localhost\r\n\r\n",
	)
	.await;
	handler.await.unwrap().unwrap();
	let _ = rx.await.unwrap();

	assert!(response.contains("invalid&lt;req&gt;"), "{response}");
	assert!(
		response.contains("Bad &lt;scope&gt; &amp; &quot;quote&quot;"),
		"{response}"
	);
	assert!(!response.contains("<scope>"), "{response}");
}

#[serial]
#[tokio::test]
async fn start_callback_server_supports_custom_path_and_ipv6_loopback() {
	// First verify an IPv4 callback_url with a custom path end-to-end.
	let server_name = format!("cb-custom-{}", uuid::Uuid::new_v4());
	let session = format!("cb-custom-session-{}", uuid::Uuid::new_v4());
	let token_url = spawn_token_stub(
		r#"{"access_token":"custom-path-token","token_type":"bearer","expires_in":3600,"scope":["mcp:read"]}"#,
	)
	.await;
	let mut config = config_with_callback("http://127.0.0.1:0/custom/cb");
	config.token_url = token_url.clone();

	let mut frames = client_session(&session);
	let flow_config = config.clone();
	let flow_server = server_name.clone();
	let flow_session = session.clone();
	let flow = tokio::spawn(async move {
		start_callback_server(
			&flow_config,
			&flow_server,
			"custom-state".to_string(),
			"custom-verifier".to_string(),
			SignInChannel::Client {
				session_id: flow_session,
			},
		)
		.await
	});

	let question = next_question(&mut frames).await;
	let auth_url = match &question.params {
		ElicitRequestParams::UrlElicitationParams { url, .. } => Url::parse(url).expect("auth url"),
		other => panic!("expected URL elicitation, got {other:?}"),
	};
	let params: std::collections::HashMap<String, String> = auth_url
		.query_pairs()
		.map(|(k, v)| (k.to_string(), v.to_string()))
		.collect();
	let callback_url = &params["redirect_uri"];
	assert!(callback_url.ends_with("/custom/cb"), "{callback_url}");
	assert!(crate::mcp::elicitation::resolve(
		&session,
		&question.id,
		rmcp::model::ElicitResult::new(ElicitationAction::Accept)
	));

	let response = send_callback(callback_url, "?code=custom-code&state=custom-state").await;
	assert!(response.contains("OK - Authorization Successful"), "{response}");
	match flow.await.expect("flow task").expect("callback result") {
		OAuthCallbackResult::Success { access_token, .. } => assert_eq!(access_token, "custom-path-token"),
		other => panic!("expected Success, got {other:?}"),
	}
	clear_token(&server_name, false, None, None, None).await.unwrap();
	forget(&session);

	// Skip the IPv6 loopback check only on hosts where ::1 is unavailable.
	if tokio::net::TcpListener::bind((std::net::Ipv6Addr::LOCALHOST, 0))
		.await
		.is_err()
	{
		return;
	}

	let v6_server = format!("cb-v6-{}", uuid::Uuid::new_v4());
	let v6_session = format!("cb-v6-session-{}", uuid::Uuid::new_v4());
	let mut v6_config = config_with_callback("http://[::1]:0/v6/cb");
	v6_config.token_url = token_url;

	let mut v6_frames = client_session(&v6_session);
	let fc = v6_config.clone();
	let fs = v6_server.clone();
	let fsid = v6_session.clone();
	let v6_flow = tokio::spawn(async move {
		start_callback_server(
			&fc,
			&fs,
			"v6-state".to_string(),
			"v6-verifier".to_string(),
			SignInChannel::Client { session_id: fsid },
		)
		.await
	});

	let v6_question = next_question(&mut v6_frames).await;
	let v6_auth_url = match &v6_question.params {
		ElicitRequestParams::UrlElicitationParams { url, .. } => Url::parse(url).expect("v6 auth url"),
		other => panic!("expected URL elicitation, got {other:?}"),
	};
	let v6_params: std::collections::HashMap<String, String> = v6_auth_url
		.query_pairs()
		.map(|(k, v)| (k.to_string(), v.to_string()))
		.collect();
	let v6_callback = &v6_params["redirect_uri"];
	assert!(v6_callback.starts_with("http://[::1]:"), "{v6_callback}");
	assert!(v6_callback.ends_with("/v6/cb"), "{v6_callback}");
	assert!(crate::mcp::elicitation::resolve(
		&v6_session,
		&v6_question.id,
		rmcp::model::ElicitResult::new(ElicitationAction::Accept)
	));

	let v6_url = Url::parse(v6_callback).expect("v6 callback url");
	let mut v6_client = tokio::net::TcpStream::connect((std::net::Ipv6Addr::LOCALHOST, v6_url.port().unwrap()))
		.await
		.expect("connect to IPv6 callback server");
	let v6_response = send_and_read(
		&mut v6_client,
		&format!(
			"GET {}?code=v6-code&state=v6-state HTTP/1.1\r\nHost: [::1]\r\n\r\n",
			v6_url.path()
		),
	)
	.await;
	assert!(v6_response.contains("OK - Authorization Successful"), "{v6_response}");
	match v6_flow.await.expect("v6 flow task").expect("v6 callback result") {
		OAuthCallbackResult::Success { access_token, .. } => assert_eq!(access_token, "custom-path-token"),
		other => panic!("expected Success, got {other:?}"),
	}
	clear_token(&v6_server, false, None, None, None).await.unwrap();
	forget(&v6_session);
}

#[tokio::test]
async fn handle_request_reads_a_request_line_split_across_packets() {
	let (server, mut client) = tcp_pair().await;
	let state = state_with(Some("s1"), "https://auth.example.com/oauth/token");
	let (tx, rx) = tokio::sync::oneshot::channel();
	*state.result_tx.lock().await = Some(tx);
	let handler = tokio::spawn(async move { handle_request(server, state).await });

	// The first part arrives alone, so the server reads a short chunk without a line end.
	client.write_all(b"GET /oauth/callback?error=access_").await.unwrap();
	client.flush().await.unwrap();
	tokio::time::sleep(std::time::Duration::from_millis(50)).await;
	let response = send_and_read(&mut client, "denied&state=s1 HTTP/1.1\r\nHost: localhost\r\n\r\n").await;
	handler.await.unwrap().unwrap();

	assert!(response.contains("ERROR - Authorization Failed"), "{response}");
	match rx.await.unwrap() {
		OAuthCallbackResult::Error { error, .. } => assert_eq!(error, "access_denied"),
		other => panic!("expected Error, got {other:?}"),
	}
}

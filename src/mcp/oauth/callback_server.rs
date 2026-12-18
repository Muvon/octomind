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

// OAuth 2.1 Callback Server

use super::OAuthConfig;
use crate::mcp::oauth::flow::{token_expires_at, NON_EXPIRING_TOKEN_SECS};
use crate::mcp::oauth::token_store::{save_token, TokenMetadata};
use anyhow::{anyhow, Result};
use rmcp::model::{ElicitRequestParams, ElicitationAction};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::Mutex;
use url::Url;

#[derive(Clone)]
struct CallbackServerState {
	auth_state: Arc<Mutex<Option<String>>>,
	result_tx: Arc<Mutex<Option<tokio::sync::oneshot::Sender<OAuthCallbackResult>>>>,
	shutdown: Arc<AtomicBool>,
	config: OAuthConfig,
	/// MCP config server name — the token-store key. Tokens are looked up by
	/// server name (get_valid_token), so they MUST be saved under it too; the
	/// client_id (the shared CIMD URL or a DCR-assigned id) doesn't identify the server.
	server_name: String,
	code_verifier: String,
	redirect_uri: String,
}

/// Who is shown the authorization URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SignInChannel {
	/// The person at the interactive CLI: the browser opens on this machine.
	Terminal,
	/// A WebSocket or ACP client, sent the URL as a URL-mode elicitation.
	Client { session_id: String },
}

#[derive(Debug, Clone)]
pub enum OAuthCallbackResult {
	Success {
		access_token: String,
		refresh_token: Option<String>,
		expires_in: u64,
		scopes: Vec<String>,
	},
	Error {
		error: String,
		description: Option<String>,
	},
	Cancelled,
	Timeout,
}

const DEFAULT_CALLBACK_TIMEOUT_SECS: u64 = 300;
const REQUEST_READ_CHUNK_BYTES: usize = 4096;
const MAX_REQUEST_BYTES: usize = 16 * 1024;

pub async fn start_callback_server(
	config: &OAuthConfig,
	server_name: &str,
	auth_state: String,
	code_verifier: String,
	channel: SignInChannel,
) -> Result<OAuthCallbackResult> {
	// Parse the configured callback_url to extract host and port
	let callback_url = &config.callback_url;
	let parsed_url = Url::parse(callback_url).map_err(|e| anyhow!("Invalid callback_url '{}': {}", callback_url, e))?;

	let host = parsed_url
		.host()
		.ok_or_else(|| anyhow!("callback_url must have a host"))?
		.to_owned();

	let port = parsed_url
		.port()
		.or_else(|| {
			// Default port based on scheme
			match parsed_url.scheme() {
				"http" => Some(80),
				"https" => Some(443),
				_ => None,
			}
		})
		.ok_or_else(|| anyhow!("callback_url must have a valid port"))?;

	// Bind to the configured host:port. A port of 0 asks the OS for a free one
	// (RFC 8252 §7.3 lets a native client use any port on a loopback redirect),
	// and the authorization server must be told the port actually bound.
	// Bind parsed IP literals directly so IPv6 hosts like "[::1]" are not passed to DNS with brackets.
	let listener = match host {
		url::Host::Ipv4(ip) => TcpListener::bind(std::net::SocketAddr::from((ip, port))).await?,
		url::Host::Ipv6(ip) => TcpListener::bind(std::net::SocketAddr::from((ip, port))).await?,
		url::Host::Domain(domain) => TcpListener::bind((domain.as_str(), port)).await?,
	};
	let bound_port = listener.local_addr()?.port();

	let redirect_uri = if bound_port == port {
		// A configured port behaves exactly as before: the exact callback_url.
		callback_url.clone()
	} else {
		let mut bound = parsed_url.clone();
		bound
			.set_port(Some(bound_port))
			.map_err(|_| anyhow!("callback_url cannot carry a port"))?;
		bound.to_string()
	};

	// Build authorization URL with the configured redirect_uri
	// Use the code_verifier passed to this function to generate the challenge
	let code_challenge = {
		use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
		use sha2::{Digest, Sha256};
		URL_SAFE_NO_PAD.encode(Sha256::digest(code_verifier.as_bytes()))
	};
	let authorization_url =
		crate::mcp::oauth::build_authorization_url(config, &code_challenge, &auth_state, &redirect_uri);

	let callback_state = CallbackServerState {
		auth_state: Arc::new(Mutex::new(Some(auth_state))),
		result_tx: Arc::new(Mutex::new(None)),
		shutdown: Arc::new(AtomicBool::new(false)),
		config: config.clone(),
		server_name: server_name.to_string(),
		code_verifier,
		redirect_uri: redirect_uri.clone(),
	};

	let (result_tx_channel, result_rx) = tokio::sync::oneshot::channel();

	{
		let mut tx = callback_state.result_tx.lock().await;
		*tx = Some(result_tx_channel);
	}

	let server_state = callback_state.clone();
	let server_handle = tokio::spawn(async move {
		run_http_server(&listener, server_state).await;
	});

	if !present_sign_in(&channel, server_name, &authorization_url).await {
		callback_state.shutdown.store(true, Ordering::Relaxed);
		let _ = tokio::time::timeout(std::time::Duration::from_secs(5), server_handle).await;
		return Ok(OAuthCallbackResult::Cancelled);
	}

	let timeout = std::time::Duration::from_secs(DEFAULT_CALLBACK_TIMEOUT_SECS);
	let result = tokio::time::timeout(timeout, async {
		result_rx.await.map_err(|e| anyhow!("Result channel closed: {}", e))
	})
	.await;

	callback_state.shutdown.store(true, Ordering::Relaxed);
	let _ = tokio::time::timeout(std::time::Duration::from_secs(5), server_handle).await;

	match result {
		Ok(Ok(callback_result)) => Ok(callback_result),
		Ok(Err(e)) => Err(anyhow!("Failed to receive OAuth result: {}", e)),
		Err(_) => Err(anyhow!("OAuth callback timed out after {} seconds", timeout.as_secs())),
	}
}

async fn run_http_server(listener: &TcpListener, state: CallbackServerState) {
	loop {
		if state.shutdown.load(Ordering::Relaxed) {
			break;
		}

		let accept_result = tokio::time::timeout(std::time::Duration::from_secs(1), listener.accept()).await;

		match accept_result {
			Ok(Ok((stream, _addr))) => {
				let state_clone = state.clone();
				tokio::spawn(async move {
					let _ = handle_request(stream, state_clone).await;
				});
			}
			Ok(Err(e)) => tracing::debug!("Accept error: {}", e),
			Err(_) => continue,
		}
	}
}

fn parse_callback_query<'a>(request_line: &'a str, expected_path: &str) -> Option<&'a str> {
	let mut parts = request_line.split_ascii_whitespace();
	if parts.next()? != "GET" {
		return None;
	}
	let target = parts.next()?;
	let (path, query) = match target.split_once('?') {
		Some((path, query)) => (path, query),
		None => (target, ""),
	};
	(path == expected_path).then_some(query)
}

fn escape_html(input: &str) -> String {
	let mut escaped = String::with_capacity(input.len());
	for ch in input.chars() {
		match ch {
			'&' => escaped.push_str("&amp;"),
			'<' => escaped.push_str("&lt;"),
			'>' => escaped.push_str("&gt;"),
			'"' => escaped.push_str("&quot;"),
			'\'' => escaped.push_str("&#39;"),
			_ => escaped.push(ch),
		}
	}
	escaped
}

async fn read_request_head(stream: &mut tokio::net::TcpStream) -> Result<Vec<u8>> {
	let mut request = Vec::new();
	let mut chunk = [0u8; REQUEST_READ_CHUNK_BYTES];
	while request.len() < MAX_REQUEST_BYTES {
		let limit = (MAX_REQUEST_BYTES - request.len()).min(chunk.len());
		let bytes_read = stream.read(&mut chunk[..limit]).await?;
		if bytes_read == 0 {
			break;
		}
		request.extend_from_slice(&chunk[..bytes_read]);
		// A long authorization code (>4 KiB) or a slow network splits the request line
		// across reads: keep reading until it ends. A client that never ends it stalls
		// only its own connection task.
		if request.contains(&b'\n') {
			break;
		}
	}
	Ok(request)
}

async fn handle_request(mut stream: tokio::net::TcpStream, state: CallbackServerState) -> Result<()> {
	let raw_request = read_request_head(&mut stream).await?;
	if raw_request.is_empty() {
		return Ok(());
	}

	let request = String::from_utf8_lossy(&raw_request);

	// Parse the request line to extract path and query
	// Format: "GET /path?query HTTP/1.1"
	let request_line = match request.lines().next() {
		Some(line) => line.trim(),
		None => return Ok(()),
	};

	let redirect_uri = Url::parse(&state.redirect_uri).expect("redirect_uri is built from a parsed callback_url");
	if let Some(query) = parse_callback_query(request_line, redirect_uri.path()) {
		crate::log_debug!("OAuth callback query: {:?}", query);
		let result = process_callback(query, &state).await;

		let body = match &result {
			OAuthCallbackResult::Success { .. } => {
				"<html><body style='font-family: sans-serif; text-align: center; padding: 50px;'>\
				<h1 style='color: #28a745;'>OK - Authorization Successful!</h1>\
				<p>You can close this window and return to Octomind.</p></body></html>"
					.to_string()
			}
			OAuthCallbackResult::Error { error, description } => {
				format!(
					"<html><body style='font-family: sans-serif; text-align: center; padding: 50px;'>\
					<h1 style='color: #dc3545;'>ERROR - Authorization Failed</h1>\
					<p style='color: #dc3545;'>{}</p>\
					<p>{}</p></body></html>",
					escape_html(error),
					escape_html(description.as_deref().unwrap_or(""))
				)
			}
			OAuthCallbackResult::Cancelled => {
				"<html><body style='font-family: sans-serif; text-align: center; padding: 50px;'>\
				<h1 style='color: #ffc107;'>WARNING - Authorization Cancelled</h1></body></html>"
					.to_string()
			}
			OAuthCallbackResult::Timeout => {
				"<html><body style='font-family: sans-serif; text-align: center; padding: 50px;'>\
				<h1 style='color: #6c757d;'>TIMEOUT - Authorization Timed Out</h1></body></html>"
					.to_string()
			}
		};

		let response = format!(
			"HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\n\r\n{}",
			body.len(),
			body
		);
		stream.write_all(response.as_bytes()).await?;

		let mut tx = state.result_tx.lock().await;
		if let Some(tx) = tx.take() {
			let _ = tx.send(result);
		}
	} else {
		let body = "<html><body><h1>404 Not Found</h1></body></html>";
		let response = format!(
			"HTTP/1.1 404 Not Found\r\nContent-Length: {}\r\n\r\n{}",
			body.len(),
			body
		);
		stream.write_all(response.as_bytes()).await?;
	}

	Ok(())
}

async fn process_callback(query: &str, state: &CallbackServerState) -> OAuthCallbackResult {
	let mut code = None;
	let mut callback_state = None;
	let mut error = None;
	let mut error_description = None;

	for pair in query.split('&') {
		if !pair.contains('=') {
			continue;
		}
		let Some((key, value)) = url::form_urlencoded::parse(pair.as_bytes()).next() else {
			continue;
		};
		let value = value.into_owned();
		crate::log_debug!("OAuth callback param: {} = {:?}", key, value);
		match key.as_ref() {
			"code" => code = Some(value),
			"state" => callback_state = Some(value),
			"error" => error = Some(value),
			"error_description" => error_description = Some(value),
			_ => {}
		}
	}

	if let Some(e) = error {
		return OAuthCallbackResult::Error {
			error: e,
			description: error_description,
		};
	}

	let expected_state = state.auth_state.lock().await.take();

	match (callback_state, expected_state) {
		(Some(got), Some(expected)) if got.trim() == expected.trim() => {}
		(Some(got), Some(expected)) => {
			return OAuthCallbackResult::Error {
				error: "invalid_state".to_string(),
				description: Some(format!(
					"Expected: {}, Got: {} (len: {} vs {})",
					expected,
					got,
					expected.len(),
					got.len()
				)),
			};
		}
		(None, Some(_)) => {
			return OAuthCallbackResult::Error {
				error: "missing_state".to_string(),
				description: Some("State parameter missing from callback".to_string()),
			};
		}
		_ => {
			return OAuthCallbackResult::Error {
				error: "state_already_used".to_string(),
				description: Some("Callback already processed".to_string()),
			};
		}
	}

	let code = match code {
		Some(c) if !c.trim().is_empty() => c,
		_ => {
			return OAuthCallbackResult::Error {
				error: "missing_code".to_string(),
				description: Some("Authorization code missing from callback".to_string()),
			};
		}
	};

	finish_sign_in(
		&state.config,
		&state.server_name,
		&code,
		&state.code_verifier,
		&state.redirect_uri,
		false,
	)
	.await
}

pub(super) async fn finish_sign_in(
	config: &OAuthConfig,
	server_name: &str,
	code: &str,
	code_verifier: &str,
	redirect_uri: &str,
	private: bool,
) -> OAuthCallbackResult {
	match super::flow::exchange_code(config, code, code_verifier, redirect_uri, private).await {
		Ok(token_response) => {
			// Clone all values before consuming the struct
			let refresh_token = token_response.refresh_token.clone();
			let scopes = token_response.scope.clone().unwrap_or_default();
			let access_token = token_response.access_token.clone();
			let expires_in = token_response.expires_in;

			let expires_at = token_expires_at(expires_in);

			let metadata = TokenMetadata {
				server_name: server_name.to_string(),
				access_token: access_token.clone(),
				refresh_token: refresh_token.clone(),
				expires_at,
				scopes: scopes.clone(),
			};
			// Save under the server name — the key get_valid_token looks up.
			if let Err(e) = save_token(server_name, &metadata).await {
				crate::log_error!("Failed to persist OAuth token for '{}': {}", server_name, e);
				return OAuthCallbackResult::Error {
					error: "token_storage_failed".into(),
					description: Some(
						"Octomind could not save the sign-in. Check the data directory is writable.".into(),
					),
				};
			}

			OAuthCallbackResult::Success {
				access_token,
				refresh_token,
				expires_in: if expires_in > 0 {
					expires_in
				} else {
					NON_EXPIRING_TOKEN_SECS
				},
				scopes,
			}
		}
		Err(e) => OAuthCallbackResult::Error {
			error: "token_exchange_failed".to_string(),
			description: Some(format!("Failed to exchange code: {}", e)),
		},
	}
}

/// Show the authorization URL to whoever answers the session; `false` = they declined.
async fn present_sign_in(channel: &SignInChannel, server_name: &str, url: &str) -> bool {
	match channel {
		SignInChannel::Terminal => {
			// Starting the interactive CLI is the consent. The URL is printed too, for
			// terminals where no browser can open (SSH, containers).
			eprintln!("Sign in to MCP server '{}' in your browser:\n{}", server_name, url);
			if let Err(e) = open::that(url) {
				eprintln!("Could not open the browser ({}). Open the URL manually.", e);
			}
			true
		}
		SignInChannel::Client { session_id } => {
			let params = ElicitRequestParams::UrlElicitationParams {
				meta: None,
				message: format!("Sign in to MCP server '{}' to let Octomind use it.", server_name),
				url: url.to_string(),
				elicitation_id: uuid::Uuid::new_v4().to_string(),
			};
			match crate::mcp::elicitation::ask(server_name, Some(session_id.as_str()), None, params).await {
				Ok(answer) => answer.action == ElicitationAction::Accept,
				Err(e) => {
					crate::log_error!("OAuth sign-in request for '{}' failed: {}", server_name, e.message);
					false
				}
			}
		}
	}
}

#[cfg(test)]
#[path = "callback_server_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "callback_server_tests.rs"]
mod callback_server_tests;

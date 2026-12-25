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

//! OAuth 2.1 + PKCE Authentication for MCP Servers
//!
//! Supports MCP Authorization Discovery (RFC 9728) - automatic OAuth endpoint discovery.
//! All OAuth configuration is discovered automatically via RFC 9728/8414 metadata;
//! no manual user configuration is needed.

pub(crate) mod browser;
pub mod callback_server;
pub mod cimd;
pub mod discovery;
pub mod flow;
pub mod token_store;

// Re-export commonly used types
pub use callback_server::{start_callback_server, OAuthCallbackResult, SignInChannel};
pub use cimd::resolve_client_id;
pub use discovery::{clear_all_discovered_oauth_cache, clear_discovered_oauth_cache, discover_oauth_from_mcp_server};
pub use flow::{
	build_authorization_url, exchange_code_for_token, generate_pkce_pair, generate_state, is_token_expired,
	refresh_access_token, token_expires_at, OAuthTokenResponse, PkcePair, RefreshError, INVALID_CLIENT_ERROR,
};
pub use token_store::{clear_token, get_valid_token, load_token, save_token, TokenMetadata, TokenResult};

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::LazyLock;
use tokio::sync::Mutex;
use url::Url;

/// Internal OAuth 2.1 + PKCE configuration for MCP servers.
///
/// This struct is built automatically from RFC 9728/8414 discovery metadata.
/// It is NOT user-configurable — all fields come from the authorization server.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq)]
pub struct OAuthConfig {
	/// The OAuth client ID (from CIMD, DCR, or known public client).
	pub client_id: String,

	/// The OAuth client secret (empty for public clients using PKCE).
	#[serde(default)]
	pub client_secret: String,

	/// The OAuth authorization endpoint URL.
	pub authorization_url: String,

	/// The OAuth token endpoint URL.
	pub token_url: String,

	/// The OAuth authorization callback URL (local callback server).
	pub callback_url: String,

	/// List of OAuth scopes to request.
	#[serde(default)]
	pub scopes: Vec<String>,

	/// Optional state parameter for CSRF protection.
	#[serde(skip_serializing_if = "Option::is_none")]
	pub state: Option<String>,

	/// Protected resource identifier (RFC 9728 §2.1). Sent as the `resource`
	/// parameter in authorization and token requests so the authorization
	/// server can issue audience-scoped tokens.
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub resource: Option<String>,
}

/// How long before its expiry a stored access token is renewed.
const REFRESH_BUFFER_SECONDS: u64 = 300;

impl OAuthConfig {
	/// Creates a new OAuthConfig with all required fields.
	pub fn new(
		client_id: String,
		client_secret: String,
		authorization_url: String,
		token_url: String,
		callback_url: String,
		scopes: Vec<String>,
	) -> Self {
		Self {
			client_id,
			client_secret,
			authorization_url,
			token_url,
			callback_url,
			scopes,
			state: None,
			resource: None,
		}
	}

	/// Validates the OAuth configuration.
	pub fn validate(&self) -> Result<(), String> {
		if self.client_id.trim().is_empty() {
			return Err("OAuth client_id cannot be empty".to_string());
		}

		let auth_url = Url::parse(&self.authorization_url)
			.map_err(|e| format!("OAuth authorization_url is invalid: {}. Must be a valid URL", e))?;

		if auth_url.scheme() != "https"
			&& auth_url.host_str() != Some("localhost")
			&& auth_url.host_str() != Some("127.0.0.1")
		{
			return Err("OAuth authorization_url must use HTTPS or http://localhost/http://127.0.0.1".to_string());
		}

		let token_url = Url::parse(&self.token_url)
			.map_err(|e| format!("OAuth token_url is invalid: {}. Must be a valid URL", e))?;

		if token_url.scheme() != "https"
			&& token_url.host_str() != Some("localhost")
			&& token_url.host_str() != Some("127.0.0.1")
		{
			return Err("OAuth token_url must use HTTPS or http://localhost/http://127.0.0.1".to_string());
		}

		let callback_url = Url::parse(&self.callback_url)
			.map_err(|e| format!("OAuth callback_url is invalid: {}. Must be a valid URL", e))?;

		if callback_url.scheme() != "http" && callback_url.scheme() != "https" {
			return Err("OAuth callback_url must use HTTP or HTTPS".to_string());
		}

		for scope in &self.scopes {
			if scope.trim().is_empty() {
				return Err("OAuth scopes cannot contain empty strings".to_string());
			}
		}

		Ok(())
	}
}

// Queue same-process waiters asynchronously before taking the cross-process lock.
lazy_static::lazy_static! {
	static ref OAUTH_LOCKS: Arc<Mutex<HashMap<String, Arc<Mutex<()>>>>> = Arc::new(Mutex::new(HashMap::new()));
}

/// Starts the complete OAuth authorization flow. `server_name` keys the token
/// store — it must be the MCP config server name that lookups use.
pub async fn start_oauth_flow(config: &OAuthConfig, server_name: &str) -> Result<OAuthCallbackResult, anyhow::Error> {
	start_oauth_flow_via(config, server_name, browser::Origin::current(None)).await
}

async fn start_oauth_flow_via(
	config: &OAuthConfig,
	server_name: &str,
	origin: Option<browser::Origin>,
) -> anyhow::Result<OAuthCallbackResult> {
	config
		.validate()
		.map_err(|e| anyhow::anyhow!("OAuth config validation failed: {}", e))?;
	if let Some(origin) = origin {
		return browser_sign_in(config, server_name, origin).await;
	}
	let channel = sign_in_channel(server_name)?;

	let pkce = generate_pkce_pair();
	let state = generate_state();

	// Start callback server using the configured callback_url
	let result = start_callback_server(config, server_name, state, pkce.code_verifier, channel).await?;

	Ok(result)
}

async fn browser_sign_in(
	config: &OAuthConfig,
	server_name: &str,
	origin: browser::Origin,
) -> anyhow::Result<OAuthCallbackResult> {
	use browser::{Request, Status};

	let browser::Origin {
		transport,
		id,
		resource,
	} = origin;
	let redirect_uri = transport.redirect_uri.as_str();
	anyhow::ensure!(
		config.callback_url == redirect_uri,
		"OAuth callback does not match registration"
	);
	let pkce = generate_pkce_pair();
	let state = generate_state();
	let url = build_authorization_url(config, &pkce.code_challenge, &state, redirect_uri);
	let (send, receive) = tokio::sync::oneshot::channel();
	let pending = transport
		.begin(
			Request {
				session_id: String::new(),
				id,
				server: server_name.to_string(),
				url,
				resource,
				via: None,
			},
			Box::new(move |response| {
				let _ = send.send(response);
			}),
		)
		.ok_or_else(|| anyhow::anyhow!("Could not open an OAuth request"))?;

	let result = match tokio::time::timeout(browser::TIMEOUT, receive).await {
		Err(_) => OAuthCallbackResult::Timeout,
		Ok(Err(_)) => OAuthCallbackResult::Cancelled,
		// The client has nobody to ask right now: the work goes on without the server.
		Ok(Ok(response)) if response.error.as_deref() == Some("interaction_required") => {
			pending.finish(Status::Cancelled);
			let nobody = SignInUnavailable {
				server_name: server_name.to_string(),
			};
			return Err(report_sign_in_unavailable(nobody.into(), server_name));
		}
		Ok(Ok(response)) => match response.code {
			Some(code) => {
				callback_server::finish_sign_in(config, server_name, &code, &pkce.code_verifier, redirect_uri, true)
					.await
			}
			None if response.error.as_deref() == Some("access_denied") => OAuthCallbackResult::Cancelled,
			None => OAuthCallbackResult::Error {
				error: "authorization_failed".into(),
				description: None,
			},
		},
	};
	let status = match result {
		OAuthCallbackResult::Success { .. } => Status::Connected,
		OAuthCallbackResult::Cancelled => Status::Cancelled,
		OAuthCallbackResult::Error { .. } => Status::Failed,
		OAuthCallbackResult::Timeout => Status::Expired,
	};
	pending.finish(status);
	Ok(result)
}

/// No one in the calling session can complete a browser sign-in. Callers match
/// it to wait for an interactive session instead of reporting a failure.
#[derive(Debug, thiserror::Error)]
#[error(
	"MCP server '{server_name}' needs an OAuth sign-in, but nobody in this session can complete it — sign in once from an interactive octomind session"
)]
pub struct SignInUnavailable {
	pub server_name: String,
}

/// A browser sign-in needs a person, so it goes to whoever answers the calling
/// session's elicitations. With nobody there (piped runs, sessionless startup or
/// health checks, clients without elicitation) it fails fast instead of opening
/// a browser no one watches and blocking on the callback.
fn sign_in_channel(server_name: &str) -> Result<SignInChannel, anyhow::Error> {
	let nobody = || {
		anyhow::Error::new(SignInUnavailable {
			server_name: server_name.to_string(),
		})
	};
	let session_id = match crate::session::context::current_session_id() {
		Some(session_id) if !crate::agent::inputs::in_non_interactive_scope() => session_id,
		_ => return Err(nobody()),
	};
	match crate::mcp::elicitation::answerer(&session_id) {
		Some(crate::mcp::elicitation::Answerer::Terminal) => Ok(SignInChannel::Terminal),
		Some(crate::mcp::elicitation::Answerer::Client) => Ok(SignInChannel::Client { session_id }),
		None => Err(report_sign_in_unavailable(nobody(), server_name)),
	}
}

/// Servers whose missing sign-in this process already reported.
static SIGN_IN_REPORTED: LazyLock<std::sync::Mutex<HashSet<String>>> = LazyLock::new(Default::default);

/// A session nobody answers (a piped or JSONL run, a client without
/// elicitation) goes on without the server's tools, and nothing else says why:
/// report it once per server. Sessionless calls stay quiet, because startup and
/// health checks retry and an interactive session signs in when it connects.
fn report_sign_in_unavailable(error: anyhow::Error, server_name: &str) -> anyhow::Error {
	if SIGN_IN_REPORTED.lock().unwrap().insert(server_name.to_string()) {
		crate::log_error!("{}", error);
	}
	error
}

/// True when `error` (or its cause chain) is a [`SignInUnavailable`].
pub fn is_sign_in_unavailable(error: &anyhow::Error) -> bool {
	error.chain().any(|cause| cause.is::<SignInUnavailable>())
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TokenMode {
	AllowSignIn,
	RefreshOnly,
	ForceRefresh,
}

/// The stored access token, unless there is none or it is inside its refresh window.
async fn stored_access_token(server_name: &str) -> Result<Option<String>, anyhow::Error> {
	let metadata = get_valid_token(server_name, REFRESH_BUFFER_SECONDS)
		.await
		.map_err(|e| anyhow::anyhow!("Failed to check token: {}", e))?;
	Ok(metadata.map(|metadata| metadata.access_token))
}

/// Gets an access token for the given OAuth configuration and server name.
/// A stored token outside its refresh window is returned at once. A renewal or a
/// sign-in runs once per server: whoever asks meanwhile waits for it and gets its token.
///
/// # Arguments
/// * `discover` - Cached RFC 9728 discovery for this server
/// * `server_name` - Server name for token storage (each server has separate token)
/// * `mode` - Whether the caller can sign in, may only renew, or requested a forced refresh
pub async fn get_access_token<F: std::future::Future<Output = anyhow::Result<OAuthConfig>>>(
	server_name: &str,
	mode: TokenMode,
	discover: impl Fn() -> F,
) -> Result<Option<String>, anyhow::Error> {
	access_token(server_name, mode, browser::Origin::current(None), |_, _| discover()).await
}

pub(super) async fn http_access_token(url: &str, server_name: &str, mode: TokenMode) -> anyhow::Result<Option<String>> {
	http_access_token_via(url, server_name, mode, browser::Origin::current(Some(url))).await
}

async fn http_access_token_via(
	url: &str,
	server_name: &str,
	mode: TokenMode,
	origin: Option<browser::Origin>,
) -> anyhow::Result<Option<String>> {
	access_token(server_name, mode, origin, |redirect, browser_redirect| async move {
		discovery::discover_with_redirect(url, server_name, &redirect, browser_redirect).await
	})
	.await
}

/// Sign in to the MCP server at `url` because the user asked to, with no tool call
/// waiting for it. The token is stored like any other, so the next turn finds the
/// server's tools. A token somebody else got meanwhile ends it as connected.
#[cfg(feature = "server")]
pub(crate) async fn sign_in(starting: browser::Starting, url: String) {
	let server = starting.server.clone();
	let origin = starting.origin(url.clone());
	let status = match http_access_token_via(&url, &server, TokenMode::AllowSignIn, Some(origin)).await {
		Ok(Some(_)) => {
			crate::mcp::runtime::capability::enable_missed(&server).await;
			browser::Status::Connected
		}
		Ok(None) => browser::Status::Failed,
		Err(error) => {
			crate::log_error!("Sign-in to MCP server '{}' failed: {}", server, error);
			browser::Status::Failed
		}
	};
	starting.finish(status);
}

async fn access_token<F: std::future::Future<Output = anyhow::Result<OAuthConfig>>>(
	server_name: &str,
	mode: TokenMode,
	origin: Option<browser::Origin>,
	discover: impl Fn(String, bool) -> F,
) -> anyhow::Result<Option<String>> {
	let callback = origin.as_ref().map_or_else(
		|| discovery::CLI_REDIRECT_URI.to_string(),
		|origin| origin.transport.redirect_uri.to_string(),
	);
	// Agent processes that start together all ask at once. A token that needs no
	// renewal is only read, so none of them takes the lock or asks the network.
	if mode != TokenMode::ForceRefresh {
		if let Some(access_token) = stored_access_token(server_name).await? {
			return Ok(Some(access_token));
		}
	}

	// One OAuth flow or refresh per server at a time
	let lock = server_lock(server_name).await;
	let _guard = lock.lock().await;
	let _file = token_store::lock_server(server_name).await?;

	// Whoever held the lock may have renewed the token. Then nothing is left to do,
	// discovery included: a caller that waited must not pay a network round trip
	// of its own while the next one waits behind it.
	if mode != TokenMode::ForceRefresh {
		if let Some(access_token) = stored_access_token(server_name).await? {
			return Ok(Some(access_token));
		}
	}

	let registration = if load_token(server_name)
		.await?
		.is_some_and(|stored| stored.refresh_token.is_some())
	{
		token_store::load_registration(server_name).await?
	} else {
		None
	};
	let refresh_callback = registration
		.as_ref()
		.map_or(callback.as_str(), |registration| registration.redirect_uri.as_str());
	let config = match discover(refresh_callback.to_string(), origin.is_some()).await {
		Ok(config) => config,
		Err(e) => {
			crate::log_debug!("MCP Authorization discovery failed for server '{}': {}", server_name, e);
			return Ok(None);
		}
	};

	// A stored refresh token renews the access token without the user; only a
	// missing or rejected refresh token needs the browser sign-in.
	if let Some(access_token) = refresh_stored_token(&config, server_name).await? {
		return Ok(Some(access_token));
	}

	if mode == TokenMode::RefreshOnly {
		return Ok(None);
	}

	// Usually a cache hit. An invalid_client refresh evicted the rejected identity:
	// sign in with its replacement, not the config we used for the refresh.
	let config = discover(callback, origin.is_some()).await?;
	let result = start_oauth_flow_via(&config, server_name, origin).await?;

	match result {
		OAuthCallbackResult::Success { access_token, .. } => Ok(Some(access_token)),
		OAuthCallbackResult::Error { error, description } => Err(anyhow::anyhow!(
			"OAuth failed: {}",
			flow::render_oauth_error(&error, description.as_deref())
		)),
		OAuthCallbackResult::Cancelled => Ok(None),
		OAuthCallbackResult::Timeout => Err(anyhow::anyhow!("OAuth timed out")),
	}
}

/// Per-server lock serializing sign-in and refresh, so a rotating refresh
/// token is never spent twice.
async fn server_lock(server_name: &str) -> Arc<Mutex<()>> {
	OAUTH_LOCKS
		.lock()
		.await
		.entry(server_name.to_string())
		.or_insert_with(|| Arc::new(Mutex::new(())))
		.clone()
}

/// Renew the stored access token with its refresh token (RFC 6749 §6).
/// `Ok(None)` when no refresh token is stored or the authorization server
/// rejects it; the rejection is logged because it is why the user is asked to
/// sign in again. A rejected token is deleted so it is never sent again, unless
/// another process replaced it meanwhile; a transient failure (network, 5xx)
/// keeps it. `invalid_client` means the server forgot our registered client, so
/// the registration goes too and the next sign-in registers once.
async fn refresh_stored_token(config: &OAuthConfig, server_name: &str) -> Result<Option<String>, anyhow::Error> {
	let stored = load_token(server_name)
		.await
		.map_err(|e| anyhow::anyhow!("Failed to load token: {}", e))?;
	let Some(stored) = stored else {
		return Ok(None);
	};
	let Some(refresh_token) = stored.refresh_token.clone() else {
		return Ok(None);
	};

	let response = match refresh_access_token(config, &refresh_token).await {
		Ok(response) => response,
		Err(RefreshError::Rejected { status, error, body }) => {
			// A single-use refresh token may have been spent by another octomind
			// process while this request was in flight. The store then holds its
			// replacement: use it, and delete only a token that was actually sent.
			if let Some(current) = load_token(server_name).await? {
				if current.refresh_token.as_deref() != Some(refresh_token.as_str()) {
					return Ok(Some(current.access_token));
				}
			}
			crate::log_error!(
				"OAuth token refresh for '{}' rejected ({}), sign-in required: {}",
				server_name,
				status,
				body
			);
			if error == INVALID_CLIENT_ERROR {
				token_store::clear_registration(server_name).await?;
				clear_discovered_oauth_cache(server_name);
			}
			clear_token(server_name, false, None, None, None).await?;
			return Ok(None);
		}
		Err(e @ RefreshError::Transient(_)) => {
			return Err(
				anyhow::Error::new(e).context(format!("OAuth refresh for '{server_name}' failed; token retained"))
			);
		}
	};

	let metadata = TokenMetadata {
		server_name: server_name.to_string(),
		access_token: response.access_token.clone(),
		// A server that does not rotate refresh tokens omits the field: the
		// stored one stays valid.
		refresh_token: response.refresh_token.or(Some(refresh_token)),
		expires_at: token_expires_at(response.expires_in),
		scopes: response.scope.unwrap_or(stored.scopes),
	};
	// A rotating provider has already consumed the previous refresh token.
	save_token(server_name, &metadata).await?;
	Ok(Some(response.access_token))
}

/// Checks if a server is authenticated.
pub async fn is_authenticated(server_name: &str) -> bool {
	get_valid_token(server_name, REFRESH_BUFFER_SECONDS)
		.await
		.map(|m| m.is_some())
		.unwrap_or(false)
}

/// An endpoint no test listens on and none can pick: port 1 is below the
/// ephemeral range, so a concurrent test's `bind(0)` can never land there.
/// Each test appends its own path.
#[cfg(test)]
const NOTHING_LISTENS: &str = "http://127.0.0.1:1";

#[cfg(test)]
#[path = "mod_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "mod_tests.rs"]
mod mod_tests;

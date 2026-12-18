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

// OAuth 2.1 + PKCE Flow Implementation

use super::OAuthConfig;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};
use std::time::SystemTime;
use url::Url;
use uuid::Uuid;

const PKCE_CODE_VERIFIER_LENGTH: usize = 64;

/// Limit for one request to a token endpoint. Both kinds of request run under the
/// per-server lock, so one that never came back would keep every other caller waiting.
const TOKEN_REQUEST_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

fn is_sensitive_token_field(key: &str) -> bool {
	matches!(
		key.to_ascii_lowercase().as_str(),
		"access_token" | "refresh_token" | "id_token" | "client_secret"
	)
}

/// Redact sensitive OAuth token fields from a token endpoint response body
/// before writing it to debug logs. Handles both JSON and URL-encoded bodies.
fn redact_token_response_body(body: &str) -> String {
	if let Ok(serde_json::Value::Object(mut map)) = serde_json::from_str::<serde_json::Value>(body) {
		for (k, v) in map.iter_mut() {
			if is_sensitive_token_field(k) && !v.is_null() {
				*v = serde_json::Value::String("[REDACTED]".to_string());
			}
		}
		return serde_json::to_string(&serde_json::Value::Object(map)).expect("a JSON object always serializes");
	}

	if body.contains('=') {
		if let Ok(pairs) = serde_urlencoded::from_str::<Vec<(String, String)>>(body) {
			if !pairs.is_empty() {
				return pairs
					.into_iter()
					.map(|(k, v)| {
						if is_sensitive_token_field(&k) {
							format!("{k}=[REDACTED]")
						} else {
							format!("{k}={v}")
						}
					})
					.collect::<Vec<_>>()
					.join("&");
			}
		}
	}

	body.to_string()
}

/// Custom deserializer for OAuth scope field.
/// Handles both comma-separated strings (GitHub) and arrays (standard OAuth).
fn deserialize_scope<'de, D>(deserializer: D) -> Result<Option<Vec<String>>, D::Error>
where
	D: Deserializer<'de>,
{
	let value = Option::<serde_json::Value>::deserialize(deserializer)?;

	match value {
		Some(serde_json::Value::String(s)) => {
			// GitHub and some OAuth providers return scope as comma-separated string
			let scopes: Vec<String> = s
				.split(',')
				.map(|s| s.trim().to_string())
				.filter(|s| !s.is_empty())
				.collect();
			Ok(Some(scopes))
		}
		Some(serde_json::Value::Array(arr)) => {
			// Standard OAuth returns scope as array
			let mut scopes = Vec::new();
			for v in arr {
				if let Some(s) = v.as_str() {
					scopes.push(s.to_string());
				}
			}
			Ok(Some(scopes))
		}
		_ => Ok(None),
	}
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OAuthTokenResponse {
	pub access_token: String,
	#[serde(default)]
	pub token_type: String,
	#[serde(default)]
	pub expires_in: u64, // GitHub doesn't return this - tokens don't expire
	#[serde(default)]
	pub refresh_token: Option<String>,
	#[serde(default, deserialize_with = "deserialize_scope")]
	pub scope: Option<Vec<String>>,
}

#[derive(Debug, Clone)]
pub struct PkcePair {
	pub code_verifier: String,
	pub code_challenge: String,
}

pub fn build_authorization_url(config: &OAuthConfig, code_challenge: &str, state: &str, redirect_uri: &str) -> String {
	let mut url = Url::parse(&config.authorization_url).expect("authorization_url should be validated");
	url.query_pairs_mut()
		.append_pair("client_id", &config.client_id)
		.append_pair("redirect_uri", redirect_uri)
		.append_pair("response_type", "code")
		.append_pair("code_challenge", code_challenge)
		.append_pair("code_challenge_method", "S256")
		.append_pair("state", state)
		.append_pair("scope", &config.scopes.join(" "));

	// RFC 9728 §2.1: include the resource parameter so the authorization
	// server can issue audience-scoped tokens.
	if let Some(resource) = &config.resource {
		url.query_pairs_mut().append_pair("resource", resource);
	}

	crate::log_debug!(
		"Building authorization URL - client_id: {}, scopes: {:?}, redirect_uri: {}, resource: {:?}",
		config.client_id,
		config.scopes,
		redirect_uri,
		config.resource
	);

	url.to_string()
}

pub fn generate_pkce_pair() -> PkcePair {
	// RFC 7636 requires a cryptographically random verifier — a constant one
	// defeats PKCE entirely (anyone intercepting the code can complete the
	// exchange). Fill from UUIDv4s: CSPRNG-backed, already a dependency.
	let mut bytes = [0u8; PKCE_CODE_VERIFIER_LENGTH];
	for chunk in bytes.chunks_mut(16) {
		let id = Uuid::new_v4();
		chunk.copy_from_slice(&id.as_bytes()[..chunk.len()]);
	}
	let code_verifier = URL_SAFE_NO_PAD.encode(bytes);
	// sha2 0.10 API: use Digest trait's digest method
	let code_challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(code_verifier.as_bytes()));
	PkcePair {
		code_verifier,
		code_challenge,
	}
}

pub fn generate_state() -> String {
	Uuid::new_v4().to_string()
}

pub async fn exchange_code_for_token(
	config: &OAuthConfig,
	code: &str,
	code_verifier: &str,
	redirect_uri: &str,
) -> Result<OAuthTokenResponse, String> {
	exchange_code(config, code, code_verifier, redirect_uri, false).await
}

pub(super) async fn exchange_code(
	config: &OAuthConfig,
	code: &str,
	code_verifier: &str,
	redirect_uri: &str,
	private: bool,
) -> Result<OAuthTokenResponse, String> {
	let result = exchange_code_inner(config, code, code_verifier, redirect_uri, private).await;
	if private {
		result.map_err(|_| "authorization server did not issue a token".to_string())
	} else {
		result
	}
}

async fn exchange_code_inner(
	config: &OAuthConfig,
	code: &str,
	code_verifier: &str,
	redirect_uri: &str,
	private: bool,
) -> Result<OAuthTokenResponse, String> {
	let client = reqwest::Client::new();

	// RFC 6749 §4.1.3: the token request body is form-encoded; strict servers reject JSON.
	// For public clients (PKCE), do NOT include client_secret
	let mut params = vec![
		("grant_type", "authorization_code"),
		("client_id", config.client_id.as_str()),
		("code", code),
		("redirect_uri", redirect_uri),
		("code_verifier", code_verifier),
	];

	// RFC 9728 §2.1: include the resource parameter in the token exchange.
	if let Some(resource) = &config.resource {
		params.push(("resource", resource));
	}

	// Only add client_secret if it's not empty (confidential clients)
	if !config.client_secret.is_empty() {
		params.push(("client_secret", &config.client_secret));
	}

	crate::log_debug!(
		"Exchanging code for token - client_id: {}, redirect_uri: {}, has_secret: {}",
		config.client_id,
		redirect_uri,
		!config.client_secret.is_empty()
	);

	let response = client
		.post(&config.token_url)
		.header(reqwest::header::ACCEPT, "application/json")
		.header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
		.body(serde_urlencoded::to_string(&params).map_err(|e| format!("Encode error: {}", e))?)
		.timeout(TOKEN_REQUEST_TIMEOUT)
		.send()
		.await
		.map_err(|e| format!("Network error: {}", e))?;

	let status = response.status();
	let text = response.text().await.map_err(|e| format!("Read error: {}", e))?;

	if !private {
		crate::log_debug!(
			"Token exchange response - status: {}, body: {}",
			status,
			redact_token_response_body(&text)
		);
	}

	if !status.is_success() {
		// Try to parse OAuth error
		if let Ok(oauth_err) = serde_json::from_str::<OAuthErrorResponse>(&text) {
			return Err(render_oauth_error(
				&oauth_err.error,
				oauth_err.error_description.as_deref(),
			));
		}
		return Err(format!("Token request failed: {} - {}", status, text));
	}

	// Try to parse as JSON first
	match serde_json::from_str::<OAuthTokenResponse>(&text) {
		Ok(token) => Ok(token),
		Err(e) => {
			// GitHub might return URL-encoded response instead of JSON
			// Try parsing as form data
			if !private {
				crate::log_debug!("Failed to parse as JSON: {}, trying URL-encoded format", e);
			}

			let params: std::collections::HashMap<String, String> =
				serde_urlencoded::from_str(&text).map_err(|parse_err| {
					format!(
						"Invalid response format (not JSON or URL-encoded): JSON error: {}, URL-encoded error: {}",
						e, parse_err
					)
				})?;

			// Convert URL-encoded params to OAuthTokenResponse
			let access_token = params
				.get("access_token")
				.ok_or_else(|| {
					format!(
						"Missing access_token in response: {}",
						redact_token_response_body(&text)
					)
				})?
				.clone();

			let token_type = params.get("token_type").unwrap_or(&"Bearer".to_string()).clone();

			let expires_in = params
				.get("expires_in")
				.and_then(|s| s.parse::<u64>().ok())
				.unwrap_or(0); // Default to 0 if not provided

			let refresh_token = params.get("refresh_token").cloned();

			let scope = params
				.get("scope")
				.map(|s| s.split(',').map(|s| s.trim().to_string()).collect());

			Ok(OAuthTokenResponse {
				access_token,
				token_type,
				expires_in,
				refresh_token,
				scope,
			})
		}
	}
}

/// OAuth error code of a server that no longer knows our client (RFC 6749 §5.2).
pub const INVALID_CLIENT_ERROR: &str = "invalid_client";

/// Why a refresh did not yield a token. Callers delete stored credentials only
/// for `Rejected`; `Transient` leaves them so a later attempt can succeed.
#[derive(Debug, thiserror::Error)]
pub enum RefreshError {
	/// The token endpoint explicitly rejected the grant or client.
	#[error("Token refresh rejected: {status} - {body}")]
	Rejected { status: u16, error: String, body: String },
	#[error("{0}")]
	Transient(String),
}

/// Exchange a stored refresh token for a new access token (RFC 6749 §6).
/// Mirrors [`exchange_code_for_token`]'s body: public PKCE clients send no
/// secret, and the RFC 9728 resource scopes the refreshed token too.
pub async fn refresh_access_token(
	config: &OAuthConfig,
	refresh_token: &str,
) -> Result<OAuthTokenResponse, RefreshError> {
	let client = reqwest::Client::new();

	// RFC 6749 §6: form-encoded body, same as the code exchange.
	let mut params = vec![
		("grant_type", "refresh_token"),
		("client_id", config.client_id.as_str()),
		("refresh_token", refresh_token),
	];
	if let Some(resource) = &config.resource {
		params.push(("resource", resource));
	}
	if !config.client_secret.is_empty() {
		params.push(("client_secret", &config.client_secret));
	}

	let response = client
		.post(&config.token_url)
		.header(reqwest::header::ACCEPT, "application/json")
		.header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
		.body(
			serde_urlencoded::to_string(&params)
				.map_err(|e| RefreshError::Transient(format!("Encode error: {}", e)))?,
		)
		.timeout(TOKEN_REQUEST_TIMEOUT)
		.send()
		.await
		.map_err(|e| RefreshError::Transient(format!("Network error: {}", e)))?;

	let status = response.status();
	let text = response
		.text()
		.await
		.map_err(|e| RefreshError::Transient(format!("Read error: {}", e)))?;

	if !status.is_success() {
		// RFC 6749 §5.2: invalid_scope and invalid_request also use 400; neither revokes a credential.
		let rejection = serde_json::from_str::<OAuthErrorResponse>(&text).ok().filter(|e| {
			matches!(
				status,
				reqwest::StatusCode::BAD_REQUEST | reqwest::StatusCode::UNAUTHORIZED
			) && matches!(e.error.as_str(), "invalid_grant" | INVALID_CLIENT_ERROR)
		});
		if let Some(OAuthErrorResponse { error, .. }) = rejection {
			return Err(RefreshError::Rejected {
				status: status.as_u16(),
				error,
				body: text,
			});
		}
		return Err(RefreshError::Transient(format!(
			"Token refresh failed: {} - {}",
			status, text
		)));
	}

	serde_json::from_str(&text).map_err(|e| RefreshError::Transient(format!("Invalid response: {}", e)))
}

/// Lifetime assumed for tokens issued without `expires_in` (GitHub's never
/// expire): one year, so the token is still re-checked eventually.
pub const NON_EXPIRING_TOKEN_SECS: u64 = 365 * 24 * 60 * 60;

/// Absolute expiry (unix seconds) for a token response's `expires_in`.
pub fn token_expires_at(expires_in: u64) -> u64 {
	let lifetime = if expires_in > 0 {
		expires_in
	} else {
		NON_EXPIRING_TOKEN_SECS
	};
	SystemTime::now()
		.checked_add(std::time::Duration::from_secs(lifetime))
		.map(|t| t.duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs())
		.unwrap_or(0)
}

pub fn is_token_expired(expires_at: u64, buffer_seconds: u64) -> bool {
	let now = SystemTime::now()
		.duration_since(SystemTime::UNIX_EPOCH)
		.map(|d| d.as_secs())
		.unwrap_or(0);
	now + buffer_seconds >= expires_at
}

pub fn seconds_until_expiry(expires_at: u64) -> u64 {
	let now = SystemTime::now()
		.duration_since(SystemTime::UNIX_EPOCH)
		.map(|d| d.as_secs())
		.unwrap_or(0);
	if expires_at > now {
		expires_at.saturating_sub(now)
	} else {
		0
	}
}

#[derive(Debug, Serialize, Deserialize)]
struct OAuthErrorResponse {
	error: String,
	#[serde(default)]
	error_description: Option<String>,
}

/// Renders an OAuth error for a person: the code alone when the description is
/// absent or blank, because RFC 6749 §5.2 makes `error_description` optional
/// and a dangling separator says nothing; otherwise `code - description`.
/// Callers add their own context around it.
pub(super) fn render_oauth_error(error: &str, description: Option<&str>) -> String {
	match description {
		Some(description) if !description.trim().is_empty() => format!("{} - {}", error, description),
		_ => error.to_string(),
	}
}

#[cfg(test)]
#[path = "flow_tests.rs"]
mod tests;

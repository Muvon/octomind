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

// Secure OAuth Token Storage

//! OAuth bearer-token storage for remote MCP servers (RFC 9728 discovery → PKCE
//! flow). Tokens live in a single plain JSON file (`<data_dir>/keystore.json`,
//! mode 0600) replaced atomically via temp-file + rename: cross-platform, works
//! headless (no system keychain / dbus / Secret Service), and — unlike SQLite
//! in WAL mode — safe on an NFS-mounted home. Tokens are keyed per MCP server
//! name. A stable sibling lock serializes read-modify-write across processes.

use crate::utils::atomic_file::{self, read_json_map, write_json_map};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct TokenMetadata {
	pub server_name: String,
	pub access_token: String,
	#[serde(default)]
	pub refresh_token: Option<String>,
	pub expires_at: u64,
	#[serde(default)]
	pub scopes: Vec<String>,
}

pub type TokenResult = Result<Option<TokenMetadata>, TokenStoreError>;

#[derive(Debug, thiserror::Error)]
pub enum TokenStoreError {
	#[error("Token not found for server: {0}")]
	NotFound(String),
	#[error("Failed to access credential store: {0}")]
	CredentialStoreError(#[from] anyhow::Error),
	#[error("Token is expired")]
	Expired,
}

async fn lock_file(name: String) -> Result<File> {
	// Resolve on the calling thread: the test override of `keystore_path`
	// (`tests::test_keystore_path`) is thread-local, so the blocking task must
	// never resolve the path itself.
	let path = keystore_path()?.with_file_name(name);
	tokio::task::spawn_blocking(move || atomic_file::lock(&path)).await?
}

pub(super) async fn lock_server(server_name: &str) -> Result<File> {
	use sha2::{Digest, Sha256};
	let key = hex::encode(Sha256::digest(server_name.as_bytes()));
	lock_file(format!("oauth-{key}.lock")).await
}

const REGISTRATIONS_FILE: &str = "client-registrations.json";

/// Plain JSON keystore file: `<data_dir>/keystore.json`, map of server name →
/// [`TokenMetadata`], mode 0600.
fn keystore_path() -> Result<PathBuf> {
	#[cfg(test)]
	{
		Ok(tests::test_keystore_path())
	}
	#[cfg(not(test))]
	{
		Ok(crate::directories::get_octomind_data_dir()?.join("keystore.json"))
	}
}

pub async fn save_token(server_name: &str, metadata: &TokenMetadata) -> Result<()> {
	crate::log_debug!(
		"🔍 SAVE_TOKEN: server_name='{}', token_prefix='{}...'",
		server_name,
		metadata.access_token.chars().take(10).collect::<String>()
	);
	let path = keystore_path()?;
	let _guard = lock_file("keystore.lock".into()).await?;
	let mut tokens: HashMap<String, TokenMetadata> = read_json_map(&path)?;
	tokens.insert(server_name.to_string(), metadata.clone());
	write_json_map(&path, &tokens)?;
	crate::log_debug!("✅ SAVE_TOKEN: stored token for server '{}'", server_name);
	Ok(())
}

pub async fn load_token(server_name: &str) -> TokenResult {
	let path = keystore_path().map_err(TokenStoreError::CredentialStoreError)?;
	let tokens: HashMap<String, TokenMetadata> = read_json_map(&path)?;
	match tokens.get(server_name).cloned() {
		Some(metadata) => {
			crate::log_debug!(
				"✅ LOAD_TOKEN: loaded token for '{}', token_prefix='{}...'",
				server_name,
				metadata.access_token.chars().take(10).collect::<String>()
			);
			Ok(Some(metadata))
		}
		None => {
			crate::log_debug!("LOAD_TOKEN: no token stored for server '{}'", server_name);
			Ok(None)
		}
	}
}

pub async fn clear_token(
	server_name: &str,
	revoke: bool,
	token_url: Option<&str>,
	client_id: Option<&str>,
	client_secret: Option<&str>,
) -> Result<()> {
	if revoke {
		if let (Some(url), Some(cid), Some(secret)) = (token_url, client_id, client_secret) {
			// RFC 7009 revokes the token the provider issued, so it must be read before the
			// entry is removed; a refresh token revokes the whole grant. Nothing stored means
			// nothing to revoke, and an empty token is never posted.
			if let Some(metadata) = load_token(server_name).await.ok().flatten() {
				let (token, hint) = match metadata.refresh_token.as_deref() {
					Some(refresh) if !refresh.is_empty() => (refresh, "refresh_token"),
					_ => (metadata.access_token.as_str(), "access_token"),
				};
				if !token.is_empty() {
					let _ = revoke_token(url, cid, secret, token, hint).await;
				}
			}
		}
	}

	let path = keystore_path()?;
	let _guard = lock_file("keystore.lock".into()).await?;
	let mut tokens: HashMap<String, TokenMetadata> = read_json_map(&path)?;
	if tokens.remove(server_name).is_some() {
		write_json_map(&path, &tokens)?;
	}

	tracing::debug!("Cleared OAuth token for server: {}", server_name);
	Ok(())
}

/// Client registered with the authorization server by Dynamic Client Registration
/// (RFC 7591). Kept apart from the token so clearing a token never loses it: the
/// server binds refresh tokens to this client, so registering again would orphan them.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ClientRegistration {
	pub client_id: String,
	#[serde(default)]
	pub client_secret: Option<String>,
	/// Endpoint the client was registered at; a different one means a different server.
	pub registration_endpoint: String,
	/// Redirect URI sent at registration; the server only accepts this one.
	pub redirect_uri: String,
}

/// `<data_dir>/client-registrations.json`: map of server name → [`ClientRegistration`],
/// stored exactly like the keystore, next to it.
fn registrations_path() -> Result<PathBuf> {
	Ok(keystore_path()?.with_file_name(REGISTRATIONS_FILE))
}

pub async fn save_registration(server_name: &str, registration: &ClientRegistration) -> Result<()> {
	let path = registrations_path()?;
	let _guard = lock_file("keystore.lock".into()).await?;
	let mut registrations: HashMap<String, ClientRegistration> = read_json_map(&path)?;
	registrations.insert(server_name.to_string(), registration.clone());
	write_json_map(&path, &registrations)?;
	crate::log_debug!("Stored client registration for server '{}'", server_name);
	Ok(())
}

pub async fn load_registration(server_name: &str) -> Result<Option<ClientRegistration>> {
	let registrations: HashMap<String, ClientRegistration> = read_json_map(&registrations_path()?)?;
	Ok(registrations.get(server_name).cloned())
}

pub async fn clear_registration(server_name: &str) -> Result<()> {
	let path = registrations_path()?;
	let _guard = lock_file("keystore.lock".into()).await?;
	let mut registrations: HashMap<String, ClientRegistration> = read_json_map(&path)?;
	if registrations.remove(server_name).is_some() {
		write_json_map(&path, &registrations)?;
		crate::log_debug!("Cleared client registration for server '{}'", server_name);
	}
	Ok(())
}

pub async fn get_valid_token(server_name: &str, buffer_seconds: u64) -> TokenResult {
	crate::log_debug!(
		"GET_VALID_TOKEN: server_name='{}', buffer_seconds={}",
		server_name,
		buffer_seconds
	);
	let metadata = match load_token(server_name).await? {
		Some(m) => m,
		None => {
			crate::log_debug!("No token found for server_name='{}'", server_name);
			return Ok(None);
		}
	};

	let now = std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.map(|d| d.as_secs())
		.unwrap_or(0);

	// Token is invalid only if it has an expiration AND is expired
	// Non-expiring tokens (expires_at == 0) like GitHub tokens are always valid
	if metadata.expires_at > 0 && now + buffer_seconds >= metadata.expires_at {
		return Ok(None);
	}
	Ok(Some(metadata))
}

// Helper function to build form-encoded body
fn build_form_body(params: &[(&str, &str)]) -> String {
	params
		.iter()
		.map(|(k, v)| format!("{}={}", urlencoding::encode(k), urlencoding::encode(v)))
		.collect::<Vec<_>>()
		.join("&")
}

async fn revoke_token(
	token_url: &str,
	client_id: &str,
	client_secret: &str,
	token: &str,
	token_type_hint: &str,
) -> Result<()> {
	let client = reqwest::Client::new();

	let params = [
		("token", token),
		("token_type_hint", token_type_hint),
		("client_id", client_id),
		("client_secret", client_secret),
	];

	let body = build_form_body(&params);

	let response = client
		.post(token_url)
		.header(reqwest::header::CONTENT_TYPE, "application/x-www-form-urlencoded")
		.body(body)
		.send()
		.await;

	match response {
		Ok(r) if r.status().is_success() => {
			tracing::debug!("Successfully revoked token");
			Ok(())
		}
		Ok(r) => {
			tracing::warn!("Token revocation returned status: {}", r.status());
			Ok(())
		}
		Err(e) => {
			tracing::warn!("Failed to revoke token: {}", e);
			Ok(())
		}
	}
}

#[cfg(test)]
#[path = "token_store_tests.rs"]
mod tests;

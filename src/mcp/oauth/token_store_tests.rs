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

use super::*;

thread_local! {
	/// A test may point the keystore at a file of its own for as long as it runs.
	/// `keystore_path()` is resolved synchronously on the polling thread, so a
	/// per-thread redirect cannot leak into tests running in parallel.
	static KEYSTORE_OVERRIDE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Redirects this thread's keystore to a private directory and removes it when dropped.
struct KeystoreOverride {
	dir: PathBuf,
}

impl KeystoreOverride {
	fn new(tag: &str) -> Self {
		let dir = std::env::temp_dir().join(format!("octomind-keystore-override-{tag}-{}", std::process::id()));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).expect("create override directory");
		KEYSTORE_OVERRIDE.with(|slot| *slot.borrow_mut() = Some(dir.join("keystore.json")));
		Self { dir }
	}

	fn path(&self) -> PathBuf {
		self.dir.join("keystore.json")
	}
}

impl Drop for KeystoreOverride {
	fn drop(&mut self) {
		KEYSTORE_OVERRIDE.with(|slot| *slot.borrow_mut() = None);
		let _ = std::fs::remove_dir_all(&self.dir);
	}
}

/// Enable debug logging on this thread so `log_debug!` arguments are evaluated
/// (they sit behind `is_debug_enabled()`).
fn enable_debug_logging() {
	let mut config: crate::config::Config =
		toml::from_str(include_str!("../../../config-templates/default.toml")).expect("parse default config template");
	config.log_level = crate::config::LogLevel::Debug;
	crate::config::set_thread_config(&config);
}

// Isolated per-process keystore file so tests never touch the real one.
pub(super) fn test_keystore_path() -> PathBuf {
	if let Some(path) = KEYSTORE_OVERRIDE.with(|slot| slot.borrow().clone()) {
		return path;
	}
	let pid = std::env::var("OCTOMIND_TEST_KEYSTORE_PID")
		.map(|s| s.parse::<u32>().expect("test process id"))
		.unwrap_or_else(|_| std::process::id());
	std::env::temp_dir()
		.join(format!("octomind-keystore-test-{pid}"))
		.join("keystore.json")
}

#[tokio::test]
async fn save_load_clear_roundtrip() {
	let server = "test-roundtrip";
	let meta = TokenMetadata {
		server_name: server.to_string(),
		access_token: "abc123".to_string(),
		refresh_token: Some("refresh".to_string()),
		expires_at: 0,
		scopes: vec!["read".to_string()],
	};

	save_token(server, &meta).await.unwrap();
	assert_eq!(load_token(server).await.unwrap(), Some(meta));

	clear_token(server, false, None, None, None).await.unwrap();
	assert_eq!(load_token(server).await.unwrap(), None);
}

#[tokio::test]
async fn load_missing_is_none() {
	assert_eq!(load_token("never-saved-server").await.unwrap(), None);
}

fn now_secs() -> u64 {
	std::time::SystemTime::now()
		.duration_since(std::time::UNIX_EPOCH)
		.expect("clock after epoch")
		.as_secs()
}

fn meta_for(server: &str, expires_at: u64) -> TokenMetadata {
	TokenMetadata {
		server_name: server.to_string(),
		access_token: "tok".to_string(),
		refresh_token: None,
		expires_at,
		scopes: Vec::new(),
	}
}

#[tokio::test]
async fn get_valid_token_missing_server_is_none() {
	assert_eq!(get_valid_token("get-valid-missing", 0).await.unwrap(), None);
}

#[tokio::test]
async fn get_valid_token_non_expiring_token_is_always_valid() {
	let server = "get-valid-nonexpiring";
	save_token(server, &meta_for(server, 0)).await.unwrap();
	let loaded = get_valid_token(server, 0).await.unwrap();
	assert_eq!(loaded.as_ref(), Some(&meta_for(server, 0)));
	clear_token(server, false, None, None, None).await.unwrap();
}

#[tokio::test]
async fn get_valid_token_expired_token_is_none() {
	let server = "get-valid-expired";
	save_token(server, &meta_for(server, 1)).await.unwrap();
	assert_eq!(get_valid_token(server, 0).await.unwrap(), None);
	clear_token(server, false, None, None, None).await.unwrap();
}

#[tokio::test]
async fn get_valid_token_buffer_can_expire_a_future_token() {
	let server = "get-valid-buffer";
	let expires_at = now_secs() + 10;
	save_token(server, &meta_for(server, expires_at)).await.unwrap();
	// The refresh buffer pushes the token past its expiry window…
	assert_eq!(get_valid_token(server, 60).await.unwrap(), None);
	// …but without a buffer it is still valid.
	assert!(get_valid_token(server, 0).await.unwrap().is_some());
	clear_token(server, false, None, None, None).await.unwrap();
}

#[tokio::test]
async fn clear_missing_server_is_ok_and_keeps_others() {
	let keeper = "clear-missing-keeper";
	save_token(keeper, &meta_for(keeper, 0)).await.unwrap();
	clear_token("clear-missing-absent", false, None, None, None)
		.await
		.unwrap();
	assert!(load_token(keeper).await.unwrap().is_some());
	clear_token(keeper, false, None, None, None).await.unwrap();
}

#[tokio::test]
async fn saving_a_second_server_keeps_the_first() {
	let first = "multi-first";
	let second = "multi-second";
	save_token(first, &meta_for(first, 0)).await.unwrap();
	save_token(second, &meta_for(second, 0)).await.unwrap();
	assert_eq!(load_token(first).await.unwrap(), Some(meta_for(first, 0)));
	assert_eq!(load_token(second).await.unwrap(), Some(meta_for(second, 0)));
	clear_token(first, false, None, None, None).await.unwrap();
	clear_token(second, false, None, None, None).await.unwrap();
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
		.expect("revocation request carries content-length");
	while buf.len() < header_end + content_length {
		let n = sock.read(&mut tmp).await.expect("read request body");
		assert!(n > 0, "client closed mid-body");
		buf.extend_from_slice(&tmp[..n]);
	}
	String::from_utf8_lossy(&buf[header_end..header_end + content_length]).into_owned()
}

/// One-shot revocation endpoint: answers the single POST it receives with `status`
/// and hands back the body it was sent.
async fn spawn_revocation_endpoint(status: &'static str) -> (String, tokio::task::JoinHandle<String>) {
	use tokio::io::AsyncWriteExt;
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind revocation listener");
	let addr = listener.local_addr().expect("revocation listener address");
	let handle = tokio::spawn(async move {
		let (mut sock, _) = listener.accept().await.expect("accept revocation request");
		// Drain the whole request before answering: closing a socket with unread
		// data makes Windows send RST and the client never sees the response.
		let body = read_request(&mut sock).await;
		let response = format!("HTTP/1.1 {status}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
		sock.write_all(response.as_bytes())
			.await
			.expect("write revocation response");
		sock.flush().await.expect("flush revocation response");
		body
	});
	(format!("http://{addr}/revoke"), handle)
}

#[tokio::test]
async fn clear_token_revokes_the_token_at_the_endpoint() {
	let server = "revoke-success";
	let meta = TokenMetadata {
		server_name: server.to_string(),
		access_token: "access-1".to_string(),
		refresh_token: Some("refresh-1".to_string()),
		expires_at: 0,
		scopes: Vec::new(),
	};
	save_token(server, &meta).await.unwrap();
	let (url, endpoint) = spawn_revocation_endpoint("200 OK").await;

	clear_token(server, true, Some(&url), Some("client-1"), Some("secret-1"))
		.await
		.expect("clear with revocation");

	let body = tokio::time::timeout(std::time::Duration::from_secs(5), endpoint)
		.await
		.expect("revocation request arrived")
		.expect("revocation request served");
	let params: std::collections::HashMap<String, String> =
		serde_urlencoded::from_str(&body).expect("form-encoded body");
	// RFC 7009: the provider is asked to revoke the token it issued, and a refresh
	// token revokes the whole grant.
	assert_eq!(params["token"], "refresh-1");
	assert_eq!(params["token_type_hint"], "refresh_token");
	assert_eq!(params["client_id"], "client-1");
	assert_eq!(params["client_secret"], "secret-1");
	assert_eq!(load_token(server).await.unwrap(), None);
}

#[tokio::test]
async fn clear_token_survives_a_revocation_endpoint_that_rejects() {
	let server = "revoke-rejected";
	save_token(server, &meta_for(server, 0)).await.unwrap();
	let (url, endpoint) = spawn_revocation_endpoint("400 Bad Request").await;

	// A revocation the server refuses must not keep the token in the store.
	clear_token(server, true, Some(&url), Some("client-1"), Some("secret-1"))
		.await
		.expect("clear with a rejected revocation");

	tokio::time::timeout(std::time::Duration::from_secs(5), endpoint)
		.await
		.expect("revocation request arrived")
		.expect("revocation request served");
	assert_eq!(load_token(server).await.unwrap(), None);
}

/// An endpoint nothing listens on, and nothing can: port 1 is below the
/// ephemeral range and binding it needs privileges, so no concurrent test's
/// `bind(0)` can ever land there.
const NOTHING_LISTENS: &str = "http://127.0.0.1:1/revoke";

#[tokio::test]
async fn clear_token_survives_an_unreachable_revocation_endpoint() {
	let server = "revoke-unreachable";
	save_token(server, &meta_for(server, 0)).await.unwrap();

	clear_token(server, true, Some(NOTHING_LISTENS), Some("client-1"), Some("secret-1"))
		.await
		.expect("clear with an unreachable revocation endpoint");

	assert_eq!(load_token(server).await.unwrap(), None);
}

/// Endpoint that reports whether anything connects within `window`: a regression
/// that posts a request for a server with no stored token shows up as `true`
/// instead of hanging the test forever.
async fn spawn_silent_endpoint(window: std::time::Duration) -> (String, tokio::task::JoinHandle<bool>) {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind silent revocation listener");
	let addr = listener.local_addr().expect("silent revocation listener address");
	let handle = tokio::spawn(async move { tokio::time::timeout(window, listener.accept()).await.is_ok() });
	(format!("http://{addr}/revoke"), handle)
}

#[tokio::test]
async fn clear_token_revokes_the_access_token_when_no_refresh_token_is_stored() {
	let server = "revoke-access-only";
	let meta = TokenMetadata {
		server_name: server.to_string(),
		access_token: "access-only-1".to_string(),
		refresh_token: None,
		expires_at: 0,
		scopes: Vec::new(),
	};
	save_token(server, &meta).await.unwrap();

	let (url, endpoint) = spawn_revocation_endpoint("200 OK").await;

	clear_token(server, true, Some(&url), Some("client-1"), Some("secret-1"))
		.await
		.expect("clear with revocation");

	let body = tokio::time::timeout(std::time::Duration::from_secs(5), endpoint)
		.await
		.expect("revocation request arrived")
		.expect("revocation request served");
	let params: std::collections::HashMap<String, String> =
		serde_urlencoded::from_str(&body).expect("form-encoded body");
	assert_eq!(params["token"], "access-only-1");
	assert_eq!(params["token_type_hint"], "access_token");
	assert_eq!(load_token(server).await.unwrap(), None);
}

#[tokio::test]
async fn clear_token_without_a_stored_token_sends_no_revocation_request() {
	let server = "revoke-nothing-stored";
	assert_eq!(load_token(server).await.unwrap(), None);

	let (url, endpoint) = spawn_silent_endpoint(std::time::Duration::from_secs(1)).await;

	clear_token(server, true, Some(&url), Some("client-1"), Some("secret-1"))
		.await
		.expect("clear without a stored token");

	let connected = tokio::time::timeout(std::time::Duration::from_secs(5), endpoint)
		.await
		.expect("silent endpoint answered")
		.expect("silent endpoint task");
	assert!(!connected, "nothing is stored, so no revocation request may be sent");
	assert_eq!(load_token(server).await.unwrap(), None);
}

#[tokio::test]
async fn clear_registration_forgets_a_stored_client() {
	enable_debug_logging();
	let server = "registration-clear";
	let registration = ClientRegistration {
		client_id: "client-1".to_string(),
		client_secret: None,
		registration_endpoint: "https://auth.example.com/register".to_string(),
		redirect_uri: "http://127.0.0.1:34567/oauth/callback".to_string(),
	};
	save_registration(server, &registration).await.unwrap();
	assert_eq!(load_registration(server).await.unwrap(), Some(registration));

	clear_registration(server).await.unwrap();

	assert_eq!(load_registration(server).await.unwrap(), None);
}

#[tokio::test]
async fn save_and_load_roundtrip_with_debug_logging_enabled() {
	enable_debug_logging();
	let server = "debug-logging-roundtrip";
	let meta = TokenMetadata {
		server_name: server.to_string(),
		access_token: "abcdefghijklmnop".to_string(),
		refresh_token: Some("refresh".to_string()),
		expires_at: now_secs() + 3600,
		scopes: vec!["read".to_string()],
	};

	save_token(server, &meta).await.unwrap();
	assert_eq!(load_token(server).await.unwrap(), Some(meta.clone()));
	assert_eq!(get_valid_token(server, 0).await.unwrap(), Some(meta));

	clear_token(server, false, None, None, None).await.unwrap();
	assert_eq!(load_token(server).await.unwrap(), None);
}

#[tokio::test]
async fn unreadable_keystore_is_an_error_not_an_empty_store() {
	let keystore = KeystoreOverride::new("unreadable");
	// A directory where the keystore file belongs: reading it fails with an error
	// that is not NotFound, which must surface instead of looking like "no tokens".
	std::fs::create_dir(keystore.path()).expect("directory in place of the keystore file");

	let err = load_token("any-server")
		.await
		.expect_err("a read failure must not look empty");
	assert!(matches!(err, TokenStoreError::CredentialStoreError(_)), "{err:?}");
	assert!(err.to_string().contains("failed to read"), "{err}");

	let err = save_token("any-server", &meta_for("any-server", 0))
		.await
		.expect_err("saving over an unreadable keystore must fail");
	assert!(err.to_string().contains("failed to read"), "{err}");
}

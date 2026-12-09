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
use std::io::Read;

fn user_line(content: &str) -> String {
	serde_json::json!({ "role": "user", "content": content }).to_string()
}

fn assistant_line(content: &str) -> String {
	serde_json::json!({ "role": "assistant", "content": content }).to_string()
}

#[test]
#[serial_test::serial]
fn web_host_honors_env_override_and_falls_back() {
	// All env mutation happens before the asserts so a failure cannot
	// leak a stray OCTOMIND_SHARE_URL into other tests.
	std::env::set_var("OCTOMIND_SHARE_URL", "http://localhost:5173");
	let overridden = web_host();
	std::env::set_var("OCTOMIND_SHARE_URL", "");
	let empty = web_host();
	std::env::remove_var("OCTOMIND_SHARE_URL");
	let unset = web_host();

	assert_eq!(overridden, "http://localhost:5173");
	assert_eq!(empty, DEFAULT_SHARE_HOST);
	assert_eq!(unset, DEFAULT_SHARE_HOST);
}

#[test]
fn gzip_emits_magic_bytes_and_round_trips() {
	let bytes: Vec<u8> = (0..=255u8).collect();
	let inputs: Vec<&[u8]> = vec![
		b"".as_slice(),
		b"hello".as_slice(),
		b"hello hello hello hello hello".as_slice(),
		&bytes,
	];
	for input in inputs {
		let compressed = gzip(input).expect("gzip must succeed");
		assert!(
			compressed.starts_with(&[0x1f, 0x8b]),
			"missing gzip magic for {input:?}"
		);
		let mut decoder = flate2::read::GzDecoder::new(compressed.as_slice());
		let mut out = Vec::new();
		decoder.read_to_end(&mut out).expect("gzip stream must decode");
		assert_eq!(out.as_slice(), input);
	}
}

#[test]
fn extract_title_returns_first_user_message() {
	let jsonl = format!(
		"{}\n{}\n{}\n",
		"this line is not json",
		assistant_line("I can help with that."),
		user_line("Fix the login bug"),
	);
	assert_eq!(extract_title(jsonl.as_bytes()), Some("Fix the login bug".to_string()));
}

#[test]
fn extract_title_returns_none_without_user_messages() {
	let jsonl = format!("{}\n{}\n", "not json at all", assistant_line("hi"));
	assert_eq!(extract_title(jsonl.as_bytes()), None);
}

#[test]
fn extract_title_skips_octomind_managed_entries() {
	// A session whose only user entry is managed has no title.
	let only_managed = format!("{}\n", user_line("# Octomind session bootstrap"));
	assert_eq!(extract_title(only_managed.as_bytes()), None);

	// Managed entries are skipped in favor of the first real one.
	for managed in ["# Octomind session bootstrap", "## Lessons applied"] {
		let jsonl = format!("{}\n{}\n", user_line(managed), user_line("real task"));
		assert_eq!(
			extract_title(jsonl.as_bytes()),
			Some("real task".to_string()),
			"{managed:?} must be skipped"
		);
	}
}

#[test]
fn extract_title_truncates_to_200_chars() {
	let jsonl = format!("{}\n", user_line(&"x".repeat(300)));
	assert_eq!(extract_title(jsonl.as_bytes()), Some("x".repeat(200)));
}

#[test]
fn extract_title_takes_only_the_first_line() {
	let jsonl = format!("{}\n", user_line("first line\nsecond line"));
	assert_eq!(extract_title(jsonl.as_bytes()), Some("first line".to_string()));
}

// ---------------------------------------------------------------------------
// share_session against an in-process stub standing in for octomind.run
// ---------------------------------------------------------------------------

/// One HTTP request captured by the stub.
struct CapturedRequest {
	head: String,
	body: Vec<u8>,
}

/// Answer exactly one HTTP request with `status_line` and `response_body`,
/// handing the captured request back through the returned receiver.
async fn spawn_share_stub(
	status_line: &'static str,
	response_body: &'static str,
) -> (String, tokio::sync::oneshot::Receiver<CapturedRequest>) {
	use tokio::io::{AsyncReadExt, AsyncWriteExt};

	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind share stub");
	let addr = listener.local_addr().expect("stub address");
	let (tx, rx) = tokio::sync::oneshot::channel();
	tokio::spawn(async move {
		let (mut sock, _) = listener.accept().await.expect("accept share request");
		let mut request = Vec::new();
		let mut chunk = [0u8; 4096];
		let header_end = loop {
			if let Some(position) = request.windows(4).position(|window| window == b"\r\n\r\n") {
				break position + 4;
			}
			match sock.read(&mut chunk).await {
				Ok(0) | Err(_) => break request.len(),
				Ok(n) => request.extend_from_slice(&chunk[..n]),
			}
		};
		let head = String::from_utf8_lossy(&request[..header_end]).to_string();
		let content_length: usize = head
			.to_lowercase()
			.lines()
			.find_map(|line| line.strip_prefix("content-length:"))
			.and_then(|value| value.trim().parse().ok())
			.unwrap_or(0);
		while request.len() < header_end + content_length {
			match sock.read(&mut chunk).await {
				Ok(0) | Err(_) => break,
				Ok(n) => request.extend_from_slice(&chunk[..n]),
			}
		}
		let body = request[header_end..].to_vec();
		let response_head = format!(
			"HTTP/1.1 {status_line}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n",
			response_body.len()
		);
		let response = format!("{response_head}connection: close\r\n\r\n{response_body}");
		let _ = sock.write_all(response.as_bytes()).await;
		let _ = sock.shutdown().await;
		let _ = tx.send(CapturedRequest { head, body });
	});
	(format!("http://{addr}"), rx)
}

/// A session log as the logger writes it: one zstd frame per JSONL line, with
/// the newline inside the frame, so a reader never merges two entries.
fn session_file_bytes(lines: &[&str]) -> Vec<u8> {
	let mut out = Vec::new();
	for line in lines {
		let framed = format!("{line}\n");
		out.extend_from_slice(&zstd::encode_all(framed.as_bytes(), 1).expect("encode zstd frame"));
	}
	out
}

#[tokio::test]
async fn share_session_rejects_an_empty_file() {
	let dir = tempfile::tempdir().expect("tempdir");
	let path = dir.path().join("empty.jsonl.zst");
	std::fs::write(&path, b"").expect("write empty file");

	let err = share_session(&path)
		.await
		.expect_err("an empty log has nothing to share");
	assert_eq!(err.to_string(), "session file is empty — nothing to share");
}

#[tokio::test]
async fn share_session_reports_an_unreadable_file() {
	let dir = tempfile::tempdir().expect("tempdir");
	let path = dir.path().join("absent.jsonl.zst");

	let err = share_session(&path).await.expect_err("a missing file cannot be shared");
	let message = format!("{err:#}");
	assert!(
		message.starts_with("failed to read session file"),
		"unexpected error: {message}"
	);
	assert!(
		message.contains("absent.jsonl.zst"),
		"the error must name the file: {message}"
	);
}

#[tokio::test]
async fn share_session_rejects_a_file_that_is_not_a_session_log() {
	let dir = tempfile::tempdir().expect("tempdir");
	let path = dir.path().join("not-a-session.jsonl.zst");
	// A well-formed zstd frame whose line is not valid UTF-8: the log reader
	// refuses it, so nothing is uploaded.
	let frame = zstd::encode_all(&b"\xff\xfe not utf-8\n"[..], 1).expect("encode zstd frame");
	std::fs::write(&path, frame).expect("write frame");

	let err = share_session(&path)
		.await
		.expect_err("a non-session file cannot be shared");
	let message = format!("{err:#}");
	assert!(
		message.starts_with("failed to decompress session file"),
		"unexpected error: {message}"
	);
}

// Serial: OCTOMIND_SHARE_URL is process-wide, so every test that sets it
// shares the default serial key with the other env-mutating tests here.
#[tokio::test]
#[serial_test::serial]
async fn share_session_reports_an_http_rejection() {
	let _env = crate::session::chat::test_support::EnvGuard::new(&["OCTOMIND_SHARE_URL"]);
	let (host, captured) = spawn_share_stub("413 Payload Too Large", "too big").await;
	std::env::set_var("OCTOMIND_SHARE_URL", &host);

	let dir = tempfile::tempdir().expect("tempdir");
	let path = dir.path().join("rejected.jsonl.zst");
	std::fs::write(&path, session_file_bytes(&[&user_line("Fix the login bug")])).expect("write log");

	let err = share_session(&path)
		.await
		.expect_err("a rejecting API must fail the share");
	assert_eq!(
		err.to_string(),
		"share API rejected upload: HTTP 413 Payload Too Large — too big"
	);

	let request = captured.await.expect("stub captured the request");
	assert!(
		request.head.starts_with("POST /api/share HTTP/1.1"),
		"unexpected request: {}",
		request.head
	);
}

#[tokio::test]
#[serial_test::serial]
async fn share_session_reports_a_malformed_reply() {
	let _env = crate::session::chat::test_support::EnvGuard::new(&["OCTOMIND_SHARE_URL"]);
	let (host, _captured) = spawn_share_stub("200 OK", "not json at all").await;
	std::env::set_var("OCTOMIND_SHARE_URL", &host);

	let dir = tempfile::tempdir().expect("tempdir");
	let path = dir.path().join("malformed.jsonl.zst");
	std::fs::write(&path, session_file_bytes(&[&user_line("Fix the login bug")])).expect("write log");

	let err = share_session(&path)
		.await
		.expect_err("a malformed reply must fail the share");
	let message = format!("{err:#}");
	assert!(
		message.starts_with("share API returned malformed JSON"),
		"unexpected error: {message}"
	);
}

#[tokio::test]
#[serial_test::serial]
async fn share_session_uploads_the_gzipped_log_and_returns_the_receipt() {
	let _env = crate::session::chat::test_support::EnvGuard::new(&["OCTOMIND_SHARE_URL"]);
	let (host, captured) = spawn_share_stub("200 OK", r#"{"id":"abc123","url":"https://octomind.run/r/abc123"}"#).await;
	std::env::set_var("OCTOMIND_SHARE_URL", &host);

	let dir = tempfile::tempdir().expect("tempdir");
	let path = dir.path().join("shared.jsonl.zst");
	std::fs::write(
		&path,
		session_file_bytes(&[&assistant_line("hi"), &user_line("Fix the login bug")]),
	)
	.expect("write log");

	let result = share_session(&path).await.expect("share");
	assert_eq!(result.id, "abc123");
	assert_eq!(result.url, "https://octomind.run/r/abc123");

	let request = captured.await.expect("stub captured the request");
	assert!(
		request.head.starts_with("POST /api/share HTTP/1.1"),
		"unexpected request: {}",
		request.head
	);
	let head = request.head.to_lowercase();
	assert!(head.contains("content-encoding: gzip"), "head: {head}");
	assert!(head.contains("x-title: fix the login bug"), "head: {head}");

	// The wire body is the gzipped JSONL log, not the zstd file on disk.
	assert!(
		request.body.starts_with(&[0x1f, 0x8b]),
		"body must be gzip, got {:?}",
		&request.body[..request.body.len().min(4)]
	);
	let mut decoder = flate2::read::GzDecoder::new(request.body.as_slice());
	let mut uploaded = String::new();
	decoder.read_to_string(&mut uploaded).expect("gunzip uploaded body");
	assert!(uploaded.contains("Fix the login bug"), "uploaded log: {uploaded}");
	assert!(uploaded.contains("hi"), "uploaded log: {uploaded}");
}

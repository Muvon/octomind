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

//! Handler-level tests for the `/share` session command: the no-session-file
//! refusal, the upload-failure arm, and a successful upload against an in-process
//! stub that stands in for octomind.run.

use super::*;
use crate::session::chat::test_support::EnvGuard;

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
			if let Some(position) = request.windows(4).position(|w| w == b"\r\n\r\n") {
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
async fn without_a_session_file_the_command_refuses() {
	let session = ChatSession::for_tests(Vec::new());
	let result = handle_share(&session).await.expect("dispatch");
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected typed output");
	};
	let CommandOutput::Error { error, context } = *output else {
		panic!("expected Error output");
	};
	assert_eq!(error, "No session file available to share.");
	assert_eq!(
		context.expect("context")["hint"],
		"Sessions are auto-saved after each interaction. Try sending a message first."
	);
}

#[tokio::test]
async fn an_unreadable_session_file_reports_the_upload_failure() {
	let dir = tempfile::tempdir().expect("tempdir");
	let mut session = ChatSession::for_tests(Vec::new());
	session.session.session_file = Some(dir.path().join("absent.jsonl.zst"));

	let result = handle_share(&session).await.expect("dispatch");
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected typed output");
	};
	let CommandOutput::Error { error, context } = *output else {
		panic!("expected Error output");
	};
	assert!(
		error.starts_with("Failed to share session: failed to read session file"),
		"unexpected error: {error}"
	);
	assert_eq!(
		context.expect("context")["hint"],
		"Override the host with OCTOMIND_SHARE_URL=<url> if you're testing against a local dev server."
	);
}

// Serial: OCTOMIND_SHARE_URL is process-wide and the upload tests in
// src/session/share/upload_tests.rs mutate it under the same key.
#[tokio::test]
#[serial_test::serial]
async fn a_successful_upload_reports_the_receipt() {
	let _env = EnvGuard::new(&["OCTOMIND_SHARE_URL"]);
	let (host, captured) = spawn_share_stub("200 OK", r#"{"id":"abc123","url":"https://octomind.run/r/abc123"}"#).await;
	std::env::set_var("OCTOMIND_SHARE_URL", &host);

	let dir = tempfile::tempdir().expect("tempdir");
	let session_file = dir.path().join("share-cmd.jsonl.zst");
	let user_line = serde_json::json!({ "role": "user", "content": "Fix the login bug" }).to_string();
	std::fs::write(
		&session_file,
		session_file_bytes(&[r#"{"role":"assistant","content":"hi"}"#, &user_line]),
	)
	.expect("write session file");

	let mut session = ChatSession::for_tests(Vec::new());
	session.session.session_file = Some(session_file.clone());

	let result = handle_share(&session).await.expect("dispatch");
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected typed output");
	};
	let CommandOutput::Share { id, url } = *output else {
		panic!("expected Share output");
	};
	assert_eq!(id, "abc123");
	assert_eq!(url, "https://octomind.run/r/abc123");

	let request = captured.await.expect("stub captured the request");
	assert!(
		request.head.starts_with("POST /api/share HTTP/1.1"),
		"unexpected request head: {}",
		request.head
	);
	assert!(
		request.head.to_lowercase().contains("x-title: fix the login bug"),
		"the first user message must ride as the title: {}",
		request.head
	);
	assert!(!request.body.is_empty(), "the session log must be uploaded");
}

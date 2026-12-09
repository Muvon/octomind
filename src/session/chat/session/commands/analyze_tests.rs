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

//! Handler-level tests for the `/analyze` session command: the no-session-file
//! refusal, a bridge that really listens and is torn down again, and the failure
//! arm when no session id is in context.

use super::*;

/// Drop the session's bridge when the test ends, panic or not: the registry
/// entry owns the listener's abort handle.
struct BridgeGuard(String);

impl Drop for BridgeGuard {
	fn drop(&mut self) {
		crate::session::share::bridge::clear_for_session(&self.0);
	}
}

#[tokio::test]
async fn without_a_session_file_the_command_refuses() {
	let session = ChatSession::for_tests(Vec::new());
	let result = handle_analyze(&session).await.expect("dispatch");
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected typed output");
	};
	let CommandOutput::Error { error, context } = *output else {
		panic!("expected Error output");
	};
	assert_eq!(error, "No session file available to analyze.");
	assert_eq!(
		context.expect("context")["hint"],
		"Sessions are auto-saved after each interaction. Send a message first."
	);
}

/// Ask the bridge for `path` and return the whole response as text.
async fn bridge_get(port: u16, path: &str, token: Option<&str>) -> String {
	use tokio::io::{AsyncReadExt, AsyncWriteExt};

	let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
		.await
		.expect("bridge accepts connections");
	let token_header = token.map_or_else(String::new, |token| format!("x-bridge-token: {token}\r\n"));
	stream
		.write_all(
			format!("GET {path} HTTP/1.1\r\nhost: 127.0.0.1\r\n{token_header}connection: close\r\n\r\n").as_bytes(),
		)
		.await
		.expect("write request");
	let mut response = String::new();
	stream.read_to_string(&mut response).await.expect("read response");
	response
}

#[tokio::test]
async fn a_started_bridge_is_reported_and_serves_the_session_behind_its_token() {
	let dir = tempfile::tempdir().expect("tempdir");
	let session_file = dir.path().join("analyze-cmd.jsonl.zst");
	let line = serde_json::json!({ "role": "user", "content": "Fix the login bug" }).to_string();
	let frame = zstd::encode_all(format!("{line}\n").as_bytes(), 1).expect("encode zstd frame");
	std::fs::write(&session_file, frame).expect("write session file");

	let session_id = format!("analyze-cmd-{}", std::process::id());
	crate::session::context::with_session_id(session_id.clone(), async {
		let _bridge = BridgeGuard(session_id.clone());

		let mut session = ChatSession::for_tests(Vec::new());
		session.session.session_file = Some(session_file.clone());

		let result = handle_analyze(&session).await.expect("dispatch");
		let CommandResult::HandledWithOutput(output) = result else {
			panic!("expected typed output");
		};
		let CommandOutput::Analyze { url, port, token } = *output else {
			panic!("expected Analyze output");
		};

		assert!(port > 0, "an OS-picked port must be reported");
		assert_eq!(token.len(), 24, "the bridge token is 24 characters");
		assert!(
			url.contains(&format!("b=127.0.0.1:{port}")),
			"the viewer URL must carry the bridge: {url}"
		);
		assert!(
			url.contains(&format!("t={token}")),
			"the viewer URL must carry the token: {url}"
		);
		assert!(
			url.contains("/analyze?"),
			"the viewer URL must point at /analyze: {url}"
		);

		// The reported port is a live listener, not just a number.
		let health = bridge_get(port, "/health", None).await;
		assert!(health.starts_with("HTTP/1.1 200 OK"), "unexpected response: {health}");

		// The session log is served only to a caller holding the reported token.
		let denied = bridge_get(port, "/session", None).await;
		assert!(
			denied.starts_with("HTTP/1.1 401 Unauthorized"),
			"unexpected response: {denied}"
		);
		let served = bridge_get(port, "/session", Some(&token)).await;
		assert!(served.starts_with("HTTP/1.1 200 OK"), "unexpected response: {served}");
		assert!(
			served.contains("Fix the login bug"),
			"the bridge must serve the decompressed log: {served}"
		);
	})
	.await;
}

#[tokio::test]
async fn without_a_session_id_the_bridge_failure_is_reported() {
	let dir = tempfile::tempdir().expect("tempdir");
	let session_file = dir.path().join("analyze-cmd-no-id.jsonl.zst");
	std::fs::write(&session_file, b"not read by this test").expect("write session file");

	// No `with_session_id`: the bridge needs an active session and refuses.
	let mut session = ChatSession::for_tests(Vec::new());
	session.session.session_file = Some(session_file);

	let result = handle_analyze(&session).await.expect("dispatch");
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected typed output");
	};
	let CommandOutput::Error { error, context } = *output else {
		panic!("expected Error output");
	};
	assert!(
		error.starts_with("Failed to start analyze bridge: no session id in context"),
		"unexpected error: {error}"
	);
	assert_eq!(
		context.expect("context")["hint"],
		"Most likely a port-binding issue. Try again."
	);
}

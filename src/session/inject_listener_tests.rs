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
use crate::session::inbox::{self, InboxSource};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::UnixStream;

const SOCKET_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// Connect to the session's socket, waiting for the spawned listener to bind it.
async fn send(session_name: &str, message: &[u8]) -> String {
	let socket = crate::directories::session_socket_path(session_name).unwrap();
	let mut stream = tokio::time::timeout(SOCKET_WAIT, async {
		loop {
			match UnixStream::connect(&socket).await {
				Ok(stream) => break stream,
				Err(_) => tokio::task::yield_now().await,
			}
		}
	})
	.await
	.expect("the listener binds its socket");
	stream.write_all(message).await.unwrap();
	stream.shutdown().await.unwrap();
	let mut reply = String::new();
	stream.read_to_string(&mut reply).await.unwrap();
	reply
}

#[tokio::test]
async fn a_sent_message_lands_trimmed_in_the_inbox_and_an_empty_one_is_refused() {
	let session_name = format!("inject-{}", std::process::id());
	crate::session::context::with_session_id(session_name.clone(), async {
		inbox::init_inbox_for_session();
		let _guard = start_inject_listener(&session_name);

		assert_eq!(send(&session_name, b"").await, "error: empty message\n");
		assert_eq!(send(&session_name, b" \n").await, "error: empty message\n");
		assert_eq!(send(&session_name, b" hello \n").await, "ok\n");

		let message = inbox::try_pop_inbox_message().expect("the message is queued");
		assert_eq!(message.content, "hello");
		assert!(matches!(message.source, InboxSource::Inject));
		assert!(inbox::try_pop_inbox_message().is_none());
		inbox::clear_inbox_for_session(&session_name);
	})
	.await;
}

#[tokio::test]
async fn the_guard_stops_the_listener_and_removes_its_files() {
	let session_name = format!("inject-guard-{}", std::process::id());
	let socket = crate::directories::session_socket_path(&session_name).unwrap();
	let pid_file = crate::directories::get_run_dir()
		.unwrap()
		.join(format!("{session_name}.pid"));

	let mut guard = start_inject_listener(&session_name);
	send(&session_name, b"").await;
	assert!(socket.exists());
	assert_eq!(
		std::fs::read_to_string(&pid_file).unwrap(),
		std::process::id().to_string()
	);

	guard.shutdown().await.expect("a cancelled listener is a clean stop");
	// A process another test is starting can hold a copy of the socket until it
	// executes its program, so the refusal may come a moment later.
	tokio::time::timeout(SOCKET_WAIT, async {
		while UnixStream::connect(&socket).await.is_ok() {
			tokio::task::yield_now().await;
		}
	})
	.await
	.expect("nothing listens on the socket any more");
	drop(guard);
	assert!(!socket.exists());
	assert!(!pid_file.exists());
}

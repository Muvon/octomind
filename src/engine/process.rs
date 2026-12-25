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

//! The operating system side of an engine: its environment, its stderr, its end.

use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};

use crate::process_tree::ProcessTree;

/// Secrets of this server that an outside program has no use for. This prevents
/// accidents, no more: a program of the same user can find them elsewhere.
const WITHHELD_VARIABLES: [&str; 3] = ["OCTOHUB_API_KEY", "OCTOHUB_API_URL", "OCTOMIND_SERVER_TOKEN"];

/// What a program gets to finish on its own once its stdin is closed. Codex takes
/// two seconds, the others end at once unless a turn runs.
const EXIT_GRACE: Duration = Duration::from_secs(3);

/// What a program that works on gets after it was asked to exit. Time enough to end its
/// commands, which may be in process groups of their own.
#[cfg(unix)]
const EXIT_REQUEST_GRACE: Duration = Duration::from_secs(1);

/// Longest part of a stderr line quoted to the person.
const MAX_LAST_WORDS: usize = 500;

pub(super) struct Program {
	tree: ProcessTree,
	child: Child,
	/// The last line it wrote to stderr.
	last_words: Arc<Mutex<Option<String>>>,
	stderr: tokio::task::JoinHandle<()>,
}

impl Program {
	pub fn spawn(name: &'static str, mut command: Command) -> std::io::Result<(Self, ChildStdin, ChildStdout)> {
		for variable in WITHHELD_VARIABLES {
			command.env_remove(variable);
		}
		command
			.stdin(Stdio::piped())
			.stdout(Stdio::piped())
			.stderr(Stdio::piped());
		let (tree, mut child) = ProcessTree::spawn(&mut command)?;
		let stdin = child.stdin.take().expect("stdin is piped");
		let stdout = child.stdout.take().expect("stdout is piped");
		let stderr = child.stderr.take().expect("stderr is piped");
		let last_words = Arc::default();
		let program = Self {
			tree,
			child,
			stderr: tokio::spawn(log_stderr(name, stderr, Arc::clone(&last_words))),
			last_words,
		};
		Ok((program, stdin, stdout))
	}

	/// Wait for the program to exit, then end whatever it left running. Returns the
	/// last line of its stderr.
	pub async fn end(mut self) -> Option<String> {
		if tokio::time::timeout(EXIT_GRACE, self.child.wait()).await.is_err() {
			crate::log_debug!("An engine did not exit on its own and is ended");
			#[cfg(unix)]
			{
				self.tree.request_exit();
				// It is killed below if this did not help either.
				let _ = tokio::time::timeout(EXIT_REQUEST_GRACE, self.child.wait()).await;
			}
		}
		// Ends the rest of its process group. A process that left the group may still
		// hold stderr open, so the last line is not waited for without end.
		drop(self.tree);
		if tokio::time::timeout(EXIT_GRACE, &mut self.stderr).await.is_err() {
			self.stderr.abort();
		}
		let last_words = self.last_words.lock().unwrap().take();
		last_words
	}
}

async fn log_stderr(name: &'static str, stderr: ChildStderr, last_words: Arc<Mutex<Option<String>>>) {
	let mut lines = BufReader::new(stderr).lines();
	loop {
		match lines.next_line().await {
			Ok(Some(line)) if line.trim().is_empty() => {}
			Ok(Some(line)) => {
				crate::log_info!("{} stderr: {}", name, line);
				*last_words.lock().unwrap() = Some(crate::utils::text::truncate(&line, MAX_LAST_WORDS));
			}
			Ok(None) => return,
			Err(error) => {
				crate::log_debug!("{} stderr could not be read: {}", name, error);
				return;
			}
		}
	}
}

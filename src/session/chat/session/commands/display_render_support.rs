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

//! The child-process harness the display tests share: one bounded run of the
//! test binary that draws a case, and the frame it printed.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long a child may take to draw its frame. A child renders one case and
/// exits, which takes milliseconds; the bound only has to cover a loaded
/// machine starting the test binary, and past it the child is hung, not slow.
const CHILD_TIMEOUT: Duration = Duration::from_secs(30);

/// How often the child is asked whether it has exited.
const POLL_INTERVAL: Duration = Duration::from_millis(10);

/// Run the `child` test of this binary with `case_env` set to `case` and
/// return what it printed on stdout.
///
/// The child's output goes to files, never to a pipe: a pipe nobody drains
/// while the parent waits deadlocks as soon as the child fills it. A child
/// still running after `CHILD_TIMEOUT` is killed, and the failure carries its
/// stderr so a hung renderer can be read instead of guessed at.
pub(super) fn child_stdout(case_env: &str, child: &str, case: &str, color: bool) -> String {
	let stdout_file = tempfile::NamedTempFile::new().expect("stdout file");
	let stderr_file = tempfile::NamedTempFile::new().expect("stderr file");
	let mut command = Command::new(std::env::current_exe().expect("test binary path"));
	command
		.args(["--exact", child, "--nocapture", "--test-threads", "1"])
		.env(case_env, case)
		.env("CLICOLOR_FORCE", if color { "1" } else { "0" })
		.env("TERM", "xterm-256color")
		.stdout(Stdio::from(stdout_file.reopen().expect("reopen stdout")))
		.stderr(Stdio::from(stderr_file.reopen().expect("reopen stderr")));
	if color {
		// A stale `NO_COLOR` from the caller's shell would silence the frame.
		command.env_remove("NO_COLOR");
	} else {
		command.env("NO_COLOR", "1");
	}
	let mut process = command.spawn().expect("spawn the test binary");
	let deadline = Instant::now() + CHILD_TIMEOUT;
	let status = loop {
		match process.try_wait().expect("poll the child") {
			Some(status) => break status,
			None if Instant::now() >= deadline => {
				process.kill().expect("kill the child that hung");
				process.wait().expect("reap the child that hung");
				panic!(
					"child {child} did not finish within {CHILD_TIMEOUT:?} for {case}: {}",
					read(&stderr_file)
				);
			}
			None => std::thread::sleep(POLL_INTERVAL),
		}
	};
	let stderr = read(&stderr_file);
	assert!(status.success(), "child failed for {case}: {stderr}");
	read(&stdout_file)
}

/// Render `case` in the `child` test and return the frame it printed between
/// the markers that keep libtest's own output out of it.
pub(super) fn render(case_env: &str, child: &str, case: &str, color: bool) -> String {
	let stdout = child_stdout(case_env, child, case, color);
	let (_, rest) = stdout
		.split_once("@@begin@@\n")
		.unwrap_or_else(|| panic!("child rendered nothing for {case}: {stdout:?}"));
	let (frame, _) = rest
		.split_once("@@end@@")
		.unwrap_or_else(|| panic!("child did not close the frame for {case}: {rest:?}"));
	frame.to_string()
}

fn read(file: &tempfile::NamedTempFile) -> String {
	std::fs::read_to_string(file.path()).unwrap_or_else(|err| panic!("read the child's output: {err}"))
}

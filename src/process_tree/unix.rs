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

//! A group leader independent of both the workload and its owner. The owner
//! alone holds the write end of its stdin pipe. Even SIGKILL closes that end,
//! so death cascades across independently cancellable nested process groups.

use std::io;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};

pub(crate) struct ProcessTree(Child);

impl ProcessTree {
	pub(crate) fn new() -> io::Result<Self> {
		// Pin the PGID until cleanup, even if the command exits before its
		// helpers. Only shell builtins: no extra child keeping the pipe open.
		let mut guard = Command::new("/bin/sh");
		// MCP shutdown signals the whole group before its grace period. Keep
		// the guard listening for owner death throughout that interval.
		unsafe {
			guard.pre_exec(|| {
				libc::signal(libc::SIGTERM, libc::SIG_IGN);
				Ok(())
			});
		}
		guard
			.args(["-c", "read -r _; kill -KILL 0"])
			.process_group(0)
			.stdin(Stdio::piped())
			.stdout(Stdio::null())
			.stderr(Stdio::null())
			.spawn()
			.map(Self)
	}

	/// Ask every process of the group to exit.
	pub(crate) fn request_exit(&self) {
		unsafe { libc::killpg(self.0.id() as i32, libc::SIGTERM) };
	}

	pub(crate) fn terminate_gracefully(self) {
		self.request_exit();
		std::thread::sleep(std::time::Duration::from_millis(200));
		// Drop then kills and reaps the group leader.
	}

	pub(crate) fn attach(&self, cmd: &mut Command) {
		cmd.process_group(self.0.id() as i32);
	}

	pub(crate) fn spawn(cmd: &mut tokio::process::Command) -> io::Result<(Self, tokio::process::Child)> {
		let tree = Self::new()?;
		tree.attach(cmd.as_std_mut());
		Ok((tree, cmd.kill_on_drop(true).spawn()?))
	}
}

impl Drop for ProcessTree {
	fn drop(&mut self) {
		// Group membership is established before exec. Kill synchronously on
		// ordinary drop; pipe EOF is the independent backstop on owner death.
		unsafe { libc::killpg(self.0.id() as i32, libc::SIGKILL) };
		let _ = self.0.wait();
	}
}

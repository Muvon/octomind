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

//! A nested kill-on-close job per owned workload. Start suspended so a wrapper
//! cannot launch helpers before it inherits the job.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
	CreateToolhelp32Snapshot, Thread32First, Thread32Next, TH32CS_SNAPTHREAD, THREADENTRY32,
};
use windows_sys::Win32::System::Threading::{
	OpenThread, ResumeThread, CREATE_NEW_PROCESS_GROUP, CREATE_SUSPENDED, THREAD_SUSPEND_RESUME,
};

pub(crate) use crate::mcp::process::windows::ServerJob as ProcessTree;

impl ProcessTree {
	pub(crate) fn spawn(cmd: &mut tokio::process::Command) -> io::Result<(Self, tokio::process::Child)> {
		let child = cmd
			.creation_flags(CREATE_SUSPENDED | CREATE_NEW_PROCESS_GROUP)
			.kill_on_drop(true)
			.spawn()?;
		let pid = child.id().expect("fresh child has a PID");
		let tree = Self::assign(pid)?;
		resume(pid)?;
		Ok((tree, child))
	}
}

// std closes the primary thread handle after CreateProcess. There is only one
// thread in a freshly created suspended child; reopen it to let the child run.
fn resume(pid: u32) -> io::Result<()> {
	unsafe {
		let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0);
		if snapshot == INVALID_HANDLE_VALUE {
			return Err(io::Error::last_os_error());
		}
		let snapshot = OwnedHandle::from_raw_handle(snapshot);
		let mut entry = THREADENTRY32 {
			dwSize: size_of::<THREADENTRY32>() as u32,
			..Default::default()
		};
		let mut found = Thread32First(snapshot.as_raw_handle(), &mut entry);
		while found != 0 {
			if entry.th32OwnerProcessID == pid {
				let thread = OpenThread(THREAD_SUSPEND_RESUME, 0, entry.th32ThreadID);
				if thread.is_null() {
					return Err(io::Error::last_os_error());
				}
				let thread = OwnedHandle::from_raw_handle(thread);
				if ResumeThread(thread.as_raw_handle()) == u32::MAX {
					return Err(io::Error::last_os_error());
				}
				return Ok(());
			}
			found = Thread32Next(snapshot.as_raw_handle(), &mut entry);
		}
		Err(io::Error::last_os_error())
	}
}

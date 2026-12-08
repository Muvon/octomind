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

//! A test-only stand-in for the OCTOMIND_DATA_DIR environment variable.
//!
//! Tests in one process run in parallel, so one process-wide variable cannot
//! hold each of them a different data directory: an unserialized reader either
//! lost its sandbox in the middle of a test or kept reading a directory whose
//! test had already deleted it. Instead a serial test installs its sandbox in a
//! process-wide slot, and every thread resolves the slot once, on its first
//! lookup, and keeps that answer for the rest of its life. A reader is therefore
//! immune to sandboxes starting and ending around it, and the sandbox directory
//! outlives the guard while any thread still points at it.
//!
//! Production resolution is untouched: outside cfg(test) nothing here exists
//! and super::get_octomind_data_dir reads the environment as before.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// One data directory, owned (a tempdir this module deletes) or adopted.
pub(crate) struct Entry {
	path: PathBuf,
	/// Keeps the directory on disk until the last holder drops the entry.
	_dir: Option<tempfile::TempDir>,
}

impl Entry {
	fn owned(dir: tempfile::TempDir) -> Arc<Self> {
		Arc::new(Self {
			path: dir.path().to_path_buf(),
			_dir: Some(dir),
		})
	}

	fn adopted(path: &Path) -> Arc<Self> {
		Arc::new(Self {
			path: path.to_path_buf(),
			_dir: None,
		})
	}
}

/// The sandbox of the one #[serial] test that is running, if any.
static SLOT: Mutex<Option<Arc<Entry>>> = Mutex::new(None);

fn lock_slot() -> MutexGuard<'static, Option<Arc<Entry>>> {
	// A panicking test must not turn every later lookup into a panic.
	SLOT.lock().unwrap_or_else(PoisonError::into_inner)
}

thread_local! {
	/// None until the thread looks up its data dir; then the answer it keeps:
	/// the outer None pins "no sandbox", Some pins the sandbox entry itself.
	static PIN: RefCell<Option<Option<Arc<Entry>>>> = const { RefCell::new(None) };
}

/// The sandbox this thread resolved to, or None for the production resolver.
fn current() -> Option<Arc<Entry>> {
	PIN.with(|pin| {
		let mut pinned = pin.borrow_mut();
		if let Some(entry) = pinned.as_ref() {
			return entry.clone();
		}
		let entry = lock_slot().clone();
		*pinned = Some(entry.clone());
		entry
	})
}

fn forget_pin() {
	PIN.with(|pin| *pin.borrow_mut() = None);
}

/// The sandbox path of the calling thread, if it resolved to one.
pub(crate) fn sandboxed_dir() -> Option<PathBuf> {
	current().map(|entry| entry.path.clone())
}

/// Sandboxes the data directory while it lives.
///
/// Tests holding one must stay #[serial]: the slot holds one sandbox at a
/// time. Threads that look up their data dir while the guard lives keep the
/// sandbox path, and with it the directory, after the guard drops.
pub(crate) struct SharedDataDir {
	entry: Arc<Entry>,
	previous: Option<Arc<Entry>>,
}

impl SharedDataDir {
	/// Sandbox a fresh temp directory this guard deletes.
	pub(crate) fn new() -> Self {
		Self::install(Entry::owned(tempfile::tempdir().expect("create sandbox data dir")))
	}

	/// Sandbox a directory the test owns; the guard leaves it on disk.
	pub(crate) fn at(path: &Path) -> Self {
		Self::install(Entry::adopted(path))
	}

	fn install(entry: Arc<Entry>) -> Self {
		let previous = lock_slot().replace(entry.clone());
		// The creating thread may have pinned the directory it had before.
		forget_pin();
		Self { entry, previous }
	}

	pub(crate) fn path(&self) -> &Path {
		&self.entry.path
	}
}

impl Drop for SharedDataDir {
	fn drop(&mut self) {
		{
			let mut slot = lock_slot();
			// An inner sandbox may have replaced ours; only undo our own.
			if slot.as_ref().is_some_and(|entry| Arc::ptr_eq(entry, &self.entry)) {
				*slot = self.previous.take();
			}
		}
		forget_pin();
	}
}

/// Pass the calling thread's sandbox to a child process it starts: a child
/// inherits the environment, never the slot.
pub(crate) fn inherit_data_dir(command: &mut std::process::Command) {
	if let Some(entry) = current() {
		command.env("OCTOMIND_DATA_DIR", &entry.path);
	}
}

#[cfg(test)]
#[path = "test_support_tests.rs"]
mod tests;

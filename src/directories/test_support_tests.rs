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

//! Pins the sandbox mechanism the rest of the test suite relies on: a thread
//! keeps the data directory it resolved first, a guard restores the slot, and
//! nothing here touches the environment.

use super::*;
use crate::directories::get_octomind_data_dir;
use std::sync::mpsc::{channel, Sender};

/// Resolve the data directory and hand the path back.
fn resolve_and_send(resolved: &Sender<PathBuf>) {
	resolved
		.send(get_octomind_data_dir().expect("resolve data dir"))
		.expect("send resolved path");
}

#[test]
#[serial_test::serial]
fn a_thread_that_resolved_first_keeps_its_directory_across_a_sandbox() {
	let (step, steps) = channel::<()>();
	let (resolved, paths) = channel::<PathBuf>();
	let worker = std::thread::spawn(move || {
		resolve_and_send(&resolved);
		steps.recv().expect("wait for the sandbox to start");
		resolve_and_send(&resolved);
		steps.recv().expect("wait for the sandbox to end");
		resolve_and_send(&resolved);
	});

	let before = paths.recv().expect("first resolution");
	let sandbox = SharedDataDir::new();
	assert_ne!(sandbox.path(), before, "the sandbox is a different directory");
	step.send(()).expect("release the worker");
	assert_eq!(
		paths.recv().expect("second resolution"),
		before,
		"pinned before the sandbox"
	);
	drop(sandbox);
	step.send(()).expect("release the worker");
	assert_eq!(
		paths.recv().expect("third resolution"),
		before,
		"pinned after the sandbox"
	);
	worker.join().expect("worker thread");
}

#[test]
#[serial_test::serial]
fn a_thread_that_resolved_inside_a_sandbox_keeps_it_after_the_guard_dropped() {
	let sandbox = SharedDataDir::new();
	let path = sandbox.path().to_path_buf();
	let (step, steps) = channel::<()>();
	let (resolved, paths) = channel::<PathBuf>();
	let worker = std::thread::spawn(move || {
		resolve_and_send(&resolved);
		steps.recv().expect("wait for the guard to drop");
		resolve_and_send(&resolved);
	});

	assert_eq!(paths.recv().expect("inside the sandbox"), path);
	drop(sandbox);
	// The worker pinned the sandbox, so it keeps the directory on disk.
	assert!(path.exists(), "a pinned sandbox outlives its guard");
	step.send(()).expect("release the worker");
	assert_eq!(paths.recv().expect("after the guard dropped"), path);
	worker.join().expect("worker thread");
	// Deletion is not asserted here: a parallel test thread that resolved the data dir
	// while the sandbox sat in the slot pins it too, and so keeps the directory on disk.
	// The deletion itself is covered by the_last_holder_deletes_the_directory.
}

/// The entry never enters the slot, so its holders are only the ones this test
/// creates: the last of them deletes the directory.
#[test]
fn the_last_holder_deletes_the_directory() {
	let entry = Entry::owned(tempfile::tempdir().expect("create sandbox data dir"));
	let path = entry.path.clone();
	let (step, steps) = channel::<()>();
	let worker = std::thread::spawn(move || {
		steps.recv().expect("wait for the test thread to look");
		assert!(entry.path.exists(), "a holder keeps the directory on disk");
	});

	assert!(path.exists(), "the worker still holds the entry");
	step.send(()).expect("release the worker");
	worker.join().expect("worker thread");
	assert!(!path.exists(), "the last holder deletes the directory");
}

/// The pin is the thread-local itself, written without the slot: the directory
/// dies with the thread that pinned it, and nothing else can hold it.
#[test]
fn a_thread_releases_its_pin_when_it_exits() {
	let entry = Entry::owned(tempfile::tempdir().expect("create sandbox data dir"));
	let path = entry.path.clone();
	let pinned = entry.path.clone();
	let worker = std::thread::spawn(move || {
		PIN.with(|pin| *pin.borrow_mut() = Some(Some(entry)));
		assert!(pinned.exists(), "a pin keeps the directory on disk");
	});

	worker.join().expect("worker thread");
	assert!(!path.exists(), "a thread releases its pin when it exits");
}

#[test]
#[serial_test::serial]
fn the_guard_restores_the_slot_it_replaced() {
	let outer = SharedDataDir::new();
	let outer_path = outer.path().to_path_buf();
	{
		let inner = SharedDataDir::new();
		assert_eq!(sandboxed_dir().as_deref(), Some(inner.path()));
	}
	assert_eq!(sandboxed_dir().as_deref(), Some(outer_path.as_path()));
	drop(outer);
	assert_eq!(sandboxed_dir(), None, "no sandbox left behind");
}

#[test]
#[serial_test::serial]
fn the_guard_never_touches_the_environment() {
	let before = std::env::var_os("OCTOMIND_DATA_DIR");
	let sandbox = SharedDataDir::new();
	assert_eq!(std::env::var_os("OCTOMIND_DATA_DIR"), before);
	drop(sandbox);
	assert_eq!(std::env::var_os("OCTOMIND_DATA_DIR"), before);
}

#[test]
#[serial_test::serial]
fn an_adopted_directory_is_left_on_disk() {
	let dir = tempfile::tempdir().expect("adopted dir");
	{
		let sandbox = SharedDataDir::at(dir.path());
		assert_eq!(sandbox.path(), dir.path());
		assert_eq!(sandboxed_dir().as_deref(), Some(dir.path()));
	}
	assert!(dir.path().exists(), "the test owns an adopted directory");
}

#[test]
#[serial_test::serial]
fn an_adopted_directory_is_created_on_lookup_like_an_environment_path() {
	let parent = tempfile::tempdir().expect("adopted parent");
	let missing = parent.path().join("nested");
	let sandbox = SharedDataDir::at(&missing);
	assert_eq!(
		get_octomind_data_dir().expect("resolve data dir"),
		missing,
		"the pin answers with the sandbox path"
	);
	assert!(missing.is_dir(), "resolution creates a missing sandbox directory");
	drop(sandbox);
}

#[test]
#[serial_test::serial]
fn inherit_data_dir_sets_the_variable_only_under_a_sandbox() {
	let mut plain = std::process::Command::new("true");
	inherit_data_dir(&mut plain);
	assert!(
		plain.get_envs().next().is_none(),
		"no sandbox means the child sees the parent environment"
	);

	let sandbox = SharedDataDir::new();
	let mut child = std::process::Command::new("true");
	inherit_data_dir(&mut child);
	let handed: Vec<_> = child.get_envs().collect();
	assert_eq!(handed.len(), 1, "only the data dir is passed on: {handed:?}");
	assert_eq!(handed[0].0, "OCTOMIND_DATA_DIR");
	assert_eq!(handed[0].1, Some(sandbox.path().as_os_str()));
}

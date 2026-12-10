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

//! The run directory is chosen from the process environment. The unit tests
//! cannot change those variables: they run in parallel in one process and
//! other tests read the same ones. This binary owns its environment, so each
//! case sets it and restores it.

// Gated to unix: the run dir's location, its 0700 check and the socket path
// limit that the cases below exercise exist on unix only.
#![cfg(unix)]

use octomind::directories::{get_run_dir, print_directory_info, session_socket_path};
use std::path::{Path, PathBuf};

/// Points the run dir at `xdg` (or, for `None`, unsets the variable so the
/// system tmp is used), redirects the system tmp to `tmp` when given, and
/// sandboxes the data dir. The previous values return when the guard drops.
struct Env {
	xdg: Option<std::ffi::OsString>,
	tmp: Option<std::ffi::OsString>,
	data: Option<std::ffi::OsString>,
	_data_dir: tempfile::TempDir,
}

impl Env {
	fn install(xdg: Option<&Path>, tmp: Option<&std::ffi::OsStr>) -> Self {
		let previous = Self {
			xdg: std::env::var_os("XDG_RUNTIME_DIR"),
			tmp: std::env::var_os("TMPDIR"),
			data: std::env::var_os("OCTOMIND_DATA_DIR"),
			_data_dir: tempfile::tempdir().expect("sandbox data dir"),
		};
		match xdg {
			Some(dir) => std::env::set_var("XDG_RUNTIME_DIR", dir),
			None => std::env::remove_var("XDG_RUNTIME_DIR"),
		}
		match tmp {
			Some(dir) => std::env::set_var("TMPDIR", dir),
			None => std::env::remove_var("TMPDIR"),
		}
		std::env::set_var("OCTOMIND_DATA_DIR", previous._data_dir.path());
		previous
	}
}

impl Drop for Env {
	fn drop(&mut self) {
		restore("XDG_RUNTIME_DIR", self.xdg.take());
		restore("TMPDIR", self.tmp.take());
		restore("OCTOMIND_DATA_DIR", self.data.take());
	}
}

fn restore(name: &str, value: Option<std::ffi::OsString>) {
	match value {
		Some(value) => std::env::set_var(name, value),
		None => std::env::remove_var(name),
	}
}

/// A directory for this test's run dir under the system tmp. Each test leaves
/// its own in place: nothing in this binary reads it again, and the system tmp
/// is cleaned by the OS.
fn base(tag: &str) -> PathBuf {
	let dir = std::env::temp_dir().join(format!("octomind-run-dir-{tag}-{}", std::process::id()));
	std::fs::create_dir_all(&dir).expect("create the run dir base");
	dir
}

#[test]
#[serial_test::serial]
fn run_dir_leaves_no_legacy_run_dir_inside_the_data_dir() {
	let data = tempfile::tempdir().expect("data dir");
	let legacy = data.path().join("run");
	std::fs::create_dir_all(legacy.join("nested")).expect("legacy run dir");
	std::fs::write(legacy.join("nested").join("stale.sock"), b"").expect("stale socket file");
	let xdg = base("legacy");
	let _env = Env::install(Some(&xdg), None);
	std::env::set_var("OCTOMIND_DATA_DIR", data.path());

	let run = get_run_dir().expect("run dir");

	assert_eq!(run, xdg.join("octomind"));
	assert!(run.is_dir());
	assert!(
		!legacy.exists(),
		"run files used to live in the data dir and nothing wiped them: {}",
		legacy.display()
	);
}

#[test]
#[serial_test::serial]
fn session_socket_path_refuses_a_run_dir_that_leaves_no_room_for_a_socket() {
	// 104 bytes cover the whole path: the run dir, '/', the stem, ".sock" and
	// the NUL. The run dir is `<xdg>/octomind`, so an xdg of 87 bytes makes it
	// 96 and leaves a budget of one byte, where the shortest stem that stays
	// unique needs nine. A system tmp too long to pad makes the run dir
	// overflow the limit outright instead; either refusal names the limit.
	let base = base("long");
	let pad = 87usize.saturating_sub(base.as_os_str().len() + 1);
	let xdg = base.join("x".repeat(pad));
	// The run dir is created without its parents, as the login manager owns
	// the directory above it.
	std::fs::create_dir_all(&xdg).expect("create the xdg dir");
	let _env = Env::install(Some(&xdg), None);

	let error = session_socket_path("abc").expect_err("a run dir this long must be refused");

	assert!(error.to_string().contains("Unix socket path"), "{error:#}");
}

#[test]
#[serial_test::serial]
fn run_dir_falls_back_to_a_per_user_directory_under_the_system_tmp() {
	let base = base("fallback");
	let _env = Env::install(None, Some(base.as_os_str()));
	let uid = unsafe { libc::getuid() };
	let expected = base.join(format!("octomind-{uid}"));

	assert_eq!(get_run_dir().expect("run dir"), expected);
	assert!(expected.is_dir());

	// An empty XDG_RUNTIME_DIR is treated as unset.
	std::env::set_var("XDG_RUNTIME_DIR", "");
	assert_eq!(get_run_dir().expect("run dir"), expected);
}

#[test]
#[serial_test::serial]
fn run_dir_that_exists_as_a_file_is_rejected() {
	let base = base("file");
	let _env = Env::install(Some(&base), None);
	let squatted = base.join("octomind");
	std::fs::write(&squatted, b"not a directory").expect("squatted run dir");

	let error = get_run_dir().expect_err("a file in place of the run dir must be refused");

	assert!(error.to_string().contains("exists but is not a directory"), "{error:#}");
	std::fs::remove_file(&squatted).expect("remove the squatted run dir");
}

#[test]
#[serial_test::serial]
fn run_dir_whose_parent_is_missing_is_reported_as_a_failed_creation() {
	// The run dir is created, not created recursively: the directory above it
	// belongs to the login manager and is expected to exist.
	let missing = base("missing").join("xdg-does-not-exist");
	let _env = Env::install(Some(&missing), None);

	let error = get_run_dir().expect_err("a run dir without a parent must be refused");

	assert!(error.to_string().contains("failed to create run dir"), "{error:#}");
	assert!(!missing.exists());
}

#[test]
#[serial_test::serial]
fn directory_info_lists_every_location_and_creates_its_directories() {
	let xdg = base("info");
	let env = Env::install(Some(&xdg), None);

	print_directory_info().expect("directory info");

	for sub in ["config", "sessions", "logs", "cache"] {
		assert!(env._data_dir.path().join(sub).is_dir(), "{sub} directory");
	}
	assert!(xdg.join("octomind").is_dir(), "run directory");
}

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

#[test]
fn test_github_url() {
	let tap = Tap {
		name: "muvon/tap".to_string(),
		local_path: None,
	};
	assert_eq!(tap.github_url(), "https://github.com/muvon/octomind-tap");

	// Names that are not user/repo fall back to being used verbatim
	let odd = Tap {
		name: "https://example.com/x.git".to_string(),
		local_path: None,
	};
	assert_eq!(odd.github_url(), "https://example.com/x.git");
}

#[test]
fn test_parse_tap_arg() {
	let tap = parse_tap_arg("user/repo").expect("valid GitHub tap");
	assert_eq!(tap.name, "user/repo");
	assert!(tap.local_path.is_none());

	let local = parse_tap_arg("user/repo /some/path").expect("valid local tap");
	assert_eq!(local.name, "user/repo");
	assert_eq!(local.local_path.as_deref(), Some("/some/path"));

	// Not user/repo format
	assert!(parse_tap_arg("plain").is_err());
	assert!(parse_tap_arg("a/b/c").is_err());
}

#[test]
fn test_expand_path() {
	let home = dirs::home_dir().expect("home dir in test env");
	assert_eq!(expand_path("~/x").expect("tilde"), home.join("x"));
	let cwd = std::env::current_dir().expect("cwd");
	// `/abs/path` has no drive letter, so on Windows it is relative; build an absolute path for each OS.
	let abs = cwd.join("abs").join("path");
	assert_eq!(expand_path(abs.to_str().expect("utf-8")).expect("absolute"), abs);
	assert_eq!(expand_path("./rel").expect("relative"), cwd.join("rel"));
	// Any other relative path resolves against the current directory too, not against
	// the folder that will hold the tap symlink.
	for rel in [".", "rel", "../x"] {
		let expanded = expand_path(rel).expect(rel);
		assert!(expanded.is_absolute(), "{rel} -> {}", expanded.display());
		assert_eq!(expanded, cwd.join(rel));
	}
}

/// Write `.git/REFRESH_STAMP` holding `content` as a refresh started at `at`.
fn write_refresh_stamp(git: &Path, content: &str, at: SystemTime) -> fs::File {
	let mut stamp = fs::File::create(git.join(REFRESH_STAMP)).expect("create stamp");
	stamp.write_all(content.as_bytes()).expect("write stamp");
	stamp.set_modified(at).expect("date stamp");
	stamp
}

#[test]
fn a_failed_refresh_gives_the_stamp_back_so_the_next_start_retries() {
	let tap = tempfile::tempdir().expect("tempdir");
	let git = tap.path().join(".git");
	fs::create_dir_all(&git).expect("git dir");
	let stamp = refresh_stamp(Some("no-such-ref"));
	write_refresh_stamp(&git, &stamp, SystemTime::now());
	assert!(
		!refresh_due(tap.path(), &stamp),
		"the claim holds the refresh off while it runs"
	);

	// An empty `.git` is not a repository, so the sync fails.
	sync_or_release_stamp(tap.path(), "acme/tap", Some("no-such-ref"));

	assert!(!git.join(REFRESH_STAMP).exists(), "a failed sync releases the stamp");
	assert!(refresh_due(tap.path(), &stamp), "the next start refreshes again");
}

#[test]
fn tap_refresh_is_due_only_when_the_last_fetch_is_older_than_the_interval() {
	let tap = tempfile::tempdir().expect("tempdir");
	assert!(
		refresh_due(tap.path(), &refresh_stamp(None)),
		"a clone that never fetched refreshes at once"
	);

	let git = tap.path().join(".git");
	fs::create_dir_all(&git).expect("create .git");
	let stale = SystemTime::now() - TAP_REFRESH_INTERVAL - Duration::from_secs(1);
	write_refresh_stamp(&git, &refresh_stamp(None), stale);
	let fetch_head = fs::File::create(git.join("FETCH_HEAD")).expect("create FETCH_HEAD");
	assert!(
		!refresh_due(tap.path(), &refresh_stamp(None)),
		"a fresh fetch skips the refresh"
	);

	fetch_head.set_modified(stale).expect("age FETCH_HEAD");
	assert!(
		refresh_due(tap.path(), &refresh_stamp(None)),
		"an old fetch refreshes again"
	);
}

#[test]
fn a_started_refresh_counts_as_fresh_until_the_interval_passes() {
	let tap = tempfile::tempdir().expect("tempdir");
	let git = tap.path().join(".git");
	fs::create_dir_all(&git).expect("create .git");
	let stale = SystemTime::now() - TAP_REFRESH_INTERVAL - Duration::from_secs(1);

	let fetch_head = fs::File::create(git.join("FETCH_HEAD")).expect("create FETCH_HEAD");
	fetch_head.set_modified(stale).expect("age FETCH_HEAD");
	let stamp = write_refresh_stamp(&git, &refresh_stamp(None), stale);
	assert!(
		refresh_due(tap.path(), &refresh_stamp(None)),
		"an old stamp and an old fetch are due"
	);

	stamp.set_modified(SystemTime::now()).expect("refresh stamp");
	assert!(
		!refresh_due(tap.path(), &refresh_stamp(None)),
		"a fresh stamp holds off another process"
	);

	stamp.set_modified(stale).expect("age stamp");
	fetch_head.set_modified(SystemTime::now()).expect("refresh FETCH_HEAD");
	assert!(
		!refresh_due(tap.path(), &refresh_stamp(None)),
		"the newer of the two decides"
	);
}

#[test]
fn a_clone_refreshed_by_another_version_is_due_at_once() {
	let tap = tempfile::tempdir().expect("tempdir");
	let git = tap.path().join(".git");
	fs::create_dir_all(&git).expect("create .git");
	fs::File::create(git.join("FETCH_HEAD")).expect("create FETCH_HEAD");
	write_refresh_stamp(&git, "0.0.0-previous", SystemTime::now());

	assert!(
		refresh_due(tap.path(), &refresh_stamp(None)),
		"the first run after an upgrade refreshes before the interval passes"
	);
}

#[test]
fn a_changed_ref_makes_the_built_in_tap_refresh_due_at_once() {
	let tap = tempfile::tempdir().expect("tempdir");
	let git = tap.path().join(".git");
	fs::create_dir_all(&git).expect("create .git");
	fs::File::create(git.join("FETCH_HEAD")).expect("create FETCH_HEAD");
	write_refresh_stamp(&git, &refresh_stamp(Some("main")), SystemTime::now());

	assert!(
		!refresh_due(tap.path(), &refresh_stamp(Some("main"))),
		"the same ref inside the interval holds off a refresh"
	);
	assert!(
		refresh_due(tap.path(), &refresh_stamp(Some("flat-agents"))),
		"another ref refreshes before the interval passes"
	);
	assert!(
		refresh_due(tap.path(), &refresh_stamp(None)),
		"a tap that followed the ref and now follows HEAD refreshes too"
	);
}

#[test]
fn the_refresh_stamp_carries_the_ref_only_for_the_built_in_tap() {
	assert_eq!(refresh_stamp(None), env!("CARGO_PKG_VERSION"));
	assert_eq!(
		refresh_stamp(Some("feature/x")),
		format!("{} feature/x", env!("CARGO_PKG_VERSION"))
	);
}

#[test]
fn locks_left_by_a_killed_git_are_removed_once_stale() {
	// Prod 2026-10-24: a pull killed mid-merge left ORIG_HEAD.lock and every
	// later pull failed for a week.
	let tap = tempfile::tempdir().expect("tempdir");
	let git = tap.path().join(".git");
	fs::create_dir_all(&git).expect("create .git");
	let stale = fs::File::create(git.join("ORIG_HEAD.lock")).expect("create stale lock");
	stale
		.set_modified(SystemTime::now() - STALE_LOCK_AGE - Duration::from_secs(1))
		.expect("age lock");
	fs::File::create(git.join("index.lock")).expect("create live lock");
	fs::File::create(git.join("FETCH_HEAD")).expect("create FETCH_HEAD");

	remove_stale_locks(&git);

	assert!(
		!git.join("ORIG_HEAD.lock").exists(),
		"a lock older than the limit has no owner"
	);
	assert!(
		git.join("index.lock").exists(),
		"a fresh lock may belong to a running git"
	);
	assert!(git.join("FETCH_HEAD").exists(), "only lock files are touched");
}

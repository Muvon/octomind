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
fn replace_swaps_content_and_leaves_no_temp_file() {
	let dir = tempfile::tempdir().expect("tempdir");
	let dest = dir.path().join("cache.toml");
	std::fs::write(&dest, "OLD").expect("seed destination");

	replace(&dest, b"NEW-CONTENT").expect("replace");

	assert_eq!(std::fs::read_to_string(&dest).expect("read destination"), "NEW-CONTENT");
	let left: Vec<_> = std::fs::read_dir(dir.path())
		.expect("read dir")
		.map(|e| e.expect("dir entry").path())
		.collect();
	assert_eq!(left, vec![dest], "only the destination remains");
}

#[test]
fn a_missing_map_file_is_an_empty_map() {
	let dir = tempfile::tempdir().expect("tempdir");
	let map: HashMap<String, String> = read_json_map(&dir.path().join("absent.json")).expect("read");
	assert!(map.is_empty());
}

#[test]
fn an_unparseable_map_file_is_an_error_not_an_empty_map() {
	let dir = tempfile::tempdir().expect("tempdir");
	let path = dir.path().join("map.json");
	std::fs::write(&path, "not valid json {{{").expect("seed");
	let err = read_json_map::<String>(&path).expect_err("corrupt file must fail");
	assert!(format!("{err:#}").contains("failed to parse"), "{err:#}");
}

#[test]
fn a_map_round_trips_through_write_and_read() {
	let dir = tempfile::tempdir().expect("tempdir");
	let path = dir.path().join("nested").join("map.json");
	let map = HashMap::from([("a".to_string(), 1u32), ("b".to_string(), 2)]);
	write_json_map(&path, &map).expect("write");
	assert_eq!(read_json_map::<u32>(&path).expect("read"), map);
}

// Windows-only: only Windows refuses to rename over a file another handle holds
// open without share-delete, POSIX rename replaces it, so the failure these
// constants and the two tests below reproduce cannot happen on Linux or macOS.
// std exposes no share-mode constants and windows-sys' Win32_Storage_FileSystem
// feature is not enabled for this crate, so a reader's two modes are named here;
// FILE_SHARE_DELETE is left out on purpose, that is what blocks the rename.
#[cfg(windows)]
const FILE_SHARE_READ: u32 = 0x0000_0001;
#[cfg(windows)]
const FILE_SHARE_WRITE: u32 = 0x0000_0002;

// Windows-only, for the reason stated next to the share-mode constants: this is
// the CI failure (a reader holding the target without share-delete) made
// deterministic. The handle is opened before the clock starts and dropped only
// HOLD after the release the test thread sends, so replace() cannot succeed
// without waiting for it - the test cannot pass by racing.
#[cfg(windows)]
#[test]
fn replace_waits_out_a_handle_that_keeps_the_target_open_without_share_delete() {
	use std::os::windows::fs::OpenOptionsExt;
	use std::sync::mpsc;
	use std::time::{Duration, Instant};

	// Long enough that the retries have to span it, short enough to stay a test:
	// the waits before the fourth attempt sum to 20+40+80 = 140ms, shorter than
	// the hold, so the replace has to sit through several retries. What the test
	// asserts is elapsed >= HOLD, which is what makes it independent of Windows
	// timer granularity: which attempt lands after the handle is dropped varies.
	const HOLD: Duration = Duration::from_millis(150);

	let dir = tempfile::tempdir().expect("tempdir");
	let dest = dir.path().join("keystore.json");
	replace(&dest, b"OLD").expect("seed destination");

	let handle = std::fs::OpenOptions::new()
		.read(true)
		.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
		.open(&dest)
		.expect("open the target for reading");

	let (opened_tx, opened_rx) = mpsc::channel();
	let (release_tx, release_rx) = mpsc::channel::<()>();
	let holder = std::thread::spawn(move || {
		opened_tx.send(()).expect("report the handle is open");
		// The hold starts when the test thread asks for it and never earlier, so
		// the wait replace() has to sit through is at least HOLD. Waiting for the
		// release first and only then sleeping the hold keeps the handle open for
		// the whole HOLD; a recv_timeout would return the moment the release
		// arrives and drop the handle microseconds into the hold.
		release_rx.recv().expect("the test thread starts the hold");
		std::thread::sleep(HOLD);
		drop(handle);
	});

	opened_rx.recv().expect("holder opened the target");
	let started = Instant::now();
	release_tx.send(()).expect("start the hold");
	replace(&dest, b"NEW-CONTENT").expect("replace must wait out the holder");
	let elapsed = started.elapsed();
	holder.join().expect("holder thread");

	assert!(
		elapsed >= HOLD,
		"replace returned after {elapsed:?}, before the handle was dropped"
	);
	assert_eq!(std::fs::read_to_string(&dest).expect("read destination"), "NEW-CONTENT");
	let left: Vec<_> = std::fs::read_dir(dir.path())
		.expect("read dir")
		.map(|e| e.expect("dir entry").path())
		.collect();
	assert_eq!(left, vec![dest], "only the destination remains");
}

// Windows-only, for the reason stated next to the share-mode constants: a handle
// that is never released is the case the bounded retries must give up on, and
// only Windows has it. POSIX replace() succeeds here, which is the whole point.
#[cfg(windows)]
#[test]
fn replace_gives_up_on_a_handle_that_is_never_released() {
	use std::os::windows::fs::OpenOptionsExt;
	use std::time::{Duration, Instant};

	let dir = tempfile::tempdir().expect("tempdir");
	let dest = dir.path().join("keystore.json");
	replace(&dest, b"OLD").expect("seed destination");

	// Held to the end of the test: the handle the retries have to give up on.
	let _handle = std::fs::OpenOptions::new()
		.read(true)
		.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE)
		.open(&dest)
		.expect("open the target for reading");

	let started = Instant::now();
	let err = replace(&dest, b"NEW-CONTENT").expect_err("a handle that never releases must fail");
	let elapsed = started.elapsed();

	assert!(format!("{err:#}").contains("failed to replace"), "{err:#}");
	// The five scheduled sleeps sum to 620ms and sleep never returns early, so a
	// run that really retried cannot come back sooner; 600ms leaves room for
	// timer granularity without letting the retries go missing.
	assert!(
		elapsed >= Duration::from_millis(600),
		"the retries did not happen: {elapsed:?}"
	);
	// 620ms is the schedule; 5s leaves headroom for a loaded runner.
	assert!(
		elapsed < Duration::from_secs(5),
		"the retries stay bounded: {elapsed:?}"
	);
	assert_eq!(std::fs::read_to_string(&dest).expect("read destination"), "OLD");
	// No leftover assertion here: a failed persist leaves the temp file to
	// TempPath::drop, whose removal is best-effort, so a scanner holding it
	// without share-delete can keep it. Only the success path, and POSIX in the
	// every-OS test, assert it.
}

// The every-OS half of the test above: a held-open target cannot be used as the
// trigger because POSIX rename replaces it, so an unreplaceable target (a
// directory where the file should be) carries the same guarantee everywhere -
// replace() returns its error with context instead of hanging or looping.
#[test]
fn replacing_a_target_that_cannot_be_replaced_fails_with_context() {
	let dir = tempfile::tempdir().expect("tempdir");
	let dest = dir.path().join("keystore.json");
	std::fs::create_dir(&dest).expect("seed a directory where the target should be");

	let err = replace(&dest, b"NEW-CONTENT").expect_err("a directory cannot be replaced by a file");
	assert!(format!("{err:#}").contains("failed to replace"), "{err:#}");
	// The leftover is asserted on POSIX: unlinking the temp file we own inside a
	// fresh temp dir cannot be blocked by another process's handle, so the check
	// cannot flake and a failed replace() must not litter the data directory.
	// Not asserted on Windows, for the reason stated in the give-up test.
	#[cfg(not(windows))]
	let left: Vec<_> = std::fs::read_dir(dir.path())
		.expect("read dir")
		.map(|e| e.expect("dir entry").path())
		.collect();
	#[cfg(not(windows))]
	assert_eq!(left, vec![dest], "only the destination remains");
}

#[test]
fn a_held_lock_blocks_every_other_handle_until_it_drops() {
	let dir = tempfile::tempdir().expect("tempdir");
	let lock_path = dir.path().join("store.lock");
	let held = lock(&lock_path).expect("lock");
	let other = File::options().write(true).open(&lock_path).expect("open lock file");
	assert!(other.try_lock().is_err(), "a second handle must not get the lock");
	drop(held);
	other.try_lock().expect("lock is free once the holder drops");
}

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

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
#[serial_test::serial]
fn compression_ids_count_up_per_session_and_skip_existing_archives() {
	let _data = crate::session::chat::test_support::DataDirGuard::new();
	assert_eq!(get_compression_id("alpha").unwrap(), "comp_1");
	assert_eq!(get_compression_id("alpha").unwrap(), "comp_2");
	assert_eq!(get_compression_id("beta").unwrap(), "comp_1");
	let archive = crate::directories::get_sessions_dir()
		.unwrap()
		.join("archive")
		.join("alpha");
	std::fs::create_dir_all(&archive).unwrap();
	std::fs::write(archive.join("comp_3.jsonl"), "").unwrap();
	assert_eq!(get_compression_id("alpha").unwrap(), "comp_4");
}

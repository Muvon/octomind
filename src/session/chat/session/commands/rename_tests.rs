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

//! Handler-level tests for the rename command: a title set, a blank title
//! clearing it, and a store that cannot be written reported as an error.

use super::*;
use crate::directories::test_support::SharedDataDir;

/// The rename output a handler returned, or a failure naming what it was.
fn rename_output(result: CommandResult) -> (String, Option<String>) {
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected command output");
	};
	match *output {
		CommandOutput::Rename { session_name, title } => (session_name, title),
		other => panic!("expected a rename output, got {other:?}"),
	}
}

#[tokio::test]
#[serial_test::serial]
async fn rename_sets_the_title_of_the_current_session() {
	let _data = SharedDataDir::new();
	let mut session = ChatSession::for_tests(Vec::new());

	let result = handle_rename(&mut session, &["My", "Title"]).await.expect("handled");
	let (session_name, title) = rename_output(result);

	assert_eq!(session_name, session.session.info.name);
	assert_eq!(title.as_deref(), Some("My Title"));
	let meta = crate::session::titles::get_session_meta(&session_name).expect("metadata written");
	assert_eq!(meta.title.as_deref(), Some("My Title"));
	assert_eq!(meta.role.as_deref(), Some("core"));
	assert_eq!(meta.model.as_deref(), Some("anthropic/claude-3-5-sonnet"));
}

#[tokio::test]
#[serial_test::serial]
async fn rename_with_a_blank_title_clears_it() {
	let _data = SharedDataDir::new();
	let mut session = ChatSession::for_tests(Vec::new());
	handle_rename(&mut session, &["Before"]).await.expect("handled");

	let result = handle_rename(&mut session, &["   "]).await.expect("handled");
	let (session_name, title) = rename_output(result);

	assert_eq!(title, None);
	let meta = crate::session::titles::get_session_meta(&session_name).expect("metadata kept");
	assert!(meta.title.is_none());

	// No argument at all is the same instruction: clear it.
	let result = handle_rename(&mut session, &[]).await.expect("handled");
	let (_, title) = rename_output(result);
	assert_eq!(title, None);
	let meta = crate::session::titles::get_session_meta(&session_name).expect("metadata kept");
	assert!(meta.title.is_none());
}

#[tokio::test]
#[serial_test::serial]
async fn rename_reports_a_store_failure_as_an_error() {
	let _data = SharedDataDir::new();
	let mut session = ChatSession::for_tests(Vec::new());
	// A directory in place of the store is an IO error the writer cannot fix.
	let dir = crate::directories::get_sessions_dir().unwrap();
	std::fs::create_dir(dir.join("titles.json")).unwrap();

	let result = handle_rename(&mut session, &["Title"]).await.expect("handled");
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected command output");
	};
	let CommandOutput::Error { error, .. } = *output else {
		panic!("expected an error output");
	};
	assert!(error.starts_with("Failed to rename session: "), "{error}");
}

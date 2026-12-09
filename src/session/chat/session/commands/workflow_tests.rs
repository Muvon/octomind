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
use crate::directories::test_support::SharedDataDir;

#[test]
fn split_input_keeps_everything_after_the_name_verbatim() {
	assert_eq!(
		split_input("/workflow summarize-thread https://a.example/t?x=1  second  part"),
		Some("https://a.example/t?x=1  second  part")
	);
	assert_eq!(
		split_input("  /workflow watch-page   https://b.example "),
		Some("https://b.example")
	);
}

#[test]
fn split_input_rejects_missing_input() {
	assert_eq!(split_input("/workflow"), None);
	assert_eq!(split_input("/workflow watch-page"), None);
	assert_eq!(split_input("/workflow watch-page   "), None);
}

#[tokio::test]
#[serial_test::serial]
async fn name_without_input_shows_definition_not_a_run() {
	let data = SharedDataDir::new();
	// Pre-create the default tap dir so `load_taps` never tries to clone it.
	let wf_dir = data
		.path()
		.join("taps")
		.join("muvon")
		.join("octomind-tap")
		.join("workflows");
	std::fs::create_dir_all(&wf_dir).expect("workflows dir");
	std::fs::write(wf_dir.join("watch-page.toml"), "description = \"d\"\n").expect("workflow");

	let res = handle_workflow("/workflow watch-page", &["watch-page"]).await;
	let CommandResult::HandledWithOutput(out) = res.unwrap() else {
		panic!("expected output");
	};
	let CommandOutput::Workflow { data } = *out else {
		panic!("expected workflow output");
	};
	assert_eq!(data["subcommand"], "show");
	assert_eq!(data["name"], "watch-page");
	assert_eq!(data["source_tap"], "muvon/tap");
	assert_eq!(data["definition"], "description = \"d\"\n");
}

#[tokio::test]
#[serial_test::serial]
async fn bare_command_lists_every_tap_workflow_by_name() {
	let data = SharedDataDir::new();
	let wf_dir = data
		.path()
		.join("taps")
		.join("muvon")
		.join("octomind-tap")
		.join("workflows");
	std::fs::create_dir_all(&wf_dir).expect("workflows dir");
	std::fs::write(wf_dir.join("watch-page.toml"), "description = \"watch a page\"\n").expect("workflow");
	std::fs::write(wf_dir.join("audit-repo.toml"), "description = \"audit a repo\"\n").expect("workflow");

	let res = handle_workflow("/workflow", &[]).await;
	let CommandResult::HandledWithOutput(out) = res.unwrap() else {
		panic!("expected output");
	};
	let CommandOutput::Workflow { data } = *out else {
		panic!("expected workflow output");
	};

	assert_eq!(data["subcommand"], "list");
	let workflows = data["workflows"].as_array().expect("workflows array");
	let names: Vec<&str> = workflows
		.iter()
		.filter_map(|workflow| workflow["name"].as_str())
		.collect();
	assert!(names.contains(&"audit-repo"), "workflows: {data}");
	assert!(names.contains(&"watch-page"), "workflows: {data}");
	let mut sorted = names.clone();
	sorted.sort_unstable();
	assert_eq!(names, sorted, "workflows must be listed by name: {data}");

	let audit = workflows
		.iter()
		.find(|workflow| workflow["name"] == "audit-repo")
		.expect("audit-repo entry");
	assert_eq!(audit["description"], "audit a repo");
	assert_eq!(audit["source_tap"], "muvon/tap");
}

#[tokio::test]
#[serial_test::serial]
async fn unknown_workflow_without_input_reports_the_lookup_error() {
	let data = SharedDataDir::new();
	// Pre-create the default tap dir so `load_taps` never tries to clone it.
	std::fs::create_dir_all(
		data.path()
			.join("taps")
			.join("muvon")
			.join("octomind-tap")
			.join("workflows"),
	)
	.expect("workflows dir");

	let res = handle_workflow("/workflow no-such-workflow", &["no-such-workflow"]).await;
	let CommandResult::HandledWithOutput(out) = res.unwrap() else {
		panic!("expected output");
	};
	let CommandOutput::Workflow { data } = *out else {
		panic!("expected workflow output");
	};

	assert_eq!(data["subcommand"], "error");
	let message = data["message"].as_str().expect("message");
	assert!(
		message.contains("Workflow 'no-such-workflow' not found in any tap"),
		"unexpected message: {message}"
	);
	assert!(
		message.contains("workflows/no-such-workflow.toml"),
		"the message must name what was looked for: {message}"
	);
}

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

use serde_json::json;

use super::*;

fn translator() -> Translator {
	let server_by_tool = HashMap::from([("generate_media".to_string(), "cloud".to_string())]);
	Translator::new("s1".to_string(), "codex", server_by_tool)
}

fn step(id: &str, name: &str, server: Option<&str>, status: StepStatus, output: &str) -> Step {
	Step {
		id: id.to_string(),
		name: name.to_string(),
		server: server.map(str::to_string),
		params: json!({ "command": "ls" }),
		status,
		output: output.to_string(),
	}
}

/// Each frame as `type: what it shows`.
fn shown(frames: &[ServerMessage]) -> Vec<String> {
	frames
		.iter()
		.map(|frame| match frame {
			ServerMessage::Assistant(frame) => format!("assistant: {}", frame.content),
			ServerMessage::Thinking(frame) => format!("thinking: {}", frame.content),
			ServerMessage::ToolUse(frame) => format!("tool_use: {}/{} {}", frame.server, frame.tool, frame.params),
			ServerMessage::ToolResult(frame) => format!("tool_result: {} {}", frame.success, frame.content),
			frame => format!("{frame:?}"),
		})
		.collect()
}

#[tokio::test]
async fn text_is_joined_and_sent_twice_a_second_at_most() {
	let mut translator = translator();
	assert!(translator.text("m1".into(), "Hel").is_empty());
	// The first piece does not wait.
	assert_eq!(shown(&translator.flush_due()), ["assistant: Hel"]);
	assert_eq!(translator.due(), None);

	translator.text("m1".into(), "lo ");
	translator.text("m1".into(), "you");
	assert!(translator.flush_due().is_empty());
	assert!(translator.due().unwrap() > Instant::now());
	tokio::time::sleep(TEXT_INTERVAL).await;
	assert_eq!(shown(&translator.flush_due()), ["assistant: lo you"]);
}

#[test]
fn a_new_message_starts_a_new_paragraph_but_not_after_a_step() {
	let mut translator = translator();
	translator.text("m1".into(), "One.");
	translator.text("m2".into(), "Two.");
	assert_eq!(shown(&translator.flush()), ["assistant: One.\n\nTwo."]);
	translator.step(step("t1", "shell", None, StepStatus::Done, ""));
	translator.text("m3".into(), "Three.");
	assert_eq!(shown(&translator.flush()), ["assistant: Three."]);
}

#[test]
fn much_text_does_not_wait() {
	let mut translator = translator();
	translator.text("m1".into(), "a");
	translator.flush_due();
	assert_eq!(translator.text("m1".into(), &"b".repeat(TEXT_MAX_BYTES)).len(), 1);
}

#[test]
fn a_thought_shows_its_end_and_goes_before_the_text() {
	let mut translator = translator();
	translator.thought(&"é".repeat(THOUGHT_MAX_BYTES));
	translator.thought("end");
	let frames = translator.flush_due();
	let ServerMessage::Thinking(thought) = &frames[0] else {
		panic!("expected a thought");
	};
	assert!(thought.content.len() <= THOUGHT_MAX_BYTES && thought.content.ends_with("éend"));
	translator.thought(" more");
	assert!(translator.flush_due().is_empty(), "a second has to pass");
	let mut frames = translator.text("m1".into(), "So:");
	frames.extend(translator.flush());
	assert!(shown(&frames)[0].ends_with("éend more"));
	assert_eq!(shown(&frames)[1], "assistant: So:");
	// The next thought does not repeat the last one.
	translator.thought("New.");
	assert_eq!(shown(&translator.flush()), ["thinking: New."]);
}

#[test]
fn a_step_is_announced_once_and_finished_once() {
	let mut translator = translator();
	translator.text("m1".into(), "I will look.");
	assert!(translator
		.step(step("t1", "shell", None, StepStatus::Pending, ""))
		.is_empty());
	assert_eq!(
		shown(&translator.step(step("t1", "shell", None, StepStatus::Running, ""))),
		["assistant: I will look.", "tool_use: codex/shell {\"command\":\"ls\"}"]
	);
	assert!(translator
		.step(step("t1", "shell", None, StepStatus::Running, "a"))
		.is_empty());
	assert_eq!(
		shown(&translator.step(step("t1", "shell", None, StepStatus::Done, "a b"))),
		["tool_result: true a b"]
	);
	assert!(translator
		.step(step("t1", "shell", None, StepStatus::Done, "a b"))
		.is_empty());
}

#[test]
fn our_tools_keep_the_server_they_come_from() {
	let mut translator = translator();
	let ours = step("t1", "generate_media", Some(SERVER_NAME), StepStatus::Failed, "no");
	assert_eq!(
		shown(&translator.step(ours)),
		[
			"tool_use: cloud/generate_media {\"command\":\"ls\"}",
			"tool_result: false no"
		]
	);
	let theirs = step("t2", "search", Some("docs"), StepStatus::Running, "");
	assert_eq!(
		shown(&translator.step(theirs)),
		["tool_use: docs/search {\"command\":\"ls\"}"]
	);
}

#[test]
fn the_end_of_a_turn_closes_what_is_open() {
	let mut translator = translator();
	translator.step(step("t1", "shell", None, StepStatus::Running, "tick"));
	translator.text("m1".into(), "Bye.");
	assert_eq!(
		shown(&translator.finish()),
		[
			"assistant: Bye.",
			"tool_result: false tick\nNot finished when the turn ended."
		]
	);
	assert!(translator.finish().is_empty());
}

#[test]
fn a_step_that_outlives_the_turn_is_no_failure() {
	let mut translator = translator();
	translator.step(step("t1", "shell", None, StepStatus::Running, "ready"));
	assert_eq!(
		shown(&translator.step(step("t1", "shell", None, StepStatus::OutlivesTurn, "ready"))),
		["tool_result: true ready\nStill running when the turn ended."]
	);
	assert!(translator.finish().is_empty());
}

#[test]
fn output_that_comes_in_parts_is_shortened_like_a_whole_one() {
	for length in [
		0,
		STEP_END_BYTES,
		STEP_MAX_BYTES,
		STEP_MAX_BYTES + 1,
		5 * STEP_MAX_BYTES,
	] {
		let whole: String = ('a'..='z').cycle().take(length).collect();
		let mut output = LongOutput::default();
		for part in whole.as_bytes().chunks(1000) {
			output.push(std::str::from_utf8(part).unwrap());
			assert!(output.head.len() + output.tail.len() <= STEP_END_BYTES + STEP_MAX_BYTES);
		}
		let shown = output.to_string();
		assert!(shown.len() <= STEP_MAX_BYTES, "{length} became {}", shown.len());
		assert_eq!(shown == whole, length <= STEP_MAX_BYTES);
		assert_eq!(shown, shorten_text(whole), "of {length} bytes");
	}
}

#[test]
fn long_output_keeps_beginning_and_end() {
	let mut translator = translator();
	let output = format!("first{}last", "é".repeat(STEP_MAX_BYTES));
	let frames = translator.step(step("t1", "shell", None, StepStatus::Done, &output));
	let ServerMessage::ToolResult(result) = &frames[1] else {
		panic!("expected a result");
	};
	assert!(result.content.len() <= STEP_MAX_BYTES);
	assert!(result.content.starts_with("first") && result.content.ends_with("last"));
	assert!(result.content.contains("bytes left out"));
}

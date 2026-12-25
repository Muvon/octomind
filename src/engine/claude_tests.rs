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
use crate::engine::tests::{event_channel, told, transcript};

/// Feed a recorded conversation to a reader. Returns what was told, what the reader
/// asked the driver to do, and the failure that ended the program, if one did.
fn replay(name: &str) -> (Vec<String>, Vec<DriverAction>, Option<Failure>) {
	let (events, mut receiver) = event_channel();
	let mut reader = Reader::new("Claude Code", events, None);
	let mut asked = Vec::new();
	for (sent, message) in transcript(name) {
		if sent {
			if message["type"] == "user" {
				reader.prompt = message["uuid"].as_str().map(str::to_string);
			}
			continue;
		}
		match reader.read(&message) {
			Ok(DriverAction::Nothing) => {}
			Ok(read) => asked.push(read),
			Err(failure) => return (told(&mut receiver), asked, Some(failure)),
		}
	}
	(told(&mut receiver), asked, None)
}

#[test]
fn a_command_is_one_step_between_two_texts() {
	let (told, _, failure) = replay("claude-shell");
	assert_eq!(failure, None);
	assert_eq!(told[0], "model claude-sonnet-5-6");
	assert_eq!(told[1], "on record");
	assert_eq!(told[2], "I will run it.");
	assert!(
		told[3].starts_with("Running Bash {\"command\":\"echo out-line"),
		"{told:?}"
	);
	assert!(told[4].starts_with("Done Bash"), "{told:?}");
	assert!(told[4].contains("out-line"), "{told:?}");
	assert_eq!(told[5..], ["It ran.", "ended ours Done 84"]);
}

#[test]
fn a_failed_command_keeps_its_exit_code() {
	let (told, ..) = replay("claude-fail");
	assert!(
		told.iter()
			.any(|line| line.starts_with("Failed Bash") && line.ends_with("\"Exit code 3\\nboom\"")),
		"{told:?}"
	);
	assert_eq!(told.last().unwrap(), "ended ours Done 84");
}

#[test]
fn a_tool_of_an_mcp_server_loses_its_prefix() {
	let (told, ..) = replay("claude-mcp");
	assert!(
		told.iter()
			.any(|line| line == "Done spike/spike_echo {\"text\":\"hello mcp\"} -> \"echo: hello mcp\""),
		"{told:?}"
	);
}

#[test]
fn a_thought_comes_before_the_text() {
	let (told, ..) = replay("claude-thought");
	assert_eq!(told.len(), 5, "{told:?}");
	assert_eq!(told[4], "ended ours Done 42");
}

#[test]
fn background_work_opens_a_turn_of_its_own() {
	let (told, ..) = replay("claude-bg");
	let ended = told.iter().position(|line| line.starts_with("ended ours")).unwrap();
	assert!(told[..ended].contains(&"background true false".to_string()), "{told:?}");
	assert_eq!(
		told[ended + 1..],
		[
			"background false false",
			"started: Background command \"Run a test command\" completed (exit code 0)",
			"model claude-sonnet-5-6",
			"Reply to a message without a scenario.",
			"ended its own Done 42",
			// The next message.
			"model claude-sonnet-5-6",
			"Hello from the mock model.",
			"ended ours Done 42"
		],
		"{told:?}"
	);
}

#[test]
fn a_subagents_own_steps_stay_inside_its_step() {
	let (told, ..) = replay("claude-agent");
	let steps: Vec<&String> = told
		.iter()
		.filter(|line| line.starts_with("Running") || line.starts_with("Done"))
		.collect();
	assert!(!steps.is_empty(), "{told:?}");
	assert!(steps.iter().all(|line| line.contains(" Agent ")), "{told:?}");
	// The program will tell what the subagent found in a turn of its own.
	assert!(told.contains(&"background true true".to_string()), "{told:?}");
	assert!(told.last().unwrap().starts_with("ended its own Done"), "{told:?}");
}

#[test]
fn a_stop_is_no_failure() {
	let (told, ..) = replay("claude-interrupt");
	assert!(told.iter().any(|line| line.starts_with("Failed Bash")), "{told:?}");
	assert!(
		told.iter().any(|line| line.starts_with("ended ours Stopped")),
		"{told:?}"
	);
	// The next message of the same process works.
	assert!(told.last().unwrap().starts_with("ended ours Done"), "{told:?}");
	assert!(
		!told.iter().any(|line| line.contains("interrupted by user")),
		"{told:?}"
	);
}

#[test]
fn nobody_signed_in_ends_the_turn_and_leaves_no_conversation() {
	let (told, ..) = replay("claude-nologin");
	let last = told.last().unwrap();
	assert!(
		last.contains("SignIn") && last.contains("Please run /login"),
		"{told:?}"
	);
	assert!(!told.contains(&"on record".to_string()), "{told:?}");
}

#[test]
fn a_refused_key_is_not_tried_again() {
	let (_, _, failure) = replay("claude-auth");
	assert_eq!(failure.unwrap().kind, FailureKind::SignIn);
}

#[test]
fn a_used_up_plan_is_a_limit_in_the_makers_words() {
	let (told, ..) = replay("claude-planlimit");
	let last = told.last().unwrap();
	assert!(last.contains("Limit") && last.contains("5-hour limit"), "{told:?}");
}

#[test]
fn a_lost_conversation_is_told_apart() {
	let (_, _, failure) = replay("claude-resumelost");
	assert_eq!(failure.unwrap().kind, FailureKind::SessionLost);
}

#[test]
fn a_question_becomes_a_form_and_its_answer_goes_back_by_question() {
	let (_, mut asked, _) = replay("claude-ask");
	assert_eq!(asked.len(), 1);
	let DriverAction::Question { input, step_id, .. } = asked.remove(0) else {
		panic!("expected a question");
	};
	assert_eq!(step_id.as_deref(), Some("toolu_mock61"));
	let form = serde_json::to_value(question_form(&input).unwrap()).unwrap();
	assert_eq!(form["message"], "Which colour?");
	let fields = &form["requestedSchema"]["properties"];
	assert_eq!(fields["question_0"]["title"], "Colour");
	assert_eq!(fields["question_0"]["oneOf"][1]["const"], "Blue");
	assert_eq!(fields["question_0"]["oneOf"][1]["title"], "Blue: A cold one");

	let accept = |content: Value| ElicitResult::new(ElicitationAction::Accept).with_content(content);
	let answers = accepted_answers(
		&input,
		&accept(json!({ "question_0": "Blue", "question_0_note": "dark" })),
	);
	assert_eq!(
		Value::Object(answers.unwrap()),
		json!({ "Which colour?": "Blue, dark" })
	);
	assert!(accepted_answers(&input, &accept(json!({}))).is_none());
	assert!(accepted_answers(&input, &ElicitResult::new(ElicitationAction::Decline)).is_none());
}

#[test]
fn several_choices_come_back_as_one_answer() {
	let input = json!({ "questions": [
		{ "question": "Which?", "multiSelect": true, "options": [{ "label": "A" }, { "label": "B" }] }
	] });
	assert!(question_form(&input).is_some());
	let result = ElicitResult::new(ElicitationAction::Accept).with_content(json!({ "question_0": ["A", "B"] }));
	assert_eq!(
		Value::Object(accepted_answers(&input, &result).unwrap()),
		json!({ "Which?": "A, B" })
	);
}

#[test]
fn only_offered_models_and_efforts_are_taken() {
	let (events, mut receiver) = event_channel();
	let mut reader = Reader::new("Claude Code", events, Some("opus".to_string()));
	reader.learn_models(&json!({ "models": [
		{ "value": "default", "resolvedModel": "claude-sonnet-5-6", "supportedEffortLevels": ["low", "high"] },
		{ "value": "opus", "resolvedModel": "claude-opus-5-6", "supportedEffortLevels": ["low", "max"] },
		{ "value": "haiku", "resolvedModel": "claude-haiku-5" },
	] }));
	assert_eq!(told(&mut receiver), ["model claude-opus-5-6"]);
	assert!(reader.check_model("haiku").is_ok());
	assert!(reader.check_model("claude-haiku-5").is_ok());
	assert_eq!(
		reader.check_model("gpt-6").unwrap_err(),
		"Claude Code has no model 'gpt-6'"
	);
	assert!(reader.check_effort("max").is_ok());
	assert_eq!(
		reader.check_effort("high").unwrap_err(),
		"This model has no effort 'high'. It offers: low, max"
	);
}

#[test]
fn a_prompt_answered_in_the_programs_own_turn_still_ends() {
	let (events, mut receiver) = event_channel();
	let mut reader = Reader::new("Claude Code", events, None);
	reader.own_turn = true;
	reader.prompt = Some("p1".to_string());
	let own_end = json!({ "type": "result", "origin": { "kind": "task-notification" }, "result": "" });
	assert!(reader.read(&own_end).is_ok());
	let ours = json!({ "type": "command_lifecycle", "command_uuid": "p1", "state": "completed" });
	assert!(reader.read(&ours).is_ok());
	assert_eq!(told(&mut receiver), ["ended its own Done 0", "ended ours Done 0"]);
}

#[test]
#[serial_test::serial]
fn the_start_gives_full_access_our_tools_and_our_instructions() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	let launch = Launch {
		cwd: "/work".into(),
		instructions: "be kind".to_string(),
		tools: crate::engine::tools::PipeCommand {
			command: "/bin/octomind".to_string(),
			args: vec!["engine-tools".to_string()],
			env: vec![("TOKEN".to_string(), "t".to_string())],
		},
		conversation_id: Some("c1".to_string()),
		model: Some("opus".to_string()),
		effort: None,
	};
	let mut command = Command::new("claude");
	let files = prepare(&mut command, &launch).unwrap();
	let args: Vec<&str> = command.as_std().get_args().map(|arg| arg.to_str().unwrap()).collect();
	let after = |flag: &str| {
		let at = args
			.iter()
			.position(|arg| *arg == flag)
			.unwrap_or_else(|| panic!("no {flag} in {args:?}"));
		args[at + 1]
	};
	assert_eq!(after("--permission-mode"), "bypassPermissions");
	assert_eq!(after("--resume"), "c1");
	assert_eq!(after("--model"), "opus");
	assert!(!args.contains(&"--effort"));
	assert!(!args.contains(&"--session-id"));
	// Instructions and token are in files, not among the arguments.
	assert_eq!(files.len(), 2);
	assert_eq!(
		std::fs::read_to_string(after("--append-system-prompt-file")).unwrap(),
		"be kind"
	);
	let servers: Value = serde_json::from_str(&std::fs::read_to_string(after("--mcp-config")).unwrap()).unwrap();
	assert_eq!(servers["mcpServers"]["octo"]["env"]["TOKEN"], "t");
}

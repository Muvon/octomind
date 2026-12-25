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

use super::codex::Codex;
use super::opencode::OpenCode;
use super::*;
use crate::engine::tests::{event_channel, told, transcript};

/// Feed a recorded conversation to the turns of one program, the way the connection
/// does: updates, and the answers to our prompts.
fn replay(dialect: &'static dyn Dialect, name: &str) -> Vec<String> {
	let (events, mut receiver) = event_channel();
	let mut turns = Turns::new(dialect, events.clone());
	turns.session = Some("s1".to_string());
	let mut prompt = Value::Null;
	for (sent, message) in transcript(name) {
		if sent {
			if message["method"] == "session/prompt" {
				prompt = message["id"].clone();
				turns.open_prompt();
			}
		} else if message["method"] == "session/update" {
			let notification: SessionNotification = serde_json::from_value(message["params"].clone()).unwrap();
			turns.update(notification.update);
		} else if message["method"] == "elicitation/create" {
			let request: CreateElicitationRequest = serde_json::from_value(message["params"].clone()).unwrap();
			assert!(ask_form(&request, &events).is_some());
		} else if message["result"]["configOptions"].is_array() {
			turns.learn_options(serde_json::from_value(message["result"]["configOptions"].clone()).unwrap());
		} else if !prompt.is_null() && message["id"] == prompt {
			turns.answered(match message.get("error") {
				Some(error) => Err(serde_json::from_value(error.clone()).unwrap()),
				None => Ok(message["result"].clone()),
			});
		}
	}
	told(&mut receiver)
}

/// The lines about steps, without the ones in between that only repeat.
fn steps(told: &[String]) -> Vec<&str> {
	let mut steps: Vec<&str> = told
		.iter()
		.map(String::as_str)
		.filter(|line| {
			["Running ", "Done ", "Failed "]
				.iter()
				.any(|status| line.starts_with(status))
		})
		.collect();
	steps.dedup();
	steps
}

const PROGRAMS: &[(&str, &dyn Dialect)] = &[
	("codex", &Codex),
	("opencode", &OpenCode),
	#[cfg(unix)]
	("pi", &super::pi::Pi),
];

#[test]
fn a_command_is_a_step_with_command_and_output() {
	for (program, dialect) in PROGRAMS {
		let told = replay(*dialect, &format!("{program}-shell"));
		let steps = steps(&told);
		let first = steps.first().unwrap();
		assert!(
			first.contains("\"command\":\"echo out-line; echo err-line >&2; pwd\""),
			"{program}: {told:?}"
		);
		let last = steps.last().unwrap();
		assert!(last.starts_with("Done "), "{program}: {told:?}");
		assert!(
			last.contains("out-line") && last.contains("err-line"),
			"{program}: {told:?}"
		);
		assert!(told.contains(&"on record".to_string()), "{program}: {told:?}");
		assert!(
			told.last().unwrap().starts_with("ended ours Done"),
			"{program}: {told:?}"
		);
	}
}

#[test]
fn a_command_that_fails_is_a_failed_step_with_its_code() {
	for (program, dialect) in PROGRAMS {
		let told = replay(*dialect, &format!("{program}-fail"));
		let steps = steps(&told);
		let last = steps.last().unwrap();
		assert!(last.starts_with("Failed "), "{program}: {told:?}");
		assert!(last.contains("boom") && last.contains("code 3"), "{program}: {told:?}");
		assert!(
			told.last().unwrap().starts_with("ended ours Done"),
			"{program}: {told:?}"
		);
	}
}

#[test]
fn an_edit_names_its_file() {
	for (program, dialect) in PROGRAMS {
		let told = replay(*dialect, &format!("{program}-edit"));
		let steps = steps(&told);
		assert!(!steps.is_empty(), "{program}");
		assert!(
			steps.iter().all(|step| step.contains("notes.txt")),
			"{program}: {steps:?}"
		);
		assert!(
			steps.iter().any(|step| step.starts_with("Done edit ")),
			"{program}: {steps:?}"
		);
		let read = steps
			.iter()
			.find(|step| step.starts_with("Done view ") || step.starts_with("Done read "))
			.unwrap_or_else(|| panic!("{program}: {steps:?}"));
		assert!(read.contains("one\\ntwo\\nthree"), "{program}: {read}");
	}
}

#[test]
fn a_tool_of_an_mcp_server_has_its_own_name() {
	for (program, dialect) in PROGRAMS {
		let told = replay(*dialect, &format!("{program}-mcp"));
		let steps = steps(&told);
		let last = steps.last().unwrap();
		// OpenCode joins server and tool with one line, so only our own server is known.
		let name = if *program == "opencode" {
			"spike_spike_echo"
		} else {
			"spike/spike_echo"
		};
		assert_eq!(
			*last,
			format!("Done {name} {{\"text\":\"hello mcp\"}} -> \"echo: hello mcp\""),
			"{program}: {told:?}"
		);
	}
}

#[test]
fn a_used_up_account_is_a_limit() {
	for (program, dialect) in PROGRAMS {
		let told = replay(*dialect, &format!("{program}-quota"));
		let last = told.last().unwrap();
		assert!(last.starts_with("ended ours Failed"), "{program}: {told:?}");
		assert!(last.contains("Limit"), "{program}: {last}");
		assert!(last.to_lowercase().contains("quota"), "{program}: {last}");
		assert!(!last.contains("Internal error"), "{program}: {last}");
		// Codex sends the same words as a message too.
		assert!(
			!told[..told.len() - 1].iter().any(|line| line.contains("uota")),
			"{program}: {told:?}"
		);
	}
}

#[test]
fn a_refused_key_asks_for_a_sign_in() {
	let told = replay(&OpenCode, "opencode-auth");
	assert!(told.last().unwrap().contains("SignIn"), "{told:?}");
	let refused = Error::new(AUTH_REQUIRED, "Authentication required");
	assert_eq!(failure(&Codex, &refused, false).kind, FailureKind::SignIn);
}

#[test]
#[serial_test::serial]
fn codex_forgets_only_a_key_that_came_from_us() {
	const KEYS: [&str; 2] = ["CODEX_API_KEY", "OPENAI_API_KEY"];
	let _env = crate::session::chat::test_support::EnvGuard::new(&KEYS);
	let _data = crate::directories::test_support::SharedDataDir::new();
	for key in KEYS {
		std::env::remove_var(key);
	}
	let launch = Launch {
		cwd: "/work".into(),
		instructions: String::new(),
		tools: crate::engine::tools::Endpoint {
			command: String::new(),
			args: Vec::new(),
			env: Vec::new(),
		},
		conversation: None,
		model: None,
		effort: None,
	};
	assert!(matches!(Codex.sign_in(), SignIn::Stored));

	std::env::set_var("OPENAI_API_KEY", "dummy");
	Codex.prepare(&mut Command::new("codex-acp"), &launch).unwrap();
	assert!(matches!(Codex.sign_in(), SignIn::WithKey("api-key")));

	std::env::remove_var("OPENAI_API_KEY");
	let SignIn::WithoutKey { mark, .. } = Codex.sign_in() else {
		panic!("the key is gone, but Codex still has it");
	};
	std::fs::remove_file(mark).unwrap();
	assert!(matches!(Codex.sign_in(), SignIn::Stored));
}

#[test]
fn a_lost_conversation_is_told_apart() {
	let error = |code: i32, message: &str, data: Value| {
		serde_json::from_value::<Error>(json!({ "code": code, "message": message, "data": data })).unwrap()
	};
	let codex = error(-32002, "Session not found: x", Value::Null);
	assert_eq!(failure(&Codex, &codex, true).kind, FailureKind::SessionLost);
	let opencode = error(
		-32603,
		"Internal error: OpenCode service failure",
		json!({ "service": "session" }),
	);
	assert_eq!(failure(&OpenCode, &opencode, true).kind, FailureKind::SessionLost);
	assert_eq!(failure(&OpenCode, &opencode, false).kind, FailureKind::Failed);
	#[cfg(unix)]
	{
		let pi = error(-32602, "Invalid params", json!("Unknown sessionId: x"));
		let failure = failure(&super::pi::Pi, &pi, true);
		assert_eq!(failure.kind, FailureKind::SessionLost);
		assert_eq!(failure.words, "Invalid params: Unknown sessionId: x");
	}
}

#[test]
fn a_stopped_turn_is_no_failure_and_the_next_one_works() {
	let told = replay(&Codex, "codex-interrupt");
	let stopped = told
		.iter()
		.position(|line| line.starts_with("ended ours Stopped"))
		.unwrap();
	assert!(
		steps(&told[..stopped]).last().unwrap().starts_with("Failed shell"),
		"{told:?}"
	);
	assert_eq!(told[stopped + 1..].first().unwrap(), "Hello from the mock model.");
}

#[test]
fn a_command_opencode_stopped_did_not_succeed() {
	let told = replay(&OpenCode, "opencode-interrupt");
	assert!(steps(&told).last().unwrap().starts_with("Failed bash"), "{told:?}");
}

#[test]
fn a_command_that_outlives_its_turn_is_background_work() {
	let told = replay(&Codex, "codex-bg");
	let ended = told.iter().position(|line| line.starts_with("ended ours")).unwrap();
	assert_eq!(told[ended - 1], "background true false", "{told:?}");
	// Its end belongs to no turn, so it is no step any more.
	assert_eq!(told[ended + 1..], ["background false false"], "{told:?}");
}

#[test]
fn a_subagent_is_an_agent_step_and_its_late_end_is_left_out() {
	let told = replay(&Codex, "codex-agent");
	assert_eq!(
		*steps(&told).last().unwrap(),
		"Done agent {\"description\":\"Start subagent helper\"} -> \"\"",
		"{told:?}"
	);
	assert!(!told.iter().any(|line| line.contains("Complete subagent")), "{told:?}");
}

#[test]
fn a_question_is_asked_as_the_program_wrote_it() {
	let told = replay(&Codex, "codex-ask");
	assert!(told.contains(&"asks \"Which colour?\"".to_string()), "{told:?}");
}

#[test]
fn a_turn_without_a_prompt_is_the_programs_own() {
	let (events, mut receiver) = event_channel();
	let mut turns = Turns::new(&Codex, events);
	let status = |status: &str| -> SessionUpdate {
		serde_json::from_value(json!({
			"sessionUpdate": "session_info_update",
			"_meta": { "codex": { "threadStatus": { "type": status } } },
		}))
		.unwrap()
	};
	turns.update(status("active"));
	turns.update(
		serde_json::from_value(json!({
			"sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": { "type": "text", "text": "Blue then." }
		}))
		.unwrap(),
	);
	turns.update(status("idle"));
	assert_eq!(
		told(&mut receiver),
		[
			"started: ",
			"Blue then.",
			"background false false",
			"ended its own Done 0"
		]
	);
}

#[test]
fn thought_is_not_counted_twice() {
	let (events, _receiver) = event_channel();
	let usage = json!({ "inputTokens": 10, "cachedReadTokens": 5, "outputTokens": 42, "thoughtTokens": 7 });
	assert_eq!(Turns::new(&Codex, events.clone()).tokens(&usage).output, 35);
	assert_eq!(Turns::new(&OpenCode, events.clone()).tokens(&usage).output, 42);
	// Pi reports none, and a turn stopped early has `null`.
	assert_eq!(Turns::new(&Codex, events).tokens(&Value::Null), Tokens::default());
}

#[test]
fn only_offered_settings_are_taken() {
	let (events, mut receiver) = event_channel();
	let mut turns = Turns::new(&Codex, events);
	turns.learn_options(
		serde_json::from_value(json!([
			{ "id": "model", "name": "Model", "type": "select", "currentValue": "a",
			  "options": [{ "value": "a", "name": "A" }, { "value": "b", "name": "B" }] },
			{ "id": "reasoning_effort", "name": "Effort", "type": "select", "currentValue": "low",
			  "options": [{ "value": "low", "name": "Low" }] },
		]))
		.unwrap(),
	);
	assert_eq!(told(&mut receiver), ["model a"]);
	assert!(turns.check_option(MODEL_OPTION, "b").is_ok());
	assert_eq!(turns.check_option(MODEL_OPTION, "c").unwrap_err(), "has no model 'c'");
	assert_eq!(
		turns.check_option("reasoning_effort", "max").unwrap_err(),
		"has no effort 'max' for this model. It offers: low"
	);

	// The next model has no efforts, so the setting is gone from the list.
	turns.learn_options(
		serde_json::from_value(json!([
			{ "id": "model", "name": "Model", "type": "select", "currentValue": "b",
			  "options": [{ "value": "a", "name": "A" }, { "value": "b", "name": "B" }] },
		]))
		.unwrap(),
	);
	assert_eq!(told(&mut receiver), ["model b"]);
	assert_eq!(
		turns.check_option("reasoning_effort", "low").unwrap_err(),
		"offers no choice of effort for this model"
	);
}

#[test]
fn a_permission_answer_names_the_option() {
	let accept = ElicitResult::new(Decision::Accept).with_content(json!({ "permission": "allow_once" }));
	assert_eq!(
		serde_json::to_value(permission_outcome(accept)).unwrap(),
		json!({ "outcome": "selected", "optionId": "allow_once" })
	);
	assert_eq!(
		serde_json::to_value(permission_outcome(ElicitResult::new(Decision::Decline))).unwrap(),
		json!({ "outcome": "cancelled" })
	);
}

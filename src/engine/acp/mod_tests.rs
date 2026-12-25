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

use super::antigravity::Antigravity;
use super::codex::Codex;
use super::opencode::OpenCode;
use super::*;
use crate::engine::tests::{event_channel, told, transcript};

/// Feed a recorded conversation to the turns of one program, the way the connection
/// does: updates, and the answers to our prompts. The recordings are silent before each
/// prompt and at the end.
fn replay(dialect: &'static dyn Dialect, name: &str) -> Vec<String> {
	let (events, mut receiver) = event_channel();
	let mut state = ConversationState::new(dialect, events.clone());
	state.session = Some("s1".to_string());
	let mut prompt = Value::Null;
	let silence = |state: &mut ConversationState| {
		if let Some((_, heard)) = state.awaited_silence() {
			state.silent_since(heard);
		}
	};
	for (sent, message) in transcript(name) {
		if sent {
			if message["method"] == "session/prompt" {
				prompt = message["id"].clone();
				silence(&mut state);
				state.open_prompt();
			}
		} else if message["method"] == "session/update" {
			let notification: SessionNotification = serde_json::from_value(message["params"].clone()).unwrap();
			state.update(notification.update);
		} else if message["method"] == "elicitation/create" {
			let request: CreateElicitationRequest = serde_json::from_value(message["params"].clone()).unwrap();
			assert!(ask_form(&request, &events).is_some());
		} else if message["result"]["configOptions"].is_array() {
			state.learn_options(serde_json::from_value(message["result"]["configOptions"].clone()).unwrap());
		} else if !prompt.is_null() && message["id"] == prompt {
			state.answered(match message.get("error") {
				Some(error) => Err(serde_json::from_value(error.clone()).unwrap()),
				None => Ok(message["result"].clone()),
			});
		}
	}
	silence(&mut state);
	told(&mut receiver)
}

fn new_conversation(instructions: &str) -> Launch {
	Launch {
		cwd: "/work".into(),
		instructions: instructions.to_string(),
		tools: crate::engine::tools::PipeCommand {
			command: String::new(),
			args: Vec::new(),
			env: Vec::new(),
		},
		conversation_id: None,
		model: None,
		effort: None,
	}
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
	("antigravity", &Antigravity),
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
	for (program, dialect) in [("opencode", &OpenCode as &dyn Dialect), ("antigravity", &Antigravity)] {
		let told = replay(dialect, &format!("{program}-auth"));
		assert!(told.last().unwrap().contains("SignIn"), "{program}: {told:?}");
	}
	let refused = Error::new(AUTH_REQUIRED, "Authentication required");
	assert_eq!(failure(&Codex, &refused, false).kind, FailureKind::SignIn);
}

#[test]
fn a_failure_told_as_an_answer_is_one() {
	let told = replay(&Antigravity, "antigravity-lateauth");
	assert!(told.contains(&"First a command.".to_string()), "{told:?}");
	assert!(
		!told.iter().any(|line| line.contains("agent executor error")),
		"{told:?}"
	);
	// What the turn used before it failed still counts.
	assert_eq!(
		*told.last().unwrap(),
		"ended ours Failed(Failure { kind: SignIn, words: \"API key not valid. Please pass a valid API key.\" }) 35"
	);

	let failure = |text: &str| Antigravity.failure_in_text(text).unwrap();
	let overloaded = failure(
		"\n⚠ agent executor error: generating and executing: Error 503, Message: The model is overloaded., Status: UNAVAILABLE, Details: []\n",
	);
	assert_eq!(overloaded.kind, FailureKind::Failed);
	assert_eq!(overloaded.words, "The model is overloaded.");
	assert_eq!(failure("\n⚠ agent executor error: no reason\n").words, "no reason");
	assert!(Antigravity
		.failure_in_text("It said: ⚠ agent executor error: x")
		.is_none());
}

#[test]
fn the_words_of_a_failure_are_text_when_the_model_goes_on_or_is_stopped() {
	let words = "⚠ agent executor error: x";
	let chunk = |id: &str, text: &str| -> SessionUpdate {
		serde_json::from_value(json!({
			"sessionUpdate": "agent_message_chunk", "messageId": id, "content": { "type": "text", "text": text }
		}))
		.unwrap()
	};
	let (events, mut receiver) = event_channel();
	let mut state = ConversationState::new(&Antigravity, events);
	state.open_prompt();
	state.update(chunk("step-1", words));
	state.update(chunk("step-2", "That is how it looks."));
	state.answered(Ok(json!({ "stopReason": "end_turn" })));
	assert_eq!(
		told(&mut receiver),
		[
			words,
			"That is how it looks.",
			"background false false",
			"ended ours Done 0"
		]
	);

	state.open_prompt();
	state.update(chunk("step-3", words));
	state.answered(Ok(json!({ "stopReason": "cancelled" })));
	assert_eq!(
		told(&mut receiver),
		[words, "background false false", "ended ours Stopped 0"]
	);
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
	let launch = new_conversation("");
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
#[serial_test::serial]
fn opencode_starts_without_npms_security_check() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	let mut command = Command::new("opencode");
	let _instructions = OpenCode.prepare(&mut command, &new_conversation("Be kind.")).unwrap();
	assert!(command
		.as_std()
		.get_envs()
		.any(|(name, value)| name == "npm_config_audit" && value == Some("false".as_ref())));
}

#[test]
#[cfg(unix)]
fn what_pi_says_about_itself_is_not_shown() {
	let greeting = "pi v1.11.0\n\nContext\n/work/AGENTS.md\n";
	let chunk = |text: &str| -> SessionUpdate {
		serde_json::from_value(json!({
			"sessionUpdate": "agent_message_chunk", "content": { "type": "text", "text": text }
		}))
		.unwrap()
	};
	let startup_text = |meta: Value| super::pi::Pi.startup_text(&serde_json::from_value(meta).unwrap());
	assert_eq!(startup_text(json!({ "piAcp": { "startupInfo": null } })), None);
	assert_eq!(startup_text(json!({})), None);

	let (events, mut receiver) = event_channel();
	let mut state = ConversationState::new(&super::pi::Pi, events);
	state.startup_text = startup_text(json!({ "piAcp": { "startupInfo": greeting } }));
	state.open_prompt();
	state.update(chunk(greeting));
	state.update(chunk("Hello."));
	// Asked to repeat it, the model may.
	state.update(chunk(greeting));
	assert_eq!(told(&mut receiver), [format!("Hello.{greeting}")]);
}

#[test]
fn a_lost_conversation_is_told_apart() {
	let error = |code: i32, message: &str, data: Value| {
		serde_json::from_value::<Error>(json!({ "code": code, "message": message, "data": data })).unwrap()
	};
	let codex = error(-32002, "Session not found: x", Value::Null);
	assert_eq!(failure(&Codex, &codex, true).kind, FailureKind::SessionLost);
	assert_eq!(failure(&Antigravity, &codex, false).kind, FailureKind::SessionLost);
	// The same code as for any other error.
	let antigravity = error(
		-32603,
		"Failed to read session x; retry, or load it with session/load",
		Value::Null,
	);
	assert_eq!(failure(&Antigravity, &antigravity, true).kind, FailureKind::SessionLost);
	let other = error(-32603, "Internal error", Value::Null);
	assert_eq!(failure(&Antigravity, &other, true).kind, FailureKind::Failed);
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
	for (program, dialect) in [("codex", &Codex as &dyn Dialect), ("antigravity", &Antigravity)] {
		let told = replay(dialect, &format!("{program}-interrupt"));
		let stopped = told
			.iter()
			.position(|line| line.starts_with("ended ours Stopped"))
			.unwrap();
		assert!(
			steps(&told[..stopped]).last().unwrap().starts_with("Failed shell"),
			"{program}: {told:?}"
		);
		assert_eq!(told[stopped + 1..].first().unwrap(), "Hello from the mock model.");
	}
}

#[test]
fn a_command_opencode_stopped_did_not_succeed() {
	let told = replay(&OpenCode, "opencode-interrupt");
	let steps = steps(&told);
	let last = steps.last().unwrap();
	assert!(last.starts_with("Failed bash"), "{told:?}");
	assert!(last.contains("User aborted the command"), "{told:?}");
	assert!(!last.contains("Exit code"), "OpenCode gives none: {told:?}");
}

#[test]
fn a_command_that_outlives_its_turn_is_background_work() {
	let told = replay(&Codex, "codex-bg");
	let ended = told.iter().position(|line| line.starts_with("ended ours")).unwrap();
	assert!(told[ended - 2].starts_with("OutlivesTurn shell"), "{told:?}");
	assert_eq!(told[ended - 1], "background true false", "{told:?}");
	// Its end belongs to no turn, so it is no step any more.
	assert_eq!(told[ended + 1..], ["background false false"], "{told:?}");
}

#[test]
fn what_follows_a_server_that_ended_is_a_turn_of_its_own() {
	let told = replay(&Antigravity, "antigravity-daemon");
	let ended = told.iter().position(|line| line.starts_with("ended ours")).unwrap();
	assert!(told[ended - 2].starts_with("OutlivesTurn shell"), "{told:?}");
	assert_eq!(told[ended - 1], "background true false", "{told:?}");
	assert_eq!(
		told[ended + 1..],
		[
			"background false false",
			"started: ",
			"\n\nThe server runs.",
			"background false false",
			"ended its own Done 0",
			"Hello from the mock model.",
			"background false false",
			"ended ours Done 35"
		],
		"{told:?}"
	);
}

#[test]
fn a_turn_nobody_marks_ends_with_a_silence_without_open_steps() {
	let (events, mut receiver) = event_channel();
	let mut state = ConversationState::new(&Antigravity, events);
	let command = |update: &str, id: &str, status: &str, daemon: bool| -> SessionUpdate {
		serde_json::from_value(json!({
			"sessionUpdate": update, "toolCallId": id, "name": "run_command", "title": "make", "status": status,
			"rawInput": { "CommandLine": "make", "IsDaemon": daemon },
		}))
		.unwrap()
	};
	let mut silence = |state: &mut ConversationState| {
		let (_, heard) = state.awaited_silence().unwrap();
		state.silent_since(heard);
		told(&mut receiver).last().unwrap().clone()
	};
	state.update(command("tool_call", "c1", "in_progress", false));
	let (_, early) = state.awaited_silence().unwrap();
	assert!(silence(&mut state).starts_with("Running shell"));
	state.update(command("tool_call_update", "c1", "completed", false));
	state.update(command("tool_call", "c2", "in_progress", true));
	// Something came since.
	state.silent_since(early);
	assert!(state.own_turn);
	// A server may run for good, so nothing waits for it.
	assert_eq!(silence(&mut state), "ended its own Done 0");
	assert!(state.awaited_silence().is_none());
}

#[test]
fn antigravity_names_our_tools_in_two_ways() {
	let step = |name: &str, input: Value| {
		let (events, mut receiver) = event_channel();
		let mut state = ConversationState::new(&Antigravity, events);
		state.open_prompt();
		state.update(
			serde_json::from_value(json!({
				"sessionUpdate": "tool_call", "toolCallId": "c1", "name": name, "title": "Run it",
				"status": "in_progress", "rawInput": input,
			}))
			.unwrap(),
		);
		told(&mut receiver).pop().unwrap()
	};
	assert_eq!(
		step(
			"mcp_octo_generate_media",
			json!({ "prompt": "a cat", "toolSummary": "Drawing" })
		),
		"Running octo/generate_media {\"prompt\":\"a cat\"} -> \"\""
	);
	assert_eq!(
		step(
			"call_mcp_tool",
			json!({ "ServerName": "octo", "ToolName": "generate_media", "Arguments": { "prompt": "a cat" } })
		),
		"Running octo/generate_media {\"prompt\":\"a cat\"} -> \"\""
	);
	assert_eq!(step("mcp_other_ls", json!({})), "Running mcp_other_ls {} -> \"\"");
}

#[test]
fn antigravity_gets_full_access_our_tools_and_our_instructions() {
	let launch = new_conversation("Be kind.");
	let mut command = Command::new("agy");
	Antigravity.prepare(&mut command, &launch).unwrap();
	assert!(command
		.as_std()
		.get_args()
		.any(|arg| arg == "--dangerously-skip-permissions"));
	assert_eq!(
		Value::Object(Antigravity.session_meta(&launch).unwrap()),
		json!({ "antigravity": { "systemPrompt": { "append": "Be kind." }, "eagerMcpServers": ["octo"] } })
	);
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
fn antigravitys_subagent_and_step_list_have_the_names_clients_know() {
	let told = replay(&Antigravity, "antigravity-agent");
	assert!(
		steps(&told)
			.last()
			.unwrap()
			.starts_with("Done agent {\"description\":\"Test Helper\""),
		"{told:?}"
	);
	let told = replay(&Antigravity, "antigravity-todo");
	assert!(
		steps(&told).last().unwrap().starts_with("Done update_plan "),
		"{told:?}"
	);
}

#[test]
fn a_question_is_asked_as_the_program_wrote_it() {
	let told = replay(&Codex, "codex-ask");
	assert!(told.contains(&"asks \"Which colour?\"".to_string()), "{told:?}");
	let told = replay(&Antigravity, "antigravity-ask");
	assert!(
		told.contains(&"asks \"The agent has a question.\"".to_string()),
		"{told:?}"
	);
}

#[test]
fn a_turn_without_a_prompt_is_the_programs_own() {
	let (events, mut receiver) = event_channel();
	let mut state = ConversationState::new(&Codex, events);
	let status = |status: &str| -> SessionUpdate {
		serde_json::from_value(json!({
			"sessionUpdate": "session_info_update",
			"_meta": { "codex": { "threadStatus": { "type": status } } },
		}))
		.unwrap()
	};
	state.update(status("active"));
	state.update(
		serde_json::from_value(json!({
			"sessionUpdate": "agent_message_chunk", "messageId": "m1", "content": { "type": "text", "text": "Blue then." }
		}))
		.unwrap(),
	);
	state.update(status("idle"));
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
fn what_comes_outside_of_a_turn_opens_none() {
	let chunk = |kind: &str| -> SessionUpdate {
		serde_json::from_value(json!({
			"sessionUpdate": kind, "messageId": "m1", "content": { "type": "text", "text": "Late." }
		}))
		.unwrap()
	};
	// These have no way to say that such a turn is over.
	for dialect in [&OpenCode as &dyn Dialect, &Codex] {
		let (events, mut receiver) = event_channel();
		let mut state = ConversationState::new(dialect, events);
		state.update(chunk("agent_message_chunk"));
		state.update(chunk("agent_thought_chunk"));
		assert!(told(&mut receiver).is_empty());
	}
}

#[test]
fn an_mcp_call_that_was_never_closed_is_no_background_work() {
	let (events, mut receiver) = event_channel();
	let mut state = ConversationState::new(&OpenCode, events);
	state.open_prompt();
	state.update(
		serde_json::from_value(json!({
			"sessionUpdate": "tool_call", "toolCallId": "c1", "title": "octo_account", "status": "in_progress"
		}))
		.unwrap(),
	);
	state.answered(Ok(json!({ "stopReason": "end_turn" })));
	assert!(state.calls.is_empty());
	assert_eq!(
		told(&mut receiver)[1..],
		["background false false", "ended ours Done 0"]
	);
}

#[test]
fn thought_is_not_counted_twice() {
	let (events, _receiver) = event_channel();
	let usage = json!({ "inputTokens": 10, "cachedReadTokens": 5, "outputTokens": 42, "thoughtTokens": 7 });
	assert_eq!(ConversationState::new(&Codex, events.clone()).tokens(&usage).output, 35);
	assert_eq!(
		ConversationState::new(&OpenCode, events.clone()).tokens(&usage).output,
		42
	);
	// Pi reports none, and a turn stopped early has `null`.
	assert_eq!(
		ConversationState::new(&Codex, events).tokens(&Value::Null),
		Tokens::default()
	);
}

#[test]
fn only_offered_settings_are_taken() {
	let (events, mut receiver) = event_channel();
	let mut state = ConversationState::new(&Codex, events);
	state.learn_options(
		serde_json::from_value(json!([
			{ "id": "model", "name": "Model", "type": "select", "currentValue": "a",
			  "options": [{ "value": "a", "name": "A" }, { "value": "b", "name": "B" }] },
			{ "id": "reasoning_effort", "name": "Effort", "type": "select", "currentValue": "low",
			  "options": [{ "value": "low", "name": "Low" }] },
		]))
		.unwrap(),
	);
	assert_eq!(told(&mut receiver), ["model a"]);
	assert!(state.check_option(MODEL_OPTION, "b").is_ok());
	assert_eq!(state.check_option(MODEL_OPTION, "c").unwrap_err(), "has no model 'c'");
	assert_eq!(
		state.check_option("reasoning_effort", "max").unwrap_err(),
		"has no effort 'max' for this model. It offers: low"
	);

	// The next model has no efforts, so the setting is gone from the list.
	state.learn_options(
		serde_json::from_value(json!([
			{ "id": "model", "name": "Model", "type": "select", "currentValue": "b",
			  "options": [{ "value": "a", "name": "A" }, { "value": "b", "name": "B" }] },
		]))
		.unwrap(),
	);
	assert_eq!(told(&mut receiver), ["model b"]);
	assert_eq!(
		state.check_option("reasoning_effort", "low").unwrap_err(),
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

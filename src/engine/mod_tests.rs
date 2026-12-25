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

/// A recorded conversation: `true` for what we sent, `false` for what came back.
pub(super) fn transcript(name: &str) -> Vec<(bool, Value)> {
	let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
		.join("tests/fixtures/engines")
		.join(format!("{name}.jsonl"));
	std::fs::read_to_string(&path)
		.unwrap_or_else(|error| panic!("{}: {error}", path.display()))
		.lines()
		.map(|line| {
			let (direction, message) = line.split_once(' ').expect("a direction and a message");
			(direction == ">", serde_json::from_str(message).expect("a JSON message"))
		})
		.collect()
}

pub(super) fn event_channel() -> (EventSender, mpsc::UnboundedReceiver<Event>) {
	let (sender, receiver) = mpsc::unbounded_channel();
	let arrived = Arc::default();
	(EventSender { sender, arrived }, receiver)
}

/// The events so far, one short line each. Text and thoughts that follow each other
/// become one line.
pub(super) fn told(events: &mut mpsc::UnboundedReceiver<Event>) -> Vec<String> {
	let mut lines: Vec<String> = Vec::new();
	let mut last = String::new();
	while let Ok(event) = events.try_recv() {
		let (source, line) = match event {
			Event::Conversation(_) => (String::new(), "on record".to_string()),
			Event::Model(model) => (String::new(), format!("model {model}")),
			Event::TurnStarted { reason } => (String::new(), format!("started: {reason}")),
			Event::Text { message, delta } => (format!("text {message}"), delta),
			Event::Thought(delta) => ("thought".to_string(), delta),
			Event::Step(step) => (
				String::new(),
				format!(
					"{:?} {}{} {} -> {:?}",
					step.status,
					step.server.map(|server| format!("{server}/")).unwrap_or_default(),
					step.name,
					step.params,
					step.output
				),
			),
			Event::Question(question) => {
				let form = serde_json::to_value(&question.form).unwrap();
				(String::new(), format!("asks {}", form["message"]))
			}
			Event::Background(background) => (
				String::new(),
				format!("background {} {}", background.running, background.will_start_turn),
			),
			Event::TurnEnded {
				prompted,
				outcome,
				tokens,
			} => {
				let whose = if prompted { "ours" } else { "its own" };
				(String::new(), format!("ended {whose} {outcome:?} {}", tokens.output))
			}
			Event::Closed(failure) => (String::new(), format!("closed {failure:?}")),
		};
		if !source.is_empty() && source == last {
			lines.last_mut().expect("a line before").push_str(&line);
		} else {
			lines.push(line);
		}
		last = source;
	}
	lines
}

#[test]
fn every_engine_has_its_capability_name_and_octomind_is_none() {
	let ids: Vec<&str> = ENGINES.iter().map(|engine| engine.id).collect();
	#[cfg(unix)]
	assert_eq!(ids, ["claude", "codex", "antigravity", "opencode", "pi"]);
	#[cfg(not(unix))]
	assert_eq!(ids, ["claude", "codex", "antigravity", "opencode"]);
	assert!(Engine::by_id(OCTOMIND).is_none());
	assert!(Engine::by_id("gemini").is_none());
	assert_eq!(Engine::by_id("codex").unwrap().name, "Codex");
}

#[test]
fn failure_codes_are_the_ones_clients_know() {
	let codes = [
		FailureKind::Unavailable,
		FailureKind::SignIn,
		FailureKind::Limit,
		FailureKind::SessionLost,
		FailureKind::Failed,
	]
	.map(FailureKind::code);
	assert_eq!(
		codes,
		[
			"engine_unavailable",
			"engine_sign_in",
			"engine_limit",
			"engine_session_lost",
			"engine_failed"
		]
	);
}

#[test]
fn mcp_tool_names_split_at_the_server() {
	assert_eq!(
		split_mcp_name("mcp__octo__generate_media"),
		Some(("octo", "generate_media"))
	);
	assert_eq!(split_mcp_name("mcp__octo__a__b"), Some(("octo", "a__b")));
	assert_eq!(split_mcp_name("Bash"), None);
}

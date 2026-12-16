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

fn sample_config() -> LayerConfig {
	LayerConfig {
		name: "task_refiner".to_string(),
		description: "Refines the user task".to_string(),
		command: "octomind --role developer:refiner".to_string(),
		workdir: ".".to_string(),
		input_mode: InputMode::Last,
		output_mode: OutputMode::Append,
		output_role: OutputRole::Assistant,
	}
}

#[test]
fn input_mode_as_str_returns_variant_names() {
	assert_eq!(InputMode::Last.as_str(), "last");
	assert_eq!(InputMode::All.as_str(), "all");
	assert_eq!(InputMode::Summary.as_str(), "summary");
}

#[test]
fn input_mode_from_str_parses_all_variants() {
	assert_eq!("last".parse::<InputMode>().unwrap(), InputMode::Last);
	assert_eq!("all".parse::<InputMode>().unwrap(), InputMode::All);
	assert_eq!("summary".parse::<InputMode>().unwrap(), InputMode::Summary);
	// Parsing is case-insensitive
	assert_eq!("LAST".parse::<InputMode>().unwrap(), InputMode::Last);
}

#[test]
fn input_mode_from_str_rejects_unknown() {
	let err = "everything".parse::<InputMode>().expect_err("must reject");
	assert!(err.contains("Unknown input mode"), "unexpected error: {err}");
}

#[test]
fn output_mode_as_str_returns_variant_names() {
	assert_eq!(OutputMode::None.as_str(), "none");
	assert_eq!(OutputMode::Append.as_str(), "append");
	assert_eq!(OutputMode::Replace.as_str(), "replace");
	assert_eq!(OutputMode::Last.as_str(), "last");
	assert_eq!(OutputMode::Restart.as_str(), "restart");
}

#[test]
fn output_mode_from_str_parses_all_variants() {
	assert_eq!("none".parse::<OutputMode>().unwrap(), OutputMode::None);
	assert_eq!("append".parse::<OutputMode>().unwrap(), OutputMode::Append);
	assert_eq!("replace".parse::<OutputMode>().unwrap(), OutputMode::Replace);
	assert_eq!("last".parse::<OutputMode>().unwrap(), OutputMode::Last);
	assert_eq!("restart".parse::<OutputMode>().unwrap(), OutputMode::Restart);
}

#[test]
fn output_mode_from_str_rejects_unknown() {
	let err = "overwrite".parse::<OutputMode>().expect_err("must reject");
	assert!(err.contains("Unknown output mode"), "unexpected error: {err}");
}

#[test]
fn output_role_as_str_returns_variant_names() {
	assert_eq!(OutputRole::Assistant.as_str(), "assistant");
	assert_eq!(OutputRole::User.as_str(), "user");
}

#[test]
fn output_role_from_str_parses_both_variants() {
	assert_eq!("assistant".parse::<OutputRole>().unwrap(), OutputRole::Assistant);
	assert_eq!("user".parse::<OutputRole>().unwrap(), OutputRole::User);
}

#[test]
fn output_role_from_str_rejects_unknown() {
	let err = "system".parse::<OutputRole>().expect_err("must reject");
	assert!(err.contains("Unknown output role"), "unexpected error: {err}");
}

#[test]
fn resolved_workdir_absolute_path_returned_as_is() {
	let config = LayerConfig {
		workdir: "/opt/layers".to_string(),
		..sample_config()
	};

	let resolved = config.get_resolved_workdir(std::path::Path::new("/srv/sessions"));
	assert_eq!(resolved, std::path::PathBuf::from("/opt/layers"));
}

#[test]
fn resolved_workdir_relative_path_joins_session_workdir() {
	let config = LayerConfig {
		workdir: "sub/dir".to_string(),
		..sample_config()
	};

	let resolved = config.get_resolved_workdir(std::path::Path::new("/srv/sessions"));
	assert_eq!(resolved, std::path::PathBuf::from("/srv/sessions/sub/dir"));
}

#[test]
fn layer_config_serde_json_roundtrip() {
	let config = LayerConfig {
		input_mode: InputMode::Summary,
		output_mode: OutputMode::Restart,
		output_role: OutputRole::User,
		..sample_config()
	};

	let json = serde_json::to_string(&config).expect("serialize LayerConfig");
	let back: LayerConfig = serde_json::from_str(&json).expect("deserialize LayerConfig");

	assert_eq!(back, config);
}

#[test]
fn layer_config_deserializes_string_modes_from_config() {
	// Config files carry the modes as plain strings; the custom
	// deserializers must accept exactly the as_str() spellings.
	let json = r#"{
		"name": "task_refiner",
		"description": "Refines the user task",
		"command": "octomind --role developer:refiner",
		"input_mode": "all",
		"output_mode": "replace",
		"output_role": "user"
	}"#;

	let config: LayerConfig = serde_json::from_str(json).expect("deserialize LayerConfig");
	assert_eq!(config.workdir, "."); // default_workdir
	assert_eq!(config.input_mode, InputMode::All);
	assert_eq!(config.output_mode, OutputMode::Replace);
	assert_eq!(config.output_role, OutputRole::User);
}

// ---- prepare_input: what each input mode hands to the layer ----

use crate::session::{Message, SessionInfo};

/// `prepare_input` is a provided method: it reads the config and the session and
/// never runs the layer, so this layer has no process to drive.
struct InputOnlyLayer {
	config: LayerConfig,
}

#[async_trait]
impl Layer for InputOnlyLayer {
	fn name(&self) -> &str {
		&self.config.name
	}

	fn config(&self) -> &LayerConfig {
		&self.config
	}

	async fn process(
		&self,
		_input: &str,
		_session: &Session,
		_config: &Config,
		_operation_cancelled: tokio::sync::watch::Receiver<bool>,
	) -> Result<LayerResult> {
		unreachable!("these tests only exercise prepare_input")
	}
}

fn layer_with(input_mode: InputMode) -> InputOnlyLayer {
	InputOnlyLayer {
		config: LayerConfig {
			input_mode,
			..sample_config()
		},
	}
}

fn message(role: &str, content: &str) -> Message {
	Message {
		role: role.to_string(),
		content: content.to_string(),
		timestamp: 1_700_000_000,
		..Default::default()
	}
}

fn session_with(messages: Vec<Message>) -> Session {
	Session {
		info: SessionInfo::default(),
		messages,
		session_file: None,
	}
}

#[test]
fn last_mode_without_input_returns_the_last_assistant_message() {
	let session = session_with(vec![
		message("user", "ask"),
		message("assistant", "first answer"),
		message("user", "follow-up"),
		message("assistant", "second answer"),
	]);

	assert_eq!(layer_with(InputMode::Last).prepare_input("", &session), "second answer");
}

#[test]
fn last_mode_skips_compression_summaries() {
	let mut named_summary = message("assistant", "<unit id=\"s:1\" kind=\"outcome\">folded</unit>");
	named_summary.name = Some(crate::session::chat::conversation_compression::COMPRESSION_MESSAGE_NAME.to_string());
	let tagged_summary = message(
		"assistant",
		"<conversation_summary>\nfolded facts\n</conversation_summary>",
	);
	let session = session_with(vec![
		message("user", "ask"),
		message("assistant", "real answer"),
		named_summary.clone(),
		tagged_summary.clone(),
	]);
	let layer = layer_with(InputMode::Last);

	assert_eq!(layer.prepare_input("", &session), "real answer");
	assert_eq!(
		layer.prepare_input("next", &session),
		"Previous response:\nreal answer\n\nCurrent input:\nnext"
	);

	let summary_only = session_with(vec![message("user", "ask"), named_summary, tagged_summary]);
	assert_eq!(layer.prepare_input("", &summary_only), "ask");
	assert_eq!(layer.prepare_input("next", &summary_only), "next");
}

#[test]
fn last_mode_without_input_falls_back_to_the_last_real_user_message() {
	let session = session_with(vec![
		message("user", "the real ask"),
		message("user", "<system-note>\ninjected status\n</system-note>"),
	]);

	assert_eq!(
		layer_with(InputMode::Last).prepare_input("   ", &session),
		"the real ask"
	);
}

#[test]
fn last_mode_without_input_and_without_a_usable_message_says_so() {
	let session = session_with(vec![
		message("system", "system prompt"),
		message("user", "   "),
		message("user", "<system-note>\ninjected status\n</system-note>"),
	]);

	assert_eq!(
		layer_with(InputMode::Last).prepare_input("", &session),
		"No previous messages found"
	);
	assert_eq!(
		layer_with(InputMode::Last).prepare_input("", &session_with(Vec::new())),
		"No previous messages found"
	);
}

#[test]
fn last_mode_with_input_puts_the_previous_response_first() {
	let session = session_with(vec![message("assistant", "second answer")]);

	assert_eq!(
		layer_with(InputMode::Last).prepare_input("refine this", &session),
		"Previous response:\nsecond answer\n\nCurrent input:\nrefine this"
	);
}

#[test]
fn last_mode_with_input_and_no_assistant_message_passes_the_input_through() {
	let session = session_with(vec![message("user", "ask")]);

	assert_eq!(
		layer_with(InputMode::Last).prepare_input("refine this", &session),
		"refine this"
	);
}

#[test]
fn all_mode_labels_the_transcript_and_skips_system_messages() {
	let session = session_with(vec![
		message("system", "system prompt"),
		message("user", "ask"),
		message("assistant", "answer"),
		message("tool", "listing"),
	]);

	assert_eq!(
		layer_with(InputMode::All).prepare_input("do it", &session),
		"[User]\nask\n\n[Assistant]\nanswer\n\n[tool]\nlisting\n\n[Current task]\ndo it"
	);
}

#[test]
fn all_mode_without_a_transcript_returns_the_input_alone() {
	let session = session_with(vec![message("system", "system prompt")]);

	assert_eq!(layer_with(InputMode::All).prepare_input("do it", &session), "do it");
}

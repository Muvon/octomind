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
use crate::session::Message;

fn msg(role: &str) -> Message {
	Message {
		role: role.to_string(),
		..Default::default()
	}
}

fn msgs(roles: &[&str]) -> Vec<Message> {
	roles.iter().map(|r| msg(r)).collect()
}

fn text(role: &str, content: &str) -> Message {
	Message {
		content: content.to_string(),
		..msg(role)
	}
}

#[test]
fn resume_shows_the_conversation_and_skips_runtime_messages() {
	let messages = [
		text("system", "prompt"),
		text("user", "older question"),
		text("assistant", "older answer"),
		text("user", "run the benchmark"),
		text("assistant", "Checking the protocol."),
		// A reply that only calls tools has no text.
		text("assistant", ""),
		text("tool", "tool output"),
		text("user", "<system-note>\n<runtime-plan>\n</runtime-plan>\n</system-note>"),
	];
	assert_eq!(
		last_visible_messages(&messages),
		[
			("assistant", "older answer"),
			("user", "run the benchmark"),
			("assistant", "Checking the protocol."),
		]
	);
}

#[test]
fn resume_after_compaction_shows_the_request_without_its_wrapper() {
	let messages = [
		text("system", "prompt"),
		text("assistant", "<conversation_summary>\nfacts\n</conversation_summary>"),
		text(
			"user",
			"<continuation>\n<request>\nrun the benchmark\n</request>\n<task>\nresume\n</task>\n</continuation>",
		),
		text("assistant", "Still running."),
	];
	assert_eq!(
		last_visible_messages(&messages),
		[("user", "run the benchmark"), ("assistant", "Still running.")]
	);
}

#[test]
fn test_first_call_truncates_to_user_message() {
	// User message added, API call interrupted before any tool ran →
	// remove the user message for a clean retry.
	let messages = msgs(&["system", "user"]);
	assert_eq!(interrupted_call_truncation(&messages, Some(1)), Some(1));

	// Assistant text may already be streaming — still no tools → truncate.
	let messages = msgs(&["system", "user", "assistant"]);
	assert_eq!(interrupted_call_truncation(&messages, Some(1)), Some(1));
}

#[test]
fn test_multiturn_with_tools_preserves_everything() {
	// Tool results after the user message: truncating would orphan the
	// assistant(tool_calls) + tool_result pairing the API already accepted.
	let messages = msgs(&["system", "user", "assistant", "tool"]);
	assert_eq!(interrupted_call_truncation(&messages, Some(1)), None);
}

#[test]
fn test_tools_from_previous_turns_do_not_count() {
	// A tool message BEFORE this operation's user message belongs to a prior
	// turn — the current operation is still a clean first call.
	let messages = msgs(&["user", "assistant", "tool", "user"]);
	assert_eq!(interrupted_call_truncation(&messages, Some(3)), Some(3));
}

#[test]
fn test_missing_or_stale_index_preserves_state() {
	let messages = msgs(&["system", "user"]);
	// No operation context → nothing to truncate
	assert_eq!(interrupted_call_truncation(&messages, None), None);
	// Index at/past the end (already rolled back elsewhere) → no-op
	assert_eq!(interrupted_call_truncation(&messages, Some(2)), None);
	assert_eq!(interrupted_call_truncation(&messages, Some(99)), None);
	// Empty session
	assert_eq!(interrupted_call_truncation(&[], Some(0)), None);
}

#[test]
fn test_clipboard_image_refused_for_known_non_vision_model() {
	use crate::session::image::{ImageAttachment, ImageData, SourceType};

	let mut session = ChatSession::for_tests(Vec::new());
	session.model = "deepseek:deepseek-v4-pro".to_string();
	let attachment = ImageAttachment {
		data: ImageData::Base64("unused".to_string()),
		media_type: "image/png".to_string(),
		source_type: SourceType::Clipboard,
		dimensions: Some((1, 1)),
		size_bytes: None,
	};

	apply_clipboard_items(&mut session, vec![PendingClipboardItem::Image(attachment)]);
	assert!(!session.has_pending_image());
}

#[test]
fn test_clipboard_image_attached_for_unknown_proxy_model() {
	use crate::session::image::{ImageAttachment, ImageData, SourceType};

	let mut session = ChatSession::for_tests(Vec::new());
	session.model = "openrouter:vendor/totally-unknown-model-xyz".to_string();
	let attachment = ImageAttachment {
		data: ImageData::Base64("unused".to_string()),
		media_type: "image/png".to_string(),
		source_type: SourceType::Clipboard,
		dimensions: Some((1, 1)),
		size_bytes: None,
	};

	apply_clipboard_items(&mut session, vec![PendingClipboardItem::Image(attachment)]);
	assert!(session.has_pending_image());
}

#[test]
fn test_clipboard_video_refused_for_known_non_video_model() {
	use crate::session::video::{SourceType, VideoAttachment, VideoData};

	let mut session = ChatSession::for_tests(Vec::new());
	session.model = "deepseek:deepseek-v4-pro".to_string();
	let attachment = VideoAttachment {
		data: VideoData::Base64("unused".to_string()),
		media_type: "video/mp4".to_string(),
		source_type: SourceType::Clipboard,
		dimensions: Some((1, 1)),
		size_bytes: None,
		duration_secs: None,
	};

	apply_clipboard_items(&mut session, vec![PendingClipboardItem::Video(attachment)]);
	assert!(!session.has_pending_video());
}

#[test]
fn test_clipboard_video_attached_for_unknown_proxy_model() {
	use crate::session::video::{SourceType, VideoAttachment, VideoData};

	let mut session = ChatSession::for_tests(Vec::new());
	session.model = "openrouter:vendor/totally-unknown-model-xyz".to_string();
	let attachment = VideoAttachment {
		data: VideoData::Base64("unused".to_string()),
		media_type: "video/mp4".to_string(),
		source_type: SourceType::Clipboard,
		dimensions: Some((1, 1)),
		size_bytes: None,
		duration_secs: None,
	};

	apply_clipboard_items(&mut session, vec![PendingClipboardItem::Video(attachment)]);
	assert!(session.has_pending_video());
}

#[tokio::test]
async fn context_tokens_grow_with_messages() {
	let config = toml::from_str::<Config>(include_str!("../../../../config-templates/default.toml"))
		.expect("parse default config template");

	let mut session = ChatSession::for_tests(Vec::new());
	let empty = calculate_current_context_tokens(&mut session, &config).await;
	session
		.session
		.messages
		.push(text("user", "please review the authentication module end to end"));
	let one = calculate_current_context_tokens(&mut session, &config).await;

	assert!(one > empty, "one={one} empty={empty}");
}

#[tokio::test]
async fn idle_context_tokens_match_the_activity_row() {
	let config = toml::from_str::<Config>(include_str!("../../../../config-templates/default.toml"))
		.expect("parse default config template");
	let mut session = ChatSession::for_tests(vec![text("user", &"word ".repeat(4000))]);
	let raw = calculate_current_context_tokens(&mut session, &config).await;

	// The provider billed less than the local estimate.
	session.prompt_calibration = Some(0.9);
	let idle = calculate_current_context_tokens(&mut session, &config).await;

	assert!(idle < raw, "idle={idle} raw={raw}");
	assert_eq!(idle, session.get_full_context_tokens(&config).await as u64);
}

#[test]
fn switch_session_params_preserves_schema_and_validates_target_model() {
	let mut config: Config =
		toml::from_str(&crate::config::template_with_assistant_role::template_with_assistant_role())
			.expect("parse default config template");
	config.build_role_map();
	config.model_profile.model = "openai:gpt-4.1".to_string();

	let schema = serde_json::json!({"type": "object"});
	let mut args = super::super::params::GenericSessionArgs::new("assistant".to_string());
	args.schema = Some(schema.clone());

	let params = build_switch_session_params(&config, "assistant", "next-session".to_string(), &args)
		.expect("structured-output-capable model accepts /new with schema");
	assert_eq!(params.schema.as_ref(), Some(&schema));

	// Simulate a SIGHUP reload that moved the role onto a non-structured-output model.
	config.model_profile.model = "minimax:MiniMax-M3".to_string();
	let Err(err) = build_switch_session_params(&config, "assistant", "next-session".to_string(), &args) else {
		panic!("non-structured-output model must reject /new when schema is active");
	};
	assert!(err.to_string().contains("structured output"), "unexpected error: {err}");

	// An explicit structured-output-capable --model override still succeeds.
	args.model = Some("openai:gpt-4.1".to_string());
	let params = build_switch_session_params(&config, "assistant", "next-session".to_string(), &args)
		.expect("explicit structured-output-capable --model succeeds");
	assert_eq!(params.schema.as_ref(), Some(&schema));
	assert_eq!(params.model.as_deref(), Some("openai:gpt-4.1"));

	// Without a schema, non-structured-output models are unaffected.
	args.model = None;
	args.schema = None;
	let params = build_switch_session_params(&config, "assistant", "next-session".to_string(), &args)
		.expect("without schema, /new accepts any model");
	assert_eq!(params.schema, None);
}

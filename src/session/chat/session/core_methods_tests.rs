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

//! ChatSession surface methods: attachments, message-range removal,
//! compressed-knowledge insertion and builder wiring.

use super::*;
use crate::directories::test_support::SharedDataDir;

fn test_config() -> Config {
	let mut config: Config =
		toml::from_str(&crate::config::template_with_assistant_role::template_with_assistant_role())
			.expect("parse default config template");
	config.build_role_map();
	config
}

#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn schema_session_keeps_its_profile_until_a_compatible_reload() {
	use crate::session::chat::test_support::{EnvGuard, ENV_LOCK};

	let _lock = ENV_LOCK.lock().await;
	let _env = EnvGuard::new(&["ANTHROPIC_API_KEY", "ANTHROPIC_OAUTH_ACCESS_TOKEN"]);
	std::env::remove_var("ANTHROPIC_OAUTH_ACCESS_TOKEN");
	std::env::set_var("ANTHROPIC_API_KEY", "test-key");

	let mut startup = test_config();
	startup.model_profile.model = "openai:gpt-4.1".into();
	let sender = crate::config::reload::tests::reload_channel(&mut startup);
	let previous = startup.get_model_profile_for_role("assistant");
	let mut session = ChatSession::new(ChatSessionParams {
		name: "schema-reload".into(),
		profile: previous.clone(),
		role: "assistant".into(),
	});
	session.reload_profile = Some((0, Default::default()));
	session.schema = Some(serde_json::json!({"type": "object"}));

	let mut candidate = startup.clone();
	candidate.reload = None;
	candidate.model_profile.model = "minimax:MiniMax-M3".into();
	candidate.model_profile.max_tokens += 1;
	sender.send_replace((1, std::sync::Arc::new(candidate.clone())));
	let rejected = startup.reloaded("assistant").expect("incompatible snapshot");
	let outcome = session.adopt_reload(&rejected);
	assert_eq!(
		outcome,
		ReloadOutcome::Retained {
			model: "openai:gpt-4.1".into(),
			reason: ReloadModelRejection::Schema,
		}
	);
	assert_eq!(
		outcome.notice_text().as_deref(),
		Some("warning: config reloaded; keeping openai:gpt-4.1 (JSON schema cannot be enforced)")
	);
	assert_eq!(session.get_effective_model(), previous.model.as_str());
	assert_eq!(session.model_profile(&rejected), previous);

	candidate.model_profile.model = "anthropic:claude-sonnet-4-6".into();
	let expected = candidate.get_model_profile_for_role("assistant");
	sender.send_replace((2, std::sync::Arc::new(candidate)));
	let recovered = rejected.reloaded("assistant").expect("compatible snapshot");
	let outcome = session.adopt_reload(&recovered);
	assert_eq!(
		outcome,
		ReloadOutcome::Adopted {
			new_model: Some("anthropic:claude-sonnet-4-6".into()),
		}
	);
	assert_eq!(
		outcome.notice_text().as_deref(),
		Some("config reloaded; model: anthropic:claude-sonnet-4-6")
	);
	assert_eq!(session.get_effective_model(), expected.model.as_str());
	assert_eq!(session.model_profile(&recovered), expected);
}

#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn reload_retains_profile_without_replacement_credentials_and_recovers() {
	use crate::session::chat::test_support::{EnvGuard, ENV_LOCK};

	let _lock = ENV_LOCK.lock().await;
	let _env = EnvGuard::new(&["DEEPSEEK_API_KEY"]);
	std::env::remove_var("DEEPSEEK_API_KEY");

	let mut startup = test_config();
	startup.model_profile.model = "ollama:before".into();
	let mut candidate = startup.clone();
	let sender = crate::config::reload::tests::reload_channel(&mut startup);
	let previous = startup.get_model_profile_for_role("assistant");
	let id = "credential-reload".to_string();
	let mut session = ChatSession::new(ChatSessionParams {
		name: id.clone(),
		profile: previous.clone(),
		role: "assistant".into(),
	});
	session.reload_profile = Some((0, Default::default()));

	candidate.model_profile.model = "deepseek:deepseek-v4-flash".into();
	candidate.model_profile.max_tokens += 1;
	candidate.skills.auto_validation = !startup.skills.auto_validation;
	sender.send_replace((1, std::sync::Arc::new(candidate.clone())));
	let rejected = startup.reloaded("assistant").expect("credentialless snapshot");
	let outcome = crate::session::context::with_session_id_sync(id.clone(), || session.adopt_reload(&rejected));
	assert_eq!(
		outcome,
		ReloadOutcome::Retained {
			model: "ollama:before".into(),
			reason: ReloadModelRejection::Credentials,
		}
	);
	assert_eq!(
		outcome.notice_text().as_deref(),
		Some("warning: config reloaded; keeping ollama:before (provider credential validation failed)")
	);
	assert_eq!(session.get_effective_model(), previous.model);
	assert_eq!(session.model_profile(&rejected), previous);
	let registered = crate::session::context::get_session_config(&id).expect("other settings adopted");
	assert_eq!(registered.skills.auto_validation, candidate.skills.auto_validation);

	std::env::set_var("DEEPSEEK_API_KEY", "test-key");
	let expected = candidate.get_model_profile_for_role("assistant");
	sender.send_replace((2, std::sync::Arc::new(candidate.clone())));
	let recovered = rejected.reloaded("assistant").expect("usable snapshot");
	crate::session::context::with_session_id_sync(id.clone(), || session.adopt_reload(&recovered));
	assert_eq!(session.get_effective_model(), expected.model);
	assert_eq!(session.model_profile(&recovered), expected);

	std::env::remove_var("DEEPSEEK_API_KEY");
	candidate.model_profile.max_tokens += 1;
	let expected = candidate.get_model_profile_for_role("assistant");
	sender.send_replace((3, std::sync::Arc::new(candidate)));
	let same_model = recovered.reloaded("assistant").expect("same-model snapshot");
	let outcome = crate::session::context::with_session_id_sync(id.clone(), || session.adopt_reload(&same_model));
	assert_eq!(outcome, ReloadOutcome::Adopted { new_model: None });
	assert_eq!(outcome.notice_text().as_deref(), Some("config reloaded"));
	assert_eq!(session.model_profile(&same_model), expected);
	crate::session::context::cleanup_session(&id);
}

#[cfg(unix)]
#[test]
fn reload_already_seen_has_no_outcome_notice() {
	let mut config = test_config();
	let candidate = std::sync::Arc::new(config.clone());
	let sender = crate::config::reload::tests::reload_channel(&mut config);
	let mut session = ChatSession::new(ChatSessionParams {
		name: "repeated-reload".into(),
		profile: config.get_model_profile_for_role("assistant"),
		role: "assistant".into(),
	});
	session.reload_profile = Some((0, Default::default()));
	sender.send_replace((1, candidate));

	crate::session::context::with_session_id_sync("repeated-reload".into(), || {
		assert_eq!(
			session.refresh_config(&mut config),
			ReloadOutcome::Adopted { new_model: None }
		);
		let outcome = session.adopt_reload(&config);
		assert_eq!(outcome, ReloadOutcome::Unchanged);
		assert_eq!(outcome.notice_text(), None);
	});
	crate::session::context::cleanup_session(&"repeated-reload".into());
}

fn message(role: &str, content: &str) -> crate::session::Message {
	crate::session::Message {
		role: role.to_string(),
		content: content.to_string(),
		..Default::default()
	}
}

fn multimodal_session() -> ChatSession {
	let mut session = ChatSession::for_tests(Vec::new());
	// Unknown proxy models are intentionally permissive: the proxy may expose
	// capabilities newer than the bundled reference table.
	session.model = "openrouter:vendor/unknown-multimodal-model".to_string();
	session.session.info.model = session.model.clone();
	session
}

async fn initialized_named_session(name: &str) -> ChatSession {
	let config = test_config();
	let params = SessionInitParams::new(&config, "assistant").with_name(name.to_string());
	let mut session = ChatSession::initialize(params).await.expect("create named session");
	session.add_user_message("first question").unwrap();
	session
		.add_assistant_message("first answer", None, &config, "assistant")
		.unwrap();
	session.save().unwrap();
	session
}

#[test]
fn test_init_params_builder_wiring() {
	let config = test_config();
	let params = SessionInitParams::new(&config, "assistant")
		.with_name("build-test".to_string())
		.with_model("ollama:fake".to_string())
		.with_max_tokens(2048)
		.with_max_retries(5)
		.with_output_mode("plain".to_string())
		.with_schema(serde_json::json!({"type": "object"}));
	assert_eq!(params.name.as_deref(), Some("build-test"));
	assert_eq!(params.model.as_deref(), Some("ollama:fake"));
	assert_eq!(params.max_retries, Some(5));
	assert!(params.schema.is_some());
}

#[test]
fn test_effective_model_and_counts() {
	let mut session = ChatSession::for_tests(vec![
		message("user", "q1"),
		message("assistant", "a1"),
		message("user", "q2"),
	]);
	assert_eq!(session.get_effective_model(), "anthropic/claude-3-5-sonnet");
	assert_eq!(session.get_message_count(), 3);
	session.invalidate_tool_cache();
}

#[test]
fn test_pending_attachment_take_semantics() {
	let mut session = ChatSession::for_tests(Vec::new());
	assert!(!session.has_pending_image());
	assert!(session.take_pending_image().is_none());
	assert!(!session.has_pending_video());
	assert!(session.take_pending_video().is_none());
}

#[tokio::test]
async fn test_attach_image_from_missing_path_errors() {
	let mut session = ChatSession::for_tests(Vec::new());
	assert!(session
		.attach_image_from_path("/definitely/not/here.png")
		.await
		.is_err());
	assert!(!session.has_pending_image());
	assert!(session
		.attach_video_from_path("/definitely/not/here.mp4")
		.await
		.is_err());
}

#[test]
fn test_remove_messages_in_range() {
	let mut session = ChatSession::for_tests(vec![
		message("user", "m0"),
		message("assistant", "m1"),
		message("user", "m2"),
		message("assistant", "m3"),
	]);
	// Removes start+1..=end: the range anchor at index 0 survives
	let (removed, had_cached) = session.remove_messages_in_range(0, 2).expect("range removal");
	assert_eq!(removed, 2);
	assert!(!had_cached);
	assert_eq!(session.get_message_count(), 2);
	assert_eq!(session.session.messages[0].content, "m0");
	assert_eq!(session.session.messages[1].content, "m3");

	// Out-of-bounds and inverted ranges fail instead of silently truncating
	assert!(session.remove_messages_in_range(5, 9).is_err());
	assert!(session.remove_messages_in_range(1, 1).is_err());
}

#[test]
fn test_insert_compressed_knowledge() {
	let mut session = ChatSession::for_tests(vec![message("user", "task")]);
	session
		.insert_compressed_knowledge(0, "critical: build on the box".to_string())
		.expect("insert knowledge");
	assert!(session.get_message_count() >= 2);
}

#[serial_test::serial]
#[tokio::test]
async fn initialize_creates_new_session_and_persists_messages() {
	let _data = SharedDataDir::new();
	let config = test_config();
	let params = SessionInitParams::new(&config, "assistant");
	let mut session = ChatSession::initialize(params)
		.await
		.expect("fresh session initializes");

	assert!(!session.was_resumed);
	assert!(session.session.session_file.is_some());

	session.add_user_message("hello").unwrap();
	session.save().unwrap();
	assert!(
		session.session.session_file.as_ref().unwrap().exists(),
		"first message write must create the session file"
	);
}

#[serial_test::serial]
#[tokio::test]
async fn initialize_resume_missing_session_errors() {
	let _data = SharedDataDir::new();
	let config = test_config();
	let params = SessionInitParams::new(&config, "assistant").with_resume("definitely-not-here".to_string());

	let error = ChatSession::initialize(params)
		.await
		.err()
		.expect("resuming a non-existent session must fail");
	assert!(error.to_string().contains("not found"), "{error}");
}

#[serial_test::serial]
#[tokio::test]
async fn initialize_named_existing_session_resumes_transcript() {
	let _data = SharedDataDir::new();
	let first = initialized_named_session("core-init-resume").await;
	let original_name = first.session.info.name.clone();

	let config = test_config();
	let params = SessionInitParams::new(&config, "assistant").with_name("core-init-resume".to_string());
	let session = ChatSession::initialize(params)
		.await
		.expect("named existing session resumes");

	assert!(session.was_resumed);
	assert_eq!(session.session.info.name, original_name);
	assert!(
		session
			.session
			.messages
			.iter()
			.any(|m| m.role == "user" && m.content.contains("first question")),
		"resumed transcript must contain the persisted user message"
	);
	assert_eq!(
		session.last_response, "first answer",
		"resume must seed last_response from the final assistant message"
	);
}

#[serial_test::serial]
#[tokio::test]
async fn initialize_resume_puts_the_logged_plan_and_schedule_into_the_session_stores() {
	use crate::mcp::core::plan::storage::{ExecutionPlan, PlanStatus, PlanStorage};
	use crate::mcp::orchestration::schedule::storage::{ScheduleAction, ScheduleEntry};

	let _data = SharedDataDir::new();
	let first = initialized_named_session("core-init-plan-schedule").await;
	let name = first.session.info.name.clone();
	let plan = ExecutionPlan {
		title: "logged plan".to_string(),
		tasks: Vec::new(),
		current_task_index: 0,
		created_at: chrono::Utc::now(),
		status: PlanStatus::Active,
	};
	let schedule = crate::session::context::get_schedule_storage(&name);
	let first_id = schedule.lock().unwrap().next_id().unwrap();
	assert_eq!(first_id, "schedule1-1");
	let entry = ScheduleEntry::new(
		first_id.clone(),
		"logged entry".to_string(),
		ScheduleAction::Message {
			message: "ping".to_string(),
		},
		chrono::Local::now() + chrono::Duration::seconds(60),
		None,
	);
	crate::session::logger::log_plan_snapshot(&name, &plan).unwrap();
	crate::session::logger::log_schedule_snapshot(&name, &[entry]).unwrap();

	use sha2::{Digest, Sha256};
	let counter = crate::directories::get_sessions_dir()
		.unwrap()
		.join("handles")
		.join(hex::encode(Sha256::digest(&name)))
		.join("schedule");
	let config = test_config();
	std::fs::write(&counter, b"corrupt").unwrap();
	let params = SessionInitParams::new(&config, "assistant").with_resume(name.clone());
	let error = ChatSession::initialize(params).await.err().expect("bad counter");
	assert!(format!("{error:#}").contains("invalid identifier store"));
	assert!(schedule.lock().unwrap().entries().is_empty());
	assert!(!crate::session::context::get_plan_storage(&name)
		.lock()
		.unwrap()
		.has_active_plan()
		.unwrap());

	// Restore just the transcript, without its counter: the first add must not alias the saved entry.
	std::fs::remove_file(counter).unwrap();
	let params = SessionInitParams::new(&config, "assistant").with_name(name.clone());
	let resumed = ChatSession::initialize(params).await.expect("resume session");
	assert!(resumed.was_resumed);

	{
		let plan_store = crate::session::context::get_plan_storage(&name);
		let plan_store = plan_store.lock().unwrap();
		assert_eq!(plan_store.get_plan().expect("plan restored").title, "logged plan");
	}
	let schedule_store = crate::session::context::get_schedule_storage(&name);
	{
		let mut store = schedule_store.lock().unwrap();
		assert_eq!(store.entries()[0].id, first_id);
		assert_eq!(store.next_id().unwrap(), "schedule2-1");
	}
	let descriptions: Vec<String> = schedule_store
		.lock()
		.unwrap()
		.entries()
		.iter()
		.map(|entry| entry.description.clone())
		.collect();
	assert_eq!(descriptions, vec!["logged entry".to_string()]);

	crate::session::context::clear_plan_storage(&name);
	crate::session::context::clear_schedule_storage(&name);
}

#[serial_test::serial]
#[tokio::test]
async fn initialize_resume_keeps_raw_notes_but_restores_visible_answers() {
	let _data = SharedDataDir::new();
	let mut first = initialized_named_session("core-init-internal-notes").await;
	let config = test_config();
	let answer = "Final answer.\n<system>private context</system>\n<sub>{\"state\":\"done\",\"focus\":\"finished\",\"next\":null,\"carry\":[]}</sup>";
	let notes = "<system>internal only</system>\n<sup>done</sup>";
	first.add_assistant_message(answer, None, &config, "assistant").unwrap();
	first.add_assistant_message(notes, None, &config, "assistant").unwrap();
	first.save().unwrap();

	let params = SessionInitParams::new(&config, "assistant").with_name("core-init-internal-notes".to_string());
	let resumed = ChatSession::initialize(params).await.expect("resume session");
	assert!(resumed.was_resumed);
	assert!(resumed.last_response.is_empty());
	assert_eq!(resumed.turn_answers, vec!["first answer", "Final answer."]);
	let messages = &resumed.session.messages;
	assert_eq!(messages[messages.len() - 2].content, answer);
	assert_eq!(messages.last().expect("stored notes").content, notes);
}

#[serial_test::serial]
#[tokio::test]
async fn initialize_resume_skips_compression_summaries_for_last_response_and_turn_answers() {
	let _data = SharedDataDir::new();
	let config = test_config();

	// Plan/conversation summary appended after a real reply must not replace
	// `last_response` or enter `turn_answers` on resume.
	let mut with_reply = initialized_named_session("core-init-summary-after-reply").await;
	let last_idx = with_reply.session.messages.len() - 1;
	with_reply
		.insert_compressed_knowledge(last_idx, "<unit id=\"s:1\" kind=\"outcome\">folded</unit>".to_string())
		.unwrap();
	with_reply.session.messages.push(message(
		"assistant",
		"<conversation_summary>\nolder facts\n</conversation_summary>",
	));
	crate::session::logger::log_compression_point(
		&with_reply.session.info.name,
		"conversation",
		0,
		0,
		&with_reply.session.messages,
	)
	.unwrap();
	with_reply.save().unwrap();

	let params = SessionInitParams::new(&config, "assistant").with_name("core-init-summary-after-reply".to_string());
	let resumed = ChatSession::initialize(params).await.expect("resume session");
	assert!(resumed.was_resumed);
	assert_eq!(resumed.last_response, "first answer");
	assert_eq!(resumed.turn_answers, vec!["first answer"]);
	assert!(resumed
		.session
		.messages
		.iter()
		.any(crate::session::chat::conversation_compression::is_conversation_summary));

	// A session compacted down to only a summary + continuation has no live
	// assistant reply left, so `last_response` and `turn_answers` stay empty.
	let mut compacted = ChatSession::initialize(
		SessionInitParams::new(&config, "assistant").with_name("core-init-summary-only".to_string()),
	)
	.await
	.expect("create compacted session");
	let mut summary = message(
		"assistant",
		"<conversation_summary>\ncompacted state\n</conversation_summary>",
	);
	summary.name = Some(crate::session::chat::conversation_compression::COMPRESSION_MESSAGE_NAME.to_string());
	compacted.session.messages.push(summary);
	compacted.session.messages.push(message(
		"user",
		"<continuation>\n<request>\nfinish task\n</request>\n<task>\ncontinue\n</task>\n</continuation>",
	));
	crate::session::logger::log_compression_point(
		&compacted.session.info.name,
		"conversation",
		0,
		0,
		&compacted.session.messages,
	)
	.unwrap();
	compacted.save().unwrap();

	let resumed_compacted = ChatSession::initialize(
		SessionInitParams::new(&config, "assistant").with_name("core-init-summary-only".to_string()),
	)
	.await
	.expect("resume compacted session");
	assert!(resumed_compacted.was_resumed);
	assert!(resumed_compacted.last_response.is_empty());
	assert!(resumed_compacted.turn_answers.is_empty());
}

#[serial_test::serial]
#[tokio::test]
async fn initialize_explicit_resume_of_corrupted_file_errors() {
	let _data = SharedDataDir::new();
	let sessions_dir = crate::session::persistence::get_sessions_dir().unwrap();
	let corrupted = sessions_dir.join("core-init-corrupt.jsonl.zst");
	std::fs::write(&corrupted, b"this is not a zstd stream").unwrap();

	let config = test_config();
	let params = SessionInitParams::new(&config, "assistant").with_resume("core-init-corrupt".to_string());

	let error = ChatSession::initialize(params)
		.await
		.err()
		.expect("explicit resume of a corrupted file must fail");
	assert!(error.to_string().contains("Failed to load session"), "{error}");
}

#[serial_test::serial]
#[tokio::test]
async fn initialize_named_corrupted_file_falls_back_to_new_session() {
	let _data = SharedDataDir::new();
	let sessions_dir = crate::session::persistence::get_sessions_dir().unwrap();
	let corrupted = sessions_dir.join("core-init-fallback.jsonl.zst");
	std::fs::write(&corrupted, b"this is not a zstd stream").unwrap();

	let config = test_config();
	let params = SessionInitParams::new(&config, "assistant").with_name("core-init-fallback".to_string());
	let session = ChatSession::initialize(params)
		.await
		.expect("unnamed load failure falls back to a fresh session");

	assert!(!session.was_resumed);
	assert_ne!(
		session.session.info.name, "core-init-fallback",
		"fallback must generate a new unique session name"
	);
	assert!(session.session.messages.is_empty());
}

#[serial_test::serial]
#[tokio::test]
async fn initialize_resume_recent_without_match_creates_new() {
	let _data = SharedDataDir::new();
	let config = test_config();
	let params = SessionInitParams::new(&config, "assistant").with_resume_recent(true);
	let session = ChatSession::initialize(params)
		.await
		.expect("no recent session → create a new one");

	assert!(!session.was_resumed);
	assert!(session.session.session_file.is_some());
}

#[serial_test::serial]
#[tokio::test]
async fn initialize_resume_recent_finds_project_session() {
	let _data = SharedDataDir::new();
	let basename = std::env::current_dir()
		.expect("cwd")
		.file_name()
		.and_then(|n| n.to_str())
		.expect("cwd basename")
		.to_string();
	let crafted_name = format!("991231-{basename}-2359-session10");
	let mut first = initialized_named_session(&crafted_name).await;
	first.model = "ollama:resume-recent".to_string();
	first.session.info.model = first.model.clone();
	first.save().expect("persist selected model");
	assert_eq!(first.session.info.name, crafted_name);

	let config = test_config();
	let params = SessionInitParams::new(&config, "assistant").with_resume_recent(true);
	let session = ChatSession::initialize(params)
		.await
		.expect("resume_recent picks up the project session");

	assert!(session.was_resumed);
	assert_eq!(session.session.info.name, crafted_name);
	assert_eq!(session.model, "ollama:resume-recent");
	assert_eq!(session.session.info.model, "ollama:resume-recent");
}

// ---------------------------------------------------------------------------
// remove_messages_in_range: remaining error + cached-content branches
// ---------------------------------------------------------------------------

#[test]
fn test_remove_messages_in_range_end_out_of_bounds_errors() {
	let mut session = ChatSession::for_tests(vec![message("user", "m0"), message("assistant", "m1")]);
	// start is in bounds but end is past the transcript: must fail, not clamp
	assert!(session.remove_messages_in_range(0, 9).is_err());
	assert_eq!(session.get_message_count(), 2, "failed removal must not mutate");
}

#[test]
fn test_remove_messages_in_range_reports_cached_content() {
	let mut cached_msg = message("assistant", "cached turn");
	cached_msg.cached = true;
	let mut session = ChatSession::for_tests(vec![message("user", "anchor"), cached_msg, message("user", "tail")]);
	let (removed, had_cached) = session.remove_messages_in_range(0, 1).expect("range removal");
	assert_eq!(removed, 1);
	assert!(had_cached, "a cached message inside the range must be reported");
}

// ---------------------------------------------------------------------------
// insert_compressed_knowledge: marker bookkeeping
// ---------------------------------------------------------------------------

#[test]
fn test_insert_compressed_knowledge_invalid_index_errors() {
	let mut session = ChatSession::for_tests(vec![message("user", "only")]);
	let err = session
		.insert_compressed_knowledge(5, "knowledge".to_string())
		.expect_err("index past the transcript must fail");
	assert!(err.to_string().contains("Invalid index"), "{err}");
	assert_eq!(session.get_message_count(), 1);
}

#[test]
fn test_insert_compressed_knowledge_evicts_oldest_and_marks_preserved_tail() {
	// Default for_tests model (anthropic/claude-3-5-sonnet) supports caching,
	// so the full marker-management path runs.
	let mut older = message("user", "older marker");
	older.cached = true;
	let mut newer = message("assistant", "newer marker");
	newer.cached = true;
	let mut session = ChatSession::for_tests(vec![
		message("system", "anchor"),
		older,
		newer,
		message("user", "preserved question"),
	]);

	session
		.insert_compressed_knowledge(0, "compressed summary".to_string())
		.expect("insert knowledge");

	// The compressed block landed right after the anchor, cached, named
	let compressed = &session.session.messages[1];
	assert_eq!(compressed.role, "assistant");
	assert_eq!(compressed.content, "compressed summary");
	assert_eq!(compressed.name.as_deref(), Some("plan_compression"));
	assert!(compressed.cached, "compressed block is the new history boundary");

	// At 2 existing markers the OLDEST was evicted to make room
	assert!(!session.session.messages[2].cached, "oldest marker must be evicted");

	// The last eligible user/tool message after the block got the 2nd marker
	let tail = session.session.messages.last().expect("tail message");
	assert_eq!(tail.role, "user");
	assert!(tail.cached, "preserved tail must carry the second marker");
}

#[test]
fn test_insert_compressed_knowledge_skips_markers_for_non_caching_model() {
	let mut session = ChatSession::for_tests(vec![message("system", "anchor"), message("user", "q")]);
	// Cerebras reports no prompt caching (`supports_caching` is false).
	session.session.info.model = "cerebras:fake-model".to_string();

	session
		.insert_compressed_knowledge(0, "summary".to_string())
		.expect("insert knowledge");

	let compressed = &session.session.messages[1];
	assert!(!compressed.cached, "no cache marker for a non-caching model");
	assert!(
		!session.session.messages.last().expect("tail").cached,
		"tail must stay uncached for a non-caching model"
	);
}

// ---------------------------------------------------------------------------
// Attachments: real file + URL paths
// ---------------------------------------------------------------------------

/// Single-shot-per-connection HTTP server serving fixed bytes for any path.
async fn spawn_bytes_server(content_type: &'static str, body: Vec<u8>) -> String {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind bytes server");
	let addr = listener.local_addr().expect("bytes server addr");
	tokio::spawn(async move {
		while let Ok((mut sock, _)) = listener.accept().await {
			let body = body.clone();
			tokio::spawn(async move {
				use tokio::io::{AsyncReadExt, AsyncWriteExt};
				let mut tmp = [0u8; 8192];
				// drain the request head
				let _ = sock.read(&mut tmp).await;
				let head = format!(
					"HTTP/1.1 200 OK\r\ncontent-type: {content_type}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
					body.len()
				);
				let _ = sock.write_all(head.as_bytes()).await;
				let _ = sock.write_all(&body).await;
				let _ = sock.shutdown().await;
			});
		}
	});
	format!("http://{addr}")
}

fn tiny_png_bytes() -> Vec<u8> {
	let img = image::RgbImage::from_pixel(4, 4, image::Rgb([0u8, 128, 255]));
	let mut buf = std::io::Cursor::new(Vec::new());
	img.write_to(&mut buf, image::ImageFormat::Png)
		.expect("encode tiny png");
	buf.into_inner()
}

#[tokio::test]
async fn test_attach_image_from_png_file_sets_pending_image() {
	let dir = tempfile::tempdir().unwrap();
	let png = dir.path().join("tiny.png");
	std::fs::write(&png, tiny_png_bytes()).expect("write png");

	let mut session = multimodal_session();
	session
		.attach_image_from_path(png.to_str().unwrap())
		.await
		.expect("attach png file");
	assert!(session.has_pending_image());
	let attachment = session.take_pending_image().expect("pending image");
	assert!(
		matches!(&attachment.data, crate::session::image::ImageData::Base64(data) if !data.is_empty()),
		"image data must be attached inlined"
	);
	assert!(!session.has_pending_image(), "take clears the pending slot");
}

// Serial: other tests point HOME at a temp dir, and this one reads HOME twice.
#[tokio::test]
#[serial_test::serial]
async fn test_attach_image_from_tilde_path_sets_pending_image() {
	let dir = tempfile::tempdir_in(dirs::home_dir().unwrap()).unwrap();
	let png = dir.path().join("tiny.png");
	std::fs::write(&png, tiny_png_bytes()).expect("write png");
	let dir_name = dir.path().file_name().unwrap().to_str().unwrap();

	let mut session = multimodal_session();
	session
		.attach_image_from_path(&format!("~/{dir_name}/tiny.png"))
		.await
		.expect("attach png file from a ~/ path");
	assert!(session.has_pending_image());
}

#[tokio::test]
async fn test_attach_image_from_unsupported_file_errors() {
	let dir = tempfile::tempdir().unwrap();
	let txt = dir.path().join("not-an-image.txt");
	std::fs::write(&txt, b"just text").expect("write txt");

	let mut session = multimodal_session();
	let err = session
		.attach_image_from_path(txt.to_str().unwrap())
		.await
		.expect_err("unsupported format must fail");
	assert!(
		err.to_string().to_lowercase().contains("unsupported"),
		"unexpected error: {err}"
	);
	assert!(!session.has_pending_image());
}

#[tokio::test]
async fn test_attach_image_from_url_downloads_and_sets_pending() {
	let url = spawn_bytes_server("image/png", tiny_png_bytes()).await;
	let mut session = multimodal_session();
	session
		.attach_image_from_path(&format!("{url}/tiny.png"))
		.await
		.expect("attach image from url");
	assert!(session.has_pending_image());
	let attachment = session.take_pending_image().expect("pending image");
	assert!(
		matches!(&attachment.data, crate::session::image::ImageData::Base64(data) if !data.is_empty()),
		"url download must inline the image data"
	);
}

#[tokio::test]
async fn test_attach_video_from_file_and_url() {
	let dir = tempfile::tempdir().unwrap();
	let mp4 = dir.path().join("clip.mp4");
	std::fs::write(&mp4, b"\x00\x00\x00\x18ftypmp42fake-bytes").expect("write mp4");

	let mut session = multimodal_session();
	session
		.attach_video_from_path(mp4.to_str().unwrap())
		.await
		.expect("attach mp4 file");
	assert!(session.has_pending_video());
	let video = session.take_pending_video().expect("pending video");
	assert!(
		matches!(&video.data, crate::session::video::VideoData::Base64(data) if !data.is_empty()),
		"video data must be attached inlined"
	);

	// Unsupported extension is rejected before any decode attempt
	let txt = dir.path().join("clip.txt");
	std::fs::write(&txt, b"not a video").expect("write txt");
	let err = session
		.attach_video_from_path(txt.to_str().unwrap())
		.await
		.expect_err("unsupported video format must fail");
	assert!(
		err.to_string().to_lowercase().contains("unsupported"),
		"unexpected error: {err}"
	);

	// URL path with a supported extension downloads the same bytes
	let url = spawn_bytes_server("video/mp4", b"\x00\x00\x00\x18ftypmp42fake".to_vec()).await;
	session
		.attach_video_from_path(&format!("{url}/clip.mp4"))
		.await
		.expect("attach video from url");
	assert!(session.has_pending_video());
}

// Serial: other tests point HOME at a temp dir, and this one reads HOME twice.
#[tokio::test]
#[serial_test::serial]
async fn test_attach_video_from_tilde_path_sets_pending_video() {
	let dir = tempfile::tempdir_in(dirs::home_dir().unwrap()).unwrap();
	let mp4 = dir.path().join("clip.mp4");
	std::fs::write(&mp4, b"\x00\x00\x00\x18ftypmp42fake-bytes").expect("write mp4");
	let dir_name = dir.path().file_name().unwrap().to_str().unwrap();

	let mut session = multimodal_session();
	session
		.attach_video_from_path(&format!("~/{dir_name}/clip.mp4"))
		.await
		.expect("attach mp4 file from a ~/ path");
	assert!(session.has_pending_video());
}

// ---------------------------------------------------------------------------
// reinitialize_for_role
// ---------------------------------------------------------------------------

#[serial_test::serial]
#[tokio::test]
async fn reinitialize_for_role_replaces_system_prompt_and_saves() {
	let _data = SharedDataDir::new();
	let _lock = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let config = test_config();
	let mut live_config = config.clone();

	let dir = tempfile::tempdir().unwrap();
	let mut session = ChatSession::for_tests(vec![message("system", "old system prompt"), message("user", "hi")]);
	session.session.session_file = Some(dir.path().join("session.jsonl.zst"));

	session
		.reinitialize_for_role("core", &config, &mut live_config)
		.await
		.expect("role reinitialization");

	let first = &session.session.messages[0];
	assert_eq!(first.role, "system");
	assert_ne!(
		first.content, "old system prompt",
		"system prompt must be rebuilt for the new role"
	);
	assert_eq!(session.session.messages[1].content, "hi", "history preserved");
	assert!(
		session.session.session_file.as_ref().unwrap().exists(),
		"reinitialization must persist the session"
	);
}

#[serial_test::serial]
#[tokio::test]
async fn reinitialize_for_role_without_system_first_message_errors() {
	let _data = SharedDataDir::new();
	let _lock = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let config = test_config();
	let mut live_config = config.clone();

	let mut session = ChatSession::for_tests(vec![message("user", "no system here")]);
	session.session.session_file = Some(tempfile::tempdir().unwrap().keep());

	let err = session
		.reinitialize_for_role("core", &config, &mut live_config)
		.await
		.expect_err("non-system first message must fail");
	assert!(err.to_string().contains("Expected first message to be system"), "{err}");
}

#[serial_test::serial]
#[tokio::test]
async fn reinitialize_for_role_on_empty_session_adds_system_message() {
	let _data = SharedDataDir::new();
	let _lock = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let config = test_config();
	let mut live_config = config.clone();

	let mut session = ChatSession::for_tests(Vec::new());
	let session_dir = tempfile::tempdir().expect("session dir");
	session.session.session_file = Some(session_dir.path().join("session.jsonl.zst"));

	session
		.reinitialize_for_role("core", &config, &mut live_config)
		.await
		.expect("empty session reinitializes");

	assert_eq!(session.get_message_count(), 1);
	assert_eq!(session.session.messages[0].role, "system");
	assert!(!session.session.messages[0].content.is_empty());
}

// ---------------------------------------------------------------------------
// Resume: runtime state (role, critical knowledge) from the session log
// ---------------------------------------------------------------------------

/// Write a zstd session log with SUMMARY + COMMAND + KNOWLEDGE_ENTRY entries
/// plus one message line, exactly like a real session file.
fn seed_session_log(name: &str, lines: Vec<serde_json::Value>) {
	let sessions_dir = crate::session::persistence::get_sessions_dir().unwrap();
	std::fs::create_dir_all(&sessions_dir).unwrap();
	let info = crate::session::SessionInfo {
		name: name.to_string(),
		model: "anthropic:claude-3-5-sonnet".to_string(),
		..Default::default()
	};

	let mut all = vec![serde_json::json!({
		"type": "SUMMARY",
		"timestamp": crate::utils::time::now_secs(),
		"session_info": info,
	})];
	all.extend(lines);
	// Every line ends with its newline, the way `append_to_session_file` writes
	// each entry: a log whose last line is unterminated swallows the next append
	// into that line, and the reader then drops both.
	let payload = all
		.iter()
		.map(|l| format!("{}\n", serde_json::to_string(l).unwrap()))
		.collect::<String>();
	let compressed = zstd::encode_all(payload.as_bytes(), 3).expect("compress log");
	std::fs::write(sessions_dir.join(format!("{name}.jsonl.zst")), compressed).expect("write session log");
}

#[serial_test::serial]
#[tokio::test]
async fn resume_restores_role_and_critical_knowledge_from_log() {
	let _data = SharedDataDir::new();
	let user_msg = crate::session::Message {
		role: "user".to_string(),
		content: "resumed question".to_string(),
		..Default::default()
	};
	seed_session_log(
		"cov-resume-runtime",
		vec![
			serde_json::json!({"type": "COMMAND", "command": "/role task_refiner"}),
			serde_json::json!({"type": "KNOWLEDGE_ENTRY", "content": "keep the widget minimal"}),
			serde_json::to_value(&user_msg).unwrap(),
			serde_json::to_value(message(
				"user",
				"<skill name=\"foreign\" tap_namespace=\"assistant\">\nSTALE INSTRUCTIONS\n</skill>",
			))
			.unwrap(),
			serde_json::to_value(message(
				"user",
				"<skill name=\"unclassified\">\nLEGACY UNVERIFIED INSTRUCTIONS\n</skill>",
			))
			.unwrap(),
			serde_json::to_value(message(
				"user",
				"<skill name=\"local\" source=\"local\">\nLOCAL INSTRUCTIONS\n</skill>",
			))
			.unwrap(),
		],
	);

	let sid = "cov-resume-runtime".to_string();
	crate::session::context::register_active_skill(&sid, "foreign", Some("assistant"));
	crate::session::context::register_active_skill(&sid, "local", None);
	let config = test_config();
	let params = SessionInitParams::new(&config, "assistant").with_resume("cov-resume-runtime".to_string());
	let session = ChatSession::initialize(params).await.expect("resume seeded session");

	assert!(session.was_resumed);
	// /role task_refiner was logged and the caller did not name a role explicitly
	assert_eq!(session.role, "task_refiner", "logged /role must win over the default");
	assert_eq!(
		session.critical_knowledge,
		vec!["keep the widget minimal".to_string()],
		"knowledge entries must be restored"
	);
	assert!(
		session.session.messages.iter().any(|m| m.content == "resumed question"),
		"transcript messages must be restored"
	);
	assert!(session
		.session
		.messages
		.iter()
		.any(|m| m.content.contains("LOCAL INSTRUCTIONS")));
	assert!(session
		.session
		.messages
		.iter()
		.any(|m| m.content.contains("Earlier skill 'foreign'")));
	assert!(session
		.session
		.messages
		.iter()
		.all(|m| !m.content.contains("STALE INSTRUCTIONS") && !m.content.contains("LEGACY UNVERIFIED INSTRUCTIONS")));
	assert_eq!(crate::session::context::get_active_skills(&sid), ["local"]);
	crate::session::context::cleanup_session(&sid);
}

#[serial_test::serial]
#[tokio::test]
async fn resume_preserves_saved_model_and_honors_explicit_overrides() {
	let _data = SharedDataDir::new();
	let mut config = test_config();
	for role_model in [None, Some("ollama:role-model".to_string())] {
		let role = config
			.roles
			.iter_mut()
			.find(|role| role.name == "task_refiner")
			.unwrap();
		role.config.model.model = role_model;
		config.build_role_map();
		seed_session_log(
			"resume-model",
			vec![serde_json::json!({"type": "COMMAND", "command": "/role task_refiner"})],
		);
		for named in [false, true] {
			for (explicit_role, model, expected_model) in [
				(false, None, "anthropic:claude-3-5-sonnet".to_string()),
				(false, Some("ollama:cli-model"), "ollama:cli-model".to_string()),
				(true, None, config.get_model_profile_for_role("assistant").model),
				(true, Some("ollama:cli-model"), "ollama:cli-model".to_string()),
			] {
				let mut params = SessionInitParams::new(&config, "assistant").with_role_explicit(explicit_role);
				params = if named {
					params.with_name("resume-model".to_string())
				} else {
					params.with_resume("resume-model".to_string())
				};
				if let Some(model) = model {
					params = params.with_model(model.to_string());
				}
				let session = ChatSession::initialize(params)
					.await
					.expect("resume with model precedence");
				assert!(session.was_resumed);
				assert_eq!(session.model, expected_model);
				assert_eq!(session.session.info.model, expected_model);
				assert_eq!(session.role, if explicit_role { "assistant" } else { "task_refiner" });
				assert_eq!(session.session.info.role, session.role);
			}
		}
	}
}

#[serial_test::serial]
#[tokio::test]
async fn model_command_survives_resume_and_later_cli_override() {
	use crate::session::chat::session::commands::{process_command, CommandOutput, CommandResult};

	let _data = SharedDataDir::new();
	let mut config = test_config();
	seed_session_log(
		"model-roundtrip",
		vec![serde_json::json!({"type": "COMMAND", "command": "/role task_refiner"})],
	);
	let mut session = ChatSession::initialize(
		SessionInitParams::new(&config, "assistant").with_resume("model-roundtrip".to_string()),
	)
	.await
	.expect("resume initial session");
	let result = process_command(
		&mut session,
		"/model ollama:selected",
		&mut config,
		"task_refiner",
		tokio::sync::watch::channel(false).1,
	)
	.await
	.expect("switch model");
	assert!(matches!(result, CommandResult::HandledWithOutput(output)
		if matches!(*output, CommandOutput::Model { saved: Some(true), .. })));
	let file = session.session.session_file.as_ref().unwrap();
	let log = crate::session::persistence::SessionLog::open(file)
		.expect("read session log")
		.collect::<Result<Vec<_>, _>>()
		.expect("read records");
	assert!(log.iter().any(|line| line.contains("/model ollama:selected")));
	assert!(!file.with_file_name("model-roundtrip.jsonl.jsonl.zst").exists());

	let resumed = ChatSession::initialize(
		SessionInitParams::new(&config, "assistant").with_resume("model-roundtrip".to_string()),
	)
	.await
	.expect("resume selected model");
	assert_eq!(resumed.model, "ollama:selected");
	assert_eq!(resumed.session.info.model, "ollama:selected");

	let mut overridden = ChatSession::initialize(
		SessionInitParams::new(&config, "assistant")
			.with_resume("model-roundtrip".to_string())
			.with_model("ollama:override".to_string()),
	)
	.await
	.expect("resume with override");
	overridden.save().expect("persist override");
	let resumed = ChatSession::initialize(
		SessionInitParams::new(&config, "assistant").with_resume("model-roundtrip".to_string()),
	)
	.await
	.expect("resume latest saved model");
	assert_eq!(resumed.model, "ollama:override");
	assert_eq!(resumed.session.info.model, "ollama:override");
}

#[serial_test::serial]
#[tokio::test]
async fn setup_validates_resumed_model_instead_of_configured_model() {
	use crate::session::chat::session::{setup_and_initialize_session, GenericSessionArgs};

	let _data = SharedDataDir::new();
	let mut config = test_config();
	config.max_session_tokens_threshold = 0;
	config.model_profile.model = "missing-provider:configured".to_string();
	config.model = config.model_profile.model.clone();
	seed_session_log(
		"setup-resume-model",
		vec![serde_json::json!({"type": "COMMAND", "command": "/model ollama:selected"})],
	);
	let mut args = GenericSessionArgs::resume("setup-resume-model".to_string(), "assistant".to_string());
	args.mode = "jsonl".to_string();
	let (session, _, _, _, _) = setup_and_initialize_session(&args, &config, false)
		.await
		.expect("configured provider is not used when resuming");
	assert_eq!(session.model, "ollama:selected");
	assert_eq!(session.session.info.model, "ollama:selected");

	args.model = Some("missing-provider:override".to_string());
	let error = setup_and_initialize_session(&args, &config, false)
		.await
		.err()
		.expect("the actual override provider must be validated");
	assert!(error.to_string().contains("missing-provider"));
}

#[serial_test::serial]
#[tokio::test]
async fn setup_effort_wins_over_the_logged_level_and_stays_on_resume() {
	use crate::config::ReasoningEffortConfig;
	use crate::session::chat::session::{setup_and_initialize_session, GenericSessionArgs};

	let _data = SharedDataDir::new();
	let mut config = test_config();
	config.max_session_tokens_threshold = 0;
	seed_session_log(
		"setup-resume-effort",
		vec![
			// A provider that needs no key, so resuming passes the credential check.
			serde_json::json!({"type": "COMMAND", "command": "/model ollama:selected"}),
			serde_json::json!({"type": "COMMAND", "command": "/effort low"}),
		],
	);
	let mut args = GenericSessionArgs::resume("setup-resume-effort".to_string(), "assistant".to_string());
	args.mode = "jsonl".to_string();
	let (session, _, _, _, _) = setup_and_initialize_session(&args, &config, false)
		.await
		.expect("resume with the logged level");
	assert_eq!(session.reasoning_effort, Some(ReasoningEffortConfig::Low));

	args.reasoning_effort = Some(ReasoningEffortConfig::High);
	let (session, _, _, _, _) = setup_and_initialize_session(&args, &config, false)
		.await
		.expect("resume with a named level");
	assert_eq!(session.reasoning_effort, Some(ReasoningEffortConfig::High));

	args.reasoning_effort = None;
	let (session, _, _, _, _) = setup_and_initialize_session(&args, &config, false)
		.await
		.expect("resume without naming a level");
	assert_eq!(session.reasoning_effort, Some(ReasoningEffortConfig::High));
}

#[tokio::test]
async fn prompt_calibration_scales_context_decisions_into_provider_units() {
	let config = crate::session::chat::test_support::fake_provider_config();
	let mut session = ChatSession::for_tests(vec![
		crate::session::Session::build_message("system", &"instructions ".repeat(3000)),
		crate::session::Session::build_message("user", &"task ".repeat(3000)),
	]);
	session.cached_tools = Some(Vec::new());
	let raw = session.raw_context_estimate().expect("tools cached");
	assert!(raw >= 2_000, "fixture large enough to be sampled: {raw}");
	assert_eq!(
		session.get_full_context_tokens(&config).await,
		raw,
		"uncalibrated: the local estimate as is"
	);

	// The provider billed 20% more than the estimate for the same prompt.
	session.observe_prompt_tokens(raw, (raw as f64 * 1.2) as u64);
	let factor = session.prompt_calibration.expect("first sample sets the factor");
	assert!((factor - 1.2).abs() < 0.01, "{factor}");
	assert_eq!(session.get_full_context_tokens(&config).await, session.calibrated(raw));
	assert!(session.calibrated(10_000) > 11_900 && session.calibrated(10_000) < 12_100);

	// Later samples move the factor halfway (EMA), never by the whole jump.
	session.observe_prompt_tokens(raw, (raw as f64 * 0.8) as u64);
	let factor = session.prompt_calibration.expect("kept");
	assert!((factor - 1.0).abs() < 0.01, "{factor}");

	// Tiny prompts and empty usage are not samples; absurd ratios are clamped.
	session.observe_prompt_tokens(500, 50_000);
	session.observe_prompt_tokens(raw, 0);
	assert!((session.prompt_calibration.expect("kept") - 1.0).abs() < 0.01);
	session.observe_prompt_tokens(raw, raw as u64 * 50);
	assert!(session.prompt_calibration.expect("kept") <= 2.0);
}

#[test]
fn a_following_turn_does_not_tokenize_saved_tool_history_again() {
	use crate::session::token_counter::TOKENIZED_BYTES;

	let history = (0..32).map(|file| {
		let output = (0..48)
			.map(|line| format!("crates/parser/tests/fixture-{file}.rs:{line}: expected identifier, got EOF\n"))
			.collect::<String>();
		crate::session::Session::build_message("tool", &output)
	});
	let mut session = ChatSession::for_tests(history.collect());
	session.cached_tools = Some(Vec::new());
	let originals = session.prepare_request_messages();
	session.restore_summaries_after_request(originals);
	assert!(session.raw_context_estimate().unwrap() > 10_000);
	session.session.messages.push(crate::session::Session::build_message(
		"user",
		"Which of these parser failures need a regression test?",
	));
	TOKENIZED_BYTES.set(0);
	let raw = session.raw_context_estimate().unwrap();
	let work = TOKENIZED_BYTES.get();
	assert_eq!(
		raw,
		crate::session::estimate_sent_full_context_tokens(&session.session.messages, Some(&[]), &session.model)
	);
	assert!(
		work < 256,
		"unchanged tool history was sent to the tokenizer: {work} bytes"
	);
}

#[test]
fn raw_context_estimate_needs_cached_tools() {
	let session = ChatSession::for_tests(vec![crate::session::Session::build_message("user", "hi")]);
	assert!(
		session.raw_context_estimate().is_none(),
		"no sample without the tool definitions the provider also receives"
	);
	assert_eq!(session.calibrated(1234), 1234);
}

#[tokio::test]
#[serial_test::serial]
async fn supervisor_turn_split_excludes_history_and_abandoned_turns() {
	use crate::session::accounting;
	use crate::session::context::with_session_id;
	accounting::take();
	with_session_id("turn-split-accounting".into(), async {
		let mut session = ChatSession::for_tests(Vec::new());
		session.session.info.total_api_time_ms = 1_000;
		session.session.info.supervisor_accounting.blocking_wall_time_ms = 500;
		session.begin_turn_timing();
		session.session.info.total_api_time_ms += 100;
		session.session.info.supervisor_accounting.blocking_wall_time_ms += 200;
		session.abandon_turn_timing();
		session.begin_turn_timing();
		session.turn_started_at.as_mut().unwrap().at -= std::time::Duration::from_secs(1);
		session.session.info.total_api_time_ms += 300;
		session.session.info.supervisor_accounting.blocking_wall_time_ms += 400;
		session.finish_turn_timing();
		let split = &session.session.info.supervisor_accounting.turn_time;
		assert_eq!(split.completed, 1);
		assert_eq!(split.main_api_time_ms, 300);
		assert_eq!(split.blocking_supervisor_time_ms, 400);
		assert!(split.total_time_ms >= 1_000);
		session.finish_turn_timing();
		assert_eq!(session.session.info.supervisor_accounting.turn_time.completed, 1);
	})
	.await;
}

#[serial_test::serial]
#[tokio::test]
async fn a_read_only_session_stays_read_only_on_resume_with_or_without_the_flag() {
	let _data = SharedDataDir::new();
	let config = test_config();

	// Started read-only: resuming without the flag keeps it.
	let params = SessionInitParams::new(&config, "assistant")
		.with_name("core-init-readonly".to_string())
		.with_readonly(true);
	let mut created = ChatSession::initialize(params).await.expect("create read-only session");
	assert!(created.session.info.readonly);
	created.add_user_message("look around").unwrap();
	created.save().unwrap();
	let params = SessionInitParams::new(&config, "assistant").with_name("core-init-readonly".to_string());
	let resumed = ChatSession::initialize(params).await.expect("resume without the flag");
	assert!(resumed.was_resumed && resumed.session.info.readonly);

	// Started writable: resuming with the flag makes it read-only from then on.
	let writable = initialized_named_session("core-init-writable").await;
	assert!(!writable.session.info.readonly);
	let params = SessionInitParams::new(&config, "assistant")
		.with_name("core-init-writable".to_string())
		.with_readonly(true);
	let mut flagged = ChatSession::initialize(params).await.expect("resume with the flag");
	assert!(flagged.session.info.readonly);
	flagged.save().unwrap();
	let params = SessionInitParams::new(&config, "assistant").with_name("core-init-writable".to_string());
	let again = ChatSession::initialize(params)
		.await
		.expect("resume again without the flag");
	assert!(
		again.session.info.readonly,
		"the flag stays for the life of the session"
	);
}

#[serial_test::serial]
#[tokio::test]
async fn fresh_bound_tap_cannot_claim_an_existing_named_transcript() {
	let _data = SharedDataDir::new();
	let taken = crate::session::tap_runs::generate_id("developer").unwrap();
	let first = initialized_named_session(&taken).await;
	let file = first.session.session_file.unwrap();
	let before = std::fs::read(&file).unwrap();
	let mut config = test_config();
	config.bound_tap_run = true;
	assert!(
		ChatSession::initialize(SessionInitParams::new(&config, "assistant").with_name(taken.clone()))
			.await
			.is_err()
	);
	assert_eq!(std::fs::read(file).unwrap(), before);
	// A lost counter starts over; the generator skips the transcript already named so.
	let counter = crate::directories::get_sessions_dir()
		.unwrap()
		.join("handles")
		.join("global")
		.join("run");
	std::fs::remove_file(counter).unwrap();
	let id = crate::session::tap_runs::generate_id("developer").unwrap();
	assert_ne!(id, taken);
	assert_eq!(
		octolib::utils::scoped_id::strip_name(&id),
		Some("tap-developer"),
		"{id}"
	);
	let fresh = ChatSession::initialize(SessionInitParams::new(&config, "assistant").with_name(id.clone()))
		.await
		.unwrap();
	assert!(!fresh.was_resumed);
	let resumed = ChatSession::initialize(
		SessionInitParams::new(&config, "assistant")
			.with_name(id.clone())
			.with_resume(id),
	)
	.await
	.unwrap();
	assert!(resumed.was_resumed);
}

#[serial_test::serial]
#[tokio::test]
async fn bound_tap_resume_uses_current_tag_model() {
	let _data = SharedDataDir::new();
	let tag = "octomind:review";
	let id = crate::session::tap_runs::generate_id(tag).unwrap();
	let manifest = crate::agent::manifest::Manifest::create(
		tag.into(),
		"Review changes",
		"Review the changes.",
		Some("ollama:manifest"),
		&Default::default(),
	)
	.unwrap();
	manifest.pin(&id).unwrap();

	let mut base = test_config();
	let args = crate::acp::AcpArgs {
		tag: Some(tag.into()),
		name: Some(id.clone()),
		resume: Some(id.clone()),
		resume_recent: false,
		model: None,
		effort: None,
		sandbox: false,
		readonly: true,
		copy: false,
		bound_tap: true,
	};
	let (config, role, _) = crate::acp::resolve_role(&args, &base).await.unwrap();
	let mut session = ChatSession::initialize(
		SessionInitParams::new(&config, &role)
			.with_name(id.clone())
			.with_model("ollama:saved".into())
			.with_readonly(true),
	)
	.await
	.unwrap();
	session.add_user_message("review the changes").unwrap();
	session.save().unwrap();

	for (key, configured, bound, explicit, expected) in [
		("octomind", None, true, None, "ollama:saved"),
		("octomind", Some("ollama:first"), false, None, "ollama:saved"),
		("octomind", Some("ollama:first"), true, None, "ollama:first"),
		(tag, Some("ollama:second"), true, None, "ollama:second"),
		(tag, Some("ollama:second"), true, Some("ollama:call"), "ollama:call"),
		(tag, Some("ollama:second"), true, None, "ollama:second"),
	] {
		if let Some(model) = configured {
			base.taps.insert(key.into(), model.into());
		}
		let (mut config, role, _) = crate::acp::resolve_role(&args, &base).await.unwrap();
		assert_eq!(config.tap_manifest.as_ref().unwrap().raw, manifest.raw);
		assert_eq!(config.authored_grants.as_ref(), Some(&Default::default()));
		config.bound_tap_run = bound;
		let mut params = SessionInitParams::new(&config, &role).with_resume(id.clone());
		if let Some(model) = explicit {
			params = params.with_model(model.into());
		}
		let mut resumed = ChatSession::initialize(params).await.unwrap();
		assert!(resumed.was_resumed && resumed.session.info.readonly);
		assert_eq!(resumed.role, tag);
		assert_eq!(resumed.session.info.role, tag);
		assert_eq!(resumed.model, expected);
		assert_eq!(resumed.session.info.model, expected);
		resumed.save().unwrap();
	}
}

#[serial_test::serial]
#[tokio::test]
async fn initialize_applies_schema_on_new_and_resumed_sessions() {
	let _data = SharedDataDir::new();
	let config = test_config();
	let schema = serde_json::json!({"type": "object", "properties": {"ok": {"type": "boolean"}}});

	let mut created = ChatSession::initialize(
		SessionInitParams::new(&config, "assistant")
			.with_name("core-init-schema".to_string())
			.with_schema(schema.clone()),
	)
	.await
	.expect("create session with schema");
	assert_eq!(created.schema.as_ref(), Some(&schema));
	created.add_user_message("check").unwrap();
	created.save().unwrap();

	let resumed = ChatSession::initialize(
		SessionInitParams::new(&config, "assistant")
			.with_name("core-init-schema".to_string())
			.with_schema(schema.clone()),
	)
	.await
	.expect("resume session with schema");
	assert!(resumed.was_resumed);
	assert_eq!(resumed.schema.as_ref(), Some(&schema));
}

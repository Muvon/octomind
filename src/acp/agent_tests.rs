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
use crate::protocol::{
	AssistantPayload, CostPayload, McpNotificationPayload, ThinkingPayload, ToolResultPayload, ToolUsePayload,
};
use crate::session::chat::test_support::EnvGuard;
use agent_client_protocol::v1::schema::{
	AudioContent, ClientCapabilities, ElicitationAcceptAction, ElicitationContentValue, ElicitationFormCapabilities,
	ElicitationMode, ElicitationScope, ElicitationUrlCapabilities, EmbeddedResource, ImageContent, McpServerHttp,
	McpServerSse, McpServerStdio, ResourceLink, TextResourceContents,
};

fn progress(tool_id: Option<&str>) -> ServerMessage {
	ServerMessage::McpNotification(McpNotificationPayload {
		server: "octofs".to_string(),
		method: "notifications/progress".to_string(),
		params: serde_json::json!({
			"progressToken": 1,
			"progress": 3.0,
			"message": "command still running"
		}),
		tool_id: tool_id.map(str::to_string),
	})
}

#[test]
fn progress_patches_the_tool_call_it_belongs_to() {
	let update =
		translate_server_message_to_acp(progress(Some("call-1"))).expect("progress with a tool id is forwarded");
	match update {
		SessionUpdate::ToolCallUpdate(upd) => {
			assert_eq!(&*upd.tool_call_id.0, "call-1");
			assert_eq!(upd.fields.title.as_deref(), Some("[octofs] command still running"));
			// Liveness is not completion — status must stay untouched.
			assert!(upd.fields.status.is_none());
		}
		other => panic!("expected a tool call update, got {other:?}"),
	}
}

/// The tool call an ACP client receives for one tool use.
fn tool_call(tool: &str, params: serde_json::Value, session_id: &str) -> ToolCall {
	let update = translate_server_message_to_acp(ServerMessage::ToolUse(ToolUsePayload {
		tool: tool.to_string(),
		tool_id: "call-1".to_string(),
		server: "octofs".to_string(),
		params,
		session_id: session_id.to_string(),
	}))
	.expect("a tool use is forwarded");
	match update {
		SessionUpdate::ToolCall(call) => call,
		other => panic!("expected a tool call, got {other:?}"),
	}
}

fn diff(path: impl Into<PathBuf>, old_text: &str, new_text: &str) -> ToolCallContent {
	ToolCallContent::Diff(Diff::new(path, new_text).old_text(old_text.to_string()))
}

/// A tool whose `readOnlyHint` is false and whose `command` selects an operation.
fn register_editor(tool: &str) {
	crate::mcp::tool_shape::register_tool_read_only_hint(tool, Some(false));
	crate::mcp::tool_shape::register_tool_command_shape(tool, false);
}

// No session in these tests registers a working directory unless it says so,
// so the paths come back as the tool received them.
const NO_WORKDIR_SESSION: &str = "acpTestsNoWorkdir";

#[test]
fn read_call_reports_kind_file_and_line() {
	crate::mcp::tool_shape::register_tool_read_only_hint("acpTestsReader", Some(true));

	let call = tool_call(
		"acpTestsReader",
		serde_json::json!({"path": "src/main.rs", "line": 42}),
		NO_WORKDIR_SESSION,
	);

	assert_eq!(call.kind, ToolKind::Read);
	assert_eq!(call.locations, vec![ToolCallLocation::new("src/main.rs").line(42u32)]);
	assert!(call.content.is_empty(), "a read changes nothing");
}

#[test]
fn edit_call_reports_kind_file_and_diff() {
	register_editor("acpTestsEditor");

	let call = tool_call(
		"acpTestsEditor",
		serde_json::json!({"command": "str_replace", "path": "src/lib.rs", "old_str": "old", "new_str": "new"}),
		NO_WORKDIR_SESSION,
	);

	assert_eq!(call.kind, ToolKind::Edit);
	assert_eq!(call.locations, vec![ToolCallLocation::new("src/lib.rs")]);
	assert_eq!(call.content, vec![diff("src/lib.rs", "old", "new")]);
}

#[test]
fn edit_list_reports_one_diff_per_item() {
	register_editor("acpTestsListEditor");

	let call = tool_call(
		"acpTestsListEditor",
		serde_json::json!({
			"path": "a.rs",
			"edits": [
				{"old_str": "1", "new_str": "2"},
				{"path": "b.rs", "old_str": "3", "new_str": ""}
			]
		}),
		NO_WORKDIR_SESSION,
	);

	assert_eq!(
		call.content,
		vec![diff("a.rs", "1", "2"), diff("b.rs", "3", "")],
		"an item without a path uses the call's; an empty replacement is a deletion"
	);
}

#[test]
fn edit_list_without_top_level_path_reports_locations_and_diffs() {
	register_editor("acpTestsItemPathEditor");

	let call = tool_call(
		"acpTestsItemPathEditor",
		serde_json::json!({
			"edits": [
				{"path": "a.rs", "old_str": "x", "new_str": "y"},
				{"path": "a.rs", "old_str": "1", "new_str": "2"},
				{"path": "b.rs", "old_str": "3", "new_str": ""}
			]
		}),
		NO_WORKDIR_SESSION,
	);

	assert_eq!(
		call.kind,
		ToolKind::Edit,
		"a write naming files in its edit items is an edit"
	);
	assert_eq!(
		call.locations,
		vec![ToolCallLocation::new("a.rs"), ToolCallLocation::new("b.rs")],
		"item paths are collected and de-duplicated"
	);
	assert_eq!(
		call.content,
		vec![diff("a.rs", "x", "y"), diff("a.rs", "1", "2"), diff("b.rs", "3", "")]
	);
}

#[test]
fn edit_without_old_text_reports_no_diff() {
	register_editor("acpTestsWholeFileWriter");

	let call = tool_call(
		"acpTestsWholeFileWriter",
		serde_json::json!({"path": "a.rs", "content": "whole file", "operations": [{"start": 1, "content": "x"}]}),
		NO_WORKDIR_SESSION,
	);

	assert_eq!(call.kind, ToolKind::Edit);
	assert!(
		call.content.is_empty(),
		"a diff with no old text would show the file as new"
	);
}

#[test]
fn shell_call_is_an_execute_with_no_file() {
	crate::mcp::tool_shape::register_tool_read_only_hint("acpTestsRunner", Some(false));
	crate::mcp::tool_shape::register_tool_command_shape("acpTestsRunner", true);

	let call = tool_call(
		"acpTestsRunner",
		serde_json::json!({"command": "cargo test"}),
		NO_WORKDIR_SESSION,
	);

	assert_eq!(call.kind, ToolKind::Execute);
	assert!(call.locations.is_empty());
	assert!(call.content.is_empty());
}

#[test]
fn write_capable_call_that_names_no_file_is_not_an_edit() {
	crate::mcp::tool_shape::register_tool_read_only_hint("acpTestsSender", Some(false));

	let call = tool_call(
		"acpTestsSender",
		serde_json::json!({"message": "hi", "old_str": "a", "new_str": "b"}),
		NO_WORKDIR_SESSION,
	);
	assert_eq!(call.kind, ToolKind::Other);
	assert!(call.content.is_empty());

	let call = tool_call(
		"acpTestsNeverRegistered",
		serde_json::json!({"path": "a.rs"}),
		NO_WORKDIR_SESSION,
	);
	assert_eq!(call.kind, ToolKind::Other, "no metadata, no claim");
}

#[test]
fn relative_paths_resolve_against_the_session_workdir() {
	register_editor("acpTestsWorkdirEditor");
	let workdir = std::env::temp_dir().join("acpTestsWorkdir");
	let session_id = "acpTestsWorkdirSession".to_string();
	crate::session::context::set_session_workdir(&session_id, workdir.clone());
	let elsewhere = std::env::temp_dir().join("acpTestsElsewhere").join("b.rs");

	let call = tool_call(
		"acpTestsWorkdirEditor",
		serde_json::json!({
			"path": "src/lib.rs",
			"old_str": "old",
			"new_str": "new",
			"files": [elsewhere.to_str().expect("temp dir is UTF-8")]
		}),
		&session_id,
	);

	assert_eq!(
		call.locations,
		vec![
			ToolCallLocation::new(workdir.join("src/lib.rs")),
			ToolCallLocation::new(elsewhere)
		],
		"a relative path joins the workdir; an absolute one is kept"
	);
	assert_eq!(call.content, vec![diff(workdir.join("src/lib.rs"), "old", "new")]);
}

#[test]
fn tool_result_leaves_the_call_content_alone() {
	register_editor("acpTestsResultEditor");

	let update = translate_server_message_to_acp(ServerMessage::ToolResult(ToolResultPayload {
		tool: "acpTestsResultEditor".to_string(),
		tool_id: "call-1".to_string(),
		server: "octofs".to_string(),
		content: r#"{"path":"src/lib.rs"}"#.to_string(),
		success: true,
		session_id: NO_WORKDIR_SESSION.to_string(),
	}))
	.expect("a tool result is forwarded");

	match update {
		SessionUpdate::ToolCallUpdate(upd) => {
			assert_eq!(upd.fields.status, Some(ToolCallStatus::Completed));
			// An update's content replaces the call's, so sending any would drop the diff.
			assert_eq!(upd.fields.content, None);
		}
		other => panic!("expected a tool call update, got {other:?}"),
	}
}

#[test]
fn progress_without_a_tool_call_is_dropped() {
	// ACP has no session-level progress surface, so an unattributable beat has
	// nowhere to go — better dropped than rendered as agent output.
	assert!(translate_server_message_to_acp(progress(None)).is_none());
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn graceful_shutdown_waits_for_pending_work_in_every_session() {
	let config: Config = toml::from_str(&crate::config::template_with_assistant_role::template_with_assistant_role())
		.expect("default config parses");
	let agent = Rc::new(OctomindAgent::new(config, "assistant".into(), Default::default()));
	let idle_session = "acp-idle-session".to_string();
	let busy_session = "acp-busy-session".to_string();

	agent.sessions.borrow_mut().insert(
		idle_session.clone(),
		(ChatSession::for_tests(Vec::new()), PathBuf::new()),
	);
	agent.sessions.borrow_mut().insert(
		busy_session.clone(),
		(ChatSession::for_tests(Vec::new()), PathBuf::new()),
	);

	for session_id in [&idle_session, &busy_session] {
		crate::session::context::with_session_id(session_id.clone(), async {
			crate::session::context::init_session_services("assistant", Default::default());
		})
		.await;
	}
	crate::session::background_jobs::register_for_session(
		&busy_session,
		"test-mcp",
		"job://coverage",
		"cargo test --workspace",
	);

	let waiter = agent.wait_until_idle();
	tokio::pin!(waiter);
	assert!(
		tokio::time::timeout(std::time::Duration::from_millis(20), waiter.as_mut())
			.await
			.is_err(),
		"one busy session must hold ACP open"
	);

	assert!(crate::session::background_jobs::complete_for_session(
		&busy_session,
		"job://coverage",
		"status: exited with code 0"
	));
	agent.idle_notify.notify_waiters();
	tokio::time::timeout(std::time::Duration::from_secs(1), waiter)
		.await
		.expect("idle transition wakes graceful shutdown");

	crate::session::context::cleanup_session(&idle_session);
	crate::session::context::cleanup_session(&busy_session);
}

// ---- translate: assistant / thinking / tool lifecycle ----

#[test]
fn assistant_message_translates_to_agent_message_chunk() {
	let update = translate_server_message_to_acp(ServerMessage::Assistant(AssistantPayload {
		content: "hello".to_string(),
		session_id: "s".to_string(),
		step: None,
	}))
	.expect("assistant text maps to an ACP update");
	match update {
		SessionUpdate::AgentMessageChunk(chunk) => match chunk.content {
			ContentBlock::Text(t) => assert_eq!(t.text, "hello"),
			other => panic!("expected a text block, got {other:?}"),
		},
		other => panic!("expected an agent message chunk, got {other:?}"),
	}
}

#[test]
fn thinking_message_translates_to_agent_thought_chunk() {
	let update = translate_server_message_to_acp(ServerMessage::Thinking(ThinkingPayload {
		content: "reasoning".to_string(),
		session_id: "s".to_string(),
	}))
	.expect("thinking text maps to an ACP update");
	match update {
		SessionUpdate::AgentThoughtChunk(chunk) => match chunk.content {
			ContentBlock::Text(t) => assert_eq!(t.text, "reasoning"),
			other => panic!("expected a text block, got {other:?}"),
		},
		other => panic!("expected an agent thought chunk, got {other:?}"),
	}
}

#[test]
fn tool_use_translates_to_an_in_progress_tool_call_with_raw_input() {
	let update = translate_server_message_to_acp(ServerMessage::ToolUse(ToolUsePayload {
		tool: "search".to_string(),
		tool_id: "call-1".to_string(),
		server: "octofs".to_string(),
		params: serde_json::json!({"query": "rust"}),
		session_id: "s".to_string(),
	}))
	.expect("tool use maps to an ACP tool call");
	match update {
		SessionUpdate::ToolCall(call) => {
			assert_eq!(&*call.tool_call_id.0, "call-1");
			assert_eq!(call.title, "search");
			assert_eq!(call.status, ToolCallStatus::InProgress);
			assert_eq!(call.raw_input, Some(serde_json::json!({"query": "rust"})));
		}
		other => panic!("expected a tool call, got {other:?}"),
	}
}

#[test]
fn successful_tool_result_restores_title_and_parses_json_output() {
	let update = translate_server_message_to_acp(ServerMessage::ToolResult(ToolResultPayload {
		tool: "search".to_string(),
		tool_id: "call-1".to_string(),
		server: "octofs".to_string(),
		content: r#"{"hits": 2}"#.to_string(),
		success: true,
		session_id: "s".to_string(),
	}))
	.expect("tool result maps to an ACP update");
	match update {
		SessionUpdate::ToolCallUpdate(upd) => {
			assert_eq!(upd.fields.status, Some(ToolCallStatus::Completed));
			assert_eq!(upd.fields.title.as_deref(), Some("search"));
			assert_eq!(upd.fields.raw_output, Some(serde_json::json!({"hits": 2})));
		}
		other => panic!("expected a tool call update, got {other:?}"),
	}
}

#[test]
fn failed_tool_result_marks_failed_and_falls_back_to_string_output() {
	let update = translate_server_message_to_acp(ServerMessage::ToolResult(ToolResultPayload {
		tool: "search".to_string(),
		tool_id: "call-2".to_string(),
		server: "octofs".to_string(),
		content: "not json".to_string(),
		success: false,
		session_id: "s".to_string(),
	}))
	.expect("failed tool result still maps to an ACP update");
	match update {
		SessionUpdate::ToolCallUpdate(upd) => {
			assert_eq!(upd.fields.status, Some(ToolCallStatus::Failed));
			assert_eq!(upd.fields.title.as_deref(), Some("search"));
			assert_eq!(upd.fields.raw_output, Some(serde_json::json!("not json")));
		}
		other => panic!("expected a tool call update, got {other:?}"),
	}
}

#[test]
fn config_reload_notification_is_a_session_scoped_thought() {
	let notice = reload_notification("s", "config reloaded; model: ollama:next".into());
	assert_eq!(notice.session_id.to_string(), "s");
	match notice.update {
		SessionUpdate::AgentThoughtChunk(chunk) => match chunk.content {
			ContentBlock::Text(text) => assert_eq!(text.text, "config reloaded; model: ollama:next\n"),
			other => panic!("expected text, got {other:?}"),
		},
		other => panic!("expected an agent thought, got {other:?}"),
	}
}

#[test]
fn messages_without_an_acp_equivalent_are_dropped() {
	// Cost is reported through a separate channel; status/skill have no
	// session-update shape — all must translate to None, never panic.
	assert!(translate_server_message_to_acp(ServerMessage::Cost(CostPayload {
		session_tokens: 10,
		session_cost: 0.1,
		input_tokens: 5,
		output_tokens: 5,
		cache_read_tokens: 0,
		cache_write_tokens: 0,
		reasoning_tokens: 0,
		aux_input_tokens: 0,
		aux_output_tokens: 0,
		aux_cost: 0.0,
		unpriced: false,
		supervisor_accounting: Default::default(),
		session_id: "s".to_string(),
		pending_work: false,
		cancelled: false,
		end_reason: None,
		request_id: None,
	}))
	.is_none());
	assert!(translate_server_message_to_acp(ServerMessage::status("hi".to_string(), None)).is_none());
	assert!(translate_server_message_to_acp(ServerMessage::skill(
		"activate",
		"rust",
		Some("file(Cargo.toml)".to_string()),
		"s",
	))
	.is_none());
}

// ---- available commands ----

#[test]
fn available_commands_are_advertised_without_leading_slash() {
	let commands = build_available_commands();
	assert!(!commands.is_empty());

	let mut names: Vec<&str> = commands.iter().map(|c| c.name.as_str()).collect();
	for name in &names {
		assert!(!name.starts_with('/'), "clients prepend the slash themselves: {name}");
	}
	let mut sorted = names.clone();
	sorted.sort();
	sorted.dedup();
	assert_eq!(sorted.len(), names.len(), "command names must be unique");
	names.sort();
	assert!(names.contains(&"done"), "done must be advertised");
	assert!(names.contains(&"help"), "help must be advertised");

	for command in &commands {
		assert!(!command.description.is_empty(), "{} needs a description", command.name);
	}
	// Input hints are attached where a command takes arguments.
	assert!(commands.iter().any(|c| c.name == "model" && c.input.is_some()));

	// Advertising a command the dispatcher does not route leaves the client
	// holding a name that answers "not supported" — keep the two in lockstep.
	let routable: Vec<&str> = crate::session::chat::COMMANDS.to_vec();
	for command in &commands {
		let with_slash = format!("/{}", command.name);
		assert!(
			routable.contains(&with_slash.as_str()),
			"{} is advertised but not in COMMANDS, so process_command would not route it",
			command.name
		);
	}

	// The commands the issue called out as missing must all be advertised now.
	for expected in ["reply", "new", "rename", "status", "share", "analyze"] {
		assert!(
			names.contains(&expected),
			"{expected} is routed by process_command and must be advertised"
		);
	}

	// And the two that are not routed must be gone.
	assert!(
		!names.contains(&"session"),
		"`session` is not routed, so it must not be advertised"
	);
	assert!(
		!names.contains(&"agents"),
		"`agents` is not routed, so it must not be advertised"
	);
}

// ---- agent construction, session locks, one-shot args ----

fn template_config() -> Config {
	let mut config: Config =
		toml::from_str(&crate::config::template_with_assistant_role::template_with_assistant_role())
			.expect("parse default config template");
	config.build_role_map();
	config
}

fn agent_with(options: crate::acp::AcpRunOptions) -> Rc<OctomindAgent> {
	Rc::new(OctomindAgent::new(template_config(), "assistant".to_string(), options))
}

#[test]
fn session_lock_is_shared_per_session_id() {
	let agent = agent_with(Default::default());
	let a = agent.session_lock("s");
	let b = agent.session_lock("s");
	assert!(Rc::ptr_eq(&a, &b), "same session must reuse its lock");

	let other = agent.session_lock("other");
	assert!(!Rc::ptr_eq(&a, &other), "different sessions must not share a lock");
}

#[test]
fn new_session_args_consume_one_shot_overrides_once() {
	let agent = agent_with(crate::acp::AcpRunOptions {
		name: Some("named".to_string()),
		resume: Some("old".to_string()),
		resume_recent: true,
		model: Some("openai:gpt-5".to_string()),
		reasoning_effort: Some(crate::config::ReasoningEffortConfig::High),
		deps: Default::default(),
		startup_error: None,
		mode: Default::default(),
	});

	let first = agent.build_new_session_args();
	assert_eq!(first.name.as_deref(), Some("named"));
	assert_eq!(first.resume.as_deref(), Some("old"));
	assert!(first.resume_recent);
	assert_eq!(first.model.as_deref(), Some("openai:gpt-5"));
	assert_eq!(first.reasoning_effort, Some(crate::config::ReasoningEffortConfig::High));
	assert_eq!(first.role, "assistant");
	assert_eq!(first.mode, "websocket");

	// The one-shot values are consumed; model and effort persist for every session.
	let second = agent.build_new_session_args();
	assert_eq!(second.name, None);
	assert_eq!(second.resume, None);
	assert!(!second.resume_recent);
	assert_eq!(second.model.as_deref(), Some("openai:gpt-5"));
	assert_eq!(
		second.reasoning_effort,
		Some(crate::config::ReasoningEffortConfig::High)
	);
}

#[test]
fn load_session_args_resume_by_id_and_apply_sticky_overrides() {
	let agent = agent_with(crate::acp::AcpRunOptions {
		model: Some("openai:gpt-5".to_string()),
		..Default::default()
	});

	let args = agent.build_load_session_args("sid-9".to_string());
	assert_eq!(args.resume.as_deref(), Some("sid-9"));
	assert_eq!(args.name, None, "load_session never consumes the new-session name");
	assert_eq!(args.model.as_deref(), Some("openai:gpt-5"));
	assert_eq!(args.role, "assistant");
}

// ---- build_config_with_injected_servers ----

#[test]
fn injected_servers_merge_stdio_and_http_but_skip_sse_and_duplicates() {
	let base = template_config();
	let servers = vec![
		McpServer::Stdio(McpServerStdio::new("injected-stdio", "/usr/local/bin/fs").args(vec!["--stdio".to_string()])),
		McpServer::Http(McpServerHttp::new("injected-http", "https://mcp.example.com/rpc")),
		McpServer::Sse(McpServerSse::new("injected-sse", "https://mcp.example.com/sse")),
	];

	let merged = build_config_with_injected_servers(&base, "assistant", &servers);
	assert!(
		merged.mcp.servers.iter().any(|s| s.name() == "injected-stdio"),
		"stdio server must be merged"
	);
	assert!(
		merged.mcp.servers.iter().any(|s| s.name() == "injected-http"),
		"http server must be merged"
	);
	assert!(
		!merged.mcp.servers.iter().any(|s| s.name() == "injected-sse"),
		"SSE transport is unsupported and must be skipped"
	);

	// The same server injected twice is not duplicated.
	let again = build_config_with_injected_servers(&merged, "assistant", &servers);
	assert_eq!(
		again
			.mcp
			.servers
			.iter()
			.filter(|s| s.name() == "injected-stdio")
			.count(),
		1,
		"duplicate injection must not add a second entry"
	);

	// The base config is never mutated — injection is scoped to the snapshot.
	assert!(!base.mcp.servers.iter().any(|s| s.name() == "injected-stdio"));
}

// ---- prompt / cancel / initialize / authenticate / ext_method ----

#[tokio::test]
async fn prompt_with_no_content_ends_the_turn_without_touching_sessions() {
	let agent = agent_with(Default::default());
	let response = agent
		.prompt(PromptRequest::new("no-such-session".to_string(), vec!["".into()]))
		.await
		.expect("empty input short-circuits before session lookup");
	assert!(matches!(response.stop_reason, StopReason::EndTurn));
}

#[tokio::test]
async fn prompt_for_an_unknown_session_is_invalid_params() {
	let agent = agent_with(Default::default());
	let err = agent
		.prompt(PromptRequest::new("no-such-session".to_string(), vec!["hello".into()]))
		.await
		.expect_err("a prompt for a missing session must fail, not hang");
	let detail = err.data.as_ref().and_then(|d| d.as_str()).unwrap_or_default();
	assert!(detail.contains("session not found"), "got: {detail}");
}

#[tokio::test]
async fn prompt_with_image_only_content_still_routes_to_the_session_lookup() {
	let agent = agent_with(Default::default());
	let blocks = vec![ContentBlock::Image(ImageContent::new("ZmFrZQ==", "image/png"))];
	let err = agent
		.prompt(PromptRequest::new("no-such-session".to_string(), blocks))
		.await
		.expect_err("image-only prompts proceed to the session pipeline");
	let detail = err.data.as_ref().and_then(|d| d.as_str()).unwrap_or_default();
	assert!(detail.contains("session not found"), "got: {detail}");
}

#[tokio::test]
async fn prompt_with_mixed_content_for_an_unknown_session_is_invalid_params() {
	let agent = agent_with(Default::default());
	let video = ContentBlock::Resource(EmbeddedResource::new(EmbeddedResourceResource::BlobResourceContents(
		BlobResourceContents::new("ZmFrZQ==", "file://clip.mp4").mime_type("video/mp4"),
	)));
	let blocks = vec![
		video,
		ContentBlock::Audio(AudioContent::new("ZmFrZQ==", "audio/mp3")),
		ContentBlock::ResourceLink(ResourceLink::new("doc", "file://doc.md")),
		"hi".into(),
	];
	let err = agent
		.prompt(PromptRequest::new("no-such-session".to_string(), blocks))
		.await
		.expect_err("mixed content proceeds to the session pipeline");
	let detail = err.data.as_ref().and_then(|d| d.as_str()).unwrap_or_default();
	assert!(detail.contains("session not found"), "got: {detail}");
}

fn text_resource(uri: &str, text: &str) -> ContentBlock {
	ContentBlock::Resource(EmbeddedResource::new(EmbeddedResourceResource::TextResourceContents(
		TextResourceContents::new(text, uri),
	)))
}

fn video_resource(data: &str) -> ContentBlock {
	ContentBlock::Resource(EmbeddedResource::new(EmbeddedResourceResource::BlobResourceContents(
		BlobResourceContents::new(data, "file:///clip.mp4").mime_type("video/mp4"),
	)))
}

#[tokio::test]
async fn prompt_mapping_keeps_text_resources_in_order_and_all_media() {
	let blocks = vec![
		"before".into(),
		ContentBlock::Image(ImageContent::new("aW1hZ2Ux", "image/png")),
		text_resource("file:///src/main.rs", "fn main() {}"),
		video_resource("dmlkZW8x"),
		ContentBlock::Audio(AudioContent::new("YXVkaW8=", "audio/wav")),
		ContentBlock::Resource(EmbeddedResource::new(EmbeddedResourceResource::BlobResourceContents(
			BlobResourceContents::new("YmluYXJ5", "file:///data.bin").mime_type("application/octet-stream"),
		))),
		ContentBlock::Image(ImageContent::new("aW1hZ2Uy", "image/jpeg")),
		video_resource("dmlkZW8y"),
		"after".into(),
	];
	let input = map_prompt_content(&blocks, Path::new("."), 1024).await;
	assert_eq!(
		input.text,
		"before\nResource: file:///src/main.rs\n```\nfn main() {}\n```\nafter"
	);
	assert_eq!(input.images.len(), 2);
	assert_eq!(input.images[1].media_type, "image/jpeg");
	assert!(matches!(&input.images[1].data, crate::session::image::ImageData::Base64(data) if data == "aW1hZ2Uy"));
	assert_eq!(input.videos.len(), 2);
	assert!(matches!(&input.videos[1].data, crate::session::video::VideoData::Base64(data) if data == "dmlkZW8y"));
}

#[tokio::test]
async fn prompt_resource_budget_is_shared_across_resources_and_spares_prompt_text() {
	let budget = crate::session::estimate_tokens("alpha beta") + 1;
	let input = map_prompt_content(
		&[
			text_resource("first", "alpha beta"),
			text_resource("second", "gamma delta epsilon zeta eta theta"),
			"ordinary prompt text is not truncated".into(),
		],
		Path::new("."),
		budget,
	)
	.await;
	assert!(input
		.text
		.contains("Resource: first\n```\nalpha beta\n```\nResource: second"));
	assert!(
		!input.text.contains("theta"),
		"the second resource only gets what the first left"
	);
	assert!(input.text.contains("mcp_response_tokens_threshold reached"));
	assert!(input.text.ends_with("ordinary prompt text is not truncated"));
}

#[tokio::test]
async fn prompt_resource_fences_outlast_fences_inside_the_resource() {
	let input = map_prompt_content(&[text_resource("first", "```")], Path::new("."), 1024).await;
	assert_eq!(input.text, "Resource: first\n````\n```\n````");
}

#[tokio::test]
async fn a_zero_token_threshold_leaves_resource_text_uncapped_like_tool_results() {
	let input = map_prompt_content(&[text_resource("open", "secret")], Path::new("."), 0).await;
	assert_eq!(input.text, "Resource: open\n```\nsecret\n```");
}

#[tokio::test]
async fn prompt_file_links_are_decoded_and_confined_to_the_session_cwd() {
	let temp = tempfile::tempdir().expect("temp directory");
	let root = temp.path().join("project");
	std::fs::create_dir(&root).expect("create project");
	let file = root.join("hello 世界.txt");
	std::fs::write(&file, "linked contents").expect("write resource");
	let outside = temp.path().join("outside.txt");
	std::fs::write(&outside, "MUST-NOT-APPEAR").expect("write outside resource");
	let inside_uri = url::Url::from_file_path(&file).expect("file URI").to_string();
	let outside_uri = url::Url::from_file_path(&outside).expect("outside URI").to_string();
	let traversal = format!(
		"{}../outside.txt",
		url::Url::from_directory_path(&root).expect("root URI")
	);
	let blocks = vec![
		ContentBlock::ResourceLink(ResourceLink::new("inside", inside_uri.clone())),
		ContentBlock::ResourceLink(ResourceLink::new("outside", outside_uri)),
		ContentBlock::ResourceLink(ResourceLink::new("traversal", traversal)),
	];
	let input = map_prompt_content(&blocks, &root, 1024).await;
	assert!(input
		.text
		.contains(&format!("Resource: {inside_uri}\n```\nlinked contents\n```")));
	assert_eq!(input.text.matches("outside the session working directory").count(), 2);
	assert!(!input.text.contains("MUST-NOT-APPEAR"));
}

#[tokio::test]
async fn prompt_file_links_share_the_embedded_text_budget() {
	let root = tempfile::tempdir().expect("temp directory");
	let file = root.path().join("large.txt");
	std::fs::write(&file, "word ".repeat(10_000)).expect("write resource");
	let uri = url::Url::from_file_path(&file).expect("file URI").to_string();
	let budget = 50;
	let input = map_prompt_content(
		&[
			text_resource("first", "abc"),
			ContentBlock::ResourceLink(ResourceLink::new("large", uri)),
		],
		root.path(),
		budget,
	)
	.await;
	assert!(input.text.contains("mcp_response_tokens_threshold reached"));
	assert!(
		input.text.matches("word").count() < budget,
		"the linked file is cut to the budget left by the embedded resource"
	);
}

#[tokio::test]
async fn prompt_file_link_errors_produce_notes_instead_of_silent_drops() {
	let root = tempfile::tempdir().expect("temp directory");
	let binary = root.path().join("binary");
	std::fs::write(&binary, [0xff, 0xfe]).expect("write binary");
	for uri in [
		"https://example.com/never-fetched".to_string(),
		"file://remote-host/share/file.txt".to_string(),
		"not a URI".to_string(),
		url::Url::from_file_path(&binary).expect("binary URI").to_string(),
		url::Url::from_file_path(root.path().join("missing"))
			.expect("missing URI")
			.to_string(),
		url::Url::from_directory_path(root.path())
			.expect("directory URI")
			.to_string(),
	] {
		let input = map_prompt_content(
			&[ContentBlock::ResourceLink(ResourceLink::new("resource", uri.clone()))],
			root.path(),
			1024,
		)
		.await;
		assert!(input.text.contains(&uri), "missing URI in {}", input.text);
		assert!(
			input.text.contains("not included"),
			"missing error note in {}",
			input.text
		);
	}
}

// Unix symlinks do not need the elevated privileges required on Windows.
#[cfg(unix)]
#[tokio::test]
async fn prompt_file_link_symlinks_cannot_escape_the_session_cwd() {
	let temp = tempfile::tempdir().expect("temp directory");
	let root = temp.path().join("project");
	std::fs::create_dir(&root).expect("create project");
	let outside = temp.path().join("outside");
	std::fs::write(&outside, "MUST-NOT-APPEAR").expect("write outside");
	let link = root.join("link");
	std::os::unix::fs::symlink(&outside, &link).expect("create symlink");
	let uri = url::Url::from_file_path(&link).expect("link URI").to_string();
	let input = map_prompt_content(
		&[ContentBlock::ResourceLink(ResourceLink::new("link", uri))],
		&root,
		1024,
	)
	.await;
	assert!(input.text.contains("outside the session working directory"));
	assert!(!input.text.contains("MUST-NOT-APPEAR"));
}

#[tokio::test]
async fn cancel_for_an_unknown_session_is_acknowledged() {
	let agent = agent_with(Default::default());
	agent
		.cancel(CancelNotification::new("no-such-session".to_string()))
		.await
		.expect("cancelling an unknown session is a no-op, not an error");
}

#[tokio::test]
async fn initialize_advertises_agent_info_and_capabilities() {
	let agent = agent_with(Default::default());
	let request =
		InitializeRequest::new(ProtocolVersion::LATEST).client_info(Implementation::new("test-client", "1.0"));
	let response = agent.initialize(request).await.expect("initialize succeeds");
	assert_eq!(response.protocol_version, ProtocolVersion::LATEST);
	let info = response.agent_info.as_ref().expect("agent info advertised");
	assert_eq!(info.name, "octomind");
	assert!(response.agent_capabilities.load_session, "load_session is supported");
	// The ACP registry lists only agents that advertise an agent or terminal method.
	assert!(
		matches!(
			response.auth_methods.as_slice(),
			[AuthMethod::Agent(method)] if &*method.id.0 == LOGIN_AUTH_METHOD
		),
		"got: {:?}",
		response.auth_methods
	);
}

#[tokio::test]
async fn authenticate_rejects_an_unknown_method() {
	let agent = agent_with(Default::default());
	let err = agent
		.authenticate(AuthenticateRequest::new("local"))
		.await
		.expect_err("only the advertised method is accepted");
	assert!(
		err.code == agent_client_protocol::Error::invalid_params().code,
		"got: {}",
		err.code
	);
}
/// Signed out against the hosted gateway: the session still opens (octoweb drives
/// `/login` from inside one) and slash commands run, but a model-bound prompt
/// answers `auth_required` so editors offer the sign-in method.
#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn signed_out_sessions_open_but_model_prompts_ask_to_sign_in() {
	let _data = SharedDataDir::new();
	let _lock = ENV_LOCK.lock().await;
	let _env = EnvGuard::new(&[crate::account::HUB_KEY_ENV, crate::account::HUB_URL_ENV]);
	std::env::remove_var(crate::account::HUB_KEY_ENV);
	std::env::remove_var(crate::account::HUB_URL_ENV);
	let agent = Rc::new(OctomindAgent::new(
		acp_fake_config(),
		"assistant".to_string(),
		crate::acp::AcpRunOptions {
			model: Some("octohub:auto".to_string()),
			..Default::default()
		},
	));
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let session_id = agent
				.new_session(NewSessionRequest::new(cwd))
				.await
				.expect("a signed-out session still opens")
				.session_id
				.to_string();

			let err = agent
				.prompt(PromptRequest::new(session_id.clone(), vec!["hello".into()]))
				.await
				.expect_err("a model call needs a key");
			assert!(
				err.code == agent_client_protocol::Error::auth_required().code,
				"got: {}",
				err.code
			);
			assert!(
				agent.sessions.borrow().contains_key(&session_id),
				"the rejected prompt must hand the session back"
			);

			agent
				.prompt(PromptRequest::new(session_id.clone(), vec!["/help".into()]))
				.await
				.expect("slash commands never reach the model");
			context::cleanup_session(&session_id);
		})
		.await;
}

#[tokio::test]
async fn ext_method_rejects_foreign_namespaces() {
	let agent = agent_with(Default::default());
	let raw = serde_json::value::RawValue::from_string("{}".to_string()).expect("raw params");
	let request = ExtRequest::new("other/thing", std::sync::Arc::from(raw));
	let result = agent.ext_method(request).await;
	assert!(result.is_err(), "only the octomind/command namespace is handled");
}

// ---- record_telemetry ----

#[tokio::test]
#[serial_test::serial]
async fn record_telemetry_drains_sessions_without_panicking() {
	// Zero sessions: the loop body never runs.
	let empty = agent_with(Default::default());
	empty.record_telemetry();

	// One in-memory session: record_session is invoked per session.
	let with_session = agent_with(Default::default());
	with_session.sessions.borrow_mut().insert(
		"s1".to_string(),
		(
			ChatSession::for_tests(Vec::new()),
			std::env::current_dir().expect("cwd"),
		),
	);
	with_session.record_telemetry();
}

// ---- run_actor ----

#[tokio::test(flavor = "current_thread")]
async fn run_actor_dispatches_initialize_cancel_and_idle() {
	let agent = agent_with(Default::default());
	let (tx, rx) = mpsc::unbounded_channel();

	let local = tokio::task::LocalSet::new();
	local.spawn_local(run_actor(agent, rx));

	tokio::time::timeout(
		std::time::Duration::from_secs(5),
		local.run_until(async move {
			let (reply, rx_reply) = oneshot::channel();
			tx.send(Command::Initialize(
				Box::new(InitializeRequest::new(ProtocolVersion::LATEST)),
				reply,
			))
			.expect("actor alive");
			let response = rx_reply.await.expect("reply").expect("initialize ok");
			assert!(response.agent_info.is_some());

			let (reply, rx_reply) = oneshot::channel();
			tx.send(Command::Authenticate(AuthenticateRequest::new("local"), reply))
				.expect("actor alive");
			rx_reply
				.await
				.expect("reply")
				.expect_err("unknown auth method is rejected");

			// Cancel runs inline in the actor loop.
			tx.send(Command::Cancel(CancelNotification::new("ghost".to_string())))
				.expect("actor alive");

			let (reply, rx_reply) = oneshot::channel();
			tx.send(Command::WaitUntilIdle(reply)).expect("actor alive");
			rx_reply.await.expect("idle reply");

			drop(tx); // ends the actor loop
		}),
	)
	.await
	.expect("actor commands must complete within the timeout");

	tokio::time::timeout(std::time::Duration::from_secs(5), local)
		.await
		.expect("actor loop must stop after its sender is dropped");
}

#[tokio::test(flavor = "current_thread")]
async fn a_role_that_failed_to_start_still_initializes_and_refuses_sessions_with_the_reason() {
	let agent = agent_with(crate::acp::AcpRunOptions {
		startup_error: Some("Agent 'content:distributor' cannot start: Missing required values A, B".to_string()),
		..Default::default()
	});
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			agent
				.initialize(InitializeRequest::new(ProtocolVersion::LATEST))
				.await
				.expect("initialize must succeed so the client can read the reason");
			let new = agent
				.new_session(NewSessionRequest::new(cwd.clone()))
				.await
				.expect_err("a role that failed to start cannot open a session");
			let load = agent
				.load_session(LoadSessionRequest::new("any".to_string(), cwd))
				.await
				.expect_err("nor resume one");
			for err in [new, load] {
				let detail = err.data.as_ref().and_then(|d| d.as_str()).unwrap_or_default();
				assert_eq!(
					detail,
					"Agent 'content:distributor' cannot start: Missing required values A, B"
				);
			}
		})
		.await;
}

/// A dep script that adds a line to the file `runs` beside it each time it runs.
const COUNTED_DEP_SCRIPT: &str = "echo run >> \"$(dirname \"$0\")/runs\"\n";

/// An agent whose role requires the dep script `ztest/probe` of the tap in `tap_root`.
fn agent_requiring_dep(tap_root: &std::path::Path, script: &str) -> Rc<OctomindAgent> {
	let deps_dir = tap_root.join("deps").join("ztest");
	std::fs::create_dir_all(&deps_dir).expect("create deps dir");
	std::fs::write(deps_dir.join("probe.sh"), script).expect("write dep script");
	agent_with(crate::acp::AcpRunOptions {
		deps: crate::agent::deps::RoleDeps::grouped(vec![("ztest/probe".to_string(), tap_root.to_path_buf())]),
		..Default::default()
	})
}

/// How often the dep script of [`agent_requiring_dep`] has run.
fn dep_runs(tap_root: &std::path::Path) -> usize {
	std::fs::read_to_string(tap_root.join("deps").join("ztest").join("runs")).map_or(0, |runs| runs.lines().count())
}

/// An install can take minutes and a client waits 30 s for `initialize`, so the role's dep
/// scripts run with the first session request, which may take that long.
#[tokio::test(flavor = "current_thread")]
async fn a_dependency_install_waits_for_the_first_session_and_its_failure_refuses_that_session() {
	let tap = tempfile::tempdir().expect("tempdir");
	let agent = agent_requiring_dep(
		tap.path(),
		&format!("{COUNTED_DEP_SCRIPT}echo no network >&2\nexit 1\n"),
	);
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			agent
				.initialize(InitializeRequest::new(ProtocolVersion::LATEST))
				.await
				.expect("initialize is answered");
			assert_eq!(dep_runs(tap.path()), 0, "initialize must not wait for an install");

			let refused = agent
				.new_session(NewSessionRequest::new(cwd.clone()))
				.await
				.expect_err("a failed install refuses the session");
			let detail = refused.data.as_ref().and_then(|d| d.as_str()).unwrap_or_default();
			assert!(
				detail.starts_with("Agent 'assistant' cannot start: Dependency 'ztest/probe' failed"),
				"got: {detail}"
			);
			assert!(
				detail.contains("no network"),
				"the script's own words reach the client: {detail}"
			);
			assert_eq!(dep_runs(tap.path()), 1);

			agent
				.load_session(LoadSessionRequest::new("any".to_string(), cwd))
				.await
				.expect_err("the install still fails");
			assert_eq!(
				dep_runs(tap.path()),
				2,
				"a failed install is tried again by the next session request"
			);
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
async fn a_dependency_install_that_succeeded_is_not_run_again() {
	let tap = tempfile::tempdir().expect("tempdir");
	let agent = agent_requiring_dep(tap.path(), COUNTED_DEP_SCRIPT);

	agent.install_deps().await.expect("the install succeeds");
	agent.install_deps().await.expect("nothing is left to install");

	assert_eq!(dep_runs(tap.path()), 1);
}

// ---- full session lifecycle against the scripted provider ----

use std::time::Duration;

use crate::session::chat::test_support::{final_response, spawn_stub_with_status, ENV_LOCK};
use crate::session::context;
use crate::session::inbox::{push_inbox_message_for_session, InboxMessage, InboxSource};

/// Holds ENV_LOCK and points OLLAMA_API_URL at a scripted stub for the
/// duration of the test. Serial tests only — the env var is process-global.
struct StubEnv {
	_guard: tokio::sync::MutexGuard<'static, ()>,
}

impl StubEnv {
	async fn new(responses: Vec<serde_json::Value>) -> Self {
		Self::with_status(responses.into_iter().map(|r| (200u16, r)).collect()).await
	}

	async fn with_status(responses: Vec<(u16, serde_json::Value)>) -> Self {
		let guard = ENV_LOCK.lock().await;
		let url = spawn_stub_with_status(responses).await;
		std::env::set_var("OLLAMA_API_URL", &url);
		Self { _guard: guard }
	}
}

impl Drop for StubEnv {
	fn drop(&mut self) {
		std::env::remove_var("OLLAMA_API_URL");
	}
}

/// A stub that delays its response, so a prompt is genuinely in flight when
/// the client cancels.
async fn spawn_slow_stub(delay_ms: u64) -> String {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind slow stub");
	let addr = listener.local_addr().expect("addr");
	tokio::spawn(async move {
		while let Ok((mut sock, _)) = listener.accept().await {
			tokio::spawn(async move {
				use tokio::io::{AsyncReadExt, AsyncWriteExt};
				let mut buf = vec![0u8; 65536];
				let mut total = 0usize;
				loop {
					if total >= buf.len() {
						return;
					}
					let n = sock.read(&mut buf[total..]).await.unwrap_or(0);
					if n == 0 {
						return;
					}
					total += n;
					let head_end = buf[..total].windows(4).position(|w| w == b"\r\n\r\n");
					let Some(head_end) = head_end else {
						continue;
					};
					let head = String::from_utf8_lossy(&buf[..total]).to_string();
					let content_length = head
						.split("content-length:")
						.nth(1)
						.and_then(|s| s.split(['\r', '\n']).next())
						.and_then(|s| s.trim().parse::<usize>().ok())
						.unwrap_or(0);
					let body_start = head_end + 4;
					while total - body_start < content_length {
						let n = sock.read(&mut buf[total..]).await.unwrap_or(0);
						if n == 0 {
							break;
						}
						total += n;
					}
					break;
				}
				tokio::time::sleep(Duration::from_millis(delay_ms)).await;
				let body = final_response("SLOW-TURN").to_string();
				let response = format!(
					"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
					body.len(),
					body
				);
				let _ = sock.write_all(response.as_bytes()).await;
				let _ = sock.shutdown().await;
			});
		}
	});
	format!("http://{addr}/v1/chat/completions")
}

fn acp_fake_config() -> Config {
	let mut config = template_config();
	config.model = "ollama:fake-model".to_string();
	config.compression.model.model = Some("ollama:fake-model".to_string());
	config
}

fn acp_agent() -> Rc<OctomindAgent> {
	acp_agent_with_config(acp_fake_config())
}

fn acp_agent_with_config(config: Config) -> Rc<OctomindAgent> {
	Rc::new(OctomindAgent::new(config, "assistant".to_string(), Default::default()))
}

fn msg(role: &str, content: &str) -> crate::session::Message {
	crate::session::Session::build_message(role, content)
}

fn compressible_session() -> ChatSession {
	let mut session = ChatSession::for_tests(vec![
		msg("system", "You are a helpful assistant."),
		msg("user", "build the frobnicator widget"),
		msg("assistant", "starting on the widget now"),
		msg("user", "make sure it compiles"),
		msg("assistant", "phase one is done and compiling"),
	]);
	session.model = "ollama:fake-model".to_string();
	session.session.info.model = "ollama:fake-model".to_string();
	session
}

fn xml_summary_body() -> String {
	concat!(
		"<should_compress>true</should_compress>\n",
		"<original_request>build the frobnicator widget</original_request>\n",
		"<session_context>COMPRESS-E2E-CONTEXT: rust repo, widget work</session_context>\n",
		"<current_task>finish the frobnicator widget</current_task>\n",
		"<progress>phase one complete</progress>\n",
		"<analysis_findings><finding>widget lives in src/widget.rs</finding></analysis_findings>\n",
		"<errors_and_corrections><entry>fixed a compile error</entry></errors_and_corrections>\n",
		"<recent_exchanges><exchange>user asked for compilation, assistant confirmed</exchange></recent_exchanges>\n",
		"<key_entities><files><file>src/widget.rs</file></files>",
		"<names><name>Frobnicator</name></names>",
		"<decisions><decision>keep the widget minimal</decision></decisions></key_entities>\n",
		"<next_steps>wire the widget tests</next_steps>\n",
		"<critical_knowledge><knowledge>widget must stay allocation-free</knowledge></critical_knowledge>\n",
		"<open_loops><open_loop>widget rendering</open_loop></open_loops>\n",
		"<file_states><state>src/widget.rs modified</state></file_states>"
	)
	.to_string()
}

/// Inserts a memory-only session and initializes its session-scoped services.
async fn install_session(agent: &Rc<OctomindAgent>, session_id: &str, mut session: ChatSession) {
	session.session.info.name = session_id.to_owned();
	session.role.clone_from(&agent.role);
	session.session.info.role.clone_from(&agent.role);
	agent
		.sessions
		.borrow_mut()
		.insert(session_id.to_string(), (session, std::env::current_dir().expect("cwd")));
	context::with_session_id(session_id.to_string(), async {
		context::init_session_services(&agent.role, Default::default());
	})
	.await;
}

async fn inbox_has_messages(session_id: &str) -> bool {
	context::with_session_id(session_id.to_string(), async {
		crate::session::inbox::has_inbox_messages()
	})
	.await
}

// ---- idle / config injection ----

#[tokio::test]
async fn wait_until_idle_treats_lock_only_sessions_as_idle() {
	let agent = agent_with(Default::default());
	// A session known only to the lock map (e.g. a prompt in flight elsewhere)
	// must still be waited on, but with no services it has no pending work.
	agent.session_lock("ghost-session");
	tokio::time::timeout(Duration::from_secs(2), agent.wait_until_idle())
		.await
		.expect("lock-only session must count as idle");
}

#[test]
fn injected_servers_are_added_to_the_role_entry_server_refs() {
	let base = template_config();
	let servers = vec![McpServer::Stdio(
		McpServerStdio::new("injected-stdio", "/usr/local/bin/fs").args(vec!["--stdio".to_string()]),
	)];

	let merged = build_config_with_injected_servers(&base, "assistant", &servers);
	let entry = merged
		.role_map
		.get("assistant")
		.expect("assistant role exists in the template");
	assert!(
		entry.mcp.server_refs.iter().any(|r| r == "injected-stdio"),
		"the injected server must be bound to the role, got: {:?}",
		entry.mcp.server_refs
	);
}

// ---- new_session / prompt / load_session ----

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn new_session_creates_and_registers_a_session_with_cancellation() {
	let _data = SharedDataDir::new();
	let mut config = acp_fake_config();
	config.skills.auto_validation = false;
	#[cfg(unix)]
	let (reload, mut candidate) = {
		let candidate = config.clone();
		let reload = crate::config::reload::tests::reload_channel(&mut config);
		(reload, candidate)
	};
	let agent = acp_agent_with_config(config);
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	let session_id = local
		.run_until(async {
			let response = agent
				.new_session(NewSessionRequest::new(cwd))
				.await
				.expect("new session");
			let session_id = response.session_id.to_string();
			assert!(
				agent.sessions.borrow().contains_key(&session_id),
				"the session is registered"
			);
			assert!(
				agent.cancellations.borrow().contains_key(&session_id),
				"a cancellation handle is registered"
			);
			let config = context::get_session_config(&session_id).expect("config registered before the first turn");
			assert!(!config.skills.auto_validation);
			assert_eq!(config.runtime_output_mode.as_deref(), Some("websocket"));
			#[cfg(unix)]
			{
				candidate.skills.auto_validation = true;
				reload.send_replace((1, std::sync::Arc::new(candidate)));
				let sessions = agent.sessions.borrow();
				let session = &sessions[&session_id].0;
				let refreshed = request_config(&agent.config.borrow(), session.acp_config.as_deref(), &session.role);
				assert_eq!(refreshed.reload_generation(), Some(1));
				assert!(refreshed.skills.auto_validation);
				assert_eq!(refreshed.runtime_output_mode, config.runtime_output_mode);
			}
			session_id
		})
		.await;

	context::cleanup_session(&session_id);
}

// The guardrail scripts use /bin/sh.
#[cfg(unix)]
#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn role_switch_updates_pipes_and_validators() {
	use crate::session::chat::test_support::{assert_role_guardrails, role_guardrails};

	let _data = SharedDataDir::new();
	let _env = StubEnv {
		_guard: ENV_LOCK.lock().await,
	};
	let mut config = acp_fake_config();
	let (dir, requests) = role_guardrails(&mut config).await;
	let agent = acp_agent_with_config(config);
	tokio::task::LocalSet::new()
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(dir.path()))
				.await
				.expect("new session");
			let id = new.session_id.to_string();
			for input in ["before", "/role reviewer", "/role", "after"] {
				agent
					.prompt(PromptRequest::new(id.clone(), vec![input.into()]))
					.await
					.expect("prompt");
			}
			assert_eq!(agent.sessions.borrow()[&id].0.role, "reviewer");
			context::cleanup_session(&id);
		})
		.await;
	assert_role_guardrails(dir.path(), requests);
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_runs_a_full_turn_against_the_scripted_provider() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(vec![final_response("ACP-TURN-OK")]).await;
	let agent = acp_agent();
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(cwd))
				.await
				.expect("new session");
			let session_id = new.session_id.to_string();

			let response = agent
				.prompt(PromptRequest::new(session_id.clone(), vec!["hello".into()]))
				.await
				.expect("prompt completes");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));

			let sessions = agent.sessions.borrow();
			let (session, _) = sessions.get(session_id.as_str()).expect("session returned to the map");
			let last = session.session.messages.last().expect("assistant message");
			assert_eq!(last.role, "assistant");
			assert!(last.content.contains("ACP-TURN-OK"), "got: {}", last.content);
			drop(sessions);
			context::cleanup_session(&session_id);
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_activates_a_skill_whose_rule_matches_the_prompt() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(vec![final_response("SKILL-TURN-OK")]).await;
	let agent = acp_agent();
	let workdir = tempfile::tempdir().expect("workdir");
	let skill_dir = workdir.path().join(".agents").join("skills").join("acp-prompt-skill");
	std::fs::create_dir_all(&skill_dir).expect("skill dir");
	std::fs::write(
		skill_dir.join("SKILL.md"),
		"---\nname: acp-prompt-skill\ndescription: ACP prompt rule fixture\ndomains: *\nrules:\n  - content(frobnicate)\n---\n\nACP-PROMPT-SKILL-BODY\n",
	)
	.expect("write SKILL.md");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(workdir.path()))
				.await
				.expect("new session");
			let session_id = new.session_id.to_string();

			// A `tap` child receives its brief as an ACP prompt, so the rule must fire here.
			agent
				.prompt(PromptRequest::new(
					session_id.clone(),
					vec!["please frobnicate the widget".into()],
				))
				.await
				.expect("prompt completes");

			let sessions = agent.sessions.borrow();
			let (session, _) = sessions.get(session_id.as_str()).expect("session returned to the map");
			assert!(
				session
					.session
					.messages
					.iter()
					.any(|m| m.role == "user" && m.content.contains("ACP-PROMPT-SKILL-BODY")),
				"the matching skill is injected before the turn: {:?}",
				session.session.messages
			);
			drop(sessions);
			context::cleanup_session(&session_id);
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_stores_every_acp_image_and_video_on_the_user_message() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(vec![final_response("MEDIA-OK")]).await;
	let agent = acp_agent();
	let mut session = ChatSession::for_tests(vec![msg("system", "You are a helpful assistant.")]);
	session.model = "ollama:fake-model".to_string();
	session.session.info.model = "ollama:fake-model".to_string();
	let local = tokio::task::LocalSet::new();
	local.run_until(async {
		install_session(&agent, "all-media", session).await;
		let blocks = vec![
			"describe these attachments".into(),
			ContentBlock::Image(ImageContent::new("aW1hZ2Ux", "image/png")),
			video_resource("dmlkZW8x"),
			ContentBlock::Image(ImageContent::new("aW1hZ2Uy", "image/jpeg")),
			video_resource("dmlkZW8y"),
		];
		// Even a provider that cannot process video must receive a complete user
		// message in session history; transport handling must not drop attachments.
		let _response = agent.prompt(PromptRequest::new("all-media", blocks)).await;
		let sessions = agent.sessions.borrow();
		let user = sessions["all-media"].0.session.messages.iter().find(|m| m.role == "user").expect("user message");
		assert_eq!(user.images.as_ref().expect("images").len(), 2);
		assert_eq!(user.videos.as_ref().expect("videos").len(), 2);
		assert!(matches!(&user.images.as_ref().unwrap()[1].data, crate::session::image::ImageData::Base64(data) if data == "aW1hZ2Uy"));
		assert!(matches!(&user.videos.as_ref().unwrap()[1].data, crate::session::video::VideoData::Base64(data) if data == "dmlkZW8y"));
		drop(sessions);
		context::cleanup_session(&"all-media".to_string());
	}).await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_reports_request_spending_stop_in_response_meta() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(vec![crate::session::chat::test_support::tool_call_response(
		"no_such_tool_zzz",
		serde_json::json!({}),
	)])
	.await;
	let mut config = acp_fake_config();
	config.max_request_spending_threshold = 0.0001;
	let agent = acp_agent_with_config(config);
	let mut session = ChatSession::for_tests(Vec::new());
	session.model = "ollama:fake-model".to_string();
	session.session.info.model = "ollama:fake-model".to_string();
	session.session.info.total_cost = 1.0;

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			install_session(&agent, "spending-stop", session).await;
			let response = agent
				.prompt(PromptRequest::new("spending-stop", vec!["use the tool".into()]))
				.await
				.expect("spending stop completes the prompt");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));
			assert_eq!(
				response
					.meta
					.as_ref()
					.and_then(|meta| meta.get("octomind.spending_stop")),
				Some(&serde_json::Value::String("request".to_string()))
			);
			context::cleanup_session(&"spending-stop".to_string());
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_stops_before_api_call_when_session_spending_threshold_is_exceeded() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(Vec::new()).await;
	let mut config = acp_fake_config();
	config.max_session_spending_threshold = 0.5;
	let agent = acp_agent_with_config(config);
	let mut session = ChatSession::for_tests(Vec::new());
	session.model = "ollama:fake-model".to_string();
	session.session.info.model = "ollama:fake-model".to_string();
	session.session.info.total_cost = 1.0;

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			install_session(&agent, "session-spending-stop", session).await;
			let response = agent
				.prompt(PromptRequest::new("session-spending-stop", vec!["another turn".into()]))
				.await
				.expect("session spending stop completes the prompt");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));
			assert_eq!(
				response
					.meta
					.as_ref()
					.and_then(|meta| meta.get("octomind.spending_stop")),
				Some(&serde_json::Value::String("session".to_string()))
			);
			let sessions = agent.sessions.borrow();
			let (saved, _) = sessions.get("session-spending-stop").expect("session kept");
			assert_eq!(saved.session.info.total_api_calls, 0);
			drop(sessions);
			context::cleanup_session(&"session-spending-stop".to_string());
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_streams_tool_lifecycle_updates() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(vec![
		crate::session::chat::test_support::tool_call_response("no_such_tool_zzz", serde_json::json!({})),
		final_response("TOOL-DONE"),
	])
	.await;
	let agent = acp_agent();
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(cwd))
				.await
				.expect("new session");
			let session_id = new.session_id.to_string();

			let response = agent
				.prompt(PromptRequest::new(session_id.clone(), vec!["use the tool".into()]))
				.await
				.expect("prompt completes after the tool round");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));

			let sessions = agent.sessions.borrow();
			let (session, _) = sessions.get(session_id.as_str()).expect("session returned to the map");
			assert!(
				session.session.messages.iter().any(|m| m.role == "tool"),
				"the unknown tool must have produced a tool result message"
			);
			drop(sessions);
			context::cleanup_session(&session_id);
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_done_with_instructions_compression_then_turn() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(vec![final_response("AFTER-DONE")]).await;
	let agent = acp_agent();
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(cwd))
				.await
				.expect("new session");
			let session_id = new.session_id.to_string();

			let response = agent
				.prompt(PromptRequest::new(
					session_id.clone(),
					vec!["/done continue with this".into()],
				))
				.await
				.expect("prompt completes");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));

			let sessions = agent.sessions.borrow();
			let (session, _) = sessions.get(session_id.as_str()).expect("session returned to the map");
			let last = session.session.messages.last().expect("assistant message");
			assert!(
				last.role == "assistant" && last.content.contains("AFTER-DONE"),
				"the trailing instructions must run as a user turn, got: {} {}",
				last.role,
				last.content
			);
			drop(sessions);
			context::cleanup_session(&session_id);
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_done_compresses_a_loaded_session() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(vec![
		final_response(&xml_summary_body()),
		final_response(&xml_summary_body()),
	])
	.await;
	let agent = acp_agent();

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			install_session(&agent, "done-c-1", compressible_session()).await;
			let response = agent
				.prompt(PromptRequest::new("done-c-1", vec!["/done".into()]))
				.await
				.expect("plain /done completes");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));

			let sessions = agent.sessions.borrow();
			let (session, _) = sessions
				.get("done-c-1")
				.expect("session returned to the map after /done");
			let contents = session
				.session
				.messages
				.iter()
				.map(|m| m.content.clone())
				.collect::<String>();
			assert!(
				contents.contains("COMPRESS-E2E-CONTEXT"),
				"the compressed summary must replace the old turns, got: {contents}"
			);
			assert!(
				session.session.messages.len() < 5,
				"compression must shrink the session, got {} messages",
				session.session.messages.len()
			);
			drop(sessions);
			context::cleanup_session(&"done-c-1".to_string());
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_slash_help_is_handled_without_a_model_call() {
	let _data = SharedDataDir::new();
	let agent = acp_agent();

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			install_session(&agent, "slash-1", ChatSession::for_tests(Vec::new())).await;
			let response = agent
				.prompt(PromptRequest::new("slash-1", vec!["/help".into()]))
				.await
				.expect("/help completes");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));
			let sessions = agent.sessions.borrow();
			let (session, _) = sessions.get("slash-1").expect("session returned to the map");
			assert!(
				session.session.messages.is_empty(),
				"a handled command must not add messages"
			);
			drop(sessions);
			context::cleanup_session(&"slash-1".to_string());
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_slash_exit_ends_the_turn() {
	let _data = SharedDataDir::new();
	let agent = acp_agent();

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			install_session(&agent, "slash-2", ChatSession::for_tests(Vec::new())).await;
			let response = agent
				.prompt(PromptRequest::new("slash-2", vec!["/exit".into()]))
				.await
				.expect("/exit completes");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));
			assert!(
				agent.sessions.borrow().contains_key("slash-2"),
				"the session map entry is kept by the ACP path"
			);
			context::cleanup_session(&"slash-2".to_string());
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_unknown_slash_command_is_answered_not_forwarded() {
	let _data = SharedDataDir::new();
	let agent = acp_agent();

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			install_session(&agent, "slash-3", ChatSession::for_tests(Vec::new())).await;
			let response = agent
				.prompt(PromptRequest::new("slash-3", vec!["/definitely-not-a-command".into()]))
				.await
				.expect("unknown command completes");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));
			let sessions = agent.sessions.borrow();
			let (session, _) = sessions.get("slash-3").expect("session returned to the map");
			assert!(
				session.session.messages.is_empty(),
				"an unknown command must not be treated as user input"
			);
			drop(sessions);
			context::cleanup_session(&"slash-3".to_string());
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn load_session_resumes_a_saved_session() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(vec![final_response("SAVE-ME")]).await;
	let agent = acp_agent();
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(cwd.clone()))
				.await
				.expect("new session");
			let session_id = new.session_id.to_string();
			agent
				.prompt(PromptRequest::new(session_id.clone(), vec!["hello".into()]))
				.await
				.expect("prompt saves the session");

			// Simulate a restart: the in-memory copy is gone, the file remains.
			agent.sessions.borrow_mut().remove(&session_id);

			agent
				.load_session(LoadSessionRequest::new(session_id.clone(), cwd))
				.await
				.expect("load session");
			assert!(
				agent.sessions.borrow().contains_key(&session_id),
				"the loaded session is registered"
			);
			let sessions = agent.sessions.borrow();
			let session = &sessions[&session_id].0;
			let effective = request_config(&agent.config.borrow(), session.acp_config.as_deref(), &session.role);
			assert_eq!(effective.runtime_output_mode.as_deref(), Some("websocket"));
			context::cleanup_session(&session_id);
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn cancel_during_a_prompt_returns_a_cancelled_stop_reason() {
	let _data = SharedDataDir::new();
	// Reuse the same scoped environment owner as the other provider tests.
	let environment = StubEnv {
		_guard: ENV_LOCK.lock().await,
	};
	let url = spawn_slow_stub(400).await;
	std::env::set_var("OLLAMA_API_URL", &url);

	let agent = acp_agent();
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(cwd))
				.await
				.expect("new session");
			let session_id = new.session_id;

			let prompt_agent = agent.clone();
			let sid_for_task = session_id.clone();
			let task = tokio::task::spawn_local(async move {
				prompt_agent
					.prompt(PromptRequest::new(sid_for_task, vec!["slow please".into()]))
					.await
			});
			// Let the prompt reach the in-flight provider call.
			tokio::time::sleep(Duration::from_millis(100)).await;
			agent
				.cancel(CancelNotification::new(session_id.clone()))
				.await
				.expect("cancel acknowledged");

			let response = tokio::time::timeout(Duration::from_secs(15), task)
				.await
				.expect("prompt must finish after cancel")
				.expect("prompt task must not panic")
				.expect("prompt must still succeed");
			assert!(
				matches!(response.stop_reason, StopReason::Cancelled),
				"got: {:?}",
				response.stop_reason
			);
			context::cleanup_session(&session_id.to_string());
		})
		.await;
	drop(environment);
}

/// A cancel that lands while the idle compaction is folding ends the turn as
/// cancelled, like a cancel during the main call, and the new message is never
/// appended. The appended-message check tells the two apart: a cancel during
/// the main call happens after the append.
#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn cancel_during_idle_compaction_returns_a_cancelled_stop_reason() {
	const SESSION_MODEL: &str = "ollama:kimi-k3";
	const CHEAP_FOLDER_MODEL: &str = "ollama:mimo-v2.6-flash";
	const CACHE_LIFETIME_SECS: u64 = 300;
	const NEW_REQUEST: &str = "now please ship the release";

	let _data = SharedDataDir::new();
	let environment = StubEnv {
		_guard: ENV_LOCK.lock().await,
	};
	let url = spawn_slow_stub(400).await;
	std::env::set_var("OLLAMA_API_URL", &url);

	// Long enough to fold, priced on both sides, cache expired ten lifetimes ago.
	let filler = "frobnicator widget compile status report. ".repeat(100);
	let mut messages = vec![msg("system", "You are a helpful assistant.")];
	for turn in 0..4 {
		messages.push(msg("user", &format!("request {turn}: {filler}")));
		messages.push(msg("assistant", &format!("answer {turn}: {filler}")));
	}
	messages.push(msg("user", "wrap up"));
	messages.push(msg("assistant", "wrapped up"));
	let mut session = ChatSession::for_tests(messages);
	session.model = SESSION_MODEL.to_string();
	session.session.info.model = SESSION_MODEL.to_string();
	session.cached_tools = Some(Vec::new());
	session.session.info.total_api_calls = 50;
	session.session.info.api_calls_at_turn_start = 50;
	session.session.info.last_cache_touch = Some(crate::utils::time::now_secs() - 10 * CACHE_LIFETIME_SECS);
	session.session.info.cache_lifetime_secs = Some(CACHE_LIFETIME_SECS);
	session.session.info.cache_model = Some(SESSION_MODEL.to_string());
	let transcript_len = session.session.messages.len();

	let mut config = acp_fake_config();
	config.model = SESSION_MODEL.to_string();
	config.compression.idle = true;
	config.compression.model.model = Some(CHEAP_FOLDER_MODEL.to_string());
	let live = session.get_full_context_tokens(&config).await;
	config.compression.threshold = (live * 2 / 3).max(1);
	let agent = Rc::new(OctomindAgent::new(config, "assistant".to_string(), Default::default()));

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			install_session(&agent, "idle-cancel", session).await;
			let prompt_agent = agent.clone();
			let task = tokio::task::spawn_local(async move {
				prompt_agent
					.prompt(PromptRequest::new("idle-cancel", vec![NEW_REQUEST.into()]))
					.await
			});
			// Let the prompt reach the in-flight fold call.
			tokio::time::sleep(Duration::from_millis(100)).await;
			agent
				.cancel(CancelNotification::new("idle-cancel".to_string()))
				.await
				.expect("cancel acknowledged");

			let response = tokio::time::timeout(Duration::from_secs(15), task)
				.await
				.expect("prompt must finish after cancel")
				.expect("prompt task must not panic")
				.expect("a cancelled idle compaction is not an error");
			assert!(
				matches!(response.stop_reason, StopReason::Cancelled),
				"got: {:?}",
				response.stop_reason
			);

			let sessions = agent.sessions.borrow();
			let (session, _) = sessions.get("idle-cancel").expect("session returned to the map");
			assert_eq!(session.session.messages.len(), transcript_len, "transcript untouched");
			assert!(
				!session.session.messages.iter().any(|m| m.content == NEW_REQUEST),
				"the cancel landed before the append, so this was the idle fold"
			);
			drop(sessions);
			context::cleanup_session(&"idle-cancel".to_string());
		})
		.await;
	drop(environment);
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_api_failure_maps_to_an_internal_error() {
	let _data = SharedDataDir::new();
	let failures: Vec<(u16, serde_json::Value)> = (0..6)
		.map(|_| (500u16, serde_json::json!({"error": {"message": "boom"}})))
		.collect();
	let _env = StubEnv::with_status(failures).await;
	let agent = acp_agent();
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(cwd))
				.await
				.expect("new session");
			let session_id = new.session_id.to_string();
			let error = agent
				.prompt(PromptRequest::new(session_id.clone(), vec!["hello".into()]))
				.await
				.expect_err("persistent provider failures must fail the turn");
			assert!(!error.to_string().is_empty(), "the error must carry the failure");
			assert!(
				agent.sessions.borrow().contains_key(&session_id),
				"the session is returned even when the API call fails"
			);
			context::cleanup_session(&session_id);
		})
		.await;
}

/// An injected message waiting when a user prompt arrives runs its own turn
/// first, is streamed as a user chunk, and leaves the user's prompt last.
#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn a_pre_user_inbox_turn_runs_before_the_user_prompt() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(vec![final_response("INBOX-TURN-OK"), final_response("USER-TURN-OK")]).await;
	let agent = acp_agent();
	tokio::task::LocalSet::new()
		.run_until(async {
			let session_id = "acp-pre-user-inbox";
			let mut session = ChatSession::for_tests(Vec::new());
			session.model = "ollama:fake-model".into();
			install_session(&agent, session_id, session).await;
			push_inbox_message_for_session(
				session_id,
				InboxMessage {
					source: InboxSource::Inject,
					content: "background work".into(),
				},
			);

			let response = agent
				.prompt(PromptRequest::new(session_id, vec!["hello".into()]))
				.await
				.expect("user prompt");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));
			assert!(!inbox_has_messages(session_id).await, "the queued message was consumed");

			let sessions = agent.sessions.borrow();
			let (session, _) = sessions.get(session_id).expect("session returned to the map");
			let users: Vec<&str> = session
				.session
				.messages
				.iter()
				.filter(|message| message.role == "user")
				.map(|message| message.content.as_str())
				.collect();
			assert!(
				users.iter().any(|content| content.contains("background work")),
				"the injected message became a user turn: {users:?}"
			);
			let assistants: Vec<&str> = session
				.session
				.messages
				.iter()
				.filter(|message| message.role == "assistant")
				.map(|message| message.content.as_str())
				.collect();
			assert!(
				assistants.iter().any(|content| content.contains("INBOX-TURN-OK")),
				"the injected message got its own API turn: {assistants:?}"
			);
			assert!(
				assistants
					.last()
					.is_some_and(|content| content.contains("USER-TURN-OK")),
				"the user prompt answered last: {assistants:?}"
			);
			drop(sessions);
			context::cleanup_session(&session_id.to_string());
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn pre_user_drain_leaves_monitor_output_queued() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(vec![final_response("USER-FIRST")]).await;
	let agent = acp_agent();
	tokio::task::LocalSet::new()
		.run_until(async {
			let session_id = "acp-monitor-before-user";
			let mut session = ChatSession::for_tests(Vec::new());
			session.model = "ollama:fake-model".into();
			install_session(&agent, session_id, session).await;
			push_inbox_message_for_session(
				session_id,
				InboxMessage {
					source: InboxSource::Monitor {
						id: "pending".into(),
						description: "pending output".into(),
					},
					content: "monitor must wait".into(),
				},
			);
			let response = agent
				.prompt(PromptRequest::new(session_id, vec!["hello".into()]))
				.await
				.expect("user prompt");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));
			assert!(inbox_has_messages(session_id).await);
			let sessions = agent.sessions.borrow();
			let (session, _) = sessions.get(session_id).unwrap();
			let first_user = session
				.session
				.messages
				.iter()
				.find(|message| message.role == "user")
				.unwrap();
			assert_eq!(first_user.content, "hello");
			drop(sessions);
			context::cleanup_session(&session_id.to_string());
		})
		.await;
}

// ---- inbox monitor ----

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn acp_monitor_processes_inbox_messages_end_to_end() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(vec![final_response("ACP-MON-DONE")]).await;
	let agent = acp_agent();
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(cwd))
				.await
				.expect("new session");
			let session_id = new.session_id.to_string();
			// Let the monitor park.
			tokio::time::sleep(Duration::from_millis(100)).await;
			push_inbox_message_for_session(
				&session_id,
				InboxMessage {
					source: InboxSource::Inject,
					content: "background work".to_string(),
				},
			);

			let completed = tokio::time::timeout(Duration::from_secs(20), async {
				loop {
					let done = agent
						.sessions
						.borrow()
						.get(&session_id)
						.and_then(|(s, _)| s.session.messages.last().cloned())
						.is_some_and(|m| m.role == "assistant" && m.content.contains("ACP-MON-DONE"));
					if done {
						break;
					}
					tokio::time::sleep(Duration::from_millis(50)).await;
				}
			})
			.await;
			assert!(
				completed.is_ok(),
				"the monitor must run the background turn and store the session back"
			);
			context::cleanup_session(&session_id);
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn acp_monitor_breaks_when_the_session_is_removed_mid_drain() {
	let _data = SharedDataDir::new();
	let agent = acp_agent();
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(cwd))
				.await
				.expect("new session");
			let session_id = new.session_id.to_string();
			tokio::time::sleep(Duration::from_millis(100)).await;

			// Hold the per-session lock BEFORE waking the monitor: it parks on
			// lock().await inside the drain loop.
			let lock = agent.session_lock(&session_id);
			let guard = lock.lock().await;
			push_inbox_message_for_session(
				&session_id,
				InboxMessage {
					source: InboxSource::Inject,
					content: "orphaned work".to_string(),
				},
			);
			tokio::time::sleep(Duration::from_millis(100)).await;
			// The session vanishes while the monitor is parked on the lock.
			agent.sessions.borrow_mut().remove(&session_id);
			drop(guard);

			tokio::time::sleep(Duration::from_millis(300)).await;
			assert!(
				inbox_has_messages(&session_id).await,
				"the monitor must break before popping, leaving the message queued"
			);
			context::cleanup_session(&session_id);
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn acp_monitor_breaks_when_the_inbox_is_emptied_by_another_consumer() {
	let _data = SharedDataDir::new();
	let agent = acp_agent();
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(cwd))
				.await
				.expect("new session");
			let session_id = new.session_id.to_string();
			tokio::time::sleep(Duration::from_millis(100)).await;

			let lock = agent.session_lock(&session_id);
			let guard = lock.lock().await;
			push_inbox_message_for_session(
				&session_id,
				InboxMessage {
					source: InboxSource::Inject,
					content: "stolen work".to_string(),
				},
			);
			tokio::time::sleep(Duration::from_millis(100)).await;
			// Another consumer drains the inbox while the monitor is parked.
			let popped = context::with_session_id(session_id.clone(), async {
				crate::session::inbox::try_pop_inbox_message()
			})
			.await;
			assert!(popped.is_some(), "the test must consume the message");
			drop(guard);

			tokio::time::sleep(Duration::from_millis(300)).await;
			assert!(
				agent.sessions.borrow().contains_key(&session_id),
				"the session must stay in the map untouched"
			);
			assert!(!inbox_has_messages(&session_id).await, "nothing may be requeued");
			context::cleanup_session(&session_id);
		})
		.await;
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn acp_monitor_exits_when_the_session_inbox_is_destroyed() {
	let _data = SharedDataDir::new();
	let agent = acp_agent();
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(cwd))
				.await
				.expect("new session");
			let session_id = new.session_id.to_string();
			tokio::time::sleep(Duration::from_millis(100)).await;

			let lock = agent.session_lock(&session_id);
			let guard = lock.lock().await;
			push_inbox_message_for_session(
				&session_id,
				InboxMessage {
					source: InboxSource::Inject,
					content: "doomed work".to_string(),
				},
			);
			tokio::time::sleep(Duration::from_millis(100)).await;
			// cleanup_session destroys the inbox while the monitor is parked.
			context::cleanup_session(&session_id);
			drop(guard);

			tokio::time::sleep(Duration::from_millis(300)).await;
			let notify =
				context::with_session_id(session_id.clone(), async { crate::session::inbox::get_inbox_notify() }).await;
			assert!(notify.is_none(), "the inbox must be destroyed");
			assert!(
				agent.sessions.borrow().contains_key(&session_id),
				"the monitor must not remove or resurrect the session"
			);
		})
		.await;
}

// ---- run_actor dispatch ----

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn run_actor_dispatches_session_lifecycle_commands() {
	let _data = SharedDataDir::new();
	let agent = acp_agent();
	let (tx, rx) = mpsc::unbounded_channel();

	let local = tokio::task::LocalSet::new();
	let actor = local.spawn_local(run_actor(agent.clone(), rx));

	tokio::time::timeout(
		Duration::from_secs(20),
		local.run_until(async move {
			let cwd = std::env::current_dir().expect("cwd");

			let (reply, rx_reply) = oneshot::channel();
			tx.send(Command::NewSession(NewSessionRequest::new(cwd.clone()), reply))
				.expect("actor alive");
			let response = rx_reply.await.expect("reply").expect("new session ok");
			let session_id = response.session_id.to_string();
			assert!(
				agent.sessions.borrow().contains_key(&session_id),
				"the actor registers the session"
			);

			// Empty input short-circuits before the session lookup: the
			// dispatch arm itself is exercised without a provider call.
			let (reply, rx_reply) = oneshot::channel();
			tx.send(Command::Prompt(
				PromptRequest::new(session_id.clone(), vec!["".into()]),
				reply,
			))
			.expect("actor alive");
			let response = rx_reply.await.expect("reply").expect("prompt ok");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));

			// Simulate a restart, then load the saved session through the actor.
			agent.sessions.borrow_mut().remove(&session_id);
			let (reply, rx_reply) = oneshot::channel();
			tx.send(Command::LoadSession(
				LoadSessionRequest::new(session_id.clone(), cwd),
				reply,
			))
			.expect("actor alive");
			rx_reply.await.expect("reply").expect("load session ok");
			assert!(
				agent.sessions.borrow().contains_key(&session_id),
				"the actor re-registers the loaded session"
			);

			let raw = serde_json::value::RawValue::from_string(
				serde_json::json!({"session_id": session_id, "command": "/help"}).to_string(),
			)
			.expect("raw params");
			let (reply, rx_reply) = oneshot::channel();
			tx.send(Command::Ext(
				ExtRequest::new("foreign/namespace", std::sync::Arc::from(raw)),
				reply,
			))
			.expect("actor alive");
			assert!(
				rx_reply.await.expect("reply").is_err(),
				"foreign ext namespaces must be rejected"
			);

			context::cleanup_session(&session_id);
			drop(tx); // ends the actor loop

			tokio::time::timeout(Duration::from_secs(5), actor)
				.await
				.expect("actor loop must stop after its sender is dropped")
				.expect("actor task must complete cleanly");
		}),
	)
	.await
	.expect("actor commands must complete within the timeout");
}

#[tokio::test]
async fn final_usage_notification_includes_gate_and_turn_timing_before_later_info() {
	crate::session::accounting::isolated(async {
		use crate::session::accounting::{CallKind, Usage};
		use crate::session::chat::session::commands::{process_command, CommandResult};
		let id = uuid::Uuid::new_v4().to_string();
		let mut session = ChatSession::for_tests(Vec::new());
		session.session.info.name = id.clone();
		context::with_session_id(id.clone(), async {
			session.begin_turn_timing();
			let early = serde_json::to_value(usage_notification(&mut session, &id)).unwrap();
			assert!(early["_meta"]["octomind.usage"]["supervisor_accounting"]["mechanics"]
				.get("gate")
				.is_none());
			// Reconciliation and the gate finish after response.rs emits its cost frame.
			session.session.info.supervisor_accounting.kinds.insert(
				CallKind::Gate,
				Usage {
					calls: 1,
					input_tokens: 100,
					output_tokens: 25,
					reasoning_tokens: 5,
					api_time_ms: 100,
					blocking_wall_time_ms: 150,
					cost: 0.25,
					..Default::default()
				},
			);
			session.session.info.supervisor_accounting.blocking_wall_time_ms += 150;
			session.session.info.total_cost += 0.25;
			session.finish_turn_timing();
			let final_notification = serde_json::to_value(usage_notification(&mut session, &id)).unwrap();
			let final_usage = &final_notification["_meta"]["octomind.usage"];
			assert_eq!(final_usage["supervisor_accounting"]["mechanics"]["gate"]["cost"], 0.25);
			assert_eq!(final_usage["supervisor_accounting"]["turn_time"]["completed"], 1);
			let CommandResult::HandledWithOutput(info) = process_command(
				&mut session,
				"/info",
				&mut template_config(),
				"assistant",
				tokio::sync::watch::channel(false).1,
			)
			.await
			.unwrap() else {
				panic!("info output");
			};
			assert_eq!(
				final_usage["supervisor_accounting"],
				info.to_json()["supervisor_accounting"]
			);
			assert_eq!(final_usage["session_cost"], info.to_json()["total_cost"]);
		})
		.await;
	})
	.await;
}

fn full_support() -> ElicitationSupport {
	ElicitationSupport { form: true, url: true }
}

fn form_params() -> rmcp::model::ElicitRequestParams {
	serde_json::from_value(serde_json::json!({
		"mode": "form",
		"message": "Which branch?",
		"requestedSchema": {
			"type": "object",
			"properties": { "branch": { "type": "string" } },
			"required": ["branch"]
		}
	}))
	.expect("valid MCP form params")
}

fn url_params() -> rmcp::model::ElicitRequestParams {
	rmcp::model::ElicitRequestParams::UrlElicitationParams {
		meta: None,
		message: "Sign in".to_string(),
		url: "https://example.com/oauth".to_string(),
		elicitation_id: "elicit-1".to_string(),
	}
}

#[test]
fn form_elicitation_maps_to_a_session_scoped_form_request() {
	let request =
		elicitation_request("s1", Some("call-1".into()), form_params(), full_support()).expect("form is supported");
	assert_eq!(request.message, "Which branch?");
	let ElicitationMode::Form(form) = request.mode else {
		panic!("expected form mode");
	};
	let ElicitationScope::Session(scope) = form.scope else {
		panic!("expected session scope");
	};
	assert_eq!(&*scope.session_id.0, "s1");
	assert_eq!(scope.tool_call_id.as_ref().map(|id| &*id.0), Some("call-1"));
	assert!(form.requested_schema.properties.contains_key("branch"));
	assert_eq!(
		form.requested_schema.required.as_deref(),
		Some(["branch".to_string()].as_slice())
	);
}

#[test]
fn url_elicitation_maps_to_a_url_request_without_a_tool_call() {
	let request = elicitation_request("s1", None, url_params(), full_support()).expect("url is supported");
	let ElicitationMode::Url(url) = request.mode else {
		panic!("expected url mode");
	};
	assert_eq!(url.url, "https://example.com/oauth");
	assert_eq!(&*url.elicitation_id.0, "elicit-1");
	let ElicitationScope::Session(scope) = url.scope else {
		panic!("expected session scope");
	};
	assert!(scope.tool_call_id.is_none());
}

#[test]
fn url_elicitation_without_url_capability_is_declined_not_requested() {
	let support = ElicitationSupport { form: true, url: false };
	let declined = elicitation_request("s1", None, url_params(), support).expect_err("no request without url support");
	assert_eq!(declined, rmcp::model::ElicitationAction::Decline);
}

#[test]
fn accepted_content_is_preserved_in_the_mcp_result() {
	let content = std::collections::BTreeMap::from([
		("branch".to_string(), ElicitationContentValue::from("main")),
		("force".to_string(), ElicitationContentValue::from(true)),
	]);
	let response = CreateElicitationResponse::new(ElicitationAction::Accept(
		ElicitationAcceptAction::new().content(content),
	));
	let result = elicitation_result(response);
	assert_eq!(result.action, rmcp::model::ElicitationAction::Accept);
	assert_eq!(
		result.content,
		Some(serde_json::json!({ "branch": "main", "force": true }))
	);
}

#[test]
fn declined_and_cancelled_responses_carry_no_content() {
	let declined = elicitation_result(CreateElicitationResponse::new(ElicitationAction::Decline));
	assert_eq!(declined.action, rmcp::model::ElicitationAction::Decline);
	assert!(declined.content.is_none());
	let cancelled = elicitation_result(CreateElicitationResponse::new(ElicitationAction::Cancel));
	assert_eq!(cancelled.action, rmcp::model::ElicitationAction::Cancel);
	assert!(cancelled.content.is_none());
}

#[test]
fn elicitation_without_client_capability_has_no_answerer() {
	assert!(ElicitationSupport::from_capabilities(None).answerer().is_none());
	// URL alone cannot render a form, so nobody answers.
	let url_only = ElicitationCapabilities::new().url(ElicitationUrlCapabilities::new());
	assert!(ElicitationSupport::from_capabilities(Some(&url_only))
		.answerer()
		.is_none());
	let form = ElicitationCapabilities::new().form(ElicitationFormCapabilities::new());
	let support = ElicitationSupport::from_capabilities(Some(&form));
	assert!(matches!(support.answerer(), Some(Answerer::Client)));
	assert!(!support.url);
}

/// A question that arrives on the stream while no client is bound is answered
/// here (as a decline) instead of being forwarded as a session update.
#[test]
fn an_elicitation_with_no_client_connection_is_answered_not_forwarded() {
	let frame = ServerMessage::Elicitation(crate::protocol::ElicitationPayload {
		session_id: "acpElicitNoConn".to_string(),
		id: "q-1".to_string(),
		server: "octofs".to_string(),
		tool_id: None,
		params: form_params(),
	});
	assert!(
		intercept_elicitation(frame, None, full_support()).is_none(),
		"nobody can answer, so the frame stops here instead of reaching the client"
	);
}

#[tokio::test]
async fn initialize_keeps_the_client_elicitation_capability() {
	let agent = agent_with(Default::default());
	let capabilities = ClientCapabilities::new().elicitation(
		ElicitationCapabilities::new()
			.form(ElicitationFormCapabilities::new())
			.url(ElicitationUrlCapabilities::new()),
	);
	agent
		.initialize(InitializeRequest::new(ProtocolVersion::LATEST).client_capabilities(capabilities))
		.await
		.expect("initialize succeeds");
	assert_eq!(agent.elicitation_support.get(), full_support());
}

// ---- idle prompt-cache keepalive ----

/// A cached Anthropic session: the only shape that offline `spawn` accepts.
fn cached_anthropic_session(name: &str) -> ChatSession {
	let mut message = msg("user", "hello");
	message.cached = true;
	let mut session = ChatSession::for_tests(vec![message]);
	session.model = "anthropic:claude-sonnet-5-5".to_string();
	session.session.info.name = name.to_owned();
	session
}

fn keepalive_config() -> Config {
	let mut config = template_config();
	config.cache_keepalive_enabled = true;
	config
}

/// Registers a live keepalive for `session` (first ping is 270s away, so
/// finishing early sends nothing).
fn register_keepalive(agent: &OctomindAgent, session_id: &str, session: &ChatSession) {
	let handle = KeepaliveHandle::spawn(session, &keepalive_config(), WaitKind::Reply)
		.expect("cached Anthropic session spawns a keepalive");
	agent.keepalives.borrow_mut().insert(session_id.to_string(), handle);
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn finish_keepalives_drains_handles_keeps_sessions_and_records_no_wait() {
	let _data = SharedDataDir::new();
	let agent = Rc::new(OctomindAgent::new(
		keepalive_config(),
		"assistant".to_string(),
		Default::default(),
	));
	let cwd = std::env::current_dir().expect("cwd");

	for session_id in ["ka-one", "ka-two"] {
		let session = cached_anthropic_session(session_id);
		register_keepalive(&agent, session_id, &session);
		agent
			.sessions
			.borrow_mut()
			.insert(session_id.to_string(), (session, cwd.clone()));
	}
	assert_eq!(agent.keepalives.borrow().len(), 2);

	agent.finish_keepalives().await;

	assert!(agent.keepalives.borrow().is_empty(), "every handle is drained");
	let sessions = agent.sessions.borrow();
	for session_id in ["ka-one", "ka-two"] {
		let (session, kept_cwd) = sessions.get(session_id).expect("session stays in the map");
		assert_eq!(kept_cwd, &cwd);
		let waits = session.wait_history.samples(WaitKind::Reply);
		assert_eq!(waits.len(), 1, "the wait is recorded");
		assert!(!waits[0].answered, "connection end cuts the wait short");
	}
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn finish_keepalives_drops_a_handle_whose_session_is_gone() {
	let _data = SharedDataDir::new();
	let agent = Rc::new(OctomindAgent::new(
		keepalive_config(),
		"assistant".to_string(),
		Default::default(),
	));

	// The handle outlived its session: the session is not in the map.
	register_keepalive(&agent, "ka-ghost", &cached_anthropic_session("ka-ghost"));
	// A sibling with a session must still be finished and kept.
	let live = cached_anthropic_session("ka-live");
	register_keepalive(&agent, "ka-live", &live);
	agent
		.sessions
		.borrow_mut()
		.insert("ka-live".to_string(), (live, std::env::current_dir().expect("cwd")));

	agent.finish_keepalives().await;

	assert!(agent.keepalives.borrow().is_empty());
	let sessions = agent.sessions.borrow();
	assert!(
		!sessions.contains_key("ka-ghost"),
		"no session is invented for the orphan"
	);
	assert!(sessions.contains_key("ka-live"));
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn the_end_of_the_connection_sends_session_end_once_per_session_and_keeps_the_sessions() {
	use crate::plugins::protocol::event;
	use crate::plugins::test_support::{connect_stub, StubPlugin};

	let _data = SharedDataDir::new();
	let agent = Rc::new(OctomindAgent::new(
		keepalive_config(),
		"assistant".to_string(),
		Default::default(),
	));
	let cwd = std::env::current_dir().expect("cwd");
	let session_id = format!("acp-end-{}", uuid::Uuid::new_v4());
	let stub = StubPlugin::new(&[event::SESSION_END]);
	connect_stub(&session_id, "assistant", &cwd, &stub).await;
	let mut session = ChatSession::for_tests(vec![msg("user", "hello")]);
	session.session.info.name = session_id.clone();
	agent.sessions.borrow_mut().insert(session_id.clone(), (session, cwd));

	agent.end_plugin_sessions().await;

	let sent = stub.sent(event::SESSION_END);
	assert_eq!(sent.len(), 1);
	assert_eq!(sent[0]["reason"], "exit");
	assert!(agent.sessions.borrow().contains_key(&session_id));
}

#[tokio::test(flavor = "current_thread")]
#[serial_test::serial]
async fn prompt_registers_no_keepalive_without_a_provider_policy() {
	let _data = SharedDataDir::new();
	let _env = StubEnv::new(vec![final_response("NO-KEEPALIVE")]).await;
	let mut config = acp_fake_config();
	// Keepalive is on, so only the provider gate (ollama has no policy) can refuse.
	config.cache_keepalive_enabled = true;
	let agent = acp_agent_with_config(config);
	let cwd = std::env::current_dir().expect("cwd");

	let local = tokio::task::LocalSet::new();
	local
		.run_until(async {
			let new = agent
				.new_session(NewSessionRequest::new(cwd))
				.await
				.expect("new session");
			let session_id = new.session_id.to_string();

			let response = agent
				.prompt(PromptRequest::new(session_id.clone(), vec!["hello".into()]))
				.await
				.expect("prompt completes");
			assert!(matches!(response.stop_reason, StopReason::EndTurn));

			assert!(agent.keepalives.borrow().is_empty(), "ollama has no keepalive policy");
			assert!(agent.sessions.borrow().contains_key(&session_id));
			context::cleanup_session(&session_id);
		})
		.await;
}

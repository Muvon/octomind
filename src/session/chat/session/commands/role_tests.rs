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

//! Handler-level tests for the `/role` session command: bare listing,
//! plain-role validation, same-role no-op, tap-tag resolution failure under a
//! throwaway data dir, graceful revert on a file-less session, and a full
//! switch persisted to a real session file.

use super::*;
use crate::directories::test_support::SharedDataDir;
use serial_test::serial;

fn template_config() -> Config {
	let mut config: Config =
		toml::from_str(&crate::config::template_with_assistant_role::template_with_assistant_role())
			.expect("parse default config template");
	config.build_role_map();
	config
}

/// Run one `/role` invocation and return its typed output.
async fn run(session: &mut ChatSession, config: &mut Config, params: &[&str]) -> CommandOutput {
	let result = handle_role(session, config, params)
		.await
		.unwrap_or_else(|e| panic!("role {params:?} errored: {e}"));
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected typed output");
	};
	*output
}

#[tokio::test]
async fn test_bare_command_shows_current_and_available_roles() {
	let mut session = ChatSession::for_tests(Vec::new());
	session.role = "task_refiner".to_string();
	let mut config = template_config();

	let output = run(&mut session, &mut config, &[]).await;
	let CommandOutput::Role {
		old_role,
		new_role,
		current_role,
		available_roles,
		changed,
		..
	} = output
	else {
		panic!("expected Role output");
	};
	assert_eq!(old_role, None);
	assert_eq!(new_role, "task_refiner");
	assert_eq!(current_role.as_deref(), Some("task_refiner"));
	assert!(!changed);
	let roles = available_roles.expect("available roles");
	for expected in ["assistant", "task_refiner", "task_researcher", "reduce"] {
		assert!(roles.contains(&expected.to_string()), "roles: {roles:?}");
	}
}

#[tokio::test]
#[serial]
async fn test_invalid_plain_role_is_rejected_up_front() {
	let _guard = crate::session::chat::test_support::ENV_LOCK.lock().await;
	// A name that is not a local role may be a tap agent, so the lookup reads the default
	// tap and clones it when it is missing. An empty tap directory keeps the test offline.
	let _data = SharedDataDir::new();
	let default_tap = crate::directories::get_octomind_data_dir()
		.expect("data dir")
		.join("taps")
		.join("muvon")
		.join("octomind-tap");
	std::fs::create_dir_all(default_tap).expect("create default tap dir");
	let mut session = ChatSession::for_tests(Vec::new());
	session.role = "task_refiner".to_string();
	let mut config = template_config();

	let output = run(&mut session, &mut config, &["no-such-role"]).await;
	let CommandOutput::Error { error, context } = output else {
		panic!("expected Error output");
	};
	assert_eq!(error, "Invalid role: no-such-role");
	let context = context.expect("context");
	let roles = context["available_roles"].as_array().expect("available_roles array");
	assert!(
		roles.iter().any(|r| r == "assistant"),
		"context must list valid roles: {roles:?}"
	);
	assert_eq!(session.role, "task_refiner", "role must stay unchanged");
}

#[tokio::test]
async fn test_same_role_is_a_no_op() {
	let mut session = ChatSession::for_tests(Vec::new());
	session.role = "assistant".to_string();
	let mut config = template_config();

	let output = run(&mut session, &mut config, &["assistant"]).await;
	let CommandOutput::Role {
		old_role,
		new_role,
		current_role,
		changed,
		..
	} = output
	else {
		panic!("expected Role output");
	};
	assert_eq!(old_role, None, "no switch happened, nothing to report as old");
	assert_eq!(new_role, "assistant");
	assert_eq!(current_role.as_deref(), Some("assistant"));
	assert!(!changed);
}

#[tokio::test]
#[serial]
async fn test_tap_tag_resolution_failure_leaves_session_untouched() {
	let _guard = crate::session::chat::test_support::ENV_LOCK.lock().await;
	// Throwaway data dir: no taps installed, no manifest cache — the resolver
	// must fail fast offline instead of hitting the network.
	let _data = SharedDataDir::new();
	let mut session = ChatSession::for_tests(Vec::new());
	session.role = "task_refiner".to_string();
	let mut config = template_config();

	let output = run(&mut session, &mut config, &["no-such-domain:no-such-variant"]).await;
	let CommandOutput::Error { error, context } = output else {
		panic!("expected Error output");
	};
	assert!(
		error.starts_with("Failed to resolve role 'no-such-domain:no-such-variant'"),
		"error: {error}"
	);
	assert_eq!(context, None);
	assert_eq!(session.role, "task_refiner", "role must stay unchanged");
}

#[tokio::test]
#[serial]
async fn test_switch_without_session_file_fails_and_reverts() {
	let _guard = crate::session::chat::test_support::ENV_LOCK.lock().await;
	// Throwaway data dir: reinitializing for the new role touches the shared
	// MCP registries under OCTOMIND_DATA_DIR — keep that off the real dir and
	// serialized against the other role-switch tests.
	let _data = SharedDataDir::new();
	let mut session = ChatSession::for_tests(Vec::new());
	session.role = "task_refiner".to_string();
	let mut config = template_config();
	let servers_before = config.mcp.servers.len();
	let model_before = session.model.clone();

	let output = run(&mut session, &mut config, &["assistant"]).await;
	let CommandOutput::Error { error, context } = output else {
		panic!("expected Error output");
	};
	assert!(error.starts_with("Failed to switch role"), "error: {error}");
	assert_eq!(
		context.as_ref().and_then(|c| c["reverted"].as_bool()),
		Some(true),
		"must report the revert"
	);
	// Nothing half-switched: session and config are back to their snapshots
	assert_eq!(session.role, "task_refiner");
	assert_eq!(session.model, model_before);
	assert_eq!(config.mcp.servers.len(), servers_before);
}

#[tokio::test]
#[serial]
async fn test_switch_with_session_file_persists_new_role() {
	let _guard = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let data = SharedDataDir::new();
	let sessions_dir = data.path().join("sessions");
	std::fs::create_dir_all(&sessions_dir).expect("create sessions dir");

	let mut session = ChatSession::for_tests(Vec::new());
	session.role = "task_refiner".to_string();
	session.session.info.name = "role-switch-cmd-test".to_string();
	session.session.session_file = Some(sessions_dir.join("role-switch-cmd-test.jsonl.zst"));
	let mut config = template_config();

	let output = run(&mut session, &mut config, &["assistant"]).await;
	let CommandOutput::Role {
		old_role,
		new_role,
		changed,
		saved,
		save_error,
		..
	} = output
	else {
		panic!("expected Role output");
	};
	assert_eq!(old_role.as_deref(), Some("task_refiner"));
	assert_eq!(new_role, "assistant");
	assert!(changed);
	assert_eq!(saved, Some(true), "save_error: {save_error:?}");
	assert_eq!(save_error, None);

	assert_eq!(session.role, "assistant");
	// The rebuilt system prompt replaced the (previously empty) message list
	let first = session.session.messages.first().expect("system message");
	assert_eq!(first.role, "system");
	assert!(!first.content.is_empty());
	// The committed config is the merged view for the new role
	assert!(
		config.mcp.servers.iter().any(|s| s.name() == "core"),
		"merged config must carry the builtin servers"
	);
	// The switch persisted a SUMMARY snapshot to the session file
	assert!(
		session.session.session_file.as_ref().unwrap().exists(),
		"session file must exist after save"
	);
}

#[tokio::test]
#[serial]
async fn namespace_switch_retires_only_old_tap_bodies_and_grants() {
	use crate::session::{context, inbox, Session};

	let _guard = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let data = SharedDataDir::new();
	let sid = "role-switch-skill-ownership".to_string();
	let path = data.path().join("sessions");
	std::fs::create_dir_all(&path).unwrap();

	let mut config = template_config();
	let mut variant = config.roles.iter().find(|r| r.name == "assistant").unwrap().clone();
	variant.name = "assistant:draft".to_string();
	config.roles.push(variant);
	config.build_role_map();

	let mut session = ChatSession::for_tests(vec![
		Session::build_message("system", "old system"),
		Session::build_message("user", "historical user request"),
		Session::build_message(
			"user",
			"<skill name=\"old\" tap_namespace=\"assistant\">\nOLD BODY\n</skill>",
		),
		Session::build_message("user", "<skill name=\"local\" source=\"local\">\nLOCAL BODY\n</skill>"),
	]);
	session.role = "assistant:draft".into();
	session.session.info.name = sid.clone();
	session.session.session_file = Some(path.join(format!("{sid}.jsonl.zst")));

	const SERVER: &str = "role-switch-shared";
	let function = |name: &str| crate::mcp::McpFunction {
		name: name.into(),
		description: String::new(),
		parameters: serde_json::json!({}),
		freeform: None,
		annotations: None,
	};
	context::with_session_id(sid.clone(), async {
		context::set_session_role(&sid, "assistant:draft");
		inbox::init_inbox_for_session();
		context::register_active_skill(&sid, "old", Some("assistant"));
		context::add_env_skill(&sid, "old");
		context::add_active_skill(&sid, "local");
		context::register_dynamic_server_for_session(&sid, crate::config::McpServerConfig::builtin(SERVER, 30, vec![]));

		assert!(context::enable_dynamic_functions(
			&sid,
			SERVER,
			vec![function("old_tool"), function("shared_tool")],
			Some("old")
		));
		assert!(context::enable_dynamic_functions(
			&sid,
			SERVER,
			vec![function("local_tool"), function("shared_tool")],
			Some("local")
		));
		assert!(context::enable_dynamic_server_for_session(
			&sid,
			SERVER,
			vec![function("direct_tool")]
		));
		for name in ["old", "local"] {
			context::increment_capability_refcount(&sid, SERVER);
			context::set_skill_capability_servers(&sid, name, vec![SERVER.to_string()]);
		}
		crate::config::runtime_overlay::set_skill_extras(
			&sid,
			"old",
			"role-test-old-cap",
			std::collections::HashMap::from([("role-test-static".to_string(), vec!["old_extra".to_string()])]),
		);
		for source in [
			inbox::InboxSource::Skill { name: "old".into() },
			inbox::InboxSource::SkillValidator { name: "old".into() },
			inbox::InboxSource::Inject,
		] {
			inbox::push_inbox_message(inbox::InboxMessage {
				source,
				content: "queued".into(),
			});
		}

		assert!(matches!(
			run(&mut session, &mut config, &["assistant"]).await,
			CommandOutput::Role { changed: true, .. }
		));
		assert!(context::has_active_skill(&sid, "old"), "variants share a namespace");
		assert!(session.session.messages[2].content.contains("OLD BODY"));

		assert!(matches!(
			run(&mut session, &mut config, &["task_refiner"]).await,
			CommandOutput::Role { changed: true, .. }
		));
		assert_eq!(context::get_session_role(&sid).as_deref(), Some("task_refiner"));
		assert_eq!(context::get_active_skills(&sid), ["local"]);
		assert!(context::get_env_skills(&sid).is_empty());
		assert!(crate::config::runtime_overlay::extras_for_server("role-test-static").is_empty());
		assert!(
			session.last_sent_messages.is_empty(),
			"do not ping the old provider prefix"
		);
		assert!(session.session.messages[2].content.contains("no longer active"));
		assert_eq!(session.session.messages[1].content, "historical user request");
		assert!(session.session.messages[3].content.contains("LOCAL BODY"));
		assert!(matches!(
			inbox::try_pop_inbox_message().unwrap().source,
			inbox::InboxSource::Inject
		));
		assert!(inbox::try_pop_inbox_message().is_none());
		let functions = context::get_dynamic_server_functions_for_session(&sid, SERVER).unwrap();
		assert_eq!(
			functions.into_iter().map(|f| f.name).collect::<Vec<_>>(),
			["shared_tool", "local_tool", "direct_tool"]
		);
	})
	.await;
	context::cleanup_session(&sid);
}

#[tokio::test]
async fn bound_tap_run_refuses_a_role_switch() {
	let mut session = ChatSession::for_tests(Vec::new());
	session.role = "task_refiner".to_string();
	let mut config = template_config();
	config.bound_tap_run = true;

	let output = run(&mut session, &mut config, &["assistant"]).await;
	let CommandOutput::Error { error, context } = output else {
		panic!("expected Error output");
	};
	assert_eq!(error, "This run is bound to its tap role");
	assert_eq!(context, None);
	assert_eq!(session.role, "task_refiner", "the role must stay unchanged");
}

#[tokio::test]
async fn authored_grants_refuse_a_role_switch() {
	let mut session = ChatSession::for_tests(Vec::new());
	session.role = "task_refiner".to_string();
	let mut config = template_config();
	config.authored_grants = Some([("alpha".into(), "testsrv".into())].into());

	let output = run(&mut session, &mut config, &["assistant"]).await;
	let CommandOutput::Error { error, context } = output else {
		panic!("expected Error output");
	};
	// An authored role must not be broadened by a switch, so the switch is refused.
	assert_eq!(error, "This run is bound to its tap role");
	assert_eq!(context, None);
	assert_eq!(session.role, "task_refiner", "the role must stay unchanged");
}

#[tokio::test]
#[serial]
async fn schema_session_validates_target_role_structured_output_support() {
	let _guard = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let data = SharedDataDir::new();
	let sessions_dir = data.path().join("sessions");
	std::fs::create_dir_all(&sessions_dir).expect("create sessions dir");

	let schema = serde_json::json!({"type": "object"});
	let mut session = ChatSession::for_tests(Vec::new());
	session.role = "task_refiner".to_string();
	session.model = "openai:gpt-4.1".to_string();
	session.session.info.model = "openai:gpt-4.1".to_string();
	session.session.info.name = "role-schema-test".to_string();
	session.session.session_file = Some(sessions_dir.join("role-schema-test.jsonl.zst"));
	session.schema = Some(schema.clone());

	let mut config = template_config();
	config
		.roles
		.iter_mut()
		.find(|r| r.name == "assistant")
		.expect("assistant role")
		.config
		.model
		.model = Some("minimax:MiniMax-M3".to_string());
	config
		.roles
		.iter_mut()
		.find(|r| r.name == "task_researcher")
		.expect("task_researcher role")
		.config
		.model
		.model = Some("anthropic:claude-sonnet-4-6".to_string());
	config.build_role_map();

	let output = run(&mut session, &mut config, &["assistant"]).await;
	let CommandOutput::Error { error, context } = output else {
		panic!("expected Error output, got {output:?}");
	};
	assert!(error.contains("structured output"), "unexpected error: {error}");
	assert_eq!(context, None);
	assert_eq!(session.role, "task_refiner", "role must stay unchanged");
	assert_eq!(session.model, "openai:gpt-4.1", "model must stay unchanged");
	assert_eq!(session.session.info.model, "openai:gpt-4.1");

	let output = run(&mut session, &mut config, &["task_researcher"]).await;
	let CommandOutput::Role {
		old_role,
		new_role,
		changed,
		..
	} = output
	else {
		panic!("expected Role output, got {output:?}");
	};
	assert_eq!(old_role.as_deref(), Some("task_refiner"));
	assert_eq!(new_role, "task_researcher");
	assert!(changed);
	assert_eq!(session.role, "task_researcher");
	assert_eq!(session.model, "anthropic:claude-sonnet-4-6");
	assert_eq!(session.schema.as_ref(), Some(&schema));
}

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

//! Tests for the `skill` tool against a real on-disk skill: a tempdir
//! project workdir carrying `.agents/skills/<name>/SKILL.md` (the
//! universal-skill discovery path — no tap install needed). Everything runs
//! inside a `with_session_id` scope: the session-scoped workdir registry is
//! the only one settable without prior init, and `use` requires an active
//! session.

use super::*;
use crate::directories::test_support::SharedDataDir;
use crate::mcp::runtime::fake_mcp_server::{ConnectedServerGuard, SessionScopeGuard};
use serial_test::serial;

const SKILL_NAME: &str = "skilltest-widgets";
const INSTRUCTIONS_MARKER: &str = "SKILLTEST-INSTRUCTIONS-MARKER";

fn skill_config() -> crate::config::Config {
	toml::from_str(include_str!("../../../config-templates/default.toml")).unwrap()
}

async fn execute_skill_tool(call: &McpToolCall) -> Result<McpToolResult, String> {
	let config = skill_config();
	super::execute_skill_tool(call, &config).await
}

fn skill_call(params: serde_json::Value) -> McpToolCall {
	McpToolCall {
		tool_name: "skill".to_string(),
		parameters: params,
		tool_id: "t-skill".to_string(),
	}
}

fn text_of(result: &McpToolResult) -> String {
	result
		.result
		.content
		.iter()
		.filter_map(|block| match block {
			rmcp::model::ContentBlock::Text(t) => Some(t.text.clone()),
			_ => None,
		})
		.collect()
}

fn is_err(result: &McpToolResult) -> bool {
	result.result.is_error.unwrap_or(false)
}

/// Create a tempdir with one project skill and register it as the scoped
/// session's working directory. The TempDir must stay alive for the test.
fn skill_workdir(session_id: &str) -> tempfile::TempDir {
	let tmp = tempfile::tempdir().expect("tempdir");
	let skill_dir = tmp.path().join(".agents/skills").join(SKILL_NAME);
	std::fs::create_dir_all(&skill_dir).expect("skill dir");
	std::fs::write(
		skill_dir.join("SKILL.md"),
		format!(
			"---\nname: {SKILL_NAME}\ndescription: Testing widget skills end to end\nallowed-tools: shell view\n---\n\n# Widget skill\n{INSTRUCTIONS_MARKER}: always widget carefully.\n"
		),
	)
	.expect("write SKILL.md");
	// set_session_workdir INSERTS the registry entry; set_current_workdir
	// only updates one that already exists.
	crate::session::context::set_session_workdir(&session_id.to_string(), tmp.path().to_path_buf());
	tmp
}

#[tokio::test]
#[serial]
async fn test_skill_tool_validation_arms() {
	let sid = "__skilltest_validation".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		let _tmp = skill_workdir(&sid);

		let result = execute_skill_tool(&skill_call(serde_json::json!({})))
			.await
			.expect("dispatch");
		assert!(is_err(&result));
		assert!(text_of(&result).contains("action"));

		let result = execute_skill_tool(&skill_call(serde_json::json!({"action": 42})))
			.await
			.expect("dispatch");
		assert!(is_err(&result));

		let result = execute_skill_tool(&skill_call(serde_json::json!({"action": "explode"})))
			.await
			.expect("dispatch");
		assert!(is_err(&result));
		assert!(text_of(&result).contains("unknown action"));
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_discovery_and_list() {
	let sid = "__skilltest_discovery".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		let _tmp = skill_workdir(&sid);

		let found = find_all_skills_with_details();
		assert!(
			found.iter().any(|entry| entry.reference == SKILL_NAME),
			"project skill not discovered: {:?}",
			found.iter().map(|entry| entry.reference.clone()).collect::<Vec<_>>()
		);

		let (meta, _, content) = find_skill_by_name_pub(SKILL_NAME).expect("skill resolvable by name");
		assert_eq!(meta.allowed_tools, vec!["shell", "view"]);
		assert!(content.contains(INSTRUCTIONS_MARKER));

		// list with a matching pattern includes it; a nonsense pattern does not
		let result = execute_skill_tool(&skill_call(serde_json::json!({"action": "list", "pattern": "widget"})))
			.await
			.expect("list dispatches");
		assert!(!is_err(&result));
		assert!(text_of(&result).contains(SKILL_NAME));

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "list", "pattern": "no-such-skill-anywhere"}),
		))
		.await
		.expect("list dispatches");
		assert!(!is_err(&result));
		assert!(text_of(&result).contains("No skills found"));
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

// Exercises the terminal command completer too, which only the `tui` build has.
#[cfg(feature = "tui")]
#[tokio::test]
#[serial]
async fn tap_skill_tool_list_use_and_resources_follow_namespace_ownership() {
	use crate::session::chat::session::commands::{CommandOutput, CommandResult};
	use crate::session::chat::session::ChatSession;
	use crate::session::chat_helper::CommandCompleter;
	use crate::session::context::{cleanup_session, has_active_skill, set_session_role, with_session_id};

	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	let tap = crate::directories::get_octomind_data_dir()
		.unwrap()
		.join("taps/muvon/octomind-tap");
	let owned = tap.join("agents/writer/skills/scoped-tap-notes");
	let legacy = tap.join("skills/scoped-tap-legacy");
	for (dir, name) in [(&owned, "scoped-tap-notes"), (&legacy, "scoped-tap-legacy")] {
		std::fs::create_dir_all(dir.join("references")).unwrap();
		std::fs::write(
			dir.join("SKILL.md"),
			format!("---\nname: {name}\ndescription: {name}\ndomains: *\n---\n\n{name} body\n"),
		)
		.unwrap();
	}
	std::fs::write(tap.join("agents/writer/draft.toml"), "").unwrap();
	std::fs::write(owned.join("references/owned.md"), "owned resource").unwrap();
	#[cfg(unix)] // Unix filesystem symlink fixture.
	std::os::unix::fs::symlink(legacy.join("SKILL.md"), owned.join("references/foreign-link.md")).unwrap();

	for (role, own) in [("writer:draft", true), ("developer", false)] {
		let mut config = skill_config();
		// The session's own skill completes by bare name, another namespace's by its
		// reference; a bare name never completes to another namespace's skill.
		let listed = if own {
			"scoped-tap-notes"
		} else {
			"writer/scoped-tap-notes"
		};
		let typed = if own {
			"/skill scoped-tap-"
		} else {
			"/skill writer/scoped-tap-"
		};
		let (_, suggestions) = CommandCompleter::new(&config, role).complete(typed, typed.len());
		assert_eq!(
			suggestions.iter().map(|s| s.replacement.as_str()).collect::<Vec<_>>(),
			[listed],
			"{role}"
		);

		let sid = format!("__skilltest_scoped_{own}");
		set_session_role(&sid, role);
		with_session_id(sid.clone(), async {
			let mut session = ChatSession::for_tests(Vec::new());
			let (_sender, cancelled) = tokio::sync::watch::channel(false);
			let cmd = session
				.process_command("/skill scoped-tap-*", &mut config, role, cancelled)
				.await
				.unwrap();
			let CommandResult::HandledWithOutput(output) = cmd else {
				panic!("expected slash output")
			};
			let CommandOutput::Skill { data } = *output else {
				panic!("expected skill list")
			};
			assert_eq!(data["total"].as_u64(), Some(1), "{data}");
			assert_eq!(data["skills"][0]["name"], listed);
			assert_eq!(
				data["skills"][0]["namespace"],
				if own { serde_json::Value::Null } else { json!("writer") }
			);

			let list = execute_skill_tool(&skill_call(json!({"action": "list", "pattern": "scoped-tap-"})))
				.await
				.unwrap();
			assert!(!list.is_error(), "{}", list.extract_content());
			assert!(list.extract_content().contains(listed), "{}", list.extract_content());
			assert!(!list.extract_content().contains("scoped-tap-legacy"));

			for action in ["use", "use_silent"] {
				let denied = execute_skill_tool(&skill_call(json!({"action": action, "name": "scoped-tap-legacy"})))
					.await
					.unwrap();
				assert!(denied.is_error());
			}

			if !own {
				assert!(
					list.extract_content()
						.contains("**writer/scoped-tap-notes** [writer · instructions only]"),
					"{}",
					list.extract_content()
				);
				// Another namespace's skill never loads by bare name: no implicit fallback.
				for action in ["use", "use_silent", "use_manual_silent"] {
					let denied = execute_skill_tool(&skill_call(json!({"action": action, "name": "scoped-tap-notes"})))
						.await
						.unwrap();
					assert!(denied.is_error(), "{action}");
				}
				assert!(!has_active_skill(&sid, "scoped-tap-notes"));

				// By its reference: instructions only, active under the reference with its owner.
				let result = execute_skill_tool(&skill_call(
					json!({"action": "use_manual_silent", "name": "writer/scoped-tap-notes"}),
				))
				.await
				.unwrap();
				assert!(!result.is_error(), "{}", result.extract_content());
				assert!(has_active_skill(&sid, "writer/scoped-tap-notes"));
				let content = take_silent_skill_content().expect("foreign skill was injected");
				assert!(content.contains("<skill name=\"writer/scoped-tap-notes\" tap_namespace=\"writer\""));
				assert!(content.contains("scoped-tap-notes body"));
				assert!(
					!content.contains("owned.md"),
					"another namespace's skill brings no resource catalog"
				);
				assert!(!content.contains("foreign-link.md"));
			} else {
				let result =
					execute_skill_tool(&skill_call(json!({"action": "use_silent", "name": "scoped-tap-notes"})))
						.await
						.unwrap();
				assert!(!result.is_error(), "{}", result.extract_content());
				let content = take_silent_skill_content().expect("own skill was injected");
				assert!(content.contains("scoped-tap-notes body"));
				assert!(content.contains("owned.md"));
				assert!(!content.contains("foreign-link.md"));
			}
		})
		.await;
		cleanup_session(&sid);
	}
}

#[tokio::test]
#[serial]
async fn test_skill_use_and_forget_round_trip() {
	let sid = "__skilltest_use".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		let _tmp = skill_workdir(&sid);

		// use of an unknown skill is a structured error
		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "__skilltest_nope"}),
		))
		.await
		.expect("dispatch");
		assert!(is_err(&result), "got: {}", text_of(&result));

		let result = execute_skill_tool(&skill_call(serde_json::json!({"action": "use", "name": SKILL_NAME})))
			.await
			.expect("use dispatches");
		assert!(!is_err(&result), "use failed: {}", text_of(&result));

		let result = execute_skill_tool(&skill_call(serde_json::json!({"action": "forget", "name": SKILL_NAME})))
			.await
			.expect("forget dispatches");
		assert!(!is_err(&result), "forget failed: {}", text_of(&result));

		// Skill-message helpers recognise the injected wrapper format
		let wrapped = format!("<skill name=\"{SKILL_NAME}\">body</skill>");
		assert!(is_skill_message(&wrapped));
		assert_eq!(extract_skill_name(&wrapped), Some(SKILL_NAME));
		assert!(!is_skill_message("plain user text"));
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

/// A skill whose automatic setup was cancelled is active with its body in the
/// session: `use` finishes the setup and does not queue the body again.
#[tokio::test]
#[serial]
async fn test_skill_use_finishes_a_cancelled_setup_without_reinjecting() {
	use crate::session::context::{register_active_skill, set_skill_setup_pending, skills_pending_setup};

	let sid = "__skilltest_resume".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		let _tmp = skill_workdir(&sid);
		crate::session::inbox::init_inbox_for_session();
		register_active_skill(&sid, SKILL_NAME, None);
		set_skill_setup_pending(&sid, SKILL_NAME, true);

		let use_call = skill_call(serde_json::json!({"action": "use", "name": SKILL_NAME}));
		let resumed = execute_skill_tool(&use_call).await.expect("use dispatches");
		assert!(
			text_of(&resumed).contains("is now active"),
			"got: {}",
			text_of(&resumed)
		);
		assert!(skills_pending_setup(&sid).is_empty());

		let repeated = execute_skill_tool(&use_call).await.expect("use dispatches");
		assert!(
			text_of(&repeated).contains("is already active"),
			"got: {}",
			text_of(&repeated)
		);
		assert!(crate::session::inbox::try_pop_inbox_message().is_none());
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

/// OCTOMIND_SKILLS env loading: the named project skill is force-activated
/// and its instructions land in the session; unknown names fail without
/// aborting; a second load is an idempotent no-op.
#[tokio::test]
#[serial]
async fn test_load_env_skills_injects_and_is_idempotent() {
	let sid = "__skilltest_env_load".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		let _tmp = skill_workdir(&sid);
		let mut session = crate::session::chat::session::ChatSession::for_tests(Vec::new());

		std::env::set_var("OCTOMIND_SKILLS", format!("{SKILL_NAME}, ,__skilltest_env_nope"));
		crate::mcp::runtime::skill_auto::load_env_skills(&mut session, &skill_config()).await;

		let injected = session
			.session
			.messages
			.iter()
			.filter(|m| m.content.contains(INSTRUCTIONS_MARKER))
			.count();
		assert_eq!(injected, 1, "skill instructions must be injected once");

		// Second load: the active-skill guard suppresses re-injection
		crate::mcp::runtime::skill_auto::load_env_skills(&mut session, &skill_config()).await;
		std::env::remove_var("OCTOMIND_SKILLS");
		let injected = session
			.session
			.messages
			.iter()
			.filter(|m| m.content.contains(INSTRUCTIONS_MARKER))
			.count();
		assert_eq!(injected, 1, "env skill loading must be idempotent");
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

/// Multi-skill fixture: three project skills with distinct metadata so list
/// pagination, markers, and the compatibility line are all observable. The
/// pattern filter scopes assertions to exactly these three regardless of what
/// taps exist on the machine.
fn multi_skill_workdir(session_id: &str) -> tempfile::TempDir {
	let tmp = tempfile::tempdir().expect("tempdir");
	let base = tmp.path().join(".agents/skills");
	for (name, extra, body) in [
		("skilltest-page-a", "", "Alpha paging instructions"),
		(
			"skilltest-page-b",
			"\ncompatibility: developer",
			"Beta paging instructions",
		),
		(
			"skilltest-page-c",
			"\nallowed-tools: no_such_tool_xyz",
			"Gamma paging instructions",
		),
	] {
		let dir = base.join(name);
		std::fs::create_dir_all(&dir).expect("skill dir");
		std::fs::write(
			dir.join("SKILL.md"),
			format!("---\nname: {name}\ndescription: Paging test skill {name}{extra}\n---\n\n{body}\n"),
		)
		.expect("write SKILL.md");
	}
	crate::session::context::set_session_workdir(&session_id.to_string(), tmp.path().to_path_buf());
	tmp
}

#[tokio::test]
#[serial]
async fn test_skill_list_pagination_and_markers() {
	let sid = "__skilltest_paging".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		let _tmp = multi_skill_workdir(&sid);

		// Page 1 of 2: totals, page hint with the next offset.
		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "list", "pattern": "skilltest-page", "limit": 2}),
		))
		.await
		.expect("dispatch");
		let msg = text_of(&result);
		assert!(msg.contains("Found 3 skill(s) matching pattern:"), "got: {msg}");
		assert!(
			msg.contains("Showing 1-2 of 3. Use offset=2 to see more."),
			"got: {msg}"
		);

		// Page 2: last skill, no further-pages hint.
		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "list", "pattern": "skilltest-page", "offset": 2, "limit": 2}),
		))
		.await
		.expect("dispatch");
		let msg = text_of(&result);
		// find_all_skills() yields readdir order (unspecified on ext4), so
		// page 2 must show exactly the one remaining skill — whichever it is.
		assert_eq!(msg.matches("**skilltest-page-").count(), 1, "got: {msg}");
		assert!(!msg.contains("Use offset="), "got: {msg}");

		// Active marker reflects the session's active-skill set.
		crate::session::context::add_active_skill(&sid, "skilltest-page-a");
		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "list", "pattern": "skilltest-page"}),
		))
		.await
		.expect("dispatch");
		let msg = text_of(&result);
		assert!(msg.contains("**skilltest-page-a** ✓ [active]"), "got: {msg}");
		crate::session::context::remove_active_skill(&sid, "skilltest-page-a");

		// Compat marker: allowed-tools entry absent from the tool map.
		assert!(
			msg.contains("**skilltest-page-c** ⚠️ [missing tools: no_such_tool_xyz]"),
			"got: {msg}"
		);
		// Compatibility line comes from frontmatter.
		assert!(msg.contains("Compatibility: developer"), "got: {msg}");
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_silent_round_trip() {
	let sid = "__skilltest_silent".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		let _tmp = skill_workdir(&sid);

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use_silent", "name": SKILL_NAME}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use_silent failed: {}", text_of(&result));
		assert!(text_of(&result).contains("now active"));
		assert!(crate::session::context::has_active_skill(&sid, SKILL_NAME));

		// Silent mode stashes the wrapped body for the caller to inject.
		let content = take_silent_skill_content().expect("silent content stored");
		assert_eq!(
			content,
			format!("<skill name=\"{SKILL_NAME}\" source=\"local\" description=\"Testing widget skills end to end\">\n# Widget skill\n{INSTRUCTIONS_MARKER}: always widget carefully.\n\n</skill>")
		);
		// Taking is destructive — a second take returns None.
		assert!(take_silent_skill_content().is_none());

		// Second silent use reports already-active without re-injecting.
		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use_silent", "name": SKILL_NAME}),
		))
		.await
		.expect("dispatch");
		assert!(text_of(&result).contains("already active"));

		let result = execute_skill_tool(&skill_call(serde_json::json!({"action": "forget", "name": SKILL_NAME})))
			.await
			.expect("dispatch");
		assert!(!is_err(&result), "forget failed: {}", text_of(&result));
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_forget_validation_and_offload() {
	let sid = "__skilltest_offload".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		let _tmp = skill_workdir(&sid);

		// name validation arms for use and forget.
		for action in ["use", "forget"] {
			for params in [
				serde_json::json!({"action": action, "name": 42}),
				serde_json::json!({"action": action, "name": "   "}),
				serde_json::json!({"action": action}),
			] {
				let result = execute_skill_tool(&skill_call(params)).await.expect("dispatch");
				assert!(is_err(&result), "{action} must reject: {}", text_of(&result));
				assert!(
					text_of(&result).contains("name"),
					"{action} validation: {}",
					text_of(&result)
				);
			}
		}

		// forget of a non-active skill is a structured error.
		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "forget", "name": "__skilltest_inactive"}),
		))
		.await
		.expect("dispatch");
		assert!(is_err(&result));
		assert!(text_of(&result).contains("not currently active"));

		// Offload path: a skill that "loaded" a server forgets → refcount hits
		// zero → server disabled + removed, and the message names it.
		let result = execute_skill_tool(&skill_call(serde_json::json!({"action": "use", "name": SKILL_NAME})))
			.await
			.expect("dispatch");
		assert!(!is_err(&result), "use failed: {}", text_of(&result));
		crate::session::context::set_skill_capability_servers(
			&sid,
			SKILL_NAME,
			vec!["__skilltest_offload_srv".to_string()],
		);

		let result = execute_skill_tool(&skill_call(serde_json::json!({"action": "forget", "name": SKILL_NAME})))
			.await
			.expect("dispatch");
		assert!(!is_err(&result), "forget failed: {}", text_of(&result));
		assert!(
			text_of(&result).contains("offloaded servers: __skilltest_offload_srv"),
			"got: {}",
			text_of(&result)
		);
		assert!(!crate::session::context::has_active_skill(&sid, SKILL_NAME));
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_unknown_capability_warns_but_activates() {
	let sid = "__skilltest_capwarn".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		let tmp = tempfile::tempdir().expect("tempdir");
		let skill_dir = tmp.path().join(".agents/skills").join("skilltest-caps");
		std::fs::create_dir_all(&skill_dir).expect("skill dir");
		std::fs::write(
			skill_dir.join("SKILL.md"),
			"---\nname: skilltest-caps\ndescription: Capability warning fixture\ncapabilities: __skilltest_nocap\n---\n\nBody\n",
		)
		.expect("write SKILL.md");
		crate::session::context::set_session_workdir(&sid.to_string(), tmp.path().to_path_buf());

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-caps"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use must still succeed: {}", text_of(&result));
		assert!(
			text_of(&result).contains("⚠️ Capability '__skilltest_nocap' not found"),
			"got: {}",
			text_of(&result)
		);
		assert!(crate::session::context::has_active_skill(&sid, "skilltest-caps"));
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_and_forget_require_active_session() {
	// Outside any with_session_id scope both actions refuse with a clear error.
	for action in ["use", "forget"] {
		let result = execute_skill_tool(&skill_call(serde_json::json!({"action": action, "name": "any-skill"})))
			.await
			.expect("dispatch");
		assert!(
			is_err(&result),
			"{action} outside session must error: {}",
			text_of(&result)
		);
		assert!(
			text_of(&result).contains("requires an active session"),
			"{action}: {}",
			text_of(&result)
		);
	}
}
#[tokio::test]
#[serial]
async fn test_skill_use_warns_on_unavailable_allowed_tools() {
	let sid = "__skilltest_toolwarn".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		let tmp = tempfile::tempdir().expect("tempdir");
		let skill_dir = tmp.path().join(".agents/skills").join("skilltest-toolwarn");
		std::fs::create_dir_all(&skill_dir).expect("skill dir");
		std::fs::write(
			skill_dir.join("SKILL.md"),
			"---\nname: skilltest-toolwarn\ndescription: Missing tool fixture\nallowed-tools: __skilltest_no_such_tool\n---\n\nBody\n",
		)
		.expect("write SKILL.md");
		crate::session::context::set_session_workdir(&sid.to_string(), tmp.path().to_path_buf());

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-toolwarn"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use must succeed: {}", text_of(&result));
		assert!(
			text_of(&result)
				.contains("⚠️ Some tools still unavailable after capability loading: __skilltest_no_such_tool"),
			"got: {}",
			text_of(&result)
		);
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_loads_capability_with_config_level_server() {
	let _guard = SharedDataDir::new();
	let sid = "__skilltest_capload".to_string();

	// A tap-provided capability whose server is ALSO a config-level server:
	// enable_skill_server must count it as loaded but skip registration.
	let tap_cap = crate::directories::get_octomind_data_dir()
		.expect("data dir")
		.join("taps")
		.join("muvon")
		.join("octomind-tap")
		.join("capabilities")
		.join("skilltest-cap");
	std::fs::create_dir_all(&tap_cap).expect("tap cap dir");
	std::fs::write(tap_cap.join("config.toml"), "triggers = [\"x\"]\n").expect("config.toml");
	std::fs::write(
		tap_cap.join("default.toml"),
		"[[mcp.servers]]\nname = \"skilltest-cap-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n",
	)
	.expect("default.toml");

	let mut config: crate::config::Config =
		toml::from_str(include_str!("../../../config-templates/default.toml")).expect("parse default config template");
	config
		.mcp
		.servers
		.push(crate::config::McpServerConfig::builtin("skilltest-cap-srv", 30, vec![]));
	crate::session::context::with_session_id(sid.clone(), async {
		let tmp = tempfile::tempdir().expect("tempdir");
		let skill_dir = tmp.path().join(".agents/skills").join("skilltest-capload");
		std::fs::create_dir_all(&skill_dir).expect("skill dir");
		std::fs::write(
			skill_dir.join("SKILL.md"),
			"---\nname: skilltest-capload\ndescription: Capability loading fixture\ncapabilities: skilltest-cap\n---\n\nBody\n",
		)
		.expect("write SKILL.md");
		crate::session::context::set_session_workdir(&sid.to_string(), tmp.path().to_path_buf());

		let result = super::execute_skill_tool(
			&skill_call(serde_json::json!({"action": "use", "name": "skilltest-capload"})),
			&config,
		)
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use failed: {}", text_of(&result));
		assert!(
			text_of(&result).contains("Loaded capability 'skilltest-cap' (servers: skilltest-cap-srv)"),
			"got: {}",
			text_of(&result)
		);

		// Config-level skip: no dynamic registration, no skill-owned servers.
		assert!(crate::session::context::get_dynamic_server_for_session(&sid, "skilltest-cap-srv").is_none());
		let owned = crate::session::context::take_skill_capability_servers(&sid, "skilltest-capload");
		assert!(owned.is_empty(), "config-level servers are not skill-owned");
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_forget_shared_server_keeps_it() {
	let sid = "__skilltest_shared".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		let tmp = tempfile::tempdir().expect("tempdir");
		let skill_dir = tmp.path().join(".agents/skills").join("skilltest-shared-a");
		std::fs::create_dir_all(&skill_dir).expect("skill dir");
		std::fs::write(
			skill_dir.join("SKILL.md"),
			"---\nname: skilltest-shared-a\ndescription: Shared server fixture\n---\n\nBody\n",
		)
		.expect("write SKILL.md");
		crate::session::context::set_session_workdir(&sid.to_string(), tmp.path().to_path_buf());

		// Two skills share one server with refcount 2: forgetting one must
		// leave the server in place for the other.
		crate::session::context::add_active_skill(&sid, "skilltest-shared-a");
		crate::session::context::add_active_skill(&sid, "skilltest-shared-b");
		for skill in ["skilltest-shared-a", "skilltest-shared-b"] {
			crate::session::context::set_skill_capability_servers(
				&sid,
				skill,
				vec!["__skilltest_shared_srv".to_string()],
			);
		}
		crate::session::context::increment_capability_refcount(&sid, "__skilltest_shared_srv");
		crate::session::context::increment_capability_refcount(&sid, "__skilltest_shared_srv");

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "forget", "name": "skilltest-shared-a"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "forget failed: {}", text_of(&result));
		assert!(
			!text_of(&result).contains("offloaded servers"),
			"shared server must not be offloaded: {}",
			text_of(&result)
		);

		// The surviving skill still owns the server.
		let remaining = crate::session::context::take_skill_capability_servers(&sid, "skilltest-shared-b");
		assert_eq!(remaining, vec!["__skilltest_shared_srv".to_string()]);
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

// ---------------------------------------------------------------------------
// Wave-1 coverage additions: multi-source discovery (universal dirs, agent
// plugins, evolution-generated skills), empty-list message, capability
// env-gating / refcount / enable-failure branches, plugin server loading,
// resource-catalog injection, and forget offload of an untracked server.
// ---------------------------------------------------------------------------

/// Pins HOME to a tempdir so the global universal/plugin dirs stay empty.
struct HomeGuard {
	previous: Option<std::ffi::OsString>,
	_dir: tempfile::TempDir,
}

impl HomeGuard {
	fn new() -> Self {
		let previous = std::env::var_os("HOME");
		let dir = tempfile::tempdir().expect("home tempdir");
		std::env::set_var("HOME", dir.path());
		Self { previous, _dir: dir }
	}
}

impl Drop for HomeGuard {
	fn drop(&mut self) {
		match self.previous.take() {
			Some(v) => std::env::set_var("HOME", v),
			None => std::env::remove_var("HOME"),
		}
	}
}

/// Write a tap capability fixture: `capabilities/<name>/{config,default}.toml`.
fn write_tap_capability(name: &str, default_toml: &str) {
	let cap_dir = crate::directories::get_octomind_data_dir()
		.expect("data dir")
		.join("taps")
		.join("muvon")
		.join("octomind-tap")
		.join("capabilities")
		.join(name);
	std::fs::create_dir_all(&cap_dir).expect("cap dir");
	std::fs::write(cap_dir.join("config.toml"), "triggers = [\"x\"]\n").expect("config.toml");
	std::fs::write(cap_dir.join("default.toml"), default_toml).expect("default.toml");
}

/// Write a project skill into `<workdir>/.agents/skills/<name>/SKILL.md`.
fn write_project_skill(workdir: &std::path::Path, name: &str, frontmatter: &str) {
	let skill_dir = workdir.join(".agents").join("skills").join(name);
	std::fs::create_dir_all(&skill_dir).expect("skill dir");
	std::fs::write(
		skill_dir.join("SKILL.md"),
		format!("---\nname: {name}\n{frontmatter}---\n\n{name}-BODY\n"),
	)
	.expect("write SKILL.md");
}

#[tokio::test]
#[serial]
async fn test_find_skills_across_universal_and_plugin_sources() {
	let _data = SharedDataDir::new();
	let _home = HomeGuard::new();
	let sid = "__skilltest_multisource".to_string();

	// Universal (project) skill.
	let workdir = tempfile::tempdir().expect("workdir");
	write_project_skill(workdir.path(), "skilltest-uni", "description: Universal fixture\n");

	// Agent plugin with one skill.
	let plugin_root = workdir.path().join(".agents").join("plugins").join("plug1");
	std::fs::create_dir_all(plugin_root.join("skills").join("skilltest-plug")).expect("dirs");
	std::fs::write(
		plugin_root.join("plugin.json"),
		serde_json::json!({
			"$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
			"name": "plug1"
		})
		.to_string(),
	)
	.expect("plugin.json");
	std::fs::write(
		plugin_root.join("skills").join("skilltest-plug").join("SKILL.md"),
		"---\nname: skilltest-plug\ndescription: Plugin fixture\n---\n\nPLUG-BODY\n",
	)
	.expect("write SKILL.md");

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());
		let names: Vec<String> = find_all_skills_with_details()
			.into_iter()
			.map(|entry| entry.reference)
			.collect();
		for expected in ["skilltest-uni", "skilltest-plug"] {
			assert!(
				names.iter().any(|n| n == expected),
				"{expected} missing from discovery: {names:?}"
			);
		}

		// Each source also resolves by name through its own branch.
		let (_, _, uni) = find_skill_by_name_pub("skilltest-uni").expect("universal resolves");
		assert!(uni.contains("skilltest-uni-BODY"));
		let (_, dir, plug) = find_skill_by_name_pub("skilltest-plug").expect("plugin resolves");
		assert!(plug.contains("PLUG-BODY"));
		assert!(dir.starts_with(&plugin_root), "plugin skill dir: {dir:?}");
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_list_empty_reports_no_skills() {
	let _data = SharedDataDir::new();
	let _home = HomeGuard::new();
	let sid = "__skilltest_listempty".to_string();

	let workdir = tempfile::tempdir().expect("workdir");
	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());

		let result = execute_skill_tool(&skill_call(serde_json::json!({"action": "list"})))
			.await
			.expect("dispatch");
		assert!(!is_err(&result), "list failed: {}", text_of(&result));
		assert_eq!(
			text_of(&result),
			"No skills found. Add tap skills under agents/<namespace>/skills/<name>/SKILL.md for the owning agent namespace."
		);
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_env_gated_capability_skips_with_warning() {
	let _data = SharedDataDir::new();
	let sid = "__skilltest_envcap".to_string();

	write_tap_capability(
		"skilltest-envcap",
		"[[mcp.servers]]\nname = \"skilltest-envcap-srv\"\ntype = \"stdio\"\ncommand = \"echo\"\nargs = []\ntimeout_seconds = 30\ntools = []\nenv = { TOKEN = \"{{ENV:SKILLTEST_MISSING_VAR}}\" }\n",
	);

	let workdir = tempfile::tempdir().expect("workdir");
	write_project_skill(
		workdir.path(),
		"skilltest-envcap-skill",
		"description: Env-gated capability fixture\ncapabilities: skilltest-envcap\n",
	);

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-envcap-skill"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use failed: {}", text_of(&result));
		assert!(
			text_of(&result)
				.contains("⚠️ Capability 'skilltest-envcap' skipped — missing env vars: SKILLTEST_MISSING_VAR"),
			"got: {}",
			text_of(&result)
		);
		// The skill still activates without the unconfigured capability.
		assert!(crate::session::context::has_active_skill(
			&sid,
			"skilltest-envcap-skill"
		));
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_does_not_claim_an_enabled_server_when_its_grant_fails() {
	let _data = SharedDataDir::new();
	let sid = "__skilltest_refcap".to_string();

	write_tap_capability(
		"skilltest-refcap",
		"[[mcp.servers]]\nname = \"skilltest-refcap-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n",
	);

	let workdir = tempfile::tempdir().expect("workdir");
	write_project_skill(
		workdir.path(),
		"skilltest-refcap-skill",
		"description: Refcount capability fixture\ncapabilities: skilltest-refcap\n",
	);

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());

		// A builtin can be enabled independently, but dynamic grant setup for it fails.
		crate::mcp::runtime::dynamic::register_server(crate::config::McpServerConfig::builtin(
			"skilltest-refcap-srv",
			30,
			vec![],
		))
		.expect("register");
		crate::session::context::enable_dynamic_server_for_session(&sid, "skilltest-refcap-srv", Vec::new());

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-refcap-skill"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use failed: {}", text_of(&result));
		assert!(
			!text_of(&result).contains("Loaded capability 'skilltest-refcap'"),
			"got: {}",
			text_of(&result)
		);

		assert!(crate::session::context::take_skill_capability_servers(&sid, "skilltest-refcap-skill").is_empty());
		assert!(
			crate::session::context::get_dynamic_server_for_session(&sid, "skilltest-refcap-srv")
				.is_some_and(|(_, enabled)| enabled)
		);
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_capability_enable_failures_fail_open() {
	let _data = SharedDataDir::new();
	let sid = "__skilltest_capfail".to_string();

	// Empty command: registration itself is rejected.
	write_tap_capability(
		"skilltest-badreg",
		"[[mcp.servers]]\nname = \"skilltest-badreg-srv\"\ntype = \"stdio\"\ncommand = \"\"\nargs = []\ntimeout_seconds = 30\ntools = []\n",
	);
	// Valid registration, but the command cannot be spawned.
	write_tap_capability(
		"skilltest-broken",
		"[[mcp.servers]]\nname = \"skilltest-broken-srv\"\ntype = \"stdio\"\ncommand = \"definitely-not-a-real-binary-xyz\"\nargs = []\ntimeout_seconds = 30\ntools = []\n",
	);

	let workdir = tempfile::tempdir().expect("workdir");
	write_project_skill(
		workdir.path(),
		"skilltest-capfail-skill",
		"description: Broken capability fixture\ncapabilities: skilltest-badreg skilltest-broken\n",
	);

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-capfail-skill"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use must fail open: {}", text_of(&result));
		let text = text_of(&result);
		// Both capabilities must RESOLVE (no "not found") so the assertions
		// below prove the registration/enable failure branches, not a parse skip.
		// Match the resolution message itself: on Windows the spawn failure of
		// the broken server reads "program not found".
		for capability in ["skilltest-badreg", "skilltest-broken"] {
			assert!(
				!text.contains(&format!("Capability '{capability}' not found")),
				"capabilities failed to resolve: {text}"
			);
		}
		assert!(
			!text.contains("Loaded capability 'skilltest-badreg'"),
			"unregistrable server must not load: {text}"
		);
		assert!(
			!text.contains("Loaded capability 'skilltest-broken'"),
			"unspawnable server must not load: {text}"
		);
		for (server, capability) in [
			("skilltest-badreg-srv", "skilltest-badreg"),
			("skilltest-broken-srv", "skilltest-broken"),
		] {
			assert!(
				text.contains(&format!(
					"Server '{server}' of capability '{capability}' failed to load: "
				)),
				"the model must learn why the server is missing: {text}"
			);
		}
		assert!(crate::session::context::has_active_skill(
			&sid,
			"skilltest-capfail-skill"
		));
		// Neither broken server became skill-owned.
		let owned = crate::session::context::take_skill_capability_servers(&sid, "skilltest-capfail-skill");
		assert!(owned.is_empty(), "broken servers must not be owned: {owned:?}");
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_plugin_servers_fail_open() {
	let _data = SharedDataDir::new();
	let _home = HomeGuard::new();
	let sid = "__skilltest_plugfail".to_string();

	let workdir = tempfile::tempdir().expect("workdir");
	let plugin_root = workdir.path().join(".agents").join("plugins").join("plug2");
	std::fs::create_dir_all(plugin_root.join("skills").join("skilltest-plugfail")).expect("dirs");
	std::fs::write(
		plugin_root.join("plugin.json"),
		serde_json::json!({
			"$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
			"name": "plug2"
		})
		.to_string(),
	)
	.expect("plugin.json");
	std::fs::write(
		plugin_root.join("skills").join("skilltest-plugfail").join("SKILL.md"),
		"---\nname: skilltest-plugfail\ndescription: Plugin server fixture\n---\n\nPLUGFAIL-BODY\n",
	)
	.expect("write SKILL.md");
	// mcp.json with an unspawnable stdio server: the plugin branch must run
	// and fail open — the skill activates without the server.
	std::fs::write(
		plugin_root.join("mcp.json"),
		serde_json::json!({
			"$schema": "https://agent-plugins.org/schemas/1.0.0/mcp.schema.json",
			"mcpServers": {
				"plug2-srv": {
					"type": "stdio",
					"command": "no-such-binary-xyz",
					"args": [],
					"env": {}
				}
			}
		})
		.to_string(),
	)
	.expect("mcp.json");

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-plugfail"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use must fail open: {}", text_of(&result));
		let text = text_of(&result);
		assert!(
			!text.contains("Loaded plugin 'plug2'"),
			"unspawnable plugin server must not load: {text}"
		);
		assert!(
			text.contains("Server 'plug2-srv' of plugin 'plug2' failed to load: "),
			"got: {text}"
		);
		assert!(crate::session::context::has_active_skill(&sid, "skilltest-plugfail"));
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_appends_resource_catalog() {
	let _data = SharedDataDir::new();
	let _home = HomeGuard::new();
	let sid = "__skilltest_resources".to_string();

	let workdir = tempfile::tempdir().expect("workdir");
	let skill_dir = workdir.path().join(".agents").join("skills").join("skilltest-res");
	std::fs::create_dir_all(skill_dir.join("scripts")).expect("scripts dir");
	std::fs::write(
		skill_dir.join("SKILL.md"),
		"---\nname: skilltest-res\ndescription: Resource catalog fixture\n---\n\nRES-BODY\n",
	)
	.expect("write SKILL.md");
	std::fs::write(skill_dir.join("scripts").join("hello.sh"), "#!/bin/sh\necho hi\n").expect("write script");

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());
		crate::session::inbox::init_inbox_for_session();

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-res"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use failed: {}", text_of(&result));

		// Non-silent use queues the injection (with resource catalog) in the
		// session inbox for the main loop to process.
		let injected = crate::session::inbox::try_pop_inbox_message().expect("skill content queued in inbox");
		assert!(
			injected.content.contains("## Skill Resources"),
			"resource catalog missing from injection: {}",
			injected.content
		);
		assert!(
			injected.content.contains("hello.sh"),
			"script entry missing from catalog: {}",
			injected.content
		);
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_forget_offload_failure_still_reports() {
	let _data = SharedDataDir::new();
	let _home = HomeGuard::new();
	let sid = "__skilltest_ghostoffload".to_string();

	let workdir = tempfile::tempdir().expect("workdir");
	write_project_skill(workdir.path(), "skilltest-ghost", "description: Ghost server fixture\n");

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());

		crate::session::context::add_active_skill(&sid, "skilltest-ghost");
		// A server nobody registered: disable fails (logged), remove returns
		// None, and the offload is still reported.
		crate::session::context::set_skill_capability_servers(
			&sid,
			"skilltest-ghost",
			vec!["skilltest-ghost-srv".to_string()],
		);

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "forget", "name": "skilltest-ghost"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "forget failed: {}", text_of(&result));
		assert!(
			text_of(&result).contains("offloaded servers: skilltest-ghost-srv"),
			"got: {}",
			text_of(&result)
		);
		assert!(!crate::session::context::has_active_skill(&sid, "skilltest-ghost"));
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

// ---------------------------------------------------------------------------
// A skill's `capabilities:` must bring everything the capability brings: its
// install scripts, and its tools on a server the role already runs.
// ---------------------------------------------------------------------------

/// Write a tap dep script fixture: `deps/<entry>.sh`.
fn write_tap_dep(entry: &str, body: &str) {
	let path = crate::directories::get_octomind_data_dir()
		.expect("data dir")
		.join("taps")
		.join("muvon")
		.join("octomind-tap")
		.join("deps")
		.join(format!("{entry}.sh"));
	std::fs::create_dir_all(path.parent().expect("dep parent")).expect("deps dir");
	std::fs::write(path, body).expect("write dep script");
}

/// A role that runs `orchestration` with only `schedule` and `monitor`.
fn restricted_orchestration_config() -> crate::config::Config {
	let mut config = skill_config();
	config.mcp.servers.retain(|s| s.name() != "orchestration");
	config.mcp.servers.push(crate::config::McpServerConfig::builtin(
		"orchestration",
		30,
		vec!["schedule".to_string(), "monitor".to_string()],
	));
	config
}

const GRANT_TAP_ON_ORCHESTRATION: &str = "[[mcp.servers]]\nname = \"orchestration\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n\n[roles.mcp]\nallowed_tools = [\"orchestration:tap\"]\n";

#[tokio::test]
#[serial]
async fn test_skill_use_installs_capability_deps() {
	let _data = SharedDataDir::new();
	let sid = "__skilltest_capdeps".to_string();
	let marker_dir = tempfile::tempdir().expect("marker dir");
	let marker = marker_dir.path().join("installed");

	write_tap_capability("skilltest-depcap", "[deps]\nrequire = [\"skilltest/probe\"]\n");
	write_tap_dep("skilltest/probe", &format!("touch '{}'\n", marker.display()));

	let workdir = tempfile::tempdir().expect("workdir");
	write_project_skill(
		workdir.path(),
		"skilltest-depcap-skill",
		"description: Deps-only capability fixture\ncapabilities: skilltest-depcap\n",
	);

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-depcap-skill"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use failed: {}", text_of(&result));
		assert!(marker.exists(), "the capability's dep script must run");
		assert!(
			text_of(&result).contains("Loaded capability 'skilltest-depcap' (installed: skilltest/probe)"),
			"got: {}",
			text_of(&result)
		);
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_capability_install_failure_fails_open() {
	let _data = SharedDataDir::new();
	let sid = "__skilltest_capdepsfail".to_string();

	write_tap_capability("skilltest-baddep", "[deps]\nrequire = [\"skilltest/broken\"]\n");
	write_tap_dep("skilltest/broken", "echo 'installer exploded' >&2\nexit 3\n");

	let workdir = tempfile::tempdir().expect("workdir");
	write_project_skill(
		workdir.path(),
		"skilltest-baddep-skill",
		"description: Failing install fixture\ncapabilities: skilltest-baddep\n",
	);

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-baddep-skill"}),
		))
		.await
		.expect("dispatch");
		let text = text_of(&result);
		assert!(!is_err(&result), "use must fail open: {text}");
		assert!(
			text.contains("⚠️ Capability 'skilltest-baddep' install failed"),
			"got: {text}"
		);
		assert!(text.contains("installer exploded"), "got: {text}");
		assert!(crate::session::context::has_active_skill(
			&sid,
			"skilltest-baddep-skill"
		));
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_grants_capability_tools_on_role_server() {
	let _data = SharedDataDir::new();
	let sid = "__skilltest_capgrant".to_string();
	write_tap_capability("skilltest-grantcap", GRANT_TAP_ON_ORCHESTRATION);

	let workdir = tempfile::tempdir().expect("workdir");
	write_project_skill(
		workdir.path(),
		"skilltest-grant-skill",
		"description: Role-server grant fixture\ncapabilities: skilltest-grantcap\n",
	);
	let config = restricted_orchestration_config();
	crate::mcp::tool_map::isolate_session_tool_map(&sid);

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());
		crate::mcp::tool_map::initialize_tool_map(&config)
			.await
			.expect("init tool map");
		assert!(crate::mcp::tool_map::get_server_for_tool("tap").is_none());

		let result = super::execute_skill_tool(
			&skill_call(serde_json::json!({"action": "use", "name": "skilltest-grant-skill"})),
			&config,
		)
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use failed: {}", text_of(&result));
		assert!(
			crate::mcp::tool_map::get_server_for_tool("tap").is_some(),
			"the capability's tool must be routable on the role's server"
		);
		assert_eq!(
			crate::config::runtime_overlay::extras_for_server("orchestration"),
			vec!["tap".to_string()]
		);
		// The role's own server is not re-registered as a skill-owned one.
		assert!(crate::session::context::get_dynamic_server_for_session(&sid, "orchestration").is_none());

		let result = super::execute_skill_tool(
			&skill_call(serde_json::json!({"action": "forget", "name": "skilltest-grant-skill"})),
			&config,
		)
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "forget failed: {}", text_of(&result));
		assert!(crate::mcp::tool_map::get_server_for_tool("tap").is_none());
		assert!(crate::mcp::tool_map::get_server_for_tool("schedule").is_some());
		assert!(crate::config::runtime_overlay::extras_for_server("orchestration").is_empty());
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_forget_keeps_tool_an_active_capability_grants() {
	let _data = SharedDataDir::new();
	let sid = "__skilltest_capgrantshared".to_string();
	write_tap_capability("skilltest-grantcap", GRANT_TAP_ON_ORCHESTRATION);

	let workdir = tempfile::tempdir().expect("workdir");
	write_project_skill(
		workdir.path(),
		"skilltest-grant-skill",
		"description: Role-server grant fixture\ncapabilities: skilltest-grantcap\n",
	);
	let config = restricted_orchestration_config();
	crate::mcp::tool_map::isolate_session_tool_map(&sid);

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());
		crate::mcp::tool_map::initialize_tool_map(&config)
			.await
			.expect("init tool map");

		for action in ["use", "forget"] {
			if action == "forget" {
				// The capability is now also active by itself and grants the same tool.
				crate::config::runtime_overlay::set_capability_extras(
					"skilltest-grantcap",
					std::collections::HashMap::from([("orchestration".to_string(), vec!["tap".to_string()])]),
				);
			}
			let result = super::execute_skill_tool(
				&skill_call(serde_json::json!({"action": action, "name": "skilltest-grant-skill"})),
				&config,
			)
			.await
			.expect("dispatch");
			assert!(!is_err(&result), "{action} failed: {}", text_of(&result));
		}

		assert!(
			crate::mcp::tool_map::get_server_for_tool("tap").is_some(),
			"forget must not strip a tool the active capability still grants"
		);
		crate::config::runtime_overlay::clear_capability_extras("skilltest-grantcap");
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_session_cleanup_drops_skill_tool_grants() {
	let _data = SharedDataDir::new();
	let sid = "__skilltest_capgrantcleanup".to_string();
	write_tap_capability("skilltest-grantcap", GRANT_TAP_ON_ORCHESTRATION);

	let workdir = tempfile::tempdir().expect("workdir");
	write_project_skill(
		workdir.path(),
		"skilltest-grant-skill",
		"description: Role-server grant fixture\ncapabilities: skilltest-grantcap\n",
	);
	let config = restricted_orchestration_config();
	crate::mcp::tool_map::isolate_session_tool_map(&sid);

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());
		crate::mcp::tool_map::initialize_tool_map(&config)
			.await
			.expect("init tool map");
		let result = super::execute_skill_tool(
			&skill_call(serde_json::json!({"action": "use", "name": "skilltest-grant-skill"})),
			&config,
		)
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use failed: {}", text_of(&result));
	})
	.await;

	crate::session::context::cleanup_session(&sid);
	assert!(crate::config::runtime_overlay::extras_for_server("orchestration").is_empty());
}

/// A capability fixture that starts the stub stdio server (one tool: `echo`)
/// under `server_name` and allows only `allowed_tool` on it.
fn stub_server_capability(server_name: &str, allowed_tool: &str) -> String {
	let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/mcp_stub_server.py");
	let python = if cfg!(windows) { "python" } else { "python3" };
	format!(
		"[[mcp.servers]]\nname = \"{server_name}\"\ntype = \"stdio\"\ncommand = \"{python}\"\nargs = ['{script}']\ntimeout_seconds = 30\ntools = []\n\n[roles.mcp]\nallowed_tools = [\"{server_name}:{allowed_tool}\"]\n"
	)
}

#[tokio::test]
#[serial]
async fn test_skill_use_applies_capability_tool_filter_to_new_server() {
	let _data = SharedDataDir::new();
	let sid = "__skilltest_capfilter".to_string();
	write_tap_capability(
		"skilltest-stub-open",
		&stub_server_capability("skilltest-stub-open-srv", "echo"),
	);
	write_tap_capability(
		"skilltest-stub-closed",
		&stub_server_capability("skilltest-stub-closed-srv", "not_echo"),
	);

	let workdir = tempfile::tempdir().expect("workdir");
	write_project_skill(
		workdir.path(),
		"skilltest-filter-skill",
		"description: Tool filter fixture\ncapabilities: skilltest-stub-open skilltest-stub-closed\n",
	);

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-filter-skill"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use failed: {}", text_of(&result));

		let tools_of = |server: &str| -> Vec<String> {
			crate::mcp::runtime::dynamic::get_functions(server)
				.unwrap_or_else(|| panic!("server '{server}' must be enabled: {}", text_of(&result)))
				.into_iter()
				.map(|f| f.name)
				.collect()
		};
		assert_eq!(tools_of("skilltest-stub-open-srv"), vec!["echo".to_string()]);
		assert!(
			tools_of("skilltest-stub-closed-srv").is_empty(),
			"a tool the capability does not allow must not be exposed"
		);

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "forget", "name": "skilltest-filter-skill"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "forget failed: {}", text_of(&result));
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn test_skill_use_capabilities_sharing_a_server_add_up_their_tools() {
	let _data = SharedDataDir::new();
	let sid = "__skilltest_capshared".to_string();
	let server = "skilltest-stub-shared-srv";
	write_tap_capability("skilltest-shared-none", &stub_server_capability(server, "not_echo"));
	write_tap_capability("skilltest-shared-echo", &stub_server_capability(server, "echo"));

	let workdir = tempfile::tempdir().expect("workdir");
	write_project_skill(
		workdir.path(),
		"skilltest-shared-both",
		"description: Shared server fixture\ncapabilities: skilltest-shared-none skilltest-shared-echo\n",
	);
	write_project_skill(
		workdir.path(),
		"skilltest-shared-narrow",
		"description: Shared server fixture\ncapabilities: skilltest-shared-none\n",
	);

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid.to_string(), workdir.path().to_path_buf());
		let exposed = || -> Vec<String> {
			crate::mcp::runtime::dynamic::get_functions(server)
				.expect("server enabled")
				.into_iter()
				.map(|f| f.name)
				.collect()
		};

		// The second capability widens the server the first one started.
		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-shared-both"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use failed: {}", text_of(&result));
		assert_eq!(exposed(), vec!["echo".to_string()]);

		// A later skill with a narrower allow-list takes nothing away.
		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-shared-narrow"}),
		))
		.await
		.expect("dispatch");
		assert!(!is_err(&result), "use failed: {}", text_of(&result));
		assert_eq!(exposed(), vec!["echo".to_string()]);

		for skill in ["skilltest-shared-both", "skilltest-shared-narrow"] {
			let result = execute_skill_tool(&skill_call(serde_json::json!({"action": "forget", "name": skill})))
				.await
				.expect("dispatch");
			assert!(!is_err(&result), "forget failed: {}", text_of(&result));
		}
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

// ---------------------------------------------------------------------------
// Another namespace's tap skill: listed by reference, loaded as instructions only
// ---------------------------------------------------------------------------

/// The default tap's on-disk directory inside the current data dir.
/// `get_taps()` never clones — creating the directory is enough, no network.
#[cfg(feature = "tui")]
fn default_tap_dir() -> std::path::PathBuf {
	crate::directories::get_octomind_data_dir()
		.expect("data dir")
		.join("taps")
		.join("muvon")
		.join("octomind-tap")
}

/// A tap skill owned by `owner` under `tap_root`: the agent manifest that makes
/// `owner` a namespace plus `agents/<owner>/skills/<name>/SKILL.md`.
fn install_tap_skill(
	tap_root: &std::path::Path,
	owner: &str,
	name: &str,
	frontmatter_extra: &str,
	body: &str,
) -> std::path::PathBuf {
	let agent = tap_root.join("agents").join(owner);
	std::fs::create_dir_all(&agent).expect("agent dir");
	std::fs::write(agent.join("default.toml"), "# Title: T\n# Description: D\n").expect("manifest");
	let skill_dir = agent.join("skills").join(name);
	std::fs::create_dir_all(&skill_dir).expect("skill dir");
	std::fs::write(
		skill_dir.join("SKILL.md"),
		format!("---\nname: {name}\ndescription: {name} skill\n{frontmatter_extra}---\n\n{body}\n"),
	)
	.expect("SKILL.md");
	skill_dir
}

#[cfg(feature = "tui")]
async fn skill_action(action: &str, name: &str) -> McpToolResult {
	execute_skill_tool(&skill_call(serde_json::json!({"action": action, "name": name})))
		.await
		.expect("dispatch")
}

#[cfg(feature = "tui")]
async fn skill_list(pattern: &str) -> String {
	let result = execute_skill_tool(&skill_call(serde_json::json!({"action": "list", "pattern": pattern})))
		.await
		.expect("list dispatches");
	assert!(!result.is_error(), "{}", result.extract_content());
	result.extract_content()
}

/// Run `/skill <arg>` as the developer role and return the typed output's data.
#[cfg(feature = "tui")]
async fn command_skill(
	session: &mut crate::session::chat::session::ChatSession,
	config: &mut crate::config::Config,
	arg: &str,
) -> serde_json::Value {
	use crate::session::chat::session::commands::{CommandOutput, CommandResult};
	let (_sender, cancelled) = tokio::sync::watch::channel(false);
	let result = session
		.process_command(&format!("/skill {arg}"), config, "developer", cancelled)
		.await
		.expect("command");
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected handled output")
	};
	let CommandOutput::Skill { data } = *output else {
		panic!("expected skill output")
	};
	data
}

// Exercises the terminal command completer too, which only the `tui` build has.
#[cfg(feature = "tui")]
#[tokio::test]
#[serial]
async fn foreign_tap_skills_list_load_and_forget_by_reference_in_both_surfaces() {
	use crate::session::chat::session::ChatSession;
	use crate::session::chat_helper::CommandCompleter;
	use crate::session::context::{
		active_tap_skills, cleanup_session, has_active_skill, set_session_role, with_session_id,
	};

	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	let _home = HomeGuard::new();
	let data_dir = crate::directories::get_octomind_data_dir().expect("data dir");
	let tap = default_tap_dir();

	// A capability the foreign skill declares: loading it would register its server.
	write_tap_capability(
		"skilltest-xcap",
		"[[mcp.servers]]\nname = \"skilltest-xcap-srv\"\ntype = \"builtin\"\ntimeout_seconds = 30\ntools = []\n",
	);
	let writer_skill = install_tap_skill(
		&tap,
		"writer",
		"skilltest-xnotes",
		"capabilities: skilltest-xcap\n",
		"WRITER-NOTES",
	);
	std::fs::create_dir_all(writer_skill.join("scripts")).expect("scripts dir");
	std::fs::write(writer_skill.join("scripts").join("hello.sh"), "#!/bin/sh\necho hi\n").expect("script");
	std::fs::write(writer_skill.join("validate"), "#!/bin/sh\nexit 1\n").expect("validate");
	// A same-name skill in a second foreign namespace and in the session's own.
	install_tap_skill(&tap, "reviewer", "skilltest-xnotes", "", "REVIEWER-NOTES");
	install_tap_skill(&tap, "developer", "skilltest-xnotes", "", "DEV-NOTES");
	// The same namespace and name in two taps: the user tap is listed first and wins.
	let alt_tap = data_dir.join("taps").join("acme").join("octomind-alt");
	install_tap_skill(&alt_tap, "writer", "skilltest-xfirst", "", "ACME-FIRST");
	install_tap_skill(&tap, "writer", "skilltest-xfirst", "", "BUILTIN-FIRST");
	std::fs::write(
		data_dir.join("taps.toml"),
		format!(
			"[[taps]]\nname = \"acme/alt\"\nlocal_path = {}\n",
			toml::Value::String(alt_tap.to_string_lossy().into_owned())
		),
	)
	.expect("taps.toml");

	let mut config = skill_config();
	let sid = "__skilltest_foreign_refs".to_string();
	set_session_role(&sid, "developer");
	with_session_id(sid.clone(), async {
		crate::session::inbox::init_inbox_for_session();
		// Listing: the own namesake bare, every foreign skill under its own identity.
		let entries = find_all_skills_with_details();
		let entry = |reference: &str| {
			entries
				.iter()
				.find(|entry| entry.reference == reference)
				.unwrap_or_else(|| {
					panic!(
						"{reference} missing: {:?}",
						entries.iter().map(|e| &e.reference).collect::<Vec<_>>()
					)
				})
		};
		assert_eq!(entry("skilltest-xnotes").foreign_namespace(), None);
		assert_eq!(entry("writer/skilltest-xnotes").foreign_namespace(), Some("writer"));
		assert_eq!(entry("reviewer/skilltest-xnotes").foreign_namespace(), Some("reviewer"));
		assert_eq!(
			entries
				.iter()
				.filter(|entry| entry.reference.ends_with("/skilltest-xfirst"))
				.count(),
			1,
			"one identity per namespace and name"
		);

		// Bare lookup precedence is untouched: the own namesake wins, a reference is not a path.
		assert!(find_skill_by_name_pub("skilltest-xnotes")
			.expect("own namesake")
			.2
			.contains("DEV-NOTES"));
		assert!(find_skill_by_name_pub("writer/skilltest-xnotes").is_none());

		// skill(action=list): the reference, its namespace, instructions only.
		let list = skill_list("skilltest-xnotes").await;
		assert!(list.contains("**skilltest-xnotes**"), "{list}");
		assert!(
			list.contains("**writer/skilltest-xnotes** [writer · instructions only]"),
			"{list}"
		);
		assert!(
			list.contains("**reviewer/skilltest-xnotes** [reviewer · instructions only]"),
			"{list}"
		);

		// use by reference (the model's path): instructions only, active under the
		// reference with its real owner. No capability, server or script is touched.
		let used = skill_action("use", "writer/skilltest-xnotes").await;
		assert!(!used.is_error(), "{}", used.extract_content());
		let used_text = text_of(&used);
		assert!(
			used_text.contains("Skill 'writer/skilltest-xnotes' is now active."),
			"{used_text}"
		);
		assert!(used_text.contains("instructions only"), "{used_text}");
		assert!(!used_text.contains("Loaded capability"), "{used_text}");
		assert!(!used_text.contains("missing tools"), "{used_text}");
		assert!(crate::session::context::get_dynamic_server_for_session(&sid, "skilltest-xcap-srv").is_none());
		assert_eq!(
			active_tap_skills(&sid),
			vec![("writer/skilltest-xnotes".to_string(), "writer".to_string())]
		);
		let queued = crate::session::inbox::try_pop_inbox_message().expect("queued for injection");
		assert!(queued
			.content
			.contains("<skill name=\"writer/skilltest-xnotes\" tap_namespace=\"writer\""));
		assert!(queued.content.contains("WRITER-NOTES"));
		assert!(
			!queued.content.contains("hello.sh"),
			"no resource catalog for another namespace's skill"
		);
		assert!(
			crate::session::inbox::try_pop_inbox_message().is_none(),
			"one injection"
		);

		// The reference is the identity: again is already-active, the bare name is the own skill.
		assert!(text_of(&skill_action("use", "writer/skilltest-xnotes").await).contains("is already active"));
		skill_action("use", "skilltest-xnotes").await;
		let own_queued = crate::session::inbox::try_pop_inbox_message().expect("own skill queued");
		assert!(own_queued.content.contains("DEV-NOTES"));
		let list = skill_list("skilltest-xnotes").await;
		assert!(list.contains("**skilltest-xnotes** ✓ [active]"), "{list}");
		assert!(
			list.contains("**writer/skilltest-xnotes** ✓ [active] [writer · instructions only]"),
			"{list}"
		);

		// forget by reference leaves the namesake alone; it is never an alias of them.
		let not_active = skill_action("forget", "reviewer/skilltest-xnotes").await;
		assert!(not_active.is_error(), "{}", not_active.extract_content());
		let forgot = skill_action("forget", "writer/skilltest-xnotes").await;
		assert!(!forgot.is_error(), "{}", forgot.extract_content());
		assert!(!has_active_skill(&sid, "writer/skilltest-xnotes"));
		assert!(has_active_skill(&sid, "skilltest-xnotes"));

		// First tap wins for the same namespace and name.
		skill_action("use", "writer/skilltest-xfirst").await;
		let first = crate::session::inbox::try_pop_inbox_message().expect("queued");
		assert!(first.content.contains("ACME-FIRST"), "{}", first.content);
		assert!(!first.content.contains("BUILTIN-FIRST"));
		skill_action("forget", "writer/skilltest-xfirst").await;

		// A reference is two validated names, never a path.
		for bad in [
			"../skilltest-xnotes",
			"writer/../skilltest-xnotes",
			"writer/",
			"/skilltest-xnotes",
			"writer/skilltest-xnotes/extra",
			"Writer/skilltest-xnotes",
			"writer/./skilltest-xnotes",
		] {
			for action in ["use", "use_manual_silent", "forget"] {
				let denied = skill_action(action, bad).await;
				assert!(denied.is_error(), "{action} {bad}: {}", denied.extract_content());
			}
		}

		// Preloads keep the bare lookup: a reference is not found there.
		let preload = skill_action("use_silent", "reviewer/skilltest-xnotes").await;
		assert!(preload.is_error(), "{}", preload.extract_content());
		assert!(!has_active_skill(&sid, "reviewer/skilltest-xnotes"));

		// Completion offers the references next to the bare names.
		let completion = "/skill writer/skilltest-x";
		let (_, suggestions) = CommandCompleter::new(&config, "developer").complete(completion, completion.len());
		for expected in ["writer/skilltest-xnotes", "writer/skilltest-xfirst"] {
			assert!(suggestions.iter().any(|s| s.replacement == expected), "{suggestions:?}");
		}
		let completion = "/skill skilltest-xno";
		let (_, suggestions) = CommandCompleter::new(&config, "developer").complete(completion, completion.len());
		assert_eq!(
			suggestions.iter().map(|s| s.replacement.as_str()).collect::<Vec<_>>(),
			["skilltest-xnotes"]
		);

		// /skill toggles by reference, then forgets by it.
		let mut session = ChatSession::for_tests(Vec::new());
		let data = command_skill(&mut session, &mut config, "writer/skilltest-xnotes").await;
		assert_eq!(data["subcommand"], "use", "{data}");
		assert_eq!(data["name"], "writer/skilltest-xnotes");
		let injected = &session.session.messages.last().expect("injected").content;
		assert!(injected.contains("<skill name=\"writer/skilltest-xnotes\" tap_namespace=\"writer\""));
		assert!(injected.contains("WRITER-NOTES"));
		assert!(!injected.contains("hello.sh"));
		let data = command_skill(&mut session, &mut config, "writer/skilltest-xnotes").await;
		assert_eq!(data["subcommand"], "forget", "{data}");
		assert!(!has_active_skill(&sid, "writer/skilltest-xnotes"));
		assert!(has_active_skill(&sid, "skilltest-xnotes"));

		// The own skill answers to its qualified alias and stays active under its bare name.
		let data = command_skill(&mut session, &mut config, "developer/skilltest-xnotes").await;
		assert_eq!(data["subcommand"], "forget", "{data}");
		assert_eq!(data["name"], "skilltest-xnotes");
		let data = command_skill(&mut session, &mut config, "developer/skilltest-xnotes").await;
		assert_eq!(data["subcommand"], "use", "{data}");
		assert_eq!(data["name"], "skilltest-xnotes");
		assert!(has_active_skill(&sid, "skilltest-xnotes"));
		assert!(!has_active_skill(&sid, "developer/skilltest-xnotes"));

		let data = command_skill(&mut session, &mut config, "writer/no-such-skill").await;
		assert_eq!(data["subcommand"], "error", "{data}");
		assert!(data["message"].as_str().expect("message").contains("not found"));

		// The /skill list shows every identity and the namespace it comes from; a
		// foreign entry offers no scripts even when the skill directory has them.
		let data = command_skill(&mut session, &mut config, "*skilltest-xnotes*").await;
		assert_eq!(data["total"], 3, "{data}");
		let listed: Vec<(String, serde_json::Value, serde_json::Value)> = data["skills"]
			.as_array()
			.expect("skills array")
			.iter()
			.map(|skill| {
				(
					skill["name"].as_str().expect("name").to_string(),
					skill["namespace"].clone(),
					skill["scripts"].clone(),
				)
			})
			.collect();
		assert_eq!(
			listed,
			vec![
				("skilltest-xnotes".to_string(), serde_json::Value::Null, json!([])),
				("reviewer/skilltest-xnotes".to_string(), json!("reviewer"), json!([])),
				("writer/skilltest-xnotes".to_string(), json!("writer"), json!([])),
			]
		);
	})
	.await;
	cleanup_session(&sid);
}

// ---------------------------------------------------------------------------
// tap_routing_texts: the skill texts the tap routing rescue ranks
// ---------------------------------------------------------------------------

use crate::agent::taps::Tap;

fn routing_tap(name: &str) -> Tap {
	Tap {
		name: name.to_string(),
		local_path: None,
	}
}

#[test]
#[serial]
fn tap_routing_texts_join_frontmatter_title_and_description() {
	let _data = SharedDataDir::new();
	let tap = routing_tap("acme/alt");
	let root = tap.local_dir().expect("local dir");
	install_tap_skill(&root, "developer", "skilltest-titled", "title: Titled Skill\n", "BODY");
	install_tap_skill(
		&root,
		"developer",
		"skilltest-quoted",
		"title: 'Quoted Title'\n",
		"BODY",
	);
	// A title only in the body, an empty one, or none at all: no candidate.
	install_tap_skill(
		&root,
		"developer",
		"skilltest-body",
		"",
		"title: Body Title\n# Body Heading\n",
	);
	install_tap_skill(&root, "developer", "skilltest-empty", "title:   \n", "BODY");
	install_tap_skill(&root, "developer", "skilltest-untitled", "", "BODY");
	// A title without a description is a candidate; no separator is left dangling.
	let bare = install_tap_skill(&root, "developer", "skilltest-bare", "", "");
	std::fs::write(
		bare.join("SKILL.md"),
		"---\nname: skilltest-bare\ndescription:\ntitle: Bare Title\n---\n",
	)
	.expect("SKILL.md");

	let taps = [tap];
	assert_eq!(
		tap_routing_texts(&taps, "developer"),
		[
			"Bare Title",
			"Quoted Title. skilltest-quoted skill",
			"Titled Skill. skilltest-titled skill"
		]
	);
	// The namespace is the caller's: another one owns none of these skills.
	assert!(tap_routing_texts(&taps, "reviewer").is_empty());
}

#[test]
#[serial]
fn tap_routing_texts_follow_tap_order_and_path_ownership() {
	let _data = SharedDataDir::new();
	let user_tap = routing_tap("acme/alt");
	let built_in = routing_tap("muvon/tap");
	let user_root = user_tap.local_dir().expect("local dir");
	let built_in_root = built_in.local_dir().expect("local dir");
	// The same bare name in two taps: the first tap's skill wins it, titled or not.
	install_tap_skill(&user_root, "developer", "skilltest-clash", "", "USER");
	install_tap_skill(
		&built_in_root,
		"developer",
		"skilltest-clash",
		"title: Built-in Title\n",
		"BUILTIN",
	);
	install_tap_skill(
		&built_in_root,
		"developer",
		"skilltest-owned",
		"title: Owned Title\n",
		"BODY",
	);
	// Another namespace's skill and the tap-wide shared directory own nothing here.
	install_tap_skill(
		&built_in_root,
		"writer",
		"skilltest-foreign",
		"title: Foreign Title\n",
		"BODY",
	);
	let shared = built_in_root.join("skills").join("skilltest-shared");
	std::fs::create_dir_all(&shared).expect("shared dir");
	std::fs::write(
		shared.join("SKILL.md"),
		"---\nname: skilltest-shared\ndescription: shared skill\ntitle: Shared Title\n---\n",
	)
	.expect("SKILL.md");
	// A name that differs from its directory is not a valid skill.
	let mismatched = install_tap_skill(
		&built_in_root,
		"developer",
		"skilltest-mismatch",
		"title: Mismatch\n",
		"",
	);
	std::fs::write(
		mismatched.join("SKILL.md"),
		"---\nname: other-name\ndescription: d\ntitle: Mismatch\n---\n",
	)
	.expect("SKILL.md");
	// An invalid entry claims nothing: a valid namesake in a later tap wins the name.
	install_tap_skill(
		&user_root,
		"developer",
		"skilltest-mismatch",
		"title: Valid Namesake\n",
		"",
	);

	assert_eq!(
		tap_routing_texts(&[user_tap.clone(), built_in.clone()], "developer"),
		[
			"Valid Namesake. skilltest-mismatch skill",
			"Owned Title. skilltest-owned skill"
		],
		"the untitled user skill claims its name; the built-in namesake does not stand in"
	);
	assert_eq!(
		tap_routing_texts(&[built_in.clone(), user_tap], "developer"),
		[
			"Built-in Title. skilltest-clash skill",
			"Owned Title. skilltest-owned skill",
			"Valid Namesake. skilltest-mismatch skill"
		]
	);
	assert_eq!(
		tap_routing_texts(&[built_in], "writer"),
		["Foreign Title. skilltest-foreign skill"]
	);
}

// ---------------------------------------------------------------------------
// Remote (MCP) skills, and the servers a plugin skill brings in.
// ---------------------------------------------------------------------------

/// A skill the plugin declares in its mcp.json comes up with the skill, and the
/// result says which servers it loaded. Fails if `execute_use` stops loading the
/// plugin servers (skill.rs:1675-1700).
#[tokio::test]
#[serial]
async fn a_plugin_skill_loads_the_servers_its_plugin_declares() {
	let _data = SharedDataDir::new();
	let server = crate::mcp::runtime::fake_mcp_server::spawn_fake_mcp_server().await;
	let _connected = ConnectedServerGuard("plug3-srv".to_string());
	let sid = "__skilltest_plugok".to_string();
	let _session = SessionScopeGuard(sid.clone());

	let workdir = tempfile::tempdir().expect("workdir");
	let plugin_root = workdir.path().join(".agents").join("plugins").join("plug3");
	std::fs::create_dir_all(plugin_root.join("skills").join("skilltest-plugok")).expect("dirs");
	std::fs::write(
		plugin_root.join("plugin.json"),
		serde_json::json!({
			"$schema": crate::mcp::runtime::plugin::PLUGIN_SCHEMA,
			"name": "plug3"
		})
		.to_string(),
	)
	.expect("plugin.json");
	std::fs::write(
		plugin_root.join("skills").join("skilltest-plugok").join("SKILL.md"),
		"---\nname: skilltest-plugok\ndescription: Plugin server fixture\n---\n\nPLUGOK-BODY\n",
	)
	.expect("SKILL.md");
	std::fs::write(
		plugin_root.join("mcp.json"),
		serde_json::json!({
			"$schema": "https://agent-plugins.org/schemas/1.0.0/mcp.schema.json",
			"mcpServers": {
				"plug3-srv": {"type": "streamable-http", "url": server.to_string()}
			}
		})
		.to_string(),
	)
	.expect("mcp.json");

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid, workdir.path().to_path_buf());

		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skilltest-plugok"}),
		))
		.await
		.expect("dispatch");

		assert!(!is_err(&result), "use must succeed: {}", text_of(&result));
		let text = text_of(&result);
		assert!(
			text.contains("Loaded plugin") && text.contains("(servers: plug3-srv)"),
			"the servers the plugin declares are reported as loaded: {text}"
		);
		assert!(crate::session::context::has_active_skill(&sid, "skilltest-plugok"));
	})
	.await;
}

/// An authored role has a fixed set of tools, so a skill capability grants it
/// nothing on the server the role already runs. Fails if the authored-role gate
/// at skill.rs:1362-1364 is removed.
#[tokio::test]
async fn an_authored_role_gets_no_capability_grant_on_the_server_it_runs() {
	// Nothing connects this server and nothing serialises the test: the
	// authored-role gate answers before any grant is computed.
	let role_server =
		crate::config::McpServerConfig::http("skilltest-authored-srv", "http://127.0.0.1:1", 10, vec!["echo".into()]);

	let mut config = skill_config();
	config.mcp.servers = vec![role_server.clone()];
	config.authored_grants = Some(
		[(
			"skilltest-authored-cap".to_string(),
			"skilltest-authored-srv".to_string(),
		)]
		.into(),
	);

	let granted = resolve_role_server_grant(&role_server, &["skilltest-authored-srv:echo".to_string()], &config).await;

	assert!(
		granted.is_empty(),
		"an authored role never gains a tool from a skill capability: {granted:?}"
	);
}

/// A skill an MCP skills server serves is listed under its server-qualified
/// reference and marked `[MCP]`, so the agent can tell it from a local skill.
/// Fails if `execute_list` stops chaining the remote entries (skill.rs:1256-1262)
/// or stops marking them (1325).
#[tokio::test]
#[serial]
async fn a_skills_server_skill_is_listed_under_its_server_qualified_reference() {
	let _data = SharedDataDir::new();
	// The list shows local skills first, one page at a time: skills installed under
	// the real HOME would push the remote entry off the first page.
	let _home = HomeGuard::new();
	let server = crate::mcp::runtime::fake_mcp_server::spawn_fake_skills_mcp_server().await;
	let _connected = ConnectedServerGuard("skilltest-remote-srv".to_string());
	let sid = "__skilltest_remote_list".to_string();
	let _session = SessionScopeGuard(sid.clone());
	let config = skill_config();

	crate::session::context::with_session_id(sid.clone(), async {
		crate::mcp::runtime::dynamic::register_server(crate::config::McpServerConfig::http(
			"skilltest-remote-srv",
			&server,
			10,
			vec![],
		))
		.expect("register the skills server");
		crate::mcp::runtime::dynamic::enable_server("skilltest-remote-srv", None, &config)
			.await
			.expect("connect the skills server");

		let result = execute_skill_tool(&skill_call(serde_json::json!({"action": "list"})))
			.await
			.expect("dispatch");

		assert!(!is_err(&result), "got: {}", text_of(&result));
		let text = text_of(&result);
		assert!(
			text.contains("skilltest-remote-srv:skill://fake/fake-remote-skill/SKILL.md"),
			"the remote skill is listed under its server-qualified reference: {text}"
		);
		assert!(text.contains("[MCP]"), "and marked as an MCP skill: {text}");
	})
	.await;
}

/// A skills server that cannot list its skills makes `skill list` an error
/// value: the agent is never left believing the server has no skills. Fails if
/// `execute_list` stops surfacing the failure (skill.rs:1243-1252).
#[tokio::test]
#[serial]
async fn a_skills_server_that_cannot_list_its_skills_makes_the_list_an_error() {
	let _data = SharedDataDir::new();
	let server = crate::mcp::runtime::fake_mcp_server::spawn_failing_skills_mcp_server().await;
	let _connected = ConnectedServerGuard("skilltest-broken-srv".to_string());
	let sid = "__skilltest_remote_broken".to_string();
	let _session = SessionScopeGuard(sid.clone());
	let config = skill_config();

	crate::session::context::with_session_id(sid.clone(), async {
		crate::mcp::runtime::dynamic::register_server(crate::config::McpServerConfig::http(
			"skilltest-broken-srv",
			&server,
			10,
			vec![],
		))
		.expect("register the skills server");
		crate::mcp::runtime::dynamic::enable_server("skilltest-broken-srv", None, &config)
			.await
			.expect("connect the skills server");

		let result = execute_skill_tool(&skill_call(serde_json::json!({"action": "list"})))
			.await
			.expect("dispatch");

		assert!(is_err(&result), "got: {}", text_of(&result));
		assert!(
			text_of(&result).contains("skills/list"),
			"the failure names the call that failed: {}",
			text_of(&result)
		);
	})
	.await;
}

/// A remote skill reference that cannot be loaded is an error value, and the
/// refusal says how to name a remote skill. Fails if `execute_use` stops routing
/// a `skill://` reference to the remote loader (skill.rs:1516-1522).
#[tokio::test]
#[serial]
async fn a_remote_skill_reference_that_cannot_be_loaded_is_an_error() {
	let sid = "__skilltest_remote_use".to_string();
	let _session = SessionScopeGuard(sid.clone());

	crate::session::context::with_session_id(sid.clone(), async {
		let result = execute_skill_tool(&skill_call(
			serde_json::json!({"action": "use", "name": "skill://nope/SKILL.md"}),
		))
		.await
		.expect("dispatch");

		assert!(is_err(&result), "got: {}", text_of(&result));
		assert!(
			text_of(&result).contains("server-qualified MCP skill reference"),
			"the refusal tells the agent how to name a remote skill: {}",
			text_of(&result)
		);
	})
	.await;
}

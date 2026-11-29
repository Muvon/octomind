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

use crate::config::Config;
use crate::session::chat::session::ChatSession;
use crate::session::CompressionKind;

fn template_config() -> Config {
	let mut config: Config =
		toml::from_str(&crate::config::template_with_assistant_role::template_with_assistant_role())
			.expect("parse default config template");
	config.build_role_map();
	config
}

fn system_message(content: &str) -> crate::session::Message {
	crate::session::Message {
		role: "system".to_string(),
		content: content.to_string(),
		..Default::default()
	}
}

#[test]
fn environment_block_formats_one_line_with_rounded_memory() {
	for (memory_kib, rounded_gb) in [(8_388_608, 8), (8_912_895, 8), (8_912_896, 9)] {
		let block = format_environment_block("linux", "x86_64", 6, Some(memory_kib));
		assert_eq!(
			block,
			format!(
				"<environment>OS: linux x86_64; CPU cores available: 6; memory: {} GB</environment>",
				rounded_gb
			)
		);
	}
}

#[test]
fn environment_block_omits_memory_when_unavailable() {
	assert_eq!(
		format_environment_block("macos", "aarch64", 10, None),
		"<environment>OS: macos aarch64; CPU cores available: 10</environment>"
	);
}

#[cfg(target_os = "linux")]
#[test]
fn cgroup_memory_limit_reads_bytes_and_unlimited() {
	assert_eq!(cgroup_memory_limit_kib("17179869184\n"), Some(16 * 1024 * 1024));
	assert_eq!(cgroup_memory_limit_kib("max\n"), None);
}

#[tokio::test]
#[serial_test::serial]
async fn resumed_session_with_compressions_gets_hint_appended() {
	let config = template_config();
	let mut session = ChatSession::for_tests(vec![system_message("base prompt")]);
	session
		.session
		.info
		.compression_stats
		.add_compression(CompressionKind::Conversation, 10, 5_000);

	setup_system_prompt_and_cache(&mut session, &config, "assistant", false)
		.await
		.expect("setup");

	let first = &session.session.messages[0];
	assert_eq!(first.role, "system");
	assert!(first.content.contains("<important>"));
	assert!(first.content.contains("<context_compression>"));

	// Every resume re-runs setup on the persisted prompt; it must keep one block.
	setup_system_prompt_and_cache(&mut session, &config, "assistant", false)
		.await
		.expect("setup");
	let content = &session.session.messages[0].content;
	assert_eq!(content.matches("<context_compression").count(), 1);
	assert_eq!(content.matches("<environment>").count(), 1);
}

/// A prompt persisted by an older build keeps instructions that build has
/// since dropped (and whose output it no longer strips); loading the session
/// must replace it with the prompt the current config defines.
#[tokio::test]
#[serial_test::serial]
async fn resumed_session_gets_its_stale_system_prompt_rebuilt() {
	let config = template_config();
	let stale = "old role prompt\n\nWrap facts in <evidence locator=\"src:loc\">…</evidence>.";
	let mut session = ChatSession::for_tests(vec![system_message(stale)]);

	setup_system_prompt_and_cache(&mut session, &config, "assistant", false)
		.await
		.expect("setup");

	let current_dir = crate::mcp::get_thread_working_directory();
	let expected = build_system_prompt(&current_dir, &config, "assistant").await;
	assert_eq!(session.session.messages[0].content, expected);
	assert!(!session.session.messages[0].content.contains("<evidence"));
	assert!(session.system_prompt_built);
}

/// The delegated flag is process-global; the test owns it for its serial span and leaves it clear.
#[tokio::test]
#[serial_test::serial]
async fn delegated_run_section_only_when_process_is_delegated() {
	let config = template_config();
	let current_dir = crate::mcp::get_thread_working_directory();

	crate::agent::inputs::reset_process_delegated();
	let before = build_system_prompt(&current_dir, &config, "assistant").await;
	assert!(!before.contains("<delegated_run>"));

	crate::agent::inputs::set_process_delegated();
	let after = build_system_prompt(&current_dir, &config, "assistant").await;
	crate::agent::inputs::reset_process_delegated();
	assert!(after.contains("<delegated_run>"));
	assert!(
		!after.contains("<autonomy>"),
		"a delegated run gets one no-reply section"
	);
}

/// Clients re-bind a live session ahead of every turn; only the first setup
/// after a load rebuilds, so the cached prefix is not rewritten each turn.
#[tokio::test]
#[serial_test::serial]
async fn rebinding_a_live_session_keeps_its_system_prompt() {
	let config = template_config();
	let mut session = ChatSession::for_tests(vec![system_message("stale")]);

	setup_system_prompt_and_cache(&mut session, &config, "assistant", false)
		.await
		.expect("setup");
	session.session.messages[0].content = "live prompt".to_string();
	setup_system_prompt_and_cache(&mut session, &config, "assistant", false)
		.await
		.expect("setup");

	assert_eq!(session.session.messages[0].content, "live prompt");
}

#[tokio::test]
async fn resumed_session_with_non_system_first_message_is_untouched() {
	let config = template_config();
	let mut session = ChatSession::for_tests(vec![crate::session::Message {
		role: "user".to_string(),
		content: "hello".to_string(),
		..Default::default()
	}]);
	session
		.session
		.info
		.compression_stats
		.add_compression(CompressionKind::Task, 4, 2_000);

	setup_system_prompt_and_cache(&mut session, &config, "assistant", false)
		.await
		.expect("setup");

	assert_eq!(session.session.messages[0].content, "hello");
}

#[tokio::test]
async fn fresh_session_non_interactive_builds_cached_system_prompt_and_welcome() {
	let config = template_config();
	let dir = tempfile::tempdir().expect("tempdir");
	crate::mcp::set_thread_working_directory(dir.path().to_path_buf());
	let mut session = ChatSession::for_tests(Vec::new());

	setup_system_prompt_and_cache(&mut session, &config, "assistant", false)
		.await
		.expect("setup");

	assert!(session.session.messages.len() >= 2);
	let system = &session.session.messages[0];
	assert_eq!(system.role, "system");
	assert!(!system.content.is_empty());
	assert_eq!(system.content.matches("<environment>").count(), 1);
	assert!(system.content.ends_with("</environment>"));
	assert!(
		!system.content.contains("Retrieve the verbatim archived messages"),
		"tool descriptions are sent as tool definitions; the system prompt must not repeat them"
	);
	assert!(system.content.contains("<important>"));
	assert!(
		system.cached,
		"anthropic model supports caching → system prompt must be marked cached"
	);
	let welcome = &session.session.messages[1];
	assert_eq!(welcome.role, "assistant");
	assert!(
		welcome.content.starts_with("Hello! Ready to code"),
		"unexpected welcome: {}",
		welcome.content
	);
}

#[tokio::test]
async fn fresh_session_non_interactive_loads_agents_file_as_instructions() {
	let config = template_config();
	let dir = tempfile::tempdir().expect("tempdir");
	std::fs::write(dir.path().join("AGENTS.md"), "Project rule: be terse.").expect("write AGENTS.md");
	crate::mcp::set_session_working_directory(dir.path().to_path_buf());
	let mut session = ChatSession::for_tests(Vec::new());

	setup_system_prompt_and_cache(&mut session, &config, "assistant", false)
		.await
		.expect("setup");

	assert_eq!(session.session.messages.len(), 3);
	let instructions = session.session.messages.last().expect("instructions message");
	assert_eq!(instructions.role, "user");
	assert!(
		instructions.content.starts_with("<instructions>\n"),
		"not wrapped: {}",
		instructions.content
	);
	assert!(instructions.content.contains("Project rule: be terse."));
}

#[tokio::test]
async fn fresh_session_interactive_adds_welcome_and_instructions() {
	let config = template_config();
	let dir = tempfile::tempdir().expect("tempdir");
	std::fs::write(dir.path().join("AGENTS.md"), "Project rule: be terse.").expect("write AGENTS.md");
	crate::mcp::set_session_working_directory(dir.path().to_path_buf());
	let mut session = ChatSession::for_tests(Vec::new());

	setup_system_prompt_and_cache(&mut session, &config, "assistant", true)
		.await
		.expect("setup");

	assert_eq!(session.session.messages.len(), 3);
	assert_eq!(session.session.messages[0].role, "system");
	assert_eq!(session.session.messages[1].role, "assistant");
	assert!(session.session.messages[1].content.starts_with("Hello! Ready to code"));
	let instructions = session.session.messages.last().expect("instructions message");
	assert_eq!(instructions.role, "user");
	assert!(instructions.content.contains("Project rule: be terse."));
}

#[tokio::test]
#[serial_test::serial]
async fn plugins_compose_the_status_instruction_from_registered_fields() {
	let mut config = template_config();
	config
		.plugins
		.push(toml::from_str("name = \"a\"\ntype = \"stdio\"\ncommand = \"prog\"\n").expect("plugin entry parses"));
	let current_dir = crate::mcp::get_thread_working_directory();

	// No plugin registered a field: octomind's base text.
	let bare = build_system_prompt(&current_dir, &config, "assistant").await;
	assert!(bare.contains(&crate::session::self_report::status_instruction(&[])));
	assert!(!bare.contains(crate::session::self_report::tests::SELF_REPORT_INSTRUCTION));

	let session_id = "prompt-setup-status-fields".to_string();
	let stub = crate::plugins::test_support::StubPlugin::new(&[]).init_field(
		"status_fields",
		serde_json::json!([{"name": "risk", "instruction": "Rate the risk.", "default": "low"}]),
	);
	crate::plugins::test_support::connect_stub(&session_id, "assistant", &current_dir, &stub).await;
	let fields = crate::plugins::status_fields(&session_id);
	let prompt = crate::session::context::with_session_id(session_id.clone(), async {
		build_system_prompt(&current_dir, &config, "assistant").await
	})
	.await;
	crate::plugins::end_session(&session_id);
	assert!(prompt.contains(&crate::session::self_report::status_instruction(&fields)));
	assert!(prompt.contains("Rate the risk."));
}

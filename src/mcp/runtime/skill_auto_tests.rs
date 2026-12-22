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

//! Pipeline tests for the skill auto-activation engine: OCTOMIND_SKILLS
//! env loading, `run_activation` gating + deterministic matching, and pool
//! initialization from tap skills. The inline `mod tests` covers the pure
//! helpers (intent gate, XML stripping, validate-script contract) — these
//! tests exercise the session-integrated paths.

use super::*;
use crate::directories::test_support::SharedDataDir;
use crate::mcp::runtime::fake_mcp_server::ConnectedServerGuard;
use crate::mcp::runtime::skill::ActivateCheck;
use crate::session::chat::session::ChatSession;
use crate::session::context::{
	add_active_skill, cleanup_session, has_active_skill, set_session_config, set_session_role, with_session_id,
};
use crate::session::Message;
use serial_test::serial;
use std::path::{Path, PathBuf};

/// Save/restore `OCTOMIND_SKILLS` around a test.
struct SkillsEnvGuard {
	previous: Option<std::ffi::OsString>,
}

impl SkillsEnvGuard {
	fn set(value: &str) -> Self {
		let previous = std::env::var_os("OCTOMIND_SKILLS");
		std::env::set_var("OCTOMIND_SKILLS", value);
		Self { previous }
	}

	fn remove() -> Self {
		let previous = std::env::var_os("OCTOMIND_SKILLS");
		std::env::remove_var("OCTOMIND_SKILLS");
		Self { previous }
	}
}

impl Drop for SkillsEnvGuard {
	fn drop(&mut self) {
		match self.previous.take() {
			Some(v) => std::env::set_var("OCTOMIND_SKILLS", v),
			None => std::env::remove_var("OCTOMIND_SKILLS"),
		}
	}
}

/// The default tap's on-disk directory inside the current data dir.
/// `get_taps()` never clones — creating the dir is enough, no network.
fn default_tap_dir() -> PathBuf {
	let dir = crate::directories::get_octomind_data_dir()
		.expect("data dir")
		.join("taps")
		.join("muvon")
		.join("octomind-tap");
	std::fs::create_dir_all(&dir).expect("create default tap dir");
	dir
}

fn write_file(path: &Path, content: &str) {
	std::fs::create_dir_all(path.parent().expect("parent")).expect("create dirs");
	std::fs::write(path, content).expect("write file");
}

fn test_config() -> crate::config::Config {
	toml::from_str(include_str!("../../../config-templates/default.toml")).expect("parse default config template")
}

/// SKILL.md fixture: frontmatter with name, description, domains and
/// optional AND-group rules (`rules:` list of `- check(args)` lines).
fn skill_md(name: &str, domains: &str, rules: &[&str]) -> String {
	let mut rules_block = String::new();
	if !rules.is_empty() {
		rules_block.push_str("rules:\n");
		for r in rules {
			rules_block.push_str(&format!("  - {r}\n"));
		}
	}
	format!(
		"---\nname: {name}\ndescription: Test skill {name}\ndomains: {domains}\n{rules_block}---\n\n# {name} body\n"
	)
}

/// Install a tap skill. The deprecated frontmatter names a different namespace.
fn install_owned_skill(owner: &str, name: &str, rules: &[&str]) -> PathBuf {
	let agent = default_tap_dir().join("agents").join(owner);
	write_file(&agent.join("default.toml"), "# Title: T\n# Description: D\n");
	let skill_dir = agent.join("skills").join(name);
	write_file(&skill_dir.join("SKILL.md"), &skill_md(name, "ignored-domain", rules));
	skill_dir
}

fn set_pool(entries: Vec<PoolEntry>) {
	get_pool()
		.write()
		.unwrap()
		.insert("__default__".to_string(), SkillPool { entries });
}

fn clear_pool() {
	get_pool().write().unwrap().clear();
}

/// Ends the plugin session and the session, and clears the pool, when the test
/// ends — panic or not, so a failed assertion cannot leak state into the next.
struct SessionGuard {
	sid: String,
}

impl Drop for SessionGuard {
	fn drop(&mut self) {
		crate::plugins::end_session(&self.sid);
		cleanup_session(&self.sid);
		clear_pool();
	}
}

/// Restores the session working directory and clears the pool when the test
/// ends — panic or not, so a failed assertion cannot leak state into the next.
/// A session that had no directory before the test gets none back.
struct WorkdirGuard {
	sid: String,
	previous: Option<PathBuf>,
}

impl Drop for WorkdirGuard {
	fn drop(&mut self) {
		match self.previous.take() {
			Some(path) => crate::session::context::set_session_workdir(&self.sid, path),
			None => crate::session::context::clear_session_workdir(&self.sid),
		}
		clear_pool_for_session(&self.sid);
	}
}

fn content_rule(pattern: &str) -> Vec<Vec<ActivateCheck>> {
	vec![vec![ActivateCheck::Content(pattern.to_string())]]
}

// ---------------------------------------------------------------------------
// OCTOMIND_SKILLS env loading
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn load_env_skills_noop_when_env_unset_or_blank() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let _skills = SkillsEnvGuard::remove();
	let mut session = ChatSession::for_tests(Vec::new());

	load_env_skills(&mut session, &test_config()).await;
	assert!(session.session.messages.is_empty());

	std::env::set_var("OCTOMIND_SKILLS", "  ,  ");
	load_env_skills(&mut session, &test_config()).await;
	assert!(session.session.messages.is_empty(), "blank entries are filtered");
}

#[tokio::test]
#[serial]
async fn load_env_skills_missing_skill_is_not_injected_or_activated() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let _skills = SkillsEnvGuard::set("ghost-skill");
	default_tap_dir(); // empty tap set — ghost-skill is nowhere on disk

	let sid = "__skillauto_env_missing".to_string();
	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		load_env_skills(&mut session, &test_config()).await;
	})
	.await;

	assert!(session.session.messages.is_empty());
	assert!(!has_active_skill(&sid, "ghost-skill"));
	cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn load_env_skills_injects_tap_skill_and_marks_active() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let _skills = SkillsEnvGuard::set("env-skill");
	install_owned_skill("developer", "env-skill", &[]);

	let sid = "__skillauto_env_inject".to_string();
	set_session_role(&sid, "developer:rust");
	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		load_env_skills(&mut session, &test_config()).await;
	})
	.await;

	assert_eq!(session.session.messages.len(), 1);
	let msg = &session.session.messages[0];
	assert_eq!(msg.role, "user");
	assert!(msg.content.contains("<skill name=\"env-skill\""));
	assert!(msg.content.contains("# env-skill body"));
	assert!(msg.content.contains("</skill>"));
	assert!(crate::session::is_system_managed_user_content(&msg.content));
	assert!(has_active_skill(&sid, "env-skill"));
	cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn env_and_workflow_preloads_skip_foreign_and_legacy_tap_skills() {
	use crate::session::context::get_env_skills;

	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	// Workflow step skills are passed to the child through this same environment variable.
	let _skills = SkillsEnvGuard::set("foreign-preload,writer/foreign-preload,legacy-preload,owned-preload");
	install_owned_skill("writer", "foreign-preload", &[]);
	install_owned_skill("developer", "owned-preload", &[]);
	write_file(
		&default_tap_dir().join("skills/legacy-preload/SKILL.md"),
		&skill_md("legacy-preload", "*", &[]),
	);

	for restored in [false, true] {
		let sid = format!("__skillauto_scoped_env_{restored}");
		set_session_role(&sid, "developer:rust");
		let history = if restored {
			vec![Message {
				role: "user".to_string(),
				content: "<skill name=\"foreign-preload\">\nold body\n</skill>".to_string(),
				..Default::default()
			}]
		} else {
			Vec::new()
		};
		let mut session = ChatSession::for_tests(history);
		with_session_id(sid.clone(), async {
			load_env_skills(&mut session, &test_config()).await
		})
		.await;

		assert_eq!(session.session.messages.len(), if restored { 2 } else { 1 });
		assert!(session
			.session
			.messages
			.last()
			.unwrap()
			.content
			.contains("# owned-preload body"));
		assert!(has_active_skill(&sid, "owned-preload"));
		for denied in ["foreign-preload", "writer/foreign-preload", "legacy-preload"] {
			assert!(!has_active_skill(&sid, denied), "{denied}");
			assert!(!get_env_skills(&sid).contains(&denied.to_string()), "{denied}");
		}
		cleanup_session(&sid);
	}
}

#[tokio::test]
#[serial]
async fn load_env_skill_enables_required_server_without_stored_session_config() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let _skills = SkillsEnvGuard::set("env-server-skill");
	let fake = crate::mcp::runtime::fake_mcp_server::spawn_fake_mcp_server().await;
	let url: &str = &fake;
	let tap = default_tap_dir();
	write_file(
		&install_owned_skill("developer", "env-server-skill", &[]).join("SKILL.md"),
		"---\nname: env-server-skill\ndescription: Env server fixture\ncapabilities: env-server-cap\n---\n\n# env server body\n",
	);
	let capability_dir = tap.join("capabilities/env-server-cap");
	write_file(&capability_dir.join("config.toml"), "triggers = [\"env server\"]\n");
	write_file(
		&capability_dir.join("default.toml"),
		&format!(
			"[[mcp.servers]]\nname = \"env-skill-server\"\ntype = \"http\"\nurl = \"{url}\"\ntimeout_seconds = 10\ntools = []\n"
		),
	);

	let sid = "__skillauto_env_server".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	let _server = ConnectedServerGuard("env-skill-server".to_string());
	let config = test_config();
	let mut session = ChatSession::for_tests(vec![Message {
		role: "user".into(),
		content: "<skill name=\"env-server-skill\" tap_namespace=\"developer\">\nold instructions\n</skill>".into(),
		..Default::default()
	}]);
	super::super::skill::retire_tap_skill_bodies(&mut session.session.messages, None);
	with_session_id(sid.clone(), async {
		crate::session::context::init_session_services("developer", Default::default());
		assert!(crate::session::context::get_session_config(&sid).is_none());

		assert!(!has_active_skill(&sid, "env-server-skill"));
		load_env_skills(&mut session, &config).await;
		assert_eq!(session.session.messages.len(), 2);
		assert!(session.session.messages[1].content.contains("# env server body"));

		let (_, enabled) = crate::session::context::get_dynamic_server_for_session(&sid, "env-skill-server")
			.expect("required server registered");
		assert!(enabled, "required server must be enabled");
		assert!(
			crate::mcp::client::is_connected("env-skill-server"),
			"the required server must really connect, not only be registered"
		);
	})
	.await;
}

#[tokio::test]
#[serial]
async fn load_env_skills_skips_already_active_skill() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let _skills = SkillsEnvGuard::set("env-skill");
	install_owned_skill("developer", "env-skill", &[]);

	let sid = "__skillauto_env_skip".to_string();
	set_session_role(&sid, "developer:rust");
	add_active_skill(&sid, "env-skill");
	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		load_env_skills(&mut session, &test_config()).await;
	})
	.await;

	assert!(session.session.messages.is_empty(), "no re-injection");
	assert!(has_active_skill(&sid, "env-skill"));
	cleanup_session(&sid);
}

#[tokio::test]
#[serial]
async fn tap_env_preload_reactivates_from_disk_not_from_the_resume_message() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let _skills = SkillsEnvGuard::set("env-skill");
	install_owned_skill("developer", "env-skill", &[]);

	let sid = "__skillauto_env_resume".to_string();
	set_session_role(&sid, "developer:rust");
	let restored = Message {
		role: "user".to_string(),
		content: "<skill name=\"env-skill\" tap_namespace=\"developer\">\nold body\n</skill>".to_string(),
		..Default::default()
	};
	let mut session = ChatSession::for_tests(vec![restored]);
	super::super::skill::retire_tap_skill_bodies(&mut session.session.messages, None);
	with_session_id(sid.clone(), async {
		load_env_skills(&mut session, &test_config()).await;
	})
	.await;

	assert_eq!(
		session.session.messages.len(),
		2,
		"historical marker and fresh instructions"
	);
	assert!(session.session.messages[0].content.contains("no longer active"));
	assert!(session.session.messages[1].content.contains("# env-skill body"));
	assert_eq!(
		crate::session::context::active_tap_skills(&sid),
		[("env-skill".to_string(), "developer".to_string())]
	);
	assert!(has_active_skill(&sid, "env-skill"));
	cleanup_session(&sid);
}

/// Resuming keeps the body a rule once loaded: the next matching message adds no copy, and
/// the history before it stays byte for byte what the provider has cached.
#[tokio::test]
#[serial]
async fn a_resumed_session_keeps_its_current_skill_and_loads_no_second_copy() {
	use crate::mcp::runtime::skill::{reactivate_skills, restore_skill_bodies};
	use crate::session::context::{active_tap_skills, skills_pending_setup};

	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	let _skills = SkillsEnvGuard::remove();
	install_owned_skill("developer", "resumed", &["content(diagnose)"]);
	let sid = "__skillauto_resume".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	set_session_role(&sid, "developer:rust");
	let config = test_config();
	let mut session = ChatSession::for_tests(Vec::new());
	set_pool(vec![PoolEntry {
		name: "resumed".to_string(),
		description: "Test skill resumed".to_string(),
		rules: content_rule("diagnose"),
		evolution: None,
	}]);
	let prompt = "please diagnose this failing build";
	with_session_id(sid.clone(), async {
		run_activation(prompt, &std::env::temp_dir(), &mut session, &config).await;
		assert_eq!(session.session.messages.len(), 1);
		let before = session.session.messages[0].content.clone();

		// Another process has no active skills until the resume restores them.
		crate::session::context::clear_active_skills(&sid);
		let restored = restore_skill_bodies(&mut session.session.messages, "developer");
		reactivate_skills(&sid, &restored);
		assert_eq!(session.session.messages[0].content, before);
		assert_eq!(
			active_tap_skills(&sid),
			[("resumed".to_string(), "developer".to_string())]
		);

		run_activation(prompt, &std::env::temp_dir(), &mut session, &config).await;
		assert_eq!(session.session.messages.len(), 1, "no second copy");
		assert!(skills_pending_setup(&sid).is_empty(), "its setup ran again");
	})
	.await;
}

/// Only a current body of the session's own namespace, not forgotten since, comes back.
#[tokio::test]
#[serial]
async fn a_resume_retires_changed_forgotten_foreign_and_older_bodies() {
	use crate::mcp::runtime::skill::restore_skill_bodies;

	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	let body = |name: &str, owner: &str| {
		format!("<skill name=\"{name}\" tap_namespace=\"{owner}\" description=\"Test skill {name}\">\n# {name} body\n\n</skill>")
	};
	let user = |content: String| Message {
		role: "user".to_string(),
		content,
		..Default::default()
	};
	for name in ["kept", "changed", "dropped"] {
		install_owned_skill("developer", name, &[]);
	}
	install_owned_skill("writer", "foreign", &[]);
	let mut messages = vec![
		user(body("kept", "developer")),
		user(body("changed", "developer").replace("# changed body", "# earlier text")),
		user(body("dropped", "developer")),
		user("<system-note>\nSkill 'dropped' removed from context. Injected content will be cleaned up at next compression.\n</system-note>".to_string()),
		user(body("foreign", "writer")),
		user(body("kept", "developer")),
	];
	let restored = restore_skill_bodies(&mut messages, "developer");
	assert_eq!(restored.len(), 1);
	assert_eq!(messages[5].content, body("kept", "developer"));
	for index in [0, 1, 2, 4] {
		assert!(
			messages[index].content.contains("no longer active"),
			"{index}: {}",
			messages[index].content
		);
	}
}

// ---------------------------------------------------------------------------
// run_activation gating
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn run_activation_disabled_in_config_activates_nothing() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "never", &["content(rust)"]);

	let sid = "__skillauto_disabled".to_string();
	set_session_role(&sid, "developer:rust");
	let mut config: crate::config::Config =
		toml::from_str(include_str!("../../../config-templates/default.toml")).expect("parse default config template");
	config.skills.auto_activation = false;

	set_pool(vec![PoolEntry {
		name: "never".to_string(),
		description: String::new(),
		rules: content_rule("rust"),
		evolution: None,
	}]);

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation(
			"please help with rust development",
			&std::env::temp_dir(),
			&mut session,
			&config,
		)
		.await;
	})
	.await;

	assert!(
		session.session.messages.is_empty(),
		"config gate must fire before pool rules"
	);
	assert!(!has_active_skill(&sid, "never"));
	cleanup_session(&sid);
	clear_pool();
}

#[tokio::test]
#[serial]
async fn run_activation_skips_system_managed_content() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "never", &["content(rust)"]);

	let sid = "__skillauto_sysmgd".to_string();
	set_session_role(&sid, "developer:rust");
	set_pool(vec![PoolEntry {
		name: "never".to_string(),
		description: String::new(),
		rules: content_rule("rust"),
		evolution: None,
	}]);

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation(
			"<skill name=\"x\">\nuse rust now please\n</skill>",
			&std::env::temp_dir(),
			&mut session,
			&test_config(),
		)
		.await;
	})
	.await;

	assert!(session.session.messages.is_empty());
	assert!(!has_active_skill(&sid, "never"));
	cleanup_session(&sid);
	clear_pool();
}

#[tokio::test]
#[serial]
async fn run_activation_rejects_low_intent_input() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	// Rule matches the short input verbatim — only the intent gate stops it.
	install_owned_skill("developer", "never", &["content(try)"]);

	let sid = "__skillauto_lowintent".to_string();
	set_session_role(&sid, "developer:rust");
	set_pool(vec![PoolEntry {
		name: "never".to_string(),
		description: String::new(),
		rules: content_rule("try"),
		evolution: None,
	}]);

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation("try", &std::env::temp_dir(), &mut session, &test_config()).await;
	})
	.await;

	assert!(session.session.messages.is_empty());
	assert!(!has_active_skill(&sid, "never"));
	cleanup_session(&sid);
	clear_pool();
}

#[tokio::test]
#[serial]
async fn run_activation_without_pool_is_noop() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "rust-helper", &["content(rust)"]);

	let sid = "__skillauto_nopool".to_string();
	set_session_role(&sid, "developer:rust");
	clear_pool();

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation(
			"please help with rust development",
			&std::env::temp_dir(),
			&mut session,
			&test_config(),
		)
		.await;
	})
	.await;

	assert!(session.session.messages.is_empty());
	assert!(!has_active_skill(&sid, "rust-helper"));
	cleanup_session(&sid);
}

// ---------------------------------------------------------------------------
// run_activation matching
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn run_activation_deterministic_match_injects_skill() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "rust-helper", &["content(rust)"]);

	install_owned_skill("writer", "foreign-helper", &["content(rust)"]);
	write_file(
		&default_tap_dir().join("skills/root-helper/SKILL.md"),
		&skill_md("root-helper", "*", &["content(rust)"]),
	);

	let sid = "__skillauto_match".to_string();
	set_session_role(&sid, "developer:rust");

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		init_pool("developer:rust");
		run_activation(
			"please help with rust development",
			&std::env::temp_dir(),
			&mut session,
			&test_config(),
		)
		.await;
	})
	.await;

	assert_eq!(session.session.messages.len(), 1);
	let msg = &session.session.messages[0];
	assert!(msg.content.contains("<skill name=\"rust-helper\""));
	assert!(crate::session::is_system_managed_user_content(&msg.content));
	assert!(has_active_skill(&sid, "rust-helper"));
	cleanup_session(&sid);
	clear_pool();
}

#[tokio::test]
#[serial]
async fn run_activation_no_matching_rule_is_silent() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "py-helper", &["content(python)"]);

	let sid = "__skillauto_nomatch".to_string();
	set_session_role(&sid, "developer:rust");
	set_pool(vec![PoolEntry {
		name: "py-helper".to_string(),
		description: String::new(),
		rules: content_rule("python"),
		evolution: None,
	}]);

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation(
			"please help with rust development",
			&std::env::temp_dir(),
			&mut session,
			&test_config(),
		)
		.await;
	})
	.await;

	assert!(session.session.messages.is_empty());
	assert!(!has_active_skill(&sid, "py-helper"));
	cleanup_session(&sid);
	clear_pool();
}

#[tokio::test]
#[serial]
async fn run_activation_skips_already_active_skills() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "rust-helper", &["content(rust)"]);

	let sid = "__skillauto_active".to_string();
	set_session_role(&sid, "developer:rust");
	add_active_skill(&sid, "rust-helper");
	set_pool(vec![PoolEntry {
		name: "rust-helper".to_string(),
		description: String::new(),
		rules: content_rule("rust"),
		evolution: None,
	}]);

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation(
			"please help with rust development",
			&std::env::temp_dir(),
			&mut session,
			&test_config(),
		)
		.await;
	})
	.await;

	assert!(session.session.messages.is_empty(), "active skills are not re-injected");
	cleanup_session(&sid);
	clear_pool();
}

#[tokio::test]
#[serial]
async fn run_activation_multiple_deterministic_matches_all_activate() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "rust-a", &["content(rust)"]);
	install_owned_skill("developer", "rust-b", &["content(rust)"]);

	let sid = "__skillauto_multi".to_string();
	set_session_role(&sid, "developer:rust");
	set_pool(vec![
		PoolEntry {
			name: "rust-a".to_string(),
			description: String::new(),
			rules: content_rule("rust"),
			evolution: None,
		},
		PoolEntry {
			name: "rust-b".to_string(),
			description: String::new(),
			rules: content_rule("rust"),
			evolution: None,
		},
	]);

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation(
			"please help with rust development",
			&std::env::temp_dir(),
			&mut session,
			&test_config(),
		)
		.await;
	})
	.await;

	assert_eq!(session.session.messages.len(), 2, "both matches activate");
	assert!(has_active_skill(&sid, "rust-a"));
	assert!(has_active_skill(&sid, "rust-b"));
	cleanup_session(&sid);
	clear_pool();
}

// ---------------------------------------------------------------------------
// Judgement by a plugin when the rules abstain
// ---------------------------------------------------------------------------

fn skill_choice(choice: &str, probability: f64) -> serde_json::Value {
	serde_json::json!({"judgements": {"skill": {
		"type": "choice",
		"choice": choice,
		"probabilities": {choice: probability},
	}}})
}

/// A pool entry with no rules: only a judgement can activate it.
fn rule_less_entry(name: &str) -> PoolEntry {
	PoolEntry {
		name: name.to_string(),
		description: format!("Test skill {name}"),
		rules: Vec::new(),
		evolution: None,
	}
}

/// Run an activation for `content` in session `sid` with a plugin that answers
/// every `judge` event with `answer`.
async fn activate_with_judging_plugin(
	sid: &str,
	answer: serde_json::Value,
	entries: Vec<PoolEntry>,
	content: &str,
) -> crate::plugins::test_support::StubPlugin {
	let stub = crate::plugins::test_support::StubPlugin::new(&["judge"]).answer(answer);
	crate::plugins::test_support::connect_stub(sid, "developer", &std::env::temp_dir(), &stub).await;
	set_session_role(&sid.to_string(), "developer");
	set_pool(entries);
	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.to_string(), async {
		run_activation(content, &std::env::temp_dir(), &mut session, &test_config()).await;
	})
	.await;
	stub
}

fn finish_judging_test(sid: &str) {
	crate::plugins::end_session(sid);
	cleanup_session(&sid.to_string());
	clear_pool();
}

#[tokio::test]
#[serial]
async fn a_skill_the_plugin_picks_with_enough_confidence_is_activated() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "fits", &[]);
	install_owned_skill("developer", "other", &[]);

	let sid = "__skillauto_judge_pick".to_string();
	let entries = vec![rule_less_entry("fits"), rule_less_entry("other")];
	let stub = activate_with_judging_plugin(
		&sid,
		skill_choice("fits", 0.9),
		entries,
		"please write the release notes",
	)
	.await;

	assert!(has_active_skill(&sid, "fits"));
	assert!(!has_active_skill(&sid, "other"));
	let asked = stub.sent("judge");
	assert_eq!(asked.len(), 1);
	assert_eq!(asked[0]["purpose"], "skills");
	assert_eq!(asked[0]["subject"], "please write the release notes");
	finish_judging_test(&sid);
}

#[tokio::test]
#[serial]
async fn a_skill_the_plugin_picks_below_the_floor_is_not_activated() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "fits", &[]);

	let sid = "__skillauto_judge_low".to_string();
	let answer = skill_choice("fits", crate::plugins::judgement::SKILL_ACTIVATE_AT - 0.01);
	activate_with_judging_plugin(
		&sid,
		answer,
		vec![rule_less_entry("fits")],
		"please write the release notes",
	)
	.await;

	assert!(!has_active_skill(&sid, "fits"));
	finish_judging_test(&sid);
}

#[tokio::test]
#[serial]
async fn a_plugin_that_picks_none_activates_no_skill() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "fits", &[]);

	let sid = "__skillauto_judge_none".to_string();
	let answer = skill_choice(crate::plugins::judgement::NONE, 0.99);
	activate_with_judging_plugin(
		&sid,
		answer,
		vec![rule_less_entry("fits")],
		"please write the release notes",
	)
	.await;

	assert!(!has_active_skill(&sid, "fits"));
	finish_judging_test(&sid);
}

#[tokio::test]
#[serial]
async fn a_rule_that_decided_keeps_the_plugin_from_being_asked() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "rust-helper", &["content(rust)"]);
	install_owned_skill("developer", "fits", &[]);

	let sid = "__skillauto_judge_rules".to_string();
	let mut ruled = rule_less_entry("rust-helper");
	ruled.rules = content_rule("rust");
	let entries = vec![ruled, rule_less_entry("fits")];
	let stub = activate_with_judging_plugin(
		&sid,
		skill_choice("fits", 0.9),
		entries,
		"please help with rust development",
	)
	.await;

	assert!(has_active_skill(&sid, "rust-helper"));
	assert!(!has_active_skill(&sid, "fits"));
	assert!(stub.sent("judge").is_empty());
	finish_judging_test(&sid);
}

#[tokio::test]
#[serial]
async fn without_a_plugin_that_judges_the_rules_abstaining_activates_nothing() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "fits", &[]);

	let sid = "__skillauto_judge_absent".to_string();
	set_session_role(&sid, "developer:rust");
	set_pool(vec![rule_less_entry("fits")]);
	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation(
			"please write the release notes",
			&std::env::temp_dir(),
			&mut session,
			&test_config(),
		)
		.await;
	})
	.await;

	assert!(session.session.messages.is_empty());
	assert!(!has_active_skill(&sid, "fits"));
	finish_judging_test(&sid);
}

// ---------------------------------------------------------------------------
// Pool init + config override
// ---------------------------------------------------------------------------

#[test]
#[serial]
fn init_pool_collects_namespace_matching_skills() {
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "in-domain", &["content(rust)"]);
	// No rules → still in the pool, reachable only by the evaluation choice.
	install_owned_skill("developer", "no-rules", &[]);
	// Different domain → excluded.
	install_owned_skill("medical", "other-domain", &["content(rust)"]);

	init_pool("developer");

	{
		let pool = get_pool().read().unwrap();
		let pool = pool.get("__default__").expect("pool initialized");
		let names: Vec<&str> = pool.entries.iter().map(|e| e.name.as_str()).collect();
		assert!(names.contains(&"in-domain"));
		let no_rules = pool
			.entries
			.iter()
			.find(|e| e.name == "no-rules")
			.expect("rule-less skills join the pool");
		assert!(no_rules.rules.is_empty());
		assert!(!names.contains(&"other-domain"), "domain filter applies");
	}
	clear_pool();
}

#[tokio::test]
#[serial]
async fn skills_config_reads_session_override() {
	let sid = "__skillauto_cfg".to_string();
	let mut config: crate::config::Config =
		toml::from_str(include_str!("../../../config-templates/default.toml")).expect("parse default config template");
	config.skills.validation_timeout = 123;
	config.skills.max_retries = 7;
	set_session_config(&sid, &config);

	let cfg = with_session_id(sid.clone(), async { get_skills_config() }).await;
	assert_eq!(cfg.validation_timeout, 123);
	assert_eq!(cfg.max_retries, 7);

	cleanup_session(&sid);
}

// ---------------------------------------------------------------------------
// Wave-1 coverage additions: pool initialization edge cases (malformed tap
// entries, universal dirs), env-skill injection
// failure, and end-to-end validator scheduling.
// ---------------------------------------------------------------------------

/// Names currently in the pool under `key` ("__default__" outside a session).
fn pool_names(key: &str) -> Vec<String> {
	get_pool()
		.read()
		.expect("pool lock")
		.get(key)
		.map(|p| p.entries.iter().map(|e| e.name.clone()).collect())
		.unwrap_or_default()
}

#[tokio::test]
#[serial]
async fn init_pool_skips_malformed_tap_entries() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let bad = install_owned_skill("developer", "badmeta", &[]);
	std::fs::create_dir_all(bad.with_file_name("_notaskill")).expect("dir");
	write_file(&bad.join("SKILL.md"), "no frontmatter at all\n");
	install_owned_skill("writer", "writer-skill", &["content(rust)"]);

	clear_pool();
	init_pool("developer");

	let names = pool_names("__default__");
	assert!(names.is_empty(), "malformed entries must be skipped: {names:?}");

	clear_pool();
}

#[test]
#[serial]
fn init_pool_returns_empty_when_taps_broken() {
	let _guard = SharedDataDir::new();
	let data = crate::directories::get_octomind_data_dir().expect("data dir");
	std::fs::write(data.join("taps.toml"), "not valid toml [[[").expect("broken taps.toml");

	clear_pool();
	init_pool("developer");
	assert!(pool_names("__default__").is_empty());

	clear_pool();
}

#[tokio::test]
#[serial]
async fn init_pool_reads_universal_skill_dirs() {
	let _guard = SharedDataDir::new();
	default_tap_dir(); // empty tap set

	// The pool also reads the machine's global `~/.agents/skills`, which no test
	// can redirect portably (see `src/directories.rs`), so the assertions name
	// the skills of this workdir instead of comparing the whole pool.
	let sid = "__skillauto_universal_dirs".to_string();
	let _workdir = WorkdirGuard {
		sid: sid.clone(),
		previous: crate::session::context::get_current_workdir(&sid),
	};

	let workdir = tempfile::tempdir().expect("workdir");
	let skills = workdir.path().join(".agents").join("skills");
	// Good universal skill.
	write_file(
		&skills.join("uni-ok").join("SKILL.md"),
		&skill_md("uni-ok", "developer", &["content(rust)"]),
	);
	// A plain file where a skill dir would be.
	std::fs::write(skills.join("_plainfile"), "not a dir").expect("plain file");
	// Dir without SKILL.md.
	std::fs::create_dir_all(skills.join("uni-noskill")).expect("dir");
	// Unparseable SKILL.md.
	write_file(&skills.join("uni-badmeta").join("SKILL.md"), "garbage\n");
	// Wrong domain.
	write_file(
		&skills.join("uni-writer").join("SKILL.md"),
		&skill_md("uni-writer", "writer", &["content(rust)"]),
	);

	with_session_id(sid.clone(), async {
		crate::mcp::workdir::set_session_working_directory(workdir.path().to_path_buf());
		clear_pool();
		init_pool("developer");

		let names = pool_names(&sid);
		assert!(
			names.contains(&"uni-ok".to_string()),
			"the valid universal skill must enter the pool: {names:?}"
		);
		for skipped in ["uni-noskill", "uni-badmeta", "uni-writer"] {
			assert!(
				!names.contains(&skipped.to_string()),
				"'{skipped}' must be skipped: {names:?}"
			);
		}
	})
	.await;
}

#[tokio::test]
#[serial]
async fn run_activation_with_empty_pool_entries_returns_early() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "rust-helper", &["content(rust)"]);

	let sid = "__skillauto_emptyentries".to_string();
	// A pool for the session that exists but holds no entries: activation
	// must return before any matching work.
	get_pool()
		.write()
		.expect("pool lock")
		.insert(sid.clone(), SkillPool { entries: Vec::new() });

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation(
			"please help with rust development",
			&std::env::temp_dir(),
			&mut session,
			&test_config(),
		)
		.await;
	})
	.await;

	assert!(session.session.messages.is_empty());
	assert!(!has_active_skill(&sid, "rust-helper"));
	cleanup_session(&sid);
	clear_pool();
}

#[tokio::test]
#[serial]
async fn load_env_skills_injection_failure_leaves_history_untouched() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let _skills = SkillsEnvGuard::set("env-skill");
	install_owned_skill("developer", "env-skill", &[]);

	let sid = "__skillauto_env_injectfail".to_string();
	set_session_role(&sid, "developer:rust");
	let mut session = ChatSession::for_tests(Vec::new());
	// Point the session file at an unwritable path: appending the injected
	// skill content must fail, be logged, and skip injection.
	session.session.session_file = Some(PathBuf::from("/nonexistent-octomind-test-dir/session.json"));

	with_session_id(sid.clone(), async {
		load_env_skills(&mut session, &test_config()).await;
	})
	.await;

	assert!(
		session.session.messages.is_empty(),
		"failed injection must not leave partial history"
	);
	cleanup_session(&sid);
}

#[test]
#[serial]
fn an_owned_skill_enters_the_pool_only_for_its_owner() {
	let _guard = SharedDataDir::new();
	install_owned_skill("writer", "owned-skill", &["content(draft)"]);

	clear_pool();
	init_pool("writer");
	assert_eq!(pool_names("__default__"), vec!["owned-skill".to_string()]);

	clear_pool();
	init_pool("developer");
	assert!(pool_names("__default__").is_empty(), "another agent does not get it");

	clear_pool();
	init_pool("ignored-domain");
	assert!(
		pool_names("__default__").is_empty(),
		"the frontmatter `domains:` of an owned skill is not read"
	);
	clear_pool();
}

#[test]
#[serial]
fn tap_pool_uses_its_namespace_rules_never_root_or_foreign_rules() {
	let _guard = SharedDataDir::new();
	write_file(
		&default_tap_dir().join("skills/dup-rules/SKILL.md"),
		&skill_md("dup-rules", "*", &["content(shared)"]),
	);
	install_owned_skill("doctor", "dup-rules", &["content(owned)", "content(second)"]);
	install_owned_skill("doctor", "a-owned", &[]);

	clear_pool();
	init_pool("doctor:blood");
	assert_eq!(pool_names("__default__"), ["a-owned", "dup-rules"]);
	{
		let pools = get_pool().read().unwrap();
		let entries = &pools.get("__default__").unwrap().entries;
		assert_eq!(entries[1].rules.len(), 2);
	}
	for role in ["doctor-extra:blood", "ignored-domain", "developer"] {
		init_pool(role);
		assert!(pool_names("__default__").is_empty(), "{role}");
	}
	clear_pool();
}

/// Write an executable validate script and return its path.
fn write_validate_script(skill_dir: &Path, body: &str) {
	write_file(&skill_dir.join("validate"), body);
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		std::fs::set_permissions(skill_dir.join("validate"), std::fs::Permissions::from_mode(0o755))
			.expect("chmod validate");
	}
}

#[cfg(unix)] // The fixture executes POSIX shell scripts.
#[tokio::test]
#[serial]
async fn run_validators_end_to_end_reports_failures_and_skips_bad_skills() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();

	// Failing validator with stderr output.
	let fail_dir = install_owned_skill("developer", "val-fail", &[]);
	write_validate_script(&fail_dir, "#!/bin/sh\necho 'val-fail: broken' >&2\nexit 1\n");
	// Existing but non-executable validator: spawn fails.
	let noexec_dir = install_owned_skill("developer", "val-noexec", &[]);
	write_file(&noexec_dir.join("validate"), "#!/bin/sh\nexit 0\n");
	// Skill dir without any validate script.
	install_owned_skill("developer", "val-noval", &[]);
	// A second tap without a skills dir — the search must continue past it.
	let bare_tap = crate::directories::get_octomind_data_dir()
		.expect("data dir")
		.join("taps")
		.join("bare")
		.join("tap");
	std::fs::create_dir_all(&bare_tap).expect("bare tap dir");
	std::fs::write(
		crate::directories::get_octomind_data_dir()
			.expect("data dir")
			.join("taps.toml"),
		format!(
			"[[taps]]\nname = \"bare/tap\"\nlocal_path = {}\n",
			toml::Value::String(bare_tap.to_string_lossy().into_owned())
		),
	)
	.expect("taps.toml");

	let sid = "__skillauto_val_e2e".to_string();
	set_session_role(&sid, "developer");
	with_session_id(sid.clone(), async {
		crate::session::context::register_active_skill(&sid, "val-fail", Some("developer"));
		crate::session::context::register_active_skill(&sid, "val-noexec", Some("developer"));
		crate::session::context::register_active_skill(&sid, "val-noval", Some("developer"));

		let failures = run_validators("assistant output", &std::env::temp_dir()).await;
		assert_eq!(
			failures,
			vec![("val-fail".to_string(), "val-fail: broken\n".to_string())],
			"only the failing executable validator reports: {failures:?}"
		);
	})
	.await;

	// The failure incremented the retry counter for that skill only.
	{
		let retries = get_retry_tracker().read().expect("retry lock");
		assert_eq!(retries.get("val-fail"), Some(&1), "{retries:?}");
		assert!(!retries.contains_key("val-noexec"));
	}

	cleanup_session(&sid);
	get_retry_tracker().write().expect("retry lock").clear();
}

#[cfg(unix)] // The fixture executes POSIX shell scripts.
#[tokio::test]
#[serial]
async fn validators_resolve_active_names_only_within_the_current_namespace() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let root = default_tap_dir().join("skills/dup-lint");
	write_file(&root.join("SKILL.md"), &skill_md("dup-lint", "*", &[]));
	write_validate_script(&root, "#!/bin/sh\necho root >&2\nexit 1\n");
	let doctor = install_owned_skill("doctor", "dup-lint", &[]);
	write_validate_script(&doctor, "#!/bin/sh\necho doctor >&2\nexit 1\n");
	let developer = install_owned_skill("developer", "dup-lint", &[]);
	write_validate_script(&developer, "#!/bin/sh\necho developer >&2\nexit 1\n");
	let link = install_owned_skill("developer", "linked-lint", &[]);
	std::os::unix::fs::symlink(doctor.join("validate"), link.join("validate")).unwrap();

	for (role, expected) in [
		("doctor:blood", Some("doctor\n")),
		("developer", None),
		("writer", None),
		("ignored-domain", None),
	] {
		let sid = format!("__skillauto_dup_{}", role.replace(':', "_"));
		set_session_role(&sid, role);
		with_session_id(sid.clone(), async {
			crate::session::context::register_active_skill(&sid, "dup-lint", Some("doctor"));
			crate::session::context::register_active_skill(&sid, "linked-lint", Some("developer"));
			let failures = run_validators("assistant output", &std::env::temp_dir()).await;
			let expected: Vec<_> = expected
				.into_iter()
				.map(|msg| ("dup-lint".to_string(), msg.to_string()))
				.collect();
			assert_eq!(failures, expected, "{role}");
		})
		.await;
		cleanup_session(&sid);
		get_retry_tracker().write().unwrap().clear();
	}
}

#[tokio::test]
#[serial]
async fn run_validators_skips_retry_capped_skills_and_broken_taps() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let capped_dir = install_owned_skill("developer", "val-capped", &[]);
	write_validate_script(&capped_dir, "#!/bin/sh\necho 'still failing' >&2\nexit 1\n");

	let sid = "__skillauto_val_cap".to_string();
	set_session_role(&sid, "developer");
	let max_retries = with_session_id(sid.clone(), async {
		let max = get_skills_config().max_retries;
		crate::session::context::register_active_skill(&sid, "val-capped", Some("developer"));
		// At the cap: the validator must not even be scheduled.
		get_retry_tracker()
			.write()
			.expect("retry lock")
			.insert("val-capped".to_string(), max);
		let failures = run_validators("assistant output", &std::env::temp_dir()).await;
		assert!(failures.is_empty(), "capped validator must be skipped: {failures:?}");
		max
	})
	.await;
	assert!(max_retries > 0, "default config must cap retries");

	// Broken taps enumeration: no validators can be found, answer stays empty.
	let data = crate::directories::get_octomind_data_dir().expect("data dir");
	std::fs::write(data.join("taps.toml"), "not valid toml [[[").expect("broken taps.toml");
	with_session_id(sid.clone(), async {
		let failures = run_validators("assistant output", &std::env::temp_dir()).await;
		assert!(failures.is_empty(), "broken taps must degrade to no validators");
	})
	.await;

	cleanup_session(&sid);
	get_retry_tracker().write().expect("retry lock").clear();
}

#[cfg(unix)] // The fixture executes POSIX shell scripts.
#[tokio::test]
#[serial]
async fn run_validators_timeout_zero_passes_and_resets_retries() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let pass_dir = install_owned_skill("developer", "val-pass", &[]);
	write_validate_script(&pass_dir, "#!/bin/sh\nexit 0\n");

	let mut config: crate::config::Config =
		toml::from_str(include_str!("../../../config-templates/default.toml")).expect("parse default config template");
	// The template ships auto_validation = false; this test needs validators
	// ON, with the 0 (effectively unlimited) timeout branch.
	config.skills.auto_validation = true;
	config.skills.validation_timeout = 0;

	let sid = "__skillauto_val_timeout0".to_string();
	set_session_role(&sid, "developer");
	set_session_config(&sid, &config);
	get_retry_tracker()
		.write()
		.expect("retry lock")
		.insert("val-pass".to_string(), 1);

	with_session_id(sid.clone(), async {
		crate::session::context::register_active_skill(&sid, "val-pass", Some("developer"));
		let failures = run_validators("assistant output", &std::env::temp_dir()).await;
		assert!(failures.is_empty(), "passing validator reports nothing: {failures:?}");
	})
	.await;

	// A passing validation resets the retry counter.
	assert!(
		!get_retry_tracker().read().expect("retry lock").contains_key("val-pass"),
		"pass must reset retries"
	);

	cleanup_session(&sid);
	get_retry_tracker().write().expect("retry lock").clear();
}

// ---------------------------------------------------------------------------
// Skill directories registered by plugins
// ---------------------------------------------------------------------------

use crate::plugins::protocol::event as plugin_event;
use crate::plugins::test_support::StubPlugin;
use crate::session::guardrails::plugin_tests::{stub_answering, PluginSession};

fn skill_dirs_answer(dirs: &[(&str, &PathBuf, &str)]) -> serde_json::Value {
	let dirs: Vec<_> = dirs
		.iter()
		.map(|(id, path, mode)| serde_json::json!({"id": id, "path": path.to_str().unwrap(), "mode": mode}))
		.collect();
	serde_json::json!({"register": {"skill_dirs": dirs}})
}

fn write_plugin_skill(root: &Path, name: &str) -> PathBuf {
	let dir = root.join(name);
	write_file(&dir.join("SKILL.md"), &skill_md(name, "developer", &["content(rust)"]));
	dir
}

/// Binding of the pool entry named `name` in the session's pool.
fn pool_binding(sid: &str, name: &str) -> SkillBinding {
	get_pool()
		.read()
		.unwrap()
		.get(sid)
		.and_then(|pool| pool.entries.iter().find(|entry| entry.name == name))
		.and_then(|entry| entry.evolution.clone())
		.unwrap_or_else(|| panic!("no plugin skill '{name}' in the pool"))
}

#[tokio::test]
#[serial]
async fn plugin_skill_dirs_join_the_pool_and_the_active_list_by_mode() {
	let root = tempfile::tempdir().unwrap();
	let live = write_plugin_skill(root.path(), "plugin-live");
	let watched = write_plugin_skill(root.path(), "plugin-watched");
	let answer = skill_dirs_answer(&[("live", &live, "apply"), ("watched", &watched, "observe")]);
	let session = PluginSession::start("skills-pool", stub_answering(answer)).await;
	get_pool()
		.write()
		.unwrap()
		.insert(session.sid.clone(), SkillPool { entries: Vec::new() });

	session.send_event().await;

	assert_eq!(pool_names(&session.sid), vec!["plugin-live", "plugin-watched"]);
	assert!(!pool_binding(&session.sid, "plugin-live").shadow);
	assert!(pool_binding(&session.sid, "plugin-watched").shadow);
	let active = with_session_id(session.sid.clone(), async { plugin_skill_dirs() }).await;
	assert_eq!(active, vec![live]);
}

#[tokio::test]
#[serial]
async fn a_second_registration_of_skill_dirs_replaces_the_first() {
	let root = tempfile::tempdir().unwrap();
	let one = write_plugin_skill(root.path(), "plugin-one");
	let two = write_plugin_skill(root.path(), "plugin-two");
	let stub = StubPlugin::new(&[plugin_event::REQUEST_BEFORE]).queue([
		skill_dirs_answer(&[("one", &one, "apply")]),
		skill_dirs_answer(&[("two", &two, "observe")]),
	]);
	let session = PluginSession::start("skills-replace", stub).await;
	get_pool()
		.write()
		.unwrap()
		.insert(session.sid.clone(), SkillPool { entries: Vec::new() });

	session.send_event().await;
	assert_eq!(pool_names(&session.sid), vec!["plugin-one"]);
	session.send_event().await;
	assert_eq!(pool_names(&session.sid), vec!["plugin-two"]);
	// An event that registers nothing changes nothing.
	session.send_event().await;
	assert_eq!(pool_names(&session.sid), vec!["plugin-two"]);
	let active = with_session_id(session.sid.clone(), async { plugin_skill_dirs() }).await;
	assert!(active.is_empty());
}

#[tokio::test]
#[serial]
async fn a_pool_built_after_the_registration_includes_the_skill_dirs() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	default_tap_dir();
	let root = tempfile::tempdir().unwrap();
	let live = write_plugin_skill(root.path(), "plugin-late");
	let answer = skill_dirs_answer(&[("late", &live, "apply")]);
	let session = PluginSession::start("skills-late", stub_answering(answer)).await;

	session.send_event().await;
	assert!(pool_names(&session.sid).is_empty());
	with_session_id(session.sid.clone(), async { init_pool("developer") }).await;

	assert_eq!(pool_names(&session.sid), vec!["plugin-late"]);
}

#[tokio::test]
#[serial]
async fn a_plugin_skill_match_is_reported_by_mode_and_observed_ones_stay_out() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	default_tap_dir();
	let root = tempfile::tempdir().unwrap();
	let live = write_plugin_skill(root.path(), "plugin-live");
	let watched = write_plugin_skill(root.path(), "plugin-watched");
	let answer = skill_dirs_answer(&[("live", &live, "apply"), ("watched", &watched, "observe")]);
	let session = PluginSession::start("skills-match", stub_answering(answer)).await;
	get_pool()
		.write()
		.unwrap()
		.insert(session.sid.clone(), SkillPool { entries: Vec::new() });
	session.send_event().await;

	let live_binding = pool_binding(&session.sid, "plugin-live");
	let watched_binding = pool_binding(&session.sid, "plugin-watched");
	with_session_id(session.sid.clone(), async {
		let config = test_config();
		let mut chat = ChatSession::for_tests(Vec::new());
		chat.session.session_file = Some(root.path().to_path_buf());
		assert!(!auto_activate_skill("plugin-live", "content(rust)", Some(&live_binding), &mut chat, &config).await);
		chat.session.session_file = None;
		assert!(auto_activate_skill("plugin-live", "content(rust)", Some(&live_binding), &mut chat, &config).await);
		assert!(
			!auto_activate_skill(
				"plugin-watched",
				"content(rust)",
				Some(&watched_binding),
				&mut chat,
				&config
			)
			.await
		);
		assert_eq!(chat.session.messages.len(), 1);
	})
	.await;
	assert_eq!(
		session.reported_matches().await,
		serde_json::json!([
			{"id": "live", "outcome": "applied"},
			{"id": "watched", "outcome": "observed"}
		])
	);
}

#[cfg(unix)] // The fixture executes POSIX shell scripts.
#[tokio::test]
#[serial]
async fn run_validators_runs_the_validate_script_of_an_owned_skill() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let skill_dir = install_owned_skill("writer", "val-owned", &[]);
	write_validate_script(&skill_dir, "#!/bin/sh\necho 'val-owned: broken' >&2\nexit 1\n");

	let sid = "__skillauto_val_owned".to_string();
	set_session_role(&sid, "writer");
	with_session_id(sid.clone(), async {
		crate::session::context::register_active_skill(&sid, "val-owned", Some("writer"));
		let failures = run_validators("assistant output", &std::env::temp_dir()).await;
		assert_eq!(
			failures,
			vec![("val-owned".to_string(), "val-owned: broken\n".to_string())]
		);
	})
	.await;

	cleanup_session(&sid);
	get_retry_tracker().write().expect("retry lock").clear();
}

#[tokio::test]
#[serial]
async fn an_active_foreign_skill_never_suppresses_own_rule_activation() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "xnotes", &["content(xnotes)"]);
	install_owned_skill("writer", "xnotes", &["content(xnotes)"]);

	let sid = "__skillauto_foreign_active".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	set_session_role(&sid, "developer");
	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		// The pool stays owner-scoped: the own skill is in it, nothing qualified.
		init_pool("developer");
		let names = pool_names(&sid);
		assert!(names.contains(&"xnotes".to_string()), "{names:?}");
		assert!(!names.iter().any(|name| name.contains('/')), "{names:?}");
		// The writer namesake, loaded explicitly by reference, is active when the own rule fires.
		crate::session::context::register_active_skill(&sid, "writer/xnotes", Some("writer"));
		run_activation("please xnotes now", &std::env::temp_dir(), &mut session, &test_config()).await;
	})
	.await;

	assert!(
		session
			.session
			.messages
			.iter()
			.any(|m| m.content.contains("<skill name=\"xnotes\" tap_namespace=\"developer\"")),
		"the own rule still activates the own skill: {:?}",
		session.session.messages
	);
	assert!(has_active_skill(&sid, "xnotes"));
	assert!(has_active_skill(&sid, "writer/xnotes"));
}

#[cfg(unix)] // The fixture executes POSIX shell scripts.
#[tokio::test]
#[serial]
async fn validators_run_for_the_own_skill_only_never_for_a_foreign_active() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let own = install_owned_skill("developer", "xnotes", &[]);
	write_validate_script(&own, "#!/bin/sh\necho 'own validator' >&2\nexit 1\n");
	let foreign = install_owned_skill("writer", "xnotes", &[]);
	write_validate_script(&foreign, "#!/bin/sh\necho 'foreign validator' >&2\nexit 1\n");

	let sid = "__skillauto_foreign_validator".to_string();
	set_session_role(&sid, "developer");
	with_session_id(sid.clone(), async {
		crate::session::context::register_active_skill(&sid, "xnotes", Some("developer"));
		crate::session::context::register_active_skill(&sid, "writer/xnotes", Some("writer"));
		let failures = run_validators("assistant output", &std::env::temp_dir()).await;
		assert_eq!(
			failures,
			vec![("xnotes".to_string(), "own validator\n".to_string())],
			"the foreign skill's validator never runs and the own one still does"
		);
	})
	.await;
	cleanup_session(&sid);
}

// ---------------------------------------------------------------------------
// Semantic scoring of the pool
// ---------------------------------------------------------------------------

/// A pool entry whose only rule is one semantic phrase, authored as a skill
/// would write it.
fn semantic_entry(name: &str, phrase: &str) -> PoolEntry {
	PoolEntry {
		name: name.to_string(),
		description: format!("Test skill {name}"),
		rules: vec![vec![
			ActivateCheck::parse(&format!("semantic({phrase})")).expect("semantic check parses")
		]],
		evolution: None,
	}
}

#[tokio::test]
#[serial]
async fn compute_semantic_scores_is_none_without_a_phrase_to_score() {
	// No semantic rule at all: the embedding model is never asked.
	let without_rules = vec![rule_less_entry("covtest-no-rules")];
	assert!(compute_semantic_scores("deploy the service", &without_rules, &[])
		.await
		.is_none());

	// The only semantic skill is already active, so its phrase is not scored.
	let active_only = vec![semantic_entry("covtest-semantic-active", "deploy the service")];
	assert!(compute_semantic_scores(
		"deploy the service",
		&active_only,
		&["covtest-semantic-active".to_string()]
	)
	.await
	.is_none());
}

#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn compute_semantic_scores_scores_the_phrases_of_inactive_skills_only() {
	// Scoring embeds, and embedding writes its cache into the data directory,
	// so the directory is sandboxed and the env-guarded tests stay out.
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();

	// Embedding once loads the model, which the scoring requires to be ready.
	crate::embeddings::embed("warm up the embedding model")
		.await
		.expect("embedding model loads");

	let entries = vec![
		semantic_entry("covtest-semantic-active", "bake a sourdough loaf"),
		semantic_entry("covtest-semantic-deploy", "deploy the service to production"),
		semantic_entry("covtest-semantic-poem", "write a poem about the sea"),
	];
	let scores = compute_semantic_scores(
		"please deploy the service to production now",
		&entries,
		&["covtest-semantic-active".to_string()],
	)
	.await
	.expect("semantic scores");

	assert_eq!(scores.len(), 2, "only the inactive skills' phrases are scored");
	assert!(!scores.contains_key("bake a sourdough loaf"));
	let deploy = scores["deploy the service to production"];
	let poem = scores["write a poem about the sea"];
	assert!((-1.0..=1.0).contains(&deploy), "cosine out of range: {deploy}");
	assert!((-1.0..=1.0).contains(&poem), "cosine out of range: {poem}");
	assert!(
		deploy > poem,
		"the phrase close to the message must score higher: deploy={deploy} poem={poem}"
	);
}

// ---------------------------------------------------------------------------
// Semantic winner selection inside run_activation
// ---------------------------------------------------------------------------

/// A semantic candidate that beats the runner-up by the margin activates on its
/// own; the runner-up stays out of the session.
#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn a_semantic_winner_that_clears_the_margin_activates() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let phrase = "write rust property based tests with proptest";
	install_owned_skill("developer", "semantic-winner", &[&format!("semantic({phrase})")]);
	install_owned_skill(
		"developer",
		"semantic-loser",
		&["semantic(bake sourdough bread at home)"],
	);

	// The scoring needs the model live before the rules are read.
	crate::embeddings::embed("warm up the embedding model")
		.await
		.expect("embedding model loads");

	let sid = "__skillauto_semantic_win".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	set_session_role(&sid, "developer:rust");
	// The pool is the one built here, so neither the working directory nor the
	// home directory can add a candidate.
	set_pool(vec![
		semantic_entry("semantic-winner", phrase),
		semantic_entry("semantic-loser", "bake sourdough bread at home"),
	]);

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation(phrase, &std::env::temp_dir(), &mut session, &test_config()).await;
	})
	.await;

	assert!(has_active_skill(&sid, "semantic-winner"));
	assert!(!has_active_skill(&sid, "semantic-loser"));
	assert_eq!(session.session.messages.len(), 1, "only the winner is injected");
	assert!(session.session.messages[0]
		.content
		.contains("<skill name=\"semantic-winner\""));
}

/// Two skills whose semantic phrases are identical score the same, so neither
/// clears the margin and the turn injects nothing.
#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn two_semantic_candidates_inside_the_margin_activate_nothing() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let phrase = "write rust property based tests with proptest";
	install_owned_skill("developer", "semantic-twin-a", &[&format!("semantic({phrase})")]);
	install_owned_skill("developer", "semantic-twin-b", &[&format!("semantic({phrase})")]);

	crate::embeddings::embed("warm up the embedding model")
		.await
		.expect("embedding model loads");

	let sid = "__skillauto_semantic_tie".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	set_session_role(&sid, "developer:rust");
	// Both entries carry the same phrase, and nothing else can enter the pool.
	set_pool(vec![
		semantic_entry("semantic-twin-a", phrase),
		semantic_entry("semantic-twin-b", phrase),
	]);

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation(phrase, &std::env::temp_dir(), &mut session, &test_config()).await;
	})
	.await;

	assert!(!has_active_skill(&sid, "semantic-twin-a"));
	assert!(!has_active_skill(&sid, "semantic-twin-b"));
	assert!(session.session.messages.is_empty(), "an undecided tie injects nothing");
}

/// A skill with two semantic groups that both match keeps the best one: the
/// lower-scoring group must not take over the trigger of the higher one.
#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn a_skill_with_two_semantic_groups_keeps_the_best_group() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	let phrase = "write rust property based tests with proptest";
	let weaker = "bake sourdough bread at home";
	// The weaker group has to match for the comparison to happen at all, so its
	// threshold sits below any cosine this model produces.
	install_owned_skill(
		"developer",
		"two-groups",
		&[&format!("semantic({phrase})"), &format!("semantic({weaker}, -1.0)")],
	);

	crate::embeddings::embed("warm up the embedding model")
		.await
		.expect("embedding model loads");

	let sid = "__skillauto_two_groups".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	set_session_role(&sid, "developer:rust");
	let (frames_tx, mut frames) = tokio::sync::mpsc::unbounded_channel();
	crate::session::context::set_notification_sender_for_session(&sid, frames_tx);
	set_pool(vec![PoolEntry {
		name: "two-groups".to_string(),
		description: String::new(),
		rules: vec![
			vec![ActivateCheck::parse(&format!("semantic({phrase})")).expect("semantic check parses")],
			vec![ActivateCheck::parse(&format!("semantic({weaker}, -1.0)")).expect("semantic check parses")],
		],
		evolution: None,
	}]);

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation(phrase, &std::env::temp_dir(), &mut session, &test_config()).await;
	})
	.await;

	let notifications: Vec<_> = std::iter::from_fn(|| frames.try_recv().ok()).collect();
	let activation = notifications
		.into_iter()
		.find_map(|frame| match frame {
			crate::protocol::ServerMessage::Skill(payload) if payload.action == "activate" => Some(payload),
			_ => None,
		})
		.expect("the activation notifies");
	assert_eq!(activation.name, "two-groups");
	let best_trigger = format!("semantic({phrase})");
	assert_eq!(
		activation.trigger.as_deref(),
		Some(best_trigger.as_str()),
		"the best-scoring group must stay the trigger"
	);
}

// ---------------------------------------------------------------------------
// Plugin-registered skill directories and bindings
// ---------------------------------------------------------------------------

/// A skill directory a plugin registered with a mode we do not know is skipped
/// rather than guessed at.
#[tokio::test]
#[serial]
async fn a_plugin_skill_dir_with_an_unknown_mode_is_skipped() {
	let root = tempfile::tempdir().unwrap();
	let dir = write_plugin_skill(root.path(), "plugin-unknown-mode");
	let answer = skill_dirs_answer(&[("unknown", &dir, "sideways")]);
	let session = PluginSession::start("skills-unknown-mode", stub_answering(answer)).await;
	let _session = SessionGuard {
		sid: session.sid.clone(),
	};
	get_pool()
		.write()
		.unwrap()
		.insert(session.sid.clone(), SkillPool { entries: Vec::new() });

	session.send_event().await;

	assert!(
		pool_names(&session.sid).is_empty(),
		"an unknown mode must not enter the pool"
	);
}

/// A binding whose skill no plugin registered in this session is not observe-only:
/// a deterministic match activates it like any other skill.
#[tokio::test]
#[serial]
async fn a_binding_no_plugin_owns_does_not_hold_a_skill_back() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "unowned-binding", &["content(rust)"]);

	let sid = "__skillauto_unowned_binding".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	set_session_role(&sid, "developer:rust");
	set_pool(vec![PoolEntry {
		name: "unowned-binding".to_string(),
		description: String::new(),
		rules: content_rule("rust"),
		evolution: Some(SkillBinding {
			id: "unowned".to_string(),
			shadow: true,
		}),
	}]);

	let mut session = ChatSession::for_tests(Vec::new());
	with_session_id(sid.clone(), async {
		run_activation(
			"please help with rust development",
			&std::env::temp_dir(),
			&mut session,
			&test_config(),
		)
		.await;
	})
	.await;

	assert!(
		has_active_skill(&sid, "unowned-binding"),
		"a binding no plugin owns must not make the skill observe-only"
	);
}

/// A plugin that names a skill the pool does not hold activates nothing, even
/// when that skill is installed: the plugin is offered the pool's inactive
/// skills only, and `judgement::SKILLS.pick` drops an answer naming anything
/// else, so the choice never reaches activation.
#[tokio::test]
#[serial]
async fn a_choice_outside_the_pool_activates_nothing() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _guard = SharedDataDir::new();
	install_owned_skill("developer", "present", &[]);
	install_owned_skill("developer", "ghost", &[]);

	let sid = "__skillauto_judge_ghost".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	let stub = activate_with_judging_plugin(
		&sid,
		skill_choice("ghost", 0.99),
		vec![rule_less_entry("present")],
		"please write the release notes",
	)
	.await;

	assert!(!has_active_skill(&sid, "present"));
	assert!(
		!has_active_skill(&sid, "ghost"),
		"a skill outside the pool must not be activated, installed or not"
	);
	assert_eq!(stub.sent("judge").len(), 1, "the plugin was asked once");
}

/// A `.agents/skills` path that is a file, not a directory, contributes
/// nothing and stops no other source: the pool equals the one built with no
/// project `.agents` directory at all. Both builds read the same tap set and
/// the same home directory, so the comparison needs no environment control.
#[tokio::test]
#[serial]
async fn init_pool_skips_a_universal_skill_dir_that_is_a_file() {
	let _guard = SharedDataDir::new();
	let sid = "__skillauto_universal_file".to_string();
	let _workdir = WorkdirGuard {
		sid: sid.clone(),
		previous: crate::session::context::get_current_workdir(&sid),
	};
	install_owned_skill("developer", "universal-file-tap", &[]);

	let without_agents = tempfile::tempdir().expect("workdir");
	let with_file = tempfile::tempdir().expect("workdir");
	std::fs::create_dir_all(with_file.path().join(".agents")).expect("agents dir");
	std::fs::write(with_file.path().join(".agents/skills"), "not a directory").expect("skills file");

	with_session_id(sid.clone(), async {
		crate::mcp::workdir::set_session_working_directory(without_agents.path().to_path_buf());
		clear_pool();
		init_pool("developer");
		let baseline = pool_names(&sid);
		assert!(
			baseline.contains(&"universal-file-tap".to_string()),
			"the tap source must load: {baseline:?}"
		);

		crate::mcp::workdir::set_session_working_directory(with_file.path().to_path_buf());
		clear_pool();
		init_pool("developer");

		assert_eq!(
			pool_names(&sid),
			baseline,
			"an unreadable skills path contributes nothing and stops no other source"
		);
	})
	.await;
}

fn advice_config(mut config: crate::config::Config) -> crate::config::Config {
	config.mcp.servers = vec![crate::config::McpServerConfig::builtin(
		"runtime",
		crate::config::DEFAULT_MCP_TIMEOUT_SECONDS,
		vec!["skill".to_string()],
	)];
	config
}

#[tokio::test]
#[serial]
async fn skill_advice_follows_actual_activation_and_resolved_tool_access() {
	use crate::session::context::{set_session_mode, SessionMode};

	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	let workdir = tempfile::tempdir().unwrap();
	let sid = "skill-advice-gates".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	let foreign_dir = install_owned_skill("writer", "postgres-migrations", &[]);
	install_owned_skill("developer", "brief-only", &["content(inline-check)"]);
	let prompt = "Plan postgres migrations for an existing schema";
	set_session_role(&sid, "developer:rust");
	set_session_mode(&sid, SessionMode::default());
	crate::session::context::set_session_workdir(&sid, workdir.path().to_path_buf());

	with_session_id(sid.clone(), async {
		let mut config = advice_config(test_config());
		crate::mcp::tool_map::initialize_tool_map(&config).await.unwrap();
		init_pool("developer:rust");
		let mut session = ChatSession::for_tests(Vec::new());
		let advice = run_activation(prompt, workdir.path(), &mut session, &config)
			.await
			.unwrap();
		assert!(advice.contains(r#""writer/postgres-migrations": Test skill postgres-migrations"#));
		assert!(session.session.messages.is_empty());
		assert!(!has_active_skill(&sid, "writer/postgres-migrations"));

		config.skills.activation_advice = false;
		assert!(run_activation(prompt, workdir.path(), &mut session, &config)
			.await
			.is_none());
		config.skills.activation_advice = true;
		config.skills.auto_activation = false;
		assert!(run_activation(prompt, workdir.path(), &mut session, &config)
			.await
			.is_none());
		config.skills.auto_activation = true;
		assert!(run_activation("okay", workdir.path(), &mut session, &config)
			.await
			.is_none());
		let control = format!("<system-note>\n{prompt}\n</system-note>");
		assert!(run_activation(&control, workdir.path(), &mut session, &config)
			.await
			.is_none());

		let mut no_skill = config.clone();
		no_skill.mcp.servers.clear();
		assert!(run_activation(prompt, workdir.path(), &mut session, &no_skill)
			.await
			.is_none());
		let mut ungranted = config.clone();
		ungranted.authored_grants = Some(Default::default());
		assert!(run_activation(prompt, workdir.path(), &mut session, &ungranted)
			.await
			.is_none());
		set_session_mode(
			&sid,
			SessionMode {
				readonly: true,
				..SessionMode::default()
			},
		);
		assert!(run_activation(prompt, workdir.path(), &mut session, &config)
			.await
			.is_none());
		set_session_mode(&sid, SessionMode::default());

		let mut disabled_tool = config.clone();
		disabled_tool.mcp.servers = vec![crate::config::McpServerConfig::builtin(
			"runtime",
			crate::config::DEFAULT_MCP_TIMEOUT_SECONDS,
			vec!["capability".to_owned()],
		)];
		assert!(run_activation(prompt, workdir.path(), &mut session, &disabled_tool)
			.await
			.is_none());

		let shadow = crate::plugins::protocol::SkillDir {
			id: "observe".into(),
			path: foreign_dir.to_string_lossy().into_owned(),
			mode: MODE_OBSERVE.into(),
		};
		PLUGIN_SKILLS
			.write()
			.unwrap()
			.get_or_insert_with(Default::default)
			.insert(sid.clone(), vec![("test-plugin".into(), shadow)]);
		let advice = run_activation(prompt, workdir.path(), &mut session, &config).await;
		assert!(!advice.is_some_and(|text| text.contains("writer/postgres-migrations")));
		PLUGIN_SKILLS.write().unwrap().as_mut().unwrap().remove(&sid);

		// A stale rule can match even though the underlying skill cannot load.
		// A true activation of the other fixture must still suppress advice.
		for (name, rule) in [("missing-skill", "postgres"), ("brief-only", "inline-check")] {
			get_pool().write().unwrap().insert(
				sid.clone(),
				SkillPool {
					entries: vec![PoolEntry {
						name: name.to_owned(),
						description: String::new(),
						rules: content_rule(rule),
						evolution: None,
					}],
				},
			);
			let advice = run_activation(&format!("{prompt} inline-check"), workdir.path(), &mut session, &config).await;
			if name == "missing-skill" {
				assert!(advice.unwrap().contains("writer/postgres-migrations"));
			} else {
				assert!(advice.is_none());
				assert!(has_active_skill(&sid, "brief-only"));
				assert!(session
					.session
					.messages
					.iter()
					.any(|msg| msg.content.contains("<skill name=\"brief-only\"")));
			}
		}
	})
	.await;
}

#[tokio::test]
#[serial]
async fn skill_advice_uses_the_loadable_reference_and_description() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	default_tap_dir();
	let workdir = tempfile::tempdir().unwrap();
	let sid = "skill-advice-directory-mismatch".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	set_session_role(&sid, "developer:rust");
	crate::session::context::set_session_mode(&sid, Default::default());
	crate::session::context::set_session_workdir(&sid, workdir.path().to_path_buf());

	let project = workdir.path().join(".agents/skills");
	write_file(
		&project.join("renamed").join("SKILL.md"),
		&skill_md("orphan-postgres-skill", "", &[]),
	);
	write_file(
		&project.join("wrong-directory").join("SKILL.md"),
		&skill_md("postgres-migrations", "", &[]).replace("Test skill", "Wrong source for"),
	);
	let registered = workdir.path().join("registered");
	write_file(&registered.join("SKILL.md"), &skill_md("postgres-migrations", "", &[]));
	let advice = with_session_id(sid.clone(), async {
		let config = advice_config(test_config());
		crate::mcp::tool_map::isolate_session_tool_map(&sid);
		crate::mcp::tool_map::initialize_tool_map(&config).await.unwrap();
		init_pool("developer:rust");
		PLUGIN_SKILLS.write().unwrap().as_mut().unwrap().insert(
			sid.clone(),
			vec![(
				"test-plugin".into(),
				crate::plugins::protocol::SkillDir {
					id: "registered".into(),
					path: registered.to_string_lossy().into_owned(),
					mode: MODE_APPLY.into(),
				},
			)],
		);
		let mut session = ChatSession::for_tests(Vec::new());
		run_activation(
			"Plan postgres migrations or use the orphan postgres skill",
			workdir.path(),
			&mut session,
			&config,
		)
		.await
	})
	.await;
	PLUGIN_SKILLS.write().unwrap().as_mut().unwrap().remove(&sid);
	let advice = advice.expect("the loadable postgres-migrations skill should be recommended");
	assert!(advice.contains(r#""postgres-migrations": Test skill postgres-migrations"#));
	assert!(!advice.contains("Wrong source"));
	assert!(!advice.contains("orphan-postgres-skill"));
}

#[tokio::test]
#[serial]
async fn skill_advice_survives_a_failed_auto_activation_history_write() {
	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	let workdir = tempfile::tempdir().unwrap();
	let sid = "skill-advice-failed-injection".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	set_session_role(&sid, "developer:rust");
	crate::session::context::set_session_mode(&sid, Default::default());
	crate::session::context::set_session_workdir(&sid, workdir.path().to_path_buf());
	let (frames_tx, mut frames) = tokio::sync::mpsc::unbounded_channel();
	crate::session::context::set_notification_sender_for_session(&sid, frames_tx);
	install_owned_skill("developer", "postgres-migrations", &["content(postgres migrations)"]);

	with_session_id(sid.clone(), async {
		let config = advice_config(test_config());
		crate::mcp::tool_map::isolate_session_tool_map(&sid);
		crate::mcp::tool_map::initialize_tool_map(&config).await.unwrap();
		init_pool("developer:rust");
		let mut session = ChatSession::for_tests(Vec::new());
		// Opening the directory itself as a session log must fail.
		session.session.session_file = Some(workdir.path().to_path_buf());
		let prompt = "Plan postgres migrations";
		let advice = run_activation(prompt, workdir.path(), &mut session, &config).await;
		assert!(session.session.messages.is_empty());
		assert!(!has_active_skill(&sid, "postgres-migrations"));
		assert!(advice
			.unwrap()
			.contains(r#""postgres-migrations": Test skill postgres-migrations"#));
		assert!(!std::iter::from_fn(|| frames.try_recv().ok()).any(|frame| matches!(
			frame,
			crate::protocol::ServerMessage::Skill(payload) if payload.action == "activate"
		)));

		session.session.session_file = Some(workdir.path().join("session.json.zst"));
		assert!(run_activation(prompt, workdir.path(), &mut session, &config)
			.await
			.is_none());
		assert!(has_active_skill(&sid, "postgres-migrations"));
		assert_eq!(session.session.messages.len(), 1);
		assert!(session.session.messages[0]
			.content
			.contains("# postgres-migrations body"));
		assert!(std::iter::from_fn(|| frames.try_recv().ok()).any(|frame| matches!(
			frame,
			crate::protocol::ServerMessage::Skill(payload) if payload.action == "activate"
		)));
	})
	.await;
}

#[tokio::test]
#[serial]
async fn cancelled_capability_setup_is_finished_on_the_next_turn() {
	use crate::mcp::runtime::fake_mcp_server::{serve_fake_mcp_server, spawn_fake_mcp_server};
	use crate::session::context::{get_dynamic_server_for_session, init_session_services, skills_pending_setup};
	use tokio::net::TcpListener;

	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	let ready_server = spawn_fake_mcp_server().await;
	let ready_url: &str = &ready_server;
	let _ready_connection = ConnectedServerGuard("skill-cancel-ready".to_string());
	let _pending_connection = ConnectedServerGuard("skill-cancel-pending".to_string());
	// Accept the second server's connection but never answer its MCP handshake.
	let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
	let pending_url = format!("http://{}/mcp", listener.local_addr().unwrap());
	let cap = default_tap_dir().join("capabilities/skill-cancel-cap");
	write_file(&cap.join("config.toml"), "triggers = [\"skill cancel\"]\n");
	write_file(
		&cap.join("default.toml"),
		&format!(
			"[[mcp.servers]]\nname = \"skill-cancel-ready\"\ntype = \"http\"\nurl = \"{ready_url}\"\ntimeout_seconds = 10\ntools = []\n\
			 [[mcp.servers]]\nname = \"skill-cancel-pending\"\ntype = \"http\"\nurl = \"{pending_url}\"\ntimeout_seconds = 10\ntools = []\n"
		),
	);
	let name = "skill-cancel";
	let skill_dir = install_owned_skill("developer", name, &[]);
	write_file(
		&skill_dir.join("SKILL.md"),
		"---\nname: skill-cancel\ndescription: cancellation fixture\ncapabilities: skill-cancel-cap\n---\n\n# skill-cancel body\n",
	);

	let sid = "skill-auto-cancel".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	let workdir = tempfile::tempdir().unwrap();
	let history = workdir.path().join("session.jsonl.zst");
	let mut session = ChatSession::for_tests(Vec::new());
	session.session.session_file = Some(history.clone());
	let config = test_config();
	with_session_id(sid.clone(), async {
		init_session_services("developer", Default::default());
		let socket = {
			let mut activate = std::pin::pin!(auto_activate_skill(name, "test", None, &mut session, &config));
			tokio::select! {
				result = tokio::time::timeout(Duration::from_secs(5), listener.accept()) => {
					result.expect("capability setup should connect").unwrap().0
				}
				result = &mut activate => panic!("activation returned before setup was cancelled: {result}"),
			}
		};

		assert!(has_active_skill(&sid, name));
		assert_eq!(session.session.messages.len(), 1);
		assert!(session.session.messages[0].content.contains("# skill-cancel body"));
		let persisted = crate::session::persistence::load_session(&history).unwrap();
		assert_eq!(persisted.messages.len(), 1);
		assert_eq!(persisted.messages[0].content, session.session.messages[0].content);
		let enabled = |server: &str| get_dynamic_server_for_session(&sid, server).is_some_and(|(_, enabled)| enabled);
		assert!(enabled("skill-cancel-ready"));
		assert!(!enabled("skill-cancel-pending"));

		// The server answers now. A message too short to match any rule still
		// finishes the setup, without adding the body again.
		drop(socket);
		let _pending_server = serve_fake_mcp_server(listener);
		assert!(run_activation("go on", workdir.path(), &mut session, &config)
			.await
			.is_none());
		assert!(enabled("skill-cancel-ready"));
		assert!(enabled("skill-cancel-pending"));
		assert!(skills_pending_setup(&sid).is_empty());
		assert_eq!(session.session.messages.len(), 1);
		assert!(!auto_activate_skill(name, "test", None, &mut session, &config).await);
		assert_eq!(session.session.messages.len(), 1);

		// Forget must release the grants of both setup runs.
		let call = crate::mcp::McpToolCall {
			tool_name: "skill".into(),
			tool_id: "forget-cancelled-skill".into(),
			parameters: serde_json::json!({ "action": "forget", "name": name }),
		};
		let result = super::super::skill::execute_skill_tool(&call, &config).await.unwrap();
		assert!(!result.is_error());
		assert!(get_dynamic_server_for_session(&sid, "skill-cancel-ready").is_none());
		assert!(get_dynamic_server_for_session(&sid, "skill-cancel-pending").is_none());
	})
	.await;
}

#[tokio::test]
#[serial]
async fn failed_skill_schema_refresh_leaves_existing_grant_routable() {
	use crate::mcp::runtime::dynamic;
	use crate::mcp::runtime::fake_mcp_server::{spawn_failing_shell_refresh_server, FAKE_TOOL};
	use crate::mcp::tool_map;
	use crate::session::context::{
		get_dynamic_server_for_session, init_session_services, take_skill_capability_servers,
	};

	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	let fake = spawn_failing_shell_refresh_server().await;
	let url: &str = &fake;
	let server = "skill-refresh-server";
	let _connection = ConnectedServerGuard(server.to_string());
	let sid = "skill-auto-refresh".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	let config = test_config();
	let cap = default_tap_dir().join("capabilities/skill-refresh-cap");
	write_file(&cap.join("config.toml"), "triggers = [\"skill refresh\"]\n");
	write_file(
		&cap.join("default.toml"),
		&format!(
			"[roles.mcp]\nallowed_tools = [\"shell\"]\n\
			 [[mcp.servers]]\nname = \"{server}\"\ntype = \"http\"\nurl = \"{url}\"\ntimeout_seconds = 10\ntools = [\"{FAKE_TOOL}\"]\n"
		),
	);
	for name in ["first-grant", "second-grant"] {
		let skill_dir = install_owned_skill("developer", name, &[]);
		write_file(
			&skill_dir.join("SKILL.md"),
			&format!(
				"---\nname: {name}\ndescription: refresh fixture\ncapabilities: skill-refresh-cap\n---\n\n# {name} body\n"
			),
		);
	}
	let workdir = tempfile::tempdir().unwrap();
	let history = workdir.path().join("session.jsonl.zst");
	let mut session = ChatSession::for_tests(Vec::new());
	session.session.session_file = Some(history.clone());
	with_session_id(sid.clone(), async {
		init_session_services("developer", Default::default());
		tool_map::isolate_session_tool_map(&sid);
		tool_map::initialize_tool_map(&config).await.unwrap();
		let use_skill = |name: &str| crate::mcp::McpToolCall {
			tool_name: "skill".into(),
			tool_id: name.to_string(),
			parameters: serde_json::json!({ "name": name }),
		};
		let first = super::super::skill::execute_automatic_use(&use_skill("first-grant"), &mut session, &config)
			.await
			.unwrap();
		assert!(!first.is_error());
		assert!(!first.extract_content().contains("Loaded capability"));
		assert!(get_dynamic_server_for_session(&sid, server).is_some_and(|(_, enabled)| !enabled));
		assert!(dynamic::get_functions(server).is_none());
		assert!(tool_map::get_tool_server_name(FAKE_TOOL).is_none());
		assert!(tool_map::get_tool_server_name("shell").is_none());

		let original =
			dynamic::enable_server_with_owner(server, Some(vec![FAKE_TOOL.to_string()]), &config, Some("original"))
				.await
				.unwrap();
		assert_eq!(
			original.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(),
			[FAKE_TOOL]
		);

		let second = super::super::skill::execute_automatic_use(&use_skill("second-grant"), &mut session, &config)
			.await
			.unwrap();
		assert!(!second.is_error());
		assert!(!second.extract_content().contains("Loaded capability"));
		assert!(get_dynamic_server_for_session(&sid, server).is_some_and(|(_, enabled)| enabled));
		let exposed = dynamic::get_functions(server).unwrap();
		assert_eq!(exposed.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), [FAKE_TOOL]);
		assert_eq!(exposed[0].parameters, original[0].parameters);
		assert_eq!(tool_map::get_tool_server_name(FAKE_TOOL).as_deref(), Some(server));
		assert!(tool_map::get_tool_server_name("shell").is_none());
		assert_eq!(take_skill_capability_servers(&sid, "original"), [server]);
		let persisted = crate::session::persistence::load_session(&history).unwrap();
		assert_eq!(persisted.messages.len(), 2);
		for (message, name) in persisted.messages.iter().zip(["first-grant", "second-grant"]) {
			assert!(message.content.contains(&format!("# {name} body")));
			assert!(has_active_skill(&sid, name));
			assert!(take_skill_capability_servers(&sid, name).is_empty());
		}
	})
	.await;
}

#[tokio::test]
#[serial]
#[serial_test::serial(embed_model)]
async fn skill_advice_caches_catalog_metadata_but_not_the_query() {
	use crate::embeddings;

	let _env = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	// Join the embedding service without adding any reusable vectors.
	embeddings::embed_many(&[]).await.unwrap();
	let unique = uuid::Uuid::new_v4();
	let query = format!("Help plan private work for {unique}");
	let description = format!("Plan work with the catalog fixture {unique}");
	let meta =
		super::super::skill::parse_skill_meta(&format!("---\nname: planning\ndescription: {description}\n---\n"))
			.unwrap();
	let catalog_text = format!("planning: {description}");
	let catalog = [super::super::skill::SkillEntry {
		meta,
		dir: PathBuf::new(),
		reference: "planning".into(),
	}];
	assert_eq!(
		embeddings::chunk_to_token_limit(&query, embeddings::EMBED_MAX_INPUT_TOKENS),
		[query.as_str()]
	);
	assert!(!embeddings::is_reusably_cached(&query));
	assert!(!embeddings::is_reusably_cached(&catalog_text));

	let scores = advice_similarity(&query, &catalog).await;
	assert_eq!(scores.len(), 1);
	assert!(scores[0].is_finite());
	assert!(!embeddings::is_reusably_cached(&query));
	assert!(embeddings::is_reusably_cached(&catalog_text));
}

#[tokio::test]
#[serial]
async fn skill_advice_reaches_the_inbox_provider_request_once_without_persisting() {
	use crate::session::chat::session::execute_api_call_and_process_response;
	use crate::session::chat::test_support::{
		fake_provider_config, final_response, spawn_recording_stub, EnvGuard, ENV_LOCK,
	};
	use crate::session::context::{set_session_mode, SessionMode};
	use crate::session::inbox::{InboxMessage, InboxSource};
	use crate::session::output::{OutputMode, SilentSink};

	let _env = ENV_LOCK.lock().await;
	let _provider = EnvGuard::new(&["OLLAMA_API_URL"]);
	let _data = SharedDataDir::new();
	let workdir = tempfile::tempdir().unwrap();
	let sid = "skill-advice-inbox".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	// Only a foreign rule-less skill exists; the owning rule pool is empty.
	install_owned_skill("writer", "postgres-migrations", &[]);
	set_session_role(&sid, "developer:rust");
	set_session_mode(&sid, SessionMode::default());
	crate::session::context::set_session_workdir(&sid, workdir.path().to_path_buf());
	let config = advice_config(fake_provider_config());
	let (url, requests) =
		spawn_recording_stub(vec![final_response("First answer"), final_response("Second answer")]).await;
	std::env::set_var("OLLAMA_API_URL", url);

	let mut session = ChatSession::for_tests(Vec::new());
	session.model.clone_from(&config.model);
	let (_tx, rx) = tokio::sync::watch::channel(false);
	let prompt = "Help plan postgres migrations";
	with_session_id(sid.clone(), async {
		crate::mcp::tool_map::initialize_tool_map(&config).await.unwrap();
		init_pool("developer:rust");
		// The inline tap uses the same intent but must not stage advice for the parent.
		activate_for_inline_tap(prompt, workdir.path(), &mut session, &config).await;
		assert!(session.skill_advice.is_none());
		session
			.add_inbox_batch(
				vec![
					InboxMessage {
						source: InboxSource::Inject,
						content: prompt.to_owned(),
					},
					InboxMessage {
						source: InboxSource::Inject,
						content: prompt.to_owned(),
					},
				],
				&config,
				rx.clone(),
			)
			.await
			.unwrap();
		for round in 0..2 {
			if round == 1 {
				session
					.add_system_managed_turn_message("Second turn has no user task")
					.unwrap();
			}
			execute_api_call_and_process_response(
				&mut session,
				&config,
				"developer:rust",
				rx.clone(),
				OutputMode::NonInteractive,
				SilentSink,
			)
			.await
			.unwrap();
		}
	})
	.await;
	let requests = requests.lock().unwrap();
	assert_eq!(requests.len(), 2);
	let first = requests[0]["messages"].to_string();
	let second = requests[1]["messages"].to_string();
	assert_eq!(first.matches("Optional skill advice for this turn").count(), 1);
	assert!(first.contains("writer/postgres-migrations"));
	assert!(!first.contains("postgres-migrations body"));
	assert!(!second.contains("Optional skill advice for this turn"));
	assert!(session
		.session
		.messages
		.iter()
		.all(|msg| !msg.content.contains("Optional skill advice for this turn")));
	assert!(!has_active_skill(&sid, "writer/postgres-migrations"));
}

#[tokio::test]
#[serial]
async fn skill_advice_is_omitted_when_only_the_transcript_fits() {
	use crate::session::chat::session::execute_api_call_and_process_response;
	use crate::session::chat::test_support::{
		fake_provider_config, fake_session, final_response, spawn_recording_stub, EnvGuard, ENV_LOCK,
	};
	use crate::session::output::{OutputMode, SilentSink};

	let _env = ENV_LOCK.lock().await;
	let _provider = EnvGuard::new(&["OLLAMA_API_URL"]);
	let _data = SharedDataDir::new();
	let workdir = tempfile::tempdir().unwrap();
	let sid = "skill-advice-context-boundary".to_string();
	let _session = SessionGuard { sid: sid.clone() };
	set_session_role(&sid, "developer:rust");
	crate::session::context::set_session_mode(&sid, Default::default());
	crate::session::context::set_session_workdir(&sid, workdir.path().to_path_buf());
	install_owned_skill("writer", "postgres-migrations", &[]);
	let (url, requests) = spawn_recording_stub(vec![
		final_response("Configured cap"),
		final_response("Completion reserve"),
	])
	.await;
	std::env::set_var("OLLAMA_API_URL", url);

	let prompt = "Help plan postgres migrations";
	with_session_id(sid.clone(), async {
		let mut config = advice_config(fake_provider_config());
		crate::mcp::tool_map::isolate_session_tool_map(&sid);
		crate::mcp::tool_map::initialize_tool_map(&config).await.unwrap();
		init_pool("developer:rust");
		let (_tx, rx) = tokio::sync::watch::channel(false);
		for reserve_limited in [false, true] {
			let mut session = fake_session(prompt);
			let advice = run_activation(prompt, workdir.path(), &mut session, &config)
				.await
				.expect("the skill is relevant and callable");
			let baseline = session.get_full_context_tokens(&config).await;
			let cap = baseline + 1;
			if reserve_limited {
				config.max_session_tokens_threshold = 0;
				let window = crate::session::model_max_input_tokens(&session.model).unwrap();
				session.max_tokens = u32::try_from(window - cap).unwrap();
			} else {
				config.max_session_tokens_threshold = cap;
			}
			let mut projected = session.session.messages.clone();
			projected.push(crate::session::Session::build_message(
				"user",
				&crate::session::ensure_system_managed(&advice),
			));
			assert!(
				crate::session::estimate_sent_full_context_tokens(
					&projected,
					session.cached_tools.as_deref(),
					&session.model,
				) > cap
			);
			session.skill_advice = Some(advice);
			execute_api_call_and_process_response(
				&mut session,
				&config,
				"developer:rust",
				rx.clone(),
				OutputMode::NonInteractive,
				SilentSink,
			)
			.await
			.unwrap();
			assert!(session.skill_advice.is_none());
		}
	})
	.await;
	let requests = requests.lock().unwrap();
	assert_eq!(requests.len(), 2);
	for request in requests.iter() {
		let messages = request["messages"].to_string();
		assert!(messages.contains(prompt));
		assert!(!messages.contains("Optional skill advice for this turn"));
	}
}

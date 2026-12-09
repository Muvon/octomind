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
use crate::session::chat::test_support::EnvGuard;
use crate::session::context::{with_session_id, SessionMode};
use serial_test::serial;

fn call(params: Value) -> McpToolCall {
	McpToolCall {
		tool_name: "tap".into(),
		tool_id: "test".into(),
		parameters: params,
	}
}

#[tokio::test]
async fn creation_rejects_unknown_fields_and_copies_before_writing_any_definition() {
	let config = toml::from_str(include_str!("../../../config-templates/default.toml")).unwrap();
	let id = "author-denies-invalid".to_owned();
	with_session_id(id.clone(), async {
		context::init_session_services("local", SessionMode::default());
		let params = json!({"action":"create","name":"test","description":"test","system":"hi","command":"no"});
		assert!(author(&call(params.clone()), &config)
			.await
			.unwrap_err()
			.to_string()
			.contains("invalid tap create"));
		context::set_session_mode(
			&id,
			SessionMode {
				copy: true,
				readonly: false,
			},
		);
		assert!(author(&call(params), &config)
			.await
			.unwrap_err()
			.to_string()
			.contains("copy"));
		context::cleanup_session(&id);
	})
	.await;
}

/// A config the child process could load too: the default template with the
/// attention machinery on, so the `core` server advertises `recall` — the one
/// builtin tool a role may be granted.
fn sandbox_config_dir(tag: &str) -> std::path::PathBuf {
	let mut value: toml::Value =
		toml::from_str(include_str!("../../../config-templates/default.toml")).expect("parse default config template");
	value["compression"]["attention"]["enabled"] = toml::Value::Boolean(true);
	let dir = std::env::temp_dir().join(format!("octomind-tap-author-{tag}-{}", std::process::id()));
	std::fs::create_dir_all(&dir).expect("sandbox config dir");
	std::fs::write(
		dir.join("config.toml"),
		toml::to_string(&value).expect("serialize sandbox config"),
	)
	.expect("write sandbox config");
	dir
}

/// A model no provider serves is refused before anything is written.
#[tokio::test]
async fn creation_rejects_a_model_no_provider_serves() {
	let config = toml::from_str(include_str!("../../../config-templates/default.toml")).unwrap();
	let id = "author-model-invalid".to_owned();

	with_session_id(id.clone(), async {
		context::init_session_services("local", SessionMode::default());
		let params = json!({
			"action": "create",
			"name": "modeltest",
			"description": "test",
			"system": "hi",
			"model": "no-such-provider/no-such-model"
		});
		let err = author(&call(params), &config).await.unwrap_err().to_string();
		assert!(err.contains("tap create model.name"), "got: {err}");
		assert!(err.contains("no-such-provider/no-such-model"), "got: {err}");
		context::cleanup_session(&id);
	})
	.await;
}

/// A tool the creator cannot call itself is refused.
#[tokio::test]
#[serial]
async fn creation_rejects_a_tool_the_creator_cannot_call() {
	let dir = sandbox_config_dir("unknown-tool");
	let _env = EnvGuard::new(&["OCTOMIND_CONFIG_PATH"]);
	std::env::set_var("OCTOMIND_CONFIG_PATH", dir.join("config.toml"));
	let config = Config::load().expect("sandbox config loads");
	let id = "author-unknown-tool".to_owned();

	with_session_id(id.clone(), async {
		context::init_session_services("local", SessionMode::default());
		crate::mcp::tool_map::isolate_session_tool_map(&id);
		let params = json!({
			"action": "create",
			"name": "unknowntool",
			"description": "test",
			"system": "hi",
			"tools": ["definitely_not_a_tool"]
		});
		let err = author(&call(params), &config).await.unwrap_err().to_string();
		assert!(
			err.contains("tool 'definitely_not_a_tool' is not available to the creator"),
			"got: {err}"
		);
		crate::mcp::tool_map::clear_session_tool_map(&id);
		context::cleanup_session(&id);
	})
	.await;

	let _ = std::fs::remove_dir_all(&dir);
}

/// A tool that manages session-local authority is available to the creator but
/// can never be handed to a role.
#[tokio::test]
#[serial]
async fn creation_rejects_a_session_local_tool() {
	let dir = sandbox_config_dir("session-local");
	let _env = EnvGuard::new(&["OCTOMIND_CONFIG_PATH"]);
	std::env::set_var("OCTOMIND_CONFIG_PATH", dir.join("config.toml"));
	let config = Config::load().expect("sandbox config loads");
	let id = "author-session-local".to_owned();

	with_session_id(id.clone(), async {
		context::init_session_services("local", SessionMode::default());
		crate::mcp::tool_map::isolate_session_tool_map(&id);
		crate::mcp::tool_map::initialize_tool_map(&config)
			.await
			.expect("init tool map");
		let params = json!({
			"action": "create",
			"name": "sessionlocal",
			"description": "test",
			"system": "hi",
			"tools": ["tap"]
		});
		let err = author(&call(params), &config).await.unwrap_err().to_string();
		assert!(
			err.contains("manages, delegates or depends on session-local authority"),
			"got: {err}"
		);
		crate::mcp::tool_map::clear_session_tool_map(&id);
		context::cleanup_session(&id);
	})
	.await;

	let _ = std::fs::remove_dir_all(&dir);
}

/// A grantable tool the child process also runs is authored into the session,
/// naming the server that owns it.
#[tokio::test]
#[serial]
async fn creation_grants_a_tool_the_child_can_also_call() {
	let dir = sandbox_config_dir("granted");
	let _env = EnvGuard::new(&["OCTOMIND_CONFIG_PATH"]);
	std::env::set_var("OCTOMIND_CONFIG_PATH", dir.join("config.toml"));
	let config = Config::load().expect("sandbox config loads");
	let id = "author-granted".to_owned();

	with_session_id(id.clone(), async {
		context::init_session_services("local", SessionMode::default());
		crate::mcp::tool_map::isolate_session_tool_map(&id);
		crate::mcp::tool_map::initialize_tool_map(&config)
			.await
			.expect("init tool map");
		let params = json!({
			"action": "create",
			"name": "recallrole",
			"description": "test",
			"system": "hi",
			"tools": ["recall"]
		});
		let value = author(&call(params), &config).await.expect("authoring must succeed");
		// A session no tap owns authors into the personal namespace.
		let tag = format!("{}:recallrole", taps::PERSONAL);

		assert_eq!(value["role"], json!(tag));
		assert_eq!(value["scope"], json!("session"));

		let authored = manifest::private_role(&id, &tag).expect("the role is registered for the session");
		assert_eq!(authored.tag, tag);
		assert!(
			authored.raw.contains("core:recall"),
			"the grant must name the owning server: {}",
			authored.raw
		);

		crate::mcp::tool_map::clear_session_tool_map(&id);
		context::cleanup_session(&id);
	})
	.await;

	let _ = std::fs::remove_dir_all(&dir);
}

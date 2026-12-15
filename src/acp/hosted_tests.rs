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
use crate::session::chat::test_support::fake_provider_config;
use crate::session::context::with_session_id;
use serial_test::serial;

fn acp_args(tag: &str, name: &str) -> AcpArgs {
	AcpArgs {
		tag: Some(tag.to_string()),
		name: Some(name.to_string()),
		resume: None,
		resume_recent: false,
		model: None,
		effort: None,
		sandbox: false,
		readonly: false,
		copy: false,
		bound_tap: false,
	}
}

/// A command for the `assistant` role of the test configuration, in a directory of its own.
fn assistant_command(scope: &str, workdir: &Path) -> AcpCommand {
	AcpCommand {
		args: acp_args("assistant", scope),
		scope: scope.to_string(),
		workdir: workdir.to_path_buf(),
	}
}

fn agent_config() -> Config {
	let mut config = fake_provider_config();
	config.compression.model.model = Some("ollama:fake-model".to_string());
	config
}

fn here() -> PathBuf {
	std::env::current_dir().expect("working directory")
}

async fn hosted_in(session_id: &str) -> bool {
	with_session_id(session_id.to_string(), async { is_hosted() }).await
}

#[test]
fn the_bare_name_names_this_binary_and_another_file_name_does_not() {
	assert!(names_this_binary("octomind"));
	assert!(!names_this_binary("sh"));
	assert!(!names_this_binary("octomind.sh"));
	assert!(!names_this_binary("octomind.py"));
	assert!(!names_this_binary("octomind.bat"));
	assert!(!names_this_binary("octomind.cmd"));
	assert!(!names_this_binary("/no/such/directory/octomind"));
	// The test binary runs under another file name, so tests keep starting processes.
	let test_binary = std::env::current_exe().expect("test binary path");
	assert!(!names_this_binary(test_binary.to_str().expect("utf-8 path")));
}

#[test]
fn binary_name_matching_allows_exe_only_on_windows() {
	assert!(matches_binary_name("octomind", false));
	assert!(!matches_binary_name("octomind.exe", false));
	assert!(!matches_binary_name("octomind.sh", false));
	assert!(!matches_binary_name("Octomind", false));

	assert!(matches_binary_name("octomind", true));
	assert!(matches_binary_name("octomind.exe", true));
	assert!(matches_binary_name("OCTOMIND.EXE", true));
	assert!(!matches_binary_name("octomind.bat", true));
	assert!(!matches_binary_name("octomind.cmd", true));
	assert!(!matches_binary_name("octomind.ps1", true));
	assert!(!matches_binary_name("octomind.sh", true));
	assert!(!matches_binary_name("octomind.v2.exe", true));
}

// Serial: other serial tests change the working directory this one compares with.
#[test]
#[serial]
fn a_command_line_is_taken_only_when_a_process_would_see_the_same() {
	let here = here();
	let take = |args: &[&str]| AcpCommand::parse("octomind", args, &here);

	let named = take(&["acp", "developer", "--name", "run-1"]).expect("a named run fits");
	assert_eq!(named.scope, "run-1");
	assert_eq!(named.args.tag.as_deref(), Some("developer"));

	let resumed = take(&["acp", "developer", "--resume", "run-2"]).expect("a resumed run fits");
	assert_eq!(resumed.scope, "run-2");
	assert!(resumed.args.name.is_none(), "a resumed session keeps the name it has");

	let continued = take(&[
		"acp",
		"developer",
		"--name",
		"run-3",
		"--resume",
		"run-3",
		"--readonly",
		"--copy",
		"-m",
		"ollama:fake-model",
	])
	.expect("a continued tap run fits");
	assert_eq!(continued.scope, "run-3");
	assert!(continued.args.readonly && continued.args.copy);
	assert_eq!(continued.args.model.as_deref(), Some("ollama:fake-model"));

	let refused: [&[&str]; 8] = [
		&["acp", "developer", "--name", "a", "--resume", "b"],
		&["acp", "developer", "--name", ""],
		&["acp", "developer", "--sandbox"],
		&["acp", "developer", "--resume-recent"],
		&["acp", "developer", "--no-such-flag"],
		&["acp", "developer", "--bound-tap"],
		&["run", "developer"],
		&[],
	];
	for args in refused {
		assert!(take(args).is_none(), "{args:?} is left to a process");
	}
	assert!(AcpCommand::parse("sh", &["acp", "developer"], &here).is_none());
	assert!(AcpCommand::parse("octomind.sh", &["acp", "developer"], &here).is_none());

	let elsewhere = tempfile::tempdir().expect("tempdir");
	assert!(
		AcpCommand::parse("octomind", &["acp", "developer", "--name", "run-4"], elsewhere.path()).is_none(),
		"another directory has another .env"
	);
}

#[test]
#[serial]
fn an_unnamed_command_gets_the_name_its_session_will_have() {
	let _data = SharedDataDir::new();
	let command = AcpCommand::parse("octomind", &["acp", "developer"], &here()).expect("fits");
	assert!(!command.scope.is_empty());
	assert_eq!(command.args.name.as_deref(), Some(command.scope.as_str()));
}

#[tokio::test]
async fn a_hosted_session_is_recognised_on_any_task_until_its_agent_is_released() {
	let scope = "hosted-tests-registry-scope".to_string();
	let session = "hosted-tests-registry-session".to_string();
	SESSIONS.write().unwrap().insert(scope.clone(), scope.clone());
	SESSIONS.write().unwrap().insert(session.clone(), scope.clone());

	assert!(!is_hosted(), "a task outside every hosted session is the host's");
	for session_id in [&scope, &session] {
		let seen = with_session_id(session_id.clone(), async {
			(
				is_hosted(),
				crate::agent::inputs::is_non_interactive(),
				crate::agent::inputs::is_delegated(),
				crate::logging::tracing_setup::is_structured_output_mode(),
			)
		})
		.await;
		assert_eq!(seen, (true, true, true, true), "session {session_id}");
	}

	release(&scope);
	assert!(!hosted_in(&scope).await);
	assert!(!hosted_in(&session).await);
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn a_stopped_agent_closes_its_pipe_and_frees_its_scope() {
	let _data = SharedDataDir::new();
	let dir = tempfile::tempdir().expect("tempdir");
	let scope = "hosted-tests-stopped";

	let (mut agent, _writer, mut reader) = Agent::start(assistant_command(scope, dir.path()), || Ok(agent_config()))
		.await
		.expect("the agent starts")
		.expect("the agent is served in this process");
	assert!(hosted_in(scope).await);

	agent.stopped().await;

	let mut rest = Vec::new();
	tokio::io::AsyncReadExt::read_to_end(&mut reader, &mut rest)
		.await
		.expect("the agent's end of the pipe is closed");
	assert!(!hosted_in(scope).await);
	assert!(
		crate::session::context::get_session_role(&scope.to_string()).is_none(),
		"what was recorded for the scope is freed"
	);
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn a_second_agent_under_the_same_id_is_left_to_a_process() {
	let _data = SharedDataDir::new();
	let dir = tempfile::tempdir().expect("tempdir");
	let scope = "hosted-tests-twice";
	let (mut first, _writer, _reader) = Agent::start(assistant_command(scope, dir.path()), || Ok(agent_config()))
		.await
		.expect("the agent starts")
		.expect("the agent is served in this process");

	let second = Agent::start(assistant_command(scope, dir.path()), || Ok(agent_config())).await;

	assert!(matches!(second, Ok(None)));
	assert!(hosted_in(scope).await, "the first agent keeps its sessions");
	first.stopped().await;
	assert!(!hosted_in(scope).await);
}

#[tokio::test]
#[serial]
async fn a_hosted_session_maps_its_tools_apart_from_the_process() {
	// With the process map built from the same configuration, any other session would share it.
	let config = agent_config().get_merged_config_for_role("assistant");
	crate::mcp::tool_map::initialize_tool_map(&config)
		.await
		.expect("the process map builds");
	let scope = "hosted-tests-tool-map".to_string();
	assert!(claim(&scope));

	with_session_id(scope.clone(), crate::mcp::tool_map::initialize_tool_map(&config))
		.await
		.expect("the session's map builds");
	assert!(
		crate::mcp::tool_map::session_owns_tool_map(&scope),
		"a hosted session writes a map of its own"
	);

	release(&scope);
	assert!(
		!crate::mcp::tool_map::session_owns_tool_map(&scope),
		"the map ends with the agent"
	);
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn a_sandboxed_configuration_is_left_to_a_process() {
	let _data = SharedDataDir::new();
	let dir = tempfile::tempdir().expect("tempdir");
	let scope = "hosted-tests-sandboxed";

	let started = Agent::start(assistant_command(scope, dir.path()), || {
		let mut config = agent_config();
		config.sandbox = true;
		Ok(config)
	})
	.await;

	assert!(matches!(started, Ok(None)));
	assert!(!hosted_in(scope).await);
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn a_configuration_that_cannot_be_read_fails_the_start() {
	let dir = tempfile::tempdir().expect("tempdir");
	let scope = "hosted-tests-unreadable";

	let error = Agent::start(assistant_command(scope, dir.path()), || {
		Err(anyhow::anyhow!("unreadable"))
	})
	.await
	.expect_err("no configuration, no agent");

	assert!(
		format!("{error:#}").contains("load the agent's configuration"),
		"got: {error:#}"
	);
	assert!(!hosted_in(scope).await);
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn a_panic_before_serving_frees_its_scope_before_start_returns() {
	let dir = tempfile::tempdir().expect("tempdir");
	let scope = "hosted-tests-panicked";

	let error = Agent::start(assistant_command(scope, dir.path()), || {
		panic!("simulated config load panic")
	})
	.await
	.expect_err("a panicked agent thread fails the start");

	assert!(
		format!("{error:#}").contains("ended before it started serving"),
		"got: {error:#}"
	);
	assert!(!hosted_in(scope).await);
	assert!(claim(&scope.to_string()), "the scope is immediately reusable");
	release(&scope.to_string());
}

/// The role's MCP servers start with its first session, so one that takes its time
/// does not hold back the answer to `initialize`. `sleep` stands in for such a
/// server, which is why the test is Unix-only.
#[cfg(unix)]
#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn initialize_is_answered_before_the_roles_servers_start() {
	use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
	const SERVER_STAYS_SILENT_SECONDS: u64 = 600;
	const ANSWER_WITHIN: std::time::Duration = std::time::Duration::from_secs(10);
	let _data = SharedDataDir::new();
	let dir = tempfile::tempdir().expect("tempdir");
	let scope = "hosted-tests-initialize-first";
	let config = || {
		let mut config = agent_config();
		config.mcp.servers.push(crate::config::McpServerConfig::Stdin {
			name: "stays-silent".to_string(),
			command: "sleep".to_string(),
			args: vec![SERVER_STAYS_SILENT_SECONDS.to_string()],
			timeout_seconds: SERVER_STAYS_SILENT_SECONDS,
			tools: vec![],
			env: std::collections::HashMap::new(),
			cwd: None,
			auto_bind: Some(vec!["assistant".to_string()]),
		});
		Ok(config)
	};
	let (mut agent, mut writer, reader) = Agent::start(assistant_command(scope, dir.path()), config)
		.await
		.expect("the agent starts")
		.expect("the agent is served in this process");

	let initialize = serde_json::json!({
		"jsonrpc": "2.0",
		"id": 1,
		"method": "initialize",
		"params": {"protocolVersion": 1, "clientCapabilities": {}}
	});
	writer
		.write_all(format!("{initialize}\n").as_bytes())
		.await
		.expect("send initialize");
	let mut lines = tokio::io::BufReader::new(reader).lines();
	let answer = tokio::time::timeout(ANSWER_WITHIN, lines.next_line())
		.await
		.expect("initialize is answered while the role's server has not started")
		.expect("read the answer")
		.expect("the agent answers");
	let answer: serde_json::Value = serde_json::from_str(&answer).expect("a JSON-RPC response");
	assert_eq!(answer["id"], 1);
	assert!(answer.get("result").is_some(), "{answer}");

	agent.stopped().await;
}

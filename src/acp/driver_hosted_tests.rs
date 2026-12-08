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

//! A run driven against an agent hosted in this process: the exchange a process
//! gets, over the in-memory pipe.

use super::*;
use crate::acp::hosted::{AcpCommand, Agent};
use crate::directories::test_support::SharedDataDir;
use crate::session::chat::test_support::{fake_provider_config, final_response, spawn_stub, EnvGuard, ENV_LOCK};
use serial_test::serial;

fn agent_config() -> crate::config::Config {
	let mut config = fake_provider_config();
	config.compression.model.model = Some("ollama:fake-model".to_string());
	config
}

fn here() -> std::path::PathBuf {
	std::env::current_dir().expect("working directory")
}

fn command(args: &[&str]) -> AcpCommand {
	AcpCommand::parse("octomind", args, &here()).expect("a command this process serves itself")
}

/// What `open_peer` does for such a command, with the test's configuration in place
/// of the one on disk.
async fn open_hosted(command: AcpCommand, config: crate::config::Config) -> Result<(Peer, PeerWriter, PeerReader)> {
	let (agent, writer, reader) = Agent::start(command, move || Ok(config))
		.await?
		.expect("the agent is served in this process");
	let writer: PeerWriter = Box::pin(writer);
	let reader: PeerReader = Box::pin(reader);
	Ok((Peer::Hosted(agent), writer, reader))
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn a_hosted_agent_answers_the_task_and_frees_its_session() {
	let _env_lock = ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	let _env = EnvGuard::new(&["OLLAMA_API_URL"]);
	let url = spawn_stub(vec![final_response("HOSTED-E2E-DONE")]).await;
	std::env::set_var("OLLAMA_API_URL", &url);
	let scope = "hosted-e2e-run";
	let (_cancel_tx, cancel_rx) = watch::channel(false);

	// The stub's response costs 0.001, which the driver banks with no session
	// owner: keep it out of the process-wide bank another test may drain.
	let output = crate::session::external_spend::isolated(run_acp_peer(
		open_hosted(command(&["acp", "assistant", "--name", scope]), agent_config()),
		"hello",
		&here(),
		cancel_rx,
		None,
		false,
	))
	.await
	.expect("the hosted agent answers");

	assert!(output.contains("HOSTED-E2E-DONE"), "got: {output}");
	let scope = scope.to_string();
	assert!(
		crate::session::context::get_session_role(&scope).is_none(),
		"the session's state is freed with the agent"
	);
	let still_hosted = crate::session::context::with_session_id(scope, async { crate::acp::hosted::is_hosted() }).await;
	assert!(!still_hosted, "the session is no longer a hosted one");
}

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn a_hosted_role_that_cannot_start_says_why_over_acp() {
	let _data = SharedDataDir::new();
	let (_cancel_tx, cancel_rx) = watch::channel(false);

	// No manifest was pinned to this run id, so the role cannot be resolved.
	let error = run_acp_peer(
		open_hosted(
			command(&["acp", "assistant", "--name", "hosted-e2e-unpinned", "--bound-tap"]),
			agent_config(),
		),
		"task",
		&here(),
		cancel_rx,
		None,
		false,
	)
	.await
	.expect_err("a role that cannot start fails the run");

	let message = format!("{error:#}");
	assert!(message.contains("Agent 'assistant' cannot start"), "got: {message}");
}

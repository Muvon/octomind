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

#[tokio::test]
async fn session_new_waits_for_slow_dependencies_with_or_without_oauth() {
	async fn slow_session_new(upstream: Option<Arc<browser::Transport>>) {
		let mut relay = OAuthRelay::new(None);
		relay.upstream = upstream;
		let (mut peer, reader) = tokio::io::duplex(1024);
		let mut lines = BufReader::new(reader).lines();
		let mut writer: PeerWriter = Box::pin(tokio::io::sink());
		let delayed_peer = async {
			tokio::time::sleep(ACP_HANDSHAKE_TIMEOUT + Duration::from_secs(1)).await;
			peer.write_all(b"{\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"sessionId\":\"ready\"}}\n")
				.await
				.unwrap();
		};
		let (response, ()) = tokio::join!(relay.session_response(&mut lines, &mut writer), delayed_peer);
		assert_eq!(response.unwrap()["result"]["sessionId"], "ready");
	}

	let uri = url::Url::parse("https://octomind.run/oauth/callback").unwrap();
	tokio::join!(
		slow_session_new(None),
		slow_session_new(Some(browser::Transport::new("parent".into(), uri)))
	);
}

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

#[tokio::test(flavor = "multi_thread")]
#[serial]
async fn oauth_hosted_startup_passes_through_two_peer_connections() {
	let _env_lock = ENV_LOCK.lock().await;
	let _data = SharedDataDir::new();
	let _env = EnvGuard::new(&["OLLAMA_API_URL"]);
	let (url, calls) = crate::session::chat::test_support::spawn_recording_stub(vec![
		crate::session::chat::test_support::tool_call_response("echo", serde_json::json!({})),
		final_response("HOSTED-OAUTH-DONE"),
	])
	.await;
	std::env::set_var("OLLAMA_API_URL", &url);
	let name = format!("hosted-oauth-{}", uuid::Uuid::new_v4());
	let (url, _provider) = crate::mcp::client::client_coverage_tests::spawn_fake_http_server(&name, "browser").await;
	let _connection = crate::mcp::runtime::fake_mcp_server::ConnectedServerGuard(name.clone());
	let mut config = agent_config();
	config
		.mcp
		.servers
		.push(crate::config::McpServerConfig::http(&name, &url, 10, vec![]));
	let role = config.role_map.get_mut("assistant").unwrap();
	role.mcp.server_refs.push(name.clone());
	role.mcp.allowed_tools.push(format!("{name}:*"));

	let uri = browser::redirect_uri("https://octomind.run/oauth/callback").unwrap();
	let root = browser::Transport::new("root".into(), uri.clone());
	let middle = browser::Transport::new("middle".into(), uri);
	let (request_tx, mut requests) = tokio::sync::mpsc::unbounded_channel();
	root.set_owner(
		browser::Owner::Capable(Box::new(move |event| {
			let _ = request_tx.send(serde_json::to_value(event).unwrap());
		})),
		false,
	);
	let (child_tx, mut child_events) = tokio::sync::mpsc::unbounded_channel();
	middle.set_owner(
		browser::Owner::Capable(Box::new(move |event| {
			let _ = child_tx.send(
				json!({
					"jsonrpc":"2.0", "method":super::super::oauth::EVENT_METHOD, "params": event,
				})
				.to_string(),
			);
		})),
		false,
	);
	let middle_id = format!("middle-{}", uuid::Uuid::new_v4());
	browser::install(middle_id.clone(), middle.clone());
	let mut relay = OAuthRelay::new(Some("tap-run"));
	relay.upstream = Some(root.clone());

	// Simulate the outer peer's line transport. The inner peer is the real
	// hosted ACP server, including its session/new handler and HTTP bootstrap.
	let (mut outgoing, incoming) = tokio::io::duplex(8192);
	let bridge = async {
		use tokio::io::AsyncWriteExt;
		while let Some(line) = child_events.recv().await {
			outgoing.write_all(line.as_bytes()).await.unwrap();
			outgoing.write_all(b"\n").await.unwrap();
		}
	};
	let (reply_writer, reply_reader) = tokio::io::duplex(8192);
	let mut reply_writer: PeerWriter = Box::pin(reply_writer);
	let response = async {
		let request = requests.recv().await.unwrap();
		assert_eq!(request["type"], "oauth_request");
		assert_eq!(request["session_id"], "root");
		assert_eq!(request["server"], name);
		assert_eq!(request["via"], "tap-run");
		let url = url::Url::parse(request["url"].as_str().unwrap()).unwrap();
		let state = url
			.query_pairs()
			.find(|(key, _)| key == "state")
			.unwrap()
			.1
			.into_owned();
		let authorization: Value = reqwest::get(url)
			.await
			.unwrap()
			.error_for_status()
			.unwrap()
			.json()
			.await
			.unwrap();
		assert!(root.resolve(browser::Response {
			session_id: "root".into(),
			id: request["id"].as_str().unwrap().into(),
			state,
			code: Some(authorization["code"].as_str().unwrap().into()),
			error: None,
		}));
		let result = requests.recv().await.unwrap();
		assert_eq!(result["id"], request["id"]);
		assert_eq!(result["status"], "connected");
	};
	let outer_peer = async {
		let mut lines = BufReader::new(incoming).lines();
		let PeerInput::OAuth(response) = relay.next(&mut lines).await.unwrap() else {
			panic!("expected OAuth response")
		};
		relay.reply(&mut reply_writer, response).await.unwrap();
		let line = BufReader::new(reply_reader).lines().next_line().await.unwrap().unwrap();
		let frame: Value = serde_json::from_str(&line).unwrap();
		assert!(middle.resolve(serde_json::from_value(frame["params"].clone()).unwrap()));
		// next() keeps routing until an ordinary peer line arrives.
		let _ = relay.next(&mut lines).await;
	};
	let (_cancel_tx, cancel_rx) = watch::channel(false);
	let child = crate::session::context::with_session_id(middle_id.clone(), async {
		crate::session::external_spend::isolated(run_acp_peer(
			open_hosted(command(&["acp", "assistant", "--name", "hosted-oauth-origin"]), config),
			"call echo",
			&here(),
			cancel_rx,
			None,
			false,
		))
		.await
	});
	let outcome = tokio::time::timeout(std::time::Duration::from_secs(30), async {
		tokio::select! {
			_ = bridge => unreachable!("bridge has active senders"),
			_ = outer_peer => unreachable!("outer peer has active senders"),
			result = async { tokio::join!(child, response).0 } => result,
		}
	})
	.await;
	browser::clear_session(&middle_id);
	assert!(outcome
		.expect("OAuth must not block the ACP connection")
		.unwrap()
		.contains("HOSTED-OAUTH-DONE"));
	assert!(
		calls
			.lock()
			.unwrap()
			.iter()
			.any(|body| body.to_string().contains(r#"\"echo\": true"#)),
		"the child must return the MCP tool's result to its model"
	);
}

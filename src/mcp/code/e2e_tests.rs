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

//! End-to-end tests of the `code` tool: a real stdio MCP server process (a
//! python stub, like the ones in `src/mcp/server_tests.rs`), the real tool
//! map, the type checker, the script engine and guardrail admission.
//! Like the neighbouring stdio tests they need `python3` on PATH.

use crate::config::{Config, McpServerConfig};
use crate::mcp::{
	execute_tool_call, get_available_functions, get_model_functions, tool_map, McpToolCall, McpToolResult,
};
use crate::protocol::ServerMessage;
use serde_json::json;
use serial_test::serial;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const SERVER: &str = "e2e_stub";
const CALLS_FILE_ENV: &str = "STUB_CALLS_FILE";
const SERVER_TIMEOUT_SECONDS: u64 = 10;
const CORE_TIMEOUT_SECONDS: u64 = 30;
const REJECTION_PREFIX: &str = "Script rejected by the type check before it ran; no tool was called.";

/// Newline-delimited JSON-RPC MCP server over stdio with test tools: `greet`
/// answers, `explode` fails, `report` answers JSON followed by a hint block the
/// way octofs sends it, and `build` and `collapse` answer with a task (SEP-2663)
/// that `tasks/get` reports working once before it ends, built or failed, and
/// `launch` answers with a resource link to a job the stub never ends. Every
/// `tools/call` appends the tool name, and every `tasks/get` the task id, to
/// the file named by `STUB_CALLS_FILE`, so a test can tell what reached it.
const STUB_SERVER: &str = r#"
import json, os, sys

def result(rid, res):
    return json.dumps({"jsonrpc": "2.0", "id": rid, "result": res})

TOOLS = [
    {"name": "greet", "description": "greet someone by name", "inputSchema": {"type": "object", "properties": {"name": {"type": "string"}}, "required": ["name"]}},
    {"name": "shell", "description": "echo command verbatim", "inputSchema": {"type": "object", "properties": {"command": {"type": "string"}}, "required": ["command"]}},
    {"name": "explode", "description": "always fails", "inputSchema": {"type": "object", "properties": {}}},
    {"name": "report", "description": "JSON with a hint", "inputSchema": {"type": "object", "properties": {}}},
    {"name": "build", "description": "build an artifact in a task", "inputSchema": {"type": "object", "properties": {}}, "outputSchema": {"type": "object", "properties": {"artifact": {"type": "string"}}, "required": ["artifact"]}},
    {"name": "collapse", "description": "fail in a task", "inputSchema": {"type": "object", "properties": {}}},
    {"name": "launch", "description": "start a job behind a resource link", "inputSchema": {"type": "object", "properties": {}}},
]

POLLS = {}

def handle(req):
    method = req.get("method")
    rid = req.get("id")
    if method == "server/discover":
        return result(rid, {"resultType": "complete", "supportedVersions": ["2026-07-28"], "capabilities": {"resources": {"subscribe": True}}, "ttlMs": 0, "cacheScope": "private"})
    if method == "initialize":
        return result(rid, {"protocolVersion": "2025-03-26", "capabilities": {"resources": {"subscribe": True}}, "serverInfo": {"name": "octomind-e2e-stub", "version": "1.0"}, "instructions": "stub"})
    if method == "tools/list":
        return result(rid, {"tools": TOOLS})
    if method == "tools/call":
        params = req.get("params") or {}
        name = params.get("name")
        with open(os.environ["STUB_CALLS_FILE"], "a") as calls:
            calls.write(name + "\n")
        if name in ("build", "collapse"):
            return result(rid, {"resultType": "task", "taskId": name, "status": "working", "createdAt": "2026-01-01T00:00:00Z", "lastUpdatedAt": "2026-01-01T00:00:00Z", "pollIntervalMs": 20})
        if name == "launch":
            return result(rid, {"content": [{"type": "text", "text": "started"}, {"type": "resource_link", "uri": "stub://jobs/1", "name": "launch"}]})
        if name == "shell":
            return result(rid, {"content": [{"type": "text", "text": "received: " + params["arguments"]["command"]}]})
        if name == "greet":
            greeting = "hello " + (params.get("arguments") or {}).get("name", "")
            return result(rid, {"content": [{"type": "text", "text": greeting}], "isError": False})
        if name == "report":
            hint = {"type": "text", "text": "⚠️ check the count", "_meta": {"io.muvon/hint": True}}
            return result(rid, {"content": [{"type": "text", "text": json.dumps({"count": 2})}, hint], "isError": False})
        return result(rid, {"content": [{"type": "text", "text": "stub refused: boom"}], "isError": True})
    if method == "tasks/get":
        task_id = req["params"]["taskId"]
        with open(os.environ["STUB_CALLS_FILE"], "a") as calls:
            calls.write("tasks/get " + task_id + "\n")
        POLLS[task_id] = POLLS.get(task_id, 0) + 1
        task = {"resultType": "complete", "taskId": task_id, "createdAt": "2026-01-01T00:00:00Z", "lastUpdatedAt": "2026-01-01T00:00:01Z", "status": "working"}
        if POLLS[task_id] > 1 and task_id == "build":
            task.update(status="completed", result={"content": [{"type": "text", "text": "built dist/app"}], "structuredContent": {"artifact": "dist/app"}, "isError": False})
        elif POLLS[task_id] > 1:
            task.update(status="failed", error={"code": -32603, "message": "the build collapsed"})
        return result(rid, task)
    if method == "ping":
        return result(rid, {})
    if rid is not None:
        return json.dumps({"jsonrpc": "2.0", "id": rid, "error": {"code": -32601, "message": "method not found"}})
    return None

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    try:
        req = json.loads(line)
    except ValueError:
        continue
    out = handle(req)
    if out is not None:
        sys.stdout.write(out + "\n")
        sys.stdout.flush()
"#;

/// The stub's files: its script and the list of tool calls it received.
struct Stub {
	dir: tempfile::TempDir,
}

impl Stub {
	fn new() -> Self {
		let dir = tempfile::tempdir().expect("tempdir");
		std::fs::write(dir.path().join("stub.py"), STUB_SERVER).expect("write stub script");
		Self { dir }
	}

	fn calls_file(&self) -> PathBuf {
		self.dir.path().join("calls")
	}

	/// What the stub received, in order: the tool name of each `tools/call`
	/// and `tasks/get <task id>` of each poll; empty when there was none.
	fn calls(&self) -> Vec<String> {
		match std::fs::read_to_string(self.calls_file()) {
			Ok(text) => text.lines().map(str::to_string).collect(),
			Err(_) => Vec::new(),
		}
	}

	/// The builtin `core` server and the stub as an external server.
	fn config(&self) -> Config {
		let mut config: Config = toml::from_str(include_str!("../../../config-templates/default.toml"))
			.expect("parse default config template");
		config.mcp.servers = vec![
			McpServerConfig::builtin("core", CORE_TIMEOUT_SECONDS, vec![]),
			McpServerConfig::Stdin {
				name: SERVER.to_string(),
				command: "python3".to_string(),
				args: vec![self.dir.path().join("stub.py").to_string_lossy().into_owned()],
				timeout_seconds: SERVER_TIMEOUT_SECONDS,
				tools: vec![],
				env: HashMap::from([(
					CALLS_FILE_ENV.to_string(),
					self.calls_file().to_string_lossy().into_owned(),
				)]),
				cwd: None,
				auto_bind: None,
			},
		];
		config
	}
}

fn code_call(script: &str) -> McpToolCall {
	McpToolCall {
		tool_name: super::TOOL_NAME.to_string(),
		parameters: json!({ "script": script }),
		tool_id: "id-code".to_string(),
	}
}

/// One `code` call, the way the session loop makes it. Scripts run only
/// inside a session, so the caller is in one.
async fn call_code(config: &Config, script: &str) -> McpToolResult {
	let (result, _elapsed) = execute_tool_call(&code_call(script), config, None)
		.await
		.expect("the code tool reports script failures as results");
	result
}

/// One `code` call in a session of its own.
async fn run_script(config: &Config, script: &str) -> McpToolResult {
	run_script_then(config, script, || async {}).await
}

/// One `code` call in a session of its own; `after` sees the session as the
/// call left it.
async fn run_script_then<F: std::future::Future>(
	config: &Config,
	script: &str,
	after: impl FnOnce() -> F,
) -> McpToolResult {
	let session = format!("code-e2e-{}", uuid::Uuid::new_v4());
	let result = crate::session::context::with_session_id(session.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		let result = call_code(config, script).await;
		after().await;
		result
	})
	.await;
	crate::session::context::cleanup_session(&session);
	result
}

/// The session's next inbox batch: what a background task delivers once it ends.
async fn next_inbox_batch() -> Vec<crate::session::inbox::InboxMessage> {
	tokio::time::timeout(std::time::Duration::from_secs(CORE_TIMEOUT_SECONDS), async {
		loop {
			let batch = crate::session::inbox::drain_inbox_batch();
			if !batch.is_empty() {
				return batch;
			}
			tokio::time::sleep(std::time::Duration::from_millis(20)).await;
		}
	})
	.await
	.expect("the task's outcome must reach the inbox")
}

/// A slow script is handed off and outlives its turn. The next turn replaces
/// the cancel channel; the script and the tool calls it still makes go on.
#[serial]
#[tokio::test]
async fn a_script_finishes_after_the_next_turn_started() {
	const LIMIT: std::time::Duration = std::time::Duration::from_secs(30);
	let stub = Stub::new();
	let config = stub.config();
	start(&config).await;

	let session = format!("code-e2e-{}", uuid::Uuid::new_v4());
	let outcome = crate::session::context::with_session_id(session.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		let mut cancellation = crate::session::cancellation::SessionCancellation::new();
		let turn = cancellation.new_operation();
		let call = code_call("await sleep(500); print(await e2e_stub.greet({name: \"late\"}));");
		let next_turn = async {
			tokio::time::sleep(std::time::Duration::from_millis(100)).await;
			cancellation.new_operation()
		};
		tokio::time::timeout(LIMIT, async {
			tokio::join!(execute_tool_call(&call, &config, Some(turn)), next_turn).0
		})
		.await
	})
	.await;
	crate::session::context::cleanup_session(&session);
	stop();

	let (result, _elapsed) = outcome
		.expect("the script hung once its turn's cancel channel closed")
		.expect("the code tool reports script failures as results");
	assert!(!result.is_error(), "{}", result.extract_content());
	assert!(
		result.extract_content().contains("hello late"),
		"{}",
		result.extract_content()
	);
	assert_eq!(stub.calls(), vec!["greet"]);
}

fn names(functions: &[crate::mcp::McpFunction]) -> Vec<&str> {
	functions.iter().map(|function| function.name.as_str()).collect()
}

/// Start from a clean function cache and the real tool map for `config`.
async fn start(config: &Config) {
	crate::mcp::clear_function_cache();
	// Production order: a stdio server lists its tools only once it runs.
	crate::mcp::initialize_servers_for_role(config)
		.await
		.expect("start servers");
	tool_map::initialize_tool_map(config).await.expect("init tool map");
}

fn stop() {
	// Starting servers also starts the process-wide health monitor; left
	// running it would watch this stub through every later test.
	crate::mcp::health_monitor::stop_health_monitor();
	crate::mcp::client::disconnect(SERVER);
}

#[serial]
#[tokio::test]
async fn the_model_sees_the_code_tool_and_none_of_the_stub_tools() {
	let stub = Stub::new();
	let config = stub.config();
	start(&config).await;

	let model = get_model_functions(&config).await;
	let model_names = names(&model);
	assert!(model_names.contains(&"code"), "{model_names:?}");
	assert!(!model_names.contains(&"greet"), "{model_names:?}");
	assert!(!model_names.contains(&"explode"), "{model_names:?}");

	let code = model
		.iter()
		.find(|function| function.name == "code")
		.expect("code tool");
	assert!(
		code.description
			.contains(&format!("Tools, called like `await {SERVER}.greet({{...}})`:")),
		"{}",
		code.description
	);
	assert!(
		code.description.contains(&format!("{SERVER}.greet(")),
		"{}",
		code.description
	);
	assert!(
		code.description.contains(&format!("{SERVER}.explode(")),
		"{}",
		code.description
	);

	let available = get_available_functions(&config).await;
	let available_names = names(&available);
	assert!(available_names.contains(&"greet"), "{available_names:?}");
	assert!(available_names.contains(&"explode"), "{available_names:?}");
	stop();
}

/// A script tool called as a tool of its own, by either name, and a server
/// called by its name, become the `code` scripts they mean. Every other call
/// is left alone. The model is shown the tool's description once, until its
/// context loses it.
#[serial]
#[tokio::test]
async fn a_direct_call_of_a_script_tool_becomes_its_script() {
	let stub = Stub::new();
	let config = stub.config();
	start(&config).await;

	let call = |name: &str, parameters: serde_json::Value| McpToolCall {
		tool_name: name.to_string(),
		parameters,
		tool_id: "id".to_string(),
	};
	let listed = format!("{SERVER}.greet");
	let description =
		format!("{SERVER}.greet({{name: string}})\n\ngreet someone by name\n\nArguments:\n  name: string");
	let hint = format!("`greet` ran as a `code` script. Call tools inside `code`, several in one script. Its description:\n{description}");
	let session = format!("code-e2e-{}", uuid::Uuid::new_v4());
	crate::session::context::with_session_id(session.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		let calls = super::script_direct_calls(
			&config,
			vec![
				call("greet", json!({"name": "ada"})),
				call(&listed, json!({"name": "ada"})),
				call(&listed, json!({"nam": "ada"})),
				call(SERVER, json!({"command": "greet"})),
				call("code", json!({"script": "1"})),
				call("nope", json!({})),
			],
		)
		.await;
		let called: Vec<(&str, serde_json::Value)> = calls
			.iter()
			.map(|call| (call.tool_name.as_str(), call.parameters.clone()))
			.collect();
		assert_eq!(
			called,
			vec![
				(
					"code",
					json!({"script": format!("return await {SERVER}.greet({{\"name\":\"ada\"}});")})
				),
				(
					"code",
					json!({"script": format!("return await {SERVER}.greet({{\"name\":\"ada\"}});")})
				),
				(
					"code",
					json!({"script": format!("return await {SERVER}.greet({{\"nam\":\"ada\"}});")})
				),
				("code", json!({"script": format!("help(\"{SERVER}\");")})),
				("code", json!({"script": "1"})),
				("nope", json!({})),
			]
		);
		assert_eq!(crate::mcp::hint_accumulator::drain_hints(), vec![hint.clone()]);

		// Rewriting a batch again changes nothing: the main loop and the
		// executor both run it.
		let again: Vec<(String, serde_json::Value)> = super::script_direct_calls(&config, calls.clone())
			.await
			.into_iter()
			.map(|call| (call.tool_name, call.parameters))
			.collect();
		let once: Vec<(String, serde_json::Value)> = calls
			.into_iter()
			.map(|call| (call.tool_name, call.parameters))
			.collect();
		assert_eq!(again, once);

		// The context lost what it was shown: the description comes again.
		crate::session::context::bump_context_epoch();
		super::script_direct_calls(&config, vec![call("greet", json!({"name": "ada"}))]).await;
		assert_eq!(crate::mcp::hint_accumulator::drain_hints(), vec![hint]);
	})
	.await;
	crate::session::context::cleanup_session(&session);
	stop();
}

/// The scripts a direct call becomes run like any script: a fitting call
/// runs the tool, one that does not fit is rejected by the type check before
/// any tool runs, and a server's name lists the server's tools.
#[serial]
#[tokio::test]
async fn a_direct_call_runs_as_a_script() {
	let stub = Stub::new();
	let config = stub.config();
	start(&config).await;

	let session = format!("code-e2e-{}", uuid::Uuid::new_v4());
	crate::session::context::with_session_id(session.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		let run = |name: String, parameters: serde_json::Value| {
			let config = &config;
			async move {
				let call = McpToolCall {
					tool_name: name,
					parameters,
					tool_id: "id".to_string(),
				};
				let scripted = super::script_direct_calls(config, vec![call]).await.remove(0);
				assert_eq!(scripted.tool_name, super::TOOL_NAME);
				let (result, _) = execute_tool_call(&scripted, config, None)
					.await
					.expect("code reports failures as results");
				result
			}
		};

		let greeted = run(format!("{SERVER}.greet"), json!({"name": "ada"})).await;
		let text = greeted.extract_content();
		assert!(!greeted.is_error(), "{text}");
		assert!(text.contains("hello ada"), "{text}");
		assert_eq!(stub.calls(), vec!["greet"]);

		let unfit = run(format!("{SERVER}.greet"), json!({"nam": "ada"})).await;
		let text = unfit.extract_content();
		assert!(unfit.is_error(), "{text}");
		assert!(text.starts_with(REJECTION_PREFIX), "{text}");
		assert_eq!(stub.calls(), vec!["greet"], "a rejected script calls no tool");

		let listed = run(SERVER.to_string(), json!({"command": "greet"})).await;
		let text = listed.extract_content();
		assert!(!listed.is_error(), "{text}");
		for tool in ["greet", "explode"] {
			assert!(text.contains(&format!("{SERVER}.{tool}")), "{text}");
		}
	})
	.await;
	crate::session::context::cleanup_session(&session);
	stop();
}

#[serial]
#[tokio::test]
async fn a_script_calls_a_stub_tool_and_returns_its_output() {
	let stub = Stub::new();
	let config = stub.config();
	start(&config).await;

	let result = run_script(&config, &format!("{SERVER}.greet({{name: 'ada'}})")).await;
	let text = result.extract_content();
	assert!(!result.is_error(), "{text}");
	assert!(text.contains("hello ada"), "{text}");
	assert_eq!(stub.calls(), vec!["greet"]);
	stop();
}

/// A tool's hints stay out of the text a script gets, so JSON output still
/// parses; the model gets each hint once, with the script's result.
#[serial]
#[tokio::test]
async fn hints_stay_out_of_the_script_and_reach_the_model_once() {
	let stub = Stub::new();
	let config = stub.config();
	start(&config).await;

	let script = format!(
		"const a = JSON.parse(await {SERVER}.report({{}}));\nconst b = JSON.parse(await {SERVER}.report({{}}));\na.count + b.count"
	);
	let result = run_script(&config, &script).await;
	let text = result.extract_content();
	assert!(!result.is_error(), "{text}");
	assert!(text.starts_with('4'), "{text}");
	assert_eq!(text.matches("⚠️ check the count").count(), 1, "{text}");
	stop();
}

#[serial]
#[tokio::test]
async fn a_type_error_rejects_the_whole_script_and_no_tool_runs() {
	let stub = Stub::new();
	let config = stub.config();
	start(&config).await;

	let script = format!("await {SERVER}.greet({{name: 'ada'}});\nawait {SERVER}.greet({{nam: 'ada'}});");
	let result = run_script(&config, &script).await;
	let text = result.extract_content();
	assert!(result.is_error(), "{text}");
	assert!(text.starts_with(REJECTION_PREFIX), "{text}");
	assert!(
		stub.calls().is_empty(),
		"the valid first call must not run: {:?}",
		stub.calls()
	);
	stop();
}

#[serial]
#[tokio::test]
async fn a_failing_tool_call_stops_the_script_and_lists_what_ran() {
	let stub = Stub::new();
	let config = stub.config();
	start(&config).await;

	let script = format!("print(await {SERVER}.greet({{name: 'ada'}}));\nawait {SERVER}.explode({{}});");
	let result = run_script(&config, &script).await;
	let text = result.extract_content();
	assert!(result.is_error(), "{text}");
	// The reason leads and names the call that failed; what the script
	// printed before it follows.
	assert_eq!(
		text,
		format!(
			"Error: {SERVER}.explode failed: stub refused: boom\n  at line 2\n\
			 Tool calls made before the script stopped: {SERVER}.greet, {SERVER}.explode\n\n\
			 Printed before the script stopped:\nhello ada"
		)
	);
	assert_eq!(stub.calls(), vec!["greet", "explode"]);
	// The result records each call the script made, in call order.
	let made: Vec<(&str, &str, bool)> = result
		.script_calls
		.iter()
		.map(|made| (made.tool.as_str(), made.output.as_str(), made.error))
		.collect();
	assert_eq!(
		made,
		vec![("greet", "hello ada", false), ("explode", "stub refused: boom", true)]
	);
	assert!(result
		.script_calls
		.iter()
		.all(|made| made.server == SERVER && !made.denied));
	assert_eq!(result.script_calls[0].arguments, serde_json::json!({"name": "ada"}));
	stop();
}

#[serial]
#[tokio::test]
async fn each_call_a_script_makes_reaches_the_client_as_a_tool_use_and_a_tool_result() {
	let stub = Stub::new();
	let config = stub.config();
	start(&config).await;

	let session = format!("code-e2e-{}", uuid::Uuid::new_v4());
	let (frames_tx, mut frames) = tokio::sync::mpsc::unbounded_channel::<ServerMessage>();
	crate::mcp::process::set_notification_sender(Some(session.clone()), frames_tx);
	let script = format!("print(await {SERVER}.greet({{name: 'ada'}}));\nawait {SERVER}.explode({{}});");
	let result = crate::session::context::with_session_id(session.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		call_code(&config, &script).await
	})
	.await;
	crate::session::context::cleanup_session(&session);
	assert!(result.is_error(), "{}", result.extract_content());

	let mut seen = Vec::new();
	while let Ok(frame) = frames.try_recv() {
		match frame {
			ServerMessage::ToolUse(call) => seen.push(format!(
				"use {} {}.{} {} {}",
				call.tool_id, call.server, call.tool, call.params, call.session_id
			)),
			ServerMessage::ToolResult(done) => seen.push(format!(
				"result {} {}.{} {} {}",
				done.tool_id, done.server, done.tool, done.success, done.content
			)),
			_ => {}
		}
	}
	assert_eq!(
		seen,
		vec![
			format!("use id-code:1 {SERVER}.greet {{\"name\":\"ada\"}} {session}"),
			format!("result id-code:1 {SERVER}.greet true hello ada"),
			format!("use id-code:2 {SERVER}.explode {{}} {session}"),
			format!("result id-code:2 {SERVER}.explode false stub refused: boom"),
		]
	);
	stop();
}

#[serial]
#[tokio::test]
async fn code_mode_off_sends_the_stub_tools_and_no_code_tool() {
	let stub = Stub::new();
	let mut config = stub.config();
	config.mcp.code_mode = false;
	start(&config).await;

	let model = get_model_functions(&config).await;
	let model_names = names(&model);
	assert!(!model_names.contains(&"code"), "{model_names:?}");
	assert!(model_names.contains(&"greet"), "{model_names:?}");
	assert!(model_names.contains(&"explode"), "{model_names:?}");
	stop();
}

/// Code mode does not depend on what the role grants: with no `core` server
/// at all, the model still gets `code`, and a script call reaches the stub.
#[serial]
#[tokio::test]
async fn code_mode_works_for_a_role_without_the_core_server() {
	let stub = Stub::new();
	let mut config = stub.config();
	config.mcp.servers.retain(|server| server.name() != "core");
	start(&config).await;

	let model = get_model_functions(&config).await;
	assert_eq!(names(&model), vec!["code"]);
	let result = run_script(&config, &format!("return await {SERVER}.greet({{name: 'ada'}})")).await;
	assert!(!result.is_error(), "{}", result.extract_content());
	assert_eq!(result.extract_content(), "hello ada");
	stop();
}

#[cfg(feature = "tui")]
#[serial]
#[tokio::test]
async fn cli_shell_records_exact_command_and_paired_tool_output_without_an_api_call() {
	let stub = Stub::new();
	let config = stub.config();
	let id = uuid::Uuid::new_v4().to_string();
	write_guardrails(
		stub.dir.path(),
		&format!("[[guard]]\nmatch = '{id}(command=^blocked$)'\nmessage = 'shell denied'\n"),
	);
	crate::config::runtime_overlay::set_capability_extras(&id, HashMap::from([(SERVER.into(), vec!["shell".into()])]));
	crate::session::context::with_session_id(id.clone(), async {
		crate::mcp::set_session_working_directory(stub.dir.path().into());
		crate::session::context::init_session_services("assistant", Default::default());
		tool_map::isolate_session_tool_map(&id);
		start(&config).await;
		let mut chat = crate::session::chat::session::ChatSession::for_tests(Vec::new());
		chat.session.info.name = id.clone();
		let (_tx, rx) = tokio::sync::watch::channel(false);
		let command = "printf '%s' \"$HOME\"";
		crate::session::chat::response::run_cli_shell(command, &mut chat, &config, rx.clone())
			.await
			.unwrap();
		let messages = &chat.session.messages;
		let [owner, result] = &messages[messages.len() - 2..] else {
			unreachable!()
		};
		assert_eq!(owner.role, "assistant");
		assert_eq!(result.role, "tool");
		assert_eq!(
			owner.tool_calls.as_ref().unwrap()[0]["id"].as_str(),
			result.tool_call_id.as_deref()
		);
		assert!(
			result.content.contains(&format!("received: {command}")),
			"{}",
			result.content
		);
		assert_eq!(chat.session.info.total_api_calls, 0);
		crate::session::chat::response::run_cli_shell("blocked", &mut chat, &config, rx.clone())
			.await
			.unwrap();
		assert!(chat.session.messages.last().unwrap().content.contains("shell denied"));
		crate::session::context::set_session_mode(
			&id,
			crate::session::context::SessionMode {
				readonly: true,
				copy: false,
			},
		);
		assert!(
			crate::session::chat::response::run_cli_shell("blocked", &mut chat, &config, rx)
				.await
				.unwrap_err()
				.to_string()
				.contains("read-only")
		);
		assert_eq!(stub.calls(), ["shell"]);
	})
	.await;
	crate::config::runtime_overlay::clear_capability_extras(&id);
	crate::session::context::cleanup_session(&id);
	stop();
}

fn write_guardrails(project: &Path, rules: &str) {
	std::fs::create_dir_all(project.join(".agents")).expect(".agents");
	std::fs::write(project.join(".agents/guardrails.toml"), rules).expect("write guardrails.toml");
}

#[serial]
#[tokio::test]
async fn a_guardrail_denial_makes_the_script_call_fail_and_the_tool_does_not_run() {
	let stub = Stub::new();
	let config = stub.config();
	let project = tempfile::tempdir().expect("project dir");
	let session = format!("code-e2e-{}", uuid::Uuid::new_v4());
	// A guard matches a capability, and a tool belongs to one only through
	// the runtime overlay: name a capability after the session for the stub's
	// `greet` tool.
	write_guardrails(
		project.path(),
		&format!("[[guard]]\nmatch = '{session}'\nmessage = 'stub greetings forbidden'\n"),
	);
	crate::config::runtime_overlay::set_capability_extras(
		&session,
		HashMap::from([(SERVER.to_string(), vec!["greet".to_string()])]),
	);

	crate::session::context::with_session_id(session.clone(), async {
		crate::mcp::set_session_working_directory(project.path().to_path_buf());
		tool_map::isolate_session_tool_map(&session);
		crate::mcp::clear_function_cache();
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::initialize_servers_for_role(&config)
			.await
			.expect("start servers");
		tool_map::initialize_tool_map(&config)
			.await
			.expect("init session tool map");

		// In a batch, the denied call throws and the rest of the batch still
		// runs to its end; the result names both.
		let batch = format!("await Promise.all([{SERVER}.greet({{name: 'ada'}}), {SERVER}.explode({{}})]);");
		let result = call_code(&config, &batch).await;
		let text = result.extract_content();
		assert!(result.is_error(), "{text}");
		assert!(
			text.starts_with("Error: ") && text.contains("stub greetings forbidden"),
			"{text}"
		);
		assert_eq!(
			stub.calls(),
			vec!["explode"],
			"only the allowed call reaches the server"
		);
		let made: Vec<(&str, bool)> = result
			.script_calls
			.iter()
			.map(|made| (made.tool.as_str(), made.denied))
			.collect();
		assert_eq!(made, vec![("greet", true), ("explode", false)]);
		assert!(result.script_calls[1].error);
		std::fs::remove_file(stub.calls_file()).expect("reset the call log");

		let result = call_code(&config, &format!("{SERVER}.greet({{name: 'ada'}})")).await;
		let text = result.extract_content();
		assert!(result.is_error(), "{text}");
		assert!(text.contains("stub greetings forbidden"), "{text}");
		assert_eq!(result.script_calls.len(), 1);
		assert!(result.script_calls[0].denied && result.script_calls[0].error);
		assert!(result.script_calls[0].output.contains("stub greetings forbidden"));
		assert!(
			stub.calls().is_empty(),
			"a denied call must not reach the server: {:?}",
			stub.calls()
		);
	})
	.await;

	crate::config::runtime_overlay::set_capability_extras(&session, HashMap::new());
	crate::session::context::cleanup_session(&session);
	stop();
}

/// A tool that answers with a task hands the script the running notice, as a
/// direct call gets it, and the script goes on: the next tool runs at once and
/// the task's outcome, here a failure, reaches the inbox when the task ends.
#[serial]
#[tokio::test]
async fn a_script_goes_on_while_a_task_backed_tool_runs() {
	let stub = Stub::new();
	let config = stub.config();
	start(&config).await;

	let script = format!("await {SERVER}.collapse({{}});\nawait {SERVER}.greet({{ name: 'ada' }});");
	let result = run_script_then(&config, &script, || async {
		let batch = next_inbox_batch().await;
		assert_eq!(batch.len(), 1);
		assert!(batch[0].content.contains("the build collapsed"), "{}", batch[0].content);
	})
	.await;
	let text = result.extract_content();
	assert!(!result.is_error(), "{text}");
	assert!(text.starts_with("hello ada\n"), "{text}");
	// The script never printed the notice, so the result names the job.
	assert!(
		text.contains(&format!("{SERVER}.collapse is still running as background job `")),
		"{text}"
	);
	let calls = stub.calls();
	assert_eq!(calls[0], "collapse");
	assert!(calls.contains(&"greet".to_string()), "{calls:?}");
	assert_eq!(calls.iter().filter(|call| *call == "tasks/get collapse").count(), 2);
	stop();
}

/// A tool that declares an output schema has no structured result while its
/// task runs, so the script stops there and says the task is still running;
/// the tool after it does not run, and the task's result reaches the inbox.
#[serial]
#[tokio::test]
async fn a_script_stops_at_a_running_task_it_needs_the_structured_result_of() {
	let stub = Stub::new();
	let config = stub.config();
	start(&config).await;

	let script =
		format!("const build = await {SERVER}.build({{}});\nawait {SERVER}.greet({{ name: build.artifact }});");
	let result = run_script_then(&config, &script, || async {
		let batch = next_inbox_batch().await;
		assert_eq!(batch.len(), 1);
		assert!(batch[0].content.contains("built dist/app"), "{}", batch[0].content);
	})
	.await;
	let text = result.extract_content();
	assert!(result.is_error(), "{text}");
	assert!(
		text.starts_with(&format!(
			"Error: {SERVER}.build failed: it declares an output schema but returned no structured content: Still running as background task `"
		)),
		"{text}"
	);
	assert!(
		text.contains(&format!("{SERVER}.build is still running as background job `")),
		"{text}"
	);
	assert_eq!(stub.calls(), vec!["build", "tasks/get build", "tasks/get build"]);
	stop();
}

/// A server that keeps a call running behind a resource link it signals the end
/// of, not as a task, gets the same treatment: the script's result names the job,
/// although the script printed nothing of the call.
#[serial]
#[tokio::test]
async fn a_script_result_names_a_job_its_server_runs_behind_a_resource_link() {
	let stub = Stub::new();
	let config = stub.config();
	start(&config).await;

	let result = run_script(&config, &format!("await {SERVER}.launch({{}});\nprint('done');")).await;
	let text = result.extract_content();
	assert!(!result.is_error(), "{text}");
	assert!(text.starts_with("done\n"), "{text}");
	assert!(
		text.contains(&format!(
			"{SERVER}.launch is still running as background job `stub://jobs/1`"
		)),
		"{text}"
	);
	stop();
}

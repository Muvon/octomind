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

fn tap_call(action: &str) -> crate::mcp::McpToolCall {
	crate::mcp::McpToolCall {
		tool_name: "tap".to_string(),
		parameters: serde_json::json!({ "action": action }),
		tool_id: "id".to_string(),
	}
}

#[test]
fn test_is_tap_capability_call() {
	assert!(is_tap_capability_call(&tap_call("capability")));
	assert!(!is_tap_capability_call(&tap_call("run")));

	let other = crate::mcp::McpToolCall {
		tool_name: "shell".to_string(),
		parameters: serde_json::json!({ "action": "capability" }),
		tool_id: "id".to_string(),
	};
	assert!(!is_tap_capability_call(&other));
}

#[test]
fn test_error_messages() {
	let loop_msg = loop_error_message("shell", 3, "exit code 1");
	assert!(loop_msg.contains("LOOP DETECTED"));
	assert!(loop_msg.contains("'shell'"));
	assert!(loop_msg.contains("3 consecutive"));
	assert!(loop_msg.contains("exit code 1"));

	let attempt_msg = attempt_error_message(2, 3, "no such file");
	assert!(attempt_msg.contains("attempt 2/3"));
	assert!(attempt_msg.contains("no such file"));
}

#[tokio::test]
async fn test_scheduled_tap_identity_survives_output_truncation() {
	let mut config: Config = toml::from_str(include_str!("../../../../config-templates/default.toml")).unwrap();
	config.mcp_response_tokens_threshold = 10;
	for action in ["run", "workflow"] {
		let call = tap_call(action);
		let result = crate::mcp::McpToolResult::success(
			"tap".to_string(),
			call.tool_id.clone(),
			serde_json::json!({"id": "launched-tap", "message": "started ".repeat(500)}).to_string(),
		);
		let mut context = ToolExecutionContext::Scheduled {
			session_name: "scheduled-tap".to_string(),
			tap_run: None,
		};
		context.capture_tap_run(&call, &result);
		let capped = handle_large_tool_results(vec![result], &config, OutputMode::NonInteractive)
			.await
			.unwrap();
		assert!(serde_json::from_str::<serde_json::Value>(&capped[0].extract_content()).is_err());
		let ToolExecutionContext::Scheduled { tap_run, .. } = context else {
			unreachable!();
		};
		assert_eq!(tap_run.as_deref(), Some("launched-tap"));
	}
}

#[test]
fn test_scheduled_tap_tracking_ignores_errors_and_non_launch_actions() {
	let mut context = ToolExecutionContext::Scheduled {
		session_name: "scheduled-tap".to_string(),
		tap_run: None,
	};
	for action in ["list", "send", "stop", "discover", "capability"] {
		let result = crate::mcp::McpToolResult::success("tap".into(), "id".into(), r#"{"id":"not-launched"}"#.into());
		context.capture_tap_run(&tap_call(action), &result);
		assert!(matches!(
			&context,
			ToolExecutionContext::Scheduled { tap_run: None, .. }
		));
	}
	let error = crate::mcp::McpToolResult::error("tap".into(), "id".into(), r#"{"id":"not-launched"}"#.into());
	context.capture_tap_run(&tap_call("run"), &error);
	assert!(matches!(context, ToolExecutionContext::Scheduled { tap_run: None, .. }));
}

/// Truncation may replace the body but must never flip is_error(): errors must not enter the dedup cache.
#[tokio::test]
async fn test_truncation_preserves_error_flag() {
	let mut config: Config = toml::from_str(include_str!("../../../../config-templates/default.toml"))
		.expect("parse default config template");
	config.mcp_response_tokens_threshold = 10;

	let big = "line of output\n".repeat(500);
	let results = vec![
		crate::mcp::McpToolResult::success("shell".to_string(), "id1".to_string(), big.clone()),
		crate::mcp::McpToolResult::error("shell".to_string(), "id2".to_string(), big.clone()),
	];

	let processed = handle_large_tool_results(results, &config, OutputMode::NonInteractive)
		.await
		.expect("truncation never fails");

	assert_eq!(processed.len(), 2);
	// Both bodies were truncated below the original size
	assert!(processed[0].extract_content().len() < big.len());
	assert!(processed[1].extract_content().len() < big.len());
	// The error flag survives truncation
	assert!(!processed[0].is_error());
	assert!(processed[1].is_error());
}

/// Rich (non-plain-text) results pass through untouched — flattening them
/// would discard resource/image/structured-content semantics.
#[tokio::test]
async fn test_rich_results_bypass_truncation() {
	let mut config: Config = toml::from_str(include_str!("../../../../config-templates/default.toml"))
		.expect("parse default config template");
	config.mcp_response_tokens_threshold = 10;

	let big = "line of output\n".repeat(500);
	let rich = crate::mcp::McpToolResult::success_with_metadata(
		"tool".to_string(),
		"id".to_string(),
		big.clone(),
		serde_json::json!({"k": "v"}),
	);

	let processed = handle_large_tool_results(vec![rich], &config, OutputMode::NonInteractive)
		.await
		.expect("passthrough never fails");
	assert!(processed[0].extract_content().contains(&big[..100]));
}

fn template_config() -> Config {
	toml::from_str(include_str!("../../../../config-templates/default.toml")).expect("parse default config template")
}
#[test]
fn test_context_accessors_main_session_and_schedule() {
	let mut session = ChatSession::for_tests(Vec::new());
	let mut processor = ToolProcessor::new();
	let mut context = ToolExecutionContext::MainSession {
		chat_session: &mut session,
		tool_processor: &mut processor,
		tool_round_intent: "",
		round_stop: None,
	};

	assert_eq!(context.session_name(), "test");
	assert!(context.execution_context().is_none());
	assert!(context.error_tracker().is_some());

	let mut scheduled = ToolExecutionContext::Scheduled {
		session_name: "schedule-sess".to_string(),
		tap_run: None,
	};
	assert_eq!(scheduled.session_name(), "schedule-sess");
	assert_eq!(scheduled.execution_context().as_deref(), Some("schedule"));
	assert!(scheduled.error_tracker().is_none());
}

#[test]
fn test_increment_tool_calls_counts_main_session_only() {
	let mut session = ChatSession::for_tests(Vec::new());
	assert_eq!(session.session.info.tool_calls, 0);
	let mut processor = ToolProcessor::new();
	let mut context = ToolExecutionContext::MainSession {
		chat_session: &mut session,
		tool_processor: &mut processor,
		tool_round_intent: "",
		round_stop: None,
	};

	context.increment_tool_calls("view");
	context.increment_tool_calls("shell");
	if let ToolExecutionContext::MainSession { chat_session, .. } = &context {
		assert_eq!(chat_session.session.info.tool_calls, 2);
	} else {
		panic!("expected MainSession context");
	}

	// Scheduled context has no session — the call is a telemetry-only no-op
	let mut scheduled = ToolExecutionContext::Scheduled {
		session_name: "s".to_string(),
		tap_run: None,
	};
	scheduled.increment_tool_calls("view");
}

#[tokio::test]
async fn test_execute_tools_in_context_empty_batch_returns_empty() {
	let config = template_config();
	let mut context = ToolExecutionContext::Scheduled {
		session_name: "schedule-sess".to_string(),
		tap_run: None,
	};

	let (results, total_ms) = execute_tools_in_context(Vec::new(), &mut context, &config, None, OutputMode::Jsonl)
		.await
		.expect("empty batch");
	assert!(results.is_empty());
	assert_eq!(total_ms, 0);
}

#[tokio::test]
async fn test_execute_tools_in_context_unknown_tool_scheduled_error_result() {
	let config = template_config();
	let mut context = ToolExecutionContext::Scheduled {
		session_name: "schedule-sess".to_string(),
		tap_run: None,
	};

	let calls = vec![
		crate::mcp::McpToolCall {
			tool_name: "definitely_missing_tool_xyz".to_string(),
			parameters: serde_json::json!({"q": 1}),
			tool_id: "tid1".to_string(),
		},
		crate::mcp::McpToolCall {
			tool_name: "also_missing_tool_abc".to_string(),
			parameters: serde_json::json!({}),
			tool_id: "tid2".to_string(),
		},
	];

	let (results, _total_ms) = execute_tools_in_context(calls, &mut context, &config, None, OutputMode::Jsonl)
		.await
		.expect("unknown tools produce error results, not Err");

	// Parallel batch preserves order and identity
	assert_eq!(results.len(), 2);
	assert_eq!(results[0].tool_name, "definitely_missing_tool_xyz");
	assert_eq!(results[0].tool_id, "tid1");
	assert_eq!(results[1].tool_name, "also_missing_tool_abc");
	assert_eq!(results[1].tool_id, "tid2");
	for result in &results {
		assert!(result.is_error());
		assert!(result.extract_content().contains("not found"));
	}
}

#[tokio::test]
async fn test_execute_tools_in_context_error_tracker_attempts_and_loop() {
	let config = template_config();
	let mut session = ChatSession::for_tests(Vec::new());
	let mut processor = ToolProcessor::new();
	let mut context = ToolExecutionContext::MainSession {
		chat_session: &mut session,
		tool_processor: &mut processor,
		tool_round_intent: "",
		round_stop: None,
	};

	for attempt in 1..=3 {
		let call = crate::mcp::McpToolCall {
			tool_name: "missing_tool_abc".to_string(),
			parameters: serde_json::json!({"attempt": attempt}),
			tool_id: format!("id{attempt}"),
		};
		let (results, _) = execute_tools_in_context(vec![call], &mut context, &config, None, OutputMode::Jsonl)
			.await
			.expect("error results, not Err");
		assert_eq!(results.len(), 1);
		let content = results[0].extract_content();
		assert!(results[0].is_error(), "{content}");
		if attempt < 3 {
			assert!(content.contains(&format!("attempt {attempt}/3")), "{content}");
		} else {
			assert!(content.contains("LOOP DETECTED"), "{content}");
		}
	}
}

#[tokio::test]
async fn test_execute_tap_capability_inline_missing_prompt() {
	let config = template_config();
	let mut session = ChatSession::for_tests(Vec::new());
	let call = crate::mcp::McpToolCall {
		tool_name: "tap".to_string(),
		parameters: serde_json::json!({"action": "capability"}),
		tool_id: "t1".to_string(),
	};

	let (result, _elapsed_ms) = execute_tap_capability_inline(&call, &mut session, &config).await;
	assert!(result.is_error());
	assert!(result.extract_content().contains("Missing required parameter 'prompt'"));
}

#[tokio::test]
async fn test_handle_large_tool_results_short_content_untouched() {
	let config = template_config();
	let results = vec![
		crate::mcp::McpToolResult::success("t".to_string(), "i".to_string(), "small".to_string()),
		crate::mcp::McpToolResult::error("t2".to_string(), "i2".to_string(), "bad".to_string()),
	];

	let processed = handle_large_tool_results(results, &config, OutputMode::NonInteractive)
		.await
		.expect("truncation never fails");

	assert_eq!(processed[0].extract_content(), "small");
	assert!(!processed[0].is_error());
	assert_eq!(processed[1].extract_content(), "bad");
	assert!(processed[1].is_error());
}

#[cfg(unix)]
fn make_executable(path: &std::path::Path) {
	use std::os::unix::fs::PermissionsExt;
	std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).expect("chmod +x fixture");
}

/// Write an executable local-tool script under `<workdir>/.agents/tools/<name>`.
#[cfg(unix)]
fn write_local_tool(workdir: &std::path::Path, name: &str, body: &str) {
	let dir = workdir.join(".agents/tools");
	std::fs::create_dir_all(&dir).expect("create tools dir");
	let path = dir.join(name);
	std::fs::write(&path, body).expect("write tool script");
	make_executable(&path);
}

fn main_session_context<'a>(
	session: &'a mut ChatSession,
	processor: &'a mut ToolProcessor,
) -> ToolExecutionContext<'a> {
	ToolExecutionContext::MainSession {
		chat_session: session,
		tool_processor: processor,
		tool_round_intent: "",
		round_stop: None,
	}
}

/// `ChatSession::for_tests` reports session name "test", and spawned tool
/// tasks re-establish the session id from `context.session_name()` — so the
/// session-scoped workdir registry must be keyed "test" for local-tool
/// discovery to see the fixture directory.
const TEST_SESSION: &str = "test";

#[tokio::test]
async fn test_execute_tap_capability_inline_short_prompt_reports_no_match() {
	let config = template_config();
	let mut session = ChatSession::for_tests(Vec::new());
	// "x" is below the auto-activation signal floor, so both the skill and
	// capability scanners abstain deterministically — no model, no filesystem.
	let call = crate::mcp::McpToolCall {
		tool_name: "tap".to_string(),
		parameters: serde_json::json!({"action": "capability", "prompt": "x"}),
		tool_id: "t1".to_string(),
	};

	let (result, _elapsed_ms) = execute_tap_capability_inline(&call, &mut session, &config).await;
	assert!(!result.is_error(), "{}", result.extract_content());

	let content = result.extract_content();
	let parsed: serde_json::Value = serde_json::from_str(&content).expect("json payload");
	assert_eq!(parsed["activated_skills"], serde_json::json!([]));
	assert_eq!(parsed["activated_capabilities"], serde_json::json!([]));
	assert_eq!(parsed["message"], "No skill or capability matched the prompt.");
}

#[tokio::test]
async fn test_execute_tools_parallel_routes_single_tap_capability_inline() {
	let config = template_config();
	let mut session = ChatSession::for_tests(Vec::new());
	let mut processor = ToolProcessor::new();
	let (_tx, rx) = tokio::sync::watch::channel(false);

	let (results, _elapsed_ms, _) = execute_tools_parallel(
		vec![crate::mcp::McpToolCall {
			tool_name: "tap".to_string(),
			parameters: serde_json::json!({"action": "capability", "prompt": "x"}),
			tool_id: "t1".to_string(),
		}],
		"",
		&mut session,
		&config,
		&mut processor,
		rx,
		OutputMode::Jsonl,
	)
	.await
	.expect("inline tap capability execution");

	assert_eq!(results.len(), 1);
	assert!(!results[0].is_error(), "{}", results[0].extract_content());
	assert!(results[0].extract_content().contains("No skill or capability matched"));
	// The inline path counts the call itself
	assert_eq!(session.session.info.tool_calls, 1);
}

/// Pre-fired cancellation with a tool that cannot finish: `select!` has only
/// the cancel branch ready, so the empty-return branch is deterministic.
#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_execute_tools_in_context_cancelled_before_execution_returns_empty() {
	let tmp = tempfile::tempdir().expect("tempdir");
	write_local_tool(
		tmp.path(),
		"slowtool",
		"#!/bin/sh\n# @description Sleep for a long time.\nsleep 30\n",
	);

	let config = template_config();
	crate::session::context::with_session_id(TEST_SESSION.to_string(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::workdir::set_session_working_directory(tmp.path().to_path_buf());

		let mut session = ChatSession::for_tests(Vec::new());
		let mut processor = ToolProcessor::new();
		let mut context = main_session_context(&mut session, &mut processor);
		let (tx, rx) = tokio::sync::watch::channel(false);
		tx.send(true).expect("pre-fire cancellation");

		let (results, total_ms) = execute_tools_in_context(
			vec![crate::mcp::McpToolCall {
				tool_name: "slowtool".to_string(),
				parameters: serde_json::json!({}),
				tool_id: "t1".to_string(),
			}],
			&mut context,
			&config,
			Some(rx),
			OutputMode::NonInteractive,
		)
		.await
		.expect("cancellation is Ok(empty), not Err");

		assert!(results.is_empty());
		assert_eq!(total_ms, 0);

		crate::session::context::cleanup_session(&TEST_SESSION.to_string());
	})
	.await;
}

/// Two identical successful calls in one batch: the sequential post-loop
/// records the first `(tool, args, content)` triple and elides the second into
/// the dedup placeholder error. 600 chars is above MIN_DEDUP_CONTENT_LEN.
#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_execute_tools_in_context_local_tool_success_then_duplicate_placeholder() {
	let tmp = tempfile::tempdir().expect("tempdir");
	write_local_tool(
		tmp.path(),
		"dumpbig",
		&format!(
			"#!/bin/sh\n# @description Dump a fixed payload.\nprintf '%s' '{}'\n",
			"A".repeat(600)
		),
	);

	let config = template_config();
	crate::session::context::with_session_id(TEST_SESSION.to_string(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::workdir::set_session_working_directory(tmp.path().to_path_buf());

		let mut session = ChatSession::for_tests(Vec::new());
		let mut processor = ToolProcessor::new();
		let mut context = main_session_context(&mut session, &mut processor);
		let (_tx, rx) = tokio::sync::watch::channel(false);

		let call = |id: &str| crate::mcp::McpToolCall {
			tool_name: "dumpbig".to_string(),
			parameters: serde_json::json!({}),
			tool_id: id.to_string(),
		};
		let (results, _total_ms) = execute_tools_in_context(
			vec![call("d1"), call("d2")],
			&mut context,
			&config,
			Some(rx),
			OutputMode::NonInteractive,
		)
		.await
		.expect("local tool execution");

		assert_eq!(results.len(), 2);
		assert!(!results[0].is_error(), "{}", results[0].extract_content());
		assert!(results[0].extract_content().len() >= 500);
		assert!(results[1].is_error());
		assert!(
			results[1].extract_content().contains("duplicate tool call"),
			"{}",
			results[1].extract_content()
		);
		assert_eq!(session.session.info.tool_calls, 2);

		crate::session::context::cleanup_session(&TEST_SESSION.to_string());
	})
	.await;
}

/// Run a slow then a fast local tool in one batch with the supplied metadata,
/// and return the order their writes landed in.
#[cfg(unix)]
async fn slow_then_fast_order(prefix: &str, read_only: [Option<bool>; 2]) -> String {
	let tmp = tempfile::tempdir().expect("tempdir");
	let log = tmp.path().join("order.log");
	let slow = format!("{prefix}slow");
	let fast = format!("{prefix}fast");
	write_local_tool(
		tmp.path(),
		&slow,
		&format!(
			"#!/bin/sh\n# @description Slow write.\nsleep 0.3\necho slow >> '{}'\n",
			log.display()
		),
	);
	write_local_tool(
		tmp.path(),
		&fast,
		&format!(
			"#!/bin/sh\n# @description Fast write.\necho fast >> '{}'\n",
			log.display()
		),
	);
	crate::mcp::tool_shape::register_tool_read_only_hint(&slow, read_only[0]);
	crate::mcp::tool_shape::register_tool_read_only_hint(&fast, read_only[1]);

	let config = template_config();
	crate::session::context::with_session_id(TEST_SESSION.to_string(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::workdir::set_session_working_directory(tmp.path().to_path_buf());

		let mut session = ChatSession::for_tests(Vec::new());
		let mut processor = ToolProcessor::new();
		let mut context = main_session_context(&mut session, &mut processor);
		let (_tx, rx) = tokio::sync::watch::channel(false);

		let call = |name: &str, id: &str| crate::mcp::McpToolCall {
			tool_name: name.to_string(),
			parameters: serde_json::json!({}),
			tool_id: id.to_string(),
		};
		let (results, _total_ms) = execute_tools_in_context(
			vec![call(&slow, "w1"), call(&fast, "w2")],
			&mut context,
			&config,
			Some(rx),
			OutputMode::NonInteractive,
		)
		.await
		.expect("local tool execution");
		assert_eq!(results.len(), 2);

		crate::session::context::cleanup_session(&TEST_SESSION.to_string());
	})
	.await;
	std::fs::read_to_string(&log).expect("order log")
}

/// Concurrent writes would let the fast one land first; emitted order must win.
#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_execute_tools_in_context_runs_writes_in_emitted_order() {
	assert_eq!(
		slow_then_fast_order("orderwrite", [Some(false); 2]).await,
		"slow\nfast\n"
	);
}

/// A tool without annotations may write (the MCP default), so it is ordered too.
#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_execute_tools_in_context_orders_unannotated_tools() {
	assert_eq!(
		slow_then_fast_order("orderunannotated", [None; 2]).await,
		"slow\nfast\n"
	);
}

#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_read_waits_for_an_earlier_write() {
	assert_eq!(
		slow_then_fast_order("orderwritebeforead", [Some(false), Some(true)]).await,
		"slow\nfast\n"
	);
}

#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_write_waits_for_an_earlier_read() {
	assert_eq!(
		slow_then_fast_order("orderreadbeforewrite", [Some(true), Some(false)]).await,
		"slow\nfast\n"
	);
}

#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_removing_read_only_metadata_restores_ordering() {
	for name in ["orderremovedslow", "orderremovedfast"] {
		crate::mcp::tool_shape::register_tool_read_only_hint(name, Some(true));
	}
	assert_eq!(slow_then_fast_order("orderremoved", [None; 2]).await, "slow\nfast\n");
}

/// Declared read-only tools keep running in parallel.
#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_execute_tools_in_context_runs_reads_in_parallel() {
	const BATCH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
	let tmp = tempfile::tempdir().expect("tempdir");
	assert!(std::process::Command::new("mkfifo")
		.arg(tmp.path().join("release"))
		.status()
		.expect("create release pipe")
		.success());
	write_local_tool(
		tmp.path(),
		"orderreadslow",
		"#!/bin/sh\n# @description Wait for the other read.\nread -r release < release\nprintf 'slow\\n' >> order.log\n",
	);
	write_local_tool(
		tmp.path(),
		"orderreadfast",
		"#!/bin/sh\n# @description Release the other read.\nprintf 'fast\\n' >> order.log\nprintf 'release\\n' > release\n",
	);
	for name in ["orderreadslow", "orderreadfast"] {
		crate::mcp::tool_shape::register_tool_read_only_hint(name, Some(true));
	}

	let sid = "tool-exec-parallel-reads".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::workdir::set_session_working_directory(tmp.path().to_path_buf());
		let mut session = ChatSession::for_tests(Vec::new());
		session.session.info.name = sid.clone();
		let mut processor = ToolProcessor::new();
		let mut context = main_session_context(&mut session, &mut processor);
		let (_tx, rx) = tokio::sync::watch::channel(false);
		let calls = ["orderreadslow", "orderreadfast"]
			.into_iter()
			.map(|name| crate::mcp::McpToolCall {
				tool_name: name.to_string(),
				parameters: serde_json::json!({}),
				tool_id: name.to_string(),
			})
			.collect();
		// The first read cannot finish until the second runs; serial execution times out.
		let (results, _) = tokio::time::timeout(
			BATCH_TIMEOUT,
			execute_tools_in_context(
				calls,
				&mut context,
				&template_config(),
				Some(rx),
				OutputMode::NonInteractive,
			),
		)
		.await
		.expect("reads must overlap")
		.expect("local tool execution");
		assert_eq!(results.len(), 2);
		assert!(results.iter().all(|result| !result.is_error()));
		assert_eq!(
			std::fs::read_to_string(tmp.path().join("order.log")).expect("order log"),
			"fast\nslow\n"
		);
		crate::session::context::cleanup_session(&sid);
	})
	.await;
}

#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_read_groups_overlap_on_each_side_of_a_write() {
	let tmp = tempfile::tempdir().expect("tempdir");
	for group in ["before", "after"] {
		assert!(std::process::Command::new("mkfifo")
			.arg(tmp.path().join(group))
			.status()
			.expect("create release pipe")
			.success());
		for (suffix, command) in [
			(
				"slow",
				format!("read -r release < {group}\necho {group}-slow >> order.log"),
			),
			(
				"fast",
				format!("echo {group}-fast >> order.log\necho release > {group}"),
			),
		] {
			let name = format!("group{group}{suffix}");
			write_local_tool(
				tmp.path(),
				&name,
				&format!("#!/bin/sh\n# @description Test read group.\n{command}\n"),
			);
			crate::mcp::tool_shape::register_tool_read_only_hint(&name, Some(true));
		}
	}
	write_local_tool(
		tmp.path(),
		"groupwrite",
		"#!/bin/sh\n# @description Test state barrier.\necho write >> order.log\n",
	);
	crate::mcp::tool_shape::register_tool_read_only_hint("groupwrite", Some(false));
	let names = [
		"groupbeforeslow",
		"groupbeforefast",
		"groupwrite",
		"groupafterslow",
		"groupafterfast",
	];
	let sid = "tool-exec-read-groups".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::workdir::set_session_working_directory(tmp.path().to_path_buf());
		let mut session = ChatSession::for_tests(Vec::new());
		session.session.info.name = sid.clone();
		let mut processor = ToolProcessor::new();
		let mut context = main_session_context(&mut session, &mut processor);
		let calls = names
			.iter()
			.map(|name| crate::mcp::McpToolCall {
				tool_name: (*name).to_string(),
				parameters: serde_json::json!({}),
				tool_id: (*name).to_string(),
			})
			.collect();
		let (results, _) = tokio::time::timeout(
			std::time::Duration::from_secs(10),
			execute_tools_in_context(
				calls,
				&mut context,
				&template_config(),
				None,
				OutputMode::NonInteractive,
			),
		)
		.await
		.expect("both read groups must overlap")
		.expect("tool execution");
		assert!(results.iter().all(|result| !result.is_error()));
		assert_eq!(
			results.iter().map(|result| result.tool_id.as_str()).collect::<Vec<_>>(),
			names
		);
		assert_eq!(
			std::fs::read_to_string(tmp.path().join("order.log")).expect("order log"),
			"before-fast\nbefore-slow\nwrite\nafter-fast\nafter-slow\n"
		);
		crate::session::context::cleanup_session(&sid);
	})
	.await;
}

#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_cancellation_does_not_start_later_calls() {
	let tmp = tempfile::tempdir().expect("tempdir");
	assert!(std::process::Command::new("mkfifo")
		.arg(tmp.path().join("release"))
		.status()
		.expect("create release pipe")
		.success());
	write_local_tool(
		tmp.path(),
		"cancelbarrier",
		"#!/bin/sh\n# @description Wait until cancelled.\ntouch started\nread -r release < release\n",
	);
	for (name, read_only) in [("cancelread", true), ("cancelwrite", false)] {
		write_local_tool(
			tmp.path(),
			name,
			&format!("#!/bin/sh\n# @description Must remain queued.\ntouch {name}\n"),
		);
		crate::mcp::tool_shape::register_tool_read_only_hint(name, Some(read_only));
	}
	let sid = "tool-exec-cancel-sequence".to_string();
	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::workdir::set_session_working_directory(tmp.path().to_path_buf());
		let mut session = ChatSession::for_tests(Vec::new());
		session.session.info.name = sid.clone();
		let mut processor = ToolProcessor::new();
		let mut context = main_session_context(&mut session, &mut processor);
		let calls = ["cancelbarrier", "cancelread", "cancelwrite"]
			.into_iter()
			.map(|name| crate::mcp::McpToolCall {
				tool_name: name.to_string(),
				parameters: serde_json::json!({}),
				tool_id: name.to_string(),
			})
			.collect();
		let (tx, rx) = tokio::sync::watch::channel(false);
		let config = template_config();
		let execute = execute_tools_in_context(calls, &mut context, &config, Some(rx), OutputMode::NonInteractive);
		let cancel = async {
			while !tmp.path().join("started").exists() {
				tokio::time::sleep(std::time::Duration::from_millis(5)).await;
			}
			tx.send(true).expect("cancel running batch");
		};
		let (result, ()) = tokio::time::timeout(std::time::Duration::from_secs(10), async {
			tokio::join!(execute, cancel)
		})
		.await
		.expect("cancellation must not wait for the blocked tool");
		let (results, elapsed) = result.expect("cancellation returns normally");
		assert!(results.is_empty());
		assert_eq!(elapsed, 0);
		// Let queued tasks observe the cancellation after the active call releases them.
		tokio::time::sleep(std::time::Duration::from_millis(50)).await;
		assert!(!tmp.path().join("cancelread").exists());
		assert!(!tmp.path().join("cancelwrite").exists());
		crate::session::context::cleanup_session(&sid);
	})
	.await;
}

#[tokio::test]
async fn image_results_bypass_text_only_rebuilding_and_deduplication() {
	let mut config = template_config();
	config.mcp_response_tokens_threshold = 32;
	let results: Vec<_> = ["aW1hZ2Ux", "aW1hZ2Uy"]
		.into_iter()
		.enumerate()
		.map(|(index, data)| crate::mcp::McpToolResult {
			tool_name: "screenshot".into(),
			tool_id: format!("call-{index}"),
			script_calls: Vec::new(),
			async_call: None,
			result: serde_json::from_value(serde_json::json!({"content": [
				{"type": "text", "text": "identical caption\n".repeat(500)},
				{"type": "image", "data": data, "mimeType": "image/png"}
			]}))
			.unwrap(),
		})
		.collect();
	for result in &results {
		// The dedup and condenser rails both require a plain-text result.
		assert!(!crate::mcp::tool_shape::is_plain_text_result(result));
	}
	let original = serde_json::to_value(&results).unwrap();
	let processed = handle_large_tool_results(results, &config, OutputMode::NonInteractive)
		.await
		.unwrap();
	assert_eq!(serde_json::to_value(processed).unwrap(), original);
}

/// A background job's result, delivered from its MCP notification, reaches the
/// transcript under the same hard cap as an on-time tool result, tags intact.
/// A status snapshot and every other inbox message pass through untouched.
#[tokio::test]
async fn background_job_results_get_the_tool_result_hard_cap() {
	use crate::session::background_jobs::{delivery_message, split_delivery};
	use crate::session::inbox::{InboxMessage, InboxSource};

	let mut config = template_config();
	config.mcp_response_tokens_threshold = 50;
	let session = ChatSession::for_tests(Vec::new());
	let big = "line of output\n".repeat(500);
	let open_tag = "<background_job resource=\"octofs://jobs/1\">";
	let delivery = delivery_message(open_tag, &big);
	let mut batch = vec![
		InboxMessage {
			source: InboxSource::BackgroundJob {
				id: "octofs://jobs/1".to_string(),
			},
			content: delivery.clone(),
		},
		// Same text, but a status snapshot: the source type alone keeps it out.
		InboxMessage {
			source: InboxSource::BackgroundJobStatus {
				id: "octofs://jobs/1".to_string(),
			},
			content: delivery.clone(),
		},
		InboxMessage {
			source: InboxSource::Inject,
			content: big.clone(),
		},
	];
	shape_background_deliveries(&mut batch, &session, &config)
		.await
		.expect("shaping never fails");

	let (shaped_tag, output) = split_delivery(&batch[0].content).expect("the delivery keeps its tags");
	assert_eq!(shaped_tag, open_tag);
	assert!(output.len() < big.len());
	assert!(output.contains(crate::utils::truncation::TRUNCATION_NOTICE_TAG));
	assert_eq!(batch[1].content, delivery, "a status snapshot is not the job's result");
	assert_eq!(batch[2].content, big, "only background job results are shaped");
}

// The plugin path of the tool round ----------------------------------------

use crate::plugins::test_support::{connect_stub, stub_config, StubPlugin};
use serde_json::json;

const ROUND_INTENT: &str = "check the greeting";

fn plugin_call(tool: &str, id: &str, parameters: serde_json::Value) -> crate::mcp::McpToolCall {
	crate::mcp::McpToolCall {
		tool_name: tool.to_string(),
		parameters,
		tool_id: id.to_string(),
	}
}

fn greeting(id: &str) -> (crate::mcp::McpToolCall, crate::mcp::McpToolResult) {
	(
		plugin_call("greet", id, json!({})),
		crate::mcp::McpToolResult::success("greet".into(), id.into(), "hello".into()),
	)
}

/// A session wired to a stub plugin, with a work directory of its own.
struct PluginRig {
	id: String,
	dir: tempfile::TempDir,
	config: Config,
	stub: StubPlugin,
	_data: crate::directories::test_support::SharedDataDir,
}

impl PluginRig {
	/// The stub is configured and, when `connected`, switched on for the session.
	async fn new(label: &str, stub: StubPlugin, connected: bool) -> Self {
		let data = crate::directories::test_support::SharedDataDir::new();
		let id = format!("tool-round-{label}");
		let dir = tempfile::tempdir().expect("tempdir");
		let mut config = template_config();
		config.plugins.push(stub_config(&stub));
		crate::session::context::set_session_workdir(&id, dir.path().to_path_buf());
		if connected {
			connect_stub(&id, "assistant", dir.path(), &stub).await;
		}
		Self {
			id,
			dir,
			config,
			stub,
			_data: data,
		}
	}

	fn session(&self) -> ChatSession {
		let mut session = ChatSession::for_tests(Vec::new());
		session.session.info.name = self.id.clone();
		session
	}

	/// What the main session does with the results of a round, from the hard
	/// cap on: the plugin path.
	async fn finish_round(
		&self,
		session: &mut ChatSession,
		config: &Config,
		calls: &[crate::mcp::McpToolCall],
		results: Vec<crate::mcp::McpToolResult>,
	) -> (Vec<crate::mcp::McpToolResult>, Option<RoundStop>) {
		let denied = vec![false; calls.len()];
		self.finish_round_with(session, config, calls, &denied, results, None)
			.await
	}

	/// `finish_round` for calls that may be denied and a tree fingerprint taken before the round.
	async fn finish_round_with(
		&self,
		session: &mut ChatSession,
		config: &Config,
		calls: &[crate::mcp::McpToolCall],
		denied: &[bool],
		results: Vec<crate::mcp::McpToolResult>,
		tree_before: Option<u64>,
	) -> (Vec<crate::mcp::McpToolResult>, Option<RoundStop>) {
		let round = RoundCalls {
			calls,
			denied,
			own_answers: &HashMap::new(),
		};
		self.finish(session, config, &round, results, tree_before).await
	}

	/// `finish_round` for tools whose own answers differ from the results shown.
	async fn finish_round_own(
		&self,
		session: &mut ChatSession,
		calls: &[crate::mcp::McpToolCall],
		results: Vec<crate::mcp::McpToolResult>,
		own_answers: &HashMap<String, OwnAnswer>,
	) -> (Vec<crate::mcp::McpToolResult>, Option<RoundStop>) {
		let denied = vec![false; calls.len()];
		let round = RoundCalls {
			calls,
			denied: &denied,
			own_answers,
		};
		self.finish(session, &self.config, &round, results, None).await
	}

	async fn finish(
		&self,
		session: &mut ChatSession,
		config: &Config,
		round: &RoundCalls<'_>,
		mut results: Vec<crate::mcp::McpToolResult>,
		tree_before: Option<u64>,
	) -> (Vec<crate::mcp::McpToolResult>, Option<RoundStop>) {
		let dir = self.dir.path().to_path_buf();
		crate::session::context::with_session_id(self.id.clone(), async {
			crate::mcp::workdir::set_session_working_directory(dir);
			let stop = plugin_round(session, config, round, &mut results, ROUND_INTENT, tree_before).await;
			(results, stop)
		})
		.await
	}
}

impl Drop for PluginRig {
	fn drop(&mut self) {
		crate::plugins::end_session(&self.id);
		crate::session::context::cleanup_session(&self.id);
	}
}

#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn a_plugin_denial_is_the_call_result_and_the_tool_does_not_run() {
	let stub = StubPlugin::new(&[event::TOOL_BEFORE])
		.answer(json!({"deny": [{"call_id": "w1", "reason": "[plugin] not now"}]}));
	let rig = PluginRig::new("deny", stub, true).await;
	let marker = rig.dir.path().join("marker");
	write_local_tool(
		rig.dir.path(),
		"touch_file",
		&format!(
			"#!/bin/sh\n# @description Create a marker.\ntouch '{}'\n",
			marker.display()
		),
	);
	let mut session = rig.session();
	let mut processor = ToolProcessor::new();
	let (_tx, rx) = tokio::sync::watch::channel(false);
	let dir = rig.dir.path().to_path_buf();

	let (results, _, stop) = crate::session::context::with_session_id(rig.id.clone(), async {
		crate::mcp::workdir::set_session_working_directory(dir);
		crate::session::context::init_session_services("assistant", Default::default());
		execute_tools_parallel(
			vec![plugin_call("touch_file", "w1", json!({}))],
			ROUND_INTENT,
			&mut session,
			&rig.config,
			&mut processor,
			rx,
			OutputMode::NonInteractive,
		)
		.await
		.expect("the round runs")
	})
	.await;

	assert!(stop.is_none());
	assert!(results[0].is_error());
	// Used as the plugin wrote it: no `[guardrail]` prefix of octomind's.
	assert_eq!(results[0].extract_content(), "[plugin] not now");
	assert!(!marker.exists(), "a denied tool must not run");
	let sent = &rig.stub.sent(event::TOOL_BEFORE)[0];
	assert_eq!(sent["calls"][0]["id"], "w1");
	assert_eq!(sent["calls"][0]["tool"], "touch_file");
}

#[tokio::test]
async fn a_lift_of_a_rule_the_plugin_registered_goes_to_the_admission() {
	let rules = "[[guard]]\nid = \"no-write\"\nmode = \"apply\"\nmatch = \"write\"\nmessage = \"no\"\n";
	let stub = StubPlugin::new(&[event::REQUEST_BEFORE, event::TOOL_BEFORE]).respond(move |method, _| {
		Ok(if method == event::REQUEST_BEFORE {
			json!({"register": {"rules": rules}})
		} else {
			// One rule is the plugin's own, the other is not.
			json!({"lift": [{"call_id": "c1", "rules": ["no-write", "foreign"]}]})
		})
	});
	let rig = PluginRig::new("lift", stub, true).await;
	let dir = rig.dir.path().to_path_buf();
	let ctx = crate::plugins::EventContext {
		session_id: &rig.id,
		parent_session_id: None,
		role: "assistant",
		model: None,
		workdir: &dir,
		project: "proj",
		messages: &[],
		detached: false,
		status: None,
		plan: None,
		tools: None,
		active_skills: Vec::new(),
	};
	let request = crate::plugins::protocol::RequestBefore {
		phase: crate::plugins::protocol::RequestPhase::TurnStart,
		turn: crate::plugins::protocol::TurnKind::User,
		free_context_tokens: None,
		pending_async: false,
	};
	crate::plugins::request_before(&ctx, request).await;

	let calls = [plugin_call("guarded", "c1", json!({}))];
	let verdict = plugin_tool_verdict(
		&rig.id,
		&rig.config,
		&calls,
		&[None],
		&[Vec::new()],
		CallOrigin::Model(None),
	)
	.await;

	assert_eq!(verdict.lifts, vec![(0, vec!["no-write".to_string()])]);
	assert!(verdict.denials.is_empty());
}

/// A call a script makes is judged as a call of that script: the plugin is told
/// whose it is and shown the conversation the round started with, its deny
/// holds, and its notes wait for the round to end.
#[tokio::test]
async fn a_script_call_is_judged_with_the_round_snapshot_and_its_notes_wait() {
	let stub = StubPlugin::new(&[event::TOOL_BEFORE])
		.answer(json!({"deny": [{"call_id": "code-1:1", "reason": "not from scripts"}], "note": ["look again"]}));
	let rig = PluginRig::new("script-call", stub, true).await;
	let snapshot = std::sync::Arc::new(payload::RoundSnapshot {
		parts: ContextParts {
			session_id: rig.id.clone(),
			parent_session_id: None,
			role: "assistant".into(),
			model: None,
			workdir: rig.dir.path().to_path_buf(),
			project: "proj".into(),
			status: None,
			plan: None,
			active_skills: Vec::new(),
		},
		messages: vec![crate::session::Message {
			role: "user".into(),
			content: "fix the build".into(),
			..Default::default()
		}],
	});

	let calls = [plugin_call("greet", "code-1:1", json!({}))];
	let verdict = plugin_tool_verdict(
		&rig.id,
		&rig.config,
		&calls,
		&[None],
		&[Vec::new()],
		CallOrigin::Script {
			code_call_id: "code-1",
			snapshot: Some(snapshot),
		},
	)
	.await;

	assert_eq!(verdict.denials, vec![(0, "not from scripts".to_string())]);
	let sent = rig.stub.sent(event::TOOL_BEFORE);
	assert_eq!(sent[0]["calls"][0]["script_call_id"], "code-1");
	assert!(sent[0].to_string().contains("fix the build"), "{}", sent[0]);
	let deferred = crate::plugins::take_deferred_effects(&rig.id);
	assert_eq!(deferred.len(), 1);
	assert_eq!(deferred[0].notes, vec!["look again".to_string()]);
}

#[tokio::test]
#[serial_test::serial]
async fn a_replacement_reaches_the_results_with_and_without_the_saved_original() {
	let stub = StubPlugin::new(&[event::TOOL_AFTER]).queue([
		json!({"replace": [{"call_id": "g1", "text": "short"}]}),
		json!({"replace": [{"call_id": "g2", "text": "was {original_path}", "keep_original": true}]}),
	]);
	let rig = PluginRig::new("replace", stub, true).await;
	let mut session = rig.session();

	let (call, result) = greeting("g1");
	let (results, stop) = rig.finish_round(&mut session, &rig.config, &[call], vec![result]).await;
	assert!(stop.is_none());
	assert_eq!(results[0].extract_content(), "short");
	assert!(!results[0].is_error());

	let (call, result) = greeting("g2");
	let (results, _) = rig.finish_round(&mut session, &rig.config, &[call], vec![result]).await;
	let text = results[0].extract_content();
	let path = text.strip_prefix("was ").expect("the path is substituted");
	assert_eq!(std::fs::read_to_string(path).expect("the original was saved"), "hello");

	let sent = rig.stub.sent(event::TOOL_AFTER);
	assert_eq!(sent[0]["intent"], ROUND_INTENT);
	assert_eq!(sent[0]["calls"][0]["id"], "g1");
	assert_eq!(sent[0]["calls"][0]["result"], "hello");
	assert_eq!(sent[0]["calls"][0]["replaceable"], true);
	assert!(sent[0]["tree"].is_object());
}

#[test]
fn a_replacement_keeps_the_error_flag_and_leaves_rich_results_alone() {
	let replace = |text: &str| crate::plugins::protocol::Replace {
		call_id: "c1".into(),
		text: text.into(),
		keep_original: false,
	};
	let mut failed = crate::mcp::McpToolResult::error("shell".into(), "c1".into(), "long failure".into());
	apply_replace(&mut failed, replace("summary"));
	assert!(failed.is_error());
	assert_eq!(failed.extract_content(), "summary");

	let mut rich =
		crate::mcp::McpToolResult::success_with_metadata("tool".into(), "c1".into(), "body".into(), json!({"k": "v"}));
	apply_replace(&mut rich, replace("summary"));
	// The text form of a rich result carries its metadata; it must stay as it was.
	assert!(rich.extract_content().starts_with("body"));
	assert!(!rich.extract_content().contains("summary"));
	assert!(rich.result.structured_content.is_some());
}

#[tokio::test]
#[serial_test::serial]
async fn ten_identical_rounds_end_the_turn_and_the_tenth_event_says_so() {
	let rig = PluginRig::new("loop", StubPlugin::new(&[event::TOOL_AFTER]), true).await;
	let mut session = rig.session();

	for round in 1..=10 {
		let (call, result) = greeting(&format!("r{round}"));
		let (results, stop) = rig.finish_round(&mut session, &rig.config, &[call], vec![result]).await;
		assert_eq!(results[0].extract_content(), "hello");
		if round < 10 {
			assert!(stop.is_none(), "round {round}");
		} else {
			assert!(matches!(stop, Some(RoundStop::RepeatedRounds(10))));
		}
	}

	let sent = rig.stub.sent(event::TOOL_AFTER);
	assert_eq!(sent.len(), 10);
	assert!(sent[8].get("stopping").is_none());
	assert_eq!(sent[9]["stopping"], "loop");
}

#[tokio::test]
#[serial_test::serial]
async fn the_hard_stop_counts_even_when_the_plugin_never_started() {
	let rig = PluginRig::new("unstarted", StubPlugin::new(&[event::TOOL_AFTER]), false).await;
	let mut session = rig.session();

	let mut last = None;
	for round in 1..=10 {
		let (call, result) = greeting(&format!("u{round}"));
		last = rig
			.finish_round(&mut session, &rig.config, &[call], vec![result])
			.await
			.1;
	}

	assert!(matches!(last, Some(RoundStop::RepeatedRounds(10))));
	assert!(rig.stub.received().is_empty());
}

#[tokio::test]
#[serial_test::serial]
async fn a_plugin_stop_ends_the_turn_with_its_notice() {
	let stub = StubPlugin::new(&[event::TOOL_AFTER]).answer(json!({"stop": "enough for today"}));
	let rig = PluginRig::new("stop", stub, true).await;
	let mut session = rig.session();

	let (call, result) = greeting("s1");
	let (_, stop) = rig.finish_round(&mut session, &rig.config, &[call], vec![result]).await;

	assert!(matches!(stop, Some(RoundStop::Plugin(notice)) if notice == "enough for today"));
}

#[tokio::test]
#[serial_test::serial]
async fn successful_mutations_are_recorded_as_absolute_paths() {
	crate::mcp::tool_shape::register_tool_read_only_hint("edit_note", Some(false));
	let rig = PluginRig::new("mutated", StubPlugin::new(&[]), true).await;
	let mut session = rig.session();
	let edit = |id: &str, path: &str| {
		(
			plugin_call("edit_note", id, json!({"path": path})),
			crate::mcp::McpToolResult::success("edit_note".into(), id.into(), "ok".into()),
		)
	};
	let (kept, kept_result) = edit("e1", "notes.md");
	let (failed, _) = edit("e2", "broken.md");
	let failed_result = crate::mcp::McpToolResult::error("edit_note".into(), "e2".into(), "no such file".into());

	rig.finish_round(
		&mut session,
		&rig.config,
		&[kept, failed],
		vec![kept_result, failed_result],
	)
	.await;

	let paths: Vec<_> = session.turn_mutated_paths.iter().collect();
	assert_eq!(paths.len(), 1, "{paths:?}");
	assert!(std::path::Path::new(paths[0]).is_absolute());
	assert!(paths[0].ends_with("notes.md"));
}

#[tokio::test]
#[serial_test::serial]
async fn without_a_plugin_nothing_is_sent_and_repeated_rounds_still_end_the_turn() {
	let rig = PluginRig::new("none", StubPlugin::new(&[event::TOOL_AFTER]), false).await;
	let mut session = rig.session();
	let without_plugins = template_config();
	assert!(!without_plugins.has_plugins());

	for round in 1..=10 {
		let (call, result) = greeting(&format!("n{round}"));
		let (results, stop) = rig
			.finish_round(&mut session, &without_plugins, &[call], vec![result])
			.await;
		assert_eq!(results[0].extract_content(), "hello");
		if round < 10 {
			assert!(stop.is_none(), "round {round}");
		} else {
			assert!(matches!(stop, Some(RoundStop::RepeatedRounds(10))));
		}
	}
	assert!(rig.stub.sent(event::TOOL_AFTER).is_empty());
	assert!(session.turn_mutated_paths.is_empty());
}

#[tokio::test]
#[serial_test::serial]
async fn background_output_is_replaced_by_a_plugin() {
	use crate::session::background_jobs::{delivery_message, split_delivery};
	use crate::session::inbox::{InboxMessage, InboxSource};

	let stub = StubPlugin::new(&[event::TOOL_AFTER])
		.answer(json!({"replace": [{"call_id": "octofs://jobs/1", "text": "cleaned"}]}));
	let rig = PluginRig::new("background", stub, true).await;
	let session = rig.session();
	let open_tag = "<background_job resource=\"octofs://jobs/1\">";
	let mut batch = vec![InboxMessage {
		source: InboxSource::BackgroundJob {
			id: "octofs://jobs/1".to_string(),
		},
		content: delivery_message(open_tag, "a long build log"),
	}];
	shape_background_deliveries(&mut batch, &session, &rig.config)
		.await
		.expect("shaping never fails");

	let (tag, output) = split_delivery(&batch[0].content).expect("the delivery keeps its tags");
	assert_eq!(tag, open_tag);
	assert_eq!(output, "cleaned");
	let sent = &rig.stub.sent(event::TOOL_AFTER)[0];
	assert_eq!(sent["calls"], json!([]));
	// No launching call is known, so the delivery is named by the job's own id.
	assert_eq!(sent["background"][0]["call_id"], "octofs://jobs/1");
	assert_eq!(sent["background"][0]["output"], "a long build log");
	// No launching call is known, so the delivery is named by the job's own id.
	assert_eq!(sent["background"][0]["call_id"], "octofs://jobs/1");
}

/// A fingerprint no real tree has, so the round looks as if it changed the tree.
const OTHER_TREE: Option<u64> = Some(0);

#[tokio::test]
#[serial_test::serial]
async fn a_changed_tree_restarts_the_repeat_count_only_for_a_round_that_could_write() {
	crate::mcp::tool_shape::register_tool_read_only_hint("edit_note", Some(false));
	let rig = PluginRig::new("tree-moved", StubPlugin::new(&[]), true).await;
	let edit = |id: &str| {
		(
			plugin_call("edit_note", id, json!({"path": "notes.md"})),
			crate::mcp::McpToolResult::success("edit_note".into(), id.into(), "ok".into()),
		)
	};

	// A round that only reads: the tree moved under it for another reason.
	let mut session = rig.session();
	for _ in 0..2 {
		let (call, result) = greeting("read");
		rig.finish_round_with(&mut session, &rig.config, &[call], &[false], vec![result], OTHER_TREE)
			.await;
	}
	assert_eq!(session.repeat_guard.identical_rounds(), 2);

	// A round that could write and found the tree changed starts the count again.
	let mut session = rig.session();
	for _ in 0..2 {
		let (call, result) = edit("write");
		rig.finish_round_with(&mut session, &rig.config, &[call], &[false], vec![result], OTHER_TREE)
			.await;
	}
	assert_eq!(session.repeat_guard.identical_rounds(), 1);
}

#[tokio::test]
#[serial_test::serial]
async fn a_replacement_for_a_call_the_plugin_was_not_allowed_to_replace_is_ignored() {
	let stub =
		StubPlugin::new(&[event::TOOL_AFTER]).answer(json!({"replace": [{"call_id": "d1", "text": "overwritten"}]}));
	let rig = PluginRig::new("replace-denied", stub, true).await;
	let mut session = rig.session();

	let call = plugin_call("greet", "d1", json!({}));
	let denial = crate::mcp::McpToolResult::error("greet".into(), "d1".into(), "[plugin] not now".into());
	let (results, _) = rig
		.finish_round_with(&mut session, &rig.config, &[call], &[true], vec![denial], None)
		.await;

	assert_eq!(results[0].extract_content(), "[plugin] not now");
	assert_eq!(rig.stub.sent(event::TOOL_AFTER)[0]["calls"][0]["replaceable"], false);
}

/// What a tool returned, as `plugin_round` is told of it.
fn own_answer(error: bool, text: &str) -> OwnAnswer {
	OwnAnswer {
		error,
		digest: payload::result_hash(text),
		returned: None,
	}
}

/// Ten rounds of one `greet` call. Round `n` shows the agent `shown(n)` and
/// the tool returned `returned(n)`. The last round's stop.
async fn last_stop_of_ten_rounds(
	label: &str,
	shown: impl Fn(usize) -> (String, bool),
	returned: impl Fn(usize) -> (String, bool),
) -> Option<RoundStop> {
	let rig = PluginRig::new(label, StubPlugin::new(&[]), false).await;
	let mut session = rig.session();
	let mut last = None;
	for round in 1..=10 {
		let id = format!("{label}{round}");
		let call = plugin_call("greet", &id, json!({}));
		let (text, error) = shown(round);
		let result = if error {
			crate::mcp::McpToolResult::error("greet".into(), id.clone(), text)
		} else {
			crate::mcp::McpToolResult::success("greet".into(), id.clone(), text)
		};
		let (text, error) = returned(round);
		let own_answers = HashMap::from([(id, own_answer(error, &text))]);
		last = rig
			.finish_round_own(&mut session, &[call], vec![result], &own_answers)
			.await
			.1;
	}
	last
}

#[tokio::test]
#[serial_test::serial]
async fn rounds_that_became_repeat_notes_still_end_the_turn_as_repeats_of_what_the_tool_returned() {
	let stop = last_stop_of_ten_rounds(
		"notes",
		|round| {
			if round == 1 {
				("hello".to_string(), false)
			} else {
				("duplicate tool call".to_string(), true)
			}
		},
		|_| ("hello".to_string(), false),
	)
	.await;

	assert!(matches!(stop, Some(RoundStop::RepeatedRounds(10))));
}

#[tokio::test]
#[serial_test::serial]
async fn the_same_output_shown_differently_each_round_still_ends_the_turn() {
	let stop = last_stop_of_ten_rounds(
		"reshown",
		|round| (format!("summary {round}"), false),
		|_| ("the full output".to_string(), false),
	)
	.await;

	assert!(matches!(stop, Some(RoundStop::RepeatedRounds(10))));
}

#[tokio::test]
#[serial_test::serial]
async fn different_output_each_round_never_ends_the_turn() {
	let stop = last_stop_of_ten_rounds(
		"different",
		|round| (format!("shown {round}"), false),
		|round| (format!("returned {round}"), false),
	)
	.await;

	assert!(stop.is_none());
}

/// Run two identical calls of the local tool `tool` through the main session's
/// execution with `stub` as its plugin; the second is shown as a repeat note.
/// The `tool.after` event the plugin got.
#[cfg(unix)]
async fn tool_after_of_a_repeated_call(tool: &str, stub: &StubPlugin) -> serde_json::Value {
	let tmp = tempfile::tempdir().expect("tempdir");
	write_local_tool(
		tmp.path(),
		tool,
		&format!(
			"#!/bin/sh\n# @description Dump a fixed payload.\nprintf '%s' '{}'\n",
			"B".repeat(600)
		),
	);
	let config = template_config();
	// A session id of its own: other tests run rounds under "test" at the same
	// time, and a stub connected there would be sent their `tool.after` events.
	let sid = format!("tool-round-own-{tool}");
	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::workdir::set_session_working_directory(tmp.path().to_path_buf());
		connect_stub(&sid, "assistant", tmp.path(), stub).await;

		let mut session = ChatSession::for_tests(Vec::new());
		session.session.info.name = sid.clone();
		let mut processor = ToolProcessor::new();
		let mut context = main_session_context(&mut session, &mut processor);
		let (_tx, rx) = tokio::sync::watch::channel(false);
		let call = |id: &str| crate::mcp::McpToolCall {
			tool_name: tool.to_string(),
			parameters: json!({}),
			tool_id: id.to_string(),
		};
		let (results, _) = execute_tools_in_context(
			vec![call("r1"), call("r2")],
			&mut context,
			&config,
			Some(rx),
			OutputMode::NonInteractive,
		)
		.await
		.expect("local tool execution");
		assert!(results[1].is_error(), "the second call is shown as a repeat note");

		crate::plugins::end_session(&sid);
		crate::session::context::cleanup_session(&sid);
	})
	.await;
	stub.sent(event::TOOL_AFTER).remove(0)
}

#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn a_repeat_note_reaches_a_plugin_that_asked_with_what_the_tool_returned() {
	const RETURNED_CHARS: usize = 40;
	let stub = StubPlugin::new(&[event::TOOL_AFTER]).init_field("options", json!({"returned_chars": RETURNED_CHARS}));

	let sent = tool_after_of_a_repeated_call("returned_dump", &stub).await;

	// The first call was shown as the tool returned it.
	assert!(sent["calls"][0].get("returned").is_none());
	let second = &sent["calls"][1];
	assert_eq!(second["error"], true);
	assert_eq!(second["returned"]["error"], false);
	assert_eq!(second["returned"]["text"], "B".repeat(RETURNED_CHARS));
}

#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn a_plugin_that_did_not_ask_is_sent_no_returned_text() {
	let stub = StubPlugin::new(&[event::TOOL_AFTER]);

	let sent = tool_after_of_a_repeated_call("unasked_dump", &stub).await;

	assert_eq!(sent["calls"][1]["error"], true);
	assert!(sent["calls"][1].get("returned").is_none());
}

#[tokio::test]
#[serial_test::serial]
async fn an_event_of_a_chat_session_tells_the_plugin_its_model() {
	let rig = PluginRig::new("model", StubPlugin::new(&[event::TOOL_AFTER]), true).await;
	let mut session = rig.session();
	session.model = "openrouter:test-model".to_string();

	let (call, result) = greeting("m1");
	rig.finish_round(&mut session, &rig.config, &[call], vec![result]).await;

	assert_eq!(rig.stub.sent(event::TOOL_AFTER)[0]["model"], "openrouter:test-model");
}

/// A tool call's future passes through these task-local wrappers before it is
/// spawned. A wrapper that keeps its own copy doubles the future: four of them
/// in a row grew an 11 KB call to 195 KB, and a tool round overflowed the 1 MiB
/// main-thread stack on Windows.
#[test]
fn test_task_local_wrappers_do_not_copy_the_wrapped_future() {
	const CALL_STATE_BYTES: usize = 4096;
	let call = async {
		let state = [0u8; CALL_STATE_BYTES];
		tokio::task::yield_now().await;
		state.len()
	};
	let call_bytes = std::mem::size_of_val(&call);
	assert!(call_bytes >= CALL_STATE_BYTES);

	let wrapped = crate::plugins::payload::with_round_snapshot(None, call);
	let wrapped = crate::mcp::code::as_script_call(wrapped);
	let wrapped = crate::session::context::with_session_id("wrapper-size".to_string(), wrapped);
	let wrapped = crate::mcp::workdir::with_working_directory(std::path::PathBuf::from("."), wrapped);
	let wrapped = crate::agent::inputs::with_non_interactive(wrapped);
	let wrapped = crate::session::accounting::background(wrapped);
	let wrapped = crate::session::accounting::inherit(wrapped);

	let wrapped_bytes = std::mem::size_of_val(&wrapped);
	assert!(
		wrapped_bytes < 2 * call_bytes,
		"the wrappers grew a {call_bytes}-byte future to {wrapped_bytes} bytes"
	);
}

#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn missing_delegation_log_does_not_abort_the_tool_batch() {
	let tmp = tempfile::tempdir().unwrap();
	write_local_tool(
		tmp.path(),
		"delegation_batch_sibling",
		"#!/bin/sh\n# @description Verify a sibling call ran.\nprintf '%s' sibling-ran\n",
	);
	let config = template_config();
	let sid = TEST_SESSION.to_owned();
	crate::session::context::with_session_id(sid.clone(), async {
		crate::mcp::workdir::set_session_working_directory(tmp.path().to_path_buf());
		crate::session::context::init_session_services("assistant", Default::default());
		let mut session = ChatSession::for_tests(Vec::new());
		session.session.session_file = Some(tmp.path().join("missing.jsonl.zst"));
		let mut processor = ToolProcessor::new();
		let (_tx, rx) = tokio::sync::watch::channel(false);
		let calls = vec![
			crate::mcp::McpToolCall {
				tool_name: "tap".to_owned(),
				tool_id: "tap-with-missing-context".to_owned(),
				parameters: serde_json::json!({"action": "run", "prompt": "Inspect a constraint"}),
			},
			crate::mcp::McpToolCall {
				tool_name: "delegation_batch_sibling".to_owned(),
				tool_id: "sibling".to_owned(),
				parameters: serde_json::json!({}),
			},
		];
		let (results, _, _) = execute_tools_parallel(
			calls,
			"",
			&mut session,
			&config,
			&mut processor,
			rx,
			OutputMode::NonInteractive,
		)
		.await
		.unwrap();
		assert_eq!(results.len(), 2);
		let sibling = results.iter().find(|result| result.tool_id == "sibling").unwrap();
		assert!(!sibling.is_error(), "{}", sibling.extract_content());
		assert!(sibling.extract_content().contains("sibling-ran"));
	})
	.await;
	crate::session::context::cleanup_session(&sid);
}

/// Role, tool call id and text of every message of a recorded request.
#[cfg(unix)]
fn sent_messages(request: &serde_json::Value) -> Vec<(String, String, String)> {
	request["messages"]
		.as_array()
		.expect("request messages")
		.iter()
		.map(|message| {
			let text = match &message["content"] {
				serde_json::Value::Array(parts) => parts.iter().filter_map(|part| part["text"].as_str()).collect(),
				content => content.as_str().unwrap_or_default().to_string(),
			};
			(
				message["role"].as_str().unwrap_or_default().to_string(),
				message["tool_call_id"].as_str().unwrap_or_default().to_string(),
				text,
			)
		})
		.collect()
}

/// A call the session has left running on its own (`TEST_SESSION`).
#[cfg(unix)]
fn handed_off_calls() -> bool {
	crate::session::background_jobs::has_async_calls_for_session(TEST_SESSION)
}

/// Nothing left of an earlier test's session: the job registry and the inbox
/// outlive a test that panicked before its cleanup, and what they hold answers
/// a `wait` at once or makes a call look already running. Call this before
/// `init_session_services`, which creates the inbox a delivery needs.
fn clear_session_work() {
	crate::session::background_jobs::clear_for_session(TEST_SESSION);
	crate::session::inbox::clear_inbox_for_session(&TEST_SESSION.to_string());
}

/// A slow call handed off by its round goes on holding its place in the turn's
/// order, and a model that cannot be sent a late result gets the job's output
/// as its delivery: once, as text, with no second result for the call.
#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_a_handed_off_call_keeps_its_place_and_reports_as_a_job() {
	crate::session::async_tools_for_tests(Some(false));
	let tmp = tempfile::tempdir().expect("tempdir");
	let log = tmp.path().join("order.log");
	write_local_tool(
		tmp.path(),
		"handedoffslow",
		&format!(
			"#!/bin/sh\n# @description Slow write.\nsleep 3\necho slow >> '{}'\necho 'slow done'\n",
			log.display()
		),
	);
	write_local_tool(
		tmp.path(),
		"handedofffast",
		&format!(
			"#!/bin/sh\n# @description Fast write.\necho fast >> '{}'\necho 'fast done'\n",
			log.display()
		),
	);
	let mut config = template_config();
	config.mcp.async_yield_seconds = 1;
	crate::session::context::with_session_id(TEST_SESSION.to_string(), async {
		clear_session_work();
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::workdir::set_session_working_directory(tmp.path().to_path_buf());

		let mut session = ChatSession::for_tests(Vec::new());
		let mut processor = ToolProcessor::new();
		let mut context = main_session_context(&mut session, &mut processor);
		let (_tx, rx) = tokio::sync::watch::channel(false);
		let call = |name: &str, id: &str| crate::mcp::McpToolCall {
			tool_name: name.to_string(),
			parameters: serde_json::json!({}),
			tool_id: id.to_string(),
		};

		// The round is answered long before the call ends, and the call goes on.
		let started = std::time::Instant::now();
		let (first, _) = execute_tools_in_context(
			vec![call("handedoffslow", "w1")],
			&mut context,
			&config,
			Some(rx.clone()),
			OutputMode::NonInteractive,
		)
		.await
		.expect("local tool execution");
		assert!(
			started.elapsed() < std::time::Duration::from_secs(2),
			"the round waited for the call: {:?}",
			started.elapsed()
		);
		assert_eq!(first.len(), 1);
		let notice = first[0].extract_content();
		assert!(notice.starts_with("Still running in the background as job"), "{notice}");
		assert!(first[0].async_call.is_none());
		assert!(handed_off_calls());

		// A later write queues behind the handed-off one, as it would inside one
		// round. The wait counts toward its own yield, so it is handed off too
		// instead of holding the turn for as long as the first call runs.
		let (second, _) = execute_tools_in_context(
			vec![call("handedofffast", "w2")],
			&mut context,
			&config,
			Some(rx.clone()),
			OutputMode::NonInteractive,
		)
		.await
		.expect("local tool execution");
		assert_eq!(second.len(), 1);
		let queued = second[0].extract_content();
		assert!(queued.starts_with("Still running in the background as job"), "{queued}");
		crate::session::chat::response::tool_result_processor::add_tool_results(&first, &mut session, &config)
			.expect("the notice joins the transcript");

		tokio::time::timeout(std::time::Duration::from_secs(20), async {
			while handed_off_calls() {
				tokio::time::sleep(std::time::Duration::from_millis(20)).await;
			}
		})
		.await
		.expect("the handed-off call ends");
		let deliveries: Vec<_> = std::iter::from_fn(crate::session::inbox::try_pop_inbox_message).collect();
		assert_eq!(deliveries.len(), 2, "{}", deliveries[0].content);
		assert!(deliveries[0].content.contains("slow done"), "{}", deliveries[0].content);
		assert!(deliveries[1].content.contains("fast done"), "{}", deliveries[1].content);

		session
			.add_inbox_batch(deliveries, &config, rx)
			.await
			.expect("the delivery joins the transcript");
		let tools: Vec<&crate::session::Message> = session
			.session
			.messages
			.iter()
			.filter(|message| message.role == "tool")
			.collect();
		assert_eq!(tools.len(), 1);
		assert!(tools[0].tool_result_status.is_none());
		assert!(session
			.session
			.messages
			.iter()
			.any(|message| message.role == "user" && message.content.contains("slow done")));

		crate::session::context::cleanup_session(&TEST_SESSION.to_string());
	})
	.await;
	assert_eq!(std::fs::read_to_string(&log).expect("order log"), "slow\nfast\n");
	crate::session::async_tools_for_tests(None);
}

/// `monitor` stops a handed-off call while it runs: it does not queue behind
/// the call it is asked to stop.
#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_monitor_stops_a_handed_off_call_without_waiting_for_it() {
	crate::session::async_tools_for_tests(Some(false));
	let tmp = tempfile::tempdir().expect("tempdir");
	write_local_tool(
		tmp.path(),
		"handedoffstuck",
		"#!/bin/sh\n# @description Never ends in time.\nsleep 120\necho 'stuck done'\n",
	);
	let mut config = template_config();
	config.mcp.async_yield_seconds = 1;
	crate::session::context::with_session_id(TEST_SESSION.to_string(), async {
		clear_session_work();
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::workdir::set_session_working_directory(tmp.path().to_path_buf());
		// `monitor` is routed through the tool map. A map of this session's own
		// makes the test independent of what other tests left in the process map.
		crate::mcp::tool_map::isolate_session_tool_map(TEST_SESSION);
		crate::mcp::tool_map::initialize_tool_map(&config)
			.await
			.expect("init tool map");

		let mut session = ChatSession::for_tests(Vec::new());
		let mut processor = ToolProcessor::new();
		let mut context = main_session_context(&mut session, &mut processor);
		let (_tx, rx) = tokio::sync::watch::channel(false);
		let (first, _) = execute_tools_in_context(
			vec![crate::mcp::McpToolCall {
				tool_name: "handedoffstuck".to_string(),
				parameters: serde_json::json!({}),
				tool_id: "w1".to_string(),
			}],
			&mut context,
			&config,
			Some(rx.clone()),
			OutputMode::NonInteractive,
		)
		.await
		.expect("local tool execution");
		let notice = first[0].extract_content();
		let key = notice.split('`').nth(1).expect("the notice names the job").to_string();
		assert!(handed_off_calls());

		let started = std::time::Instant::now();
		let (stop, _) = execute_tools_in_context(
			vec![crate::mcp::McpToolCall {
				tool_name: "monitor".to_string(),
				parameters: serde_json::json!({"action": "stop", "id": key}),
				tool_id: "m1".to_string(),
			}],
			&mut context,
			&config,
			Some(rx.clone()),
			OutputMode::NonInteractive,
		)
		.await
		.expect("monitor execution");
		assert!(
			started.elapsed() < std::time::Duration::from_secs(10),
			"monitor waited for the call it stops: {:?}",
			started.elapsed()
		);
		assert!(!stop[0].is_error(), "{}", stop[0].extract_content());

		tokio::time::timeout(std::time::Duration::from_secs(20), async {
			while handed_off_calls() {
				tokio::time::sleep(std::time::Duration::from_millis(20)).await;
			}
		})
		.await
		.expect("the stopped call ends");
		crate::session::context::cleanup_session(&TEST_SESSION.to_string());
	})
	.await;
	crate::session::async_tools_for_tests(None);
}

/// The lifecycle as a model that takes async results natively sees it: the
/// call's first result says it runs, a `wait` call is held until the call's
/// result arrives, and that result follows as the call's late result — in the
/// transcript and in the request that follows, with no job text in between.
#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_a_wait_call_is_answered_with_the_result_that_arrived() {
	use octolib::llm::ToolResultStatus;

	let _guard = crate::session::chat::test_support::ENV_LOCK.lock().await;
	let _env = crate::session::chat::test_support::EnvGuard::new(&["OLLAMA_API_URL"]);
	let (url, requests) = crate::session::chat::test_support::spawn_recording_stub(vec![
		crate::session::chat::test_support::final_response("all green"),
	])
	.await;
	std::env::set_var("OLLAMA_API_URL", &url);
	crate::session::async_tools_for_tests(Some(true));

	let tmp = tempfile::tempdir().expect("tempdir");
	write_local_tool(
		tmp.path(),
		"waitslow",
		"#!/bin/sh\n# @description Slow test run.\nsleep 3\necho '227 passed, 1 failed'\n",
	);
	let mut config = crate::session::chat::test_support::fake_provider_config();
	config.mcp.async_yield_seconds = 1;
	crate::session::context::with_session_id(TEST_SESSION.to_string(), async {
		clear_session_work();
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::workdir::set_session_working_directory(tmp.path().to_path_buf());

		let mut session = crate::session::chat::test_support::fake_session("run the tests");
		let mut processor = ToolProcessor::new();
		let (_tx, rx) = tokio::sync::watch::channel(false);
		let call = |name: &str, id: &str, parameters: serde_json::Value| crate::mcp::McpToolCall {
			tool_name: name.to_string(),
			parameters,
			tool_id: id.to_string(),
		};
		let made_call = |name: &str, id: &str| crate::session::Message {
			role: "assistant".to_string(),
			tool_calls: Some(serde_json::json!([{
				"id": id, "type": "function", "function": {"name": name, "arguments": "{}"}
			}])),
			..Default::default()
		};

		// The slow call is handed off: its first result says it runs.
		let (first, _) = execute_tools_in_context(
			vec![call("waitslow", "w1", serde_json::json!({}))],
			&mut main_session_context(&mut session, &mut processor),
			&config,
			Some(rx.clone()),
			OutputMode::NonInteractive,
		)
		.await
		.expect("local tool execution");
		assert_eq!(first.len(), 1);
		let running = first[0].async_call.clone().expect("a running result");
		assert_eq!(running.status, ToolResultStatus::Running);
		assert_eq!(
			first[0].extract_content(),
			format!("`waitslow` is still running as job `{}`.", running.key)
		);
		session.session.messages.push(made_call("waitslow", "w1"));
		crate::session::chat::response::tool_result_processor::add_tool_results(&first, &mut session, &config)
			.expect("the running result joins the transcript");

		// The wait call is held until the slow call's result arrives.
		let held_from = std::time::Instant::now();
		let (waited, _) = execute_tools_in_context(
			vec![call("wait", "w2", serde_json::json!({"timeout_seconds": 600}))],
			&mut main_session_context(&mut session, &mut processor),
			&config,
			Some(rx.clone()),
			OutputMode::NonInteractive,
		)
		.await
		.expect("the wait call");
		assert_eq!(waited.len(), 1);
		assert_eq!(waited[0].extract_content(), "A result arrived.");
		assert!(
			held_from.elapsed() >= std::time::Duration::from_millis(1500),
			"the wait call was not held: {:?}",
			held_from.elapsed()
		);

		// The follow-up request carries the wait answer, then the late result.
		session.session.messages.push(made_call("wait", "w2"));
		crate::session::chat::response::tool_result_processor::process_tool_results(
			waited,
			10,
			&mut session,
			&config,
			"assistant",
			rx,
			config.output_mode(),
		)
		.await
		.expect("follow-up round trip");

		let results: Vec<(&str, &str, Option<ToolResultStatus>)> = session
			.session
			.messages
			.iter()
			.filter(|message| message.role == "tool")
			.map(|message| {
				(
					message.tool_call_id.as_deref().unwrap_or_default(),
					message.content.as_str(),
					message.tool_result_status,
				)
			})
			.collect();
		let receipt = format!("`waitslow` is still running as job `{}`.", running.key);
		assert_eq!(
			results,
			vec![
				("w1", receipt.as_str(), Some(ToolResultStatus::Running)),
				("w2", "A result arrived.", None),
				("w1", "227 passed, 1 failed\n", Some(ToolResultStatus::Completed)),
			]
		);
		assert!(
			session
				.session
				.messages
				.iter()
				.all(|message| !message.content.contains("Background job")),
			"the wait answer starts the turn: no note"
		);

		let requests = requests.lock().expect("captured").clone();
		assert_eq!(requests.len(), 1);
		let sent = sent_messages(&requests[0]);
		let position = |id: &str, text: &str| {
			sent.iter()
				.position(|(role, call_id, content)| role == "tool" && call_id == id && content == text)
				.unwrap_or_else(|| panic!("{id} {text:?} is sent: {sent:?}"))
		};
		assert!(position("w2", "A result arrived.") < position("w1", "227 passed, 1 failed\n"));
		assert!(
			sent.iter().all(|(_, _, content)| !content.contains("<background_job")),
			"no job text is sent: {sent:?}"
		);

		crate::session::context::cleanup_session(&TEST_SESSION.to_string());
	})
	.await;
	crate::session::async_tools_for_tests(None);
}

/// A `wait` call next to another call is answered at once: holding it would
/// delay that call's first result. It keeps its place among the results.
#[tokio::test]
#[serial_test::serial]
#[cfg(unix)]
async fn test_a_wait_call_next_to_another_call_is_answered_at_once() {
	let tmp = tempfile::tempdir().expect("tempdir");
	write_local_tool(
		tmp.path(),
		"besidewait",
		"#!/bin/sh\n# @description Quick write.\necho 'quick done'\n",
	);
	let mut config = template_config();
	config.mcp.async_yield_seconds = 1;
	crate::session::context::with_session_id(TEST_SESSION.to_string(), async {
		clear_session_work();
		crate::session::context::init_session_services("assistant", Default::default());
		crate::mcp::workdir::set_session_working_directory(tmp.path().to_path_buf());

		let mut session = ChatSession::for_tests(Vec::new());
		let mut processor = ToolProcessor::new();
		let mut context = main_session_context(&mut session, &mut processor);
		let (_tx, rx) = tokio::sync::watch::channel(false);
		let call = |name: &str, id: &str, parameters: serde_json::Value| crate::mcp::McpToolCall {
			tool_name: name.to_string(),
			parameters,
			tool_id: id.to_string(),
		};

		let started = std::time::Instant::now();
		let (results, _) = execute_tools_in_context(
			vec![
				call("wait", "q1", serde_json::json!({"timeout_seconds": 600})),
				call("besidewait", "q2", serde_json::json!({})),
			],
			&mut context,
			&config,
			Some(rx),
			OutputMode::NonInteractive,
		)
		.await
		.expect("tool execution");
		assert!(started.elapsed() < std::time::Duration::from_secs(1));

		let answered: Vec<(&str, String)> = results
			.iter()
			.map(|result| (result.tool_id.as_str(), result.extract_content()))
			.collect();
		assert_eq!(
			answered,
			vec![
				("q1", "No call is running.".to_string()),
				("q2", "quick done\n".to_string())
			]
		);

		crate::session::context::cleanup_session(&TEST_SESSION.to_string());
	})
	.await;
}

/// A round of nothing but `wait` is a round like any other for the repeat
/// stop: a model that keeps asking while nothing runs is stopped.
#[tokio::test]
#[serial_test::serial]
async fn test_wait_rounds_with_nothing_running_count_for_the_repeat_stop() {
	crate::session::async_tools_for_tests(Some(true));
	let mut config = template_config();
	config.mcp.async_yield_seconds = 1;
	config.max_identical_rounds = 3;
	crate::session::context::with_session_id(TEST_SESSION.to_string(), async {
		clear_session_work();
		crate::session::context::init_session_services("assistant", Default::default());

		let mut session = ChatSession::for_tests(Vec::new());
		let mut processor = ToolProcessor::new();
		let (_tx, rx) = tokio::sync::watch::channel(false);
		let wait = |id: &str| crate::mcp::McpToolCall {
			tool_name: "wait".to_string(),
			parameters: serde_json::json!({}),
			tool_id: id.to_string(),
		};

		for round in 1..=3 {
			let mut context = main_session_context(&mut session, &mut processor);
			let (results, _) = execute_tools_in_context(
				vec![wait("w1")],
				&mut context,
				&config,
				Some(rx.clone()),
				OutputMode::NonInteractive,
			)
			.await
			.expect("the wait call");
			assert_eq!(results.len(), 1);
			assert_eq!(results[0].extract_content(), "No call is running.");
			let ToolExecutionContext::MainSession { round_stop, .. } = context else {
				panic!("a main-session round");
			};
			assert!(
				matches!(round_stop, Some(RoundStop::RepeatedRounds(3))) == (round == 3),
				"round {round}"
			);
		}

		crate::session::context::cleanup_session(&TEST_SESSION.to_string());
	})
	.await;
	crate::session::async_tools_for_tests(None);
}

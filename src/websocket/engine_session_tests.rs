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

use serde_json::json;

use super::*;

#[test]
fn the_limit_leaves_half_of_the_memory_and_allows_one_engine_always() {
	const GIB: u64 = 1024 * 1024;
	assert_eq!(running_limit(Some(GIB)), 1);
	assert_eq!(running_limit(Some(4 * GIB)), 3);
	assert_eq!(running_limit(Some(16 * GIB)), 12);
	assert_eq!(running_limit(None), DEFAULT_RUNNING_ENGINES);
}

#[test]
fn a_record_from_an_older_version_is_read() {
	let record: Record = serde_json::from_value(json!({ "engine": "claude", "role": "r", "cwd": "/w" })).unwrap();
	assert_eq!(record.tokens, Tokens::default());
	assert_eq!(record.conversation_id, None);
}

// The stand-in programs are scripts found by their first line.
#[cfg(unix)]
mod with_a_program {
	use std::os::unix::fs::PermissionsExt;
	use std::path::Path;
	use std::sync::OnceLock;

	use serde_json::Value;

	use super::super::super::server::tests::{
		connect_ws, read_json, read_until, send_json, ws_fake_config, ClientWs, LoopbackServer,
	};
	use super::*;
	use crate::directories::test_support::SharedDataDir;

	/// Puts the stand-in on `PATH` as `claude` and `codex-acp`, once for all tests.
	fn install_stub() {
		static DIR: OnceLock<tempfile::TempDir> = OnceLock::new();
		DIR.get_or_init(|| {
			let dir = tempfile::tempdir().unwrap();
			let stub = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/engine_stub.py");
			for name in ["claude", "codex-acp"] {
				let program = dir.path().join(name);
				std::fs::copy(&stub, &program).unwrap();
				std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
			}
			let path = std::env::var_os("PATH").unwrap_or_default();
			let paths = std::iter::once(dir.path().to_path_buf()).chain(std::env::split_paths(&path));
			std::env::set_var("PATH", std::env::join_paths(paths).unwrap());
			dir
		});
	}

	struct Bench {
		_data: SharedDataDir,
		work: tempfile::TempDir,
		server: LoopbackServer,
	}

	impl Bench {
		async fn new() -> Self {
			install_stub();
			Self {
				_data: SharedDataDir::new(),
				work: tempfile::tempdir().unwrap(),
				server: LoopbackServer::start(Arc::new(ws_fake_config())).await,
			}
		}

		/// As if the process had been started again: only files are left.
		async fn restart(&mut self, session_id: &str) {
			self.server.state.engine_sessions.programs.shut_down().await;
			crate::session::context::cleanup_session(&session_id.to_string());
			self.server = LoopbackServer::start(Arc::new(ws_fake_config())).await;
		}

		async fn client(&self) -> ClientWs {
			let mut ws = connect_ws(self.server.addr).await;
			let _welcome = read_json(&mut ws).await;
			ws
		}

		fn bind_frame(&self, session_id: &str, engine: &str) -> Value {
			json!({
				"type": "session", "session_id": session_id, "engine": engine, "cwd": self.work.path(),
				"request_id": "bind", "capabilities": ["elicitation_v1", "commands_v1"],
			})
		}

		/// Bind on a new connection. Returns it with the ack.
		async fn bind(&self, session_id: &str, engine: &str) -> (ClientWs, Value) {
			let mut ws = self.client().await;
			send_json(&mut ws, self.bind_frame(session_id, engine)).await;
			let ack = read_json(&mut ws).await;
			assert_eq!(ack["type"], "ack", "got: {ack}");
			let status = read_json(&mut ws).await;
			assert_eq!(status["type"], "status", "got: {status}");
			(ws, ack)
		}

		/// The notes of every start of a program in the session's directory.
		fn starts(&self) -> Vec<Value> {
			std::fs::read_to_string(self.work.path().join("starts"))
				.unwrap_or_default()
				.lines()
				.map(|line| serde_json::from_str(line).unwrap())
				.collect()
		}
	}

	async fn say(ws: &mut ClientWs, session_id: &str, content: &str) {
		let message = json!({ "type": "message", "session_id": session_id, "content": content, "request_id": content });
		send_json(ws, message).await;
	}

	async fn command(ws: &mut ClientWs, session_id: &str, command: &str, args: Value) -> Value {
		send_json(
			ws,
			json!({ "type": "command", "session_id": session_id, "command": command, "args": args, "request_id": "c" }),
		)
		.await;
		read_until(ws, |frame| {
			frame["type"] == "error" || (frame["type"] == "status" && !frame["data"].is_null())
		})
		.await
	}

	/// The frames up to and with the turn's cost, without acks and signs of life.
	async fn turn(ws: &mut ClientWs) -> Vec<Value> {
		let mut frames = Vec::new();
		loop {
			let frame = read_json(ws).await;
			if frame["type"] == "ack" || (frame["type"] == "status" && frame["data"].is_null()) {
				continue;
			}
			let ended = frame["type"] == "cost";
			frames.push(frame);
			if ended {
				return frames;
			}
		}
	}

	fn types(frames: &[Value]) -> Vec<&str> {
		frames.iter().map(|frame| frame["type"].as_str().unwrap()).collect()
	}

	/// All text of the turn.
	fn text(frames: &[Value]) -> String {
		frames
			.iter()
			.filter(|frame| frame["type"] == "assistant")
			.map(|frame| frame["content"].as_str().unwrap())
			.collect()
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_session_runs_on_the_engine_its_bind_names() {
		let bench = Bench::new().await;
		for engine in ["claude", "codex"] {
			let session = format!("engine-turn-{engine}");
			let (mut ws, ack) = bench.bind(&session, engine).await;
			let capabilities = ack["capabilities"].as_array().unwrap();
			assert!(
				capabilities.contains(&json!(format!("engine_{engine}_v1"))),
				"got: {ack}"
			);
			let commands: Vec<&Value> = ack["commands"].as_array().unwrap().iter().map(|c| &c["name"]).collect();
			assert_eq!(commands, ["model", "effort"]);

			say(&mut ws, &session, "steps").await;
			let frames = turn(&mut ws).await;
			let types = types(&frames);
			let step = types.iter().position(|kind| *kind == "tool_use").unwrap();
			assert_eq!(types[step + 1], "tool_result", "got: {frames:?}");
			assert_eq!(frames[step + 1]["content"], "notes.txt");
			assert_eq!(frames[step + 1]["success"], true);
			let cost = frames.last().unwrap();
			assert_eq!(cost["request_id"], "steps");
			assert_eq!(cost["session_cost"], 0.0);
			assert_eq!(cost["input_tokens"], 10);
			assert!(cost.get("cancelled").is_none(), "got: {cost}");

			// The model that answered is told once, after the turn.
			let status = read_json(&mut ws).await;
			assert_eq!(status["data"]["command_type"], "model", "got: {status}");
			assert_eq!(status["data"]["new_model"], "stub-large");
			say(&mut ws, &session, "hi").await;
			let frames = turn(&mut ws).await;
			assert_eq!(text(&frames), "Hello, prompt 2.");
			assert_eq!(frames.last().unwrap()["input_tokens"], 20, "running totals");
			crate::session::context::cleanup_session(&session);
		}
		assert_eq!(bench.starts().len(), 2, "one program per conversation");
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn engines_do_not_get_our_keys() {
		std::env::set_var("OCTOHUB_API_KEY", "hub-secret");
		let bench = Bench::new().await;
		let (mut ws, _) = bench.bind("engine-keys", "claude").await;
		say(&mut ws, "engine-keys", "hi").await;
		turn(&mut ws).await;
		std::env::remove_var("OCTOHUB_API_KEY");
		assert_eq!(bench.starts()[0]["secret"], Value::Null);
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_conversation_goes_on_after_a_restart() {
		let mut bench = Bench::new().await;
		for engine in ["claude", "codex"] {
			let session = format!("engine-restart-{engine}");
			let (mut ws, _) = bench.bind(&session, engine).await;
			say(&mut ws, &session, "hi").await;
			assert_eq!(text(&turn(&mut ws).await), "Hello, prompt 1.");

			bench.restart(&session).await;
			// A bare message loads the session, as for octomind's own.
			let mut ws = bench.client().await;
			say(&mut ws, &session, "hi").await;
			let frames = turn(&mut ws).await;
			assert_eq!(text(&frames), "Hello, prompt 2.");
			assert_eq!(frames.last().unwrap()["input_tokens"], 20);
			crate::session::context::cleanup_session(&session);
		}
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_lost_conversation_is_an_error_and_no_new_start() {
		let mut bench = Bench::new().await;
		for engine in ["claude", "codex"] {
			let session = format!("engine-lost-{engine}");
			let (mut ws, _) = bench.bind(&session, engine).await;
			say(&mut ws, &session, "hi").await;
			turn(&mut ws).await;
			bench.restart(&session).await;
			for entry in std::fs::read_dir(bench.work.path()).unwrap() {
				let path = entry.unwrap().path();
				if path.extension().is_some_and(|extension| extension == "talk") {
					std::fs::remove_file(path).unwrap();
				}
			}
			let mut ws = bench.client().await;
			say(&mut ws, &session, "hi").await;
			let frames = turn(&mut ws).await;
			assert_eq!(types(&frames), ["error", "cost"], "got: {frames:?}");
			assert_eq!(frames[0]["code"], "engine_session_lost");
			assert_eq!(frames[0]["request_id"], "hi");
			crate::session::context::cleanup_session(&session);
		}
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_stop_ends_the_turn_and_keeps_the_program() {
		let bench = Bench::new().await;
		for engine in ["claude", "codex"] {
			let session = format!("engine-stop-{engine}");
			let (mut ws, _) = bench.bind(&session, engine).await;
			say(&mut ws, &session, "slow").await;
			read_until(&mut ws, |frame| frame["type"] == "tool_use").await;
			send_json(&mut ws, json!({ "type": "cancel", "session_id": session })).await;
			let frames = turn(&mut ws).await;
			assert!(!types(&frames).contains(&"error"), "got: {frames:?}");
			assert_eq!(frames.last().unwrap()["cancelled"], true);
			say(&mut ws, &session, "hi").await;
			assert_eq!(text(&turn(&mut ws).await), "Hello, prompt 2.");
			crate::session::context::cleanup_session(&session);
		}
		assert_eq!(bench.starts().len(), 2);
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn an_engine_that_ignores_a_stop_is_ended_and_started_again() {
		let bench = Bench::new().await;
		let (mut ws, _) = bench.bind("engine-stuck", "claude").await;
		say(&mut ws, "engine-stuck", "stuck").await;
		read_until(&mut ws, |frame| frame["type"] == "tool_use").await;
		send_json(&mut ws, json!({ "type": "cancel", "session_id": "engine-stuck" })).await;
		let frames = turn(&mut ws).await;
		assert_eq!(
			types(&frames),
			["tool_result", "cost"],
			"the open step is closed: {frames:?}"
		);
		assert_eq!(frames[1]["cancelled"], true);
		// Its subagent ends with it, so no turn follows.
		assert!(frames[1].get("pending_work").is_none(), "got: {}", frames[1]);
		say(&mut ws, "engine-stuck", "hi").await;
		assert_eq!(text(&turn(&mut ws).await), "Hello, prompt 2.");
		let starts = bench.starts();
		assert_eq!(starts.len(), 2);
		assert!(starts[1]["args"].as_array().unwrap().contains(&json!("--resume")));
		crate::session::context::cleanup_session(&"engine-stuck".to_string());
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_question_waits_for_the_client_that_answers() {
		let bench = Bench::new().await;
		for engine in ["claude", "codex"] {
			let session = format!("engine-ask-{engine}");
			let (mut ws, _) = bench.bind(&session, engine).await;
			say(&mut ws, &session, "ask").await;
			let question = read_until(&mut ws, |frame| frame["type"] == "elicitation").await;
			assert_eq!(question["params"]["message"], "Which colour?", "got: {question}");
			send_json(
				&mut ws,
				json!({
					"type": "elicitation_response", "session_id": session, "id": question["id"],
					"result": { "action": "accept", "content": { "question_0": "Blue" } },
				}),
			)
			.await;
			assert_eq!(text(&turn(&mut ws).await), "You said Blue.");
			crate::session::context::cleanup_session(&session);
		}
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_question_nobody_can_see_is_declined() {
		let bench = Bench::new().await;
		let mut ws = bench.client().await;
		let mut bind = bench.bind_frame("engine-ask-nobody", "claude");
		bind["capabilities"] = json!([]);
		send_json(&mut ws, bind).await;
		say(&mut ws, "engine-ask-nobody", "ask").await;
		let answer = read_until(&mut ws, |frame| frame["type"] == "assistant").await;
		assert_eq!(answer["content"], "You said nothing.");
		crate::session::context::cleanup_session(&"engine-ask-nobody".to_string());
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_reload_during_a_turn_goes_on_reading_it() {
		let bench = Bench::new().await;
		let (mut first, ack) = bench.bind("engine-reload", "claude").await;
		say(&mut first, "engine-reload", "slow").await;
		let step = read_until(&mut first, |frame| frame["type"] == "tool_use").await;
		drop(first);

		let mut second = bench.client().await;
		let mut bind = bench.bind_frame("engine-reload", "claude");
		bind["resume"] = json!({ "stream": ack["stream"], "after": 0 });
		send_json(&mut second, bind).await;
		let ack = read_json(&mut second).await;
		assert_eq!(ack["resumed"], true, "got: {ack}");
		let again = read_until(&mut second, |frame| frame["type"] == "tool_use").await;
		assert_eq!(again["tool_id"], step["tool_id"]);
		send_json(&mut second, json!({ "type": "cancel", "session_id": "engine-reload" })).await;
		let cost = read_until(&mut second, |frame| frame["type"] == "cost").await;
		assert_eq!(cost["cancelled"], true);
		crate::session::context::cleanup_session(&"engine-reload".to_string());
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_second_message_hears_that_the_session_is_busy() {
		let bench = Bench::new().await;
		let (mut first, _) = bench.bind("engine-busy", "claude").await;
		let (mut second, _) = bench.bind("engine-busy", "claude").await;
		say(&mut first, "engine-busy", "slow").await;
		read_until(&mut first, |frame| frame["type"] == "tool_use").await;
		say(&mut second, "engine-busy", "hi").await;
		let error = read_until(&mut second, |frame| frame["type"] == "error").await;
		assert_eq!(
			error["message"],
			"Session 'engine-busy' is busy processing another request. Please wait."
		);
		// Any connection can stop the turn.
		send_json(&mut second, json!({ "type": "cancel", "session_id": "engine-busy" })).await;
		let cost = read_until(&mut first, |frame| frame["type"] == "cost").await;
		assert_eq!(cost["cancelled"], true);
		crate::session::context::cleanup_session(&"engine-busy".to_string());
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn work_in_the_background_ends_in_a_turn_of_its_own() {
		let bench = Bench::new().await;
		// Only a subagent is sure to report, so only then a client is told to wait.
		for (word, pending) in [("background", Value::Null), ("agent", json!(true))] {
			let session = format!("engine-own-{word}");
			let (mut ws, _) = bench.bind(&session, "claude").await;
			say(&mut ws, &session, word).await;
			let frames = turn(&mut ws).await;
			assert_eq!(text(&frames), "Started it.");
			assert_eq!(frames.last().unwrap()["pending_work"], pending, "got: {frames:?}");
			let status = read_json(&mut ws).await;
			assert_eq!(status["data"]["command_type"], "model", "got: {status}");

			let frames = turn(&mut ws).await;
			assert_eq!(types(&frames), ["injected", "assistant", "cost"], "got: {frames:?}");
			assert_eq!(frames[0]["source_kind"], "background_job");
			assert_eq!(frames[0]["content"], "The work ended");
			assert_eq!(frames[1]["content"], "It is done.");
			assert!(frames[2].get("request_id").is_none(), "got: {}", frames[2]);
			assert!(frames[2].get("pending_work").is_none(), "got: {}", frames[2]);
			say(&mut ws, &session, "hi").await;
			assert_eq!(text(&turn(&mut ws).await), "Hello, prompt 2.");
			crate::session::context::cleanup_session(&session);
		}
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_turn_that_was_announced_and_cannot_come_is_an_error() {
		let bench = Bench::new().await;
		let (mut ws, _) = bench.bind("engine-orphan", "claude").await;
		say(&mut ws, "engine-orphan", "orphan").await;
		assert_eq!(turn(&mut ws).await.last().unwrap()["pending_work"], true);
		read_until(&mut ws, |frame| frame["type"] == "status").await;
		let frames = turn(&mut ws).await;
		assert_eq!(types(&frames), ["injected", "error", "cost"], "got: {frames:?}");
		assert!(frames[2].get("pending_work").is_none(), "got: {}", frames[2]);
		crate::session::context::cleanup_session(&"engine-orphan".to_string());
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_stop_during_the_engines_own_turn_also_stops_the_message_behind_it() {
		let bench = Bench::new().await;
		let server = &bench.server.state;
		let session_id = "engine-watch";
		let (mut ws, _) = bench.bind(session_id, "claude").await;
		say(&mut ws, session_id, "watch").await;
		turn(&mut ws).await;
		// As a message that comes before the server has seen the turn.
		let lock = get_or_create_session_lock(session_id, &server.session_locks).await;
		let _guard = lock.lock().await;
		let mut session = server.engine_sessions.take(session_id).await.unwrap();
		while !session.live.as_ref().unwrap().program.has_events() {
			tokio::time::sleep(Duration::from_millis(20)).await;
		}
		let stream = server.streams.open(session_id);
		let cancellation = SessionCancellation::new();
		cancellation.handle().cancel();
		session.catch_up(server, &stream, &cancellation).await.unwrap();
		let turn = Turn {
			stream,
			request_id: Some("r1".to_string()),
			prompted: true,
		};
		let prompt = Prompt {
			text: "hi".to_string(),
			images: Vec::new(),
		};
		session
			.answer(prompt, &turn, server, cancellation.operation_receiver())
			.await
			.unwrap();
		let cost = read_until(&mut ws, |frame| frame["request_id"] == "r1").await;
		assert_eq!(cost["cancelled"], true, "got: {cost}");
		assert!(session.live.is_some(), "the program goes on");
		session.end_program().await;
		crate::session::context::cleanup_session(&session_id.to_string());
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_failure_is_an_error_with_its_code_and_then_a_cost() {
		let bench = Bench::new().await;
		for engine in ["claude", "codex"] {
			let session = format!("engine-fail-{engine}");
			let (mut ws, _) = bench.bind(&session, engine).await;
			for (word, code) in [("limit", "engine_limit"), ("signin", "engine_sign_in")] {
				say(&mut ws, &session, word).await;
				let error = read_until(&mut ws, |frame| frame["type"] == "error").await;
				assert_eq!(error["code"], code, "got: {error}");
				assert_eq!(error["request_id"], word);
				let cost = read_until(&mut ws, |frame| frame["type"] == "cost").await;
				assert_eq!(cost["request_id"], word);
			}
			// The person signs in and tries again: a new program, and nothing to continue.
			say(&mut ws, &session, "hi").await;
			let frames = turn(&mut ws).await;
			assert_eq!(text(&frames), "Hello, prompt 1.", "got: {frames:?}");
			crate::session::context::cleanup_session(&session);
		}
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_crash_ends_the_turn_with_the_programs_last_words() {
		let bench = Bench::new().await;
		let (mut ws, _) = bench.bind("engine-crash", "claude").await;
		say(&mut ws, "engine-crash", "crash").await;
		let error = read_until(&mut ws, |frame| frame["type"] == "error").await;
		assert_eq!(error["code"], "engine_failed");
		assert_eq!(error["message"], "Claude Code stopped: out of luck");
		read_until(&mut ws, |frame| frame["type"] == "cost").await;
		say(&mut ws, "engine-crash", "hi").await;
		assert_eq!(text(&turn(&mut ws).await), "Hello, prompt 1.");
		crate::session::context::cleanup_session(&"engine-crash".to_string());
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn the_model_is_set_checked_and_kept() {
		let mut bench = Bench::new().await;
		for engine in ["claude", "codex"] {
			let session = format!("engine-model-{engine}");
			let small = if engine == "claude" { "small" } else { "stub-small" };
			let (mut ws, _) = bench.bind(&session, engine).await;
			let unset = command(&mut ws, &session, "model", json!([])).await;
			assert_eq!(unset["data"]["new_model"], "", "got: {unset}");

			// Older apps put our own prefix in front.
			let set = command(&mut ws, &session, "model", json!([format!("octohub:{small}")])).await;
			assert_eq!(set["data"]["command_type"], "model", "got: {set}");
			assert_eq!(set["data"]["new_model"], "stub-small");
			let wrong = command(&mut ws, &session, "model", json!(["gpt-1"])).await;
			assert_eq!(wrong["type"], "error", "got: {wrong}");
			assert_eq!(wrong["code"], "engine_failed");
			assert!(
				wrong["message"].as_str().unwrap().contains("has no model 'gpt-1'"),
				"got: {wrong}"
			);

			bench.restart(&session).await;
			let mut ws = bench.client().await;
			// Refused by a program that was started for it: the choice before it stays.
			let wrong = command(&mut ws, &session, "model", json!(["gpt-1"])).await;
			assert_eq!(wrong["type"], "error", "got: {wrong}");
			say(&mut ws, &session, "hi").await;
			turn(&mut ws).await;
			let status = read_json(&mut ws).await;
			assert_eq!(status["data"]["new_model"], "stub-small", "got: {status}");
			crate::session::context::cleanup_session(&session);
		}
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn the_effort_is_checked_and_other_commands_are_refused_by_name() {
		let mut bench = Bench::new().await;
		let (mut ws, _) = bench.bind("engine-effort", "claude").await;
		let set = command(&mut ws, "engine-effort", "effort", json!(["high"])).await;
		assert_eq!(set["data"]["command_type"], "effort", "got: {set}");
		assert_eq!(set["data"]["new_effort"], "high");
		let wrong = command(&mut ws, "engine-effort", "effort", json!(["max"])).await;
		assert!(
			wrong["message"].as_str().unwrap().contains("It offers: low, high"),
			"got: {wrong}"
		);
		bench.restart("engine-effort").await;
		let mut ws = bench.client().await;
		let wrong = command(&mut ws, "engine-effort", "effort", json!(["max"])).await;
		assert_eq!(wrong["type"], "error", "got: {wrong}");
		say(&mut ws, "engine-effort", "hi").await;
		turn(&mut ws).await;
		let args = bench.starts().last().unwrap()["args"].clone();
		let effort = args.as_array().unwrap().iter().position(|arg| arg == "--effort");
		assert_eq!(args[effort.expect("the choice before it stays") + 1], "high");
		read_until(&mut ws, |frame| frame["type"] == "status").await;
		// The small model has no "high", so the choice ends with the old model.
		command(&mut ws, "engine-effort", "model", json!(["small"])).await;
		let effort = command(&mut ws, "engine-effort", "effort", json!([])).await;
		assert_eq!(effort["data"]["new_effort"], "", "got: {effort}");

		let refused = command(&mut ws, "engine-effort", "done", json!([])).await;
		assert_eq!(refused["type"], "error");
		assert!(refused["message"]
			.as_str()
			.unwrap()
			.starts_with("/done does not work with Claude Code"));
		crate::session::context::cleanup_session(&"engine-effort".to_string());
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_model_change_that_does_not_finish_keeps_the_model_and_the_effort() {
		let bench = Bench::new().await;
		let session_id = "engine-unfinished";
		let (mut ws, _) = bench.bind(session_id, "claude").await;
		command(&mut ws, session_id, "effort", json!(["high"])).await;

		// Stopped while the new model is asked for the effort. No model was chosen before.
		send_json(
			&mut ws,
			json!({ "type": "command", "session_id": session_id, "command": "model", "args": ["mute"] }),
		)
		.await;
		let asked = bench.work.path().join("effort-asked");
		tokio::time::timeout(Duration::from_secs(30), async {
			while !asked.exists() {
				tokio::time::sleep(Duration::from_millis(20)).await;
			}
		})
		.await
		.expect("the new model is asked for the effort");
		send_json(&mut ws, json!({ "type": "cancel", "session_id": session_id })).await;
		let stopped = read_until(&mut ws, |frame| frame["type"] == "error").await;
		assert_eq!(stopped["message"], "The command was stopped");
		say(&mut ws, session_id, "hi").await;
		assert_eq!(text(&turn(&mut ws).await), "Hello, prompt 1.");
		let args = bench.starts().last().unwrap()["args"].clone();
		let after = |args: &Value, option: &str| {
			let args = args.as_array().unwrap();
			let option = args.iter().position(|arg| arg == option)?;
			Some(args[option + 1].clone())
		};
		assert_eq!(after(&args, "--model"), None);
		assert_eq!(after(&args, "--effort"), Some(json!("high")));
		read_until(&mut ws, |frame| frame["type"] == "status").await;

		// The program dies of the same question. A model was chosen before.
		command(&mut ws, session_id, "model", json!(["default"])).await;
		let died = command(&mut ws, session_id, "model", json!(["fragile"])).await;
		assert_eq!(died["type"], "error", "got: {died}");
		assert_eq!(died["message"], "Claude Code stopped: out of luck");
		say(&mut ws, session_id, "hi").await;
		assert_eq!(text(&turn(&mut ws).await), "Hello, prompt 2.");
		let args = bench.starts().last().unwrap()["args"].clone();
		assert_eq!(after(&args, "--model"), Some(json!("default")));
		assert_eq!(after(&args, "--effort"), Some(json!("high")));
		crate::session::context::cleanup_session(&session_id.to_string());
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_refused_bind_says_why_and_creates_nothing() {
		let bench = Bench::new().await;
		let mut ws = bench.client().await;
		let refusal = |frame: Value| {
			let bench = &bench;
			async move {
				let mut ws = bench.client().await;
				send_json(&mut ws, frame).await;
				let ack = read_json(&mut ws).await;
				assert!(ack.get("stream").is_none(), "nothing is bound: {ack}");
				let error = read_json(&mut ws).await;
				assert_eq!(error["type"], "error", "got: {error}");
				error
			}
		};
		let unknown = refusal(bench.bind_frame("engine-refused", "gemini")).await;
		assert_eq!(unknown["code"], "engine_unavailable");
		assert!(!is_engine_session("engine-refused"));

		// Nothing an engine would silently ignore is accepted.
		for (field, value) in [("max_cost", json!(1.0)), ("skills", json!(["review"]))] {
			let mut frame = bench.bind_frame("engine-refused", "claude");
			frame[field] = value;
			let error = refusal(frame).await;
			let message = error["message"].as_str().unwrap();
			assert!(message.contains("not available"), "got: {error}");
			assert!(!is_engine_session("engine-refused"));
		}

		// The id of one engine's session is no session of another.
		bench.bind("engine-refused", "claude").await;
		let other = refusal(bench.bind_frame("engine-refused", "codex")).await;
		assert_eq!(other["code"], "engine_failed", "got: {other}");
		let ours = refusal(json!({ "type": "session", "session_id": "engine-refused" })).await;
		assert!(
			ours["message"]
				.as_str()
				.unwrap()
				.contains("belongs to the engine 'claude'"),
			"got: {ours}"
		);

		send_json(
			&mut ws,
			json!({ "type": "session", "session_id": "engine-ours", "engine": "octomind" }),
		)
		.await;
		read_until(&mut ws, |frame| frame["type"] == "status").await;
		let ours = refusal(bench.bind_frame("engine-ours", "claude")).await;
		assert!(
			ours["message"]
				.as_str()
				.unwrap()
				.contains("belongs to the engine 'octomind'"),
			"got: {ours}"
		);
		for session in ["engine-refused", "engine-ours"] {
			crate::session::context::cleanup_session(&session.to_string());
		}
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn a_close_ends_the_program_and_keeps_the_conversation() {
		let bench = Bench::new().await;
		let (mut ws, _) = bench.bind("engine-close", "claude").await;
		say(&mut ws, "engine-close", "hi").await;
		turn(&mut ws).await;
		assert_eq!(bench.server.state.engine_sessions.programs.count(), 1);
		send_json(&mut ws, json!({ "type": "close", "session_id": "engine-close" })).await;
		let closed = read_until(&mut ws, |frame| frame["data"]["command_type"] == "close").await;
		assert_eq!(closed["data"]["was_loaded"], true, "got: {closed}");
		assert_eq!(bench.server.state.engine_sessions.programs.count(), 0);
		let (mut ws, _) = bench.bind("engine-close", "claude").await;
		say(&mut ws, "engine-close", "hi").await;
		assert_eq!(text(&turn(&mut ws).await), "Hello, prompt 2.");
		crate::session::context::cleanup_session(&"engine-close".to_string());
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn the_longest_idle_engine_makes_room_and_a_busy_one_stays() {
		let bench = Bench::new().await;
		let engine_sessions = &bench.server.state.engine_sessions;
		let mut clients = Vec::new();
		for (session, word) in [
			("engine-idle-1", "background"),
			("engine-idle-2", "hi"),
			("engine-idle-3", "hi"),
		] {
			let (mut ws, _) = bench.bind(session, "claude").await;
			say(&mut ws, session, word).await;
			turn(&mut ws).await;
			clients.push(ws);
		}
		// As if its background command never ended.
		if let Some(first) = engine_sessions.sessions.lock().await.get_mut("engine-idle-1") {
			first.live.as_mut().unwrap().background.running = true;
		}
		assert_eq!(engine_sessions.programs.count(), 3);
		engine_sessions.make_room(3).await;
		let running = |sessions: &HashMap<String, EngineSession>| {
			let mut running: Vec<String> = sessions
				.values()
				.filter(|session| session.live.is_some())
				.map(|session| session.session_id.clone())
				.collect();
			running.sort();
			running
		};
		assert_eq!(
			running(&*engine_sessions.sessions.lock().await),
			["engine-idle-1", "engine-idle-3"]
		);
		// A person may still answer it.
		let mut third = engine_sessions.take("engine-idle-3").await.unwrap();
		assert!(third.is_idle());
		let answered = Arc::new(tokio::sync::Notify::new());
		third.live.as_mut().unwrap().questions.spawn({
			let answered = Arc::clone(&answered);
			async move { answered.notified().await }
		});
		assert!(!third.is_idle());
		answered.notify_one();
		while !third.is_idle() {
			tokio::task::yield_now().await;
		}
		engine_sessions.put_back("engine-idle-3", third).await;
		// Ended or not, the conversation goes on.
		say(&mut clients[1], "engine-idle-2", "hi").await;
		assert_eq!(text(&turn(&mut clients[1]).await), "Hello, prompt 2.");
		for session in ["engine-idle-1", "engine-idle-2", "engine-idle-3"] {
			crate::session::context::cleanup_session(&session.to_string());
		}
	}
}

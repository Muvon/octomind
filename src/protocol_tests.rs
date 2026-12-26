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

// SessionMessage

#[test]
fn test_session_no_id_valid() {
	let json = r#"{"type":"session"}"#;
	let msg: ClientMessage = serde_json::from_str(json).unwrap();
	assert!(matches!(
		msg,
		ClientMessage::Session(SessionMessage { session_id: None, .. })
	));
	assert!(msg.validate().is_ok());
}

#[test]
fn test_session_with_id_valid() {
	let json = r#"{"type":"session","session_id":"my-feature-x"}"#;
	let msg: ClientMessage = serde_json::from_str(json).unwrap();
	assert!(matches!(
		msg,
		ClientMessage::Session(SessionMessage {
			session_id: Some(_),
			..
		})
	));
	assert!(msg.validate().is_ok());
}

#[test]
fn test_session_roundtrip() {
	let msg = ClientMessage::Session(SessionMessage {
		request_id: None,
		session_id: Some("my-session".to_string()),
		cwd: None,
		role: None,
		engine: None,
		resume: None,
		capabilities: Vec::new(),
		oauth_redirect_uri: None,
		max_cost: None,
		skills: Vec::new(),
	});
	let json = serde_json::to_string(&msg).unwrap();
	assert!(json.contains("\"type\":\"session\""));
	assert!(json.contains("my-session"));
	assert!(!json.contains("cwd"), "an absent cwd must not appear on the wire");
	assert!(!json.contains("resume"), "an absent resume must not appear on the wire");
}

#[test]
fn test_session_with_absolute_cwd_valid() {
	// A leading `/` is not absolute on Windows (no drive prefix) — use a real absolute path.
	let cwd = std::env::temp_dir().to_string_lossy().into_owned();
	let json = serde_json::json!({"type": "session", "session_id": "s1", "cwd": cwd}).to_string();
	let msg: ClientMessage = serde_json::from_str(&json).unwrap();
	assert!(matches!(
		&msg,
		ClientMessage::Session(SessionMessage { cwd: Some(c), .. }) if c == &cwd
	));
	assert!(msg.validate().is_ok());
}

#[test]
fn test_session_with_engine() {
	let json = r#"{"type":"session","session_id":"s1","engine":"claude"}"#;
	let msg: ClientMessage = serde_json::from_str(json).unwrap();
	assert!(matches!(
		&msg,
		ClientMessage::Session(SessionMessage { engine: Some(engine), .. }) if engine == "claude"
	));
	assert!(msg.validate().is_ok());
	assert_eq!(serde_json::to_string(&msg).unwrap(), json);
}

#[test]
fn test_coded_error() {
	let error = ServerMessage::coded_error("ran out".to_string(), Some("r1".to_string()), ENGINE_LIMIT_ERROR);
	assert_eq!(
		serde_json::to_value(&error).unwrap(),
		serde_json::json!({ "type": "error", "message": "ran out", "request_id": "r1", "code": "engine_limit" })
	);
}

#[test]
fn test_session_with_relative_cwd_invalid() {
	let json = r#"{"type":"session","session_id":"s1","cwd":"octos/blog"}"#;
	let msg: ClientMessage = serde_json::from_str(json).unwrap();
	assert_eq!(msg.validate().unwrap_err(), "cwd must be an absolute path");
}

// UserMessage

#[test]
fn test_message_valid() {
	let json = r#"{"type":"message","session_id":"sess_123","content":"Fix the bug"}"#;
	let msg: ClientMessage = serde_json::from_str(json).unwrap();
	assert!(msg.validate().is_ok());
	let ClientMessage::Message(message) = msg else {
		panic!("expected message frame");
	};
	assert!(message.attachments.is_empty());
}

#[test]
fn test_message_missing_session_id_fails_deserialize() {
	// session_id is a required (non-Option) field — serde rejects it
	let json = r#"{"type":"message","content":"Fix the bug"}"#;
	assert!(serde_json::from_str::<ClientMessage>(json).is_err());
}

#[test]
fn test_message_missing_content_fails_deserialize() {
	let json = r#"{"type":"message","session_id":"sess_123"}"#;
	assert!(serde_json::from_str::<ClientMessage>(json).is_err());
}

#[test]
fn test_message_empty_session_id_fails_validate() {
	let msg = ClientMessage::Message(UserMessage {
		request_id: None,
		session_id: "  ".to_string(),
		content: "Fix the bug".to_string(),
		attachments: Vec::new(),
	});
	assert!(msg.validate().is_err());
}

#[test]
fn test_message_empty_content_fails_validate() {
	let msg = ClientMessage::Message(UserMessage {
		request_id: None,
		session_id: "sess_123".to_string(),
		content: "  ".to_string(),
		attachments: Vec::new(),
	});
	assert!(msg.validate().is_err());
}

#[test]
fn test_message_content_too_large_fails_validate() {
	let msg = ClientMessage::Message(UserMessage {
		request_id: None,
		session_id: "sess_123".to_string(),
		content: "x".repeat(11 * 1024 * 1024),
		attachments: Vec::new(),
	});
	assert!(msg.validate().is_err());
}

#[test]
fn test_message_roundtrip() {
	let msg = ClientMessage::Message(UserMessage {
		request_id: None,
		session_id: "sess_123".to_string(),
		content: "Hello".to_string(),
		attachments: Vec::new(),
	});
	let json = serde_json::to_string(&msg).unwrap();
	assert_eq!(json, r#"{"type":"message","session_id":"sess_123","content":"Hello"}"#);
}

#[test]
fn test_message_with_attachment_and_empty_content_is_valid() {
	let json = r#"{"type":"message","session_id":"sess_123","content":"","attachments":[{"id":"AbCdEf0123456789GhIjKlMn","kind":"image","media_type":"image/png","name":"screenshot.png","size":1234}]}"#;
	let msg: ClientMessage = serde_json::from_str(json).unwrap();
	assert!(msg.validate().is_ok());
}

#[test]
fn test_unsafe_attachment_ids_are_rejected() {
	for id in [
		"../etc/passwd",
		"/absolute/path/to/file",
		"short",
		"AbCdEf0123456789GhIjKlM/",
	] {
		let msg = ClientMessage::Message(UserMessage {
			request_id: None,
			session_id: "sess_123".to_string(),
			content: String::new(),
			attachments: vec![Attachment {
				id: id.to_string(),
				kind: AttachmentKind::Image,
				media_type: "image/png".to_string(),
				name: "screenshot.png".to_string(),
				size: 1234,
			}],
		});
		assert!(msg.validate().is_err(), "unsafe id was accepted: {id}");
	}
}

// CommandMessage

#[test]
fn test_command_valid_no_args() {
	let json = r#"{"type":"command","session_id":"sess_123","command":"info"}"#;
	let msg: ClientMessage = serde_json::from_str(json).unwrap();
	assert!(msg.validate().is_ok());
	if let ClientMessage::Command(c) = msg {
		assert!(c.args.is_empty());
	}
}

#[test]
fn test_command_valid_with_args() {
	let json = r#"{"type":"command","session_id":"sess_123","command":"mcp","args":["list"]}"#;
	let msg: ClientMessage = serde_json::from_str(json).unwrap();
	assert!(msg.validate().is_ok());
	if let ClientMessage::Command(c) = msg {
		assert_eq!(c.args, vec!["list"]);
	}
}

#[test]
fn test_command_missing_session_id_fails_deserialize() {
	let json = r#"{"type":"command","command":"info"}"#;
	assert!(serde_json::from_str::<ClientMessage>(json).is_err());
}

#[test]
fn test_command_missing_command_fails_deserialize() {
	let json = r#"{"type":"command","session_id":"sess_123"}"#;
	assert!(serde_json::from_str::<ClientMessage>(json).is_err());
}

#[test]
fn test_command_empty_session_id_fails_validate() {
	let msg = ClientMessage::Command(CommandMessage {
		request_id: None,
		session_id: "  ".to_string(),
		command: "info".to_string(),
		args: vec![],
	});
	assert!(msg.validate().is_err());
}

#[test]
fn test_command_empty_command_fails_validate() {
	let msg = ClientMessage::Command(CommandMessage {
		request_id: None,
		session_id: "sess_123".to_string(),
		command: "  ".to_string(),
		args: vec![],
	});
	assert!(msg.validate().is_err());
}

#[test]
fn test_command_roundtrip() {
	let msg = ClientMessage::Command(CommandMessage {
		request_id: None,
		session_id: "sess_123".to_string(),
		command: "model".to_string(),
		args: vec!["openrouter:anthropic/claude-sonnet-4".to_string()],
	});
	let json = serde_json::to_string(&msg).unwrap();
	assert!(json.contains("\"type\":\"command\""));
	assert!(json.contains("\"command\":\"model\""));
	assert!(json.contains("sess_123"));
	// args omitted when empty, present when not
	assert!(json.contains("args"));
}

#[test]
fn test_command_args_omitted_when_empty() {
	let msg = ClientMessage::Command(CommandMessage {
		request_id: None,
		session_id: "sess_123".to_string(),
		command: "info".to_string(),
		args: vec![],
	});
	let json = serde_json::to_string(&msg).unwrap();
	assert!(!json.contains("\"args\""));
}

// ServerMessage

#[test]
fn test_server_message_assistant_serialization() {
	let msg = ServerMessage::Assistant(AssistantPayload {
		content: "Response".to_string(),
		session_id: "sess_123".to_string(),
		step: None,
	});
	let json = serde_json::to_string(&msg).unwrap();
	assert!(json.contains("\"type\":\"assistant\""));
	assert!(json.contains("Response"));
	assert!(json.contains("sess_123"));
}

#[test]
fn test_server_message_error_serialization() {
	let msg = ServerMessage::error("something went wrong".to_string());
	let json = serde_json::to_string(&msg).unwrap();
	assert!(json.contains("\"type\":\"error\""));
	assert!(json.contains("something went wrong"));
}

#[test]
fn test_request_id_validation_and_ack_serialization() {
	let msg: ClientMessage =
		serde_json::from_str(r#"{"type":"message","request_id":"req-1","session_id":"sess_123","content":"Hello"}"#)
			.unwrap();
	assert!(msg.validate().is_ok());
	assert_eq!(msg.request_id(), Some("req-1"));
	assert_eq!(msg.message_type(), "message");
	assert_eq!(msg.session_id(), Some("sess_123"));

	let ack = ServerMessage::ack(&msg);
	let json = serde_json::to_string(&ack).unwrap();
	assert!(json.contains("\"type\":\"ack\""));
	assert!(json.contains("\"request_id\":\"req-1\""));
	assert!(json.contains("\"message_type\":\"message\""));
	assert!(json.contains("\"session_id\":\"sess_123\""));
	assert!(json.contains("\"status\":\"received\""));
	assert!(!json.contains("capabilities"));
}

#[test]
fn test_session_ack_advertises_message_attachments() {
	let msg: ClientMessage =
		serde_json::from_str(r#"{"type":"session","request_id":"bind-1","session_id":"sess_123"}"#).unwrap();
	let ack = ServerMessage::ack(&msg);
	let json = serde_json::to_value(&ack).unwrap();
	let capabilities = json["capabilities"].as_array().unwrap();
	// The rest names the engines this machine has.
	let (engines, own): (Vec<&str>, Vec<&str>) = capabilities
		.iter()
		.map(|capability| capability.as_str().unwrap())
		.partition(|capability| capability.starts_with("engine_"));
	assert!(engines.iter().all(|engine| engine.ends_with("_v1")), "got: {engines:?}");
	assert_eq!(
		serde_json::json!(own),
		serde_json::json!([
			"message_attachments_v1",
			"session_control_v1",
			"run_events_v1",
			"stream_resume_v1",
			"elicitation_v1",
			"oauth_v1",
			"oauth_start_v1",
			"commands_v1",
			"observe_v1"
		])
	);
	for field in ["stream", "stream_seq", "resumed", "commands"] {
		assert!(
			json.get(field).is_none(),
			"{field} is filled in by the server once the session is bound: {json}"
		);
	}
}

#[test]
fn session_bind_parses_elicitation_capability() {
	let msg: ClientMessage =
		serde_json::from_str(r#"{"type":"session","session_id":"s","capabilities":["elicitation_v1"]}"#).unwrap();
	assert!(msg.validate().is_ok());
	let ClientMessage::Session(bind) = &msg else {
		panic!("expected a session bind: {msg:?}");
	};
	assert_eq!(bind.capabilities, vec![ELICITATION_CAPABILITY.to_string()]);

	let round_trip = serde_json::to_value(&msg).unwrap();
	assert_eq!(round_trip["capabilities"], serde_json::json!(["elicitation_v1"]));
}

#[test]
fn oauth_transport_is_explicitly_negotiated() {
	for (raw, valid) in [
		(r#"{"type":"session"}"#, true),
		(r#"{"type":"session","capabilities":["oauth_v1"]}"#, false),
		(
			r#"{"type":"session","oauth_redirect_uri":"https://octomind.run/oauth/callback"}"#,
			false,
		),
		(
			r#"{"type":"session","capabilities":["oauth_v1"],"oauth_redirect_uri":"https://octomind.run/oauth/callback"}"#,
			true,
		),
		(
			r#"{"type":"oauth_response","session_id":"s","id":"id","state":"s","code":"code"}"#,
			true,
		),
		(
			r#"{"type":"oauth_response","session_id":"s","id":"id","state":"s","error":"access_denied"}"#,
			true,
		),
		(
			r#"{"type":"oauth_start","session_id":"s","id":"id","server":"mcp","resource":"https://mcp.example.org/mcp"}"#,
			true,
		),
		(
			r#"{"type":"oauth_start","session_id":"s","id":"id","server":"mcp","resource":"file:///etc/passwd"}"#,
			false,
		),
		(
			r#"{"type":"oauth_start","session_id":"s","id":"id","server":"mcp","resource":"https://user:secret@mcp.example.org/mcp"}"#,
			false,
		),
		(
			r#"{"type":"oauth_start","session_id":"s","id":"not an id","server":"mcp","resource":"https://mcp.example.org/mcp"}"#,
			false,
		),
		(
			r#"{"type":"oauth_response","session_id":"s","id":"id","state":"s","code":"code","error":"access_denied"}"#,
			false,
		),
		(
			r#"{"type":"oauth_response","session_id":"s","id":"id","state":"s"}"#,
			false,
		),
	] {
		let message: ClientMessage = serde_json::from_str(raw).unwrap();
		assert_eq!(message.validate().is_ok(), valid, "{raw}");
	}
}

#[test]
fn elicitation_response_parses_and_validates() {
	let json =
		r#"{"type":"elicitation_response","session_id":"s","id":"e1","result":{"action":"accept","content":{"x":1}}}"#;
	let msg: ClientMessage = serde_json::from_str(json).unwrap();
	assert!(msg.validate().is_ok());
	let ClientMessage::ElicitationResponse(response) = &msg else {
		panic!("expected an elicitation response: {msg:?}");
	};
	assert_eq!(response.id, "e1");
	assert_eq!(response.session_id, "s");
	assert_eq!(msg.message_type(), "elicitation_response");
}

#[test]
fn elicitation_response_with_empty_id_is_invalid() {
	let json = r#"{"type":"elicitation_response","session_id":"s","id":"","result":{"action":"decline"}}"#;
	let msg: ClientMessage = serde_json::from_str(json).unwrap();
	assert!(msg.validate().is_err());
}

#[test]
fn elicitation_server_frame_carries_mcp_params() {
	let payload: ElicitationPayload = serde_json::from_value(serde_json::json!({
		"session_id": "s",
		"id": "e1",
		"server": "forms",
		"params": {
			"mode": "form",
			"message": "Pick one",
			"requestedSchema": {"type": "object", "properties": {"x": {"type": "integer"}}}
		}
	}))
	.unwrap();
	let json = serde_json::to_value(ServerMessage::Elicitation(payload)).unwrap();
	assert_eq!(json["type"], "elicitation");
	assert_eq!(json["id"], "e1");
	assert_eq!(json["server"], "forms");
	assert_eq!(json["params"]["mode"], "form");
	assert!(json["params"]["requestedSchema"].is_object(), "got: {json}");
	assert!(json.get("tool_id").is_none());
}

#[test]
fn session_bind_parses_and_validates_a_resume_point() {
	let msg: ClientMessage = serde_json::from_str(
		r#"{"type":"session","session_id":"sess_123","resume":{"stream":"9f2c4e1a7b3d5f60","after":41}}"#,
	)
	.unwrap();
	let ClientMessage::Session(bind) = &msg else {
		panic!("expected a session bind, got {msg:?}");
	};
	assert_eq!(
		bind.resume,
		Some(StreamResume {
			stream: "9f2c4e1a7b3d5f60".to_string(),
			after: 41,
		})
	);
	assert!(msg.validate().is_ok());

	let blank: ClientMessage = serde_json::from_str(r#"{"type":"session","resume":{"stream":" ","after":0}}"#).unwrap();
	assert_eq!(blank.validate().unwrap_err(), "resume.stream cannot be empty");

	assert!(
		serde_json::from_str::<ClientMessage>(r#"{"type":"session","resume":{"stream":"ab"}}"#).is_err(),
		"a resume names the point it resumes after"
	);
}

#[test]
fn test_empty_request_id_fails_validate() {
	let msg = ClientMessage::Command(CommandMessage {
		request_id: Some(" ".to_string()),
		session_id: "sess_123".to_string(),
		command: "info".to_string(),
		args: vec![],
	});
	assert!(msg.validate().is_err());
}

#[test]
fn test_error_for_request_serialization() {
	let msg = ServerMessage::error_for_request("content cannot be empty".to_string(), Some("req-2".to_string()));
	let json = serde_json::to_string(&msg).unwrap();
	assert!(json.contains("\"type\":\"error\""));
	assert!(json.contains("\"request_id\":\"req-2\""));
}

#[test]
fn test_server_message_status_serialization() {
	let msg = ServerMessage::status("Session created: foo".to_string(), Some("foo".to_string()));
	let json = serde_json::to_string(&msg).unwrap();
	assert!(json.contains("\"type\":\"status\""));
	assert!(json.contains("Session created: foo"));
	assert!(json.contains("\"session_id\":\"foo\""));
}

#[test]
fn test_server_message_status_no_session_id() {
	let msg = ServerMessage::status("Connected".to_string(), None);
	let json = serde_json::to_string(&msg).unwrap();
	assert!(json.contains("\"type\":\"status\""));
	assert!(!json.contains("session_id"));
}

#[test]
fn test_server_message_tool_use_serialization() {
	let msg = ServerMessage::ToolUse(ToolUsePayload {
		tool: "list_files".to_string(),
		tool_id: "call_abc".to_string(),
		server: "filesystem".to_string(),
		params: serde_json::json!({"directory": "src"}),
		session_id: "sess_123".to_string(),
	});
	let json = serde_json::to_string(&msg).unwrap();
	assert!(json.contains("\"type\":\"tool_use\""));
	assert!(json.contains("\"tool\":\"list_files\""));
	assert!(json.contains("\"server\":\"filesystem\""));
}

#[test]
fn test_server_message_tool_result_serialization() {
	let msg = ServerMessage::ToolResult(ToolResultPayload {
		tool: "list_files".to_string(),
		tool_id: "call_abc".to_string(),
		server: "filesystem".to_string(),
		content: "src/main.rs\nsrc/lib.rs".to_string(),
		success: true,
		session_id: "sess_123".to_string(),
	});
	let json = serde_json::to_string(&msg).unwrap();
	assert!(json.contains("\"type\":\"tool_result\""));
	assert!(json.contains("\"success\":true"));
}

#[test]
fn test_server_message_cost_serialization() {
	let msg = ServerMessage::Cost(CostPayload {
		session_tokens: 1234,
		session_cost: 0.0025,
		input_tokens: 1000,
		output_tokens: 200,
		cache_read_tokens: 30,
		cache_write_tokens: 4,
		reasoning_tokens: 0,
		aux_input_tokens: 0,
		aux_output_tokens: 0,
		aux_cost: 0.0,
		unpriced: false,
		supervisor_accounting: Default::default(),
		session_id: "sess_123".to_string(),
		pending_work: false,
		cancelled: false,
		end_reason: None,
		request_id: None,
	});
	let json = serde_json::to_value(&msg).unwrap();
	assert_eq!(json["type"], "cost");
	assert_eq!(json["session_tokens"], 1234);
	// Programs in the field read this frame: an idle turn's one keeps these fields and no others.
	let mut fields: Vec<&str> = json.as_object().unwrap().keys().map(String::as_str).collect();
	fields.sort_unstable();
	assert_eq!(
		fields,
		[
			"aux_cost",
			"aux_input_tokens",
			"aux_output_tokens",
			"cache_read_tokens",
			"cache_write_tokens",
			"input_tokens",
			"output_tokens",
			"reasoning_tokens",
			"session_cost",
			"session_id",
			"session_tokens",
			"supervisor_accounting",
			"type",
		]
	);
}

#[test]
fn cost_frame_says_when_delegated_work_will_stream_a_follow_up_turn() {
	let frame = ServerMessage::Cost(CostPayload {
		session_tokens: 10,
		session_cost: 0.08,
		input_tokens: 8,
		output_tokens: 2,
		cache_read_tokens: 0,
		cache_write_tokens: 0,
		reasoning_tokens: 0,
		aux_input_tokens: 0,
		aux_output_tokens: 0,
		aux_cost: 0.0,
		unpriced: false,
		supervisor_accounting: Default::default(),
		session_id: "sess_123".to_string(),
		pending_work: true,
		cancelled: false,
		end_reason: None,
		request_id: None,
	});
	let json = serde_json::to_value(&frame).unwrap();
	assert_eq!(json["pending_work"], true);

	// A frame from an agent that predates the flag reads as nothing pending, so a
	// driver keeps its one-turn behaviour against older machines.
	let old = r#"{"type":"cost","session_tokens":10,"session_cost":0.08,"input_tokens":8,"output_tokens":2,"cache_read_tokens":0,"cache_write_tokens":0,"reasoning_tokens":0,"session_id":"sess_123"}"#;
	match serde_json::from_str::<ServerMessage>(old).unwrap() {
		ServerMessage::Cost(cost) => assert!(!cost.pending_work && !cost.cancelled),
		other => panic!("expected a cost frame, got {other:?}"),
	}
}

#[test]
fn cancel_and_close_frames_parse_validate_and_ack_with_their_own_type() {
	for (frame, kind) in [
		(r#"{"type":"cancel","session_id":"s1","request_id":"r1"}"#, "cancel"),
		(r#"{"type":"close","session_id":"s1","request_id":"r1"}"#, "close"),
	] {
		let msg: ClientMessage = serde_json::from_str(frame).expect("frame parses");
		msg.validate().expect("frame is valid");
		assert_eq!(msg.message_type(), kind);
		assert_eq!(msg.session_id(), Some("s1"));
		assert_eq!(msg.request_id(), Some("r1"));
		let ack = serde_json::to_value(ServerMessage::ack(&msg)).unwrap();
		assert_eq!(ack["message_type"], kind);
		assert!(ack.get("capabilities").is_none(), "only binds carry capabilities");
	}

	for frame in [
		r#"{"type":"cancel","session_id":" "}"#,
		r#"{"type":"close","session_id":""}"#,
	] {
		let msg: ClientMessage = serde_json::from_str(frame).expect("frame parses");
		assert_eq!(msg.validate().unwrap_err(), "session_id cannot be empty", "{frame}");
	}
}

#[test]
fn session_id_that_is_a_path_is_rejected_on_every_frame() {
	for id in [
		"../outside",
		"..",
		".",
		"a/b",
		"a/",
		"./a",
		"/tmp/a",
		"..\\outside",
		"a\\b",
	] {
		for frame in [
			serde_json::json!({"type": "session", "session_id": id}),
			serde_json::json!({"type": "message", "session_id": id, "content": "hi"}),
			serde_json::json!({"type": "command", "session_id": id, "command": "help"}),
			serde_json::json!({"type": "cancel", "session_id": id}),
			serde_json::json!({"type": "close", "session_id": id}),
		] {
			let msg: ClientMessage = serde_json::from_value(frame.clone()).expect("frame parses");
			assert_eq!(
				msg.validate().unwrap_err(),
				"session_id must be a plain name, not a path",
				"{frame}"
			);
		}
	}
	for id in [
		"my-session",
		"261129-octomind-1706-25a5",
		"v1.2",
		"..a",
		"a..",
		"with space",
		"сессия",
	] {
		let msg: ClientMessage =
			serde_json::from_value(serde_json::json!({"type": "session", "session_id": id})).expect("frame parses");
		assert_eq!(msg.validate(), Ok(()), "{id}");
	}
}

#[test]
fn session_bind_carries_an_optional_role_that_must_not_be_blank() {
	let msg: ClientMessage =
		serde_json::from_str(r#"{"type":"session","session_id":"s","role":"octoweb:assistant"}"#).unwrap();
	match &msg {
		ClientMessage::Session(bind) => {
			assert_eq!(bind.role.as_deref(), Some("octoweb:assistant"))
		}
		other => panic!("expected a session bind, got {other:?}"),
	}
	msg.validate().expect("a named role is valid");

	let blank: ClientMessage = serde_json::from_str(r#"{"type":"session","role":"  "}"#).unwrap();
	assert_eq!(blank.validate().unwrap_err(), "role cannot be empty when provided");

	// Clients that predate the field send none; it serializes away when unset.
	let bare: ClientMessage = serde_json::from_str(r#"{"type":"session"}"#).unwrap();
	assert!(!serde_json::to_string(&bare).unwrap().contains("role"));
}

#[test]
fn cancelled_cost_frame_says_so() {
	let old = r#"{"type":"cost","session_tokens":1,"session_cost":0.0,"input_tokens":1,"output_tokens":0,"cache_read_tokens":0,"cache_write_tokens":0,"reasoning_tokens":0,"session_id":"s","cancelled":true}"#;
	match serde_json::from_str::<ServerMessage>(old).unwrap() {
		ServerMessage::Cost(cost) => {
			assert!(cost.cancelled);
			let json = serde_json::to_value(ServerMessage::Cost(cost)).unwrap();
			assert_eq!(json["cancelled"], true);
		}
		other => panic!("expected a cost frame, got {other:?}"),
	}
}

#[test]
fn test_server_message_skill_serialization_with_trigger() {
	let msg = ServerMessage::skill(
		"activate",
		"programming-rust",
		Some("file(Cargo.toml)".to_string()),
		"sess_123",
	);
	let json = serde_json::to_string(&msg).unwrap();
	assert!(json.contains("\"type\":\"skill\""));
	assert!(json.contains("\"action\":\"activate\""));
	assert!(json.contains("\"name\":\"programming-rust\""));
	assert!(json.contains("\"trigger\":\"file(Cargo.toml)\""));
}

#[test]
fn test_server_message_evolution_is_not_a_command_status() {
	let msg = ServerMessage::evolution(
		"promoted",
		"evo-1",
		"evolved-rust",
		"skill",
		"active",
		serde_json::json!({"project":"octomind","domain":"developer"}),
		"sess_123",
	);
	let value = serde_json::to_value(msg).unwrap();
	assert_eq!(value["type"], "evolution");
	assert_eq!(value["action"], "promoted");
	assert!(value.get("data").is_none());
}

#[test]
fn test_server_message_skill_serialization_without_trigger() {
	let msg = ServerMessage::skill("forget", "programming-rust", None, "sess_123");
	let json = serde_json::to_string(&msg).unwrap();
	assert!(json.contains("\"type\":\"skill\""));
	assert!(json.contains("\"action\":\"forget\""));
	assert!(!json.contains("trigger"));
}

#[test]
fn test_unknown_type_fails_deserialize() {
	let json = r#"{"type":"unknown","session_id":"sess_123"}"#;
	assert!(serde_json::from_str::<ClientMessage>(json).is_err());
}

#[test]
fn test_server_message_retry_is_its_own_non_terminal_frame() {
	let event = octolib::llm::RetryEvent {
		attempt: 2,
		max_retries: 3,
		delay: std::time::Duration::from_secs(60),
		reason: "HTTP 503".to_string(),
	};
	let value = serde_json::to_value(ServerMessage::retry(
		&event,
		"openrouter",
		"anthropic/claude-haiku-4.5",
		crate::providers::ModelPurpose::Supervisor,
		Some("sess_123".to_string()),
	))
	.unwrap();
	// Clients end a turn on `cost`, `error` and data-carrying `status`: a retry
	// notice must never reuse one of those types.
	assert_eq!(value["type"], "retry");
	assert_eq!(value["purpose"], "supervisor");
	assert_eq!(value["provider"], "openrouter");
	assert_eq!(value["model"], "anthropic/claude-haiku-4.5");
	assert_eq!(value["attempt"], 2);
	assert_eq!(value["max_retries"], 3);
	assert_eq!(value["delay_ms"], 60_000);
	assert_eq!(value["reason"], "HTTP 503");
	assert_eq!(
		value["message"],
		"Model request failed [supervisor, openrouter:anthropic/claude-haiku-4.5] (HTTP 503) — retrying in 60s, retry 2/3"
	);
	assert_eq!(value["session_id"], "sess_123");
	assert!(value.get("data").is_none());

	let roundtrip: ServerMessage = serde_json::from_value(value).unwrap();
	assert!(matches!(roundtrip, ServerMessage::Retry(p) if p.attempt == 2));
}

#[test]
fn test_server_message_retry_without_session_omits_it_and_rounds_sub_second_delays() {
	let event = octolib::llm::RetryEvent {
		attempt: 1,
		max_retries: 1,
		delay: std::time::Duration::from_millis(1500),
		reason: "connection error".to_string(),
	};
	let value = serde_json::to_value(ServerMessage::retry(
		&event,
		"octohub",
		"auto",
		crate::providers::ModelPurpose::Compression,
		None,
	))
	.unwrap();
	assert_eq!(value["purpose"], "compression");
	assert_eq!(value["provider"], "octohub");
	assert_eq!(value["model"], "auto");
	assert!(value.get("session_id").is_none());
	assert_eq!(value["delay_ms"], 1500);
	assert_eq!(
		value["message"],
		"Model request failed [compression, octohub:auto] (connection error) — retrying in 2s, retry 1/1"
	);
}

// ---- request_id size boundary ----

#[test]
fn request_id_longer_than_256_bytes_is_rejected() {
	let long_id = "x".repeat(257);
	let json = format!(r#"{{"type":"command","session_id":"s","command":"info","request_id":"{long_id}"}}"#);
	let msg: ClientMessage = serde_json::from_str(&json).expect("parse");
	let error = msg.validate().expect_err("257 bytes exceeds the documented maximum");
	assert!(error.contains("256"), "got: {error}");

	let exact = "x".repeat(256);
	let json = format!(r#"{{"type":"command","session_id":"s","command":"info","request_id":"{exact}"}}"#);
	let msg: ClientMessage = serde_json::from_str(&json).expect("parse");
	assert!(msg.validate().is_ok(), "exactly 256 bytes is the documented maximum");
}

// ---- command_status ----

#[test]
fn command_status_carries_data_so_clients_finalize_the_turn() {
	let message = ServerMessage::command_status(
		"Nothing to compress".to_string(),
		Some("s1".to_string()),
		serde_json::json!({"command_type": "done", "message": "Nothing to compress"}),
	);
	let value = serde_json::to_value(&message).expect("serialize");
	assert_eq!(value["type"], "status");
	assert_eq!(value["message"], "Nothing to compress");
	assert_eq!(value["session_id"], "s1");
	assert_eq!(
		value["data"]["command_type"], "done",
		"a data-carrying status is what distinguishes a finished command from the handshake ack"
	);
}

#[tokio::test]
#[serial_test::serial]
async fn info_status_and_cost_frames_carry_the_same_session_supervisor_usage() {
	crate::session::accounting::isolated(async {
		use crate::session::accounting::{self, record_call, CallKind};
		use crate::session::{
			chat::{
				response::session_cost_payload,
				session::{
					commands::{process_command, CommandResult},
					ChatSession,
				},
			},
			context::with_session_id,
		};
		accounting::take();
		let mut config: crate::config::Config =
			toml::from_str(&crate::config::template_with_assistant_role::template_with_assistant_role()).unwrap();
		with_session_id("ws-info-accounting".into(), async {
			let mut session = ChatSession::for_tests(Vec::new());
			session.session.info.name = "ws-info-accounting".into();
			record_call(CallKind::Condense, 123, 45, 6, 700, 0.125);
			let CommandResult::HandledWithOutput(output) = process_command(
				&mut session,
				"/info",
				&mut config,
				"assistant",
				tokio::sync::watch::channel(false).1,
			)
			.await
			.unwrap() else {
				panic!("info output");
			};
			let status = ServerMessage::Status(StatusPayload {
				message: "info".into(),
				session_id: Some("ws-info-accounting".into()),
				data: Some(output.to_json()),
			});
			let status = serde_json::to_value(status).unwrap();
			let cost = serde_json::to_value(ServerMessage::Cost(session_cost_payload(
				&mut session,
				"ws-info-accounting".into(),
			)))
			.unwrap();
			assert_eq!(status["data"]["supervisor_accounting"], cost["supervisor_accounting"]);
			assert_eq!(cost["supervisor_accounting"]["mechanics"]["condense"]["api_ms"], 700);
			assert_eq!(cost["aux_output_tokens"], 51);
			assert_eq!(cost["aux_cost"], 0.125);
		})
		.await;
	})
	.await;
}

#[test]
fn observe_parses_with_or_without_marks_and_needs_complete_marks() {
	let bare: ClientMessage = serde_json::from_str(r#"{"type":"observe"}"#).unwrap();
	bare.validate().expect("marks are optional");
	assert_eq!(bare.message_type(), "observe");
	assert_eq!(bare.session_id(), None);
	assert_eq!(bare.request_id(), None);

	let marked: ClientMessage =
		serde_json::from_str(r#"{"type":"observe","sessions":[{"session_id":"s1","stream":"abc","after":7}]}"#)
			.unwrap();
	marked.validate().expect("a complete mark is valid");
	let ClientMessage::Observe(observe) = &marked else {
		panic!("expected an observe frame: {marked:?}");
	};
	assert_eq!(
		observe.sessions,
		vec![ObserveMark {
			session_id: "s1".to_string(),
			resume: StreamResume {
				stream: "abc".to_string(),
				after: 7,
			},
		}]
	);

	let blank: ClientMessage =
		serde_json::from_str(r#"{"type":"observe","sessions":[{"session_id":"s1","stream":" ","after":0}]}"#).unwrap();
	assert_eq!(
		blank.validate().unwrap_err(),
		"observe marks need a session_id and a stream"
	);
}

#[cfg(feature = "server")]
#[test]
fn an_observed_frame_embeds_the_session_frame_untouched() {
	// Spacing and key order a re-serialization would normalize away.
	let frame = r#"{"stream_seq": 3,  "type":"assistant","content":"a \"quoted\" line"}"#;
	let envelope = observed_frame("s\"1", "abc", frame);
	assert!(envelope.contains(frame), "byte-identical: {envelope}");

	let parsed: Value = serde_json::from_str(&envelope).unwrap();
	assert_eq!(parsed["type"], "observed");
	assert_eq!(parsed["session_id"], "s\"1");
	assert_eq!(parsed["stream"], "abc");
	assert_eq!(parsed["frame"]["stream_seq"], 3);
}

#[test]
fn a_bind_accepts_a_positive_max_cost_and_skill_names_only() {
	let bind = |fields: &str| {
		let frame = format!(r#"{{"type":"session","session_id":"s"{fields}}}"#);
		serde_json::from_str::<ClientMessage>(&frame)
			.map_err(|e| e.to_string())
			.and_then(|message| message.validate().map(|()| message))
	};
	match bind(r#","max_cost":0.25,"skills":["review"]"#) {
		Ok(ClientMessage::Session(m)) => {
			assert_eq!(m.max_cost, Some(0.25));
			assert_eq!(m.skills, ["review"]);
		}
		other => panic!("{other:?}"),
	}
	match bind("") {
		Ok(ClientMessage::Session(m)) => assert!(m.max_cost.is_none() && m.skills.is_empty()),
		other => panic!("{other:?}"),
	}
	for malformed in [
		r#","max_cost":0"#,
		r#","max_cost":-1"#,
		r#","max_cost":"5""#,
		r#","skills":"review""#,
		r#","skills":[""]"#,
	] {
		assert!(bind(malformed).is_err(), "{malformed}");
	}
}

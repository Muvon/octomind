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

#[test]
fn test_model_purpose_contract_strings() {
	// These exact strings are a cross-repo CONTRACT: octohub routes by them
	// and the panel renders a picker per purpose. Renaming one silently
	// breaks purpose routing for every deployed CLI — this test is the tripwire.
	assert_eq!(MODEL_PURPOSE_HEADER, "X-Model-Purpose");
	assert_eq!(ModelPurpose::Main.as_str(), "main");
	assert_eq!(ModelPurpose::Compression.as_str(), "compression");
	assert_eq!(ModelPurpose::Supervisor.as_str(), "supervisor");
	// Untagged calls are MAIN traffic — session turns must never silently
	// become something a cheaper purpose route would catch.
	assert_eq!(ModelPurpose::default(), ModelPurpose::Main);
}

#[test]
fn test_thinking_block_conversion() {
	// Test that ThinkingBlock can be serialized to JSON and back
	let thinking_block = ThinkingBlock {
		content: "Test thinking content".to_string(),
		tokens: 42,
	};

	// Serialize to JSON (simulating storage in session)
	let json_value = serde_json::to_value(&thinking_block).expect("Failed to serialize");
	println!("Serialized: {}", json_value);

	// Deserialize back (simulating loading from session)
	let deserialized: ThinkingBlock = serde_json::from_value(json_value).expect("Failed to deserialize");
	println!("Deserialized: {:?}", deserialized);

	assert_eq!(deserialized.content, "Test thinking content");
	assert_eq!(deserialized.tokens, 42);
}

// ── convert_to_generic_tool_calls ──────────────────────────────

#[test]
fn test_generic_tool_calls_passthrough_unified_format() {
	let value = serde_json::json!([
		{ "id": "call_1", "name": "read", "arguments": {"path": "/x"} },
		{
			"id": "call_2",
			"name": "write",
			"arguments": {},
			"meta": {"origin": "test"}
		}
	]);
	let calls = convert_to_generic_tool_calls(&value).expect("unified format must pass through");
	assert_eq!(calls.len(), 2);
	assert_eq!(calls[0].id, "call_1");
	assert_eq!(calls[0].name, "read");
	assert_eq!(calls[0].arguments, serde_json::json!({"path": "/x"}));
	assert!(calls[0].meta.is_none());
	assert_eq!(
		calls[1].meta.as_ref().and_then(|m| m.get("origin")),
		Some(&serde_json::json!("test")),
		"meta must survive the passthrough"
	);
}

#[test]
fn test_openai_format_converts_with_parsed_arguments() {
	let value = serde_json::json!([
		{
			"id": "call_1",
			"type": "function",
			"function": {
				"name": "read",
				"arguments": "{\"path\": \"/x\"}"
			}
		}
	]);
	let calls = convert_to_generic_tool_calls(&value).expect("OpenAI format must convert");
	assert_eq!(calls.len(), 1);
	assert_eq!(calls[0].id, "call_1");
	assert_eq!(calls[0].name, "read");
	assert_eq!(calls[0].arguments, serde_json::json!({"path": "/x"}));
}

#[test]
fn test_openai_format_preserves_root_meta_when_present() {
	// WITH meta at the tool-call root → preserved verbatim, like the
	// unified branch
	let with_meta = serde_json::json!([
		{
			"id": "call_1",
			"type": "function",
			"function": {"name": "read", "arguments": "{}"},
			"meta": {"origin": "session"}
		}
	]);
	let calls = convert_to_generic_tool_calls(&with_meta).expect("OpenAI format with meta must convert");
	assert_eq!(calls.len(), 1);
	let expected_meta: serde_json::Map<String, serde_json::Value> =
		serde_json::from_value(with_meta[0]["meta"].clone()).unwrap();
	assert_eq!(calls[0].meta, Some(expected_meta));

	// WITHOUT meta → None
	let without_meta = serde_json::json!([
		{
			"id": "call_2",
			"type": "function",
			"function": {"name": "read", "arguments": "{}"}
		}
	]);
	let calls = convert_to_generic_tool_calls(&without_meta).expect("OpenAI format without meta must convert");
	assert!(calls[0].meta.is_none());
}

#[test]
fn test_openai_format_blank_arguments_become_empty_object() {
	for args in ["", "   "] {
		let value = serde_json::json!([
			{
				"id": "call_1",
				"type": "function",
				"function": {"name": "ping", "arguments": args}
			}
		]);
		let calls = convert_to_generic_tool_calls(&value).expect("blank arguments must convert to an empty object");
		assert_eq!(calls[0].arguments, serde_json::json!({}), "args = {args:?}");
	}
}

#[test]
fn test_openai_format_missing_function_errors() {
	let value = serde_json::json!([{ "id": "call_1", "type": "function" }]);
	let err = convert_to_generic_tool_calls(&value).expect_err("missing function must fail");
	match err {
		octolib::MessageError::MissingToolField { field } => {
			assert_eq!(field, "function", "unexpected field name: {field}")
		}
		other => panic!("expected MissingToolField, got {other:?}"),
	}
}

#[test]
fn test_openai_format_missing_id_name_or_arguments_errors() {
	let value = serde_json::json!([
		{
			"type": "function",
			"function": {"name": "read", "arguments": "{}"}
		}
	]);
	let err = convert_to_generic_tool_calls(&value).expect_err("missing id must fail");
	match err {
		octolib::MessageError::MissingToolField { field } => {
			assert_eq!(field, "function.{id|name|arguments}", "unexpected field name: {field}")
		}
		other => panic!("expected MissingToolField, got {other:?}"),
	}
}

#[test]
fn test_openai_format_invalid_json_arguments_error() {
	let value = serde_json::json!([
		{
			"id": "call_1",
			"type": "function",
			"function": {"name": "read", "arguments": "not json at all"}
		}
	]);
	let err = convert_to_generic_tool_calls(&value).expect_err("invalid JSON arguments must fail");
	assert!(
		matches!(err, octolib::MessageError::ToolCallsError(_)),
		"expected ToolCallsError, got {err:?}"
	);
}

#[test]
fn test_non_array_tool_calls_root_errors() {
	for value in [serde_json::json!({"foo": 1}), serde_json::json!("string")] {
		let err = convert_to_generic_tool_calls(&value).expect_err("non-array root must fail");
		match err {
			octolib::MessageError::MissingToolField { field } => assert_eq!(
				field, "tool_calls (root must be Vec<GenericToolCall> or OpenAI array)",
				"unexpected field name: {field}"
			),
			other => panic!("expected MissingToolField, got {other:?}"),
		}
	}
}

#[test]
fn test_empty_tool_calls_array_returns_empty_vec() {
	let calls = convert_to_generic_tool_calls(&serde_json::json!([])).expect("empty array is valid unified format");
	assert!(calls.is_empty());
}

// ── convert_message_to_octolib ─────────────────────────────────

fn msg(role: &str, content: &str) -> Message {
	Message {
		role: role.to_string(),
		content: content.to_string(),
		timestamp: 1_700_000_000,
		cached: false,
		cache_ttl: None,
		tool_call_id: None,
		name: None,
		tool_calls: None,
		provider_items: None,
		images: None,
		videos: None,
		thinking: None,
		id: None,
		script_calls: Vec::new(),
		tool_result_status: None,
	}
}

#[test]
fn test_convert_preserves_role_content_and_timestamp() {
	for role in ["user", "assistant", "system"] {
		let converted =
			convert_message_to_octolib(&msg(role, "hello")).unwrap_or_else(|e| panic!("{role} must convert: {e:?}"));
		assert_eq!(converted.role, role);
		assert_eq!(converted.content, "hello");
		assert_eq!(converted.timestamp, 1_700_000_000);
	}
}

#[test]
fn test_convert_tool_message_requires_call_id_and_name() {
	let missing_id = Message {
		name: Some("tool_a".to_string()),
		..msg("tool", "result")
	};
	let err = convert_message_to_octolib(&missing_id).expect_err("tool message without tool_call_id must fail");
	match err {
		octolib::MessageError::MissingToolField { field } => {
			assert_eq!(field, "tool_call_id")
		}
		other => panic!("expected MissingToolField, got {other:?}"),
	}

	let missing_name = Message {
		tool_call_id: Some("call_1".to_string()),
		..msg("tool", "result")
	};
	let err = convert_message_to_octolib(&missing_name).expect_err("tool message without name must fail");
	match err {
		octolib::MessageError::MissingToolField { field } => {
			assert_eq!(field, "name")
		}
		other => panic!("expected MissingToolField, got {other:?}"),
	}
}

#[test]
fn test_convert_complete_tool_message() {
	let message = Message {
		tool_call_id: Some("call_1".to_string()),
		name: Some("tool_a".to_string()),
		..msg("tool", "result")
	};
	let converted = convert_message_to_octolib(&message).expect("complete tool message must convert");
	assert_eq!(converted.role, "tool");
	assert_eq!(converted.tool_call_id.as_deref(), Some("call_1"));
	assert_eq!(converted.name.as_deref(), Some("tool_a"));
}

#[test]
fn test_convert_rejects_invalid_role() {
	let err = convert_message_to_octolib(&msg("bogus", "x")).expect_err("unknown role must fail");
	match err {
		octolib::MessageError::InvalidRole { role } => assert_eq!(role, "bogus"),
		other => panic!("expected InvalidRole, got {other:?}"),
	}
}

#[test]
fn test_convert_assistant_tool_calls_become_generic() {
	let message = Message {
		tool_calls: Some(serde_json::json!([
			{
				"id": "call_9",
				"type": "function",
				"function": {
					"name": "shell",
					"arguments": "{\"cmd\": \"ls\"}"
				}
			}
		])),
		..msg("assistant", "")
	};
	let converted = convert_message_to_octolib(&message).expect("assistant with tool calls must convert");
	let raw = converted.tool_calls.expect("tool_calls must be set");
	let calls: Vec<octolib::llm::GenericToolCall> =
		serde_json::from_value(raw).expect("stored tool_calls must be unified GenericToolCall JSON");
	assert_eq!(calls.len(), 1);
	assert_eq!(calls[0].name, "shell");
	assert_eq!(calls[0].arguments, serde_json::json!({"cmd": "ls"}));
}

#[test]
fn test_convert_assistant_malformed_tool_calls_fail() {
	let message = Message {
		tool_calls: Some(serde_json::json!({"bad": 1})),
		..msg("assistant", "")
	};
	assert!(
		convert_message_to_octolib(&message).is_err(),
		"malformed tool_calls must fail the request, not panic"
	);
}

#[test]
fn test_convert_cache_marker_and_ttl() {
	let cached = Message {
		cached: true,
		cache_ttl: Some("5m".to_string()),
		..msg("system", "sysprompt")
	};
	let converted = convert_message_to_octolib(&cached).expect("cached message must convert");
	assert!(converted.cached, "cache marker must survive");
	assert_eq!(converted.cache_ttl.as_deref(), Some("5m"));

	// TTL without the cache marker is ignored — only cached messages carry it.
	let uncached = Message {
		cache_ttl: Some("5m".to_string()),
		..msg("system", "sysprompt")
	};
	let converted = convert_message_to_octolib(&uncached).expect("uncached message must convert");
	assert!(!converted.cached);
	assert_eq!(converted.cache_ttl, None, "TTL must not apply without the marker");
}

#[test]
fn test_convert_message_id_propagates() {
	let message = Message {
		id: Some("resp_123".to_string()),
		..msg("assistant", "hi")
	};
	let converted = convert_message_to_octolib(&message).expect("must convert");
	assert_eq!(converted.id.as_deref(), Some("resp_123"));
}

#[test]
fn test_convert_valid_thinking_json_becomes_block() {
	let message = Message {
		thinking: Some(serde_json::json!({"content": "let me think", "tokens": 7})),
		..msg("assistant", "answer")
	};
	let converted = convert_message_to_octolib(&message).expect("must convert");
	let thinking = converted.thinking.expect("thinking must be set");
	assert_eq!(thinking.content, "let me think");
	assert_eq!(thinking.tokens, 7);
}

#[test]
fn test_convert_invalid_thinking_json_is_dropped_not_fatal() {
	let message = Message {
		thinking: Some(serde_json::json!("not a thinking block")),
		..msg("assistant", "answer")
	};
	let converted = convert_message_to_octolib(&message).expect("invalid thinking must not fail the conversion");
	assert!(converted.thinking.is_none(), "invalid thinking must be dropped");
}

#[test]
fn test_convert_images_and_videos() {
	let message = Message {
		images: Some(vec![crate::session::image::ImageAttachment {
			data: crate::session::image::ImageData::Base64("aGVsbG8=".to_string()),
			media_type: "image/png".to_string(),
			source_type: crate::session::image::SourceType::File(std::path::PathBuf::from("/tmp/x.png")),
			dimensions: Some((800, 600)),
			size_bytes: Some(1024),
		}]),
		videos: Some(vec![crate::session::video::VideoAttachment {
			data: crate::session::video::VideoData::Url("https://example.test/v.mp4".to_string()),
			media_type: "video/mp4".to_string(),
			source_type: crate::session::video::SourceType::Url,
			dimensions: None,
			size_bytes: None,
			duration_secs: Some(1.5),
		}]),
		..msg("user", "look")
	};
	let converted = convert_message_to_octolib(&message).expect("must convert");

	let images = converted.images.expect("images must convert");
	assert_eq!(images.len(), 1);
	assert_eq!(images[0].media_type, "image/png");
	assert_eq!(images[0].dimensions, Some((800, 600)));
	assert_eq!(images[0].size_bytes, Some(1024));
	assert!(matches!(
		&images[0].data,
		octolib::llm::ImageData::Base64(b) if b == "aGVsbG8="
	));
	assert!(matches!(
		&images[0].source_type,
		octolib::llm::SourceType::File(p) if p == &std::path::PathBuf::from("/tmp/x.png")
	));

	let videos = converted.videos.expect("videos must convert");
	assert_eq!(videos.len(), 1);
	assert_eq!(videos[0].media_type, "video/mp4");
	assert_eq!(videos[0].duration_secs, Some(1.5));
	assert!(matches!(
		&videos[0].data,
		octolib::llm::VideoData::Url(u) if u == "https://example.test/v.mp4"
	));
	assert!(matches!(videos[0].source_type, octolib::llm::SourceType::Url));
}

// ── convert_response_from_octolib ──────────────────────────────

fn octolib_response(tool_calls: Option<Vec<octolib::llm::ToolCall>>) -> octolib::llm::ProviderResponse {
	octolib::llm::ProviderResponse {
		content: "done".to_string(),
		thinking: Some(ThinkingBlock::with_tokens("reasoning", 12)),
		exchange: ProviderExchange::new(serde_json::json!({"q": 1}), serde_json::json!({"a": 2}), None, "test"),
		tool_calls,
		finish_reason: Some("stop".to_string()),
		structured_output: Some(serde_json::json!({"ok": true})),
		id: Some("resp_1".to_string()),
	}
}

#[test]
fn test_convert_response_maps_tool_calls_to_mcp_format() {
	let response = octolib_response(Some(vec![octolib::llm::ToolCall {
		id: "call_1".to_string(),
		name: "read".to_string(),
		arguments: serde_json::json!({"path": "/x"}),
	}]));
	let converted = convert_response_from_octolib(response);
	let calls = converted.tool_calls.expect("tool calls must map");
	assert_eq!(calls.len(), 1);
	assert_eq!(calls[0].tool_name, "read");
	assert_eq!(calls[0].tool_id, "call_1");
	assert_eq!(calls[0].parameters, serde_json::json!({"path": "/x"}));
}

#[test]
fn test_convert_response_passes_fields_through() {
	let converted = convert_response_from_octolib(octolib_response(None));
	assert_eq!(converted.content, "done");
	assert!(converted.tool_calls.is_none());
	assert_eq!(converted.finish_reason.as_deref(), Some("stop"));
	assert_eq!(converted.response_id.as_deref(), Some("resp_1"));
	assert_eq!(converted.structured_output, Some(serde_json::json!({"ok": true})));
	assert_eq!(converted.thinking.as_ref().expect("thinking").tokens, 12);
	assert_eq!(converted.exchange.provider, "test");
}

// ── ChatCompletionParams::to_octolib_params ────────────────────

fn test_config() -> Config {
	let mut config: Config =
		toml::from_str(&crate::config::template_with_assistant_role::template_with_assistant_role())
			.expect("parse default config template");
	// Keep the conversion offline: no MCP servers → no tool fetching.
	config.mcp.servers.clear();
	config
}

#[tokio::test]
async fn test_octolib_params_defaults_and_passthrough() {
	let config = test_config();
	let messages = vec![msg("user", "hi")];
	let params = ChatCompletionParams::new(&messages, "test-model", 1234, &config);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");

	assert_eq!(octo.model, "test-model");
	assert_eq!(octo.max_tokens, 1234);
	// Defaults come from the config template: max_retries=1, retry_timeout=30s.
	assert_eq!(octo.max_retries, 1);
	assert_eq!(octo.retry_timeout, std::time::Duration::from_secs(30));
	assert_eq!(octo.request_timeout, Some(std::time::Duration::from_secs(300)));
	assert!(octo.use_long_cache, "long cache is always enabled");
	assert!(octo.tools.is_none(), "no MCP servers → no tools attached");
	assert_eq!(octo.messages.len(), 1);
	assert_eq!(octo.messages[0].timestamp, 1_700_000_000);
}

#[tokio::test]
async fn test_octolib_params_pass_through_freeform_tool_parameter() {
	use crate::config::McpServerConfig;
	use crate::session::context::{
		cleanup_session, enable_dynamic_server_for_session, register_dynamic_server_for_session, with_session_id,
	};

	let mut config = test_config();
	config.mcp.code_mode = true;
	config
		.mcp
		.servers
		.push(McpServerConfig::builtin("orchestration", 30, vec![]));
	let session_id = format!("freeform-tool-{}", uuid::Uuid::new_v4());
	// A session id with no recorded mode is read-only, which hides the tools this test needs.
	crate::session::context::set_session_mode(&session_id, Default::default());
	with_session_id(session_id.clone(), async {
		let server_name = "freeform-test-files";
		let server = McpServerConfig::http(server_name, "http://127.0.0.1:1", 30, vec![]);
		register_dynamic_server_for_session(&session_id, server);
		assert!(enable_dynamic_server_for_session(
			&session_id,
			server_name,
			vec![crate::mcp::McpFunction {
				name: "freeform_test_read".to_string(),
				description: "Read a file.".to_string(),
				parameters: serde_json::json!({"type": "object"}),
				freeform: None,
				annotations: None,
			}],
		));

		let messages = vec![msg("user", "hi")];
		let params = ChatCompletionParams::new(&messages, "m", 10, &config)
			.to_octolib_params("openai")
			.await
			.expect("conversion succeeds");
		let tools = params.tools.expect("MCP tools attached");
		let code = tools
			.iter()
			.find(|tool| tool.name == "code")
			.expect("code tool attached");
		let monitor = tools
			.iter()
			.find(|tool| tool.name == "monitor")
			.expect("monitor attached");
		assert_eq!(code.freeform.as_deref(), Some("script"));
		assert_eq!(monitor.freeform, None);
	})
	.await;
	cleanup_session(&session_id);
}

#[tokio::test]
async fn test_octolib_params_carry_provider_items() {
	let config = test_config();
	let items = serde_json::json!([
		{"type": "reasoning", "id": "rs_1", "encrypted_content": "opaque", "summary": []},
		{"type": "message", "role": "assistant", "phase": "final_answer", "content": [{"type": "output_text", "text": "done"}]}
	]);
	let mut assistant = msg("assistant", "done");
	assistant.provider_items = Some(items.clone());
	let messages = vec![msg("user", "go"), assistant, msg("user", "again")];

	let params = ChatCompletionParams::new(&messages, "m", 10, &config);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");

	assert_eq!(octo.messages[1].provider_items.as_ref(), Some(&items));
}

#[tokio::test]
async fn test_octolib_params_builder_overrides() {
	let config = test_config();
	let messages = vec![msg("user", "hi")];
	let params = ChatCompletionParams::new(&messages, "m", 10, &config).with_max_retries(7);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	assert_eq!(octo.max_retries, 7);
}

#[tokio::test]
async fn test_octolib_params_key_prompt_cache_by_session() {
	let config = test_config();
	let messages = vec![msg("user", "hi")];
	let params = ChatCompletionParams::new(&messages, "m", 10, &config);
	let outside = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	assert_eq!(outside.prompt_cache_key, None);
	let inside = crate::session::context::with_session_id("s-1".to_string(), async {
		params
			.to_octolib_params("test-provider")
			.await
			.expect("conversion succeeds")
	})
	.await;
	assert_eq!(inside.prompt_cache_key.as_deref(), Some("s-1"));
}

#[tokio::test]
async fn test_octolib_params_cached_system_message_gets_one_hour_ttl() {
	let config = test_config();
	let messages = vec![
		Message {
			cached: true,
			..msg("system", "sysprompt")
		},
		msg("user", "hi"),
	];
	let params = ChatCompletionParams::new(&messages, "m", 10, &config);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	assert_eq!(octo.messages[0].role, "system");
	assert!(octo.messages[0].cached);
	assert_eq!(octo.messages[0].cache_ttl.as_deref(), Some("1h"));
}

#[tokio::test]
async fn test_octolib_params_appends_synthetic_user_after_assistant() {
	let config = test_config();
	let messages = vec![msg("user", "hi"), msg("assistant", "hello")];
	let params = ChatCompletionParams::new(&messages, "m", 10, &config);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	assert_eq!(octo.messages.len(), 3, "synthetic continuation must be appended");
	let last = octo.messages.last().expect("non-empty");
	assert_eq!(last.role, "user");
	assert_eq!(last.content, "Please continue.");
}

#[tokio::test]
async fn test_octolib_params_no_synthetic_user_after_user_message() {
	let config = test_config();
	let messages = vec![
		Message {
			cached: true,
			..msg("system", "sysprompt")
		},
		msg("user", "hi"),
	];
	let params = ChatCompletionParams::new(&messages, "m", 10, &config);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	assert_eq!(octo.messages.len(), 2, "no synthetic message expected");
	assert_eq!(octo.messages.last().expect("non-empty").role, "user");
}

#[tokio::test]
async fn test_octolib_params_system_only_messages_get_no_synthetic_user() {
	let config = test_config();
	let messages = vec![msg("system", "sysprompt")];
	let params = ChatCompletionParams::new(&messages, "m", 10, &config);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	assert_eq!(octo.messages.len(), 1, "no non-system message → no synthetic append");
}

#[tokio::test]
async fn test_octolib_params_purpose_header_sent_on_every_request() {
	let config = test_config();
	let messages = vec![msg("user", "hi")];

	let params = ChatCompletionParams::new(&messages, "m", 10, &config);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	assert_eq!(
		octo.extra_headers.as_ref().and_then(|h| h.get(MODEL_PURPOSE_HEADER)),
		Some(&"main".to_string()),
		"untagged calls are MAIN traffic"
	);

	let params = ChatCompletionParams::new(&messages, "m", 10, &config).with_purpose(ModelPurpose::Compression);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	assert_eq!(
		octo.extra_headers.as_ref().and_then(|h| h.get(MODEL_PURPOSE_HEADER)),
		Some(&"compression".to_string())
	);
}

#[tokio::test]
async fn test_octolib_params_reasoning_effort_override_beats_config() {
	let config = test_config();
	let messages = vec![msg("user", "hi")];

	let params = ChatCompletionParams::new(&messages, "m", 10, &config);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	// Config template default is "medium".
	assert_eq!(octo.reasoning_effort, Some(octolib::llm::ReasoningEffort::Medium));

	let params = ChatCompletionParams::new(&messages, "m", 10, &config)
		.with_reasoning_effort(crate::config::ReasoningEffortConfig::High);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	assert_eq!(octo.reasoning_effort, Some(octolib::llm::ReasoningEffort::High));
}

#[tokio::test]
async fn test_octolib_params_schema_becomes_strict_structured_output() {
	let config = test_config();
	let messages = vec![msg("user", "hi")];
	let schema = serde_json::json!({
		"type": "object",
		"properties": {"answer": {"type": "string"}},
		"required": ["answer"]
	});
	let params = ChatCompletionParams::new(&messages, "m", 10, &config).with_schema(schema.clone());
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	let rf = octo.response_format.expect("schema must set response_format");
	assert!(matches!(rf.format, octolib::llm::OutputFormat::JsonSchema));
	assert!(matches!(rf.mode, octolib::llm::ResponseMode::Strict));
	assert_eq!(rf.schema, Some(schema));
}

#[tokio::test]
async fn test_octolib_params_zero_request_timeout_disables_deadline() {
	let mut config = test_config();
	config.request_timeout_seconds = 0;
	let messages = vec![msg("user", "hi")];
	let params = ChatCompletionParams::new(&messages, "m", 10, &config);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	assert_eq!(octo.request_timeout, None, "0 must mean no per-request timeout");
}

#[tokio::test]
async fn test_octolib_params_cancellation_token_attached() {
	let config = test_config();
	let messages = vec![msg("user", "hi")];
	let (_tx, rx) = watch::channel(false);
	let params = ChatCompletionParams::new(&messages, "m", 10, &config).with_cancellation_token(rx);
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	assert!(octo.cancellation_token.is_some(), "token must be forwarded");
}

#[tokio::test]
#[serial_test::serial]
async fn test_octolib_params_retry_observer_reaches_the_session_that_built_the_call() {
	let config = test_config();
	let messages = vec![msg("user", "hi")];
	let sid = "providers-retry-notice".to_string();
	let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
	crate::mcp::process::set_notification_sender(Some(sid.clone()), tx);
	for (purpose, provider, model) in [
		(ModelPurpose::Main, "openai", "gpt-4"),
		(ModelPurpose::Supervisor, "openrouter", "anthropic/claude-haiku-4.5"),
		(ModelPurpose::Compression, "octohub", "auto"),
	] {
		let octo = crate::session::context::with_session_id(sid.clone(), async {
			ChatCompletionParams::new(&messages, model, 10, &config)
				.with_purpose(purpose)
				.to_octolib_params(provider)
				.await
				.expect("conversion succeeds")
		})
		.await;

		// The callback runs outside the session scope and must retain the call's identity.
		let observer = octo.retry_observer.expect("every provider call observes its retries");
		observer.notify(&octolib::llm::RetryEvent {
			attempt: 1,
			max_retries: 3,
			delay: std::time::Duration::from_secs(30),
			reason: "HTTP 503".to_string(),
		});

		match rx.try_recv().expect("the session's sender receives the notice") {
			crate::protocol::ServerMessage::Retry(p) => {
				assert_eq!(p.session_id.as_deref(), Some(sid.as_str()));
				assert_eq!(p.purpose, purpose);
				assert_eq!(p.provider, provider);
				assert_eq!(p.model, model);
				assert_eq!(p.reason, "HTTP 503");
				assert_eq!(p.delay_ms, 30_000);
			}
			other => panic!("expected a retry frame, got {other:?}"),
		}
	}
	crate::mcp::process::clear_notification_sender(Some(sid));
}

#[tokio::test]
async fn test_octolib_params_without_tools_keeps_tools_empty() {
	let config = test_config();
	let messages = vec![msg("user", "hi")];
	let params = ChatCompletionParams::new(&messages, "m", 10, &config).without_tools();
	let octo = params
		.to_octolib_params("test-provider")
		.await
		.expect("conversion succeeds");
	assert!(octo.tools.is_none(), "text-only calls must not attach tools");
}

#[tokio::test]
async fn test_octolib_params_without_vision_strips_prompt_and_tool_images() {
	let config = test_config();
	let image = crate::session::image::ImageAttachment {
		data: crate::session::image::ImageData::Base64("aW1hZ2U=".into()),
		media_type: "image/png".into(),
		source_type: crate::session::image::SourceType::Url,
		dimensions: None,
		size_bytes: None,
	};
	let messages = vec![
		Message {
			images: Some(vec![image.clone()]),
			..msg("user", "look")
		},
		Message {
			tool_call_id: Some("call-image".into()),
			name: Some("screenshot".into()),
			images: Some(vec![image]),
			..msg("tool", "shot")
		},
	];
	for vision in [true, false] {
		let octo = ChatCompletionParams::new(&messages, "m", 10, &config)
			.with_vision(vision)
			.to_octolib_params("test-provider")
			.await
			.expect("conversion succeeds");
		assert_eq!(octo.messages.len(), 2);
		for message in &octo.messages {
			assert_eq!(
				message.images.is_some(),
				vision,
				"{} images with vision={vision}",
				message.role
			);
		}
	}
}

#[test]
fn tool_and_prompt_images_convert_without_losing_payload_or_association() {
	for role in ["tool", "user"] {
		for content in ["screenshot", ""] {
			let message = Message {
				tool_call_id: (role == "tool").then(|| "call-image".into()),
				name: (role == "tool").then(|| "screenshot".into()),
				images: Some(vec![crate::session::image::ImageAttachment {
					data: crate::session::image::ImageData::Base64("aW1hZ2U=".into()),
					media_type: "image/png".into(),
					source_type: crate::session::image::SourceType::Url,
					dimensions: None,
					size_bytes: None,
				}]),
				..msg(role, content)
			};
			let converted = convert_message_to_octolib(&message).unwrap();
			assert_eq!(converted.role, role);
			assert_eq!(converted.content, content);
			assert_eq!(converted.tool_call_id, message.tool_call_id);
			assert_eq!(converted.name, message.name);
			let images = converted.images.unwrap();
			assert_eq!(images.len(), 1);
			assert_eq!(images[0].media_type, "image/png");
			assert!(matches!(&images[0].data, octolib::llm::ImageData::Base64(data) if data == "aW1hZ2U="));
		}
	}
}

#[tokio::test]
async fn chatgpt_uses_websockets_and_other_providers_keep_http() {
	let config = test_config();
	let messages = vec![msg("user", "hello")];
	for (provider, expected) in [
		("chatgpt", octolib::ChatGptTransport::WebSocket),
		("openai", octolib::ChatGptTransport::Http),
		("anthropic", octolib::ChatGptTransport::Http),
	] {
		let params = ChatCompletionParams::new(&messages, "model", 10, &config)
			.to_octolib_params(provider)
			.await
			.expect("conversion succeeds");
		assert_eq!(params.chatgpt_transport, expected, "{provider}");
	}
}

#[tokio::test]
async fn request_transport_applies_to_octohub_and_chatgpt_only() {
	use crate::config::RequestTransportConfig;

	let mut config = test_config();
	let messages = vec![msg("user", "hello")];
	for configured in [RequestTransportConfig::WebSocket, RequestTransportConfig::Http] {
		config.request_transport = configured;
		for provider in ["octohub", "chatgpt", "openai", "anthropic"] {
			let params = ChatCompletionParams::new(&messages, "auto", 10, &config)
				.to_octolib_params(provider)
				.await
				.expect("conversion succeeds");
			assert_eq!(
				params.octohub_transport,
				if provider == "octohub" {
					configured.to_octohub()
				} else {
					octolib::OctoHubTransport::Http
				},
				"{provider} with {configured:?}"
			);
			assert_eq!(
				params.chatgpt_transport,
				if provider == "chatgpt" {
					configured.to_chatgpt()
				} else {
					octolib::ChatGptTransport::Http
				},
				"{provider} with {configured:?}"
			);
		}
	}
}

#[test]
fn request_transport_builder_overrides_the_config_default() {
	use crate::config::RequestTransportConfig;

	let config = test_config();
	let messages = vec![msg("user", "hello")];
	let params = ChatCompletionParams::new(&messages, "auto", 10, &config);
	assert_eq!(params.request_transport, RequestTransportConfig::WebSocket);
	assert_eq!(
		params
			.with_request_transport(RequestTransportConfig::Http)
			.request_transport,
		RequestTransportConfig::Http
	);
}

#[tokio::test]
async fn request_transport_preserves_session_purpose_cancellation_and_retry_metadata() {
	use crate::config::RequestTransportConfig;

	let mut config = test_config();
	let messages = vec![msg("user", "hello")];
	for transport in [RequestTransportConfig::WebSocket, RequestTransportConfig::Http] {
		config.request_transport = transport;
		for purpose in [ModelPurpose::Main, ModelPurpose::Supervisor, ModelPurpose::Compression] {
			let (cancel, token) = watch::channel(false);
			let mut params = crate::session::context::with_session_id("octohub-session".to_string(), async {
				ChatCompletionParams::new(&messages, "auto", 10, &config)
					.with_purpose(purpose)
					.with_cancellation_token(token)
					.to_octolib_params("octohub")
					.await
					.expect("conversion succeeds")
			})
			.await;
			assert_eq!(params.prompt_cache_key.as_deref(), Some("octohub-session"));
			assert_eq!(
				params.extra_headers.as_ref().unwrap()[MODEL_PURPOSE_HEADER],
				purpose.as_str()
			);
			assert!(params.retry_observer.is_some());
			assert_eq!(params.max_retries, config.max_retries);
			assert_eq!(
				params.retry_timeout,
				std::time::Duration::from_secs(config.retry_timeout)
			);
			assert_eq!(
				params.request_timeout,
				Some(std::time::Duration::from_secs(config.request_timeout_seconds))
			);
			let token = params.cancellation_token.as_mut().expect("cancellation forwarded");
			assert!(!*token.borrow());
			cancel.send(true).unwrap();
			token.changed().await.unwrap();
			assert!(*token.borrow());
		}
	}
}

#[tokio::test]
async fn stream_timeout_defaults_disabled_and_is_independent_of_request_deadline() {
	let mut config = test_config();
	assert_eq!(config.stream_timeout_seconds, 0);
	let messages = vec![msg("user", "hi")];
	for (total, idle) in [(300, 0), (600, 100), (0, 100)] {
		config.request_timeout_seconds = total;
		config.stream_timeout_seconds = idle;
		for provider in ["chatgpt", "alibaba"] {
			let params = ChatCompletionParams::new(&messages, "m", 10, &config);
			let octo = params.to_octolib_params(provider).await.unwrap();
			assert_eq!(
				octo.request_timeout,
				(total != 0).then(|| std::time::Duration::from_secs(total))
			);
			assert_eq!(
				octo.stream_timeout,
				(idle != 0).then(|| std::time::Duration::from_secs(idle))
			);
		}
	}
}

// ── Async tool results in the transcript ──────────────────────

use octolib::llm::ToolResultStatus as Status;

/// An assistant response that calls the `(id, tool)` pairs and says nothing.
fn calls(calls: &[(&str, &str)]) -> octolib::llm::Message {
	let raw = serde_json::Value::Array(
		calls
			.iter()
			.map(
				|(id, tool)| serde_json::json!({"id": id, "type": "function", "function": {"name": tool, "arguments": "{}"}}),
			)
			.collect(),
	);
	let mut message = octolib::llm::Message::assistant("");
	message.tool_calls =
		Some(serde_json::to_value(convert_to_generic_tool_calls(&raw).expect("valid calls")).expect("serializable"));
	message
}

/// The result of the call `id` of `tool`.
fn result(id: &str, tool: &str, text: &str, status: Option<Status>) -> octolib::llm::Message {
	let mut message = octolib::llm::Message::tool(text, id, tool);
	message.tool_result_status = status;
	message
}

/// One line per message, as the tests compare transcripts: which call said
/// what, with which status.
fn shape(messages: &[octolib::llm::Message]) -> Vec<String> {
	messages
		.iter()
		.map(|message| match message.role.as_str() {
			"tool" => format!(
				"{}={}{}",
				message.tool_call_id.as_deref().unwrap_or_default(),
				message.content,
				message
					.tool_result_status
					.map_or(String::new(), |status| format!(" [{status:?}]"))
			),
			"assistant" => {
				let names: Vec<String> = message
					.tool_calls
					.as_ref()
					.and_then(|raw| serde_json::from_value::<Vec<octolib::llm::GenericToolCall>>(raw.clone()).ok())
					.map(|made| made.iter().map(|call| call.name.clone()).collect())
					.unwrap_or_default();
				format!("assistant:{}{}", names.join("+"), message.content)
			}
			role => format!("{role}:{}", message.content),
		})
		.collect()
}

/// A turn as it happened: a slow call answered as running, a wait for it that
/// a result ended, then the call's late result.
fn waited_turn() -> Vec<octolib::llm::Message> {
	vec![
		octolib::llm::Message::user("run the tests"),
		calls(&[("c1", "slow")]),
		result(
			"c1",
			"slow",
			"`slow` is still running as job `j-1`.",
			Some(Status::Running),
		),
		calls(&[("w1", "wait")]),
		result("w1", "wait", "A result arrived.", None),
		result(
			"c1",
			"slow",
			"227 passed, 1 failed: test_login",
			Some(Status::Completed),
		),
		octolib::llm::Message::assistant("1 failed"),
	]
}

#[test]
fn a_waited_call_is_sent_as_it_happened() {
	let (projected, undefined) = project_async_results(waited_turn(), true);
	assert_eq!(
		shape(&projected),
		[
			"user:run the tests",
			"assistant:slow",
			"c1=`slow` is still running as job `j-1`. [Running]",
			"assistant:wait",
			"w1=A result arrived.",
			"c1=227 passed, 1 failed: test_login [Completed]",
			"assistant:1 failed",
		]
	);
	// Both results of the call name a tool the request has to define.
	assert_eq!(undefined, ["slow"]);
}

#[test]
fn without_the_wait_tool_the_transcript_is_ordinary_results() {
	let (projected, undefined) = project_async_results(waited_turn(), false);
	assert_eq!(
		shape(&projected),
		[
			"user:run the tests",
			"assistant:slow",
			"c1=227 passed, 1 failed: test_login",
			"assistant:1 failed",
		]
	);
	assert!(undefined.is_empty(), "no result asks for a tool to be defined again");
}

#[test]
fn an_outcome_right_after_the_running_result_replaces_it() {
	// The model wrote nothing between the two results: an empty response is left
	// out of the transcript, so the outcome stands where the running result did.
	let mut transcript = waited_turn();
	transcript.drain(3..5);
	let (projected, _) = project_async_results(transcript, true);
	assert_eq!(
		shape(&projected),
		[
			"user:run the tests",
			"assistant:slow",
			"c1=227 passed, 1 failed: test_login [Completed]",
			"assistant:1 failed",
		]
	);
}

#[test]
fn nothing_is_sent_after_a_final_result() {
	let transcript = vec![
		octolib::llm::Message::user("go"),
		calls(&[("c1", "slow"), ("c2", "slow")]),
		result("c1", "slow", "done", Some(Status::Completed)),
		result("c1", "slow", "output that arrived later", Some(Status::Completed)),
		result("c2", "slow", "", Some(Status::Failed)),
	];
	let (projected, undefined) = project_async_results(transcript.clone(), true);
	assert_eq!(
		shape(&projected),
		[
			"user:go",
			"assistant:slow+slow",
			"c1=done [Completed]",
			"c2=The tool failed without a message. [Failed]",
		]
	);
	assert_eq!(undefined, ["slow"]);

	// A failed result is text the API takes, with or without the wait tool.
	let (projected, _) = project_async_results(transcript, false);
	assert_eq!(shape(&projected)[3], "c2=The tool failed without a message.");
}

#[test]
fn a_result_whose_call_is_gone_is_not_sent() {
	for wait_offered in [true, false] {
		let transcript = vec![
			octolib::llm::Message::user("go"),
			result("c1", "slow", "done", Some(Status::Completed)),
			octolib::llm::Message::assistant("ok"),
		];
		let (projected, undefined) = project_async_results(transcript, wait_offered);
		assert_eq!(shape(&projected), ["user:go", "assistant:ok"]);
		assert!(undefined.is_empty());
	}
}

#[test]
fn calls_settle_in_their_own_order() {
	let transcript = vec![
		octolib::llm::Message::user("go"),
		calls(&[("c1", "slow"), ("c2", "slow")]),
		result("c1", "slow", "c1 running", Some(Status::Running)),
		result("c2", "slow", "c2 running", Some(Status::Running)),
		calls(&[("w1", "wait")]),
		result("w1", "wait", "A result arrived.", None),
		// The later call finished first.
		result("c2", "slow", "c2 done", Some(Status::Completed)),
		octolib::llm::Message::assistant("c2 done"),
		calls(&[("w2", "wait")]),
		result("w2", "wait", "A result arrived.", None),
		result("c1", "slow", "stopped", Some(Status::Failed)),
		octolib::llm::Message::assistant("all settled"),
	];
	let (projected, undefined) = project_async_results(transcript.clone(), true);
	assert_eq!(shape(&projected), shape(&transcript));
	assert_eq!(undefined, ["slow"]);
}

#[test]
fn the_wait_tool_needs_the_model_s_tools_and_its_name_free() {
	let tool = |name: &str| crate::mcp::McpFunction {
		name: name.to_string(),
		description: String::new(),
		parameters: serde_json::json!({"type": "object"}),
		freeform: None,
		annotations: None,
	};
	assert!(!wait_tool_admissible(&[], true), "tools have to go out");
	assert!(!wait_tool_admissible(&[tool("code")], false), "the model decides");
	assert!(
		!wait_tool_admissible(&[tool("code"), tool("wait")], true),
		"the API refuses both"
	);
	assert!(wait_tool_admissible(&[tool("code")], true));
}

/// A session with one server that provides `slow`, and the code tool on: the
/// model is offered `code`, not `slow` itself.
async fn session_with_slow_tool() -> (Config, String) {
	use crate::config::McpServerConfig;
	use crate::session::context::{register_dynamic_server_for_session, set_session_mode};

	let mut config = test_config();
	config.mcp.code_mode = true;
	config
		.mcp
		.servers
		.push(McpServerConfig::builtin("orchestration", 30, vec![]));
	let session_id = format!("async-tools-params-{}", uuid::Uuid::new_v4());
	// A session id with no recorded mode is read-only, which hides the tools this test needs.
	set_session_mode(&session_id, Default::default());
	register_dynamic_server_for_session(
		&session_id,
		McpServerConfig::http("slow-server", "http://127.0.0.1:1", 30, vec![]),
	);
	assert!(crate::session::context::enable_dynamic_server_for_session(
		&session_id,
		"slow-server",
		vec![crate::mcp::McpFunction {
			name: "slow".to_string(),
			description: "Runs the suite.".to_string(),
			parameters: serde_json::json!({"type": "object"}),
			freeform: None,
			annotations: None,
		}],
	));
	(config, session_id)
}

/// The transcript of a call the model made directly, answered as running.
fn running_call_transcript() -> Vec<Message> {
	let mut made = msg("assistant", "");
	made.tool_calls = Some(serde_json::json!([{
		"id": "c1", "type": "function", "function": {"name": "slow", "arguments": "{}"}
	}]));
	vec![
		msg("user", "run the tests"),
		made,
		Message {
			role: "tool".to_string(),
			tool_call_id: Some("c1".to_string()),
			name: Some("slow".to_string()),
			tool_result_status: Some(Status::Running),
			..msg("tool", "`slow` is still running as job `j-1`.")
		},
	]
}

#[tokio::test]
async fn a_model_without_async_tools_is_sent_ordinary_results_and_no_wait_tool() {
	use crate::session::context::{cleanup_session, with_session_id};

	let (config, session_id) = session_with_slow_tool().await;
	with_session_id(session_id.clone(), async {
		let transcript = running_call_transcript();
		let params = ChatCompletionParams::new(&transcript, "m", 10, &config).with_wait_tool(600);
		let octo = params.to_octolib_params("openai").await.expect("conversion succeeds");
		assert!(octo.wait_tool.is_none(), "the model cannot take async results");
		assert!(octo.messages.iter().all(|message| message.tool_result_status.is_none()));
	})
	.await;
	cleanup_session(&session_id);
}

#[tokio::test]
async fn a_model_with_async_tools_gets_the_wait_tool_and_the_tool_defined_again() {
	use crate::session::context::{cleanup_session, with_session_id};

	// The scripted provider cannot be asked; this model takes async results.
	crate::session::async_tools_for_tests(Some(true));
	let (config, session_id) = session_with_slow_tool().await;
	with_session_id(session_id.clone(), async {
		let transcript = running_call_transcript();
		let params = ChatCompletionParams::new(&transcript, "m", 10, &config).with_wait_tool(600);
		let octo = params.to_octolib_params("openai").await.expect("conversion succeeds");
		assert_eq!(octo.wait_tool.map(|wait| wait.max_wait_seconds), Some(Some(600)));
		let running = octo
			.messages
			.iter()
			.find(|message| message.role == "tool")
			.expect("the result");
		assert_eq!(running.tool_result_status, Some(Status::Running));
		// The call is no longer offered for the model to make, with the code tool
		// on, but its result needs the definition: it goes out again.
		let tools = octo.tools.expect("tools attached");
		assert!(
			tools.iter().any(|tool| tool.name == "code"),
			"code stays the way to the server's tools"
		);
		assert!(
			tools.iter().any(|tool| tool.name == "slow"),
			"the running call's tool is defined"
		);
	})
	.await;
	cleanup_session(&session_id);
	crate::session::async_tools_for_tests(None);
}

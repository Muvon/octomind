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

use super::{ensure_structured_output_support, load_structured_output_schema};
use std::io::Write;

#[test]
fn structured_output_supported_for_openai() {
	// OpenAI reports structured-output support for all of its models.
	assert!(ensure_structured_output_support("openai:gpt-4.1").is_ok());
}

#[test]
fn structured_output_supported_for_modern_anthropic() {
	assert!(ensure_structured_output_support("anthropic:claude-sonnet-4-6").is_ok());
}

#[test]
fn structured_output_unsupported_for_minimax() {
	let err = ensure_structured_output_support("minimax:MiniMax-M3")
		.expect_err("model without structured output must be rejected")
		.to_string();
	assert!(
		err.contains("does not support structured output"),
		"unexpected error: {err}"
	);
}

#[test]
fn loads_valid_object_schema() {
	let mut f = tempfile::NamedTempFile::new().unwrap();
	f.write_all(br#"{"type":"object","properties":{"x":{"type":"string"}}}"#)
		.unwrap();
	f.flush().unwrap();
	let schema = load_structured_output_schema(f.path().to_str().unwrap()).unwrap();
	assert_eq!(schema["type"].as_str(), Some("object"));
}

#[test]
fn rejects_non_object_schema() {
	let mut f = tempfile::NamedTempFile::new().unwrap();
	f.write_all(b"[1, 2, 3]").unwrap();
	f.flush().unwrap();
	let err = load_structured_output_schema(f.path().to_str().unwrap())
		.expect_err("array must be rejected")
		.to_string();
	assert!(err.contains("must contain a JSON object"), "unexpected error: {err}");
}

#[test]
fn rejects_invalid_json() {
	let mut f = tempfile::NamedTempFile::new().unwrap();
	f.write_all(b"{not valid json").unwrap();
	f.flush().unwrap();
	let err = load_structured_output_schema(f.path().to_str().unwrap())
		.expect_err("invalid json must be rejected")
		.to_string();
	assert!(err.contains("Invalid JSON"), "unexpected error: {err}");
}

#[test]
fn reports_missing_schema_file() {
	let err = load_structured_output_schema("/nonexistent/path/schema-xyzzy.json")
		.expect_err("missing file must error")
		.to_string();
	assert!(err.contains("Failed to read schema file"), "unexpected error: {err}");
}

fn default_config() -> crate::config::Config {
	toml::from_str(include_str!("../../config-templates/default.toml")).expect("parse default config template")
}

#[test]
fn a_new_request_takes_its_limits_from_the_config_and_the_safe_defaults() {
	let config = default_config();
	let messages: Vec<crate::session::Message> = Vec::new();

	let params = super::ChatCompletionWithValidationParams::new(&messages, "openai:gpt-4.1", 1024, &config);

	assert_eq!(params.model, "openai:gpt-4.1");
	assert_eq!(params.max_tokens, 1024);
	assert_eq!(params.max_retries, 0, "a plain call retries nothing by itself");
	assert_eq!(params.retry_timeout, config.retry_timeout);
	assert_eq!(params.request_timeout_seconds, config.request_timeout_seconds);
	assert_eq!(params.stream_timeout_seconds, config.stream_timeout_seconds);
	assert_eq!(params.request_transport, config.request_transport);
	assert!(!params.full_context_tokens);
	assert!(params.tools, "an agent call attaches tools unless turned off");
	assert!(params.identical_retry_on_length_cut);
	assert!(params.cancellation_token.is_none());
	assert!(params.schema.is_none());
	assert!(params.reasoning_effort.is_none());
}

#[tokio::test]
#[serial_test::serial]
async fn cached_validation_sends_at_or_below_provider_limit_and_rejects_one_above() {
	use crate::session::chat::test_support::{
		fake_provider_config, final_response, spawn_recording_stub, EnvGuard, ENV_LOCK,
	};
	use crate::session::token_counter::TokenCountCache;
	use crate::session::{estimate_sent_full_context_tokens, model_max_input_tokens, Session};

	let _lock = ENV_LOCK.lock().await;
	let _env = EnvGuard::new(&["OLLAMA_API_URL"]);
	let (url, requests) = spawn_recording_stub(vec![final_response("below"), final_response("equal")]).await;
	std::env::set_var("OLLAMA_API_URL", url);
	let config = fake_provider_config();
	let model = &config.model;
	let max_input = model_max_input_tokens(model).expect("Ollama input limit");
	let history_message = Session::build_message("user", &" x".repeat(1_000));
	let chunk = crate::session::estimate_sent_message_tokens(&history_message, model);
	let mut messages = vec![history_message; (max_input - 1_000) / chunk];
	messages.push(Session::build_message("user", ""));
	let fixed_tokens = estimate_sent_full_context_tokens(&messages, None, model);
	let cache = TokenCountCache::default();
	assert_eq!(cache.estimate(&messages, None, model), fixed_tokens);
	for size in [max_input - 1, max_input, max_input + 1] {
		messages.last_mut().unwrap().content = " x".repeat(size - fixed_tokens);
		assert_eq!(estimate_sent_full_context_tokens(&messages, None, model), size);
		let params = super::ChatCompletionWithValidationParams::new(&messages, model, 16, &config)
			.without_tools()
			.with_full_context_tokens(true)
			.with_token_count_cache(&cache);
		let result = super::chat_completion_with_validation(params).await;
		if size <= max_input {
			assert_eq!(
				result.unwrap().content,
				if size == max_input { "equal" } else { "below" }
			);
		} else {
			assert!(result.unwrap_err().to_string().contains(&format!(
				"Input size ({size} tokens) exceeds provider limit ({max_input} tokens)"
			)));
		}
	}
	assert_eq!(requests.lock().unwrap().len(), 2);
}

#[test]
fn each_builder_setter_changes_only_its_own_field() {
	let config = default_config();
	let messages: Vec<crate::session::Message> = Vec::new();

	let params = super::ChatCompletionWithValidationParams::new(&messages, "openai:gpt-4.1", 16, &config)
		.with_max_retries(2)
		.with_retry_timeout(7)
		.with_request_timeout_seconds(7)
		.with_reasoning_effort(crate::config::ReasoningEffortConfig::None)
		.without_tools();

	assert_eq!(params.max_retries, 2);
	assert_eq!(params.retry_timeout, 7);
	assert_eq!(params.request_timeout_seconds, 7);
	assert_eq!(
		params.stream_timeout_seconds, config.stream_timeout_seconds,
		"the request timeout does not touch the stream timeout"
	);
	assert!(matches!(
		params.reasoning_effort,
		Some(crate::config::ReasoningEffortConfig::None)
	));
	assert!(!params.tools);
}

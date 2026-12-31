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

// Chat completion wrappers: validation + provider dispatch

use crate::config::Config;
use crate::providers::{AiProvider, ChatCompletionParams, ModelPurpose, ProviderFactory, ProviderResponse};
use crate::session::chat::session::SpendingStop;
use crate::session::run_ledger::{self, Ledger};
use crate::session::token_counter::{estimate_sent_full_context_tokens, estimate_sent_session_tokens, TokenCountCache};
use crate::session::Message;
use anyhow::Result;
use tokio::sync::watch;

/// Parameters for chat completion with validation.
///
/// Groups all parameters needed for validated chat completion calls.
pub struct ChatCompletionWithValidationParams<'a> {
	/// Array of conversation messages
	pub messages: &'a [Message],
	/// Model identifier (e.g., "claude-3-5-sonnet", "gpt-4")
	pub model: &'a str,
	/// Maximum tokens to generate (0 = no limit)
	pub max_tokens: u32,
	/// Maximum retry attempts on failure
	pub max_retries: u32,
	/// Base timeout for exponential retry backoff, in seconds.
	pub retry_timeout: u64,
	/// Hard timeout for one provider request, in seconds. Zero means unlimited.
	pub request_timeout_seconds: u64,
	/// SSE/WebSocket response inactivity limit, in seconds. Zero disables it.
	pub stream_timeout_seconds: u64,
	/// Persistent-connection transport for octohub and chatgpt; other providers ignore it.
	pub request_transport: crate::config::RequestTransportConfig,
	/// Configuration object
	pub config: &'a Config,
	/// When true, validate against the *full* context window (system prompt +
	/// tool definitions + messages). When false, validate against the message
	/// list alone. Callers with an active session should set this so the
	/// request fails fast before the provider rejects an oversized payload.
	pub full_context_tokens: bool,
	token_count_cache: Option<&'a TokenCountCache>,
	/// Cancellation token for request abortion
	pub cancellation_token: Option<watch::Receiver<bool>>,
	/// Optional JSON schema for structured output
	pub schema: Option<serde_json::Value>,
	/// Optional reasoning effort override (falls back to `config.reasoning_effort`)
	pub reasoning_effort: Option<crate::config::ReasoningEffortConfig>,
	/// Attach MCP tools to the request (default true). Text-only internal
	/// calls (compression, learning extraction) disable this — see
	/// `crate::providers::ChatCompletionParams::tools`.
	pub tools: bool,
	/// Call origin for purpose-based routing (octohub `auto`). Defaults to
	/// Main; supervisor and compression call sites tag themselves.
	pub purpose: crate::providers::ModelPurpose,
	/// Retry an empty completion that reasoning used up (`finish_reason=length`
	/// with nothing emitted, or a reply that ended after thinking alone) within
	/// the request's own retry budget, with reasoning switched off for the
	/// retry: the same request would do it again, while the same prompt without
	/// reasoning gets an answer out. Default true — for the agent loop this is
	/// the only recovery there is. A caller with its own answer to a failed
	/// call (compression holds the fold for one runway, see
	/// `conversation_compression::note_fold_failure`) turns it off and sees the
	/// typed error at once.
	pub identical_retry_on_length_cut: bool,
	/// What the cost limit of the client's turn still pays for (USD). An empty
	/// completion is paid too, so its retry is refused once this is used up.
	pub turn_cost_left: Option<f64>,
}

impl<'a> ChatCompletionWithValidationParams<'a> {
	/// Create new chat completion with validation parameters
	pub fn new(messages: &'a [Message], model: &'a str, max_tokens: u32, config: &'a Config) -> Self {
		Self {
			messages,
			model,
			max_tokens,
			max_retries: 0,
			retry_timeout: config.retry_timeout,
			request_timeout_seconds: config.request_timeout_seconds,
			stream_timeout_seconds: config.stream_timeout_seconds,
			request_transport: config.request_transport,
			config,
			full_context_tokens: false,
			token_count_cache: None,
			cancellation_token: None,
			schema: None,
			reasoning_effort: None,
			tools: true,
			identical_retry_on_length_cut: true,
			purpose: crate::providers::ModelPurpose::default(),
			turn_cost_left: None,
		}
	}

	/// Construct a request from one fully resolved model profile.
	pub fn from_profile(messages: &'a [Message], profile: &'a crate::config::ModelProfile, config: &'a Config) -> Self {
		Self {
			messages,
			model: &profile.model,
			max_tokens: profile.max_tokens,
			max_retries: profile.max_retries,
			retry_timeout: profile.retry_timeout,
			request_timeout_seconds: profile.request_timeout_seconds,
			stream_timeout_seconds: profile.stream_timeout_seconds,
			request_transport: profile.request_transport,
			config,
			full_context_tokens: false,
			token_count_cache: None,
			cancellation_token: None,
			schema: None,
			reasoning_effort: Some(profile.reasoning_effort),
			tools: true,
			identical_retry_on_length_cut: true,
			purpose: crate::providers::ModelPurpose::default(),
			turn_cost_left: None,
		}
	}

	/// Set maximum retry attempts
	pub fn with_max_retries(mut self, max_retries: u32) -> Self {
		self.max_retries = max_retries;
		self
	}

	pub fn with_retry_timeout(mut self, retry_timeout: u64) -> Self {
		self.retry_timeout = retry_timeout;
		self
	}

	pub fn with_request_timeout_seconds(mut self, request_timeout_seconds: u64) -> Self {
		self.request_timeout_seconds = request_timeout_seconds;
		self
	}

	/// Enable full-context token validation (system prompt + tools + messages)
	/// instead of message-only counting. Use this when a real session is
	/// driving the call — it catches oversized payloads before they reach
	/// the provider.
	pub fn with_full_context_tokens(mut self, enabled: bool) -> Self {
		self.full_context_tokens = enabled;
		self
	}

	pub(crate) fn with_token_count_cache(mut self, cache: &'a TokenCountCache) -> Self {
		self.token_count_cache = Some(cache);
		self
	}

	/// Set cancellation token
	pub fn with_cancellation_token(mut self, token: watch::Receiver<bool>) -> Self {
		self.cancellation_token = Some(token);
		self
	}

	/// Set JSON schema for structured output
	pub fn with_schema(mut self, schema: serde_json::Value) -> Self {
		self.schema = Some(schema);
		self
	}

	/// Override reasoning effort for this call (otherwise inherits from config).
	pub fn with_reasoning_effort(mut self, effort: crate::config::ReasoningEffortConfig) -> Self {
		self.reasoning_effort = Some(effort);
		self
	}

	/// Don't attach MCP tools — for text-only calls (compression, learning).
	pub fn without_tools(mut self) -> Self {
		self.tools = false;
		self
	}

	/// Tag this call's origin for purpose-based routing (octohub `auto`).
	pub fn with_purpose(mut self, purpose: crate::providers::ModelPurpose) -> Self {
		self.purpose = purpose;
		self
	}

	/// What the cost limit of the turn still pays for (`None` = no limit).
	pub fn with_turn_cost_left(mut self, left: Option<f64>) -> Self {
		self.turn_cost_left = left;
		self
	}

	/// The caller handles a length-cut empty completion itself: surface it at
	/// once instead of re-sending the request.
	pub fn without_identical_retry_on_length_cut(mut self) -> Self {
		self.identical_retry_on_length_cut = false;
		self
	}
}

/// Parameters for chat completion with provider
pub struct ChatCompletionProviderParams<'a> {
	pub messages: &'a [Message],
	pub model: &'a str,
	pub max_tokens: u32,
	pub config: &'a Config,
	pub max_retries: u32,
	pub cancellation_token: Option<watch::Receiver<bool>>,
	/// Optional JSON schema for structured output
	pub schema: Option<serde_json::Value>,
}

/// A successful completion that carries nothing actionable — no text, no tool
/// calls, and no structured output. This is a provider fault, not a real
/// end-of-turn, so the caller surfaces it as an error. Extracted + unit-tested
/// so the classification can't silently drift into treating a tool-only or
/// structured-output response as empty (which would error out real turns).
fn is_empty_completion(
	content: &str,
	tool_calls: Option<&Vec<crate::mcp::McpToolCall>>,
	structured_output: Option<&serde_json::Value>,
) -> bool {
	content.trim().is_empty() && tool_calls.is_none_or(|c| c.is_empty()) && structured_output.is_none()
}

/// An empty completion that reasoning used up: cut at the output budget
/// (`length` on Chat Completions, `max_tokens` on the Messages API that
/// anthropic and isoquant speak), or ended after thinking alone. Re-sending the same
/// request tends to repeat it — isoquant's deepseek-v4.1-flash stopped mid-thought
/// on both attempts of one request — while the request with reasoning off gets
/// an answer out.
fn reasoning_consumed_reply(finish_reason: Option<&str>, thinking: Option<&crate::providers::ThinkingBlock>) -> bool {
	matches!(finish_reason, Some("length") | Some("max_tokens"))
		|| thinking.is_some_and(|thinking| !thinking.content.trim().is_empty())
}

/// A successful HTTP response that carried no content, tool calls or structured
/// output. Typed so callers can tell a length cut apart from a transport-level
/// flake: `finish_reason == "length"` means the model spent the whole output
/// budget (on reasoning, typically) before emitting anything, and the same
/// request will do the same again — the caller has to change the request.
#[derive(Debug, thiserror::Error)]
#[error("Provider '{provider}' returned an empty response (finish_reason={finish_reason:?}, no content or tool calls) for model '{model}' after {attempts} attempt(s)")]
pub struct EmptyCompletion {
	pub provider: String,
	pub model: String,
	pub finish_reason: Option<String>,
	pub attempts: usize,
}

/// Delay between empty-completion retries. The retry COUNT is the request's own
/// `max_retries` (0 = no retry): an empty completion is an infra flake the
/// provider's transport retries never see, so it reuses the same budget the
/// caller already set for flaky requests rather than inventing its own.
const EMPTY_COMPLETION_RETRY_DELAY_MS: u64 = 500;

/// High-level function to send a chat completion with input validation and context management.
/// Checks input size and returns an error when limits are exceeded.
pub async fn chat_completion_with_validation(
	params: ChatCompletionWithValidationParams<'_>,
) -> Result<ProviderResponse> {
	// Check for cancellation before starting
	if let Some(ref token) = params.cancellation_token {
		if *token.borrow() {
			return Err(anyhow::anyhow!("Request cancelled before validation"));
		}
	}

	// Parse the model string and get the appropriate provider
	let (provider, actual_model) = ProviderFactory::get_provider_for_model(params.model)?;

	// Fail fast if a schema is requested but the model can't enforce structured
	// output. Covers mid-session model swaps that bypass the up-front setup check.
	if params.schema.is_some() {
		ensure_structured_output_support(params.model)?;
	}

	// Get maximum input tokens for this provider/model (actual context window)
	let max_input_tokens = provider.get_max_input_tokens(&actual_model);

	// Calculate EXACTLY what we're about to send to the API using enhanced token counting
	let total_input_tokens = if params.full_context_tokens {
		// Use enhanced token counting that includes system prompt + tools.
		// Skip the tool fetch when tools are disabled — they won't be sent,
		// so counting them would overestimate and reject valid requests.
		let tools = if params.tools {
			crate::mcp::get_model_functions(params.config).await
		} else {
			Vec::new()
		};
		let tools = if tools.is_empty() { None } else { Some(tools.as_slice()) };
		match params.token_count_cache {
			Some(cache) => cache.estimate(params.messages, tools, params.model),
			None => estimate_sent_full_context_tokens(params.messages, tools, params.model),
		}
	} else if let Some(cache) = params.token_count_cache {
		cache.estimate_messages(params.messages, params.model)
	} else {
		// Fallback for cases without chat session - use basic counting
		estimate_sent_session_tokens(params.messages, params.model)
	};
	if total_input_tokens > max_input_tokens {
		return Err(anyhow::anyhow!(
			"Input size ({} tokens) exceeds provider limit ({} tokens) for {} {}",
			total_input_tokens,
			max_input_tokens,
			provider.name(),
			actual_model
		));
	}

	// Check for cancellation before API call
	if let Some(ref token) = params.cancellation_token {
		if *token.borrow() {
			return Err(anyhow::anyhow!("Request cancelled before API call"));
		}
	}

	// Input size is acceptable, proceed with API call
	let mut chat_params = ChatCompletionParams::new(params.messages, &actual_model, params.max_tokens, params.config)
		.with_max_retries(params.max_retries)
		.with_retry_timeout(std::time::Duration::from_secs(params.retry_timeout))
		.with_request_timeout(match params.request_timeout_seconds {
			0 => None,
			n => Some(std::time::Duration::from_secs(n)),
		})
		.with_stream_timeout(match params.stream_timeout_seconds {
			0 => None,
			n => Some(std::time::Duration::from_secs(n)),
		})
		.with_request_transport(params.request_transport)
		.with_purpose(params.purpose)
		.with_vision(crate::session::model_utils::provider_supports_vision(
			provider.as_ref(),
			&actual_model,
		));

	if !params.tools {
		chat_params = chat_params.without_tools();
	}
	// A request that sends tools is the session's own: only it offers the wait
	// tool. An internal call (compression) sends none and inherits neither the
	// tool nor the status of an async result.
	if params.tools && params.config.mcp.async_yield_seconds > 0 {
		chat_params = chat_params.with_wait_tool(params.config.mcp.wait_limit());
	}

	let chat_params = if let Some(schema) = params.schema {
		chat_params.with_schema(schema)
	} else {
		chat_params
	};

	let cancellation_token = params.cancellation_token.clone();
	let chat_params = if let Some(token) = params.cancellation_token {
		chat_params.with_cancellation_token(token)
	} else {
		chat_params
	};

	let mut chat_params = if let Some(effort) = params.reasoning_effort {
		chat_params.with_reasoning_effort(effort)
	} else {
		chat_params
	};

	// An empty completion — a successful HTTP response with no content, no tool
	// calls, and no structured output — is a provider fault (e.g. some providers
	// return finish_reason=stop with an empty body), so it is treated exactly
	// like a transport error: retried under the request's own `max_retries`
	// budget (0 = no retry), then surfaced as an error. The provider's transport
	// retries never see these because the HTTP call succeeded. Erroring is what
	// keeps the turn honest: returning an empty response would read as a normal
	// end-of-turn, render nothing, and silently strand the user at the prompt.
	let attempts = params.max_retries as usize + 1;
	let identical_retry_on_length_cut = params.identical_retry_on_length_cut;
	let mut last_finish_reason = None;
	let mut attempts_made = 0usize;
	let mut empty_cost = 0.0;
	for attempt in 0..attempts {
		if attempt > 0 {
			if params
				.turn_cost_left
				.is_some_and(|left| empty_cost + run_ledger::COST_TOLERANCE >= left)
			{
				return Err(SpendingStop::Request.into());
			}
			if let Some(ref token) = cancellation_token {
				if *token.borrow() {
					return Err(anyhow::anyhow!("Request cancelled during empty-completion retry"));
				}
			}
			crate::telemetry::record_count(crate::telemetry::Count::EmptyRetry);
			tokio::time::sleep(std::time::Duration::from_millis(EMPTY_COMPLETION_RETRY_DELAY_MS)).await;
		}
		let octolib_params = chat_params
			.to_octolib_params(provider.name())
			.await
			.map_err(|e| anyhow::anyhow!("Failed to convert message parameters: {}", e))?;
		let octolib_response = send_model_request(provider.as_ref(), octolib_params, params.purpose).await?;
		let response = crate::providers::convert_response_from_octolib(octolib_response);
		if !is_empty_completion(
			&response.content,
			response.tool_calls.as_ref(),
			response.structured_output.as_ref(),
		) {
			return Ok(response);
		}
		if let Some(cost) = response.exchange.usage.as_ref().and_then(|u| u.cost) {
			crate::session::external_spend::record(cost);
			empty_cost += cost;
		}
		last_finish_reason = response.finish_reason.clone();
		attempts_made = attempt + 1;
		crate::log_debug!(
			"Provider '{}' returned an empty completion (attempt {}/{})",
			provider.name(),
			attempt + 1,
			attempts
		);
		// A reply that reasoning used up repeats for this request: a length cut
		// consumed the output budget before any content appeared (measured: a
		// 16k budget fold retried identically, ~2.7 min and one fold's cost per
		// attempt, four times in one turn; an agent turn at a 125k context died
		// the same way after its identical retry), and a reply that ended after
		// thinking alone came back the same on its identical retry. A caller with
		// its own repair asks to see it at once; otherwise the retry goes out
		// with reasoning switched off, which is what gets an answer out.
		if reasoning_consumed_reply(last_finish_reason.as_deref(), response.thinking.as_ref()) {
			if !identical_retry_on_length_cut {
				break;
			}
			if attempt + 1 < attempts {
				crate::log_info!(
					"Provider '{}' returned reasoning but no answer — retrying with reasoning off",
					provider.name()
				);
				chat_params.reasoning_effort = Some(crate::config::ReasoningEffortConfig::None);
			}
		}
	}
	Err(EmptyCompletion {
		provider: provider.name().to_string(),
		model: actual_model.clone(),
		finish_reason: last_finish_reason,
		attempts: attempts_made,
	}
	.into())
}

/// Every request to a model leaves through here, so the cost limit of a run also
/// binds the requests no turn check sees: compression, empty-reply retries and
/// keepalive pings. A refused request fails with the [`SpendingStop`] that says why.
pub(crate) async fn send_model_request(
	provider: &dyn AiProvider,
	params: octolib::llm::ChatCompletionParams,
	purpose: ModelPurpose,
) -> Result<octolib::llm::ProviderResponse> {
	let ledger = run_ledger::current()?;
	if ledger.as_ref().map_or(Ok(false), Ledger::limit_reached)? {
		return Err(SpendingStop::Run.into());
	}
	let response = provider.chat_completion(params).await?;
	run_ledger::book(ledger.as_ref(), &response.exchange, purpose)?;
	Ok(response)
}

/// High-level function to send a chat completion using the provider abstraction.
/// Handles model parsing and provider selection automatically.
pub async fn chat_completion_with_provider(params: ChatCompletionProviderParams<'_>) -> Result<ProviderResponse> {
	// Parse the model string and get the appropriate provider
	let (provider, actual_model) = ProviderFactory::get_provider_for_model(params.model)?;

	// Fail fast if a schema is requested but the model can't enforce structured output
	if params.schema.is_some() {
		ensure_structured_output_support(params.model)?;
	}

	let chat_params = ChatCompletionParams::new(params.messages, &actual_model, params.max_tokens, params.config)
		.with_max_retries(params.max_retries)
		.with_vision(crate::session::model_utils::provider_supports_vision(
			provider.as_ref(),
			&actual_model,
		));

	let chat_params = if let Some(schema) = params.schema {
		chat_params.with_schema(schema)
	} else {
		chat_params
	};

	// Convert to octolib params and call provider
	let octolib_params = chat_params
		.to_octolib_params(provider.name())
		.await
		.map_err(|e| anyhow::anyhow!("Failed to convert message parameters: {}", e))?;

	let octolib_response = send_model_request(provider.as_ref(), octolib_params, ModelPurpose::Main).await?;

	// Convert response back to Octomind format
	Ok(crate::providers::convert_response_from_octolib(octolib_response))
}

/// Validate that the provider for `model` can enforce structured output (JSON
/// schema). Fails fast with a clear, actionable error otherwise. The single
/// source of truth for the capability gate — used by the CLI `run --schema`
/// path (checked up front in session setup) and both completion entry points.
pub fn ensure_structured_output_support(model: &str) -> Result<()> {
	let (provider, actual_model) = ProviderFactory::get_provider_for_model(model)?;
	if !provider.supports_structured_output(&actual_model) {
		return Err(anyhow::anyhow!(
			"Model '{model}' (provider '{}') does not support structured output — a JSON schema cannot be enforced. Use a structured-output-capable model.",
			provider.name()
		));
	}
	Ok(())
}

/// Load and validate a JSON Schema document from `path` (for `run --schema`).
/// Reads the file, parses it as JSON, and requires a top-level object — the only
/// shape usable for structured output. Finer schema errors surface via the
/// provider's strict-mode validation at request time.
pub fn load_structured_output_schema(path: &str) -> Result<serde_json::Value> {
	let raw = std::fs::read_to_string(path).map_err(|e| anyhow::anyhow!("Failed to read schema file '{path}': {e}"))?;
	let schema: serde_json::Value =
		serde_json::from_str(&raw).map_err(|e| anyhow::anyhow!("Invalid JSON in schema file '{path}': {e}"))?;
	if !schema.is_object() {
		return Err(anyhow::anyhow!(
			"Schema file '{path}' must contain a JSON object (a JSON Schema document)"
		));
	}
	Ok(schema)
}

#[cfg(test)]
#[path = "completion_empty_completion_tests.rs"]
mod empty_completion_tests;

#[cfg(test)]
#[path = "completion_tests.rs"]
mod tests;

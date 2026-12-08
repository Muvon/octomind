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

// Token counting utilities

use crate::providers::ProviderFactory;
use crate::session::image::{ImageAttachment, ImageProcessor};
use std::sync::OnceLock;
use tiktoken_rs::{cl100k_base, CoreBPE};

// Global tokenizer instance — `Option` because cl100k_base() is fallible.
// The BPE table is embedded in the crate, so init failure is theoretical, but
// we never want a panic to take down a long-running session. When init fails
// we log once and silently degrade to a char-count fallback. Token counts
// drive budgeting decisions (compression thresholds, headroom estimates) —
// approximate counts are acceptable; a crashed process is not.
static TOKENIZER: OnceLock<Option<CoreBPE>> = OnceLock::new();

fn get_tokenizer() -> Option<&'static CoreBPE> {
	TOKENIZER
		.get_or_init(|| match cl100k_base() {
			Ok(bpe) => Some(bpe),
			Err(e) => {
				tracing::warn!(
					error = %e,
					"tiktoken cl100k_base init failed; falling back to char/4 token estimation"
				);
				None
			}
		})
		.as_ref()
}

/// Fallback used when the BPE tokenizer is unavailable. Char count divided by
/// 4 approximates BPE tokens for English text closely enough for budgeting.
fn fallback_token_count(text: &str) -> usize {
	(text.chars().count() / 4).max(1)
}

// Simple token counter that uses tiktoken to estimate token counts
pub fn estimate_tokens(text: &str) -> usize {
	match get_tokenizer() {
		Some(tok) => tok.encode_ordinary(text).len(),
		None => fallback_token_count(text),
	}
}

// Truncate text to at most max_tokens tokens, decoding back to a string.
// Returns the truncated text (losslessly decoded from the token boundary).
pub fn truncate_to_tokens(text: &str, max_tokens: usize) -> String {
	let Some(tokenizer) = get_tokenizer() else {
		// Tokenizer unavailable: truncate at an approximate char boundary that
		// matches the fallback `tokens ≈ chars/4` estimator.
		if fallback_token_count(text) <= max_tokens {
			return text.to_string();
		}
		let approx_chars = max_tokens.saturating_mul(4);
		let boundary = crate::utils::truncation::floor_char_boundary(text, approx_chars);
		return text[..boundary].to_string();
	};

	let mut tokens = tokenizer.encode_ordinary(text);
	if tokens.len() <= max_tokens {
		return text.to_string();
	}
	tokens.truncate(max_tokens);
	// Cutting inside a multi-token character leaves an incomplete UTF-8
	// sequence that `decode` rejects. Drop trailing tokens until it succeeds —
	// falling back to a fraction of the input would return text far over
	// `max_tokens`, which is the one thing this function must not do.
	while !tokens.is_empty() {
		if let Ok(decoded) = tokenizer.decode(&tokens) {
			return decoded;
		}
		tokens.pop();
	}
	String::new()
}

/// Marker between the kept start and the kept end of a long text.
const MIDDLE_OMITTED_MARKER: &str = "\n[… middle omitted for length …]\n";

/// Shorten text to at most `max_tokens` tokens by keeping its start and its end
/// with a marker between them. A budget too small for both ends and the marker
/// keeps only the start.
pub fn truncate_preserving_edges(text: &str, max_tokens: usize) -> String {
	if max_tokens == 0 || text.is_empty() {
		return String::new();
	}
	if estimate_tokens(text) <= max_tokens {
		return text.to_string();
	}
	let marker_tokens = estimate_tokens(MIDDLE_OMITTED_MARKER);
	if max_tokens <= marker_tokens + 2 {
		return truncate_to_tokens(text, max_tokens);
	}
	let remaining = max_tokens - marker_tokens;
	let head_budget = remaining / 2;
	let mut tail_budget = remaining - head_budget;
	let head = truncate_to_tokens(text, head_budget);
	// Tokens do not add up across the joins, so shrink the tail until the whole fits.
	loop {
		let tail = suffix_to_tokens(text, tail_budget);
		let combined = format!("{head}{MIDDLE_OMITTED_MARKER}{tail}");
		if estimate_tokens(&combined) <= max_tokens || tail_budget == 0 {
			return combined;
		}
		tail_budget -= 1;
	}
}

/// The longest end of `text` that fits in `max_tokens` tokens.
fn suffix_to_tokens(text: &str, max_tokens: usize) -> &str {
	if max_tokens == 0 {
		return &text[text.len()..];
	}
	if estimate_tokens(text) <= max_tokens {
		return text;
	}
	let mut boundaries: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
	boundaries.push(text.len());
	let mut low = 0usize;
	let mut high = boundaries.len() - 1;
	while low < high {
		let mid = (low + high) / 2;
		if estimate_tokens(&text[boundaries[mid]..]) <= max_tokens {
			high = mid;
		} else {
			low = mid + 1;
		}
	}
	&text[boundaries[low]..]
}

/// Calculate tokens for a single message including ALL fields
///
/// Implements OpenAI's official token counting formula:
/// - Base overhead: 3 tokens per message
/// - role, content, tool_calls, thinking, name, images
///
/// Based on: <https://github.com/openai/openai-cookbook/blob/main/examples/How_to_count_tokens_with_tiktoken.ipynb>
pub fn estimate_message_tokens(message: &crate::session::Message) -> usize {
	message_tokens(message, true, None)
}

/// Tokens of a message as the provider serving `model` will receive it. The
/// one field that differs from the stored message is `thinking`: most providers
/// never see historical reasoning again (see `model_replays_thinking`), and a
/// long agentic turn stores far more reasoning than transcript, so counting it
/// inflates every context decision — the compression fire line, the ceiling
/// margin, cache checkpoints and the pre-flight size check.
pub fn estimate_sent_message_tokens(message: &crate::session::Message, model: &str) -> usize {
	message_tokens(
		message,
		crate::session::model_utils::model_replays_thinking(model),
		Some(model),
	)
}

/// Floor for one image: OpenAI's low-detail figure, which is the flat estimate
/// this replaced. No vision provider bills less for a real image.
const MIN_IMAGE_TOKENS: usize = 85;

/// How a provider bills an attached image, per what that provider publishes.
enum ImageBilling {
	/// OpenAI: an 85-token base plus 170 per 512x512 tile, so an image at the
	/// 1568x1568 transmission cap costs 85 + 170 * 16.
	OpenAiTiles,
	/// Anthropic's published width * height / 750. Providers that publish no
	/// formula land close to it: zai's 14px patches with a 2x2 merge work out
	/// to about width * height / 784.
	PixelsPer750,
}

fn image_billing(model: Option<&str>) -> ImageBilling {
	// An unresolvable model (unknown provider, unsupported name) has no
	// published formula; the pixel figure is the conservative one to use.
	let is_openai = model
		.and_then(|model| ProviderFactory::get_provider_for_model(model).ok())
		.is_some_and(|(provider, _)| provider.name() == "openai");
	if is_openai {
		ImageBilling::OpenAiTiles
	} else {
		ImageBilling::PixelsPer750
	}
}

/// Tokens one attached image adds to the request. Dimensions are the post-resize
/// size actually sent; an attachment that was never processed carries none and is
/// priced at the transmission cap, because a large image counted as free would let
/// the context grow past the provider's window unnoticed.
fn image_tokens(image: &ImageAttachment, model: Option<&str>) -> usize {
	let (width, height) = image
		.dimensions
		.unwrap_or((ImageProcessor::MAX_WIDTH, ImageProcessor::MAX_HEIGHT));
	let (width, height) = (u64::from(width), u64::from(height));
	let tokens = match image_billing(model) {
		// The low-detail base charge is the same 85 as the floor.
		ImageBilling::OpenAiTiles => MIN_IMAGE_TOKENS as u64 + 170 * width.div_ceil(512) * height.div_ceil(512),
		ImageBilling::PixelsPer750 => width * height / 750,
	};
	(tokens as usize).max(MIN_IMAGE_TOKENS)
}

fn message_tokens(message: &crate::session::Message, count_thinking: bool, model: Option<&str>) -> usize {
	let mut tokens = 0;

	// Per-message overhead (OpenAI formula: 3 tokens for message formatting)
	tokens += 3;

	// Count role tokens
	tokens += estimate_tokens(&message.role);

	// Count content tokens
	if !message.content.is_empty() {
		tokens += estimate_tokens(&message.content);
	}

	// Count tool_calls tokens if present (can be MASSIVE - 500-2000 tokens per call)
	if let Some(tool_calls) = &message.tool_calls {
		if let Ok(json_str) = serde_json::to_string(tool_calls) {
			tokens += estimate_tokens(&json_str);
		}
	}

	// Thinking rides the wire as the bare reasoning string (`reasoning_content`),
	// not as the stored `{content, tokens}` object — and only where replayed.
	if count_thinking {
		if let Some(thinking) = &message.thinking {
			tokens += match thinking.get("content").and_then(|content| content.as_str()) {
				Some(content) => estimate_tokens(content),
				None => estimate_tokens(&serde_json::to_string(thinking).unwrap_or_default()),
			};
		}
	}

	// Count name field tokens if present (with +1 overhead per OpenAI formula)
	if let Some(name) = &message.name {
		tokens += estimate_tokens(name);
		tokens += 1;
	}

	// Count image tokens if present, as the provider serving `model` bills them
	if let Some(images) = &message.images {
		tokens += images.iter().map(|image| image_tokens(image, model)).sum::<usize>();
	}

	tokens
}

// Estimate tokens for multiple messages
pub fn estimate_session_tokens(messages: &[crate::session::Message]) -> usize {
	session_tokens(messages, true, None)
}

/// `estimate_session_tokens` as the provider serving `model` receives it.
pub fn estimate_sent_session_tokens(messages: &[crate::session::Message], model: &str) -> usize {
	session_tokens(
		messages,
		crate::session::model_utils::model_replays_thinking(model),
		Some(model),
	)
}

fn session_tokens(messages: &[crate::session::Message], count_thinking: bool, model: Option<&str>) -> usize {
	let mut total = 0;

	// Count each message
	for msg in messages {
		total += message_tokens(msg, count_thinking, model);
	}

	// Add conversation priming overhead (OpenAI formula: +3 for <|start|>assistant<|message|>)
	if !messages.is_empty() {
		total += 3;
	}

	total
}

// Estimate tokens for full context including system prompt and tools
// This provides accurate estimates that match what's actually sent to API providers
pub fn estimate_full_context_tokens(
	messages: &[crate::session::Message],
	tools: Option<&[crate::mcp::McpFunction]>,
) -> usize {
	full_context_tokens(messages, tools, true, None)
}

/// `estimate_full_context_tokens` as the provider serving `model` receives it —
/// the number every context decision (fire line, ceiling, size check) must use.
pub fn estimate_sent_full_context_tokens(
	messages: &[crate::session::Message],
	tools: Option<&[crate::mcp::McpFunction]>,
	model: &str,
) -> usize {
	full_context_tokens(
		messages,
		tools,
		crate::session::model_utils::model_replays_thinking(model),
		Some(model),
	)
}

/// Estimates the tokens the tool definitions would add to a request.
fn tool_definition_tokens(tools: &[crate::mcp::McpFunction]) -> usize {
	let mut total = 0;

	for tool in tools {
		// Estimate tokens for tool definition JSON
		// Create a simplified representation of the tool for token counting
		let tool_json = serde_json::json!({
			"name": tool.name,
			"description": tool.description,
			"input_schema": tool.parameters
		});
		let tool_str = serde_json::to_string(&tool_json).unwrap_or_default();
		total += estimate_tokens(&tool_str);
	}
	// Add JSON formatting overhead per tool (arrays, brackets, etc.)
	total += tools.len() * 5;
	// Add tools array overhead
	total += 10;

	total
}

fn full_context_tokens(
	messages: &[crate::session::Message],
	tools: Option<&[crate::mcp::McpFunction]>,
	count_thinking: bool,
	model: Option<&str>,
) -> usize {
	// Start with session tokens (includes all messages including system message)
	let mut total = session_tokens(messages, count_thinking, model);

	// Add tool definition tokens if present
	if let Some(tool_list) = tools {
		total += tool_definition_tokens(tool_list);
	}

	total
}
/// Calculate minimum tokens required for a session with given role and config
/// This includes system prompt + tool definitions + safety margin
pub async fn calculate_minimum_session_tokens(
	config: &crate::config::Config,
	role: &str,
	current_dir: &std::path::Path,
) -> anyhow::Result<usize> {
	// Get system prompt for the role
	let (_, _, _, system_prompt) = config.get_role_config(role);
	let system_tokens = estimate_tokens(system_prompt);

	// Get tool definitions tokens
	let tool_tokens = if crate::mcp::has_session_tools(config) {
		let tools = crate::mcp::get_model_functions(config).await;
		tool_definition_tokens(&tools)
	} else {
		0
	};

	// Get initial messages tokens (welcome + instructions)
	let initial_messages = crate::session::chat::session::get_initial_messages(config, role, current_dir).await;
	let mut initial_messages_tokens = 0;
	for message in &initial_messages {
		// Calculate tokens for message content
		initial_messages_tokens += estimate_tokens(&message.content);
		// Add overhead for message structure (role, timestamp, etc.)
		initial_messages_tokens += 20; // JSON overhead per message
	}

	// Add message array overhead and request structure overhead
	let request_overhead = 50; // JSON structure, message array, etc.

	Ok(system_tokens + tool_tokens + initial_messages_tokens + request_overhead)
}

/// Validate that max_session_tokens_threshold is sufficient for role requirements
pub async fn validate_session_token_threshold(
	config: &crate::config::Config,
	role: &str,
	current_dir: &std::path::Path,
) -> anyhow::Result<()> {
	if config.max_session_tokens_threshold == 0 {
		return Ok(()); // Disabled, no validation needed
	}

	let minimum_tokens = calculate_minimum_session_tokens(config, role, current_dir).await?;
	let threshold = config.max_session_tokens_threshold;

	// Get system prompt for the role
	let (_, _, _, system_prompt) = config.get_role_config(role);

	// Get detailed breakdown for error message
	let system_tokens = estimate_tokens(system_prompt);

	// Calculate tool tokens
	let tool_tokens = if crate::mcp::has_session_tools(config) {
		let tools = crate::mcp::get_model_functions(config).await;
		tool_definition_tokens(&tools)
	} else {
		0
	};

	let initial_messages_tokens = minimum_tokens - system_tokens - tool_tokens;

	// Apply 2x safety check
	if minimum_tokens * 2 > threshold {
		return Err(anyhow::anyhow!(
			"max_session_tokens_threshold ({}) is too low for role '{}'
Minimum required: {} tokens (system prompt + tools + initial messages)
Recommended minimum: {} tokens (2x safety margin)

Breakdown:
- System prompt: {} tokens
- Tool definitions: {} tokens
- Initial messages: {} tokens
- Safety margin: 2x multiplier

Please increase max_session_tokens_threshold to at least {}",
			threshold,
			role,
			minimum_tokens,
			minimum_tokens * 2,
			system_tokens,
			tool_tokens,
			initial_messages_tokens,
			minimum_tokens * 2
		));
	}

	// Warn if threshold is close to minimum (less than 3x)
	if minimum_tokens * 3 > threshold {
		crate::log_info!(
			"⚠️  max_session_tokens_threshold ({}) is close to minimum requirements ({} tokens).
Consider increasing for better session continuity.",
			threshold,
			minimum_tokens
		);
	}

	Ok(())
}

#[cfg(test)]
#[path = "token_counter_tests.rs"]
mod tests;

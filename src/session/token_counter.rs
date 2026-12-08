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
/// The text fields implement OpenAI's official token counting formula: 3 tokens
/// of per-message overhead plus role, content, tool_calls, thinking and name —
/// <https://github.com/openai/openai-cookbook/blob/main/examples/How_to_count_tokens_with_tiktoken.ipynb>.
/// Images are the exception: with no model here there is no provider rule to
/// apply, so they are priced with the generic per-pixel estimate. Use
/// `estimate_sent_message_tokens` to price them as the provider bills them.
pub fn estimate_message_tokens(message: &crate::session::Message) -> usize {
	message_tokens(message, true, ImageBilling::PixelsPer750)
}

/// Tokens of a message as the provider serving `model` will receive it. Two
/// fields differ from the stored message. `thinking`: most providers never see
/// historical reasoning again (see `model_replays_thinking`), and a long agentic
/// turn stores far more reasoning than transcript. `images`: a model without
/// vision never receives them at all, and every other model bills them by its own
/// rule. Counting either as stored inflates context decisions — the compression
/// fire line, the ceiling margin, cache checkpoints and the pre-flight size check.
pub fn estimate_sent_message_tokens(message: &crate::session::Message, model: &str) -> usize {
	message_tokens(
		message,
		crate::session::model_utils::model_replays_thinking(model),
		image_billing_for(message, Some(model)),
	)
}

/// Price floor for one image the model receives: a sent image always costs
/// tokens, and the estimate stays at or above the flat 85 it replaced, so a small
/// image can never be counted as nearly free.
const MIN_IMAGE_TOKENS: u64 = 85;

/// OpenAI's tile rule first fits an image into 2048x2048.
const OPENAI_TILE_RESIZE_MAX_SIDE: u64 = 2048;
/// Then shrinks it so the shortest side is 768 — what most screenshots land on.
const OPENAI_TILE_MAX_SHORT_SIDE: u64 = 768;
/// Then bills every 512px square of what is left.
const OPENAI_TILE_SIDE: u64 = 512;

/// OpenAI's patch rule reduces an image to 1600x1600, which at 50x50 patches is
/// exactly its 2500-patch budget, so no second pass is needed.
const OPENAI_PATCH_MAX_SIDE: u64 = 1600;
const OPENAI_PATCH_SIDE: u64 = 32;
/// Patches bill at 1.2 tokens each, rounded up; 12/10 keeps that exact.
const OPENAI_PATCH_TOKEN_NUMERATOR: u64 = 12;
const OPENAI_PATCH_TOKEN_DENOMINATOR: u64 = 10;

/// Fallback for providers that publish no image formula: Anthropic's own 28px
/// patch maths works out to about width * height / 784 and zai's patch maths
/// lands close by, so per-pixel 750 keeps the estimate a little high, never low.
const PIXELS_PER_IMAGE_TOKEN: u64 = 750;

/// How a provider bills an attached image, resolved once per estimate.
#[derive(Clone, Copy)]
enum ImageBilling {
	/// The request builder strips image blocks for this model, so they cost nothing.
	NotSent,
	/// OpenAI's tile rule: a base charge plus a rate per 512px tile.
	OpenAi { base: u64, tile: u64 },
	/// OpenAI's patch rule, for the current models the tile table predates.
	OpenAiPatches,
	/// Width * height / 750, a little above Anthropic's own rate: the stand-in
	/// for every provider without a rule of its own.
	PixelsPer750,
}

/// Billing for one message's images. Resolution builds a provider object, so a
/// message that carries no image skips it — the rule could not apply anyway.
fn image_billing_for(message: &crate::session::Message, model: Option<&str>) -> ImageBilling {
	if message.images.as_ref().is_some_and(|images| !images.is_empty()) {
		image_billing(model)
	} else {
		ImageBilling::NotSent
	}
}

fn image_billing(model: Option<&str>) -> ImageBilling {
	// An unresolvable model (unknown provider, unsupported name) is not known to
	// drop its images, so they are priced with the conservative figure.
	let Some(model) = model else {
		return ImageBilling::PixelsPer750;
	};
	let Ok((provider, actual_model)) = ProviderFactory::get_provider_for_model(model) else {
		return ImageBilling::PixelsPer750;
	};
	// The same predicate `with_vision` hands the provider, so the estimate counts
	// exactly the images that survive into the request.
	if !crate::session::model_utils::provider_supports_vision(provider.as_ref(), &actual_model) {
		return ImageBilling::NotSent;
	}
	if provider.name() != "openai" {
		// Every other provider, "chatgpt" (OpenAI through a login) included: its
		// served models are not the ones the published tile table describes.
		return ImageBilling::PixelsPer750;
	}
	match openai_tile_rate(&actual_model) {
		Some((base, tile)) => ImageBilling::OpenAi { base, tile },
		None => ImageBilling::OpenAiPatches,
	}
}

/// The published tile rates for the OpenAI models that still bill by tiles.
/// A dated snapshot (`gpt-4o-2024-08-06`) lands on its family; every other
/// current model is patch-based. The deprecated and nano multipliers
/// (gpt-4.1-mini 1.62, gpt-5-nano 1.5, o4-mini 1.72, gpt-4.1-nano 2.46) stay on
/// the 1.2 patch rate on purpose: they are being retired, so a table that would
/// outlive them is not worth the branch.
fn openai_tile_rate(model: &str) -> Option<(u64, u64)> {
	let model = model.to_ascii_lowercase();
	if is_model_family(&model, "gpt-4o-mini") {
		Some((2_833, 5_667))
	} else if is_model_family(&model, "gpt-4o") || is_model_family(&model, "gpt-4.1") {
		Some((85, 170))
	} else if ["gpt-5", "gpt-5.1"]
		.iter()
		.any(|family| is_model_family(&model, family))
	{
		Some((70, 140))
	} else if ["o1", "o1-pro", "o3"]
		.iter()
		.any(|family| is_model_family(&model, family))
	{
		Some((75, 150))
	} else {
		None
	}
}

/// Whether `model` is `family` or one of its dated snapshots, without taking a
/// sibling such as `gpt-5-mini` or `gpt-5.2` for the base `gpt-5` family.
fn is_model_family(model: &str, family: &str) -> bool {
	if model == family {
		return true;
	}
	// A dated snapshot appends -YYYY-MM-DD; a variant appends a word.
	match model.strip_prefix(family).and_then(|rest| rest.strip_prefix('-')) {
		Some(rest) => rest
			.split('-')
			.next()
			.is_some_and(|year| year.len() == 4 && year.chars().all(|c| c.is_ascii_digit())),
		None => false,
	}
}

/// Scale both sides by one factor so the longer side is at most `limit`, rounding
/// down, as the providers do before they count anything.
fn scale_longest_side_to(width: u64, height: u64, limit: u64) -> (u64, u64) {
	let longest = width.max(height);
	if longest <= limit {
		return (width, height);
	}
	(width * limit / longest, height * limit / longest)
}

/// Scale both sides by one factor so the shortest side is at most `limit`, rounding
/// down; the other side follows.
fn scale_shortest_side_to(width: u64, height: u64, limit: u64) -> (u64, u64) {
	let shortest = width.min(height);
	if shortest <= limit {
		return (width, height);
	}
	(width * limit / shortest, height * limit / shortest)
}

/// Tokens one attached image adds to the request. Dimensions are the post-resize
/// size actually sent; an attachment that carries none is priced at the
/// transmission cap, because a large image counted as free would let the context
/// grow past the provider's window unnoticed.
fn image_tokens(image: &ImageAttachment, billing: ImageBilling) -> usize {
	let (width, height) = image
		.dimensions
		.unwrap_or((ImageProcessor::MAX_WIDTH, ImageProcessor::MAX_HEIGHT));
	let (width, height) = (u64::from(width), u64::from(height));
	let tokens = match billing {
		ImageBilling::NotSent => return 0,
		ImageBilling::OpenAi { base, tile } => {
			let (width, height) = scale_longest_side_to(width, height, OPENAI_TILE_RESIZE_MAX_SIDE);
			let (width, height) = scale_shortest_side_to(width, height, OPENAI_TILE_MAX_SHORT_SIDE);
			base + tile * width.div_ceil(OPENAI_TILE_SIDE) * height.div_ceil(OPENAI_TILE_SIDE)
		}
		ImageBilling::OpenAiPatches => {
			let (width, height) = scale_longest_side_to(width, height, OPENAI_PATCH_MAX_SIDE);
			let patches = width.div_ceil(OPENAI_PATCH_SIDE) * height.div_ceil(OPENAI_PATCH_SIDE);
			(patches * OPENAI_PATCH_TOKEN_NUMERATOR).div_ceil(OPENAI_PATCH_TOKEN_DENOMINATOR)
		}
		ImageBilling::PixelsPer750 => width * height / PIXELS_PER_IMAGE_TOKEN,
	};
	tokens.max(MIN_IMAGE_TOKENS) as usize
}

fn message_tokens(message: &crate::session::Message, count_thinking: bool, billing: ImageBilling) -> usize {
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

	// Count image tokens if present, as the provider bills them
	if let Some(images) = &message.images {
		tokens += images.iter().map(|image| image_tokens(image, billing)).sum::<usize>();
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
	// Resolved once per estimate: provider lookup builds a provider object.
	let billing = image_billing(model);

	// Count each message
	for msg in messages {
		total += message_tokens(msg, count_thinking, billing);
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

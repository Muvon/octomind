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
use std::sync::{Mutex, OnceLock};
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

#[cfg(test)]
std::thread_local! {
	pub(crate) static TOKENIZED_BYTES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

// Simple token counter that uses tiktoken to estimate token counts
pub fn estimate_tokens(text: &str) -> usize {
	#[cfg(test)]
	TOKENIZED_BYTES.with(|bytes| bytes.set(bytes.get() + text.len()));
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
	message_tokens(
		message,
		true,
		ImageBilling::PixelsPer750,
		content_tokens(&message.content),
	)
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
		content_tokens(&message.content),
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

const OPENAI_PATCH_SIDE: u64 = 32;
/// OpenAI's default patch multiplier: 1.2 tokens per patch, exact as 12/10.
const OPENAI_PATCH_MULTIPLIER: (u64, u64) = (12, 10);
/// The largest side any OpenAI model accepts; a model that sets no patch budget
/// is never shrunk below it.
const OPENAI_MAX_PIXEL_SIDE: u64 = 65_535;

/// Fallback for providers that publish no image formula: Anthropic's own 28px
/// patch maths works out to about width * height / 784 and zai's patch maths
/// lands close by, so per-pixel 750 keeps the estimate a little high, never low.
const PIXELS_PER_IMAGE_TOKEN: u64 = 750;

/// One model's published patch rule: the pixel-dimension limit step A applies,
/// the patch budget step B resizes to (`None` for a model that sets none), and
/// the tokens one patch bills, exact as a fraction.
#[derive(Clone, Copy)]
struct OpenAiPatchRule {
	max_side: u64,
	patch_budget: Option<u64>,
	multiplier_num: u64,
	multiplier_den: u64,
}

/// Shorthand for the rows of `openai_patch_rule`.
const fn patch_rule(max_side: u64, patch_budget: Option<u64>, multiplier: (u64, u64)) -> OpenAiPatchRule {
	OpenAiPatchRule {
		max_side,
		patch_budget,
		multiplier_num: multiplier.0,
		multiplier_den: multiplier.1,
	}
}

/// How a provider bills an attached image, resolved once per estimate.
#[derive(Clone, Copy)]
enum ImageBilling {
	/// The request builder strips image blocks for this model, so they cost nothing.
	NotSent,
	/// OpenAI's tile rule: a base charge plus a rate per 512px tile.
	OpenAi { base: u64, tile: u64 },
	/// OpenAI's patch rule, with the limits of the model it prices.
	OpenAiPatches(OpenAiPatchRule),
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
		None => ImageBilling::OpenAiPatches(openai_patch_rule(&actual_model)),
	}
}

/// The published tile rates for the OpenAI models that still bill by tiles
/// (<https://developers.openai.com/api/docs/guides/images-vision>); octomind
/// sends no `detail`, so these are the `auto` rates. A dated snapshot
/// (`gpt-4o-2024-08-06`) lands on its family; every other current model is
/// patch-based. The deprecated multipliers (gpt-5-nano 1.5, o4-mini 1.72,
/// gpt-4.1-nano 2.46) stay on the 1.2 patch rate on purpose: they are being
/// retired, so a table that would outlive them is not worth the branch.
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

/// The published patch rule for every current OpenAI model
/// (<https://developers.openai.com/api/docs/guides/images-vision>), resolved once
/// per estimate: the pixel limit `auto` applies, the resizing patch budget that
/// comes with it, and the per-patch multiplier. Octomind sends no `detail`, so
/// `auto` is what is priced. A model neither table knows — every deprecated patch
/// model included — is not shrunk at all, which can only over-count.
fn openai_patch_rule(model: &str) -> OpenAiPatchRule {
	let model = model.to_ascii_lowercase();
	if ["gpt-6-astra", "gpt-5.6-sol", "gpt-5.6-terra", "gpt-5.6-luna"]
		.iter()
		.any(|family| is_model_family(&model, family))
	{
		// 65,535 px and no budget: the image is kept, and above 30,000 patches the
		// API rejects the request instead of resizing it.
		patch_rule(OPENAI_MAX_PIXEL_SIDE, None, OPENAI_PATCH_MULTIPLIER)
	} else if is_model_family(&model, "gpt-5.5") {
		// Both limits apply: 6000 px and 10,000 patches.
		patch_rule(6_000, Some(10_000), OPENAI_PATCH_MULTIPLIER)
	} else if ["gpt-5.4", "gpt-5.4-mini", "gpt-5.4-nano"]
		.iter()
		.any(|family| is_model_family(&model, family))
	{
		// 2048 px and 2500 patches, as `high` detail would bill.
		patch_rule(2_048, Some(2_500), OPENAI_PATCH_MULTIPLIER)
	} else if is_model_family(&model, "gpt-5.2") {
		// 2048 px and 6144 patches at every detail level.
		patch_rule(2_048, Some(6_144), OPENAI_PATCH_MULTIPLIER)
	} else if is_model_family(&model, "gpt-4.1-mini") {
		// The one current model that bills 1.62 tokens a patch.
		patch_rule(2_048, Some(6_144), (162, 100))
	} else {
		patch_rule(OPENAI_MAX_PIXEL_SIDE, None, OPENAI_PATCH_MULTIPLIER)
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

/// Patches an image of this size spans: 32px squares, a partial one counted whole.
fn patch_count(width: u64, height: u64) -> u64 {
	width.div_ceil(OPENAI_PATCH_SIDE) * height.div_ceil(OPENAI_PATCH_SIDE)
}

/// Steps B and C of OpenAI's patch rule: the shrink factor `sqrt(32^2 * budget /
/// (width * height))`, adjusted by how far each side's patch count rests below the
/// floored one, and the integer pixel dimensions it leaves. f64 keeps full
/// precision until the final floor.
fn resize_to_patch_budget(width: u64, height: u64, patch_budget: u64) -> (u64, u64) {
	let side = OPENAI_PATCH_SIDE as f64;
	let (width_f, height_f) = (width as f64, height as f64);
	let shrink_factor = (side * side * patch_budget as f64 / (width_f * height_f)).sqrt();
	let width_patches = width_f * shrink_factor / side;
	let height_patches = height_f * shrink_factor / side;
	let adjusted = shrink_factor * (width_patches.floor() / width_patches).min(height_patches.floor() / height_patches);
	(
		(width_f * adjusted).floor() as u64,
		(height_f * adjusted).floor() as u64,
	)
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
		ImageBilling::OpenAiPatches(rule) => {
			// Step A: the pixel-dimension limit, then the patches it leaves.
			let (width, height) = scale_longest_side_to(width, height, rule.max_side);
			let patches = patch_count(width, height);
			// Step B: only a model with a budget resizes, and only above it. The
			// adjustment folds both floored sides back in, so the recount in step C
			// stays within the budget rather than a few patches over.
			let (width, height) = match rule.patch_budget {
				Some(budget) if patches > budget => resize_to_patch_budget(width, height, budget),
				_ => (width, height),
			};
			// Step C: count the patches of the integer dimensions step B left.
			let patches = patch_count(width, height);
			// Step D: bill every patch at the model's multiplier, rounded up.
			(patches * rule.multiplier_num).div_ceil(rule.multiplier_den)
		}
		ImageBilling::PixelsPer750 => width * height / PIXELS_PER_IMAGE_TOKEN,
	};
	tokens.max(MIN_IMAGE_TOKENS) as usize
}

fn content_tokens(content: &str) -> usize {
	if content.is_empty() {
		0
	} else {
		estimate_tokens(content)
	}
}

fn message_tokens(
	message: &crate::session::Message,
	count_thinking: bool,
	billing: ImageBilling,
	content_tokens: usize,
) -> usize {
	let mut tokens = 0;

	// Per-message overhead (OpenAI formula: 3 tokens for message formatting)
	tokens += 3;

	// Count role tokens
	tokens += estimate_tokens(&message.role);

	tokens += content_tokens;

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
	session_tokens(messages, true, None, None)
}

/// `estimate_session_tokens` as the provider serving `model` receives it.
pub fn estimate_sent_session_tokens(messages: &[crate::session::Message], model: &str) -> usize {
	session_tokens(
		messages,
		crate::session::model_utils::model_replays_thinking(model),
		Some(model),
		None,
	)
}

// The body is usually the expensive part (tool output). Cache only text that can amortize
// keeping an exact copy; all model-dependent fields are always counted from the request.
const MIN_CACHED_BODY_BYTES: usize = 256;
const MAX_CACHED_BODY_BYTES: usize = 256 * 1024;
const MAX_CACHED_MESSAGES: usize = 256;

struct CountedBody {
	text: Box<str>,
	tokens: usize,
}

/// Derived state owned by a live chat session, never journaled or shared across sessions.
#[derive(Default)]
pub(crate) struct TokenCountCache(Mutex<Vec<Option<CountedBody>>>);

impl TokenCountCache {
	pub(crate) fn estimate(
		&self,
		messages: &[crate::session::Message],
		tools: Option<&[crate::mcp::McpFunction]>,
		model: &str,
	) -> usize {
		full_context_tokens(
			messages,
			tools,
			crate::session::model_utils::model_replays_thinking(model),
			Some(model),
			Some(self),
		)
	}

	pub(crate) fn estimate_messages(&self, messages: &[crate::session::Message], model: &str) -> usize {
		session_tokens(
			messages,
			crate::session::model_utils::model_replays_thinking(model),
			Some(model),
			Some(self),
		)
	}
}

fn session_tokens(
	messages: &[crate::session::Message],
	count_thinking: bool,
	model: Option<&str>,
	cache: Option<&TokenCountCache>,
) -> usize {
	let mut total = 0;
	// Resolved once per estimate: provider lookup builds a provider object.
	let billing = image_billing(model);

	let mut bodies = cache.map(|cache| cache.0.lock().unwrap());
	if let Some(bodies) = &mut bodies {
		bodies.resize_with(messages.len().min(MAX_CACHED_MESSAGES), || None);
	}
	let mut remaining_bytes = MAX_CACHED_BODY_BYTES;
	for (index, msg) in messages.iter().enumerate() {
		let text = msg.content.as_str();
		let slot = bodies.as_mut().and_then(|bodies| bodies.get_mut(index));
		let body_tokens = match slot {
			Some(slot) if (MIN_CACHED_BODY_BYTES..=remaining_bytes).contains(&text.len()) => {
				remaining_bytes -= text.len();
				// Position finds a candidate, but only exact bytes can prove a hit.
				if let Some(body) = slot.as_ref().filter(|body| body.text.as_ref() == text) {
					body.tokens
				} else {
					let tokens = content_tokens(text);
					*slot = Some(CountedBody {
						text: text.into(),
						tokens,
					});
					tokens
				}
			}
			slot => {
				if let Some(slot) = slot {
					*slot = None;
				}
				content_tokens(text)
			}
		};
		total += message_tokens(msg, count_thinking, billing, body_tokens);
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
	full_context_tokens(messages, tools, true, None, None)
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
		None,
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
	cache: Option<&TokenCountCache>,
) -> usize {
	// Start with session tokens (includes all messages including system message)
	let mut total = session_tokens(messages, count_thinking, model, cache);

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

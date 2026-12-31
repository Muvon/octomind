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
use crate::session::image::{ImageAttachment, ImageData, SourceType};
use crate::session::Message;

fn msg(role: &str, content: &str) -> Message {
	Message {
		role: role.to_string(),
		content: content.to_string(),
		timestamp: 0,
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
fn empty_text_costs_nothing() {
	assert_eq!(estimate_tokens(""), 0);
}

#[test]
fn token_count_grows_with_text() {
	let short = estimate_tokens("hello world");
	let long = estimate_tokens(&"hello world ".repeat(50));
	assert!(short > 0);
	assert!(long > short * 10, "short={short} long={long}");
}

#[test]
fn provider_items_are_not_counted_as_transcript_text() {
	let plain = msg("assistant", "done");
	let mut with_provider_items = plain.clone();
	with_provider_items.provider_items = Some(serde_json::json!([
		{"type": "reasoning", "encrypted_content": "opaque-ciphertext-".repeat(10_000)}
	]));

	assert_eq!(
		estimate_message_tokens(&with_provider_items),
		estimate_message_tokens(&plain)
	);
	assert_eq!(
		estimate_sent_message_tokens(&with_provider_items, "openai:gpt-5"),
		estimate_sent_message_tokens(&plain, "openai:gpt-5")
	);
}

#[test]
fn truncate_returns_input_untouched_when_under_cap() {
	let text = "a short sentence";
	assert_eq!(truncate_to_tokens(text, 1_000), text);
}

#[test]
fn truncate_never_exceeds_the_cap() {
	let text = "The quick brown fox jumps over the lazy dog. ".repeat(50);
	for cap in [1, 5, 32, 100] {
		let out = truncate_to_tokens(&text, cap);
		assert!(
			estimate_tokens(&out) <= cap,
			"cap={cap} produced {} tokens",
			estimate_tokens(&out)
		);
		assert!(text.starts_with(&out), "cap={cap} produced a non-prefix");
	}
}

#[test]
fn truncate_to_zero_is_empty() {
	assert_eq!(truncate_to_tokens("anything at all", 0), "");
}

#[test]
fn truncate_is_safe_on_multibyte_text() {
	// Emoji and CJK sit across several BPE tokens; decoding a cut token
	// sequence must not panic or produce invalid UTF-8.
	let text = "日本語のテキスト 🎉🎉🎉 más texto ".repeat(20);
	for cap in [1, 2, 3, 7, 40] {
		let out = truncate_to_tokens(&text, cap);
		assert!(text.starts_with(&out), "cap={cap} produced a non-prefix");
		assert!(
			estimate_tokens(&out) <= cap,
			"cap={cap} produced {} tokens",
			estimate_tokens(&out)
		);
	}
}

#[test]
fn message_tokens_include_the_per_message_overhead() {
	let empty = estimate_message_tokens(&msg("user", ""));
	// 3 formatting tokens + the role itself.
	assert_eq!(empty, 3 + estimate_tokens("user"));

	let with_content = estimate_message_tokens(&msg("user", "hello there"));
	assert_eq!(with_content, empty + estimate_tokens("hello there"));
}

#[test]
fn message_tokens_count_name_tool_calls_and_images() {
	let base = estimate_message_tokens(&msg("assistant", "text"));

	let mut named = msg("assistant", "text");
	named.name = Some("read_file".to_string());
	// name + 1 overhead token, per the OpenAI formula.
	assert_eq!(estimate_message_tokens(&named), base + estimate_tokens("read_file") + 1);

	let mut with_tools = msg("assistant", "text");
	with_tools.tool_calls = Some(serde_json::json!([{"name": "shell", "args": {"cmd": "ls"}}]));
	assert!(estimate_message_tokens(&with_tools) > base);

	let mut with_images = msg("user", "text");
	with_images.images = Some(vec![image(Some((1024, 1024))); 2]);
	// Priced from the sent dimensions, not a flat figure: without a provider,
	// each 1024x1024 image costs 1024 * 1024 / 750.
	assert_eq!(
		estimate_message_tokens(&with_images),
		estimate_message_tokens(&msg("user", "text")) + 2 * (1024 * 1024 / 750)
	);
}

fn image(dimensions: Option<(u32, u32)>) -> ImageAttachment {
	ImageAttachment {
		data: ImageData::Base64("x".to_string()),
		media_type: "image/png".to_string(),
		source_type: SourceType::Clipboard,
		dimensions,
		size_bytes: None,
	}
}

/// Tokens the listed images add to a message, priced as the given model's provider would.
fn image_cost(dimensions: &[Option<(u32, u32)>], model: Option<&str>) -> usize {
	let plain = msg("user", "text");
	let mut with_images = msg("user", "text");
	with_images.images = Some(dimensions.iter().copied().map(image).collect());
	let (base, counted) = match model {
		Some(model) => (
			estimate_sent_message_tokens(&plain, model),
			estimate_sent_message_tokens(&with_images, model),
		),
		None => (estimate_message_tokens(&plain), estimate_message_tokens(&with_images)),
	};
	counted - base
}

#[test]
fn openai_tile_models_apply_the_documented_resize() {
	// The shortest side is first scaled down to 768, so 1024x1024 becomes
	// 768x768 = 2x2 tiles and 1568x1568 lands on the same 2x2.
	assert_eq!(image_cost(&[Some((1024, 1024))], Some("openai:gpt-4o")), 85 + 170 * 4);
	assert_eq!(image_cost(&[Some((1568, 1568))], Some("openai:gpt-4o")), 85 + 170 * 4);
	// A short image keeps its size; tiles count per axis, partial tiles whole.
	assert_eq!(
		image_cost(&[Some((700, 1100))], Some("openai:gpt-4o")),
		85 + 170 * 2 * 3
	);
	// gpt-5 and gpt-5.1 bill the same rule at 70/140.
	assert_eq!(image_cost(&[Some((1024, 1024))], Some("openai:gpt-5")), 70 + 140 * 4);
	// gpt-4o-mini bills the low-detail rate for every image.
	assert_eq!(
		image_cost(&[Some((1024, 1024))], Some("openai:gpt-4o-mini")),
		2_833 + 5_667 * 4
	);
	// Dated snapshots match their family.
	assert_eq!(
		image_cost(&[Some((1024, 1024))], Some("openai:gpt-4o-2024-08-06")),
		85 + 170 * 4
	);
}

#[test]
fn openai_patch_models_follow_their_own_limits() {
	// gpt-5.2: 2048 px and 6144 patches, 1.2 tokens a patch at every detail
	// level. 1024x1024 is 32x32 patches.
	assert_eq!(image_cost(&[Some((1024, 1024))], Some("openai:gpt-5.2")), 1_229);
	// 4096 patches stay under its budget, so the square bills unreduced.
	assert_eq!(image_cost(&[Some((2048, 2048))], Some("openai:gpt-5.2")), 4_916);
	// The pixel limit does the work: 4096x512 fits to 2048x256, 512 patches.
	assert_eq!(image_cost(&[Some((4096, 512))], Some("openai:gpt-5.2")), 615);
	// 2560x1080 fits to 2048x864, 1728 patches.
	assert_eq!(image_cost(&[Some((2560, 1080))], Some("openai:gpt-5.2")), 2_074);

	// gpt-5.4: 2048 px and a 2500-patch budget, the high-detail limits on auto.
	// 4096 patches exceed it, so the square shrinks to 1600x1600 — 50x50.
	assert_eq!(image_cost(&[Some((2048, 2048))], Some("openai:gpt-5.4")), 3_000);
	// The pixel limit already brings 2560x1080 to 1728 patches, under the budget.
	assert_eq!(image_cost(&[Some((2560, 1080))], Some("openai:gpt-5.4")), 2_074);
	// 2048x1600 tells the documented factor from a plain sqrt(budget/patches):
	// 3200 patches shrink by sqrt(1024*2500/(2048*1600)) = 0.88388348, adjusted
	// to 0.875 by 56/56.5685 and 44/44.1942, leaving 1792x1400 = 56x44 patches.
	assert_eq!(image_cost(&[Some((2048, 1600))], Some("openai:gpt-5.4")), 2_957);

	// gpt-5.5: 6000 px and 10,000 patches, both applied.
	// 6000x6000 spans 35,344 patches, shrunk to 3200x3200 = 100x100.
	assert_eq!(image_cost(&[Some((6000, 6000))], Some("openai:gpt-5.5")), 12_000);
	assert_eq!(image_cost(&[Some((2048, 2048))], Some("openai:gpt-5.5")), 4_916);

	// gpt-6-astra: 65,535 px and no patch budget, so nothing is reduced.
	assert_eq!(image_cost(&[Some((2048, 2048))], Some("openai:gpt-6-astra")), 4_916);
	assert_eq!(image_cost(&[Some((4096, 512))], Some("openai:gpt-6-astra")), 2_458);

	// gpt-4.1-mini: gpt-5.2's limits at 1.62 tokens a patch.
	assert_eq!(image_cost(&[Some((2048, 2048))], Some("openai:gpt-4.1-mini")), 6_636);
}

#[test]
fn openai_patch_table_knows_every_listed_model() {
	// The 2500-patch row: gpt-5.4 and its mini and nano siblings, snapshots
	// included. A square of 4096 patches exceeds it and shrinks to 1600x1600.
	for model in ["gpt-5.4", "gpt-5.4-mini", "gpt-5.4-nano", "gpt-5.4-2026-03-01"] {
		let name = format!("openai:{model}");
		assert_eq!(image_cost(&[Some((2048, 2048))], Some(&name)), 3_000, "{model}");
	}

	// The unbudgeted 65,535-pixel row: astra and the 5.6 models keep the image.
	for model in ["gpt-6-astra", "gpt-5.6-sol", "gpt-5.6-terra", "gpt-5.6-luna"] {
		let name = format!("openai:{model}");
		assert_eq!(image_cost(&[Some((2048, 2048))], Some(&name)), 4_916, "{model}");
		assert_eq!(image_cost(&[Some((4096, 512))], Some(&name)), 2_458, "{model}");
	}

	// The fallback row: gpt-5-mini is neither the gpt-5 tile family nor listed,
	// so it takes 65,535 px and no budget, not the tile row's 630.
	assert_eq!(image_cost(&[Some((2048, 2048))], Some("openai:gpt-5-mini")), 4_916);

	// Largest input on every row: a 2048 fit leaves 2048x2048 = 4096 patches,
	// which a 2500 budget shrinks and a 6144 one does not; a 65,535 fit leaves
	// 2048x2048 patches unbudgeted, billed at 4_194_304 * 1.2 rounded up.
	assert_eq!(image_cost(&[Some((u32::MAX, u32::MAX))], Some("openai:gpt-5.2")), 4_916);
	assert_eq!(image_cost(&[Some((u32::MAX, u32::MAX))], Some("openai:gpt-5.4")), 3_000);
	assert_eq!(
		image_cost(&[Some((u32::MAX, u32::MAX))], Some("openai:gpt-5.5")),
		12_000
	);
	assert_eq!(
		image_cost(&[Some((u32::MAX, u32::MAX))], Some("openai:gpt-4.1-mini")),
		6_636
	);
	for model in ["gpt-6-astra", "gpt-5-mini"] {
		let name = format!("openai:{model}");
		assert_eq!(
			image_cost(&[Some((u32::MAX, u32::MAX))], Some(&name)),
			5_033_165,
			"{model}"
		);
	}
}

#[test]
fn anthropic_image_tokens_follow_the_pixel_formula() {
	// Anthropic publishes width * height / 750.
	assert_eq!(
		image_cost(&[Some((1000, 1000))], Some("anthropic:claude-sonnet-4-6")),
		1_333
	);
	assert_eq!(
		image_cost(&[Some((1568, 1568))], Some("anthropic:claude-sonnet-4-6")),
		3_278
	);
}

#[test]
fn providers_without_a_published_formula_use_the_pixel_estimate() {
	// zai publishes no image formula; its patch maths lands near w*h/750.
	// GLM-5.3-Flash is the multimodal one — plain glm-5.3 is text-only.
	assert_eq!(image_cost(&[Some((1000, 1000))], Some("zai:glm-5.3-flash")), 1_333);
	// An unresolvable model cannot be dispatched and takes the same fallback.
	assert_eq!(image_cost(&[Some((1000, 1000))], Some("no-such-provider:model")), 1_333);
	// So does the model-less estimate used where no provider is known.
	assert_eq!(image_cost(&[Some((1000, 1000))], None), 1_333);
}

#[test]
fn a_model_without_vision_receives_no_images() {
	// The request builder strips image blocks for a text-only model, so they
	// must not add tokens the provider never bills. DeepSeek V4 Pro is the
	// text-only sibling of the multimodal V4 Flash.
	assert_eq!(image_cost(&[Some((1568, 1568))], Some("deepseek:deepseek-v4-pro")), 0);
	assert_eq!(image_cost(&[None], Some("deepseek:deepseek-v4-pro")), 0);
}

#[test]
fn image_without_dimensions_is_priced_at_the_transmission_cap() {
	// Nothing recorded the sent size, so the estimate assumes the 1568 cap,
	// which the documented resize brings back down to 768x768.
	assert_eq!(image_cost(&[None], Some("openai:gpt-4o")), 85 + 170 * 4);
	// A patch model prices the same cap by its own rule: 1568x1568 is 49x49
	// patches, under gpt-5.2's budget.
	assert_eq!(image_cost(&[None], Some("openai:gpt-5.2")), 2_882);
	assert_eq!(image_cost(&[None], Some("anthropic:claude-sonnet-4-6")), 3_278);
}

#[test]
fn image_tokens_never_go_below_the_old_flat_estimate() {
	for model in [
		None,
		Some("openai:gpt-4o"),
		Some("openai:gpt-5.2"),
		Some("zai:glm-5.3-flash"),
	] {
		for size in [(0, 0), (1, 1), (10, 10), (300, 200)] {
			assert!(
				image_cost(&[Some(size)], model) >= 85,
				"model={model:?} size={size:?} undercounted"
			);
		}
	}
	// A tiny image costs nothing by the pixel formula; the floor applies.
	assert_eq!(image_cost(&[Some((10, 10))], Some("zai:glm-5.3-flash")), 85);
	// Zero-sized and maximum-sized inputs floor the same way on every rule:
	// no tiles and no patches bill nothing, and the pixel limit caps the largest.
	assert_eq!(image_cost(&[Some((0, 0))], Some("openai:gpt-4o")), 85);
	assert_eq!(image_cost(&[Some((0, 0))], Some("openai:gpt-5.2")), 85);
	// u32::MAX squared fits gpt-5.2's 2048 px limit to 2048x2048, 4096 patches.
	assert_eq!(image_cost(&[Some((u32::MAX, u32::MAX))], Some("openai:gpt-5.2")), 4_916);
	// A degenerate or oversized dimension pair still costs at least the floor.
	assert!(image_cost(&[Some((u32::MAX, u32::MAX))], Some("zai:glm-5.3-flash")) > 3_278);
}

#[test]
fn message_with_two_images_sums_both() {
	assert_eq!(
		image_cost(&[Some((1024, 1024)), Some((1024, 1024))], Some("openai:gpt-4o")),
		2 * (85 + 170 * 4)
	);
	// Different sizes add their own estimate.
	assert_eq!(
		image_cost(&[Some((1024, 1024)), Some((700, 1100))], Some("openai:gpt-4o")),
		(85 + 170 * 4) + (85 + 170 * 2 * 3)
	);
}

#[test]
fn session_tokens_add_priming_overhead_only_when_non_empty() {
	assert_eq!(estimate_session_tokens(&[]), 0);

	let messages = vec![msg("user", "hi"), msg("assistant", "hello")];
	let sum: usize = messages.iter().map(estimate_message_tokens).sum();
	assert_eq!(estimate_session_tokens(&messages), sum + 3);
}

#[test]
fn full_context_without_tools_equals_session_tokens() {
	let messages = vec![msg("user", "hi")];
	assert_eq!(
		estimate_full_context_tokens(&messages, None),
		estimate_session_tokens(&messages)
	);
}

#[test]
fn fallback_estimator_never_returns_zero_for_non_empty_text() {
	// Guards the degraded path: a zero estimate would make budget maths
	// treat arbitrarily large text as free.
	assert_eq!(fallback_token_count("abc"), 1);
	assert_eq!(fallback_token_count("12345678"), 2);
}

#[test]
fn estimate_tokens_counts_unicode_and_whitespace_text() {
	// CJK chars are individual BPE tokens; the count must be non-trivial.
	assert!(estimate_tokens("日本語のテキスト") >= 3);
	assert!(estimate_tokens("🎉🎉🎉") > 0);
	assert!(estimate_tokens("héllo wörld") > 0);
	// Whitespace-only text still encodes to tokens.
	assert!(estimate_tokens("   \n\t  ") > 0);
}

#[test]
fn truncate_of_empty_input_stays_empty() {
	assert_eq!(truncate_to_tokens("", 0), "");
	assert_eq!(truncate_to_tokens("", 100), "");
}

#[test]
fn message_tokens_count_thinking() {
	let base = estimate_message_tokens(&msg("assistant", "text"));
	let mut with_thinking = msg("assistant", "text");
	with_thinking.thinking = Some(serde_json::json!({"reasoning": "deep thoughts about the problem"}));
	assert!(estimate_message_tokens(&with_thinking) > base);
}

fn tool(name: &str) -> crate::mcp::McpFunction {
	crate::mcp::McpFunction {
		name: name.to_string(),
		freeform: None,
		annotations: None,
		description: format!("Description for {name}"),
		parameters: serde_json::json!({"type": "object", "properties": {}}),
	}
}

#[test]
fn full_context_with_empty_tool_list_adds_only_array_overhead() {
	let messages = vec![msg("user", "hi")];
	assert_eq!(
		estimate_full_context_tokens(&messages, Some(&[])),
		estimate_session_tokens(&messages) + 10
	);
}

#[test]
fn full_context_tool_overhead_is_linear_per_tool() {
	let messages = vec![msg("user", "hi")];
	let one = [tool("shell")];
	let two = [tool("shell"), tool("shell")];
	let with_one = estimate_full_context_tokens(&messages, Some(&one));
	let with_two = estimate_full_context_tokens(&messages, Some(&two));
	assert!(with_one > estimate_session_tokens(&messages));
	// A second identical tool adds exactly its JSON tokens + 5 formatting
	// tokens; the +10 tools-array overhead is constant.
	let tool_json = serde_json::to_string(&serde_json::json!({
		"name": "shell",
		"description": "Description for shell",
		"input_schema": one[0].parameters,
	}))
	.expect("serialize tool json");
	assert_eq!(with_two - with_one, estimate_tokens(&tool_json) + 5);
}

#[test]
fn tool_definition_tokens_match_full_context_overhead() {
	let messages = vec![msg("user", "hi")];
	let one = [tool("shell")];
	let with_one = estimate_full_context_tokens(&messages, Some(&one));
	assert_eq!(tool_definition_tokens(&[]), 10);
	assert_eq!(
		tool_definition_tokens(&one),
		with_one - estimate_session_tokens(&messages)
	);
}

fn template_config() -> crate::config::Config {
	let mut config: crate::config::Config =
		toml::from_str(include_str!("../../config-templates/default.toml")).expect("parse default config template");
	config.build_role_map();
	config
}

#[tokio::test]
async fn threshold_validation_is_disabled_when_threshold_is_zero() {
	let mut config = template_config();
	config.max_session_tokens_threshold = 0;
	validate_session_token_threshold(&config, "assistant", std::path::Path::new("."))
		.await
		.expect("zero threshold must skip validation entirely");
}

#[tokio::test]
async fn threshold_validation_rejects_a_tiny_threshold() {
	let mut config = template_config();
	config.max_session_tokens_threshold = 1;
	let dir = tempfile::tempdir().expect("tempdir");
	let err = validate_session_token_threshold(&config, "assistant", dir.path())
		.await
		.expect_err("threshold of 1 must be rejected");
	let message = format!("{err:#}");
	assert!(message.contains("max_session_tokens_threshold (1)"), "{message}");
	assert!(message.contains("role 'assistant'"), "{message}");
}

#[tokio::test]
async fn default_template_threshold_passes_its_own_validation() {
	let config = template_config();
	let dir = tempfile::tempdir().expect("tempdir");
	validate_session_token_threshold(&config, "assistant", dir.path())
		.await
		.expect("shipped default threshold must satisfy the 2x safety check");
}

#[tokio::test]
async fn minimum_tokens_cover_system_prompt_and_request_overhead() {
	let config = template_config();
	let dir = tempfile::tempdir().expect("tempdir");
	let minimum = calculate_minimum_session_tokens(&config, "assistant", dir.path())
		.await
		.expect("minimum calculation");
	let (_, _, _, system_prompt) = config.get_role_config("assistant");
	let system_tokens = estimate_tokens(system_prompt);
	// request_overhead (50) + at least the welcome message's 20-token
	// structure cost — the welcome message is always present.
	assert!(minimum >= system_tokens + 70);
}

#[test]
fn model_replays_thinking_comes_from_the_provider() {
	use crate::session::model_utils::model_replays_thinking;
	// Answered by `AiProvider::replays_thinking`; models must be ones the
	// provider resolves (strict pricing tables on DeepSeek and Z.AI), and an
	// unresolvable model counts nothing rather than guessing.
	assert!(!model_replays_thinking("zai:not-a-model"));
	assert!(!model_replays_thinking("no-provider-prefix"));
	assert!(model_replays_thinking("zai:glm-5.3"));
	assert!(model_replays_thinking("deepseek:deepseek-flash"));
	assert!(model_replays_thinking("moonshot:kimi-k2.7"));
	assert!(model_replays_thinking("ollama:kimi-k2.6"));
	assert!(!model_replays_thinking("moonshot:kimi-k2-turbo"));
	assert!(!model_replays_thinking("ollama:minimax-m3"));
	assert!(!model_replays_thinking("alibaba:deepseek-v4-flash-0731"));
	assert!(!model_replays_thinking("openrouter:deepseek/deepseek-v4-flash-0731"));
	assert!(!model_replays_thinking("anthropic:claude-opus-5"));
	assert!(!model_replays_thinking("octohub:auto"));
}

#[test]
fn sent_estimate_counts_thinking_only_where_the_provider_replays_it() {
	let mut message = msg("assistant", "short answer");
	let reasoning = "step ".repeat(2000);
	message.thinking = Some(serde_json::json!({"content": reasoning, "tokens": 2000}));
	let without = estimate_message_tokens(&msg("assistant", "short answer"));
	let stored = estimate_message_tokens(&message);
	assert!(stored > without + 1000, "stored size still carries the reasoning");

	let dropped = estimate_sent_message_tokens(&message, "alibaba:deepseek-v4-flash-0731");
	assert_eq!(
		dropped, without,
		"a provider that drops thinking is billed for none of it"
	);

	let replayed = estimate_sent_message_tokens(&message, "zai:glm-5.3");
	assert!(
		replayed > without + 1000,
		"a replaying provider is billed for the reasoning text"
	);
	assert!(
		replayed <= stored,
		"the wire form is the bare string, never more than the stored JSON"
	);

	let messages = vec![msg("system", "sys"), message.clone(), msg("user", "next")];
	assert!(
		estimate_sent_session_tokens(&messages, "alibaba:deepseek-v4-flash-0731")
			< estimate_sent_session_tokens(&messages, "zai:glm-5.3")
	);
	assert!(
		estimate_sent_full_context_tokens(&messages, None, "alibaba:deepseek-v4-flash-0731")
			< estimate_full_context_tokens(&messages, None)
	);
}

#[test]
fn tiny_budgets_fall_back_to_plain_prefix_truncation() {
	let text = "word ".repeat(1_000);
	assert_eq!(truncate_preserving_edges(&text, 0), "");
	assert_eq!(truncate_preserving_edges("", 100), "");

	// A budget that cannot fit head, marker and tail keeps a plain prefix
	// instead of a marker with nothing around it.
	let out = truncate_preserving_edges(&text, 3);
	assert!(!out.contains("middle omitted"));
	assert_eq!(out, truncate_to_tokens(&text, 3));
	assert!(estimate_tokens(&out) <= 3);
}

#[test]
fn suffix_to_tokens_returns_whole_text_under_budget_and_a_suffix_over() {
	let text = "HEAD middle TAIL";
	assert_eq!(suffix_to_tokens(text, 0), "");
	assert_eq!(suffix_to_tokens(text, 10_000), text);

	let long = "token ".repeat(500);
	let suffix = suffix_to_tokens(&long, 5);
	assert!(!suffix.is_empty());
	assert!(long.ends_with(suffix), "the suffix is a real tail of the text");
	assert!(estimate_tokens(suffix) <= 5);
}

#[test]
fn edge_truncation_keeps_both_ends_behind_one_marker() {
	let text = format!("HEAD {} TAIL", "middle ".repeat(2_000));
	let bounded = truncate_preserving_edges(&text, 100);
	assert!(bounded.starts_with("HEAD"));
	assert!(bounded.ends_with("TAIL"));
	assert!(bounded.contains("middle omitted"));
	assert!(estimate_tokens(&bounded) <= 100);
}

#[test]
fn edge_truncation_shrinks_the_tail_until_the_combined_text_fits() {
	let text: String = (1..=120)
		.map(|i| format!("token-heavy line {i} with padding words"))
		.collect::<Vec<_>>()
		.join("\n");
	assert!(estimate_tokens(&text) > 60);

	for max_tokens in 14..=40 {
		let out = truncate_preserving_edges(&text, max_tokens);
		assert!(
			out.contains("middle omitted"),
			"both ends are kept behind one marker at budget {max_tokens}"
		);
		assert!(
			estimate_tokens(&out) <= max_tokens,
			"budget {max_tokens} exceeded: {}",
			estimate_tokens(&out)
		);
		assert!(out.starts_with("token"), "the start survives at budget {max_tokens}");
	}
	let roomy = truncate_preserving_edges(&text, 40);
	assert!(roomy.contains("line 120"), "the end survives: {roomy}");
}

#[test]
fn cached_body_counts_follow_message_and_request_changes() {
	let cache = TokenCountCache::default();
	let tool = crate::mcp::McpFunction {
		name: "view".to_string(),
		description: "Read a fixture".to_string(),
		parameters: serde_json::json!({"type": "object"}),
		freeform: None,
		annotations: None,
	};
	let mut messages = vec![
		msg("system", "Inspect parser failures"),
		msg("assistant", &"word ".repeat(300)),
	];
	let check = |messages: &[Message], tools: Option<&[crate::mcp::McpFunction]>, model: &str| {
		let raw = estimate_sent_full_context_tokens(messages, tools, model);
		assert_eq!(cache.estimate(messages, tools, model), raw);
		assert_eq!(
			cache.estimate_messages(messages, model),
			estimate_sent_session_tokens(messages, model)
		);
		raw
	};
	const OPENAI: &str = "openai:gpt-4.1";
	assert_eq!(check(&[], None, OPENAI), 0);
	let before = check(&messages, None, OPENAI);
	let replacement = "a+b-c".repeat(300);
	assert_eq!(messages[1].content.len(), replacement.len());
	messages[1].content = replacement;
	let edited = check(&messages, None, OPENAI);
	assert_ne!(before, edited);
	assert!(check(&messages, Some(&[]), OPENAI) > edited);
	assert!(check(&messages, Some(&[tool]), OPENAI) > check(&messages, Some(&[]), OPENAI));

	messages[1].name = Some("parser".to_string());
	messages[1].tool_calls = Some(serde_json::json!([{"name":"view", "arguments":{"path":"parser.rs"}}]));
	messages[1].thinking = Some(serde_json::json!({"content": "reasoning ".repeat(500)}));
	let plain = check(&messages, None, OPENAI);
	assert_ne!(plain, edited);
	messages[1].images = Some(vec![image(None), image(Some((1024, 1024)))]);
	let visual = check(&messages, None, OPENAI);
	assert!(visual > plain);
	assert_ne!(visual, check(&messages, None, "zai:glm-5.3"));
	assert_ne!(visual, check(&messages, None, "alibaba:deepseek-v4-flash-0731"));
	assert_eq!(check(&messages, None, OPENAI), visual);

	messages.push(msg("user", "next"));
	assert!(check(&messages, None, OPENAI) > visual);
	messages[1].content.clear();
	check(&messages, None, OPENAI);
	assert!(cache.0.lock().unwrap()[1].is_none());
	messages.remove(1);
	check(&messages, None, OPENAI);
	assert_eq!(check(&[], None, OPENAI), 0);
	assert!(cache.0.lock().unwrap().is_empty());
}

#[test]
fn body_cache_bounds_retention_without_changing_the_estimate() {
	let cache = TokenCountCache::default();
	let model = "openai:gpt-4.1";
	let text = " x".repeat(MAX_CACHED_BODY_BYTES / 2 + 1);
	for len in [
		MIN_CACHED_BODY_BYTES - 1,
		MIN_CACHED_BODY_BYTES,
		MAX_CACHED_BODY_BYTES,
		MAX_CACHED_BODY_BYTES + 1,
	] {
		let messages = [msg("tool", &text[..len])];
		assert_eq!(
			cache.estimate_messages(&messages, model),
			estimate_sent_session_tokens(&messages, model)
		);
		assert_eq!(
			cache.0.lock().unwrap()[0].is_some(),
			(MIN_CACHED_BODY_BYTES..=MAX_CACHED_BODY_BYTES).contains(&len)
		);
	}

	let mut messages = vec![msg("tool", &text[..MAX_CACHED_BODY_BYTES - MIN_CACHED_BODY_BYTES]); 1];
	messages.extend([
		msg("tool", &text[..MIN_CACHED_BODY_BYTES]),
		msg("tool", &text[..MIN_CACHED_BODY_BYTES]),
	]);
	assert_eq!(
		cache.estimate_messages(&messages, model),
		estimate_sent_session_tokens(&messages, model)
	);
	assert_eq!(cache.0.lock().unwrap().iter().filter(|slot| slot.is_some()).count(), 2);

	let messages = vec![msg("tool", &text[..MIN_CACHED_BODY_BYTES]); MAX_CACHED_MESSAGES + 1];
	assert_eq!(
		cache.estimate_messages(&messages, model),
		estimate_sent_session_tokens(&messages, model)
	);
	assert_eq!(cache.0.lock().unwrap().len(), MAX_CACHED_MESSAGES);
	assert!(cache.0.lock().unwrap().last().unwrap().is_some());
}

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

// Cost tracking module - extracted from response.rs for better modularity

use crate::config::Config;
use crate::log_debug;
use crate::session::chat::session::ChatSession;
use crate::session::ProviderExchange;
use anyhow::Result;

pub struct CostTracker;

impl CostTracker {
	/// Handle cost and token tracking from a provider exchange
	pub fn track_exchange_cost(
		chat_session: &mut ChatSession,
		exchange: &ProviderExchange,
		_config: &Config,
	) -> Result<()> {
		// Subagents, layers and the supervisor spend without a `&mut Session` in
		// hand; bank it into the total here so spending thresholds and every
		// cost readout see the session's real bill.
		chat_session.session.fold_external_spend();
		chat_session.estimated_cost = chat_session.session.info.total_cost;

		chat_session
			.session
			.info
			.record_main_cost(exchange.usage.as_ref().and_then(|usage| usage.cost));
		chat_session.estimated_cost = chat_session.session.info.total_cost;

		if let Some(usage) = &exchange.usage {
			// Simple token extraction with clean provider interface
			let cache_read_tokens = usage.cache_read_tokens;
			let cache_write_tokens = usage.cache_write_tokens;

			// Track API time if available
			if let Some(api_time_ms) = usage.request_time_ms {
				chat_session.session.info.total_api_time_ms += api_time_ms;
			}

			// Every exchange with usage data = one completed API call.
			// This is the single authoritative increment point for the initial call path
			// (api_executor → CostTracker). Follow-up calls go through messages.rs which
			// also increments here via add_assistant_message, so both paths are covered.
			chat_session.session.info.total_api_calls += 1;
			crate::session::cache_keepalive::record_cache_touch(chat_session, exchange);

			// Update session token counts using cache manager
			let cache_manager = crate::session::cache::CacheManager::new();
			cache_manager.update_token_tracking(
				&mut chat_session.session,
				usage.input_tokens, // Non-cached input tokens
				usage.output_tokens,
				cache_read_tokens,
				cache_write_tokens,
				usage.reasoning_tokens,
			);
			// Update cost and emit one compact diagnostic for the whole exchange.
			let cost_summary = usage
				.cost
				.map(|value| format!("${value:.5}"))
				.unwrap_or_else(|| "unreported".to_string());
			let latency = usage
				.request_time_ms
				.map(|value| format!("{value}ms"))
				.unwrap_or_else(|| "unreported".to_string());
			log_debug!(
				"Provider usage: provider={}, input={}, output={}, cache_read={}, cache_write={}, reasoning={}, cost={}, session_total=${:.5}, latency={}",
				exchange.provider,
				usage.input_tokens,
				usage.output_tokens,
				usage.cache_read_tokens,
				usage.cache_write_tokens,
				usage.reasoning_tokens,
				cost_summary,
				chat_session.session.info.total_cost,
				latency
			);
		} else {
			log_debug!("Provider usage: provider={}, usage unavailable", exchange.provider);
		}

		Ok(())
	}

	/// Compact cost snapshot at a turn boundary (end of response, Ctrl+C
	/// cancellation). Delegates to the full breakdown so the user sees the
	/// same `· $X · input $Y · output $Z` (or `· $X · N in · N out` for
	/// unknown-pricing models) on every cost-emit point.
	pub fn display_cost_line(chat_session: &ChatSession) {
		let total_cost = chat_session.session.info.total_cost;
		if total_cost > 0.0 {
			Self::display_cost_breakdown(chat_session);
		}
	}

	/// Show cost + breakdown on a single line after tool execution. Replaces
	/// the previous two-line banner+breakdown (`── cost: $X ──` + `cost: $X
	/// total (…)`) which was noisy and redundant.
	pub fn display_intermediate_cost_breakdown(chat_session: &ChatSession) {
		let total_cost = chat_session.session.info.total_cost;
		if total_cost <= 0.0 {
			return;
		}
		Self::display_cost_breakdown(chat_session);
	}

	/// Display compression result with consistent formatting
	///
	/// Formats compression messages to match cost display style with separator lines.
	/// Uses type-specific colors for visual distinction.
	///
	/// # Arguments
	/// * `compression_type` - Type of compression: "Task", "Phase", "Project", "Conversation"
	/// * `metrics` - Compression metrics (messages removed, tokens saved, ratio)
	pub fn display_compression_result(
		compression_type: &str,
		metrics: &crate::mcp::core::plan::compression::CompressionMetrics,
	) {
		use crate::log_info;
		use colored::Colorize;

		// Type-specific colors for visual distinction
		let type_label = match compression_type {
			"Task" => "task".bright_cyan(),
			"Phase" => "phase".bright_magenta(),
			"Project" => "project".bright_yellow(),
			"Conversation" => "conversation".bright_green(),
			_ => compression_type.bright_white(),
		};

		// Format numbers with proper styling
		let msgs_removed = format!("{}", metrics.messages_removed).bright_white();
		let tokens_saved = format!("{}", metrics.tokens_saved).bright_green();
		let ratio_pct = format!("{:.1}%", metrics.compression_ratio * 100.0).bright_yellow();

		// Display with consistent dot style matching cost display
		let dot = "·".bright_black();
		log_info!(
			"{} {} compression: {} msgs → {} tokens saved ({} reduction)",
			dot,
			type_label,
			msgs_removed,
			tokens_saved,
			ratio_pct
		);
	}

	/// Display session usage statistics in the unified command-output block style
	/// (╭ session usage · model · │ rows · ╰).
	pub fn display_session_usage(chat_session: &ChatSession) {
		use crate::session::chat::format_number;
		use crate::session::chat::formatting::format_duration;
		use crate::session::chat::tool_display::{block_close_ok, block_open, block_row, key_width};
		use colored::Colorize;

		println!();

		let info = &chat_session.session.info;
		let cache_read = info.cache_read_tokens;
		let cache_write = info.cache_write_tokens;
		let completion = info.output_tokens;
		let reasoning = info.reasoning_tokens;
		let total_prompt = info.prompt_tokens();
		let total = info.total_tokens();

		block_open("session usage", Some(&info.model));
		let kw = key_width([
			"tokens",
			"prompt",
			"completion",
			"cache write",
			"reasoning",
			"cache read",
			"cost",
			"time",
		]);
		let dot = "·".bright_black();

		block_row("tokens", &format!("{} total", format_number(total).bright_white()), kw);
		block_row(
			"prompt",
			&format!(
				"{} ({} cache read)",
				format_number(total_prompt).bright_blue(),
				format_number(cache_read).bright_magenta()
			),
			kw,
		);
		block_row("completion", &format_number(completion).bright_green().to_string(), kw);
		if cache_write > 0 {
			block_row("cache write", &format_number(cache_write).bright_cyan().to_string(), kw);
		}
		if reasoning > 0 {
			block_row("reasoning", &format_number(reasoning).white().to_string(), kw);
		}
		if cache_read > 0 && total_prompt > 0 {
			let saving_pct = (cache_read as f64 / total_prompt as f64) * 100.0;
			block_row(
				"cache read",
				&format!(
					"{:.1}% of prompt {} {} tokens saved",
					saving_pct,
					dot,
					format_number(cache_read).bright_green()
				),
				kw,
			);
		}
		block_row(
			"cost",
			&format!("${:.5}", info.total_cost).bright_yellow().to_string(),
			kw,
		);

		let total_time_ms = info.total_api_time_ms + info.total_tool_time_ms + info.total_layer_time_ms;
		if total_time_ms > 0 {
			block_row(
				"time",
				&format!(
					"{} {} api {} {} {} tools {} {} processing",
					format_duration(total_time_ms).bright_white(),
					dot,
					format_duration(info.total_api_time_ms).bright_blue(),
					dot,
					format_duration(info.total_tool_time_ms).bright_green(),
					dot,
					format_duration(info.total_layer_time_ms).bright_magenta(),
				),
				kw,
			);
		}

		block_close_ok("session usage", Some(&format!("${:.5}", info.total_cost)));
		println!();
	}

	/// Display the cost line: the session total, then its parts.
	///
	/// The parts are the sums kept per call in `priced_usage`, each call priced
	/// for the model that made it. The "saved" figure is what cache reads would
	/// have cost at the full input rate minus what they cost at the cache-read
	/// rate.
	///
	/// When no call had a reference price (custom / local / unknown provider),
	/// only the authoritative `total_cost` (set by the provider via `usage.cost`)
	/// is shown, with token counts -- no fabricated breakdown.
	fn display_cost_breakdown(chat_session: &ChatSession) {
		use crate::log_info;

		let total_cost = chat_session.session.info.total_cost;
		let info = &chat_session.session.info;
		let non_cached_input = info.input_tokens;
		let cache_read = info.cache_read_tokens;
		let cache_write = info.cache_write_tokens;
		let output = info.output_tokens;

		if non_cached_input + cache_read + cache_write + output == 0 {
			return;
		}

		let priced = &info.priced_usage;
		if *priced == crate::session::PricedUsage::default() {
			use colored::Colorize;
			// No priced call, so we can't split cost by component. But token
			// counts are still a useful state snapshot, so we surface them:
			// `· $X · N in · N out [· N cache]`.
			let dot = "·".bright_black();
			let in_total = non_cached_input + cache_read;
			let in_label = crate::session::chat::format_number(in_total);
			let out_label = crate::session::chat::format_number(output);
			if cache_read > 0 || cache_write > 0 {
				let cache_label = crate::session::chat::format_number(cache_read + cache_write);
				log_info!(
					"{} ${:.5} {} {} in {} {} out {} {} cache",
					dot,
					total_cost,
					dot,
					in_label,
					dot,
					out_label,
					dot,
					cache_label
				);
			} else {
				log_info!(
					"{} ${:.5} {} {} in {} {} out",
					dot,
					total_cost,
					dot,
					in_label,
					dot,
					out_label
				);
			}
			return;
		}

		// Compact breakdown: `· $0.48 total · input $0.05 · output $0.22 …`
		// Each part separated by middle dots; no parens, no commas.
		use colored::Colorize;
		let dot = "·".bright_black();
		let mut parts: Vec<String> = Vec::with_capacity(5);
		if priced.input > 0.0 {
			parts.push(format!("input ${:.5}", priced.input));
		}
		if priced.output > 0.0 {
			parts.push(format!("output ${:.5}", priced.output));
		}
		if priced.cache_write > 0.0 {
			parts.push(format!("cache write ${:.5}", priced.cache_write));
		}
		if priced.cache_read > 0.0 {
			parts.push(format!("cache read ${:.5}", priced.cache_read));
		}
		if priced.cache_savings > 0.0 {
			parts.push(format!("saved ${:.5}", priced.cache_savings));
		}

		let joiner = format!(" {} ", dot);
		if parts.is_empty() {
			log_info!("{} ${:.5}", dot, total_cost);
		} else {
			log_info!("{} ${:.5} {} {}", dot, total_cost, dot, parts.join(&joiner));
		}
	}
}

#[cfg(test)]
#[path = "cost_tracker_tests.rs"]
mod tests;

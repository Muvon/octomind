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

// Info command handler

use super::super::core::ChatSession;
use super::{CommandOutput, CommandResult, InfoTiming, PluginRows, SessionUsageWindows};
use crate::config::Config;
use crate::session::report::UsageTotals;
use anyhow::Result;
use chrono::{Datelike, Local};

const DAY_SECS: u64 = 24 * 60 * 60;
const WEEK_SECS: u64 = 7 * DAY_SECS;

pub async fn handle_info(session: &mut ChatSession, config: &Config) -> Result<CommandResult> {
	// Pick up subagent/supervisor spend banked since the last API call so the
	// session line is the real total, not just the main agent's share.
	session.session.fold_external_spend();
	super::agents::sync_history(&mut session.session.info);
	let plugins = plugin_rows(session).await;
	let usage_windows = usage_windows(session).await?;
	let info = &session.session.info;

	let tokens_used = info.total_tokens();
	// Real throughput: generated tokens (visible + reasoning) over the summed
	// request wall time. Reasoning tokens are produced inside the same request
	// window, so excluding them understates thinking models by their share.
	let tokens_per_second = if info.total_api_time_ms > 0 {
		(info.output_tokens + info.reasoning_tokens) as f64 / (info.total_api_time_ms as f64 / 1000.0)
	} else {
		0.0
	};
	let timing = InfoTiming {
		model_time_ms: info.total_api_time_ms,
		turn_model_time_ms: info.supervisor_accounting.turn_time.main_api_time_ms,
		split_turns: info.supervisor_accounting.turn_time.completed,
		split_time_ms: info.supervisor_accounting.turn_time.total_time_ms,
		supervisor_blocking_time_ms: info.supervisor_accounting.turn_time.blocking_supervisor_time_ms,
		tools_runtime_time_ms: info
			.supervisor_accounting
			.turn_time
			.total_time_ms
			.saturating_sub(info.supervisor_accounting.turn_time.main_api_time_ms)
			.saturating_sub(info.supervisor_accounting.turn_time.blocking_supervisor_time_ms),
		requests: info.total_api_calls,
		avg_request_time_ms: if info.total_api_calls > 0 {
			info.total_api_time_ms / info.total_api_calls as u64
		} else {
			0
		},
		completed_turns: info.turn_timing.completed,
		total_turn_time_ms: info.turn_timing.total_time_ms,
		avg_turn_time_ms: info.turn_timing.average_time_ms(),
		last_turn_time_ms: info.turn_timing.last_time_ms,
	};

	let total_compressions = info.compression_stats.total_compressions();
	let avg_tokens_per_compression = if total_compressions > 0 {
		info.compression_stats.total_tokens_saved as f64 / total_compressions as f64
	} else {
		0.0
	};
	let avg_tokens_per_tool = if info.tool_calls > 0 {
		info.output_tokens as f64 / info.tool_calls as f64
	} else {
		0.0
	};
	let avg_tokens_per_response = if info.total_api_calls > 0 {
		info.output_tokens as f64 / info.total_api_calls as f64
	} else {
		0.0
	};
	let avg_input_tokens = if info.total_api_calls > 0 {
		info.input_tokens as f64 / info.total_api_calls as f64
	} else {
		0.0
	};
	// Estimate cache savings: approximate cost of cache_read_tokens if they had been
	// charged at the full input rate. The 3x weight for output tokens reflects typical
	// provider pricing (output tokens cost ~3x input tokens).
	let cache_savings = if info.cache_read_tokens > 0 && info.input_tokens > 0 && info.total_cost > 0.0 {
		let total_weighted = (info.input_tokens as f64) + (info.output_tokens as f64 * 3.0);
		if total_weighted > 0.0 {
			let estimated_input_rate = info.total_cost / total_weighted;
			info.cache_read_tokens as f64 * estimated_input_rate
		} else {
			0.0
		}
	} else {
		0.0
	};

	let compression_stats =
		if info.compression_stats.total_compressions() > 0 || info.compression_stats.input_tokens > 0 {
			Some(info.compression_stats.clone())
		} else {
			None
		};

	// Collect cache marker stats
	let cache_manager = crate::session::cache::CacheManager::new();
	let cache_stats = cache_manager.get_cache_statistics_with_config(&session.session, Some(config));
	Ok(CommandResult::HandledWithOutput(Box::new(CommandOutput::Info {
		session_name: info.name.clone(),
		model: info.model.clone(),
		role: session.role.clone(),
		tokens_input: info.input_tokens,
		tokens_output: info.output_tokens,
		tokens_used,
		tokens_cached: info.cache_read_tokens,
		tokens_cache_write: info.cache_write_tokens,
		tokens_reasoning: info.reasoning_tokens,
		total_cost: info.total_cost,
		main_cost: info.main_cost,
		usage_windows,
		cache_savings,
		tokens_per_second,
		timing,
		avg_tokens_per_compression,
		avg_tokens_per_tool,
		avg_tokens_per_response,
		avg_input_tokens,
		compression_stats,
		cache_markers_system: cache_stats.system_markers as u64,
		cache_markers_tool: cache_stats.tool_markers as u64,
		cache_markers_content: cache_stats.content_markers as u64,
		cache_non_cached_tokens: cache_stats.current_non_cached_tokens,
		agents_stats: super::agents::get_agents_stats(&info.agent_runs),
		keepalive: session.wait_history.report(),
		supervisor_accounting: crate::session::accounting::report::SupervisorReport::for_session(info),
		plugins,
	})))
}

/// What the session used in the last 24 hours, the last 7 days and the
/// current calendar month, read from the usage snapshots in its log.
async fn usage_windows(session: &mut ChatSession) -> Result<SessionUsageWindows> {
	let totals = UsageTotals::of(&session.session.info);
	let Some(session_log) = session.session.session_file.as_ref().filter(|file| file.exists()) else {
		session.usage_history = Default::default();
		// The log is created by the first message: without one there are no
		// earlier totals to subtract, and every period holds everything.
		return Ok(SessionUsageWindows {
			last_24h: totals,
			last_7d: totals,
			this_month: totals,
		});
	};
	let now = crate::utils::time::now_secs();
	let first_of_month = Local::now()
		.date_naive()
		.with_day(1)
		.expect("every month has a first day");
	let since = [
		now - DAY_SECS,
		now - WEEK_SECS,
		super::report::local_midnight(first_of_month),
	];
	let session_log = session_log.clone();
	let mut history = std::mem::take(&mut session.usage_history);
	// The journal can be locked by another writer; don't wait on the async executor.
	let (history, usage) = tokio::task::spawn_blocking(move || {
		let usage = history.used_since(&session_log, totals, since);
		(history, usage)
	})
	.await?;
	session.usage_history = history;
	let [last_24h, last_7d, this_month] = usage?;
	Ok(SessionUsageWindows {
		last_24h,
		last_7d,
		this_month,
	})
}

/// What each plugin that is on for the session reports for `/info`.
async fn plugin_rows(session: &mut ChatSession) -> Vec<PluginRows> {
	if !crate::plugins::active(&session.session.info.name) {
		return Vec::new();
	}
	let parts = crate::plugins::payload::ContextParts::of(session);
	let answers = crate::plugins::status(&parts.context(&session.session.messages, None)).await;
	crate::plugins::apply::settle(&parts.session_id, Some(&mut session.session));
	answers
		.into_iter()
		.map(|(plugin, rows)| PluginRows { plugin, rows })
		.collect()
}

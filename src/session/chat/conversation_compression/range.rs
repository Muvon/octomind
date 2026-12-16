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

// Range determination for compression: pick which message indices get drained,
// and price the chosen range in tokens. Pure functions over `&[Message]` /
// `ChatSession`; no LLM call, no persisted state.
//
// Anchor selection is purely structural and re-derived on every call — no
// `first_prompt_idx` cache, no resume-time bootstrap detection, no Some/None
// branching. One deterministic rule:
//
//   anchor = the last message of the immutable preamble, i.e. the index just
//   before the FIRST message that states a task.
//
// "States a task" means a real user turn, a prior compression summary, or a
// prior continuation wrapper — every message shape that can tell the model
// what it is supposed to be doing. Draining from the first of them is what
// makes compaction safe: the session's opening ask, older summaries, and the
// previous cycle's continuation wrapper all fold into the NEW summary instead
// of surviving beside it as competing instructions. Keeping the opening ask
// verbatim (the old fallback rule) made the model abandon the live task and
// re-execute the first thing it was ever asked.
//
// The preamble that survives is exactly the non-task scaffolding: system
// prompt, welcome message, and the `<instructions>` file — none of which
// claims to be the current request.
//
// No tool-skip dance: the message at the anchor is always the one preceding a
// task-stating message, so it can never be an assistant still awaiting tool
// results (a tool result must immediately follow its assistant message).

use crate::session::chat::session::ChatSession;
use anyhow::Result;

fn starts_with_summary_tag(s: &str) -> bool {
	s.strip_prefix(super::knowledge::SUMMARY_TAG_OPEN_PREFIX)
		.is_some_and(|rest| {
			rest.starts_with('>') || rest.starts_with('/') || rest.starts_with(|c: char| c.is_ascii_whitespace())
		})
}

fn is_unnamed_conversation_summary_body(content: &str) -> bool {
	let trimmed = content.trim_start();
	if starts_with_summary_tag(trimmed) {
		return true;
	}
	// Multi-turn summaries prepend `EARLIER_REQUESTS_HEADER` followed by a
	// blank line and `<conversation_summary ...>`. Requiring that structural
	// prefix prevents ordinary assistant messages that quote
	// `<conversation_summary` in prose or code from matching.
	trimmed
		.strip_prefix(super::apply::EARLIER_REQUESTS_HEADER)
		.is_some_and(|rest| rest.split("\n\n").skip(1).any(starts_with_summary_tag))
}

/// True when a message is a synthetic compression summary — an assistant-role
/// message this module inserted (by name) or whose body structurally carries
/// the summary wrapper (optionally preceded by `EARLIER_REQUESTS_HEADER`). It
/// is compacted state, never a live assistant turn.
pub(crate) fn is_conversation_summary(m: &crate::session::Message) -> bool {
	m.role == "assistant"
		&& (m.name.as_deref() == Some(super::apply::COMPRESSION_MESSAGE_NAME)
			|| is_unnamed_conversation_summary_body(&m.content))
}

/// True when a message can state or restate "what the user wants": a real user
/// turn, a prior compression summary, or a prior continuation wrapper.
///
/// This is the compression boundary. Every such message must end up INSIDE the
/// drained range so that after compaction exactly one statement of the active
/// task survives — the fresh continuation wrapper.
fn states_task(m: &crate::session::Message) -> bool {
	crate::session::is_real_user_task_message(m)
		|| (m.role == "user" && super::apply::is_continuation_message(&m.content))
		// A summary carries one of two markers, either sufficient. `name` is what
		// this module and `plan/compression.rs` set; the tag is what the body
		// always carries. A summary missing one (older session file, a different
		// insertion path) would otherwise become invisible here and accumulate in
		// the prefix forever, stale task and all.
		|| is_conversation_summary(m)
}

/// Find the compression range deterministically from message structure.
///
/// Returns `(anchor_idx, end_idx)` where:
/// - `anchor_idx` is KEPT (compression drains `anchor_idx+1..=end_idx`)
/// - `end_idx = messages.len() - 1`
///
/// Returns `(0, 0)` when there is nothing meaningful to compress (no task-
/// stating message, no preamble to anchor on, too few conversational messages,
/// or the anchor is already at the tail).
#[cfg(test)]
pub(super) fn find_compression_range(messages: &[crate::session::Message], force: bool) -> Result<(usize, usize)> {
	find_compression_range_preserving_turn(messages, force, false)
}

/// Production range selection that always leaves the live exchange verbatim.
///
/// When the newest message is a genuine user request, automatic compression
/// stops immediately before the preceding assistant response. The surviving
/// tail is therefore the byte-exact `[assistant response, new user request]`
/// pair (plus any control-plane messages between them), while older history is
/// still eligible for folding. `/done` deliberately compresses the whole task.
///
/// Mid-task the newest message is a tool result or an assistant step, not a
/// request — and that used to fall through to draining everything, so the fold
/// summarised away the exchange the model was in the middle of. That is the
/// worst possible moment to lose detail: compressing mid-derivation both blunts
/// the influence of the newest interaction and leaves the agent unable to tell
/// which actions it has already taken, so it repeats them. So the live exchange
/// — everything after the last assistant message that closed a step — is kept
/// verbatim on every preserving fold, whatever role the tail happens to carry.
pub(super) fn find_compression_range_preserving_turn(
	messages: &[crate::session::Message],
	force: bool,
	preserve_recent_user_bridge: bool,
) -> Result<(usize, usize)> {
	let Some(first_task) = messages.iter().position(states_task) else {
		return Ok((0, 0));
	};

	// Unreachable in practice, and deliberately not a silent compression-disable:
	// every session entry point (interactive, non-interactive, websocket, ACP)
	// routes through `setup_system_prompt_and_cache`, which seeds the system
	// message before anything else, and a resumed session restores it from the
	// session file. So index 0 is always system-role and never task-stating.
	// The check exists because `first_task - 1` needs a message to anchor on —
	// the drain is `start_idx+1..=end_idx`, so "drain from 0" is unexpressible.
	if first_task == 0 {
		return Ok((0, 0));
	}
	let start_idx = first_task - 1;

	let tail_idx = messages.len() - 1;
	let end_idx = if !preserve_recent_user_bridge {
		tail_idx
	} else if crate::session::is_real_user_task_message(&messages[tail_idx]) {
		// A fresh request just arrived: keep the [assistant, request] bridge.
		//
		// A synthetic compression summary carries the assistant role but is
		// compacted STATE, not a live exchange. On a resumed [summary,
		// continuation, request] tail it is the only "assistant" before the
		// request, so preserving it as the bridge leaves an empty range — and a
		// hard-ceiling force then reports "no eligible history" while the summary
		// it could re-fold sits right there, wedging the session over the
		// ceiling. Under force, skip synthetic summaries so a prior fold's output
		// stays drainable; automatic folds keep their exact prior behavior.
		//
		// Likewise under force, a real request after that assistant never got an
		// answer (a timed-out turn the retry re-sent): the assistant is not the
		// fresh request's bridge, and keeping it kept the unanswered copy too —
		// on a [summary, step, request, request] tail only the summary was left
		// to drain and force wedged. Drain through the unanswered request.
		match messages[..tail_idx]
			.iter()
			.rposition(|message| message.role == "assistant" && !(force && is_conversation_summary(message)))
		{
			Some(previous_assistant_idx) => {
				let unanswered = messages[previous_assistant_idx + 1..tail_idx]
					.iter()
					.rposition(crate::session::is_real_user_task_message);
				match unanswered {
					Some(offset) if force => previous_assistant_idx + 1 + offset,
					_ => previous_assistant_idx.saturating_sub(1),
				}
			}
			None => tail_idx,
		}
	} else {
		// Mid-task: keep the live exchange. The last assistant message is the
		// step the model is working from, so fold up to just before it and let
		// it plus its tool traffic survive byte-exact.
		match messages[..=tail_idx]
			.iter()
			.rposition(|message| message.role == "assistant")
		{
			Some(live_step_idx) => live_step_idx.saturating_sub(1),
			None => tail_idx,
		}
	};

	// Minimum conversation messages to justify compression.
	// Need at least 5 (non-force) or 3 (force/done) to produce a useful summary.
	let min_conv = if force { 3 } else { 5 };
	let conv_count = messages
		.iter()
		.skip(start_idx)
		.take(end_idx.saturating_sub(start_idx) + 1)
		.filter(|m| m.role == "user" || m.role == "assistant")
		.count();
	if conv_count < min_conv {
		return Ok((0, 0));
	}

	if start_idx >= end_idx {
		return Ok((0, 0));
	}

	Ok((start_idx, end_idx))
}

/// Calculate tokens in message range using accurate token counting.
/// Counts ALL message fields: content, tool_calls, thinking, images, etc.
///
/// CRITICAL: The range [start_idx, end_idx] must match the messages that will
/// actually be removed. In compression, remove_messages_in_range drains
/// start_idx+1..=end_idx, so callers should pass (start_idx+1, end_idx).
pub(super) fn calculate_range_tokens(session: &ChatSession, start_idx: usize, end_idx: usize) -> Result<u64> {
	let mut total_tokens = 0u64;

	if start_idx >= session.session.messages.len() {
		return Err(anyhow::anyhow!("Invalid start_index in range"));
	}

	if end_idx >= session.session.messages.len() {
		return Err(anyhow::anyhow!("Invalid end_index in range"));
	}

	for i in start_idx..=end_idx {
		if let Some(message) = session.session.messages.get(i) {
			let tokens = crate::session::estimate_sent_message_tokens(message, &session.model) as u64;
			total_tokens += tokens;
		}
	}

	// Same units as `get_full_context_tokens`, so the compressible share is
	// never larger than the context it is part of.
	Ok(session.calibrated(total_tokens as usize) as u64)
}

#[cfg(test)]
mod tests {
	use super::is_conversation_summary;
	use crate::session::Message;

	fn assistant(content: &str) -> Message {
		Message {
			role: "assistant".to_string(),
			content: content.to_string(),
			..Default::default()
		}
	}

	#[test]
	fn is_conversation_summary_matches_structural_forms_and_rejects_quoted_markers() {
		// Named summaries always match regardless of body text.
		let mut named = assistant("custom summary body");
		named.name = Some(super::super::apply::COMPRESSION_MESSAGE_NAME.to_string());
		assert!(is_conversation_summary(&named));

		// Unnamed direct summaries (leading whitespace, attributes, bare, self-closing).
		assert!(is_conversation_summary(&assistant(
			"<conversation_summary id=\"c1\">\nbody\n</conversation_summary>"
		)));
		assert!(is_conversation_summary(&assistant(
			"  \n<conversation_summary>\nfacts\n</conversation_summary>"
		)));
		assert!(is_conversation_summary(&assistant("<conversation_summary/>")));

		// Unnamed multi-turn summary prefixed with EARLIER_REQUESTS_HEADER.
		let prefixed = assistant(&format!(
			"{}1. first ask\n2. second ask\n\n<conversation_summary id=\"c2\">\nbody\n</conversation_summary>",
			super::super::apply::EARLIER_REQUESTS_HEADER
		));
		assert!(is_conversation_summary(&prefixed));

		// Ordinary assistant replies quoting the tag in prose, fenced code, or
		// blockquotes must not be classified as summaries.
		assert!(!is_conversation_summary(&assistant(
			"Summaries are wrapped in `<conversation_summary id=\"c1\">`."
		)));
		assert!(!is_conversation_summary(&assistant(
			"Example:\n```xml\n<conversation_summary id=\"c1\">\n</conversation_summary>\n```"
		)));
		assert!(!is_conversation_summary(&assistant(
			"> <conversation_summary id=\"c1\">\n> quoted\n> </conversation_summary>"
		)));
		// Tag-name prefix without XML tag boundary and heading without summary body.
		assert!(!is_conversation_summary(&assistant("<conversation_summary_extra>nope")));
		assert!(!is_conversation_summary(&assistant(&format!(
			"{}1. just a list, no summary body",
			super::super::apply::EARLIER_REQUESTS_HEADER
		))));

		// Non-assistant roles never match even with a direct tag.
		let user = Message {
			role: "user".to_string(),
			content: "<conversation_summary id=\"c1\">body</conversation_summary>".to_string(),
			..Default::default()
		};
		assert!(!is_conversation_summary(&user));
	}
}

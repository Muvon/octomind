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

//! Bounded live residency, separate from the compressor's evidence budget.
use super::*;

// The cap curve saturates once the complete live-state envelope is enforced.
// It is an upper bound, not an allocation: the frontier share of live
// residency below usually limits exact material before this cap does.
pub(super) const MAX_FRONTIER_TOKENS: usize = 2_000;

/// A deep fold still keeps the working set: exact residency for every working
/// window of `working_set::select`, even when live residency is smaller.
pub(super) const MIN_FRONTIER_TOKENS: usize = working_set::WORKING_WINDOWS * MIN_SUMMARIZE_RENDER_TOKENS;

/// Share of live residency the folded units keep in the view. The exact
/// frontier gets the rest and the recall index what the frontier leaves.
/// Allocation and rendering split on this one ratio, so material admitted at
/// allocation time is not evicted again at render time.
const STATE_SHARE: usize = 4;

pub(super) fn budget(target: usize) -> usize {
	// target_tokens prices evidence shown to the folder, not bytes to retain.
	// Apply the controller's existing deepest fold ratio to that evidence
	// target; otherwise exact material can consume nearly a firing threshold.
	// The cap follows the fold target alone: bounding it by the previous
	// summary's size would let one small early fold pin every later one.
	target / super::super::decision::MAX_COMPRESSION_RATIO as usize
}

pub(super) fn frontier_budget(live: usize) -> usize {
	// Pinned state and the carried request are task context, not folded
	// evidence: they are never charged against live residency.
	(live - live / STATE_SHARE).clamp(MIN_FRONTIER_TOKENS, MAX_FRONTIER_TOKENS)
}

/// Wrapper attribute carrying the unit budget of the live projection, so the
/// request-time projection reproduces the fold-time selection exactly.
const STATE_ATTRIBUTE: &str = "state";
const FOLDED_OPEN: &str = "<folded_state>\n";
const FOLDED_CLOSE: &str = "</folded_state>";
const PINNED_FOLDED_OPEN: &str = "</pinned_state>\n<folded_state>\n";
const SUMMARY_CLOSE: &str = "</conversation_summary>";

fn attribute<'a>(unit: &'a str, name: &str) -> &'a str {
	unit.split(&format!("{name}=\""))
		.nth(1)
		.and_then(|s| s.split('"').next())
		.unwrap_or("")
}

fn units(body: &str) -> Vec<&str> {
	body.match_indices("<unit ")
		.filter_map(|(start, _)| {
			body[start..]
				.find("</unit>")
				.map(|end| &body[start..start + end + "</unit>".len()])
		})
		.collect()
}

fn compact_unit(unit: &str) -> String {
	let id = attribute(unit, "id");
	let unit = select_refs(unit, true);
	unit.replacen(&format!(" id=\"{id}\""), "", 1)
}

/// Persist both spellings. The agent sees stable handles; the next fold sees only canonical
/// refs (which its own prompt encoder converts to fold-local numbers).
fn select_refs(body: &str, live: bool) -> std::borrow::Cow<'_, str> {
	static NAMED: LazyLock<Regex> =
		LazyLock::new(|| Regex::new(r#"(<unit [^<>]* refs=")([^"]*)" handles="([^"]*)">"#).unwrap());
	NAMED.replace_all(body, if live { r#"${1}${3}">"# } else { r#"${1}${2}">"# })
}

pub(in crate::session::chat::conversation_compression) fn folded_refs(content: &str, live: bool) -> Option<String> {
	let start = content.find(FOLDED_OPEN)? + FOLDED_OPEN.len();
	let end = content[start..].find(FOLDED_CLOSE)? + start;
	match select_refs(&content[start..end], live) {
		std::borrow::Cow::Owned(body) => Some(format!("{}{body}{}", &content[..start], &content[end..])),
		std::borrow::Cow::Borrowed(_) => None,
	}
}

fn unit_text(unit: &str) -> &str {
	unit.split_once('>').map_or("", |(_, s)| s.trim_end_matches("</unit>"))
}

/// Open work first, then failed or pending items, then corrections and
/// decisions: those are what keeps a session from re-litigating. Plain
/// observations and runtime reference units leave the live view first.
fn unit_rank(unit: &str) -> (bool, bool, bool) {
	let kind = attribute(unit, "kind");
	let status = attribute(unit, "status");
	let open = matches!(kind, "next_action" | "open_loop") && matches!(status, "pending" | "tentative" | "unknown");
	// Match continuation selection: recency alone breaks ties among open actions.
	(
		open,
		!open && matches!(status, "pending" | "failed"),
		matches!(kind, "correction" | "decision"),
	)
}

/// Units in rank order (later units first within a rank), each text once: the
/// live view has no room to repeat a statement, while the persisted summary
/// keeps every citation of it. A stable sort preserves relative order, so the
/// persisted subset projects to the same sequence at request time as the full
/// body did at fold time.
fn ranked_units(body: &str) -> Vec<&str> {
	let mut candidates = units(body);
	candidates.reverse();
	candidates.sort_by_key(|unit| std::cmp::Reverse(unit_rank(unit)));
	let mut seen = HashSet::new();
	candidates
		.into_iter()
		.filter(|unit| {
			let text = unit_text(unit);
			!text.is_empty() && seen.insert(text)
		})
		.collect()
}

/// The live view of a folded state: whole units in rank order within
/// `state_budget` tokens, ids dropped. Whole units are evicted, never cut into
/// unsupported half-claims; an evicted unit stays in the persisted summary and
/// returns to the next fold's input.
fn projected_units(ranked: &[&str], state_budget: usize) -> String {
	let mut folded = String::new();
	for &unit in ranked {
		if attribute(unit, "kind") == "reference" {
			continue;
		}
		let candidate = format!("{folded}{}\n", compact_unit(unit));
		if crate::session::estimate_tokens(&candidate) <= state_budget {
			folded = candidate;
		}
	}
	folded
}

/// Every surviving unit in its original order, ids kept for provenance and
/// reference units kept so their prior block IDs stay citable at the next fold.
/// Only an identical unit is a duplicate: the same text with another citation,
/// kind or status is separate evidence.
fn persisted_units(body: &str, restates_pin: impl Fn(&str) -> bool) -> String {
	let mut seen = HashSet::new();
	let retained: Vec<_> = units(body)
		.into_iter()
		.rev()
		// Keep the latest copy, as ranking does. Keeping the first one would
		// reorder equal-rank units on the next projection.
		.filter(|unit| !unit_text(unit).is_empty() && !restates_pin(unit) && seen.insert(*unit))
		.collect();
	retained.into_iter().rev().map(|unit| format!("{unit}\n")).collect()
}

fn legacy_tail_follows(text: &str, offset: usize, trailers: &[(&str, usize)]) -> bool {
	offset == text.len()
		|| trailers
			.iter()
			.any(|(open, close)| text.get(offset..*close).is_some_and(|body| body.starts_with(open)))
}

fn legacy_frame_start(text: &str, header: &Regex) -> Option<usize> {
	use super::super::apply::{BACKGROUND_SUFFIX, PLAN_SUFFIX, RECALL_SUFFIX};
	use super::super::knowledge::SUMMARY_TAG_OPEN_PREFIX;

	// For each trailer, the last close with a valid tail admits every earlier
	// matching opener. Index those closes once rather than rescanning per frame.
	let mut trailers = Vec::with_capacity(3);
	for (open, close) in [RECALL_SUFFIX, BACKGROUND_SUFFIX, PLAN_SUFFIX] {
		if let Some((end, _)) = text
			.rmatch_indices(close)
			.find(|(end, _)| legacy_tail_follows(text, end + close.len(), &trailers))
		{
			trailers.push((open, end));
		}
	}

	let mut frame_start = None;
	let mut header_end = text.len();
	let mut frame_end = text.len();
	for (start, _) in text.rmatch_indices(SUMMARY_TAG_OPEN_PREFIX) {
		if !text[..start].ends_with("\n\n") {
			continue;
		}
		let candidate = &text[start..header_end];
		let Some(header) = header.find(candidate) else {
			continue;
		};
		// A header cannot borrow the folded band of the next header.
		header_end = start;
		let Some((_, folded)) = folded_body(header.as_str(), &candidate[header.end()..]) else {
			continue;
		};
		let Some((_, rest)) = folded.split_once(FOLDED_CLOSE) else {
			continue;
		};
		let tail_start = start + candidate.len() - rest.len();
		let tail = &text[tail_start..frame_end];
		frame_end = start;
		if tail.match_indices(SUMMARY_CLOSE).any(|(end, close)| {
			tail[..end].ends_with('\n') && legacy_tail_follows(text, tail_start + end + close.len(), &trailers)
		}) && frame_start.replace(start).is_some()
		{
			// Only distinct complete frames make the layout ambiguous.
			return None;
		}
	}
	frame_start
}

fn folded_body<'a>(header: &str, body: &'a str) -> Option<(Option<usize>, &'a str)> {
	let state = attribute(header, STATE_ATTRIBUTE);
	let budget = if state.is_empty() {
		None
	} else {
		Some(state.parse().ok()?)
	};
	let folded = if header.contains(" pinned_bytes=") {
		let pinned_bytes: usize = attribute(header, "pinned_bytes").parse().ok()?;
		let pins = body.get(..pinned_bytes)?;
		if !pins.starts_with("<pinned_state>\n") || !pins.ends_with("</pinned_state>\n") {
			return None;
		}
		body[pinned_bytes..].strip_prefix(FOLDED_OPEN)
	} else if let Some(folded) = body.strip_prefix(FOLDED_OPEN) {
		Some(folded)
	} else if let Some((_, folded)) = body.split_once(PINNED_FOLDED_OPEN) {
		Some(folded)
	} else if budget.is_none() {
		body.split_once(FOLDED_OPEN).map(|(_, folded)| folded)
	} else {
		None
	}?;
	Some((budget, folded))
}

/// The provider view: hide the assembly marker and apply the folded-state budget.
pub(crate) fn project(content: &str) -> Option<String> {
	use super::super::apply::{EARLIER_REQUESTS_BYTES, EARLIER_REQUESTS_HEADER};

	static HEADER: LazyLock<Regex> =
		LazyLock::new(|| Regex::new(r#"^<conversation_summary id="[^"<>\n]+"(?: [a-z_]+="[^"<>\n]*")*>\n"#).unwrap());
	let (frame, marker_end) = match content.strip_prefix(EARLIER_REQUESTS_HEADER) {
		Some(prefix) => {
			if let Some(marked) = prefix.strip_prefix(EARLIER_REQUESTS_BYTES) {
				let (bytes, requests) = marked.split_once(" -->\n")?;
				let bytes: usize = bytes.parse().ok()?;
				if !requests.get(..bytes)?.ends_with("\n\n") {
					return None;
				}
				(&requests[bytes..], Some(content.len() - requests.len()))
			} else {
				let start = legacy_frame_start(prefix, &HEADER)?;
				(&prefix[start..], None)
			}
		}
		None => (content, None),
	};
	let header = HEADER.find(frame)?.as_str();
	if marker_end.is_some() && !header.contains(" pinned_bytes=") {
		return None;
	}
	let (budget, folded) = folded_body(header, &frame[header.len()..])?;
	// Unit text and attributes are XML-escaped; only the writer emits the close.
	let (units, rest) = folded.split_once(FOLDED_CLOSE)?;
	let projected = match budget {
		Some(budget) => std::borrow::Cow::Owned(projected_units(&ranked_units(units), budget)),
		None => select_refs(units, true),
	};
	if marker_end.is_none() && projected == units {
		return None;
	}
	let start = content.len() - folded.len();
	let prefix_start = marker_end.unwrap_or(0);
	let heading = if marker_end.is_some() {
		EARLIER_REQUESTS_HEADER
	} else {
		""
	};
	Some(format!(
		"{heading}{}{projected}{FOLDED_CLOSE}{rest}",
		&content[prefix_start..start]
	))
}

/// The persisted summary: every folded unit, plus the frontier and recall
/// index sized so that the projected view ([`project`]) fits `live_tokens`.
pub(super) fn render(
	pact: &PactContext,
	body: &str,
	file_context: &str,
	compression_id: &str,
	archive: Option<&super::super::archive::ArchiveBundle>,
	carried_request: Option<&str>,
) -> String {
	let named = pact.named_body(body, archive);
	let body = named.as_str();
	let pinned = pact.pinned_band(archive, carried_request);
	let task = &pact.pinned.task;
	let task_in_summary = (!carried_request.is_some_and(|request| request.trim() == task.text)).then_some(task);
	let sourced_pins: Vec<_> = working_set::binding_pins(&pact.pinned)
		.chain(task_in_summary)
		.filter_map(|pin| {
			let source = pin.source.as_deref()?;
			if pact.known_provenance.get(source) != Some(&Provenance::RealUser) {
				return None;
			}
			Some((source, super::super::schema::xml_escape(pin.text.trim())))
		})
		.collect();
	// Compare canonical refs, not display handles. A pin covers only its
	// own source, and cannot stand in for corroboration from another block.
	let restates_pin = |unit: &str| {
		let text = unit_text(unit).trim();
		let refs = attribute(unit, "refs").trim();
		sourced_pins.iter().any(|(source, pin)| *source == refs && pin == text)
	};
	// If the latest open action is already pinned, an older one cannot take its floor.
	let newest_open_is_pinned = units(body)
		.into_iter()
		.rev()
		.find(|unit| unit_rank(unit).0 && !unit_text(unit).trim().is_empty())
		.is_some_and(restates_pin);
	let persisted = persisted_units(body, restates_pin);
	let guide = archive
		.map(|bundle| {
			format!(
				"index: {} (all block IDs, subjects and archive lines; use recall on an ID)\n",
				bundle.index_path.display()
			)
		})
		.unwrap_or_default();
	let pinned_bytes = pinned.len() + 1;
	let frame = |folded: &str, frontier: &str, index: &str, state: usize, file: &str| {
		format!(
			"<conversation_summary id=\"{compression_id}\" controller=\"pact-v{}\" {STATE_ATTRIBUTE}=\"{state}\" pinned_bytes=\"{pinned_bytes}\">\n{pinned}\n{FOLDED_OPEN}{folded}{FOLDED_CLOSE}\n<active_frontier>\n{frontier}</active_frontier>\n<recall_index>\n{guide}{index}</recall_index>\n{file}{SUMMARY_CLOSE}",
			CONTROLLER_VERSION
		)
	};
	// `live_tokens` bounds the folded units, the exact frontier and the recall
	// index together; the wrapper and pinned bands are task context on top.
	// Saturating: an unbounded fold carries `usize::MAX` as its live residency.
	let cap = pact
		.live_tokens
		.saturating_add(crate::session::estimate_tokens(&frame("", "", "", 0, "")));
	let state_share = pact.live_tokens / STATE_SHARE;
	// Price parts the way allocation did: a tokenizer boundary at a join
	// must not evict an admitted working window.
	let mut frontier = String::new();
	let mut frontier_cost = 0;
	for part in working_set::live_fragments(&pact.packets) {
		let cost = crate::session::estimate_tokens(&part);
		if frontier_cost + cost <= pact.frontier_tokens {
			frontier.push_str(&part);
			frontier.push('\n');
			frontier_cost += cost;
		}
	}
	let ranked = ranked_units(&persisted);
	let mut state_budget = state_share;
	let mut open_action_floor = 0;
	if let Some(unit) = ranked.iter().find(|unit| attribute(unit, "kind") != "reference") {
		let cost = crate::session::estimate_tokens(&format!("{}\n", compact_unit(unit)));
		if cost <= pact.live_tokens {
			state_budget = state_budget.max(cost);
			if !newest_open_is_pinned && unit_rank(unit).0 {
				// Keep the first open action whole across repeated folds, even
				// when it shares live residency with the working-window floor.
				open_action_floor = cost;
			}
		}
	}

	// Exact material has priority. Check the complete frame, including join
	// costs, and persist the resulting unit budget so requests select the
	// same units. The working windows and first open action alone may exceed
	// the cap; optional folded state, index entries and file context may not.
	let projected = loop {
		let projected = projected_units(&ranked, state_budget);
		let excess =
			crate::session::estimate_tokens(&frame(&projected, &frontier, "", state_budget, "")).saturating_sub(cap);
		if excess == 0 || state_budget == open_action_floor {
			break projected;
		}
		state_budget = crate::session::estimate_tokens(&projected)
			.saturating_sub(excess)
			.max(open_action_floor);
	};
	let view = |index: &str| crate::session::estimate_tokens(&frame(&projected, &frontier, index, state_budget, ""));
	// Metadata yields to material already selected for the open step: blocks
	// the live units cite first, then blocks any persisted unit cites. The full
	// sidecar remains linked even if no individual entry fits.
	let mut index = String::new();
	let mut entries: Vec<_> = pact.packets.iter().rev().collect();
	let visible: HashSet<_> = units(&projected)
		.into_iter()
		.flat_map(|u| attribute(u, "refs").split_whitespace())
		.collect();
	entries.sort_by_cached_key(|packet| {
		std::cmp::Reverse((
			visible.contains(pact.display_block(archive, &packet.id)),
			body.contains(&packet.id),
		))
	});
	for packet in entries {
		let lines = archive
			.and_then(|a| a.entry(&packet.id))
			.map(|e| format!(" L{}-{}", e.archive_line_start, e.archive_line_end))
			.unwrap_or_default();
		let candidate = format!(
			"{index}{}{lines} {}\n",
			pact.display_block(archive, &packet.id),
			packet.descriptor.replace('\n', " ")
		);
		if crate::session::estimate_tokens(&candidate) <= state_share && view(&candidate) <= cap {
			index = candidate;
		}
	}
	for (id, entry) in &pact.prior_recall {
		if !body.contains(id) {
			continue;
		}
		let candidate = format!(
			"{index}{} {} L{}-{} {}\n",
			pact.display_block(archive, id),
			entry.archive_path.display(),
			entry.archive_line_start,
			entry.archive_line_end,
			entry.descriptor.replace('\n', " ")
		);
		if crate::session::estimate_tokens(&candidate) <= state_share && view(&candidate) <= cap {
			index = candidate;
		}
	}
	let mut file = String::new();
	if !file_context.is_empty() {
		let block = format!("<file_context>\n{file_context}\n</file_context>\n");
		let viewed = frame(&projected, &frontier, &index, state_budget, &block);
		if crate::session::estimate_tokens(&viewed) <= cap {
			file = block;
		} else {
			crate::log_debug!(
				"Compression: dropped requested file context ({} tokens) — live state is capped at {} tokens",
				crate::session::estimate_tokens(file_context),
				pact.live_tokens
			);
		}
	}
	frame(&persisted, &frontier, &index, state_budget, &file)
}

#[cfg(test)]
#[path = "live_tests.rs"]
mod tests;

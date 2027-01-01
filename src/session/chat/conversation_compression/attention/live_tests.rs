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

use super::super::tests::{message, pact_with};
use super::*;

fn view(summary: &str) -> String {
	project(summary).unwrap_or_else(|| summary.to_string())
}

/// One 80-line read of `artifact` plus a folded body of 30 facts and the open
/// step that cites it.
fn read_session() -> (Vec<Message>, String) {
	let mut call = message("assistant", "");
	call.tool_calls = Some(serde_json::json!([{"id":"read","name":"view","arguments":{"path":"artifact"}}]));
	let mut result = message(
		"tool",
		&(1..=80)
			.map(|n| octolib::utils::line_hash::format_line(n, &format!("needed material {n}")))
			.collect::<Vec<_>>()
			.join("\n"),
	);
	result.tool_call_id = Some("read".into());
	let facts: String = (1..=30)
		.map(|n| format!("<unit id=\"f{n}\" kind=\"observation\" status=\"established\" refs=\"b:read\">Established fact number {n} about the artifact.</unit>"))
		.collect();
	let body = format!("<folded_state>{facts}<unit id=\"next\" kind=\"next_action\" status=\"pending\" refs=\"b:read\">Continue the open step.</unit></folded_state>");
	(vec![call, result], body)
}

/// Tokens of the wrapper and pinned bands, which live residency does not
/// charge: the frame rendered with nothing folded, exact or indexed.
fn overhead(pact: &PactContext, carried_request: Option<&str>) -> usize {
	let mut empty = pact.clone();
	empty.packets.clear();
	empty.live_tokens = 0;
	empty.frontier_tokens = 0;
	crate::session::estimate_tokens(&render(&empty, "", "", "fold", None, carried_request))
}

/// Allocates the exact frontier for `live_tokens` and renders the persisted
/// summary with the task text rendered in full (not carried by a user turn).
fn fold(messages: &[Message], body: &str, live_tokens: usize, task_text: &str) -> (PactContext, String) {
	let mut packets = build_packets("bounded", messages, "test");
	link_dependencies(&mut packets);
	let mut pact = pact_with(packets[0].clone());
	pact.pinned.task.text = task_text.to_string();
	pact.live_tokens = live_tokens;
	pact.frontier_tokens = frontier_budget(live_tokens);
	allocate_frontier(
		&mut packets,
		messages,
		pact.frontier_tokens,
		false,
		"needed material",
		Some(&pact.pinned),
	);
	pact.packets = packets;
	let summary = render(&pact, body, "", "fold", None, None);
	(pact, summary)
}

#[test]
fn live_view_is_bounded_over_repeated_folds_while_every_unit_persists() {
	let (mut messages, body) = read_session();
	for _ in 0..20 {
		let mut packets = build_packets("bounded", &messages, "test");
		link_dependencies(&mut packets);
		let mut pact = pact_with(packets[0].clone());
		pact.live_tokens = budget(32_000);
		pact.frontier_tokens = frontier_budget(pact.live_tokens);
		allocate_frontier(
			&mut packets,
			&messages,
			pact.frontier_tokens,
			false,
			"needed material",
			Some(&pact.pinned),
		);
		pact.packets = packets;
		let summary = render(&pact, &body, "", "fold", None, Some(&pact.pinned.task.text));
		assert_eq!(summary.matches("<unit ").count(), 31, "every unit persists");
		assert!(summary.contains("id=\"f30\""), "persisted units keep their ids");
		let view = view(&summary);
		let size = crate::session::estimate_tokens(&view);
		let cap = pact.live_tokens + overhead(&pact, Some(&pact.pinned.task.text));
		assert!(size <= cap, "{size} > {cap}");
		assert!(view.contains("needed material"));
		assert!(view.contains("Continue the open step."));
		assert!(
			view.matches("<unit ").count() < 31,
			"the view evicts, the record does not"
		);
		assert!(!view.contains("<unit id="));
		let mut prior = message("assistant", &summary);
		prior.name = Some(super::super::super::apply::COMPRESSION_MESSAGE_NAME.into());
		messages = vec![prior];
	}
}

#[test]
fn duplicate_facts_and_navigation_do_not_regrow_in_live_state() {
	let mut pact = pact_with(super::super::tests::packet(
		"b:read",
		Provenance::ToolObserved,
		Lane::KeepExact,
	));
	pact.live_tokens = 1000;
	pact.frontier_tokens = 200;
	let unit = "<unit id=\"old\" kind=\"next_action\" status=\"pending\" refs=\"b:read\">Continue once.</unit>";
	let summary = render(
		&pact,
		&format!("<folded_state>{unit}{unit}{unit}</folded_state>"),
		"",
		"fold",
		None,
		Some(&pact.pinned.task.text),
	);
	assert_eq!(summary.matches("Continue once.").count(), 1);
	assert!(!view(&summary).contains("id=\"old\""));
	assert!(crate::session::estimate_tokens(&view(&summary)) <= 1000 + overhead(&pact, Some(&pact.pinned.task.text)));
}

#[test]
fn large_pinned_state_does_not_starve_the_working_set_of_a_deep_fold() {
	let (messages, body) = read_session();
	let live_tokens = budget(8_000);
	// Sized from the residency itself so the premise holds whatever the fold ratio;
	// doubled because repeats tokenize cheaper than the phrase alone.
	let phrase = "keep every constraint of the deploy pipeline in mind while editing ";
	let task = phrase.repeat(2 * live_tokens / crate::session::estimate_tokens(phrase));
	assert!(
		crate::session::estimate_tokens(&task) > live_tokens,
		"the pinned task alone outweighs live residency"
	);
	let (pact, summary) = fold(&messages, &body, live_tokens, &task);
	assert_eq!(pact.frontier_tokens, live_tokens - live_tokens / STATE_SHARE);
	let view = view(&summary);
	assert!(view.contains("needed material"), "{view}");
	assert!(view.contains("Continue the open step."), "{view}");
	assert!(view.contains(task.trim()), "pinned task rendered in full");
	let size = crate::session::estimate_tokens(&view);
	let cap = live_tokens + overhead(&pact, None);
	assert!(size <= cap, "{size} > {cap}");
}

#[test]
fn frontier_floor_keeps_working_windows_below_the_live_cap() {
	let (messages, body) = read_session();
	let live_tokens = budget(2_048);
	assert!(live_tokens < MIN_FRONTIER_TOKENS);
	let (pact, summary) = fold(&messages, &body, live_tokens, "continue the task");
	assert_eq!(pact.frontier_tokens, MIN_FRONTIER_TOKENS);
	let view = view(&summary);
	assert!(view.contains("needed material"), "{view}");
	assert!(view.contains("Continue the open step."), "{view}");
	let start = view.find("<active_frontier>").expect("frontier opening tag");
	let close = "</active_frontier>";
	let end = start + view[start..].find(close).expect("frontier closing tag") + close.len();
	let frontier = &view[start..end];
	assert!(crate::session::estimate_tokens(frontier) <= MIN_FRONTIER_TOKENS + MIN_SUMMARIZE_RENDER_TOKENS);
}

#[test]
fn persistence_drops_only_identical_units_and_the_view_shows_each_text_once() {
	let observation =
		"<unit id=\"old\" kind=\"observation\" status=\"established\" refs=\"b:old\">Continue once.</unit>";
	let corroboration =
		"<unit id=\"again\" kind=\"observation\" status=\"established\" refs=\"b:again\">Continue once.</unit>";
	let action = "<unit id=\"next\" kind=\"next_action\" status=\"pending\" refs=\"b:new\">Continue once.</unit>";
	let other_action =
		"<unit id=\"other\" kind=\"next_action\" status=\"pending\" refs=\"b:other\">Verify separately.</unit>";
	let fact = "<unit id=\"fact\" kind=\"observation\" status=\"established\" refs=\"b:fact\">A separate fact.</unit>";
	let body = format!("{observation}{corroboration}{action}{fact}{other_action}{action}");
	let persisted = persisted_units(&body, |_| false);
	assert_eq!(
		persisted,
		format!("{observation}\n{corroboration}\n{fact}\n{other_action}\n{action}\n")
	);
	assert_eq!(persisted_units(&persisted, |_| false), persisted);
	let projected = projected_units(&persisted, usize::MAX);
	assert_eq!(projected.matches("Continue once.").count(), 1, "{projected}");
	assert!(projected.contains(&compact_unit(action)), "{projected}");
	assert_eq!(projected, projected_units(&body, usize::MAX));
	assert_eq!(
		persisted_units(&body, |unit| unit_text(unit) == "Continue once."),
		format!("{fact}\n{other_action}\n")
	);
}

#[tokio::test]
async fn a_pin_replaces_only_a_unit_that_cites_nothing_but_the_user() {
	use super::super::tests::{fold_with_pins, pin_item};

	let advice = "write the briefing.";
	let observation = "the staging endpoint is used";
	let prerequisite = "Do not publish unless the staging endpoint is used.";
	let constraint = "Do not touch the main branch.";
	let policy = "Verification is allowed.";
	let mut pact = fold_with_pins(
		"pinned-folded-unit",
		vec![
			pin_item(advice, Some("checklist suggestion"), true),
			pin_item(constraint, None, true),
			pin_item(prerequisite, Some("constraint"), false),
			pin_item(&format!(" {policy} "), Some("verification_policy"), false),
		],
	)
	.await;
	pact.live_tokens = 800;
	pact.frontier_tokens = 0;
	let user = pact.pinned.constraints[1]
		.source
		.clone()
		.expect("the request holds the constraint");
	let task = &pact.pinned.task.text;
	let mut observed = super::super::tests::packet("b:observed", Provenance::ToolObserved, Lane::Summarize);
	observed.prompt_content = format!("{advice}\n{observation}\n{constraint}");
	let source = observed.id.clone();
	pact.packets.push(observed);
	let unit = |id, text, refs: &str| {
		format!("<unit id=\"{id}\" kind=\"observation\" status=\"established\" refs=\"{refs}\">{text}</unit>")
	};
	let fact = unit("fact", observation, &source);
	let corroborated = unit("corroborated", advice, &source);
	let observed_constraint = unit("observed", constraint, &format!("{user} {source}"));
	let body = format!(
		"<folded_state>{fact}{fact}{corroborated}{observed_constraint}{}{}{}</folded_state>",
		unit("constraint", constraint, &user),
		unit("policy", &format!("\t{policy} "), &user),
		unit("task", task, &user)
	);
	let summary = render(&pact, &body, "", "fold", None, None);
	assert_eq!(
		units(&summary),
		[fact.as_str(), corroborated.as_str(), observed_constraint.as_str()]
	);
	let projected = project(&summary).expect("the persisted units are projected without their internal ids");
	assert_eq!(
		units(&projected),
		[
			compact_unit(&observed_constraint),
			compact_unit(&corroborated),
			compact_unit(&fact)
		]
	);
	assert!(crate::session::estimate_tokens(&projected) <= pact.live_tokens + overhead(&pact, None));
}

#[test]
fn projection_evicts_observations_before_decisions_and_is_stable_across_requests() {
	let mut pact = pact_with(super::super::tests::packet(
		"b:read",
		Provenance::ToolObserved,
		Lane::KeepExact,
	));
	pact.live_tokens = 260;
	pact.frontier_tokens = 0;
	let unit = |id: &str, kind: &str, text: &str| {
		format!("<unit id=\"{id}\" kind=\"{kind}\" status=\"established\" refs=\"b:read\">{text}</unit>")
	};
	let body = format!(
		"<folded_state>{}{}{}</folded_state>",
		unit(
			"o1",
			"observation",
			"The parser module has twelve public functions and three private helpers."
		),
		unit(
			"d1",
			"decision",
			"Use the streaming parser; the batch one was rejected for memory."
		),
		unit(
			"o2",
			"observation",
			"The test suite takes about forty seconds on the development machine."
		)
	);
	let summary = render(&pact, &body, "", "fold", None, Some(&pact.pinned.task.text));
	assert_eq!(summary.matches("<unit ").count(), 3);
	let first = view(&summary);
	assert!(first.contains("streaming parser"), "{first}");
	assert!(first.matches("<unit ").count() < 3, "{first}");
	assert_eq!(view(&summary), first, "byte-identical across requests");
}

#[test]
fn legacy_summaries_without_a_projection_budget_are_sent_as_stored() {
	assert_eq!(
		project("<conversation_summary id=\"old\" controller=\"pact-v1\">\n<folded_state>\n<unit id=\"a\" kind=\"observation\" status=\"established\" refs=\"b:x\">fact</unit>\n</folded_state>\n</conversation_summary>"),
		None
	);
}

#[test]
fn live_handles_resolve_after_reopen_without_rewriting_quoted_evidence() {
	let messages = [Message {
		timestamp: 1,
		..message("tool", "verbatim payload")
	}];
	let packet = build_packets("scope", &messages, "test").remove(0);
	let id = packet.id.clone();
	let mut pact = pact_with(packet);
	pact.live_tokens = 2000;
	let tmp = tempfile::tempdir().unwrap();
	for cycle in ["first", "next"] {
		let archive =
			super::super::super::archive::write_archive_with_index_to(tmp.path(), cycle, &messages, &pact.packets)
				.unwrap();
		let body = format!(r#"<unit id="old" kind="decision" status="established" refs="{id}">literal {id}</unit>"#);
		let stored = render(&pact, &body, "", cycle, Some(&archive), None);
		assert!(stored.contains(&format!("refs=\"{id}\" handles=\"block1\"")));
		let fold_input = super::super::super::knowledge::strip_regrown_sections(&stored);
		assert!(fold_input.contains(&format!("refs=\"{id}\">literal {id}</unit>")));
		assert!(!fold_input.contains("handles="));
		let live = view(&stored);
		assert!(live.contains(&format!("refs=\"block1\">literal {id}</unit>")));
		assert!(!live.contains("handles="));
		assert!(live.contains("block1 L1-1"));
		let mut governed = pact.clone();
		governed.enabled = false;
		let unbounded = super::super::super::knowledge::format_compressed_entry_with_pact(
			&format!("<folded_state>\n{body}\n</folded_state>"),
			"",
			cycle.into(),
			Some(&archive),
			&governed,
			None,
		);
		assert!(view(&unbounded).contains(&format!("refs=\"block1\">literal {id}</unit>")));
		assert_eq!(archive.entries[0].id, id);
		assert_eq!(archive.entries[0].handle.as_deref(), Some("block1"));
		let tokens = tiktoken_rs::cl100k_base().unwrap();
		let named = tokens.encode_ordinary(&live).len();
		let legacy = tokens.encode_ordinary(&live.replace("block1", &id)).len();
		assert!(named < legacy, "named {named}, canonical {legacy}");
		println!("same projected summary, cl100k_base: {legacy} canonical vs {named} named tokens");
	}
}

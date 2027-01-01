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
	let projected = projected_units(&ranked_units(&persisted), usize::MAX);
	assert_eq!(projected.matches("Continue once.").count(), 1, "{projected}");
	assert!(projected.contains(&compact_unit(action)), "{projected}");
	assert_eq!(projected, projected_units(&ranked_units(&body), usize::MAX));
	assert_eq!(
		persisted_units(&body, |unit| unit_text(unit) == "Continue once."),
		format!("{fact}\n{other_action}\n")
	);
}

#[tokio::test]
async fn a_binding_pin_replaces_only_its_own_sourced_restatement() {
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
	let prior_user = "b:prior-user";
	pact.known_provenance.insert(prior_user.into(), Provenance::RealUser);
	assert!(pact.pinned.constraints[3].source.is_none());
	let unit = |id: &str, text: &str, refs: &str| {
		format!("<unit id=\"{id}\" kind=\"observation\" status=\"established\" refs=\"{refs}\">{text}</unit>")
	};
	let fact = unit("fact", observation, &source);
	let corroborated = unit("corroborated", advice, &source);
	let observed_constraint = unit("observed", constraint, &format!("{user} {source}"));
	let other_user = unit("earlier", constraint, prior_user);
	let both_users = unit("both", constraint, &format!("{user} {prior_user}"));
	let policy_evidence = unit("policy", &format!("\t{policy} "), &user);
	let task_evidence = unit("task", task, &user);
	let body = format!(
		"<folded_state>{fact}{fact}{corroborated}{other_user}{both_users}{observed_constraint}{policy_evidence}{}{task_evidence}</folded_state>",
		unit("constraint", constraint, &user)
	);
	let summary = render(&pact, &body, "", "fold", None, None);
	let retained = [
		fact.as_str(),
		corroborated.as_str(),
		other_user.as_str(),
		both_users.as_str(),
		observed_constraint.as_str(),
		policy_evidence.as_str(),
	];
	assert_eq!(units(&summary), retained);
	let projected = view(&summary);
	assert_eq!(
		units(&projected),
		[
			compact_unit(&policy_evidence),
			compact_unit(&observed_constraint),
			compact_unit(&corroborated),
			compact_unit(&fact)
		]
	);
	assert!(crate::session::estimate_tokens(&projected) <= pact.live_tokens + overhead(&pact, None));

	let carried = render(&pact, &body, "", "fold", None, Some(task));
	assert_eq!(
		units(&carried),
		[retained.as_slice(), &[task_evidence.as_str()]].concat()
	);

	pact.pinned.constraints.push(PinnedItem {
		text: r#"Keep <A> & 'B' in "quotes"."#.into(),
		label: None,
		source: Some(user.clone()),
	});
	let escaped = "Keep &lt;A&gt; &amp; &apos;B&apos; in &quot;quotes&quot;.";
	let restatement = unit("escaped-pin", escaped, &user);
	let other_source = unit("escaped-evidence", escaped, prior_user);
	let literal_entity = "Keep &amp;lt;A&gt; &amp; &apos;B&apos; in &quot;quotes&quot;.";
	let different_text = unit("literal-entity", literal_entity, &user);
	let body = format!("<folded_state>{restatement}{other_source}{different_text}</folded_state>");
	let summary = render(&pact, &body, "", "fold", None, None);
	assert_eq!(units(&summary), [other_source.as_str(), different_text.as_str()]);
}

#[test]
fn optional_observation_fits_after_the_exact_frontier_or_stays_persisted() {
	use crate::session::estimate_tokens;

	let mut packet = super::super::tests::packet("b:tool", Provenance::ToolObserved, Lane::KeepExact);
	packet.prompt_content = format!("Exact frontier:{}.", " material".repeat(570));
	// Keep the index out so the ample render measures the exact fit boundary.
	packet.descriptor = packet.prompt_content.clone();
	let mut pact = pact_with(packet);
	let mut source = super::super::tests::packet("b:evidence", Provenance::ToolObserved, Lane::Summarize);
	source.descriptor = pact.packets[0].descriptor.clone();
	pact.known_provenance.insert(source.id.clone(), source.provenance);
	pact.packets.push(source);
	let text = format!("Keep{} unchanged.", " this".repeat(320));
	pact.pinned.constraints.push(PinnedItem {
		text: text.clone(),
		label: None,
		source: None,
	});
	let observation =
		format!("<unit id=\"evidence\" kind=\"observation\" status=\"established\" refs=\"b:evidence\">{text}</unit>");
	let mut body = observation.clone();
	let mut fold_again = |live_tokens, visible| {
		pact.live_tokens = live_tokens;
		pact.frontier_tokens = frontier_budget(live_tokens);
		let stored = render(&pact, &body, "", "fold", None, None);
		assert_eq!(units(&stored), [observation.as_str()]);
		let projected = view(&stored);
		assert!(projected.contains(&pact.packets[0].prompt_content));
		assert!(
			estimate_tokens(&projected) <= live_tokens + overhead(&pact, None),
			"projected {} tokens at live budget {live_tokens}",
			estimate_tokens(&projected),
		);
		assert_eq!(
			units(&projected).contains(&compact_unit(&observation).as_str()),
			visible
		);
		body = super::super::super::knowledge::strip_regrown_sections(&stored);
		estimate_tokens(&projected) - overhead(&pact, None)
	};
	fold_again(800, false);
	let exact_fit = fold_again(1_100, true);
	fold_again(exact_fit - 1, false);
	fold_again(exact_fit, true);

	pact.live_tokens = 800;
	pact.frontier_tokens = frontier_budget(pact.live_tokens);
	let cap = pact.live_tokens + overhead(&pact, None);
	let action = |id, kind, status| {
		format!("<unit id=\"{id}\" kind=\"{kind}\" status=\"{status}\" refs=\"b:evidence\">{id}: {text}</unit>")
	};
	let pending = action("older", "next_action", "pending");
	let optional =
		"<unit id=\"small\" kind=\"observation\" status=\"established\" refs=\"b:evidence\">Small fact.</unit>";

	// The open action alone may exceed the cap; no optional unit joins it.
	let stored = render(&pact, &format!("{pending}{optional}"), "", "fold", None, None);
	assert_eq!(units(&stored), [pending.as_str(), optional]);
	let projected = view(&stored);
	assert!(projected.contains(&pact.packets[0].prompt_content));
	assert_eq!(units(&projected), [compact_unit(&pending)]);
	assert!(estimate_tokens(&projected) > cap);

	for kind in ["next_action", "open_loop"] {
		for status in ["established", "failed", "superseded"] {
			let closed = action("newer", kind, status);
			let stored = render(&pact, &closed, "", "fold", None, None);
			assert_eq!(units(&stored), [closed.as_str()]);
			let projected = view(&stored);
			assert!(projected.contains(&pact.packets[0].prompt_content));
			assert!(estimate_tokens(&projected) <= cap, "{kind}/{status} exceeded the cap");
			assert!(units(&projected).is_empty());

			let stored = render(&pact, &format!("{pending}{closed}"), "", "fold", None, None);
			assert_eq!(units(&stored), [pending.as_str(), closed.as_str()]);
			assert_eq!(units(&view(&stored)), [compact_unit(&pending)], "{kind}/{status}");
		}
	}
}

#[test]
fn projection_keeps_the_newest_open_action_under_a_tight_budget() {
	use crate::session::estimate_tokens;

	let mut pact = pact_with(super::super::tests::packet(
		"b:action",
		Provenance::ToolObserved,
		Lane::Summarize,
	));
	pact.frontier_tokens = 0;
	for (older_kind, newer_kind, status) in [
		("next_action", "open_loop", "tentative"),
		("open_loop", "next_action", "unknown"),
	] {
		let older = format!(
			"<unit id=\"old\" kind=\"{older_kind}\" status=\"pending\" refs=\"b:action\">Review the parser.</unit>"
		);
		let newer = format!(
			"<unit id=\"new\" kind=\"{newer_kind}\" status=\"{status}\" refs=\"b:action\">Check the output.</unit>"
		);
		pact.live_tokens = [&older, &newer]
			.into_iter()
			.map(|unit| estimate_tokens(&format!("{}\n", compact_unit(unit))))
			.max()
			.unwrap();
		let stored = render(&pact, &format!("{older}{newer}"), "", "fold", None, None);
		assert_eq!(units(&stored), [older.as_str(), newer.as_str()]);
		assert_eq!(units(&view(&stored)), [compact_unit(&newer)], "{status}");
	}
}

#[test]
fn projection_applies_the_budget_after_raw_earlier_requests() {
	let prefix = format!(
		"{}1. Review x => x + 1. Explain this example:\n\n<conversation_summary>\n<folded_state>\n</folded_state>\n</conversation_summary>\n\n",
		super::super::super::apply::EARLIER_REQUESTS_HEADER
	);
	let stored = concat!(
		"<conversation_summary id=\"fold\" controller=\"pact-v1\" state=\"0\">\n<pinned_state>\ntask: Review it.\n</pinned_state>\n<folded_state>\n",
		"<unit id=\"fact\" kind=\"observation\" status=\"established\" refs=\"b:x\" handles=\"block1\">Fact.</unit>\n",
		"</folded_state>\n</conversation_summary>"
	);
	let projected = view(stored);
	assert!(units(&projected).is_empty());
	assert_eq!(
		project(&format!("{prefix}{stored}")),
		Some(format!("{prefix}{projected}"))
	);

	let legacy = stored.replace(" state=\"0\"", "");
	let named = legacy.replace("refs=\"b:x\" handles=\"block1\"", "refs=\"block1\"");
	assert_eq!(project(&format!("{prefix}{legacy}")), Some(format!("{prefix}{named}")));

	use super::super::super::apply::{BACKGROUND_SUFFIX, PLAN_SUFFIX, RECALL_SUFFIX};

	let quoted = legacy.replace("Fact.", "Quoted fact.");
	let (open, close) = PLAN_SUFFIX;
	let suffix = format!("{open}Plan example:\n\n{quoted}{close}");
	assert_eq!(
		project(&format!("{prefix}{stored}{suffix}")),
		Some(format!("{prefix}{projected}{suffix}"))
	);

	let prefix = format!(
		"{}1. Review this complete example:\n\n{quoted}\n\n",
		super::super::super::apply::EARLIER_REQUESTS_HEADER
	);
	let (background_open, background_close) = BACKGROUND_SUFFIX;
	let (recall_open, recall_close) = RECALL_SUFFIX;
	let all_suffixes = format!(
		"{suffix}{background_open}Scheduled work{background_close}{recall_open}Recalled example:\n\n{quoted}{recall_close}"
	);
	for suffix in ["", &suffix, &all_suffixes] {
		assert_eq!(
			project(&format!("{prefix}{stored}{suffix}")),
			Some(format!("{prefix}{projected}{suffix}")),
			"suffix: {suffix:?}"
		);
	}
}

#[test]
fn legacy_projection_ignores_an_incomplete_quoted_header() {
	use super::super::super::apply::EARLIER_REQUESTS_HEADER;

	let prefix = format!(
		"{EARLIER_REQUESTS_HEADER}1. Explain this opening tag:\n\n<conversation_summary id=\"quoted\" state=\"1\">\n\n"
	);
	let frame = concat!(
		"<conversation_summary id=\"actual\" state=\"0\">\n<folded_state>\n",
		"<unit id=\"fact\" kind=\"observation\" refs=\"b:x\">Fact.</unit>\n",
		"</folded_state>\n</conversation_summary>"
	);

	assert_eq!(
		project(&format!("{prefix}{frame}")),
		Some(format!("{prefix}{}", view(frame)))
	);
}

#[test]
fn legacy_projection_preserves_literal_closers_in_frontier_and_recall() {
	use super::super::super::apply::{EARLIER_REQUESTS_HEADER, RECALL_SUFFIX};

	let prefix = format!("{EARLIER_REQUESTS_HEADER}1. Review it.\n\n");
	let band = "<conversation_summary id=\"actual\" state=\"0\">\n<folded_state>\n";
	let unit = "<unit id=\"fact\" kind=\"observation\" refs=\"b:x\">Fact.</unit>\n";
	let frontier = "</folded_state>\n<active_frontier>\nTool output:\n</conversation_summary>\n</active_frontier>\n</conversation_summary>";
	let (open, close) = RECALL_SUFFIX;
	let recall = format!("{open}Recalled output:\n</recalled_context>\nMore recalled output{close}");

	for (tail, suffix) in [
		(frontier, ""),
		("</folded_state>\n</conversation_summary>", &recall),
		(frontier, &recall),
	] {
		assert_eq!(
			project(&format!("{prefix}{band}{unit}{tail}{suffix}")),
			Some(format!("{prefix}{band}{tail}{suffix}")),
			"tail: {tail:?}, suffix: {suffix:?}"
		);
	}
}

#[test]
fn legacy_projection_ignores_a_quoted_close_and_recall_opener() {
	use super::super::super::apply::{EARLIER_REQUESTS_HEADER, RECALL_SUFFIX};

	let (open, close) = RECALL_SUFFIX;
	let prefix =
		format!("{EARLIER_REQUESTS_HEADER}1. Explain this fragment:\n</conversation_summary>{open}Example\n\n");
	let band = "<conversation_summary id=\"actual\" state=\"0\">\n<folded_state>\n";
	let unit = "<unit id=\"fact\" kind=\"observation\" refs=\"b:x\">Fact.</unit>\n";
	let tail = format!("</folded_state>\n</conversation_summary>{open}Ordinary recalled content{close}");

	assert_eq!(
		project(&format!("{prefix}{band}{unit}{tail}")),
		Some(format!("{prefix}{band}{tail}"))
	);
}

#[test]
fn legacy_projection_only_counts_candidates_with_a_valid_budget() {
	use super::super::super::apply::{EARLIER_REQUESTS_HEADER, RECALL_SUFFIX};

	let (open, close) = RECALL_SUFFIX;
	let band = "<conversation_summary id=\"actual\" state=\"0\">\n<folded_state>\n";
	let unit = "<unit id=\"fact\" kind=\"observation\" refs=\"b:x\">Fact.</unit>\n";
	let tail = format!("</folded_state>\n</conversation_summary>{open}Ordinary recalled content{close}");
	let overflow = format!(" state=\"{}0\"", usize::MAX);
	for (state, ambiguous) in [
		(" state=\"invalid\"", false),
		(overflow.as_str(), false),
		(" state=\"0\"", true),
		(" state=\"\"", true),
		("", true),
	] {
		let prefix = format!(
			"{EARLIER_REQUESTS_HEADER}1. Review this example:\n\n<conversation_summary id=\"quoted\"{state}>\n\
			 <folded_state>\n{unit}</folded_state>\n</conversation_summary>{open}Quoted recall opener\n\n"
		);
		let expected = (!ambiguous).then(|| format!("{prefix}{band}{tail}"));
		assert_eq!(
			project(&format!("{prefix}{band}{unit}{tail}")),
			expected,
			"quoted header attribute: {state:?}"
		);
	}
}

#[test]
fn legacy_projection_preserves_a_literal_recall_opener() {
	use super::super::super::apply::{BACKGROUND_SUFFIX, EARLIER_REQUESTS_HEADER, PLAN_SUFFIX, RECALL_SUFFIX};

	let prefix = format!("{EARLIER_REQUESTS_HEADER}1. Review it.\n\n");
	let band = "<conversation_summary id=\"actual\" state=\"0\">\n<folded_state>\n";
	let unit = "<unit id=\"fact\" kind=\"observation\" refs=\"b:x\">Fact.</unit>\n";
	let tail = "</folded_state>\n</conversation_summary>";
	let (open, close) = RECALL_SUFFIX;
	let recall = format!("{open}Recalled output:{open}A literal opener\n</recalled_context>\nMore output{close}");
	let (plan_open, plan_close) = PLAN_SUFFIX;
	let (background_open, background_close) = BACKGROUND_SUFFIX;
	let all_trailers = format!("{plan_open}Plan{plan_close}{background_open}Background{background_close}{recall}");

	for suffix in [&recall, &all_trailers] {
		assert_eq!(
			project(&format!("{prefix}{band}{unit}{tail}{suffix}")),
			Some(format!("{prefix}{band}{tail}{suffix}")),
			"suffix: {suffix:?}"
		);
	}
}

#[test]
fn projection_ignores_folded_state_quoted_in_a_pin() {
	let mut pact = pact_with(super::super::tests::packet(
		"b:fact",
		Provenance::ToolObserved,
		Lane::Summarize,
	));
	pact.pinned.task.text = "Explain this example:\n<folded_state>\n</folded_state>".into();
	pact.live_tokens = 0;
	let fact = "<unit id=\"fact\" kind=\"observation\" status=\"established\" refs=\"b:fact\">Fact.</unit>";
	let stored = render(&pact, fact, "", "fold", None, None);
	assert_eq!(units(&stored), [fact]);
	assert_eq!(view(&stored), stored.replace(&format!("{fact}\n"), ""));
}

#[test]
fn provider_projection_ignores_a_complete_summary_in_an_earlier_request() {
	use super::super::super::{apply, summary_projection};

	let mut pact = pact_with(super::super::tests::packet(
		"b:fact",
		Provenance::ToolObserved,
		Lane::Summarize,
	));
	pact.live_tokens = 0;
	let fact = "<unit id=\"fact\" kind=\"observation\" status=\"established\" refs=\"b:fact\">Actual fact.</unit>";
	let quoted = render(&pact, "", "", "comp_1", None, None);
	let stored = render(&pact, fact, "", "comp_2", None, None);
	let requests =
		format!("1. Résumé example:\n\n{quoted}\n\nCurrent plan we are working on:\n<plan>\nQuoted plan.\n</plan>");
	let prefix = format!("{}{requests}\n\n", apply::EARLIER_REQUESTS_HEADER);
	let assembled = apply::prepend_live_requests(&requests, &stored);
	let suffixes = [
		String::new(),
		format!("\n\nCurrent plan we are working on:\n<plan>\n{quoted}\n</plan>"),
		format!("\n\nActive background automation (already running — do NOT schedule or start it again; manage by the IDs shown):\n<background>\n{quoted}\n</background>"),
		format!("\n\nRecently recalled archive content (you retrieved this within the last few steps — it is still current for the active task; do NOT call recall again for it):\n<recalled_context>\n{quoted}\n</recalled_context>"),
	];
	for suffix in suffixes {
		let mut summary = message("assistant", &format!("{assembled}{suffix}"));
		summary.name = Some(apply::COMPRESSION_MESSAGE_NAME.into());
		assert_eq!(
			summary_projection(&summary),
			Some(format!("{prefix}{}{suffix}", stored.replace(&format!("{fact}\n"), ""))),
			"suffix: {suffix:?}"
		);
	}

	// A marker alone still changes the provider view when the units already fit.
	let mut summary = message("assistant", &apply::prepend_live_requests(&requests, &quoted));
	summary.name = Some(apply::COMPRESSION_MESSAGE_NAME.into());
	assert_eq!(summary_projection(&summary), Some(format!("{prefix}{quoted}")));
}

#[test]
fn provider_projection_ignores_folded_examples_in_pins_frontier_and_files() {
	use super::super::super::{apply, summary_projection};

	let mut exact = super::super::tests::packet("b:exact", Provenance::ToolObserved, Lane::KeepExact);
	exact.prompt_content =
		"Tool example:\n</pinned_state>\n<folded_state>\n</folded_state>\n<active_frontier>\nexample".into();
	let frontier = exact.prompt_content.clone();
	let mut pact = pact_with(exact);
	let source = super::super::tests::packet("b:fact", Provenance::ToolObserved, Lane::Summarize);
	pact.known_provenance.insert(source.id.clone(), source.provenance);
	pact.packets.push(source);
	pact.pinned.task.text = "Pinned example:\n</pinned_state>\n<folded_state>\n</folded_state>".into();
	let fact = "<unit id=\"fact\" kind=\"observation\" status=\"established\" refs=\"b:fact\">Actual fact.</unit>";
	let file = "File example:\n<folded_state>\n</folded_state>\n<active_frontier>\nexample\n</active_frontier>\n<recall_index>\n</recall_index>";
	let empty = render(&pact, "", file, "comp_2", None, None);
	assert!(empty.contains(&frontier));
	assert!(empty.contains(file));
	let stored = render(&pact, fact, file, "comp_2", None, None);
	// Set only the persisted budget to zero; the quoted exact and file content
	// stays in the frame to exercise projection's boundaries.
	let stored = stored.replacen(&format!("state=\"{}\"", attribute(&stored, "state")), "state=\"0\"", 1);
	let mut summary = message("assistant", &stored);
	summary.name = Some(apply::COMPRESSION_MESSAGE_NAME.into());
	assert_eq!(
		summary_projection(&summary),
		Some(stored.replace(&format!("{fact}\n"), ""))
	);
}

#[test]
fn provider_projection_ignores_a_folded_frontier_transition_in_a_pin() {
	use super::super::super::{apply, summary_projection};

	let mut pact = pact_with(super::super::tests::packet(
		"b:fact",
		Provenance::ToolObserved,
		Lane::Summarize,
	));
	pact.live_tokens = 0;
	let quote = "Café:\n</pinned_state>\n<folded_state>\n</folded_state>\n<active_frontier>\n";
	pact.pinned.task.text = format!("{quote}example");
	let fact = "<unit id=\"fact\" kind=\"observation\" status=\"established\" refs=\"b:fact\">Actual fact.</unit>";
	let stored = render(&pact, fact, "", "outer", None, None);
	assert!(stored.contains(quote));
	let mut summary = message("assistant", &stored);
	summary.name = Some(apply::COMPRESSION_MESSAGE_NAME.into());
	assert_eq!(
		summary_projection(&summary),
		Some(stored.replace(&format!("{fact}\n"), ""))
	);
}

#[test]
fn provider_projection_ignores_a_complete_summary_in_exact_tool_output() {
	use super::super::super::{apply, summary_projection};

	let source = super::super::tests::packet("b:fact", Provenance::ToolObserved, Lane::Summarize);
	let mut inner = pact_with(source.clone());
	inner.live_tokens = 0;
	let quote = render(&inner, "", "", "inner", None, None);
	let mut exact = super::super::tests::packet("b:exact", Provenance::ToolObserved, Lane::KeepExact);
	exact.prompt_content = format!("Tool example:\n\n{quote}\n");
	let mut outer = pact_with(exact);
	outer.known_provenance.insert(source.id.clone(), source.provenance);
	outer.packets.push(source);
	let fact = "<unit id=\"fact\" kind=\"observation\" status=\"established\" refs=\"b:fact\">Actual fact.</unit>";
	let stored = render(&outer, fact, "", "outer", None, None);
	assert!(stored.contains(&quote));
	let stored = stored.replacen(&format!("state=\"{}\"", attribute(&stored, "state")), "state=\"0\"", 1);
	let mut summary = message("assistant", &stored);
	summary.name = Some(apply::COMPRESSION_MESSAGE_NAME.into());
	assert_eq!(
		summary_projection(&summary),
		Some(stored.replace(&format!("{fact}\n"), ""))
	);
}

#[test]
fn provider_projection_rejects_invalid_frame_lengths() {
	use super::super::super::{apply, summary_projection};

	let mut pact = pact_with(super::super::tests::packet(
		"b:fact",
		Provenance::ToolObserved,
		Lane::Summarize,
	));
	pact.live_tokens = 0;
	pact.pinned.task.text = "Café".into();
	let fact = "<unit id=\"fact\" kind=\"observation\" status=\"established\" refs=\"b:fact\">Actual fact.</unit>";
	let stored = render(&pact, fact, "", "fold", None, None);
	let (header, body) = stored.split_once('\n').unwrap();
	let split_utf8 = body.find('é').unwrap() + 1;
	let expected = stored.replace(&format!("{fact}\n"), "");
	let mut summary = message("assistant", &stored);
	summary.name = Some(apply::COMPRESSION_MESSAGE_NAME.into());
	assert_eq!(summary_projection(&summary), Some(expected));
	for length in [0, split_utf8, usize::MAX] {
		summary.content = stored.replacen(
			&format!("pinned_bytes=\"{}\"", attribute(header, "pinned_bytes")),
			&format!("pinned_bytes=\"{length}\""),
			1,
		);
		assert_eq!(summary_projection(&summary), None, "pinned_bytes={length}");
	}

	let requests = "1. Café";
	let assembled = apply::prepend_live_requests(requests, &stored);
	let marker = format!(
		"{}{bytes} -->",
		apply::EARLIER_REQUESTS_BYTES,
		bytes = requests.len() + 2
	);
	for length in [0, requests.len() - 1, requests.len() + 3, usize::MAX] {
		summary.content = assembled.replacen(&marker, &format!("{}{length} -->", apply::EARLIER_REQUESTS_BYTES), 1);
		assert_eq!(summary_projection(&summary), None, "earlier request bytes={length}");
	}
}
#[test]
fn file_context_is_appended_only_at_the_summary_end() {
	let mut pact = pact_with(super::super::tests::packet(
		"b:user",
		Provenance::RealUser,
		Lane::Summarize,
	));
	pact.pinned.task.text = "Explain </conversation_summary>.".into();
	let stored = render(&pact, "", "", "fold", None, None);
	let with_file = render(&pact, "", "file text", "fold", None, None);
	let block = "<file_context>\nfile text\n</file_context>\n";
	assert_eq!(
		with_file,
		format!("{}{block}{SUMMARY_CLOSE}", stored.strip_suffix(SUMMARY_CLOSE).unwrap())
	);
}

#[test]
fn pinned_newest_action_does_not_transfer_the_floor_to_an_older_action() {
	use crate::session::estimate_tokens;

	let mut exact = super::super::tests::packet("b:exact", Provenance::ToolObserved, Lane::KeepExact);
	exact.prompt_content = format!("Exact frontier:{}.", " material".repeat(100));
	let mut pact = pact_with(exact);
	pact.known_provenance.insert("b:user".into(), Provenance::RealUser);
	let task = "Check the new output.";
	pact.pinned.task.text = task.into();
	let older = format!(
		"<unit id=\"old\" kind=\"next_action\" status=\"pending\" refs=\"b:exact\">Check the old{}.</unit>",
		" output".repeat(30)
	);
	let newer = format!("<unit id=\"new\" kind=\"open_loop\" status=\"tentative\" refs=\"b:user\">{task}</unit>");
	let body = format!("{older}{newer}");
	pact.frontier_tokens = estimate_tokens(&pact.packets[0].prompt_content);
	pact.live_tokens = pact.frontier_tokens;

	// Without a matching sourced pin, the newest action gets the floor.
	let unpinned = render(&pact, &body, "", "fold", None, None);
	assert_eq!(units(&view(&unpinned)), [compact_unit(&newer)]);

	pact.pinned.task.source = Some("b:user".into());
	let cap = pact.live_tokens + overhead(&pact, None);
	let stored = render(&pact, &body, "", "fold", None, None);
	assert_eq!(units(&stored), [older.as_str()]);
	let projected = view(&stored);
	assert!(projected.contains(&pact.packets[0].prompt_content));
	assert!(projected.contains(task));
	assert!(estimate_tokens(&projected) <= cap);
	assert!(units(&projected).is_empty());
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

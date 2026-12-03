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

//! Picks who a task handed to `tap(action="run")` goes to.
//!
//! The calling agent sends only the task. The candidates are the agents it may
//! reach (`resolver::reachable_agents`). A clear match to an agent's title
//! and description wins first; on abstention, rerank using the best matching
//! owned skill as well, and require a lead over the whole catalog. No match is
//! an error that names the closest reachable agents without starting a run.
//!
//! A task may also go to a copy of the caller (see [`reach`]): a `role` that
//! names the caller, or no `role` from a tap agent that reaches no other agent.

use crate::agent::taps::TapAgentHeader;
use std::future::Future;

// gap-0.7 improved the header-only baseline with the same weights: on 1,164
// held-out briefs, correct handoffs rose 171 → 302 and wrong ones fell 41 → 17.
// Recheck both when tuning: octomind-tap/model/scripts/eval_route_cascade.py.
const HEADER_THRESHOLD: f32 = 0.70;
const HEADER_MARGIN: f32 = 0.08;
const RESCUE_THRESHOLD: f32 = 0.62;
const RESCUE_MARGIN: f32 = 0.06;
const RESCUE_SKILL_WEIGHT: f32 = 0.70;
const RESCUE_HEADER_WEIGHT: f32 = 0.30;

type RankedAgent<'a> = (f32, &'a TapAgentHeader);

/// How many ranked candidates the debug log and a no-match error show.
const SHOWN_CANDIDATES: usize = 5;

/// Tool error when the caller reaches no agent at all.
pub const NO_AGENT: &str =
	"No agent matches this task. Do it with the tools you have, or report that it is outside what you can do.";

/// Don't turn a low-confidence match into a named run by retrying it.
const NO_MATCH_RECOVERY: &str =
	"Do not retry this task by name. Do it with the tools you have, or report that it is outside what you can do.";

/// Tool error when a copy of an agent asks for another copy of itself.
pub const COPY_OF_COPY: &str =
	"You are a copy of yourself that was started for one part of the work: do this part yourself, a copy cannot start another copy.";

/// Who a `run` starts.
pub struct Routed {
	pub manifest: std::sync::Arc<crate::agent::manifest::Manifest>,
	pub title: Option<String>,
	/// The run is a copy of the caller.
	pub copy: bool,
}

#[derive(Debug)]
enum Reach<'a> {
	/// A new session of the caller itself.
	Copy,
	/// The agent `role` names, started without matching.
	Named(&'a TapAgentHeader),
	/// The task is matched among these agents.
	Match(Vec<&'a TapAgentHeader>),
}

/// Decide who a `run` reaches. `in_copy` is whether the caller is itself a
/// copy: it may not start another one.
///
/// - `role` equal to the caller's tag starts a copy of the caller only when it is itself a tap agent.
/// - Without `role`, a tap agent that reaches no other agent (no `# Uses:`
///   header) starts a copy of itself, without matching.
/// - Otherwise the task goes to the agents the caller reaches; the caller is
///   never among them.
fn reach<'a>(
	caller: &str,
	caller_is_tap_agent: bool,
	agents: &'a [TapAgentHeader],
	role: Option<&str>,
	in_copy: bool,
) -> Result<Reach<'a>, String> {
	let reachable = crate::agent::resolver::reachable_agents(caller, caller_is_tap_agent, agents)
		.map_err(|error| format!("{error:#}"))?;
	let names_itself = caller_is_tap_agent && role == Some(caller);
	let reaches_nobody_else = role.is_none() && reachable.is_empty() && caller_is_tap_agent;
	if names_itself || reaches_nobody_else {
		return if in_copy {
			Err(COPY_OF_COPY.to_string())
		} else {
			Ok(Reach::Copy)
		};
	}
	if reachable.is_empty() {
		return Err(NO_AGENT.to_string());
	}
	if let Some(role) = role {
		// A name outside the caller's reach is refused, not rerouted: the caller
		// asked for one agent and would not notice another taking the task.
		return reachable
			.iter()
			.copied()
			.find(|agent| agent.tag == role)
			.map(Reach::Named)
			.ok_or_else(|| unreachable_role(role, &reachable));
	}
	Ok(Reach::Match(reachable))
}

/// The tool error for a `role` outside the caller's reach: the names it can pass instead.
fn unreachable_role(role: &str, reachable: &[&TapAgentHeader]) -> String {
	let names: Vec<&str> = reachable.iter().map(|agent| agent.tag.as_str()).collect();
	format!(
		"`{role}` is not an agent you can reach. You can reach: {}. Call `run` again with `role` set to one of them, or without `role` to match the task.",
		names.join(", ")
	)
}

/// Choose who gets `task`, or the tool error to return. A `role` the caller
/// may reach gets the task without matching: it names that agent.
pub async fn route_task(task: &str, role: Option<&str>, config: &crate::config::Config) -> Result<Routed, String> {
	let sid = crate::session::context::current_session_id();
	let caller = sid
		.as_ref()
		.and_then(crate::session::context::get_session_role)
		.unwrap_or_default();
	let source = config.tap_manifest.as_ref().filter(|m| m.tag == caller);
	let catalog = crate::agent::manifest::catalog(sid.as_deref(), source)
		.map_err(|e| format!("Failed to enumerate tap agents: {e:#}"))?;
	let agents: Vec<_> = catalog.values().map(|m| m.header()).collect();
	let routed = |agent: &TapAgentHeader, copy| Routed {
		manifest: catalog[&agent.tag].clone(),
		title: agent.header.title.clone(),
		copy,
	};
	let in_copy = crate::session::context::current_session_mode().copy;
	// `<ns>:default` names the base agent `<ns>`.
	let role = role.map(crate::agent::registry::canonical_tag);
	let caller_is_tap_agent = source.is_some();
	let reachable = match reach(&caller, caller_is_tap_agent, &agents, role, in_copy)? {
		Reach::Copy => {
			crate::log_debug!("tap route: caller={:?} starts a copy of itself", caller);
			let header = agents
				.iter()
				.find(|a| a.tag == caller)
				.expect("tap caller is in its catalog");
			return Ok(routed(header, true));
		}
		Reach::Named(agent) => {
			crate::log_debug!("tap route: caller={:?} named '{}'", caller, agent.tag);
			return Ok(routed(agent, false));
		}
		Reach::Match(reachable) => reachable,
	};

	// A narrow skill should not displace a clear header match. Stop there
	// to avoid reading skills and scoring the full catalog when not needed.
	let task_vec = crate::embeddings::embed(task)
		.await
		.map_err(|error| format!("tap run embedding failed: {error:#}"))?;
	let ranked = rank_agents(&task_vec, &reachable)
		.await
		.map_err(|error| format!("tap run embedding failed: {error:#}"))?;
	let preview: Vec<String> = ranked
		.iter()
		.take(SHOWN_CANDIDATES)
		.map(|(score, agent)| format!("{}={score:.3}", agent.tag))
		.collect();
	crate::log_debug!(
		"tap route: caller={:?} candidates={} threshold={} margin={} top=[{}]",
		caller,
		ranked.len(),
		HEADER_THRESHOLD,
		HEADER_MARGIN,
		preview.join(", ")
	);

	let picked = choose_route(&ranked, try_rescue(&task_vec, &agents, &reachable))
		.await
		.map_err(|error| format!("tap run skill scoring failed: {error:#}"))?;
	match picked {
		Some((score, agent)) => {
			crate::log_debug!("tap route: picked '{}' (score {:.2})", agent.tag, score);
			Ok(routed(agent, false))
		}
		None => Err(closest_agents("No agent was matched to this task.", &ranked)),
	}
}

/// The tool error for a task that starts nothing: `reason`, the best-ranked
/// agents by name, and how the caller recovers. This list is the only
/// place the caller learns a name, so it never has to guess one.
fn closest_agents(reason: &str, ranked: &[(f32, &TapAgentHeader)]) -> String {
	let lines: Vec<String> = ranked
		.iter()
		.take(SHOWN_CANDIDATES)
		.map(|(_, agent)| {
			let about = describe(agent);
			if about == agent.tag {
				format!("- {}", agent.tag)
			} else {
				format!("- {} — {about}", agent.tag)
			}
		})
		.collect();
	format!(
		"{reason} The closest ones to this task:\n{}\n{NO_MATCH_RECOVERY}",
		lines.join("\n")
	)
}

/// `candidates` with their header cosine to the task vector, best first.
async fn rank_agents<'a>(task_vec: &[f32], candidates: &[&'a TapAgentHeader]) -> anyhow::Result<Vec<RankedAgent<'a>>> {
	let corpus: Vec<String> = candidates.iter().map(|agent| describe(agent)).collect();
	let corpus_vecs = crate::embeddings::embed_many(&corpus).await?;
	let mut ranked: Vec<_> = candidates
		.iter()
		.zip(&corpus_vecs)
		.map(|(agent, vec)| (crate::embeddings::cosine(task_vec, vec), *agent))
		.collect();
	sort_ranked(&mut ranked);
	Ok(ranked)
}

fn sort_ranked(ranked: &mut [RankedAgent<'_>]) {
	ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
}

/// An inclusive floor and lead. Adding the margin avoids subtracting two
/// nearly equal scores when a winner is right on the boundary.
fn clears_gate(ranked: &[RankedAgent<'_>], threshold: f32, margin: f32) -> bool {
	ranked.first().is_some_and(|(score, _)| {
		let runner_up = ranked.get(1).map_or(0.0, |(score, _)| *score);
		*score >= threshold && *score >= runner_up + margin
	})
}

fn pick_header<'a>(ranked: &[RankedAgent<'a>]) -> Option<RankedAgent<'a>> {
	clears_gate(ranked, HEADER_THRESHOLD, HEADER_MARGIN).then(|| ranked[0])
}

/// The scorer is authoritative: a plugin override could start a run
/// that both gates refused.
async fn choose_route<'a>(
	ranked: &[RankedAgent<'a>],
	rescue: impl Future<Output = anyhow::Result<Option<RankedAgent<'a>>>>,
) -> anyhow::Result<Option<RankedAgent<'a>>> {
	match pick_header(ranked) {
		Some(winner) => Ok(Some(winner)),
		None => rescue.await,
	}
}

/// A caller's narrow reach must not make the wrong specialty look like a
/// clear winner. Unreachable agents can block a rescue but cannot receive it.
fn pick_rescue<'a>(ranked: &[RankedAgent<'a>], reachable: &[&TapAgentHeader]) -> Option<RankedAgent<'a>> {
	let &(score, agent) = ranked.first()?;
	(clears_gate(ranked, RESCUE_THRESHOLD, RESCUE_MARGIN)
		&& reachable.iter().any(|candidate| candidate.tag == agent.tag))
	.then_some((score, agent))
}

/// Favor the most relevant specialty without losing the agent's broader fit.
/// An agent with no eligible skills keeps its header score rather than taking a penalty.
fn rescue_score(header: f32, skills: impl Iterator<Item = f32>) -> f32 {
	skills.reduce(f32::max).map_or(header, |skill| {
		RESCUE_HEADER_WEIGHT * header + RESCUE_SKILL_WEIGHT * skill
	})
}

/// Rank the whole catalog for the rescue. Namespace variants use the same
/// owned skills; their headers and scores still compete separately.
async fn try_rescue<'a>(
	task_vec: &[f32],
	agents: &'a [TapAgentHeader],
	reachable: &[&TapAgentHeader],
) -> anyhow::Result<Option<RankedAgent<'a>>> {
	let headers: Vec<_> = agents.iter().map(describe).collect();
	let header_vecs = crate::embeddings::embed_many(&headers).await?;
	let taps = crate::agent::taps::get_taps()?;
	let mut owned = std::collections::HashMap::new();
	let mut texts = Vec::new();
	let ranges: Vec<_> = agents
		.iter()
		.map(|agent| {
			let namespace = crate::agent::registry::namespace_of(&agent.tag);
			owned
				.entry(namespace)
				.or_insert_with(|| {
					let start = texts.len();
					texts.extend(crate::mcp::runtime::skill::tap_routing_texts(&taps, namespace));
					start..texts.len()
				})
				.clone()
		})
		.collect();
	let skills = if texts.is_empty() {
		Vec::new()
	} else {
		crate::embeddings::embed_many(&texts).await?
	};
	let skill_scores: Vec<_> = skills
		.iter()
		.map(|vec| crate::embeddings::cosine(task_vec, vec))
		.collect();
	let mut ranked: Vec<_> = agents
		.iter()
		.zip(header_vecs.iter().zip(ranges))
		.map(|(agent, (vec, range))| {
			let header = crate::embeddings::cosine(task_vec, vec);
			(rescue_score(header, skill_scores[range].iter().copied()), agent)
		})
		.collect();
	sort_ranked(&mut ranked);
	Ok(pick_rescue(&ranked, reachable))
}

/// The header text an agent is matched on.
fn describe(agent: &TapAgentHeader) -> String {
	let parts: Vec<&str> = [agent.header.title.as_deref(), agent.header.description.as_deref()]
		.into_iter()
		.flatten()
		.collect();
	if parts.is_empty() {
		agent.tag.clone()
	} else {
		parts.join(". ")
	}
}

#[cfg(test)]
#[path = "tap_route_tests.rs"]
mod tests;

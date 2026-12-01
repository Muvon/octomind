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

//! Pre-flight validation: name uniqueness and `{{var}}` reference resolution.

use super::schema::{Condition, ConditionalStep, LoopStep, ParallelStep, Sequential, Step, WorkflowDef, END_NODE};
use anyhow::{bail, Result};
use regex::Regex;
use std::collections::{HashMap, HashSet, VecDeque};

pub fn validate(wf: &WorkflowDef) -> Result<()> {
	if wf.steps.is_empty() {
		bail!("workflow has no steps");
	}

	if let Some(cap) = wf.max_cost {
		if !cap.is_finite() || cap <= 0.0 {
			bail!("max_cost must be a positive number (got {cap})");
		}
	}
	if matches!(wf.max_transitions, Some(0)) {
		bail!("max_transitions must be >= 1");
	}
	if !wf.is_graph() && wf.max_transitions.is_some() {
		bail!("max_transitions requires graph mode (set entry and [[edges]])");
	}

	// Collect names + uniqueness check (recurses into sub-steps).
	let mut all_names: HashSet<String> = HashSet::new();
	for step in &wf.steps {
		collect_names(step, &mut all_names)?;
	}

	// Structural checks per step.
	for step in &wf.steps {
		structural_check(step)?;
	}

	if wf.is_graph() {
		validate_graph(wf, &all_names)?;
	}

	// Reference resolution — walk in execution order, tracking what names
	// are available at each prompt.
	let mut available: HashSet<String> = HashSet::new();
	available.insert("input".into());

	if wf.is_graph() {
		available.extend(all_names);
		for step in &wf.steps {
			check_graph_step_refs(step, &available)?;
		}
	} else {
		for step in &wf.steps {
			check_step_refs(step, &mut available)?;
		}
	}

	Ok(())
}

fn validate_graph(wf: &WorkflowDef, all_names: &HashSet<String>) -> Result<()> {
	let entry = wf
		.entry
		.as_deref()
		.ok_or_else(|| anyhow::anyhow!("graph mode requires entry"))?;
	if wf.edges.is_empty() {
		bail!("graph mode requires at least one [[edges]] route");
	}
	if wf.max_transitions.is_none() {
		bail!("graph mode requires max_transitions");
	}

	let top_names: HashSet<&str> = wf.steps.iter().map(Step::name).collect();
	if !top_names.contains(entry) {
		bail!("graph entry references unknown top-level step '{}'", entry);
	}
	for step in &wf.steps {
		if let Step::Parallel(p) = step {
			if let Some(source) = &p.source {
				if !all_names.contains(source) {
					bail!(
						"dynamic parallel '{}' source references unknown output '{}'",
						p.name,
						source
					);
				}
			}
		}
	}

	let mut outgoing: HashMap<&str, Vec<&super::schema::Edge>> = HashMap::new();
	for edge in &wf.edges {
		if !top_names.contains(edge.from.as_str()) {
			bail!("edge.from references unknown top-level step '{}'", edge.from);
		}
		if edge.to != END_NODE && !top_names.contains(edge.to.as_str()) {
			bail!("edge.to references unknown top-level step '{}'", edge.to);
		}
		if let Some(cond) = &edge.when {
			validate_condition(&format!("edge '{} -> {}'", edge.from, edge.to), cond)?;
			if let Some(output) = &cond.output {
				if !all_names.contains(output) {
					bail!(
						"edge '{} -> {}' condition references unknown output '{}'",
						edge.from,
						edge.to,
						output
					);
				}
			}
		}
		outgoing.entry(&edge.from).or_default().push(edge);
	}

	for name in &top_names {
		let routes = outgoing
			.get(name)
			.ok_or_else(|| anyhow::anyhow!("graph node '{}' has no outgoing route to another node or $end", name))?;
		let unconditional: Vec<usize> = routes
			.iter()
			.enumerate()
			.filter_map(|(i, edge)| edge.when.is_none().then_some(i))
			.collect();
		if unconditional.len() != 1 {
			bail!(
				"graph node '{}' must have exactly one unconditional default edge (found {})",
				name,
				unconditional.len()
			);
		}
		if unconditional[0] + 1 != routes.len() {
			bail!("graph node '{}' unconditional default edge must be declared last", name);
		}
	}

	let mut reached: HashSet<&str> = HashSet::new();
	let mut queue = VecDeque::from([entry]);
	let mut reaches_end = false;
	while let Some(name) = queue.pop_front() {
		if !reached.insert(name) {
			continue;
		}
		if let Some(routes) = outgoing.get(name) {
			for edge in routes {
				if edge.to == END_NODE {
					reaches_end = true;
				} else {
					queue.push_back(edge.to.as_str());
				}
			}
		}
	}
	let mut unreachable: Vec<&str> = top_names.difference(&reached).copied().collect();
	unreachable.sort_unstable();
	if !unreachable.is_empty() {
		bail!("graph has unreachable top-level steps: {}", unreachable.join(", "));
	}
	if !reaches_end {
		bail!("graph has no reachable route to $end");
	}

	Ok(())
}

fn validate_condition(context: &str, condition: &Condition) -> Result<()> {
	if condition.contains.is_none() && condition.matches.is_none() {
		bail!("{context} condition must set 'contains' or 'matches'");
	}
	if condition.contains.as_deref().is_some_and(str::is_empty) {
		bail!("{context} condition.contains must not be empty; an empty pattern matches every output");
	}
	if let Some(pattern) = &condition.matches {
		if pattern.is_empty() {
			bail!("{context} condition.matches must not be empty; an empty pattern matches every output");
		}
		Regex::new(pattern).map_err(|e| anyhow::anyhow!("{context} condition.matches invalid regex: {e}"))?;
	}
	Ok(())
}

fn collect_names(step: &Step, names: &mut HashSet<String>) -> Result<()> {
	insert_unique(step.name(), names)?;
	let subs: &[Sequential] = match step {
		Step::Sequential(_) => &[],
		Step::Parallel(p) => &p.run,
		Step::Loop(l) => &l.run,
		Step::Conditional(c) => &c.run,
	};
	for s in subs {
		insert_unique(&s.name, names)?;
	}
	Ok(())
}

fn insert_unique(name: &str, names: &mut HashSet<String>) -> Result<()> {
	if name == "input" {
		bail!("step name 'input' is reserved (it's the substitution variable for stdin)");
	}
	if name == END_NODE {
		bail!("step name '$end' is reserved for graph termination");
	}
	if name.trim().is_empty() {
		bail!("step name must be non-empty");
	}
	if !names.insert(name.to_string()) {
		bail!("duplicate step name: '{}'", name);
	}
	Ok(())
}

fn structural_check(step: &Step) -> Result<()> {
	match step {
		Step::Sequential(s) => {
			validate_fields(s)?;
			reject_expansion(s)?;
			Ok(())
		}
		Step::Parallel(ParallelStep {
			name,
			source,
			match_pattern,
			run,
			min_success,
			max_parallel,
		}) => {
			if let Some(pattern) = match_pattern {
				let source = source
					.as_deref()
					.ok_or_else(|| anyhow::anyhow!("dynamic parallel '{name}' requires source"))?;
				// Dynamic: exactly one template sub-step; branches come from
				// matching the named source output at run time (count unknown here).
				if run.len() != 1 {
					bail!(
						"dynamic parallel '{}' (match set) must have exactly 1 sub-step (the per-item template)",
						name
					);
				}
				if source == name || run.iter().any(|step| step.name == source) {
					bail!(
						"dynamic parallel '{}' source '{}' must refer to an output outside the block",
						name,
						source
					);
				}
				let re = Regex::new(pattern)
					.map_err(|e| anyhow::anyhow!("dynamic parallel '{}': invalid match regex: {}", name, e))?;
				if re.captures_len() < 2 {
					bail!(
						"dynamic parallel '{}': match regex must define a capture group (group 1 supplies the item text)",
						name
					);
				}
				let template = &run[0];
				validate_fields(template)?;
				if template.count.is_some() {
					bail!(
						"dynamic parallel '{}': the template must not set count (one branch runs per match)",
						name
					);
				}
				if let Some(m) = min_success {
					if *m == 0 {
						bail!("dynamic parallel '{}': min_success must be >= 1", name);
					}
				}
			} else {
				if source.is_some() {
					bail!("parallel step '{}': source requires match", name);
				}
				if run.len() < 2 {
					bail!("parallel step '{}' must have at least 2 sub-steps", name);
				}
				for s in run {
					validate_fields(s)?;
					validate_expansion(s)?;
				}
				let total: u32 = run.iter().map(|s| s.replica_count()).sum();
				if let Some(m) = min_success {
					if *m == 0 || *m > total {
						bail!(
							"parallel step '{}': min_success {} must be between 1 and {} (total replicas)",
							name,
							m,
							total
						);
					}
				}
			}
			if let Some(mp) = max_parallel {
				if *mp == 0 {
					bail!("parallel step '{}': max_parallel must be >= 1", name);
				}
			}
			Ok(())
		}
		Step::Loop(LoopStep {
			name,
			run,
			exit_when,
			max_iterations,
			..
		}) => {
			if *max_iterations == 0 {
				bail!("loop step '{}': max_iterations must be >= 1", name);
			}
			if run.is_empty() {
				bail!("loop step '{}' must have at least 1 sub-step", name);
			}
			for s in run {
				validate_fields(s)?;
				reject_expansion(s)?;
			}
			let exit_when = match exit_when {
				Some(c) => c,
				None => bail!("loop step '{}' requires exit_when", name),
			};
			validate_condition(&format!("loop step '{name}' exit_when"), exit_when)?;
			Ok(())
		}
		Step::Conditional(ConditionalStep {
			name,
			condition,
			on_match,
			on_no_match,
			run,
		}) => {
			validate_condition(&format!("conditional step '{name}'"), condition)?;
			if on_match.is_empty() && on_no_match.is_empty() {
				bail!("conditional step '{}' requires on_match and/or on_no_match", name);
			}
			let sub_names: HashSet<&str> = run.iter().map(|s| s.name.as_str()).collect();
			for n in on_match.iter().chain(on_no_match.iter()) {
				if !sub_names.contains(n.as_str()) {
					bail!(
						"conditional step '{}': branch references unknown sub-step '{}'",
						name,
						n
					);
				}
			}
			for s in run {
				validate_fields(s)?;
				reject_expansion(s)?;
			}
			Ok(())
		}
	}
}

fn validate_fields(s: &Sequential) -> Result<()> {
	if s.role.trim().is_empty() {
		bail!("step '{}': role must not be empty", s.name);
	}
	if let Some(model) = &s.model {
		if model.trim().is_empty() {
			bail!("step '{}': model must not be empty when specified", s.name);
		}
	}
	if let Some(w) = &s.workdir {
		if w.trim().is_empty() {
			bail!("step '{}': workdir must not be empty when specified", s.name);
		}
	}
	Ok(())
}

/// `count` fans a sub-step into replicas — only meaningful inside a parallel
/// block. Reject it anywhere else so the config fails loudly rather than
/// silently ignoring the field.
fn reject_expansion(s: &Sequential) -> Result<()> {
	if s.count.is_some() {
		bail!("step '{}': 'count' is only valid on parallel sub-steps", s.name);
	}
	Ok(())
}

/// Validate the `count` fan-out field on a parallel sub-step.
fn validate_expansion(s: &Sequential) -> Result<()> {
	if let Some(c) = s.count {
		if c < 2 {
			bail!("step '{}': count must be >= 2 (omit it for a single run)", s.name);
		}
	}
	Ok(())
}

fn check_step_refs(step: &Step, available: &mut HashSet<String>) -> Result<()> {
	match step {
		Step::Sequential(s) => {
			check_refs(&s.name, &s.prompt, available)?;
			available.insert(s.name.clone());
		}
		Step::Parallel(p) => {
			if p.match_pattern.is_some() {
				if let Some(source) = &p.source {
					if !available.contains(source) {
						bail!(
							"dynamic parallel '{}': source references unavailable output '{}'",
							p.name,
							source
						);
					}
				}
				// Dynamic `match`: splits the named source output into items and
				// loops the single template over them. The block's own name is the
				// loop variable — in scope only for the template, bound to each
				// item at run time. After the join, both the sub-step name and the
				// block's canonical name expose the accumulated output downstream.
				let mut scope = available.clone();
				scope.insert(p.name.clone());
				let tpl = &p.run[0];
				check_refs(&tpl.name, &tpl.prompt, &scope)?;
				available.insert(tpl.name.clone());
				available.insert(p.name.clone());
			} else {
				// Static: sub-step prompts may reference outer scope but not each
				// other. Both the sub-step names and the block's own name (which
				// aggregates them) become available downstream.
				let outer = available.clone();
				for s in &p.run {
					check_refs(&s.name, &s.prompt, &outer)?;
				}
				for s in &p.run {
					available.insert(s.name.clone());
				}
				available.insert(p.name.clone());
			}
		}
		Step::Loop(l) => {
			// Inside the loop, sub-steps run sequentially; each iteration
			// makes prior siblings AND the loop's own outputs visible.
			let mut inner = available.clone();
			// Every loop sub-step name is visible to every other within
			// the loop because iterations re-bind them; relax forward-ref.
			for s in &l.run {
				inner.insert(s.name.clone());
			}
			for s in &l.run {
				check_refs(&s.name, &s.prompt, &inner)?;
			}
			for s in &l.run {
				available.insert(s.name.clone());
			}
			// The loop's own name is deliberately NOT referenceable: the executor
			// never stores an aggregate under it (unlike parallel blocks), so a
			// `{{loop-name}}` reference or exit_when.output = "loop-name" would
			// silently resolve to nothing at runtime. Fail here instead.

			// exit_when.output must be a known step (or omitted → last).
			if let Some(cond) = &l.exit_when {
				if let Some(o) = &cond.output {
					if !available.contains(o) {
						bail!(
							"loop step '{}': exit_when.output references unknown step '{}'",
							l.name,
							o
						);
					}
				}
			}
		}
		Step::Conditional(c) => {
			if let Some(o) = &c.condition.output {
				if !available.contains(o) {
					bail!(
						"conditional step '{}': condition.output references unknown step '{}'",
						c.name,
						o
					);
				}
			}
			let outer = available.clone();
			// Branch sub-steps run sequentially within their branch.
			let mut branch_scope = outer.clone();
			for s in &c.run {
				check_refs(&s.name, &s.prompt, &branch_scope)?;
				branch_scope.insert(s.name.clone());
			}
			for s in &c.run {
				available.insert(s.name.clone());
			}
			// Like loops, the conditional's own name is NOT referenceable — the
			// executor only stores branch sub-step outputs, never c.name itself.
		}
	}
	Ok(())
}

/// Graph routes define execution order, so declarations may reference outputs
/// from nodes written later in the TOML. We still preserve block-local scope:
/// parallel siblings cannot consume each other because they start together.
fn check_graph_step_refs(step: &Step, known: &HashSet<String>) -> Result<()> {
	match step {
		Step::Sequential(s) => check_refs(&s.name, &s.prompt, known),
		Step::Parallel(p) => {
			let mut scope = known.clone();
			for sub in &p.run {
				scope.remove(&sub.name);
			}
			scope.remove(&p.name);
			if p.match_pattern.is_some() {
				// During dynamic fan-out the block name is the per-item loop variable.
				scope.insert(p.name.clone());
			}
			for sub in &p.run {
				check_refs(&sub.name, &sub.prompt, &scope)?;
			}
			Ok(())
		}
		Step::Loop(l) => {
			for sub in &l.run {
				check_refs(&sub.name, &sub.prompt, known)?;
			}
			if let Some(o) = l.exit_when.as_ref().and_then(|cond| cond.output.as_ref()) {
				if !known.contains(o) {
					bail!(
						"loop step '{}': exit_when.output references unknown step '{}'",
						l.name,
						o
					);
				}
			}
			Ok(())
		}
		Step::Conditional(c) => {
			if let Some(o) = &c.condition.output {
				if !known.contains(o) {
					bail!(
						"conditional step '{}': condition.output references unknown step '{}'",
						c.name,
						o
					);
				}
			}
			for sub in &c.run {
				check_refs(&sub.name, &sub.prompt, known)?;
			}
			Ok(())
		}
	}
}

/// Built-in placeholders expanded at run time by
/// `helper_functions::process_placeholders_async` (pass 2 of step prompt
/// substitution). They are not step outputs, so reference-checking must treat
/// them as always-available — otherwise a prompt using `{{CONTEXT}}` etc. fails
/// pre-flight and never reaches the expansion pass. Keep in sync with that
/// function's `needs_*` checks (the source of truth).
const BUILTIN_PLACEHOLDERS: &[&str] = &[
	"DATE",
	"SHELL",
	"OS",
	"BINARIES",
	"CWD",
	"ROLE",
	"SYSTEM",
	"CONTEXT",
	"GIT_STATUS",
	"GIT_TREE",
	"README",
];

pub(crate) fn is_builtin_placeholder(name: &str) -> bool {
	BUILTIN_PLACEHOLDERS.contains(&name)
}

fn check_refs(step_name: &str, prompt: &str, available: &HashSet<String>) -> Result<()> {
	let re = var_regex();
	for cap in re.captures_iter(prompt) {
		let var = &cap[1];
		if is_builtin_placeholder(var) || available.contains(var) {
			continue;
		}
		bail!("step '{}' references unknown variable '{{{{{}}}}}", step_name, var);
	}
	Ok(())
}

pub fn var_regex() -> Regex {
	// Allow word chars and dashes.
	Regex::new(r"\{\{([A-Za-z_][A-Za-z0-9_\-]*)\}\}").expect("static regex")
}

/// Validate that every step role is a *public tap role* — an agent tag
/// (`<ns>` or `<ns>:<variant>`) present in `public_roles` (built from `taps::list_agent_tags()`).
///
/// Applied to tap-fetched (public) workflows only: they may reference public
/// roles installed via taps, never local config roles, so the workflow stays
/// portable to anyone with the same taps. Local workflow files keep full
/// freedom (they can use local roles).
pub fn validate_public_roles(wf: &WorkflowDef, public_roles: &HashSet<String>) -> Result<()> {
	for step in &wf.steps {
		for s in step_sequentials(step) {
			let role = crate::agent::registry::canonical_tag(&s.role);
			// A workflow written before the agents were merged names a retired tag, which runs as
			// the agent that replaced it.
			let current = crate::agent::registry::current_agent_tag(role).unwrap_or(role);
			if !public_roles.contains(role) && !public_roles.contains(current) {
				bail!(
					"step '{}': role '{}' is not a public tap role. \
					 Public workflows may only use agents available in taps \
					 (run `octomind tap` to see installed taps).",
					s.name,
					s.role
				);
			}
		}
	}
	Ok(())
}

/// All leaf `Sequential` steps reachable from a top-level step.
fn step_sequentials(step: &Step) -> Vec<&Sequential> {
	match step {
		Step::Sequential(s) => vec![s],
		Step::Parallel(p) => p.run.iter().collect(),
		Step::Loop(l) => l.run.iter().collect(),
		Step::Conditional(c) => c.run.iter().collect(),
	}
}

#[cfg(test)]
#[path = "validate_tests.rs"]
mod tests;

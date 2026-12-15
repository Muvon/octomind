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

//! The `octomind acp` command line: its flags, and the role they name.

use anyhow::Result;
use clap::Args;

use super::AcpRunOptions;
use crate::agent::deps::RoleDeps;
use crate::config::Config;

#[derive(Args, Debug)]
pub struct AcpArgs {
	/// Agent tag (e.g. `developer` or `developer:rust`): a tap agent, or a role defined in your config, which wins over a tap agent of the same name.
	/// Omit to use the default role from config.
	#[arg(value_name = "TAG")]
	pub tag: Option<String>,

	/// Session name — used as the preferred name when the client creates a session.
	#[arg(long, short = 'n', value_name = "NAME")]
	pub name: Option<String>,

	/// Resume a specific session by name on the next client `new_session` request.
	#[arg(long, short = 'r', value_name = "SESSION")]
	pub resume: Option<String>,

	/// Resume the most recent session for the current working directory on the
	/// next client `new_session` request.
	#[arg(long)]
	pub resume_recent: bool,

	/// Override the model for sessions started by this ACP agent
	/// (e.g. `openrouter:anthropic/claude-sonnet-4`).
	/// Priority: CLI --model > role.model > config.model
	#[arg(long, short = 'm', value_name = "MODEL")]
	pub model: Option<String>,

	/// Override the reasoning effort for sessions started by this ACP agent:
	/// none, low, medium, high, xhigh or max.
	/// Priority: CLI --effort > role.reasoning_effort > config.reasoning_effort
	#[arg(long, value_name = "LEVEL", value_parser = parse_effort)]
	pub effort: Option<crate::config::ReasoningEffortConfig>,

	/// Restrict all filesystem writes to the current working directory
	#[arg(long)]
	pub sandbox: bool,

	/// Every session this agent creates is read-only: only tools whose
	/// `readOnlyHint` is true are offered or run.
	#[arg(long)]
	pub readonly: bool,

	/// Set by a parent that starts a copy of itself: this session may not start
	/// further copies of itself.
	#[arg(long, hide = true)]
	pub copy: bool,
	/// Load the exact manifest pinned to this tap-run id before initializing any servers.
	#[arg(long, hide = true, requires_all = ["name","tag"])]
	pub bound_tap: bool,
}

fn parse_effort(level: &str) -> Result<crate::config::ReasoningEffortConfig, String> {
	crate::config::ReasoningEffortConfig::parse(level).ok_or_else(|| {
		let levels = crate::config::ReasoningEffortConfig::ALL.map(|level| level.as_str());
		format!("expected one of {}", levels.join(", "))
	})
}

impl AcpRunOptions {
	/// The options `args` asks for. `deps` are the role's dependency scripts, still to run;
	/// `startup_error` is why the role could not start, if it could not.
	pub fn from_args(args: &AcpArgs, deps: RoleDeps, startup_error: Option<String>) -> Self {
		Self {
			name: args.name.clone(),
			resume: args.resume.clone(),
			resume_recent: args.resume_recent,
			model: args.model.clone(),
			reasoning_effort: args.effort,
			deps,
			startup_error,
			mode: crate::session::context::SessionMode {
				readonly: args.readonly,
				copy: args.copy,
			},
		}
	}
}

/// Resolve the role `args` names: the manifest its parent pinned to a tap run, a tap
/// agent, or a role of the configuration. Its dependency scripts are returned unrun and its MCP
/// servers are not started: both wait for the agent's first session.
pub async fn resolve_role(args: &AcpArgs, config: &Config) -> Result<(Config, String, RoleDeps)> {
	if !args.bound_tap {
		return crate::agent::resolver::resolve_role_and_deps(args.tag.as_deref(), config, None).await;
	}
	let tag = args.tag.as_deref().expect("clap requires --tag with --bound-tap");
	let id = args.name.as_deref().expect("clap requires --name with --bound-tap");
	let manifest = crate::agent::manifest::Manifest::read_run(id, tag)?;
	let (mut resolved, role, deps) = crate::agent::resolver::resolve_manifest(manifest, config, None).await?;
	resolved.bound_tap_run = true;
	Ok((resolved, role, deps))
}

/// What an agent serves when its role cannot start (a missing INPUT/ENV value, an
/// unknown tag): the base configuration, the tag it was asked
/// for, and the reason. The agent answers every session request with that reason,
/// because a client that only saw the connection close could not tell what failed.
pub fn failed_start(args: &AcpArgs, config: &Config, error: &anyhow::Error) -> (Config, String, Option<String>) {
	let tag = args.tag.clone().unwrap_or_else(|| config.default.clone());
	let message = format!("Agent '{tag}' cannot start: {error:#}");
	(config.clone(), tag, Some(message))
}

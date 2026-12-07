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

use octomind::acp::AcpRunOptions;

pub use octomind::acp::AcpArgs;

/// Execute the acp command — runs Octomind as an ACP agent over stdio
pub async fn execute(args: &AcpArgs, config: &octomind::Config) -> Result<(), anyhow::Error> {
	// stdout is the protocol stream, so a role that cannot start (a missing
	// INPUT/ENV value, an unknown tag) is reported over ACP rather than by
	// exiting: a parent agent would otherwise only see the pipe close.
	let started = if args.bound_tap {
		start_bound_tap(args, config).await
	} else {
		super::common::startup(args.tag.as_deref(), config, false).await
	};
	let (resolved_config, role, startup_error) = match started {
		Ok((resolved_config, role)) => (resolved_config, role, None),
		Err(error) => octomind::acp::failed_start(args, config, &error),
	};
	octomind::acp::run(resolved_config, role, AcpRunOptions::from_args(args, startup_error)).await
}

/// Start a run pinned to the tap manifest written for it by its parent.
async fn start_bound_tap(args: &AcpArgs, config: &octomind::Config) -> anyhow::Result<(octomind::Config, String)> {
	let (resolved, role) = octomind::acp::resolve_role(args, config).await?;
	octomind::mcp::initialize_mcp_for_role(&role, &resolved).await?;
	Ok((resolved, role))
}

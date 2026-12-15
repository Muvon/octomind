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
	//
	// The role's dependency scripts run and its MCP servers start with its first session, not
	// here: the client's `initialize` is answered as soon as the role is known, however long
	// they take.
	let (resolved_config, role, deps, startup_error) = match octomind::acp::resolve_role(args, config).await {
		Ok((resolved_config, role, deps)) => (resolved_config, role, deps, None),
		Err(error) => {
			let (base_config, tag, startup_error) = octomind::acp::failed_start(args, config, &error);
			(base_config, tag, Default::default(), startup_error)
		}
	};
	octomind::acp::run(
		resolved_config,
		role,
		AcpRunOptions::from_args(args, deps, startup_error),
	)
	.await
}

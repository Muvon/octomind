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

use clap::Args;

#[derive(Args, Debug)]
pub struct ServerArgs {
	/// Agent tag (e.g. `developer` or `developer:rust`): a tap agent, or a role defined in your config, which wins over a tap agent of the same name.
	/// Omit to use the default role from config.
	#[arg(value_name = "TAG")]
	pub tag: Option<String>,

	/// Host address to bind to
	#[arg(long, default_value = "127.0.0.1")]
	pub host: String,

	/// Port to listen on. `0` picks a free port; the bound address is printed
	/// on the `WebSocket server started on ws://…` line.
	#[arg(long, short, default_value = "8080")]
	pub port: u16,

	/// Restrict all filesystem writes to the current working directory
	#[arg(long)]
	pub sandbox: bool,

	/// Browser origin permitted to connect (repeatable, e.g.
	/// `--allow-origin http://localhost:3000`). Handshakes carrying an
	/// unlisted `Origin` header are refused with HTTP 403. Native clients
	/// send no `Origin` and never need this.
	#[arg(long = "allow-origin", value_name = "ORIGIN")]
	pub allow_origin: Vec<String>,
}

/// Execute the server command
pub async fn execute(args: &ServerArgs, config: &octomind::Config) -> Result<(), anyhow::Error> {
	use octomind::websocket::WebSocketServer;

	let (resolved_config, role) =
		octomind::agent::resolver::resolve_config_and_role(args.tag.as_deref(), config, None).await?;

	// Initialize tracing for WebSocket mode - logs to file
	// stdout/stderr are used for server status messages
	let log_level = resolved_config.log_level.as_str();
	if let Err(e) = octomind::logging::tracing_setup::init_tracing(
		octomind::logging::tracing_setup::LoggingMode::WebSocket,
		log_level,
	) {
		eprintln!("Warning: Failed to initialize tracing: {}", e);
	}

	super::common::startup_mcp_only(&role, &resolved_config, true).await?;

	// Create and start WebSocket server. The token comes from the environment
	// only: a command-line flag would show it to every local user in `ps`.
	let server = WebSocketServer::new(&args.host, args.port, resolved_config, role, args.allow_origin.clone())?
		.with_token(std::env::var("OCTOMIND_SERVER_TOKEN").ok());
	// Asked to stop, the server reports the sessions it still holds. The caller
	// then closes the MCP servers and sends telemetry, as after any command.
	tokio::select! {
		served = server.start() => served?,
		() = stop_requested() => {
			// Asked again, the process ends at once: a clean stop that hangs must
			// not need a kill.
			tokio::spawn(async {
				stop_requested().await;
				std::process::exit(EXIT_STOPPED_TWICE);
			});
			server.record_open_sessions().await;
			server.shut_down_engines().await;
		}
	}

	Ok(())
}

/// Exit status when a second request to stop cut the clean stop short: what a
/// shell reports for a process ended by SIGINT.
const EXIT_STOPPED_TWICE: i32 = 130;

/// Resolves when the process is asked to stop: Ctrl+C, or SIGTERM on Unix, which
/// is what `docker stop` and service managers send.
async fn stop_requested() {
	#[cfg(unix)]
	{
		use tokio::signal::unix::{signal, SignalKind};
		let mut terminate = signal(SignalKind::terminate()).expect("listen for SIGTERM");
		tokio::select! {
			interrupted = tokio::signal::ctrl_c() => interrupted.expect("listen for Ctrl+C"),
			_ = terminate.recv() => {}
		}
	}
	#[cfg(not(unix))]
	tokio::signal::ctrl_c().await.expect("listen for Ctrl+C");
}

#[cfg(test)]
#[path = "server_tests.rs"]
mod tests;

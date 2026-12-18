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

use std::sync::Arc;
use tokio::sync::watch;

use super::Config;

#[derive(Clone)]
pub(crate) struct Reload {
	receiver: watch::Receiver<(u64, Arc<Config>)>,
	generation: u64,
}

impl std::fmt::Debug for Reload {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("Reload")
			.field("generation", &self.generation)
			.finish_non_exhaustive()
	}
}

/// The resolved launch overlay; replaying it does not fetch taps, expand
/// credentials again, or run dependencies.
pub(crate) struct ManifestOverlay {
	pub role: String,
	pub toml: String,
	pub model_keys: Vec<String>,
}

impl std::fmt::Debug for ManifestOverlay {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("ManifestOverlay")
			.field("role", &self.role)
			.finish_non_exhaustive()
	}
}

fn report_reload_rejection(message: &str) {
	if crate::logging::tracing_setup::is_structured_output_mode() {
		crate::log_error!(message);
	} else {
		use colored::Colorize;
		// CLI rejections must stay visible even when RUST_LOG filters out errors.
		crate::eprintln!("{}", message.bright_red());
	}
}

#[cfg(unix)]
pub fn listen(config: &mut Config, overrides: Vec<String>) -> anyhow::Result<()> {
	use tokio::signal::unix::{signal, SignalKind};

	let path = config.config_path.clone().expect("startup config should have a path");
	let mut hup = signal(SignalKind::hangup())?;
	let (sender, receiver) = watch::channel((0, Arc::new(config.clone())));
	config.reload = Some(Reload {
		receiver,
		generation: 0,
	});
	tokio::spawn(async move {
		let mut generation = 0;
		while hup.recv().await.is_some() {
			let path = path.clone();
			let overrides = overrides.clone();
			match tokio::task::spawn_blocking(move || Config::read_config_directory(path, &overrides)).await {
				Ok(Ok(candidate)) => {
					let accepted = sender.borrow().1.clone();
					if let Some(reason) = restart_required(&accepted, &candidate) {
						report_reload_rejection(&format!(
							"SIGHUP: configuration reload rejected; restart required ({reason})"
						));
						continue;
					}
					if !changed_models_have_credentials(&accepted, &candidate) {
						report_reload_rejection(
							"SIGHUP: configuration reload rejected; changed model selection failed local provider credential validation"
						);
						continue;
					}
					generation += 1;
					sender.send_replace((generation, Arc::new(candidate)));
					use crate::logging::tracing_setup::{is_structured_output_mode, is_tracing_initialized};
					if is_structured_output_mode() && is_tracing_initialized() {
						// This task has no session config for log_info! to consult.
						tracing::info!("SIGHUP: configuration reloaded");
					}
				}
				// Parse/validation diagnostics can contain config values or entire lines.
				_ => report_reload_rejection(
					"SIGHUP: configuration reload rejected; check configuration files and launch overrides",
				),
			}
		}
	});
	Ok(())
}

#[cfg(not(unix))]
pub fn listen(_: &mut Config, _: Vec<String>) -> anyhow::Result<()> {
	Ok(())
}

#[cfg(unix)]
fn restart_required(accepted: &Config, candidate: &Config) -> Option<&'static str> {
	if accepted.mcp.servers != candidate.mcp.servers
		|| accepted.mcp.allowed_tools != candidate.mcp.allowed_tools
		|| accepted.mcp.code_mode != candidate.mcp.code_mode
		|| accepted.role_map.len() != candidate.role_map.len()
		|| accepted
			.role_map
			.iter()
			.any(|(name, role)| candidate.role_map.get(name).is_none_or(|other| other.mcp != role.mcp))
		|| accepted.capabilities != candidate.capabilities
		|| accepted.auto_capabilities != candidate.auto_capabilities
		|| accepted.skills.auto_activation != candidate.skills.auto_activation
		|| accepted.compression.attention.enabled != candidate.compression.attention.enabled
		|| accepted.compression.attention.governance.enabled != candidate.compression.attention.governance.enabled
	{
		return Some("MCP routing, role membership, or tool permissions");
	}
	// Removing an override can uncover an unchanged alias, namespace, or manifest model.
	if accepted.taps.keys().any(|key| !candidate.taps.contains_key(key)) {
		return Some("removing a tap model override");
	}
	// Replay can supply a different inherited compression model from a pinned manifest.
	if accepted.compression.model.model.is_some() && candidate.compression.model.model.is_none() {
		return Some("removing a compression model override");
	}
	if accepted.hooks != candidate.hooks {
		return Some("webhook definitions");
	}
	if accepted.max_session_tokens_threshold != candidate.max_session_tokens_threshold {
		return Some("max_session_tokens_threshold");
	}
	if accepted.version != candidate.version
		|| accepted.sandbox != candidate.sandbox
		|| accepted.plugins != candidate.plugins
		|| accepted.telemetry != candidate.telemetry
		|| accepted.registry.tap != candidate.registry.tap
		|| accepted.registry.git_ref != candidate.registry.git_ref
		|| accepted.default != candidate.default
	{
		return Some("process startup settings");
	}
	None
}

#[cfg(unix)]
fn changed_models_have_credentials(accepted: &Config, candidate: &Config) -> bool {
	use crate::session::chat::session::validate_provider_credentials;

	let usable =
		|previous: Option<&str>, next: &str| previous == Some(next) || validate_provider_credentials(next).is_ok();
	usable(Some(&accepted.model_profile.model), &candidate.model_profile.model)
		&& candidate
			.role_map
			.keys()
			.all(|role| usable(Some(&accepted.get_model(role)), &candidate.get_model(role)))
		&& candidate
			.taps
			.iter()
			.all(|(key, model)| usable(accepted.taps.get(key).map(String::as_str), model))
		&& candidate
			.compression
			.model
			.model
			.as_deref()
			.is_none_or(|model| usable(accepted.compression.model.model.as_deref(), model))
}

impl Config {
	pub(crate) fn reload_generation(&self) -> Option<u64> {
		self.reload.as_ref().map(|reload| reload.generation)
	}

	/// Adopt one immutable process snapshot, keeping an already resolved role
	/// and the routing/runtime overlays of this particular consumer intact.
	pub(crate) fn reloaded(&self, role: &str) -> Option<Self> {
		let reload = self.reload.as_ref()?;
		let (generation, snapshot) = reload.receiver.borrow().clone();
		if generation == reload.generation {
			return None;
		}
		let mut config = (*snapshot).clone();
		for overlay in &self.reload_manifests {
			config.roles.retain(|role| role.name != overlay.role);
			config = match super::loading::merge_agent_toml(&config, &overlay.toml) {
				Ok(mut merged) => {
					merged.tap_model_override = overlay
						.model_keys
						.iter()
						.find_map(|key| snapshot.taps.get(key))
						.cloned();
					if let Some(model) = &merged.tap_model_override {
						merged.model_profile.model.clone_from(model);
					}
					merged
				}
				Err(_) => {
					report_reload_rejection(
						"SIGHUP: could not apply the pinned role overlay; retaining its previous configuration",
					);
					return None;
				}
			};
		}
		// Keep ACP-injected servers, auto-bind, interactive grants and any
		// filtering already reflected in the session's tool map.
		config.mcp.servers.clone_from(&self.mcp.servers);
		config.mcp.allowed_tools.clone_from(&self.mcp.allowed_tools);
		config.mcp.code_mode = self.mcp.code_mode;
		for (name, old_role) in &self.role_map {
			if let Some(new_role) = config.role_map.get_mut(name) {
				new_role.mcp.clone_from(&old_role.mcp);
			}
		}
		config.mcp.async_yield_seconds = snapshot.mcp.async_yield_seconds;
		config.mcp.async_max_wait_seconds = snapshot.mcp.async_max_wait_seconds;
		config.global_allowed_tools.clone_from(&self.global_allowed_tools);
		if self.global_allowed_tools.is_some() {
			config.system = Some(config.get_role_config_struct(role).system.clone());
		}
		config.runtime_output_mode.clone_from(&self.runtime_output_mode);
		config.working_directory.clone_from(&self.working_directory);
		config.authored_grants.clone_from(&self.authored_grants);
		config.bound_tap_run = self.bound_tap_run;
		config.tap_manifest.clone_from(&self.tap_manifest);
		config.reload_manifests.clone_from(&self.reload_manifests);
		config.config_path.clone_from(&snapshot.config_path);
		config.reload = Some(Reload {
			generation,
			..reload.clone()
		});
		if let Some(level) = &self.runtime_log_level {
			config.set_log_level_override(level.clone());
		}
		Some(config)
	}

	pub(crate) fn set_log_level_override(&mut self, level: super::LogLevel) {
		self.runtime_log_level = Some(level.clone());
		self.log_level = level;
	}
}

#[cfg(all(test, unix))]
#[path = "reload_tests.rs"]
pub(crate) mod tests;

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

use super::*;
use crate::config::hooks::HookConfig;

pub(crate) fn reload_channel(config: &mut Config) -> watch::Sender<(u64, Arc<Config>)> {
	let (sender, receiver) = watch::channel((0, Arc::new(config.clone())));
	config.reload = Some(Reload {
		receiver,
		generation: 0,
	});
	sender
}

fn test_config() -> Config {
	toml::from_str(&crate::config::template_with_assistant_role::template_with_assistant_role())
		.expect("parse default config template")
}

#[test]
fn changing_a_webhook_requires_restart() {
	let mut startup = test_config();
	startup.hooks.push(HookConfig {
		name: "incoming".into(),
		bind: "127.0.0.1:9876".into(),
		script: "hook.sh".into(),
		timeout: 30,
	});
	let mut candidate = startup.clone();
	candidate.hooks[0].timeout += 1;
	candidate.validate().expect("valid reload candidate");
	assert!(restart_required(&startup, &candidate).is_some());
}

#[test]
fn changing_the_session_token_threshold_requires_restart() {
	let mut startup = test_config();
	startup.max_session_tokens_threshold = 0;
	let mut candidate = startup.clone();
	candidate.max_session_tokens_threshold = 1;
	candidate.validate().expect("valid reload candidate");
	assert!(restart_required(&startup, &candidate).is_some());
}

const UNKNOWN_PROVIDER_MODEL: &str = "reload-test-unknown-provider:model";
const LOCAL_MODEL: &str = "ollama:reload-test";

#[test]
fn reload_checks_new_and_changed_tap_models_but_not_unchanged_entries() {
	let mut accepted = test_config();
	accepted.taps.insert("developer".into(), UNKNOWN_PROVIDER_MODEL.into());
	assert!(changed_models_have_credentials(&accepted, &accepted));

	let mut candidate = accepted.clone();
	candidate
		.taps
		.insert("developer:rust".into(), UNKNOWN_PROVIDER_MODEL.into());
	assert!(!changed_models_have_credentials(&accepted, &candidate));

	candidate.taps.insert("developer:rust".into(), LOCAL_MODEL.into());
	assert!(changed_models_have_credentials(&accepted, &candidate));

	let accepted = candidate.clone();
	candidate
		.taps
		.insert("developer:rust".into(), UNKNOWN_PROVIDER_MODEL.into());
	assert!(!changed_models_have_credentials(&accepted, &candidate));
}

#[test]
fn removing_a_tap_override_can_expose_an_unchanged_fallback() {
	let startup = test_config();
	let mut accepted = startup.clone();
	accepted.taps.insert("developer".into(), UNKNOWN_PROVIDER_MODEL.into());
	accepted.taps.insert("developer:rust".into(), LOCAL_MODEL.into());

	let mut candidate = accepted.clone();
	candidate.taps.remove("developer:rust");
	assert_eq!(restart_required(&startup, &candidate), None);
	assert_eq!(
		restart_required(&accepted, &candidate),
		Some("removing a tap model override")
	);
}

#[test]
fn removing_an_explicit_compression_model_can_expose_a_manifest_fallback() {
	let mut accepted = test_config();
	accepted.model_profile.model = LOCAL_MODEL.into();
	accepted.compression.model.model = Some(LOCAL_MODEL.into());
	let mut candidate = accepted.clone();
	candidate.compression.model.model = None;
	assert_eq!(candidate.get_compression_model_profile().model, LOCAL_MODEL);

	let manifest = format!("model = \"{UNKNOWN_PROVIDER_MODEL}\"\n");
	let merged = crate::config::loading::merge_agent_toml(&candidate, &manifest).expect("merge pinned manifest");
	assert_eq!(merged.get_compression_model_profile().model, UNKNOWN_PROVIDER_MODEL);
	assert_eq!(
		restart_required(&accepted, &candidate),
		Some("removing a compression model override")
	);
}

#[test]
fn reload_checks_new_and_changed_explicit_compression_models() {
	let mut accepted = test_config();
	accepted.model_profile.model = UNKNOWN_PROVIDER_MODEL.into();
	accepted.compression.model.model = None;
	let mut candidate = accepted.clone();

	candidate.compression.model.model = Some(UNKNOWN_PROVIDER_MODEL.into());
	assert_eq!(restart_required(&accepted, &candidate), None);
	assert!(!changed_models_have_credentials(&accepted, &candidate));

	candidate.compression.model.model = Some(LOCAL_MODEL.into());
	assert_eq!(restart_required(&accepted, &candidate), None);
	assert!(changed_models_have_credentials(&accepted, &candidate));

	let accepted = candidate.clone();
	candidate.compression.model.model = Some(UNKNOWN_PROVIDER_MODEL.into());
	assert_eq!(restart_required(&accepted, &candidate), None);
	assert!(!changed_models_have_credentials(&accepted, &candidate));
}

#[test]
fn skill_advice_can_be_disabled_by_a_live_reload() {
	let mut accepted = test_config();
	let sender = reload_channel(&mut accepted);
	let mut candidate = accepted.clone();
	candidate.reload = None;
	candidate.skills.activation_advice = false;

	assert_eq!(restart_required(&accepted, &candidate), None);
	sender.send((1, Arc::new(candidate))).unwrap();
	let reloaded = accepted.reloaded("assistant").unwrap();
	assert!(!reloaded.skills.activation_advice);
	assert!(reloaded.skills.auto_activation);
	assert_eq!(reloaded.mcp.servers, accepted.mcp.servers);
}

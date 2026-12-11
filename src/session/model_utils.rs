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

// Utilities for model-specific features

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::providers::{AiProvider, ProviderFactory};

/// How long a "no" from a provider stands: it is asked again only after that,
/// so a lookup that keeps failing does not delay every request and every tool
/// round of the same model. A "yes" is the provider's own to remember.
const NO_ASYNC_TOOLS_FOR: Duration = Duration::from_secs(600);

// Model string -> when its "no" expires.
static NO_ASYNC_TOOLS: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

/// Whether a model may receive image attachments.
pub fn model_supports_vision(model: &str) -> anyhow::Result<bool> {
	let (provider, actual_model) = ProviderFactory::get_provider_for_model(model)?;
	Ok(provider_supports_vision(provider.as_ref(), &actual_model))
}

/// Whether an already-resolved provider's model may receive image attachments.
///
/// Unknown models stay permissive because proxy providers can expose models
/// that are newer than octolib's reference table.
pub fn provider_supports_vision(provider: &dyn AiProvider, actual_model: &str) -> bool {
	octolib::llm::reference_capabilities::get_reference_capabilities(actual_model).is_none()
		|| provider.supports_vision(actual_model)
}

/// Whether a model may receive video attachments.
///
/// Unknown models stay permissive because proxy providers can expose models
/// that are newer than octolib's reference table.
pub fn model_supports_video(model: &str) -> anyhow::Result<bool> {
	let (provider, actual_model) = ProviderFactory::get_provider_for_model(model)?;
	if octolib::llm::reference_capabilities::get_reference_capabilities(&actual_model).is_none() {
		return Ok(true);
	}
	Ok(provider.supports_video(&actual_model))
}

/// Whether the model can be sent the results of async tool calls as Anthropic
/// defines them (a running result, then the wait tool). Only its provider can
/// say, for this endpoint: an unknown model and a failed lookup answer false.
pub async fn model_supports_async_tools(model: &str) -> bool {
	// The scripted provider of a test has no Models API to ask, so the test states
	// it itself. Thread-local: a test and its runtime share one thread.
	#[cfg(test)]
	if let Some(support) = ASYNC_TOOLS_FOR_TESTS.with(|stated| stated.get()) {
		return support;
	}
	if refused_recently(model) {
		return false;
	}
	let Ok((provider, actual_model)) = ProviderFactory::get_provider_for_model(model) else {
		return false;
	};
	if provider.supports_async_tools(&actual_model).await {
		return true;
	}
	NO_ASYNC_TOOLS
		.lock()
		.expect("the memo of unsupported models should be lockable")
		.insert(model.to_string(), Instant::now() + NO_ASYNC_TOOLS_FOR);
	false
}

/// Whether the provider said no to `model` recently enough not to be asked again.
fn refused_recently(model: &str) -> bool {
	NO_ASYNC_TOOLS
		.lock()
		.expect("the memo of unsupported models should be lockable")
		.get(model)
		.is_some_and(|until| *until > Instant::now())
}

// What a test states about its model's support for async tool results, until
// reset to `None`.
#[cfg(test)]
thread_local! {
	static ASYNC_TOOLS_FOR_TESTS: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

#[cfg(test)]
pub(crate) fn async_tools_for_tests(support: Option<bool>) {
	ASYNC_TOOLS_FOR_TESTS.with(|stated| stated.set(support));
}

/// Provider-reported context window (max input tokens) for a model.
/// None when the model string doesn't resolve to a configured provider.
pub fn model_max_input_tokens(model: &str) -> Option<usize> {
	ProviderFactory::get_provider_for_model(model)
		.ok()
		.map(|(provider, actual_model)| provider.get_max_input_tokens(&actual_model))
}

// Function to check if a model supports caching
/// Whether the provider sends stored assistant `thinking` back with later
/// requests, so it occupies context the model actually reads. Answered by the
/// provider itself (`AiProvider::replays_thinking`), which owns the request
/// builder that does or does not replay it. Counting dropped thinking towards
/// the context estimate made a 60k-token prompt read as 100k (measured on
/// deepseek-v4-flash via Alibaba), so folds fired at half the fire line and
/// the "tokens saved" they reported were mostly text the provider never saw.
/// An unresolvable model (unknown provider, unsupported name) counts nothing.
pub fn model_replays_thinking(model: &str) -> bool {
	ProviderFactory::get_provider_for_model(model)
		.map(|(provider, actual_model)| provider.replays_thinking(&actual_model))
		.unwrap_or(false)
}

pub fn model_supports_caching(model: &str) -> bool {
	// Try to use the new provider system first
	if let Ok((provider, actual_model)) = ProviderFactory::get_provider_for_model(model) {
		return provider.supports_caching(&actual_model);
	}

	// Fallback to legacy logic for backward compatibility
	let supported_models = [
		"anthropic/",       // All Anthropic (Claude) models
		"google/",          // Google models
		"anthropic.claude", // Alternative format for Anthropic models
		"gemini",           // Google Gemini models
	];

	// Check if the model name contains any of the supported prefixes
	supported_models
		.iter()
		.any(|prefix| model.to_lowercase().contains(prefix))
}

#[cfg(test)]
#[path = "model_utils_tests.rs"]
mod tests;

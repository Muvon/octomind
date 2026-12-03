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

// API preparation utilities

use super::core::ChatSession;
use crate::config::Config;
use crate::log_info;
use crate::session::model_supports_caching;
use anyhow::Result;

// Helper function to prepare for API call (context truncation and caching)
pub async fn prepare_for_api_call(
	chat_session: &mut ChatSession,
	config: &Config,
	mut operation_rx: tokio::sync::watch::Receiver<bool>,
) -> Result<()> {
	// Check for cancellation before compression
	if *operation_rx.borrow() {
		return Err(anyhow::Error::new(crate::session::cancellation::Cancelled));
	}

	// Run compression if max_session_tokens_threshold is exceeded
	if let Err(e) = crate::session::chat::conversation_compression::check_and_compress_conversation(
		chat_session,
		config,
		operation_rx.clone(),
		crate::session::chat::conversation_compression::CompressionTrigger::Automatic,
	)
	.await
	{
		if crate::session::cancellation::is_cancelled(&e) {
			return Err(e);
		}
		// Inside the ceiling margin a failed compression is serious but not
		// fatal: ensure_context_within_ceiling below trims oversized tool
		// results without a model call, and errors itself if that still
		// leaves the context over the ceiling. Returning here instead cost
		// whole turns whenever the compression model returned one
		// unparseable response.
		if crate::session::chat::conversation_compression::within_ceiling_margin(chat_session, config).await {
			crate::log_info!(
				"Forced compression inside the context ceiling margin failed: {}. Falling back to deterministic trimming.",
				e
			);
		} else {
			crate::log_debug!("Compression failed before API call: {}.", e);
		}
	}
	crate::session::chat::conversation_compression::ensure_context_within_ceiling(chat_session, config).await?;

	// Capability selection may wait for a plugin judgement before the first
	// provider request. Don't hold an interrupted turn open for that answer.
	if config.auto_capabilities {
		tokio::select! {
			biased;
			Ok(_) = operation_rx.wait_for(|cancelled| *cancelled) => {
				return Err(crate::session::cancellation::Cancelled.into());
			}
			_ = crate::mcp::runtime::capability::auto_activate_capabilities(chat_session, config) => {}
		}
	}

	// Ensure system message is cached before making API calls
	let mut system_message_cached = false;

	// Check if system message is already cached
	for msg in &chat_session.session.messages {
		if msg.role == "system" && msg.cached {
			system_message_cached = true;
			break;
		}
	}

	// If system message not already cached, add a cache checkpoint
	if !system_message_cached {
		if let Ok(cached) = chat_session.session.add_cache_checkpoint(true) {
			if cached && model_supports_caching(&chat_session.model) {
				log_info!("System message has been automatically marked for caching to save tokens.");
				// Save the session to ensure the cached status is persisted
				if let Err(e) = chat_session.save() {
					crate::log_debug!("session save failed: {}", e);
				}
			}
		}
	}

	Ok(())
}

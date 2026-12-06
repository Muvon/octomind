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

// Bounded recall over the PACT lossless archive (addressable recall).
//
// Compression replaces drained messages with an attributed summary whose
// folded units cite content-addressed block IDs (`b:<hex>`); the raw messages
// live on in a per-session JSONL archive (see conversation_compression::
// archive). This tool dereferences those IDs back into verbatim messages on
// demand, closing the elastic loop: compression narrows the context under
// pressure, recall re-expands exactly the evidence the model needs.
//
// Recalled content returns as a normal tool result — appended at the tail,
// never rewriting history — so the prompt cache stays intact, and the recalled
// text folds back into the next compression cycle automatically once it stops
// being referenced.

use crate::mcp::{McpFunction, McpToolCall, McpToolResult};
use crate::session::chat::conversation_compression::archive;
use anyhow::{anyhow, Result};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// Per-call bound: recall stays surgical. Larger needs are served by repeated
/// calls, keeping each response inside the tool-output token cap.
const MAX_BLOCKS_PER_CALL: usize = 2;

/// Tool name as it appears in registries and on tool-result `Message::name` —
/// compression's recall grace window matches on it.
pub const RECALL_TOOL_NAME: &str = "recall";

pub fn get_recall_function() -> McpFunction {
	McpFunction {
		name: RECALL_TOOL_NAME.to_string(),
		freeform: None,
		annotations: Some(rmcp::model::ToolAnnotations::new().read_only(true).open_world(false)),
		description: "Retrieve the verbatim archived messages behind compressed-context block IDs.

After conversation compression, the summary's <folded_state> units cite block IDs like block-civil-dove (refs attribute), and archived tool packets are listed with the same IDs. The raw messages are archived losslessly; this tool returns them exactly as they were.

Use when the summary elided something you now need — exact code, error text, tool output, or user wording. Do not guess elided content; recall it. Max 2 block IDs per call; call again for more."
			.to_string(),
		parameters: json!({
			"type": "object",
			"properties": {
				"ids": {
					"type": "array",
					"items": { "type": "string" },
					"minItems": 1,
					"maxItems": MAX_BLOCKS_PER_CALL,
					"description": "Block IDs to dereference (as cited in <folded_state> refs, e.g. \"block-civil-dove\")"
				}
			},
			"required": ["ids"],
			"additionalProperties": false
		}),
	}
}

pub async fn execute_recall(call: &McpToolCall) -> Result<McpToolResult> {
	let ids: Vec<String> = call
		.parameters
		.get("ids")
		.and_then(|v| v.as_array())
		.map(|arr| arr.iter().filter_map(|v| v.as_str()).map(str::to_string).collect())
		.unwrap_or_default();

	if ids.is_empty() {
		return Err(anyhow!("'ids' must be a non-empty array of block IDs"));
	}
	if ids.len() > MAX_BLOCKS_PER_CALL {
		return Err(anyhow!(
			"at most {} block IDs per call — call again for the rest",
			MAX_BLOCKS_PER_CALL
		));
	}

	let session_name = crate::session::context::current_session_id()
		.ok_or_else(|| anyhow!("no active session — recall is only available inside a session"))?;
	let registry = archive::read_session_block_registry(&session_name);
	if registry.is_empty() {
		return Err(anyhow!(
			"no compressed blocks archived for this session yet — recall becomes available after the first compression"
		));
	}

	// Resolve only handles belonging to this session; old summaries cite the canonical IDs directly.
	let mut by_index: BTreeMap<PathBuf, Vec<(&str, &str)>> = BTreeMap::new();
	for requested in &ids {
		let (id, entry) = if let Some(pair) = registry.get_key_value(requested) {
			pair
		} else {
			let mut matches = registry
				.iter()
				.filter(|(_, entry)| entry.handle.as_ref() == Some(requested));
			let pair = matches
				.next()
				.ok_or_else(|| anyhow!("unknown block ID: {requested} — use the refs cited in <folded_state>"))?;
			anyhow::ensure!(matches.next().is_none(), "ambiguous archive handle: {requested}");
			pair
		};
		by_index
			.entry(entry.index_path.clone())
			.or_default()
			.push((requested, id));
	}
	let mut output = String::new();
	for (index_path, blocks) in by_index {
		let canonical = blocks.iter().map(|(_, id)| (*id).to_owned()).collect::<Vec<_>>();
		let messages = archive::read_blocks(&index_path, &canonical)?;
		let cited = blocks
			.iter()
			.map(|(requested, _)| *requested)
			.collect::<Vec<_>>()
			.join(" ");
		output.push_str(&format!("<recall ids=\"{cited}\">\n"));
		for message in &messages {
			output.push_str(&format!("[{}] {}\n", message.role, message.content.trim()));
		}
		output.push_str("</recall>\n");
	}

	Ok(McpToolResult::success(
		call.tool_name.clone(),
		call.tool_id.clone(),
		output,
	))
}

#[cfg(test)]
#[path = "recall_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "recall_tests.rs"]
mod recall_tests;

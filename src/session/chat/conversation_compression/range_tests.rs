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

use super::is_conversation_summary;
use crate::session::Message;

fn assistant(content: &str) -> Message {
	Message {
		role: "assistant".to_string(),
		content: content.to_string(),
		..Default::default()
	}
}

#[test]
fn is_conversation_summary_matches_structural_forms_and_rejects_quoted_markers() {
	// Named summaries always match regardless of body text.
	let mut named = assistant("custom summary body");
	named.name = Some(super::super::apply::COMPRESSION_MESSAGE_NAME.to_string());
	assert!(is_conversation_summary(&named));

	// Unnamed direct summaries (leading whitespace, attributes, bare, self-closing).
	assert!(is_conversation_summary(&assistant(
		"<conversation_summary id=\"c1\">\nbody\n</conversation_summary>"
	)));
	assert!(is_conversation_summary(&assistant(
		"  \n<conversation_summary>\nfacts\n</conversation_summary>"
	)));
	assert!(is_conversation_summary(&assistant("<conversation_summary/>")));

	// Unnamed multi-turn summary prefixed with EARLIER_REQUESTS_HEADER.
	let prefixed = assistant(&format!(
		"{}1. first ask\n2. second ask\n\n<conversation_summary id=\"c2\">\nbody\n</conversation_summary>",
		super::super::apply::EARLIER_REQUESTS_HEADER
	));
	assert!(is_conversation_summary(&prefixed));

	// Ordinary assistant replies quoting the tag in prose, fenced code, or
	// blockquotes must not be classified as summaries.
	assert!(!is_conversation_summary(&assistant(
		"Summaries are wrapped in `<conversation_summary id=\"c1\">`."
	)));
	assert!(!is_conversation_summary(&assistant(
		"Example:\n```xml\n<conversation_summary id=\"c1\">\n</conversation_summary>\n```"
	)));
	assert!(!is_conversation_summary(&assistant(
		"> <conversation_summary id=\"c1\">\n> quoted\n> </conversation_summary>"
	)));
	// Tag-name prefix without XML tag boundary and heading without summary body.
	assert!(!is_conversation_summary(&assistant("<conversation_summary_extra>nope")));
	assert!(!is_conversation_summary(&assistant(&format!(
		"{}1. just a list, no summary body",
		super::super::apply::EARLIER_REQUESTS_HEADER
	))));

	// Non-assistant roles never match even with a direct tag.
	let user = Message {
		role: "user".to_string(),
		content: "<conversation_summary id=\"c1\">body</conversation_summary>".to_string(),
		..Default::default()
	};
	assert!(!is_conversation_summary(&user));
}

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
use crate::config::Config;
use crate::session::cancellation::SessionCancellation;
use crate::session::chat::tui::completion::Completion;
use crate::session::chat::tui::composer::Composer;
use crate::session::chat::tui::screen::Question;
use std::sync::Arc;

fn screen() -> Screen {
	let config: Config = toml::from_str(include_str!("../../../../config-templates/default.toml"))
		.expect("parse default config template");
	let (submit, _submissions) = tokio::sync::mpsc::unbounded_channel();
	Screen::new(
		Composer::default(),
		Completion::new(Arc::new(config), "assistant", Vec::new()),
		SessionCancellation::new().handle(),
		submit,
		Arc::new(tokio::sync::Notify::new()),
		"session",
		"assistant",
	)
}

#[test]
fn a_paste_goes_into_the_box_wrapped_and_a_question_takes_it_as_it_is() {
	let mut screen = screen();
	insert_paste(&mut screen, "a\nb\nc");
	assert_eq!(screen.composer.buffer(), "<pasted_content>\na\nb\nc\n</pasted_content>");

	// Inside a question the text is taken as it is, with no tags.
	let (reply, _answers) = std::sync::mpsc::channel();
	screen.question = Some(Question {
		label: "Paste it".to_string(),
		reply,
		draft: String::new(),
		draft_attachments: Vec::new(),
	});
	screen.composer.set("");
	insert_paste(&mut screen, "a\nb\nc");
	assert_eq!(screen.composer.buffer(), "a\nb\nc");
}

#[test]
fn a_paste_during_a_search_leaves_it_with_the_match_in_the_box() {
	let mut screen = screen();
	screen.composer.push_history("deploy");
	screen.composer.set("dep");
	screen.composer.start_search();
	screen.composer.search_type('d');
	insert_paste(&mut screen, "loy");
	assert!(screen.composer.search().is_none());
	assert_eq!(screen.composer.buffer(), "deployloy");
}

#[test]
fn long_pastes_are_wrapped_and_short_ones_are_not() {
	assert_eq!(wrap_paste("a\nb\nc"), "<pasted_content>\na\nb\nc\n</pasted_content>");
	assert_eq!(wrap_paste("a\r\nb"), "a\nb");
}

#[test]
fn sizes_read_in_kilobytes_or_megabytes() {
	assert_eq!(format_size(512 * 1024), "512 KB");
	assert_eq!(format_size(1536 * 1024), "1.5 MB");
	assert_eq!(format_size(0), "0 KB");
}

fn image_attachment(dims: Option<(u32, u32)>, size: Option<u64>) -> crate::session::image::ImageAttachment {
	crate::session::image::ImageAttachment {
		data: crate::session::image::ImageData::Base64("x".to_string()),
		media_type: "image/png".to_string(),
		source_type: crate::session::image::SourceType::Clipboard,
		dimensions: dims,
		size_bytes: size,
	}
}

#[test]
fn attachment_labels_show_dimensions_and_size() {
	assert_eq!(
		format_image_label(&image_attachment(Some((4, 4)), Some(512 * 1024))),
		"📎 Image attached (4×4, 512 KB) — keep typing"
	);
	assert_eq!(
		format_image_label(&image_attachment(None, None)),
		"📎 Image attached (?×?) — keep typing"
	);

	let file_video = crate::session::video::VideoAttachment {
		data: crate::session::video::VideoData::Base64("x".to_string()),
		media_type: "video/mp4".to_string(),
		source_type: crate::session::video::SourceType::File(std::path::PathBuf::from("/tmp/clip.mp4")),
		dimensions: Some((1920, 1080)),
		size_bytes: Some(1536 * 1024),
		duration_secs: None,
	};
	assert_eq!(
		format_video_label(&file_video),
		"🎬 Video attached clip.mp4 (1920×1080, 1.5 MB) — keep typing"
	);

	// No dimensions → media type fallback; URL source has no filename
	let url_video = crate::session::video::VideoAttachment {
		data: crate::session::video::VideoData::Url("https://x/clip.mp4".to_string()),
		media_type: "video/webm".to_string(),
		source_type: crate::session::video::SourceType::Url,
		dimensions: None,
		size_bytes: None,
		duration_secs: None,
	};
	assert_eq!(
		format_video_label(&url_video),
		"🎬 Video attached (video/webm) — keep typing"
	);
}

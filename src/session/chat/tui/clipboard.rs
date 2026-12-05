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

//! Ctrl+V and pastes: an image or video on the clipboard is attached to the
//! next message; otherwise pasted text goes into the input box.

use super::screen::{self, Screen};
use super::PendingClipboardItem;
use crate::session::image::ImageProcessor;
use crate::session::video::VideoProcessor;
use crate::utils::terminal_output::Stream;

/// Pastes with this many lines or more are wrapped as quoted material.
const PASTE_WRAP_LINES: usize = 3;

/// Attach a clipboard image or video if there is one; else insert `paste`
/// (a terminal paste). Ctrl+V with no media on the clipboard does nothing:
/// text pastes come from the terminal.
pub(super) fn attach_or_paste(paste: Option<String>) {
	// Terminals read only the clipboard's text into a paste; image bytes never
	// reach the PTY, so the OS clipboard is probed out-of-band first.
	if let Some(item) = try_capture_clipboard() {
		let label = match &item {
			PendingClipboardItem::Image(att) => format_image_label(att),
			PendingClipboardItem::Video(att) => format_video_label(att),
		};
		let preview = match &item {
			PendingClipboardItem::Image(att) => ImageProcessor::render_inline_escape(att),
			PendingClipboardItem::Video(_) => None,
		};
		screen::with_screen(|screen| {
			screen.composer.attachments.push(item);
			screen.print_line(&format!("\x1b[36m{label}\x1b[0m"));
			if let Some((escape, rows)) = preview {
				// The image fills `rows` rows from the cursor; the line breaks step past it.
				let text = format!("{}{}", escape.trim_end_matches('\n'), "\n".repeat(rows as usize));
				screen.write(Stream::Stdout, &text);
			}
		});
		return;
	}
	if let Some(text) = paste {
		screen::with_screen(|screen| insert_paste(screen, &text));
	}
}

/// Multi-line pastes (3+ lines) are wrapped in `<pasted_content>` so the AI
/// receives them as quoted context and skill auto-activation ignores them.
/// The tag matches Claude Code's wire format, which models already treat as
/// user-pasted material. Only the pasted chunk is wrapped; typed newlines stay.
pub(super) fn wrap_paste(text: &str) -> String {
	let text = text.replace("\r\n", "\n").replace('\r', "\n");
	if text.lines().count() >= PASTE_WRAP_LINES {
		format!("<pasted_content>\n{}\n</pasted_content>", text)
	} else {
		text
	}
}

fn insert_paste(screen: &mut Screen, text: &str) {
	if screen.composer.search().is_some() {
		screen.composer.accept_search();
	}
	if screen.question.is_some() {
		screen.composer.insert(text);
	} else {
		screen.composer.insert(&wrap_paste(text));
		screen.refresh_menu();
	}
	screen.notify_changed();
	screen.redraw();
}

/// Probe the clipboard synchronously. A video file reference takes priority
/// over the image representation, because macOS Finder exposes BOTH a file
/// URL (NSURL pasteboard / `«class furl»`) AND a thumbnail icon when a video
/// file is copied — without this ordering we would attach the thumbnail and
/// silently drop the actual video. Falls back to the clipboard image otherwise.
fn try_capture_clipboard() -> Option<PendingClipboardItem> {
	if let Some(video) = try_capture_clipboard_video() {
		return Some(PendingClipboardItem::Video(video));
	}
	if let Ok(Some(image)) = ImageProcessor::load_from_clipboard() {
		return Some(PendingClipboardItem::Image(image));
	}
	None
}

/// Resolve a clipboard reference to a supported video file.
///
/// On macOS, Finder copies put the absolute file path on the NSURL pasteboard
/// (`«class furl»`) while the text pasteboard holds only the bare filename.
/// We query NSURL via `osascript` first, then fall back to a text-path probe
/// for users who manually copied an absolute path or `file://` URL.
fn try_capture_clipboard_video() -> Option<crate::session::video::VideoAttachment> {
	#[cfg(target_os = "macos")]
	if let Some(att) = try_capture_clipboard_video_furl_macos() {
		return Some(att);
	}
	try_capture_clipboard_video_text()
}

/// macOS-only: ask AppleScript for the POSIX path of a file URL on the
/// clipboard. Returns `None` if no `furl` is present or it isn't a supported
/// video file.
#[cfg(target_os = "macos")]
fn try_capture_clipboard_video_furl_macos() -> Option<crate::session::video::VideoAttachment> {
	let output = std::process::Command::new("osascript")
		.args([
			"-e",
			"try",
			"-e",
			"POSIX path of (the clipboard as «class furl»)",
			"-e",
			"end try",
		])
		.output()
		.ok()?;
	if !output.status.success() {
		return None;
	}
	let path_str = String::from_utf8(output.stdout).ok()?;
	let trimmed = path_str.trim();
	if trimmed.is_empty() {
		return None;
	}
	let path = std::path::PathBuf::from(trimmed);
	if !path.is_file() || !VideoProcessor::is_supported_video(&path) {
		return None;
	}
	VideoProcessor::load_from_path(&path).ok()
}

/// Inspect the text clipboard for a single path/file URL pointing to a
/// supported video file. Used as a fallback for users who copied a typed
/// path (e.g. from a terminal) and on platforms without a file-URL pasteboard.
fn try_capture_clipboard_video_text() -> Option<crate::session::video::VideoAttachment> {
	let mut clipboard = arboard::Clipboard::new().ok()?;
	let text = clipboard.get_text().ok()?;
	let trimmed = text.trim();
	if trimmed.is_empty() || trimmed.contains('\n') {
		return None;
	}

	let path_str = trimmed.strip_prefix("file://").unwrap_or(trimmed);
	let expanded = if let Some(rest) = path_str.strip_prefix("~/") {
		dirs::home_dir().map(|h| h.join(rest))
	} else {
		Some(std::path::PathBuf::from(path_str))
	}?;

	if !expanded.is_file() || !VideoProcessor::is_supported_video(&expanded) {
		return None;
	}

	VideoProcessor::load_from_path(&expanded).ok()
}

pub(super) fn format_image_label(att: &crate::session::image::ImageAttachment) -> String {
	let dims = att
		.dimensions
		.map(|(w, h)| format!("{}×{}", w, h))
		.unwrap_or_else(|| "?×?".to_string());
	let size = att.size_bytes.map(format_size).unwrap_or_default();
	let suffix = if size.is_empty() {
		String::new()
	} else {
		format!(", {}", size)
	};
	format!("📎 Image attached ({}{}) — keep typing", dims, suffix)
}

pub(super) fn format_video_label(att: &crate::session::video::VideoAttachment) -> String {
	let dims = att
		.dimensions
		.map(|(w, h)| format!("{}×{}", w, h))
		.unwrap_or_else(|| att.media_type.clone());
	let size = att.size_bytes.map(format_size).unwrap_or_default();
	let suffix = if size.is_empty() {
		String::new()
	} else {
		format!(", {}", size)
	};
	let name = match &att.source_type {
		crate::session::video::SourceType::File(p) => p
			.file_name()
			.and_then(|n| n.to_str())
			.map(|s| format!(" {}", s))
			.unwrap_or_default(),
		_ => String::new(),
	};
	format!("🎬 Video attached{} ({}{}) — keep typing", name, dims, suffix)
}

pub(super) fn format_size(bytes: u64) -> String {
	let kb = bytes as f64 / 1024.0;
	if kb >= 1024.0 {
		format!("{:.1} MB", kb / 1024.0)
	} else {
		format!("{:.0} KB", kb)
	}
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
mod tests;

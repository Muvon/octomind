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

//! The interactive terminal interface.
//!
//! The user keeps an input box at the bottom of the terminal for the whole
//! session, and can type while the agent works: a message sent then joins the
//! running turn at its next step. Everything octomind prints goes into the
//! terminal's own scrollback, so scrolling, selecting and copying behave as in
//! any shell.
//!
//! How: the live area (activity row, queued messages, input box, completion
//! menu) is a handful of rows redrawn below the last line of output. To print,
//! the area is erased, the text is written where it stood, and the area is
//! drawn again under it. Nothing uses the alternate screen or scroll regions,
//! and nothing asks the terminal where its cursor is.

mod clipboard;
mod completion;
mod composer;
mod keys;
mod render;
mod screen;
mod session;
mod terminal;

#[cfg(test)]
pub(crate) use screen::TestLiveArea;
pub use screen::{
	ask_line, has_typed_messages, is_active, set_activity, set_usage, take_typed_messages, typed_wake,
	with_live_area_hidden, write_output,
};
pub use session::{echo_user_input, start, InputResult, NextInput, ReplyInput, Tui};

/// A blob captured from the clipboard with Ctrl+V while the user keeps typing.
/// Sent with the message it was attached to.
#[derive(Debug, Clone)]
pub enum PendingClipboardItem {
	Image(crate::session::image::ImageAttachment),
	Video(crate::session::video::VideoAttachment),
}

/// Single-line shell input at column zero; Markdown images remain chat.
pub(crate) fn shell_input(line: &str) -> Option<&str> {
	line.strip_prefix('!')
		.filter(|rest| !rest.starts_with('[') && !rest.contains(['\n', '\r']))
}

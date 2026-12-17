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

//! Every line octomind prints to the terminal passes through here.
//!
//! The print macros in `src/lib.rs` call [`print_out`] and [`print_err`]. In
//! an interactive session the text goes into the scrollback above the live
//! input area at the bottom of the terminal; otherwise it is printed with the
//! activity spinner suspended. Core code reaches the input area only through
//! the functions below, so builds without the `tui` feature need no `cfg` at
//! their call sites.

use std::io::{self, Write};

use crate::session::image::ImageAttachment;
use crate::session::video::VideoAttachment;

/// Which standard stream a piece of output belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
	Stdout,
	Stderr,
}

/// A message the user typed while the agent was working, delivered into the
/// running turn at its next step.
#[derive(Debug)]
pub struct TypedMessage {
	pub text: String,
	pub images: Vec<ImageAttachment>,
	pub videos: Vec<VideoAttachment>,
}

/// Print to stdout.
pub fn print_out(text: &str) {
	if divert_hosted(text) {
		return;
	}
	if !live_area_write(Stream::Stdout, text) {
		with_spinner_suspended(|| std::print!("{}", text));
	}
}

/// Print to stderr.
pub fn print_err(text: &str) {
	if divert_hosted(text) {
		return;
	}
	if !live_area_write(Stream::Stderr, text) {
		with_spinner_suspended(|| {
			// A lost diagnostic must not abort the process when stderr is unavailable.
			let _ = io::stderr().lock().write_all(text.as_bytes());
		});
	}
}

/// What an agent hosted in this process prints goes to its log file: the terminal
/// and stdout are its host's. Returns whether `text` was such output.
fn divert_hosted(text: &str) -> bool {
	if !crate::acp::hosted::is_hosted() {
		return false;
	}
	if let Some(log) = crate::logging::tracing_setup::hosted_log() {
		tracing::dispatcher::with_default(log, || tracing::info!("{}", text.trim_end()));
	}
	true
}

/// Run `f`, which writes to the terminal on its own (an image preview, for
/// example), with the spinner and the live input area out of its way.
///
/// Must not be nested, and `f` must not print through the macros: both the
/// spinner and the input area are locked while it runs.
pub fn with_suspended_spinner<F, R>(f: F) -> R
where
	F: FnOnce() -> R,
{
	// Spinner first, then the input area: the activity row is updated while the
	// spinner lock is held and takes the input area's lock, so the reverse order
	// here could deadlock.
	with_spinner_suspended(|| live_area_hidden(f))
}

fn with_spinner_suspended<F, R>(f: F) -> R
where
	F: FnOnce() -> R,
{
	match crate::session::chat::animation_manager::GLOBAL_ANIMATION_MANAGER.get() {
		Some(manager) => manager.with_suspended_spinner(f),
		None => f(),
	}
}

/// Ask the user one line and return the answer. In an interactive session the
/// question is shown in the input area; otherwise it goes to stderr and the
/// answer is read from stdin. An interrupted question answers empty.
pub fn read_answer(question: &str) -> std::io::Result<String> {
	if let Some(answer) = live_area_ask(question) {
		return Ok(answer.unwrap_or_default());
	}
	print_err(question);
	let mut answer = String::new();
	std::io::stdin().read_line(&mut answer)?;
	Ok(answer)
}

#[cfg(feature = "tui")]
mod live_area {
	use super::{Stream, TypedMessage};
	use crate::session::chat::tui;

	pub(super) fn write(stream: Stream, text: &str) -> bool {
		tui::write_output(stream, text)
	}

	pub(super) fn hidden<R>(f: impl FnOnce() -> R) -> R {
		tui::with_live_area_hidden(f)
	}

	pub(super) fn ask(question: &str) -> Option<Option<String>> {
		tui::ask_line(question)
	}

	pub fn shows_activity() -> bool {
		tui::is_active()
	}

	pub fn set_activity(message: Option<String>) {
		tui::set_activity(message)
	}

	pub fn set_usage(info: &crate::session::SessionInfo, config: &crate::config::Config) {
		tui::set_usage(info, config)
	}

	pub fn take_typed_messages() -> Vec<TypedMessage> {
		tui::take_typed_messages()
	}

	pub fn has_typed_messages() -> bool {
		tui::has_typed_messages()
	}

	pub fn typed_wake() -> impl std::future::Future<Output = ()> + Send {
		tui::typed_wake()
	}
}

/// Builds without the terminal UI have no input area: output goes straight
/// to the streams and nothing is typed while the agent works.
#[cfg(not(feature = "tui"))]
mod live_area {
	use super::{Stream, TypedMessage};

	pub(super) fn write(_stream: Stream, _text: &str) -> bool {
		false
	}

	pub(super) fn hidden<R>(f: impl FnOnce() -> R) -> R {
		f()
	}

	pub(super) fn ask(_question: &str) -> Option<Option<String>> {
		None
	}

	pub fn shows_activity() -> bool {
		false
	}

	pub fn set_activity(_message: Option<String>) {}

	pub fn set_usage(_info: &crate::session::SessionInfo, _config: &crate::config::Config) {}

	pub fn take_typed_messages() -> Vec<TypedMessage> {
		Vec::new()
	}

	pub fn has_typed_messages() -> bool {
		false
	}

	pub fn typed_wake() -> impl std::future::Future<Output = ()> + Send {
		std::future::pending()
	}
}

/// Show (`Some`) or clear (`None`) the activity row of the input area.
pub use live_area::set_activity;
/// Publish what the session spent for the input area's spend list (Ctrl+S).
pub use live_area::set_usage;
/// Whether the activity row of the interactive input area replaces the spinner.
pub use live_area::shows_activity;
/// Messages typed while the agent works that can join the running turn now.
pub use live_area::take_typed_messages;
use live_area::{ask as live_area_ask, hidden as live_area_hidden, write as live_area_write};
/// Whether one is queued, and the wake-up when one arrives: a held `wait` call
/// ends on a message from the user.
pub use live_area::{has_typed_messages, typed_wake};

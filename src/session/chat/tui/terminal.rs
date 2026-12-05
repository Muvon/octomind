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

//! Terminal input mode for the live area: every key reaches octomind as an
//! event (Ctrl+C included), while output keeps the terminal's normal newline
//! handling so all existing printing stays unchanged.

use crossterm::event::{
	DisableBracketedPaste, EnableBracketedPaste, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
	PushKeyboardEnhancementFlags,
};
use crossterm::{execute, terminal};
use std::io::Write;
use std::sync::Once;

/// Switch the terminal to key-by-key input with bracketed paste.
pub(super) fn enter() -> std::io::Result<()> {
	terminal::enable_raw_mode()?;
	keep_output_processing()?;
	execute!(std::io::stdout(), EnableBracketedPaste)?;
	// Terminals with the kitty keyboard protocol then report Ctrl+Enter and
	// Shift+Enter apart from Enter. Others ignore the request, and the legacy
	// Windows console rejects it; Enter keeps working in both.
	let _ = execute!(
		std::io::stdout(),
		PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
	);
	Ok(())
}

/// Restore the terminal as `enter` found it.
pub(super) fn leave() {
	let _ = execute!(std::io::stdout(), PopKeyboardEnhancementFlags);
	let _ = execute!(std::io::stdout(), DisableBracketedPaste);
	let _ = terminal::disable_raw_mode();
}

/// Restore the terminal before a panic message prints, so the message and the
/// shell afterwards are readable.
pub(super) fn restore_on_panic() {
	static INSTALL: Once = Once::new();
	INSTALL.call_once(|| {
		let previous = std::panic::take_hook();
		std::panic::set_hook(Box::new(move |info| {
			leave();
			let _ = std::io::stdout().write_all(b"\r\n");
			previous(info);
		}));
	});
}

/// Raw mode also turns off output processing on Unix, where `\n` would then
/// stop returning to column zero. Every print in the crate relies on it, so
/// it is switched back on: only input becomes key-by-key.
#[cfg(unix)]
fn keep_output_processing() -> std::io::Result<()> {
	// SAFETY: termios is a plain C struct filled by tcgetattr before use.
	let mut termios: libc::termios = unsafe { std::mem::zeroed() };
	if unsafe { libc::tcgetattr(libc::STDIN_FILENO, &mut termios) } != 0 {
		return Err(std::io::Error::last_os_error());
	}
	termios.c_oflag |= libc::OPOST | libc::ONLCR;
	if unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &termios) } != 0 {
		return Err(std::io::Error::last_os_error());
	}
	Ok(())
}

/// Windows raw mode changes only the console's input mode.
#[cfg(not(unix))]
fn keep_output_processing() -> std::io::Result<()> {
	Ok(())
}

/// Ctrl+Z: hand the terminal back to the shell and stop the process; on
/// `fg`, take the terminal again.
#[cfg(unix)]
pub(super) fn suspend_process() {
	leave();
	// SAFETY: raising a signal on our own process.
	unsafe {
		libc::raise(libc::SIGTSTP);
	}
	let _ = enter();
}

/// Windows consoles have no job control.
#[cfg(not(unix))]
pub(super) fn suspend_process() {}

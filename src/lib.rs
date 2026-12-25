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

#![recursion_limit = "1024"]

// ============================================================================
// TERMINAL-AWARE PRINT MACROS
// ============================================================================
// These macros shadow std::println!, std::print!, std::eprintln!, std::eprint!
// at the crate root level. All output goes through `utils::terminal_output`,
// which keeps it clear of the activity spinner and, in an interactive session,
// of the live input area at the bottom of the terminal.
//
// IMPORTANT: These must be defined BEFORE any module declarations to ensure
// they shadow std macros in textual scope throughout the entire crate.
//
// NOTE: `format!` runs in the caller's context, so `?` in arguments works.

/// Terminal-aware println!
#[macro_export]
macro_rules! println {
	() => {
		$crate::utils::terminal_output::print_out("\n")
	};
	($($arg:tt)*) => {{
		let mut s = ::std::format!($($arg)*);
		s.push('\n');
		$crate::utils::terminal_output::print_out(&s)
	}};
}

/// Terminal-aware print!
#[macro_export]
macro_rules! print {
	($($arg:tt)*) => {{
		let s = ::std::format!($($arg)*);
		$crate::utils::terminal_output::print_out(&s)
	}};
}

/// Terminal-aware eprintln!
#[macro_export]
macro_rules! eprintln {
	() => {
		$crate::utils::terminal_output::print_err("\n")
	};
	($($arg:tt)*) => {{
		let mut s = ::std::format!($($arg)*);
		s.push('\n');
		$crate::utils::terminal_output::print_err(&s)
	}};
}

/// Terminal-aware eprint!
#[macro_export]
macro_rules! eprint {
	($($arg:tt)*) => {{
		let s = ::std::format!($($arg)*);
		$crate::utils::terminal_output::print_err(&s)
	}};
}

// ============================================================================
// MODULE DECLARATIONS
// ============================================================================

// Main lib.rs file that exports our modules
pub mod account;
pub mod acp;
pub mod agent;
pub mod branding;
pub mod config;
pub mod directories;
pub mod embeddings;
#[cfg(feature = "server")]
pub mod engine;
mod local_inference;
pub mod logging;
pub mod mcp;
pub mod plugins;
#[cfg_attr(unix, path = "process_tree/unix.rs")]
#[cfg_attr(windows, path = "process_tree/windows.rs")]
pub(crate) mod process_tree;
#[cfg(test)]
#[path = "process_tree/process_tree_tests.rs"]
mod process_tree_tests;
pub mod proctitle;
// Session event frames: JSONL output, WebSocket server and ACP forwarding all speak them.
pub mod protocol;
pub mod providers;
pub mod sandbox;
pub mod session;
pub mod state;
pub mod telemetry;
pub mod utils;
#[cfg(feature = "server")]
pub mod websocket;
pub mod workflow;

// Re-export commonly used items for convenience
pub use config::Config;

// Re-export logging types
pub use logging::AcpErrorSink;

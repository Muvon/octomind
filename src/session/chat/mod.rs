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

// Chat session module
mod animation;
pub mod animation_manager;
pub mod assistant_output;
mod command_executor;
mod commands;
pub(crate) mod conversation_compression;
mod cost_tracker;
#[cfg(feature = "tui")]
mod edit_mode;
#[cfg(feature = "tui")]
pub mod elicitation;
pub(crate) mod file_context;
pub mod formatting;
#[cfg(feature = "tui")]
mod input;
pub mod markdown;
mod message_handler;
#[cfg(feature = "tui")]
mod prompt;
#[cfg(feature = "tui")]
mod reedline_adapter;
pub(crate) mod response;
pub mod session;
mod status_prefix;
#[cfg(feature = "tui")]
mod syntax;
#[cfg(test)]
pub(crate) mod test_support;
mod thinking_display;
mod tool_display;
mod tool_error_tracker;
mod tool_processor;
// Re-export main structures and functions
pub use animation::format_elapsed_time;
pub use animation_manager::{get_animation_manager, AnimationManager};
pub use assistant_output::print_assistant_response;
pub use command_executor::{command_exists, execute_command_layer, get_command_help, list_available_commands};
pub(crate) use commands::{context_filters, plugin_command_names};
pub use commands::{
	Reach, BUILTIN_COMMANDS, CLEAR_COMMAND, COMMANDS, COPY_COMMAND, DONE_COMMAND, EXIT_COMMAND, HELP_COMMAND,
	QUIT_COMMAND, RUN_COMMAND,
};
pub use conversation_compression::detached::run_detached_fold;
pub use cost_tracker::CostTracker;
#[cfg(feature = "tui")]
pub use edit_mode::EmacsWithShortcutHelp;
pub use formatting::format_duration;
#[cfg(feature = "tui")]
pub use input::{read_user_input, InputResult};
#[cfg(feature = "tui")]
pub use markdown::MarkdownRenderer;
pub use markdown::{is_markdown_content, MarkdownTheme};
pub use message_handler::MessageHandler;
#[cfg(feature = "tui")]
pub use prompt::ChatPrompt;
pub use response::process_response;
#[cfg(feature = "tui")]
pub use session::run_interactive_session;
pub use session::{format_number, run_interactive_session_with_input, ChatSession};
pub use thinking_display::display_thinking;
pub use tool_display::{
	block_blank, block_close_err, block_close_ok, block_line, block_open, block_row, block_row_text, block_section,
	block_section_with, display_individual_tool_header_with_context, display_individual_tool_header_with_params,
	display_tool_output_smart, display_tool_parameters_full, key_width,
};
pub use tool_processor::ToolProcessor;

// Model constants
pub const CLAUDE_MODEL: &str = "openrouter:anthropic/claude-sonnet-4";
pub const DEFAULT_MODEL: &str = CLAUDE_MODEL;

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

// Markdown rendering module

use regex::Regex;
use std::str::FromStr;
use std::sync::LazyLock;

#[cfg(feature = "tui")]
#[path = "markdown_render.rs"]
mod render;
#[cfg(feature = "tui")]
pub use render::MarkdownRenderer;

// Require a URL scheme, an explicit path prefix, or a filename extension so
// ordinary prose such as "and/or" doesn't acquire code styling.
static REFERENCE_REGEX: LazyLock<Regex> = LazyLock::new(|| {
	Regex::new(
		r#"(?x)
		(?:^|[\s(\[<"'=])
		(?P<reference>
			(?i:https?://|file://|ftp://|www\.)[^\s<>"'`]+
			| (?:[A-Za-z]:[\\/]|\\\\|~[\\/]|\.\.?[\\/]|/)[\p{L}\p{N}_.@~+%/\\:-]+
			| (?:[\p{L}\p{N}_@.-]+[\\/])*[\p{L}\p{N}_@-][\p{L}\p{N}_@.-]*
			  \.[A-Za-z][A-Za-z0-9]*(?::[0-9]+(?::[0-9]+)?)?
			| \.[A-Za-z_][\p{L}\p{N}_.-]*(?::[0-9]+(?::[0-9]+)?)?
		)"#,
	)
	.expect("valid URL and file reference regex")
});

#[derive(Debug, Clone, PartialEq, Default)]
pub enum MarkdownTheme {
	#[default]
	Default,
	Dark,
	Light,
	Ocean,
	Solarized,
	Monokai,
}

impl FromStr for MarkdownTheme {
	type Err = String;

	fn from_str(s: &str) -> Result<Self, Self::Err> {
		match s.to_lowercase().as_str() {
			"default" => Ok(MarkdownTheme::Default),
			"dark" => Ok(MarkdownTheme::Dark),
			"light" => Ok(MarkdownTheme::Light),
			"ocean" => Ok(MarkdownTheme::Ocean),
			"solarized" => Ok(MarkdownTheme::Solarized),
			"monokai" => Ok(MarkdownTheme::Monokai),
			_ => Err(format!("Invalid theme: {}", s)),
		}
	}
}

impl MarkdownTheme {
	pub fn as_str(&self) -> &'static str {
		match self {
			MarkdownTheme::Default => "default",
			MarkdownTheme::Dark => "dark",
			MarkdownTheme::Light => "light",
			MarkdownTheme::Ocean => "ocean",
			MarkdownTheme::Solarized => "solarized",
			MarkdownTheme::Monokai => "monokai",
		}
	}

	pub fn all_themes() -> Vec<&'static str> {
		vec!["default", "dark", "light", "ocean", "solarized", "monokai"]
	}

	/// Get the corresponding syntax highlighting theme name for this markdown theme
	#[cfg(feature = "tui")]
	pub fn get_syntax_theme_name(&self) -> &'static str {
		match self {
			MarkdownTheme::Default => "base16-ocean.dark",
			MarkdownTheme::Dark => "base16-eighties.dark",
			MarkdownTheme::Light => "InspiredGitHub",
			MarkdownTheme::Ocean => "base16-ocean.dark",
			MarkdownTheme::Solarized => "Solarized (dark)",
			MarkdownTheme::Monokai => "base16-mocha.dark", // Closest match since Monokai Extended isn't available
		}
	}
}

/// Markdown rendered for the terminal with the named theme, or `None` when the caller should
/// print the text as it is: rendering failed, or this build has no terminal UI.
#[cfg(feature = "tui")]
pub fn render_markdown(markdown: &str, theme: &str) -> Option<String> {
	match MarkdownRenderer::with_theme(theme.parse().unwrap_or_default()).render_with_syntax_highlighting(markdown) {
		Ok(rendered) => Some(rendered),
		Err(e) => {
			crate::log_debug!("Markdown rendering failed: {}", e);
			None
		}
	}
}

/// Builds without the `tui` feature have no markdown renderer.
#[cfg(not(feature = "tui"))]
pub fn render_markdown(_markdown: &str, _theme: &str) -> Option<String> {
	None
}

// Helper function to check if content looks like markdown
pub fn is_markdown_content(content: &str) -> bool {
	// Simple heuristics to detect markdown content.
	// Check line-anchored markers (lists, headings, quotes) so we don't
	// require a leading newline before them, and detect inline code (`...`)
	// independently of fenced blocks.
	if content.contains("```")
		|| content.contains("**")
		|| content.contains("__")
		|| content.contains("](")
		|| REFERENCE_REGEX.is_match(content)
	{
		return true;
	}

	// Inline code: at least one matched pair of backticks on the same line.
	if content.contains('`') {
		for line in content.lines() {
			if line.matches('`').count() >= 2 {
				return true;
			}
		}
	}

	for raw in content.lines() {
		let line = raw.trim_start();
		if line.starts_with("# ")
			|| line.starts_with("## ")
			|| line.starts_with("### ")
			|| line.starts_with("#### ")
			|| line.starts_with("##### ")
			|| line.starts_with("###### ")
			|| line.starts_with("- ")
			|| line.starts_with("* ")
			|| line.starts_with("+ ")
			|| line.starts_with("> ")
			|| line.starts_with("| ")
		{
			return true;
		}
		// Ordered list: digits followed by ". "
		let bytes = line.as_bytes();
		let digits = bytes.iter().take_while(|b| b.is_ascii_digit()).count();
		if digits > 0 && bytes.get(digits) == Some(&b'.') && bytes.get(digits + 1) == Some(&b' ') {
			return true;
		}
	}

	false
}

#[cfg(test)]
#[path = "markdown_inline_tests.rs"]
mod inline_tests;

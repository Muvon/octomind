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

// Terminal markdown renderer: termimad layout plus syntect code highlighting. Built only with
// the `tui` feature.

use super::{MarkdownTheme, REFERENCE_REGEX};
use crate::session::chat::syntax::SyntaxHighlighter;
use anyhow::Result;
use regex::Regex;
use std::fmt::Write;
use std::sync::LazyLock;
use termimad::minimad::{Composite, Line, Text};
use termimad::MadSkin;

#[path = "markdown_links.rs"]
mod links;
#[path = "markdown_tables.rs"]
mod tables;

// CommonMark tab stops, and how much deeper than its opening fence a closing fence may sit.
const TAB_STOP: usize = 4;
const CLOSING_FENCE_EXTRA_INDENT: usize = 3;

// Opening line of a fenced code block: list markers, the fence, then the language as the first word.
// The line may hold no other backticks, so inline code does not open a block.
static OPENING_FENCE_REGEX: LazyLock<Regex> = LazyLock::new(|| {
	Regex::new(r"^((?:[ \t]*(?:[-*+]|[0-9]{1,9}[.)])[ \t]+)*)[ \t]*(`{3,})[ \t]*([^\s`]*)[^`]*$")
		.expect("valid opening-fence regex")
});

static TAG_REGEX: LazyLock<Regex> = LazyLock::new(|| {
	Regex::new(r#"(?s)</?[A-Za-z][\w:.-]*(?:\s+(?:[^<>"']|"[^"]*"|'[^']*')*)?\s*/?>"#)
		.expect("valid XML and HTML tag regex")
});

fn highlight_references(composite: &mut Composite<'_>, tags: &[std::ops::Range<usize>]) {
	if composite.is_code() {
		return;
	}
	let mut compounds = Vec::new();
	for compound in &composite.compounds {
		if compound.code {
			compounds.push(compound.clone());
			continue;
		}
		let mut last_end = 0;
		for captures in REFERENCE_REGEX.captures_iter(compound.src) {
			let reference = captures.name("reference").expect("reference capture");
			let address = compound.src.as_ptr() as usize + reference.start();
			if tags.iter().any(|tag| tag.contains(&address)) {
				continue;
			}
			let mut text = reference.as_str().trim_end_matches(['.', ',', ';', ':', '!', '?']);
			// Leave surrounding prose punctuation uncolored, retaining balanced
			// parentheses in URLs such as Wikipedia article addresses.
			while let Some(closing) = text.chars().last() {
				let opening = match closing {
					')' => '(',
					']' => '[',
					'}' => '{',
					_ => break,
				};
				if text.matches(closing).count() <= text.matches(opening).count() {
					break;
				}
				text = text[..text.len() - closing.len_utf8()].trim_end_matches(['.', ',', ';', ':', '!', '?']);
			}
			if reference.start() > last_end {
				compounds.push(compound.sub(last_end, reference.start()));
			}
			last_end = reference.start() + text.len();
			compounds.push(compound.sub(reference.start(), last_end).code());
		}
		if last_end < compound.src.len() {
			compounds.push(compound.tail(last_end));
		}
	}
	composite.compounds = compounds;
}

struct CodeBlock<'a> {
	// Bytes the block takes in the document. A list marker before the fence stays outside.
	range: std::ops::Range<usize>,
	language: &'a str,
	// Every line ends with a newline.
	code: String,
}

fn column_after(column: usize, ch: char) -> usize {
	if ch == '\t' {
		(column / TAB_STOP + 1) * TAB_STOP
	} else {
		column + 1
	}
}

fn indent_width(line: &str) -> usize {
	line.chars()
		.take_while(|ch| matches!(ch, ' ' | '\t'))
		.fold(0, column_after)
}

fn strip_indent(line: &str, width: usize) -> &str {
	let mut column = 0;
	line.trim_start_matches(|ch: char| {
		let strip = column < width && matches!(ch, ' ' | '\t');
		if strip {
			column = column_after(column, ch);
		}
		strip
	})
}

/// The code block whose opening fence is on the line at byte `start`, or `None` when that line
/// opens no block or the block has no end. Code indented with its fence, as in a list item, also ends
/// before the first line indented less than the fence.
fn code_block_at(markdown: &str, start: usize) -> Option<CodeBlock<'_>> {
	let mut lines = markdown[start..].split_inclusive('\n');
	let opening = lines.next()?;
	let captures = OPENING_FENCE_REGEX.captures(opening.trim_end())?;
	let fence = captures.get(2).expect("fence capture");
	let language = captures.get(3).expect("language capture").as_str();
	let fence_column = opening[..fence.start()].chars().fold(0, column_after);

	let mut code_lines: Vec<&str> = Vec::new();
	let mut line_start = start + opening.len();
	let mut block_end = None;
	for line in lines {
		let content = line.trim();
		let indent = indent_width(line);
		if content.len() >= fence.len()
			&& content.bytes().all(|byte| byte == b'`')
			&& indent <= fence_column + CLOSING_FENCE_EXTRA_INDENT
		{
			block_end = Some(line_start + line.trim_end().len());
			break;
		}
		// Models often leave the code under a list marker unindented. Only code that starts out
		// indented can end this way.
		if !content.is_empty()
			&& indent < fence_column
			&& code_lines
				.iter()
				.find(|line| !line.trim().is_empty())
				.is_some_and(|line| indent_width(line) >= fence_column)
		{
			block_end = Some(start + markdown[start..line_start].trim_end().len());
			while code_lines.last().is_some_and(|line| line.trim().is_empty()) {
				code_lines.pop();
			}
			break;
		}
		code_lines.push(line.trim_end_matches(['\r', '\n']));
		line_start += line.len();
	}
	let block_end = block_end?;

	// Removing only the indent all lines share keeps the shape of unindented code.
	let indent = code_lines
		.iter()
		.filter(|line| !line.trim().is_empty())
		.map(|line| indent_width(line))
		.min()
		.unwrap_or(0)
		.min(fence_column);
	let mut code = String::new();
	for line in code_lines {
		code.push_str(strip_indent(line, indent));
		code.push('\n');
	}
	let block_start = if captures[1].is_empty() {
		start
	} else {
		start + fence.start()
	};
	Some(CodeBlock {
		range: block_start..block_end,
		language: if language.is_empty() { "text" } else { language },
		code,
	})
}

/// Fenced code blocks of a document, in order. Follows the CommonMark fence rules, but accepts any
/// indent before the opening fence and leaves a block without an end to the text renderer.
fn code_blocks(markdown: &str) -> Vec<CodeBlock<'_>> {
	let mut blocks = Vec::new();
	let mut start = 0;
	while start < markdown.len() {
		if let Some(block) = code_block_at(markdown, start) {
			start = block.range.end;
			blocks.push(block);
		}
		start = markdown[start..]
			.find('\n')
			.map_or(markdown.len(), |newline| start + newline + 1);
	}
	blocks
}

pub struct MarkdownRenderer {
	skin: MadSkin,
	syntax_highlighter: SyntaxHighlighter,
	theme: MarkdownTheme,
}

impl MarkdownRenderer {
	pub fn new() -> Self {
		Self::with_theme(MarkdownTheme::Default)
	}

	pub fn with_theme(theme: MarkdownTheme) -> Self {
		let mut skin = MadSkin::default();
		Self::apply_theme(&mut skin, &theme);

		Self {
			skin,
			syntax_highlighter: SyntaxHighlighter::new(),
			theme,
		}
	}

	fn apply_theme(skin: &mut MadSkin, theme: &MarkdownTheme) {
		use termimad::crossterm::style::Attribute;
		use termimad::crossterm::style::Color;

		match theme {
			MarkdownTheme::Default => {
				// Improved default theme with better contrast and readability
				skin.headers[0].set_fg(Color::Rgb { r: 255, g: 215, b: 0 }); // Gold
				skin.headers[0].add_attr(Attribute::Bold);
				skin.headers[1].set_fg(Color::Rgb { r: 100, g: 149, b: 237 }); // Cornflower blue
				skin.headers[1].add_attr(Attribute::Bold);
				skin.headers[2].set_fg(Color::Rgb { r: 72, g: 209, b: 204 }); // Medium turquoise
				skin.headers[2].add_attr(Attribute::Bold);
				skin.headers[3].set_fg(Color::Rgb { r: 144, g: 238, b: 144 }); // Light green
				skin.headers[3].add_attr(Attribute::Bold);
				skin.headers[4].set_fg(Color::Rgb { r: 221, g: 160, b: 221 }); // Plum
				skin.headers[4].add_attr(Attribute::Bold);
				skin.headers[5].set_fg(Color::Rgb { r: 240, g: 248, b: 255 }); // Alice blue
				skin.headers[5].add_attr(Attribute::Bold);

				// Improved code styling
				skin.code_block.set_bg(Color::Rgb { r: 45, g: 45, b: 50 });
				skin.code_block.set_fg(Color::Rgb { r: 248, g: 248, b: 242 });
				skin.inline_code.set_bg(Color::Rgb { r: 60, g: 60, b: 65 });
				skin.inline_code.set_fg(Color::Rgb { r: 230, g: 219, b: 116 });

				// Better text styling
				skin.italic.set_fg(Color::Rgb { r: 102, g: 217, b: 239 });
				skin.bold.set_fg(Color::White);
				skin.bold.add_attr(Attribute::Bold);
				skin.strikeout.set_fg(Color::Rgb { r: 128, g: 128, b: 128 });
				skin.strikeout.add_attr(Attribute::CrossedOut);

				// Quote and list styling
				skin.quote_mark.set_fg(Color::Rgb { r: 117, g: 113, b: 94 });
				skin.bullet.set_fg(Color::Rgb { r: 166, g: 226, b: 46 });
			}
			MarkdownTheme::Dark => {
				// Dark theme optimized for dark terminals
				skin.headers[0].set_fg(Color::Rgb { r: 255, g: 85, b: 85 }); // Light red
				skin.headers[0].add_attr(Attribute::Bold);
				skin.headers[1].set_fg(Color::Rgb { r: 255, g: 165, b: 0 }); // Orange
				skin.headers[1].add_attr(Attribute::Bold);
				skin.headers[2].set_fg(Color::Rgb { r: 255, g: 255, b: 0 }); // Yellow
				skin.headers[2].add_attr(Attribute::Bold);
				skin.headers[3].set_fg(Color::Rgb { r: 50, g: 205, b: 50 }); // Lime green
				skin.headers[3].add_attr(Attribute::Bold);
				skin.headers[4].set_fg(Color::Rgb { r: 135, g: 206, b: 235 }); // Sky blue
				skin.headers[4].add_attr(Attribute::Bold);
				skin.headers[5].set_fg(Color::Rgb { r: 238, g: 130, b: 238 }); // Violet
				skin.headers[5].add_attr(Attribute::Bold);

				skin.code_block.set_bg(Color::Rgb { r: 30, g: 30, b: 30 });
				skin.code_block.set_fg(Color::Rgb { r: 220, g: 220, b: 220 });
				skin.inline_code.set_bg(Color::Rgb { r: 50, g: 50, b: 50 });
				skin.inline_code.set_fg(Color::Rgb { r: 255, g: 215, b: 0 });

				skin.italic.set_fg(Color::Rgb { r: 176, g: 196, b: 222 });
				skin.bold.set_fg(Color::Rgb { r: 255, g: 255, b: 255 });
				skin.bold.add_attr(Attribute::Bold);

				skin.quote_mark.set_fg(Color::Rgb { r: 105, g: 105, b: 105 });
				skin.bullet.set_fg(Color::Rgb { r: 124, g: 252, b: 0 });
			}
			MarkdownTheme::Light => {
				// Light theme optimized for light terminals
				skin.headers[0].set_fg(Color::Rgb { r: 139, g: 0, b: 0 }); // Dark red
				skin.headers[0].add_attr(Attribute::Bold);
				skin.headers[1].set_fg(Color::Rgb { r: 255, g: 140, b: 0 }); // Dark orange
				skin.headers[1].add_attr(Attribute::Bold);
				skin.headers[2].set_fg(Color::Rgb { r: 184, g: 134, b: 11 }); // Dark golden rod
				skin.headers[2].add_attr(Attribute::Bold);
				skin.headers[3].set_fg(Color::Rgb { r: 0, g: 100, b: 0 }); // Dark green
				skin.headers[3].add_attr(Attribute::Bold);
				skin.headers[4].set_fg(Color::Rgb { r: 0, g: 0, b: 139 }); // Dark blue
				skin.headers[4].add_attr(Attribute::Bold);
				skin.headers[5].set_fg(Color::Rgb { r: 128, g: 0, b: 128 }); // Purple
				skin.headers[5].add_attr(Attribute::Bold);

				skin.code_block.set_bg(Color::Rgb { r: 245, g: 245, b: 245 });
				skin.code_block.set_fg(Color::Rgb { r: 51, g: 51, b: 51 });
				skin.inline_code.set_bg(Color::Rgb { r: 230, g: 230, b: 230 });
				skin.inline_code.set_fg(Color::Rgb { r: 139, g: 69, b: 19 });

				skin.italic.set_fg(Color::Rgb { r: 70, g: 130, b: 180 });
				skin.bold.set_fg(Color::Black);
				skin.bold.add_attr(Attribute::Bold);

				skin.quote_mark.set_fg(Color::Rgb { r: 105, g: 105, b: 105 });
				skin.bullet.set_fg(Color::Rgb { r: 34, g: 139, b: 34 });
			}
			MarkdownTheme::Ocean => {
				// Ocean-inspired theme with blue-green palette
				skin.headers[0].set_fg(Color::Rgb { r: 127, g: 255, b: 212 }); // Aquamarine
				skin.headers[0].add_attr(Attribute::Bold);
				skin.headers[1].set_fg(Color::Rgb { r: 64, g: 224, b: 208 }); // Turquoise
				skin.headers[1].add_attr(Attribute::Bold);
				skin.headers[2].set_fg(Color::Rgb { r: 0, g: 206, b: 209 }); // Dark turquoise
				skin.headers[2].add_attr(Attribute::Bold);
				skin.headers[3].set_fg(Color::Rgb { r: 72, g: 209, b: 204 }); // Medium turquoise
				skin.headers[3].add_attr(Attribute::Bold);
				skin.headers[4].set_fg(Color::Rgb { r: 95, g: 158, b: 160 }); // Cadet blue
				skin.headers[4].add_attr(Attribute::Bold);
				skin.headers[5].set_fg(Color::Rgb { r: 176, g: 224, b: 230 }); // Powder blue
				skin.headers[5].add_attr(Attribute::Bold);

				skin.code_block.set_bg(Color::Rgb { r: 25, g: 42, b: 50 });
				skin.code_block.set_fg(Color::Rgb { r: 171, g: 178, b: 191 });
				skin.inline_code.set_bg(Color::Rgb { r: 40, g: 55, b: 65 });
				skin.inline_code.set_fg(Color::Rgb { r: 128, g: 203, b: 196 });

				skin.italic.set_fg(Color::Rgb { r: 102, g: 217, b: 239 });
				skin.bold.set_fg(Color::Rgb { r: 192, g: 255, b: 238 });
				skin.bold.add_attr(Attribute::Bold);

				skin.quote_mark.set_fg(Color::Rgb { r: 107, g: 142, b: 135 });
				skin.bullet.set_fg(Color::Rgb { r: 64, g: 224, b: 208 });
			}
			MarkdownTheme::Solarized => {
				// Solarized-inspired theme
				skin.headers[0].set_fg(Color::Rgb { r: 220, g: 50, b: 47 }); // Red
				skin.headers[0].add_attr(Attribute::Bold);
				skin.headers[1].set_fg(Color::Rgb { r: 203, g: 75, b: 22 }); // Orange
				skin.headers[1].add_attr(Attribute::Bold);
				skin.headers[2].set_fg(Color::Rgb { r: 181, g: 137, b: 0 }); // Yellow
				skin.headers[2].add_attr(Attribute::Bold);
				skin.headers[3].set_fg(Color::Rgb { r: 133, g: 153, b: 0 }); // Green
				skin.headers[3].add_attr(Attribute::Bold);
				skin.headers[4].set_fg(Color::Rgb { r: 38, g: 139, b: 210 }); // Blue
				skin.headers[4].add_attr(Attribute::Bold);
				skin.headers[5].set_fg(Color::Rgb { r: 108, g: 113, b: 196 }); // Violet
				skin.headers[5].add_attr(Attribute::Bold);

				skin.code_block.set_bg(Color::Rgb { r: 0, g: 43, b: 54 });
				skin.code_block.set_fg(Color::Rgb { r: 131, g: 148, b: 150 });
				skin.inline_code.set_bg(Color::Rgb { r: 7, g: 54, b: 66 });
				skin.inline_code.set_fg(Color::Rgb { r: 42, g: 161, b: 152 });

				skin.italic.set_fg(Color::Rgb { r: 147, g: 161, b: 161 });
				skin.bold.set_fg(Color::Rgb { r: 253, g: 246, b: 227 });
				skin.bold.add_attr(Attribute::Bold);

				skin.quote_mark.set_fg(Color::Rgb { r: 88, g: 110, b: 117 });
				skin.bullet.set_fg(Color::Rgb { r: 133, g: 153, b: 0 });
			}
			MarkdownTheme::Monokai => {
				// Monokai-inspired theme
				skin.headers[0].set_fg(Color::Rgb { r: 249, g: 38, b: 114 }); // Pink
				skin.headers[0].add_attr(Attribute::Bold);
				skin.headers[1].set_fg(Color::Rgb { r: 253, g: 151, b: 31 }); // Orange
				skin.headers[1].add_attr(Attribute::Bold);
				skin.headers[2].set_fg(Color::Rgb { r: 230, g: 219, b: 116 }); // Yellow
				skin.headers[2].add_attr(Attribute::Bold);
				skin.headers[3].set_fg(Color::Rgb { r: 166, g: 226, b: 46 }); // Green
				skin.headers[3].add_attr(Attribute::Bold);
				skin.headers[4].set_fg(Color::Rgb { r: 102, g: 217, b: 239 }); // Cyan
				skin.headers[4].add_attr(Attribute::Bold);
				skin.headers[5].set_fg(Color::Rgb { r: 174, g: 129, b: 255 }); // Purple
				skin.headers[5].add_attr(Attribute::Bold);

				skin.code_block.set_bg(Color::Rgb { r: 39, g: 40, b: 34 });
				skin.code_block.set_fg(Color::Rgb { r: 248, g: 248, b: 242 });
				skin.inline_code.set_bg(Color::Rgb { r: 49, g: 50, b: 44 });
				skin.inline_code.set_fg(Color::Rgb { r: 230, g: 219, b: 116 });

				skin.italic.set_fg(Color::Rgb { r: 117, g: 113, b: 94 });
				skin.bold.set_fg(Color::Rgb { r: 248, g: 248, b: 242 });
				skin.bold.add_attr(Attribute::Bold);

				skin.quote_mark.set_fg(Color::Rgb { r: 117, g: 113, b: 94 });
				skin.bullet.set_fg(Color::Rgb { r: 166, g: 226, b: 46 });
			}
		}
	}

	pub fn get_theme(&self) -> &MarkdownTheme {
		&self.theme
	}

	pub fn set_theme(&mut self, theme: MarkdownTheme) {
		self.theme = theme;
		Self::apply_theme(&mut self.skin, &self.theme);
	}

	fn preprocess_code_blocks(&self, markdown: &str) -> Result<String> {
		let mut result = String::new();
		let mut last_end = 0;

		for block in code_blocks(markdown) {
			// Add content before this code block
			result.push_str(&markdown[last_end..block.range.start]);
			// termimad only knows fences at the start of a line, so a list marker gets its own.
			if !result.is_empty() && !result.ends_with('\n') {
				result.push('\n');
			}

			// Try to highlight the code
			match self.syntax_highlighter.highlight_code_with_theme(
				&block.code,
				block.language,
				self.theme.get_syntax_theme_name(),
			) {
				Ok(highlighted) => {
					// Replace the code block with highlighted version
					// We'll use a simple format that termimad can handle
					result.push_str("```\n");
					result.push_str(&highlighted);
					result.push_str("```");
				}
				Err(_) => {
					// Fall back to original code block if highlighting fails
					result.push_str(&markdown[block.range.clone()]);
				}
			}

			last_end = block.range.end;
		}

		// Add remaining content after last code block
		result.push_str(&markdown[last_end..]);

		Ok(result)
	}

	fn styled_text(&self, markdown: &str, width: usize) -> String {
		let mut text = Text::from(markdown);
		let base = markdown.as_ptr() as usize;
		let tags: Vec<_> = TAG_REGEX
			.find_iter(markdown)
			.map(|tag| base + tag.start()..base + tag.end())
			.collect();
		let mut links = Vec::new();
		let mut linked = Vec::new();
		for line in &mut text.lines {
			let composites = match line {
				Line::Normal(composite) => std::slice::from_mut(composite),
				Line::TableRow(row) => row.cells.as_mut_slice(),
				_ => continue,
			};
			for composite in composites {
				let start = links.len();
				links::find_links(composite, markdown, &tags, &mut links);
				if links.len() == start {
					highlight_references(composite, &tags);
				} else {
					linked.push((composite, start..links.len()));
				}
			}
		}
		for (composite, range) in linked {
			links::apply_labels(composite, &links[range]);
			highlight_references(composite, &tags);
		}
		// Style parsed compounds before layout so ANSI escapes never affect
		// wrapping or table widths, and existing inline/fenced code stays intact.
		links::render_links(tables::layout(&self.skin, text, width), &links)
	}

	pub fn render(&self, markdown: &str) -> Result<String> {
		// First preprocess code blocks for syntax highlighting
		let processed_markdown = self.preprocess_code_blocks(markdown)?;

		// Get terminal width, fallback to 80 if unable to determine
		let width = termimad::terminal_size().0.clamp(60, 120);

		// Render the markdown
		let styled_content = self.styled_text(&processed_markdown, usize::from(width) - 1);

		// Convert to string
		Ok(styled_content)
	}

	pub(super) fn render_with_syntax_highlighting(&self, markdown: &str) -> Result<String> {
		let mut rendered = String::new();
		// Split markdown by code blocks and process each part separately
		let mut last_end = 0;

		for block in code_blocks(markdown) {
			let before_content = &markdown[last_end..block.range.start];
			if !before_content.trim().is_empty() {
				rendered.push_str(&self.styled_text(before_content, usize::from(termimad::terminal_size().0)));
			}

			rendered.push('\n');
			writeln!(rendered, "┌─ {} ─", block.language)?;
			match self.syntax_highlighter.highlight_code_with_theme(
				&block.code,
				block.language,
				self.theme.get_syntax_theme_name(),
			) {
				Ok(highlighted) => rendered.push_str(&highlighted),
				// Fall back to simple code block
				Err(_) => rendered.push_str(&block.code),
			}
			rendered.push_str("└─────\n\n");

			last_end = block.range.end;
		}

		// Render remaining content after last code block.
		let remaining_content = &markdown[last_end..];
		if !remaining_content.trim().is_empty() {
			rendered.push_str(&self.styled_text(remaining_content, usize::from(termimad::terminal_size().0)));
		}

		Ok(rendered)
	}
}

impl Default for MarkdownRenderer {
	fn default() -> Self {
		Self::new()
	}
}

#[cfg(test)]
#[path = "markdown_tests.rs"]
mod render_tests;

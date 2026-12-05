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
use crate::utils::text::strip_ansi;

#[test]
fn shell_lines_need_one_line_starting_with_the_bang() {
	assert_eq!(shell_input("!printf '%s' \"$HOME\" "), Some("printf '%s' \"$HOME\" "));
	assert!(matches!(submitted_line("!printf ok".into(), vec![]), InputResult::Shell(s) if s == "printf ok"));
	assert!(matches!(submitted_line("! ".into(), vec![]), InputResult::Draft(_)));
	assert!(matches!(submitted_line("hello".into(), vec![]), InputResult::Text(s, _) if s == "hello"));
	for text in [" !ls", "hi!", "![alt](path)", "!echo a\nnext", "> !pwd"] {
		assert_eq!(shell_input(text), None);
	}
}

#[test]
fn echoed_input_wraps_under_the_marker() {
	let rows: Vec<String> = echo_rows("abcdef\n> quoted", 6)
		.iter()
		.map(|row| strip_ansi(row))
		.collect();
	assert_eq!(rows, ["▍ abcd", "▍ ef", "▍ > qu", "▍ oted"]);
	let quoted = echo_rows("> quoted", 40);
	assert!(quoted[0].contains("\x1b[2m"));
}

#[test]
fn shortcuts_help_prints() {
	print_shortcuts_help();
}

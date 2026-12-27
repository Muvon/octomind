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

type CC<'a> = CommandCompleter<'a>;

fn test_config() -> crate::config::Config {
	let mut config: crate::config::Config =
		toml::from_str(&crate::config::template_with_assistant_role::template_with_assistant_role())
			.expect("parse default config template");
	// /run completion merges the role config; without a role_map that merge
	// hits the load-time invariant panic.
	config.build_role_map();
	config
}

#[test]
fn test_find_at_query() {
	// At line start
	assert_eq!(CC::find_at_query("@src", 4), Some((0, "src")));
	// After whitespace
	assert_eq!(CC::find_at_query("look @ma", 8), Some((5, "ma")));
	// Empty query right after @
	assert_eq!(CC::find_at_query("@", 1), Some((0, "")));
	// @ glued to a word (email-like) is not a file query
	assert_eq!(CC::find_at_query("user@host", 9), None);
	// Whitespace inside the query cancels it
	assert_eq!(CC::find_at_query("see @src file", 13), None);
	// The last @ before the cursor wins
	assert_eq!(CC::find_at_query("see @a @b", 9), Some((7, "b")));
	// No @ at all
	assert_eq!(CC::find_at_query("plain text", 10), None);
	// Cursor beyond line length is clamped, not panicking
	assert_eq!(CC::find_at_query("@x", 99), Some((0, "x")));
	// Multi-byte content before the @ must not panic or shift offsets
	let line = "héllo @fi";
	assert_eq!(CC::find_at_query(line, line.len()), Some((7, "fi")));
}

#[test]
fn test_is_media_file() {
	assert!(CC::is_media_file("photo.PNG", MediaKind::Image));
	assert!(CC::is_media_file("dir/pic.jpeg", MediaKind::Image));
	assert!(CC::is_media_file("icon.svg", MediaKind::Image));
	assert!(!CC::is_media_file("doc.pdf", MediaKind::Image));
	assert!(!CC::is_media_file("main.rs", MediaKind::Image));
	assert!(!CC::is_media_file("png", MediaKind::Image));

	// Video accepts its own set only
	assert!(CC::is_media_file("clip.MP4", MediaKind::Video));
	assert!(CC::is_media_file("clip.mkv", MediaKind::Video));
	assert!(!CC::is_media_file("photo.png", MediaKind::Video));
}

fn pair(s: &str) -> Pair {
	Pair {
		display: s.to_string(),
		replacement: s.to_string(),
	}
}

#[test]
fn test_find_common_prefix() {
	assert_eq!(CC::find_common_prefix(&[]), "");
	assert_eq!(CC::find_common_prefix(&[pair("src/main.rs")]), "src/main.rs");
	assert_eq!(CC::find_common_prefix(&[pair("src/main.rs"), pair("src/mcp")]), "src/m");
	assert_eq!(CC::find_common_prefix(&[pair("abc"), pair("xyz")]), "");
	// Multi-byte common prefix must land on a char boundary
	assert_eq!(CC::find_common_prefix(&[pair("télé"), pair("téla")]), "tél");
}

#[test]
fn test_filter_and_limit_candidates() {
	// Empty stays empty
	assert!(CC::filter_and_limit_candidates(Vec::new(), "x").is_empty());

	// Common prefix longer than input is prepended as a partial completion
	let result = CC::filter_and_limit_candidates(vec![pair("src/main.rs"), pair("src/mcp")], "s");
	assert_eq!(result[0].replacement, "src/m");
	assert!(result[0].display.contains("(partial)"));
	assert_eq!(result.len(), 3);

	// Never more than 10 candidates
	let many: Vec<Pair> = (0..20).map(|i| pair(&format!("file{}", i))).collect();
	assert_eq!(CC::filter_and_limit_candidates(many, "file").len(), 10);
}

#[test]
fn test_complete_file_path_directory_listing() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let base = tmp.path();
	std::fs::create_dir(base.join("subdir")).expect("mkdir");
	std::fs::write(base.join("pic.png"), b"x").expect("write image");
	std::fs::write(base.join("notes.txt"), b"x").expect("write text");

	// Trailing slash lists the directory: dirs first (with trailing /),
	// image files included, non-image files excluded
	let listing = CC::complete_file_path(
		&format!("{}/", base.display()),
		MediaKind::Image,
		dirs::home_dir().as_deref(),
	);
	assert_eq!(listing.len(), 2);
	assert!(listing[0].replacement.ends_with("subdir/"));
	assert!(listing[1].replacement.ends_with("pic.png"));

	// Filename prefix filtering is case-insensitive
	let filtered = CC::complete_file_path(
		&format!("{}/PI", base.display()),
		MediaKind::Image,
		dirs::home_dir().as_deref(),
	);
	assert_eq!(filtered.len(), 1);
	assert!(filtered[0].replacement.ends_with("pic.png"));

	// Non-matching prefix yields nothing
	assert!(CC::complete_file_path(
		&format!("{}/zz", base.display()),
		MediaKind::Image,
		dirs::home_dir().as_deref()
	)
	.is_empty());
}

/// Cache-dependent assertions live in ONE test: FILE_CACHE is a process
/// global, and parallel tests mutating it would race each other. Serialized
/// alongside `tui::session_tests`, which also clears FILE_CACHE on new prompts.
#[test]
#[serial_test::serial]
fn test_fuzzy_match_and_at_dispatch() {
	*FILE_CACHE.lock().expect("file cache lock") = Some(vec!["src/main.rs".to_string(), "README.md".to_string()]);

	let matches = CC::fuzzy_match_files("main", 10);
	assert_eq!(matches.len(), 1);
	assert_eq!(matches[0].replacement, "@src/main.rs");

	// max_results truncation
	assert_eq!(CC::fuzzy_match_files("m", 1).len(), 1);

	// complete() dispatches @-queries to fuzzy matching, replacing from the @
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");
	let (start, candidates) = completer.complete("look @main", 10);
	assert_eq!(start, 5);
	assert_eq!(candidates.len(), 1);
	assert_eq!(candidates[0].replacement, "@src/main.rs");

	// Cache-miss path: clear the cache and re-run — `rg --files` in the
	// process cwd (the crate root during tests) repopulates it from disk.
	clear_file_cache();
	let disk = CC::fuzzy_match_files("main", 10);
	assert!(!disk.is_empty(), "rg must list src/main.rs from the crate root");
	assert!(disk.iter().all(|p| p.replacement.starts_with('@')));

	// Per-prompt refresh & single-`rg`-per-prompt behavior in an isolated directory.
	let tmp = tempfile::tempdir().expect("tempdir");
	let existing = tmp.path().join("seed_existing.txt");
	let dynamic = tmp.path().join("created_during_turn.txt");
	std::fs::write(&existing, b"x").expect("write seed file");

	let _dir_guard = FileListDirGuard::new(tmp.path());
	let rg_before = RG_CALL_COUNT.load(Ordering::SeqCst);

	// First completion in prompt 1 populates the cache with one `rg` invocation.
	let (_, first_prompt_a) = completer.complete("see @seed", 9);
	assert!(first_prompt_a.iter().any(|p| p.replacement == "@seed_existing.txt"));
	assert_eq!(RG_CALL_COUNT.load(Ordering::SeqCst), rg_before + 1);

	// A file created mid-prompt is not re-scanned on the second completion of
	// the same prompt, so two completions in one prompt run `rg` only once.
	std::fs::write(&dynamic, b"new").expect("create file during turn");
	let (_, first_prompt_b) = completer.complete("see @created_during_turn", 24);
	assert!(!first_prompt_b
		.iter()
		.any(|p| p.replacement == "@created_during_turn.txt"));
	assert_eq!(RG_CALL_COUNT.load(Ordering::SeqCst), rg_before + 1);

	// Starting a new prompt invalidates the cache lazily (no eager `rg` call).
	clear_file_cache();
	assert_eq!(RG_CALL_COUNT.load(Ordering::SeqCst), rg_before + 1);

	// Prompt 2 offers the newly created file and reuses the refreshed cache.
	let (_, second_prompt_a) = completer.complete("see @created_during_turn", 24);
	assert!(second_prompt_a
		.iter()
		.any(|p| p.replacement == "@created_during_turn.txt"));
	assert_eq!(RG_CALL_COUNT.load(Ordering::SeqCst), rg_before + 2);

	let (_, second_prompt_b) = completer.complete("see @seed", 9);
	assert!(second_prompt_b.iter().any(|p| p.replacement == "@seed_existing.txt"));
	assert_eq!(RG_CALL_COUNT.load(Ordering::SeqCst), rg_before + 2);

	// Deleting the file and starting a new prompt removes it from suggestions.
	std::fs::remove_file(&dynamic).expect("delete file");
	clear_file_cache();
	let (_, third_prompt) = completer.complete("see @created_during_turn", 24);
	assert!(!third_prompt.iter().any(|p| p.replacement == "@created_during_turn.txt"));
	assert_eq!(RG_CALL_COUNT.load(Ordering::SeqCst), rg_before + 3);
}

#[test]
fn test_complete_at_path() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let base = tmp.path();
	std::fs::create_dir(base.join("subdir")).expect("mkdir");
	std::fs::write(base.join("notes.txt"), b"x").expect("write text");
	std::fs::write(base.join("other.md"), b"x").expect("write md");

	// Absolute directory listing: dirs first, all file types, @ kept
	let listing = CC::complete_at_path(&format!("{}/", base.display()));
	assert_eq!(listing.len(), 3);
	assert!(listing[0].replacement.ends_with("subdir/"));
	assert!(listing[0].replacement.starts_with('@'));
	assert!(listing.iter().any(|p| p.replacement.ends_with("notes.txt")));

	// Prefix filtering is case-insensitive and keeps the typed prefix verbatim
	let filtered = CC::complete_at_path(&format!("{}/NO", base.display()));
	assert_eq!(filtered.len(), 1);
	assert_eq!(filtered[0].replacement, format!("@{}/notes.txt", base.display()));

	// Relative parent paths resolve against the cwd
	assert!(CC::is_path_query("../"));
	assert!(CC::is_path_query("~/"));
	assert!(!CC::is_path_query("src"));
	assert!(!CC::complete_at_path("../").is_empty());
}

#[test]
fn test_complete_command_dispatch() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	// Subcommand completion for /mcp
	let (start, candidates) = completer.complete("/mcp li", 7);
	assert_eq!(start, 5);
	assert_eq!(candidates.len(), 1);
	assert_eq!(candidates[0].replacement, "list");

	// Level completion for /loglevel
	let (_, candidates) = completer.complete("/loglevel d", 11);
	assert_eq!(candidates.len(), 1);
	assert_eq!(candidates[0].replacement, "debug");

	// Plain text (no / and no @) completes nothing
	let (start, candidates) = completer.complete("hello world", 11);
	assert_eq!(start, 0);
	assert!(candidates.is_empty());

	// Command-name completion: every candidate extends the typed prefix
	let (start, candidates) = completer.complete("/he", 3);
	assert_eq!(start, 0);
	assert!(!candidates.is_empty());
	assert!(candidates
		.iter()
		.all(|c| c.replacement.starts_with("/he") || c.display.contains("(partial)")));
}

#[test]
fn test_hint() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	assert_eq!(completer.hint(""), None);
	assert_eq!(completer.hint("not a command"), None);
	assert_eq!(completer.hint("/image"), Some(" <path_to_image>".to_string()));
	assert_eq!(
		completer.hint("/mcp"),
		Some(" [list|info|full|health|dump|validate]".to_string())
	);
	assert_eq!(completer.hint("/loglevel"), Some(" [none|info|debug]".to_string()));
}

#[test]
fn test_complete_image_file_completion() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let base = tmp.path();
	std::fs::create_dir(base.join("subdir")).expect("mkdir");
	std::fs::write(base.join("pic.png"), b"x").expect("write image");
	std::fs::write(base.join("notes.txt"), b"x").expect("write text");

	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	// Directory listing: dirs first, images only, replacement starts after "/image "
	let line = format!("/image {}/", base.display());
	let (start, candidates) = completer.complete(&line, line.len());
	assert_eq!(start, 7);
	assert_eq!(candidates.len(), 2);
	assert!(candidates[0].replacement.ends_with("subdir/"));
	assert!(candidates[1].replacement.ends_with("pic.png"));

	// Case-insensitive prefix filter inserts a (partial) candidate when the
	// common prefix extends the typed part
	let line = format!("/image {}/PI", base.display());
	let (_, candidates) = completer.complete(&line, line.len());
	assert_eq!(candidates.len(), 2);
	assert!(candidates[0].replacement.ends_with("pic.png"));
	assert!(candidates[0].display.contains("(partial)"));
}

#[test]
fn test_complete_image_empty_part_lists_cwd() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	// Empty file part lists the current directory; repo root always has dirs
	let (start, candidates) = completer.complete("/image ", 7);
	assert_eq!(start, 7);
	assert!(!candidates.is_empty());
	assert!(candidates[0].replacement.ends_with(std::path::MAIN_SEPARATOR));
}

#[test]
fn test_complete_prompt_template_completion() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	// Prefix filter narrows to one template; display carries the description
	let (start, candidates) = completer.complete("/prompt re", 10);
	assert_eq!(start, 8);
	assert_eq!(candidates.len(), 1);
	assert_eq!(candidates[0].replacement, "review");
	assert!(candidates[0].display.starts_with("review - "));

	// Empty part lists every configured template
	let (_, candidates) = completer.complete("/prompt ", 8);
	assert!(candidates.iter().any(|c| c.replacement == "review"));
	assert!(candidates.iter().any(|c| c.replacement == "debug"));

	// Non-matching prefix yields nothing
	let (_, candidates) = completer.complete("/prompt zzz", 11);
	assert!(candidates.is_empty());
}

#[test]
fn test_complete_run_no_configured_commands() {
	let mut config = test_config();
	// The template ships one [[commands]] entry (`reduce`); this test is
	// about the EMPTY commands case, so drop it.
	config.commands = None;
	let completer = CommandCompleter::new(&config, "developer");

	// Default template has no [[commands]] — completion is empty but positioned
	let (start, candidates) = completer.complete("/run ", 5);
	assert_eq!(start, 5);
	assert!(candidates.is_empty());

	let (_, candidates) = completer.complete("/run x", 6);
	assert!(candidates.is_empty());
}

#[test]
fn test_complete_context_filters() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	let (start, candidates) = completer.complete("/context ", 9);
	assert_eq!(start, 9);
	assert_eq!(candidates.len(), 5);

	let (_, candidates) = completer.complete("/context a", 10);
	assert_eq!(candidates.len(), 2);
	assert_eq!(candidates[0].replacement, "all");
	assert_eq!(candidates[1].replacement, "assistant");

	let (_, candidates) = completer.complete("/context large", 14);
	assert_eq!(candidates.len(), 1);
	assert_eq!(candidates[0].replacement, "large");
}

#[test]
fn test_complete_role_names() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	let (start, candidates) = completer.complete("/role a", 7);
	assert_eq!(start, 6);
	assert_eq!(candidates.len(), 1);
	assert_eq!(candidates[0].replacement, "assistant");

	// Empty part lists every configured role, in config order
	let (_, candidates) = completer.complete("/role ", 6);
	assert_eq!(candidates.len(), config.roles.len());
	assert!(candidates.iter().any(|c| c.replacement == "assistant"));
}

#[test]
fn test_complete_skill_no_match_is_empty() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	// Whatever skills are installed, an unmatchable prefix yields nothing
	let (start, candidates) = completer.complete("/skill zzz_no_such_skill", 24);
	assert_eq!(start, 7);
	assert!(candidates.is_empty());
}

#[test]
fn test_complete_copy_scopes() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	let (start, candidates) = completer.complete("/copy ", 6);
	assert_eq!(start, 6);
	assert_eq!(candidates.len(), 4);

	let (_, candidates) = completer.complete("/copy a", 7);
	assert_eq!(candidates.len(), 2);
	assert_eq!(candidates[0].replacement, "assistant");
	assert_eq!(candidates[1].replacement, "all");

	let (_, candidates) = completer.complete("/copy last", 10);
	assert_eq!(candidates.len(), 1);
	assert_eq!(candidates[0].replacement, "last");
}

#[test]
fn test_complete_effort_levels() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	let (start, candidates) = completer.complete("/effort ", 8);
	assert_eq!(start, 8);
	assert_eq!(candidates.len(), 6);

	let (_, candidates) = completer.complete("/effort x", 9);
	assert_eq!(candidates.len(), 1);
	assert_eq!(candidates[0].replacement, "xhigh");
}

#[test]
fn test_complete_status_views() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	let (start, candidates) = completer.complete("/status ", 8);
	assert_eq!(start, 8);
	assert_eq!(candidates.len(), 3);

	let (_, candidates) = completer.complete("/status j", 9);
	assert_eq!(candidates.len(), 1);
	assert_eq!(candidates[0].replacement, "jobs");
}

#[test]
fn test_complete_schedule_subcommands() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	let (start, candidates) = completer.complete("/schedule ", 10);
	assert_eq!(start, 10);
	assert_eq!(candidates.len(), 5);

	let (_, candidates) = completer.complete("/schedule re", 12);
	assert_eq!(candidates.len(), 1);
	assert_eq!(candidates[0].replacement, "remove");
}

#[test]
fn test_complete_video_file_completion() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let base = tmp.path();
	std::fs::write(base.join("clip.mp4"), b"x").expect("write video");
	std::fs::write(base.join("pic.png"), b"x").expect("write image");

	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	// Video formats only — the image in the same directory is excluded
	let line = format!("/video {}/", base.display());
	let (start, candidates) = completer.complete(&line, line.len());
	assert_eq!(start, 7);
	assert!(!candidates.iter().any(|c| c.replacement.ends_with("pic.png")));
	assert!(candidates.iter().any(|c| c.replacement.ends_with("clip.mp4")));
}

#[test]
fn test_argument_candidates_cover_alias_and_unknown() {
	// Enumerable first arguments
	assert_eq!(CC::argument_candidates("/copy").map(|c| c.len()), Some(4));
	assert!(CC::argument_candidates("/loglevel")
		.expect("loglevel")
		.contains(&"debug"));

	// Aliases the handlers accept must be present, or highlighting would mark
	// a valid argument red
	assert!(CC::argument_candidates("/schedule").expect("schedule").contains(&"rm"));
	assert!(CC::argument_candidates("/effort").expect("effort").contains(&"x-high"));
	// `off` is the alias of `none`; without it the highlighter marks a
	// valid argument red.
	assert!(CC::argument_candidates("/effort").expect("effort").contains(&"off"));

	// Commands with free-form or dynamic arguments are not validated
	assert!(CC::argument_candidates("/run").is_none());
	assert!(CC::argument_candidates("/model").is_none());
	assert!(CC::argument_candidates("/zzz").is_none());
}

#[test]
fn test_complete_command_prefix_filtering() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	// Bare "/" lists every command
	let (start, candidates) = completer.complete("/", 1);
	assert_eq!(start, 0);
	assert_eq!(candidates.len(), crate::session::chat::COMMANDS.len());

	// Prefix filter narrows to exact matches
	let (_, candidates) = completer.complete("/don", 4);
	assert_eq!(candidates.len(), 1);
	assert_eq!(candidates[0].replacement, "/done");

	let (_, candidates) = completer.complete("/zzz", 4);
	assert!(candidates.is_empty());
}

#[test]
fn test_hint_extended() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	// Exact-name hints
	assert_eq!(completer.hint("/prompt"), Some(" <template_name>".to_string()));
	assert_eq!(completer.hint("/run"), Some(" <command_name>".to_string()));
	assert_eq!(
		completer.hint("/context"),
		Some(" [all|assistant|user|tool|large]".to_string())
	);
	assert_eq!(completer.hint("/role"), Some(" <role_name>".to_string()));
	assert_eq!(completer.hint("/model"), Some(" <model_name>".to_string()));

	assert_eq!(completer.hint("/copy"), Some(" [last|assistant|user|all]".to_string()));
	assert_eq!(completer.hint("/reply"), Some(" [N|words]".to_string()));
	assert_eq!(
		completer.hint("/effort"),
		Some(" [none|low|medium|high|xhigh|max]".to_string())
	);
	assert_eq!(completer.hint("/status"), Some(" [agents|monitors|jobs]".to_string()));
	assert_eq!(
		completer.hint("/schedule"),
		Some(" [list|remove|add|edit|help]".to_string())
	);
	assert_eq!(completer.hint("/video"), Some(" <path_to_video>".to_string()));
	assert_eq!(completer.hint("/workflow"), Some(" <name> [input...]".to_string()));
	assert_eq!(
		completer.hint("/skill"),
		Some(" [<name>|<ns/name>|<page>|*pattern*]".to_string())
	);
	assert_eq!(completer.hint("/list"), Some(" [page]".to_string()));
	assert_eq!(completer.hint("/rename"), Some(" [title]".to_string()));
	assert_eq!(completer.hint("/new"), Some(" [title]".to_string()));

	// Empty-arg hints (guard is >= so the empty branch is reachable)
	assert_eq!(
		completer.hint("/image "),
		Some("Start typing image file path...".to_string())
	);
	assert_eq!(
		completer.hint("/prompt "),
		Some("Start typing prompt template name...".to_string())
	);
	assert_eq!(
		completer.hint("/run "),
		Some("Start typing command name...".to_string())
	);
	assert_eq!(
		completer.hint("/context "),
		Some("all|assistant|user|tool|large".to_string())
	);
	assert_eq!(
		completer.hint("/mcp "),
		Some("list|info|full|health|dump|validate".to_string())
	);
	assert_eq!(completer.hint("/loglevel "), Some("none|info|debug".to_string()));
	assert_eq!(
		completer.hint("/model "),
		Some("Start typing model name...".to_string())
	);

	assert_eq!(completer.hint("/copy "), Some("last|assistant|user|all".to_string()));
	assert_eq!(
		completer.hint("/effort "),
		Some("none|low|medium|high|xhigh|max".to_string())
	);
	assert_eq!(completer.hint("/status "), Some("agents|monitors|jobs".to_string()));
	assert_eq!(
		completer.hint("/schedule "),
		Some("list|remove|add|edit|help".to_string())
	);
	assert_eq!(
		completer.hint("/video "),
		Some("Start typing video file path...".to_string())
	);
	assert_eq!(
		completer.hint("/workflow "),
		Some("Start typing workflow name...".to_string())
	);
	assert_eq!(
		completer.hint("/skill "),
		Some("Start typing skill name...".to_string())
	);

	// Non-empty arg falls through to the completer
	assert_eq!(completer.hint("/image x"), None);
	assert_eq!(completer.hint("/mcp li"), None);
	assert_eq!(completer.hint("/loglevel d"), None);
	assert_eq!(completer.hint("/role x"), None);
	assert_eq!(completer.hint("/model x"), None);

	assert_eq!(completer.hint("/copy x"), None);
	assert_eq!(completer.hint("/effort x"), None);
	assert_eq!(completer.hint("/status x"), None);
	assert_eq!(completer.hint("/schedule x"), None);
	assert_eq!(completer.hint("/video x"), None);
	assert_eq!(completer.hint("/workflow x"), None);
	assert_eq!(completer.hint("/skill x"), None);

	// Prefix completion of a unique command
	assert_eq!(completer.hint("/hel"), Some("p".to_string()));
	// Exact command match yields the empty remainder
	assert_eq!(completer.hint("/help"), Some(String::new()));
	// No command starts with this
	assert_eq!(completer.hint("/zzz"), None);
}

#[test]
fn test_hint_role_lists_configured_roles() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	// Empty arg lists the configured roles joined by "|"
	let roles: Vec<String> = config.roles.iter().map(|r| r.name.clone()).collect();
	assert!(roles.contains(&"assistant".to_string()));
	assert_eq!(completer.hint("/role "), Some(roles.join("|")));
}

#[test]
fn test_complete_file_path_edge_cases() {
	// Missing directory under ~ expands and fails to list — empty, no panic
	assert!(CC::complete_file_path(
		"~/definitely_missing_dir_xyz/",
		MediaKind::Image,
		dirs::home_dir().as_deref()
	)
	.is_empty());

	// Empty part lists the cwd (repo root during tests) — dirs sort first
	let cwd_listing = CC::complete_file_path("", MediaKind::Image, dirs::home_dir().as_deref());
	assert!(!cwd_listing.is_empty());
	assert!(cwd_listing[0].replacement.ends_with('/'));

	// Absolute tempdir path: entries keep the absolute form (nothing stripped —
	// the tempdir is not under the process cwd)
	let tmp = tempfile::tempdir().expect("tempdir");
	let base = tmp.path();
	std::fs::create_dir(base.join("subdir")).expect("mkdir");
	std::fs::write(base.join("pic.png"), b"x").expect("write image");
	let listing = CC::complete_file_path(
		&format!("{}/", base.display()),
		MediaKind::Image,
		dirs::home_dir().as_deref(),
	);
	assert_eq!(listing.len(), 2);
	assert!(listing[0].replacement.starts_with(base.display().to_string().as_str()));
	assert!(listing[0].replacement.ends_with("subdir/"));
	assert!(listing[1].replacement.ends_with("pic.png"));
}

#[test]
fn test_complete_at_path_relative_dot_query() {
	// "." is a path query with no directory part — resolves against the cwd
	assert!(!CC::complete_at_path(".").is_empty());
}

#[test]
fn test_complete_file_path_tilde_relative_and_inside_cwd() {
	let temp_home = tempfile::tempdir().expect("temp home");
	let home = temp_home.path();
	let home_str = home.to_string_lossy().to_string();
	let probe = home.join("octomind_complete_probe");
	std::fs::create_dir_all(&probe).expect("mkdir probe");

	// "~/" with a trailing slash lists home contents as absolute paths
	// (the tilde rewrite only applies to non-slash input below)
	let home_listing = CC::complete_file_path("~/", MediaKind::Image, Some(home));
	assert!(!home_listing.is_empty());
	assert!(
		home_listing.iter().all(|c| c.replacement.starts_with(&home_str)),
		"entries must stay under home: {:?}",
		home_listing.iter().map(|c| &c.replacement).collect::<Vec<_>>()
	);

	// "~/name" without a slash converts the match back to tilde notation
	let matches = CC::complete_file_path("~/octomind_complete_probe", MediaKind::Image, Some(home));
	assert!(
		matches.iter().any(|c| c.replacement == "~/octomind_complete_probe/"),
		"{matches:?}"
	);
	std::fs::remove_dir(&probe).expect("cleanup probe");

	// Relative single-segment path: empty parent resolves to the cwd
	let rel = CC::complete_file_path("sr", MediaKind::Image, Some(home));
	assert!(!rel.is_empty());
	assert!(rel[0].replacement.starts_with("sr"));

	// Absolute path INSIDE the cwd (no trailing slash) is rewritten relative to it
	let cwd = std::env::current_dir().expect("cwd");
	let inside = CC::complete_file_path(&format!("{}/sr", cwd.display()), MediaKind::Image, Some(home));
	assert!(!inside.is_empty());
	assert!(inside.iter().all(|c| !c.replacement.starts_with('/')), "{inside:?}");
}

/// Cursor positioned inside the "/cmd " prefix: the argument part is
/// treated as empty and the full candidate list is returned.
#[test]
fn test_complete_with_cursor_inside_prefix_lists_all() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	let (_, candidates) = completer.complete("/mcp ", 0);
	assert_eq!(candidates.len(), 6);
	let (_, candidates) = completer.complete("/context ", 0);
	assert_eq!(candidates.len(), 5);
	let (_, candidates) = completer.complete("/loglevel ", 0);
	assert_eq!(candidates.len(), 3);
	let (_, candidates) = completer.complete("/role ", 0);
	assert_eq!(candidates.len(), config.roles.len());
	let (_, candidates) = completer.complete("/prompt ", 0);
	assert!(candidates.iter().any(|c| c.replacement == "review"));
	let (start, candidates) = completer.complete("/image ", 0);
	assert_eq!(start, 7);
	assert!(!candidates.is_empty());
	// /run and /skill arg extraction must not panic regardless of config
	let _ = completer.complete("/run ", 0);
	let _ = completer.complete("/skill ", 0);
}

#[test]
fn test_complete_bare_slash_inserts_partial_candidate() {
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	// Empty command part: every command matches and their common prefix
	// ("/") is strictly longer than the typed nothing — a (partial) candidate
	// is inserted first.
	let (start, candidates) = completer.complete("/", 0);
	assert_eq!(start, 0);
	assert!(candidates[0].display.contains("(partial)"));
	assert_eq!(candidates[0].replacement, "/");
}

#[tokio::test]
async fn plugin_commands_are_found_on_an_input_thread_that_is_given_the_session() {
	use crate::plugins::protocol::event;
	use crate::plugins::test_support::{connect_stub, StubPlugin};

	let sid = "chat-helper-plugin-commands".to_string();
	let dir = tempfile::tempdir().expect("tempdir");
	let stub = StubPlugin::new(&[event::COMMAND]).init_field(
		"commands",
		serde_json::json!([{"name": "learn", "hint": "[x]", "description": "Learn"}]),
	);
	connect_stub(&sid, "developer", dir.path(), &stub).await;

	let thread_sid = sid.clone();
	let (without_scope, with_scope) = tokio::task::spawn_blocking(move || {
		(
			crate::session::chat::plugin_command_names(),
			crate::session::context::with_session_id_sync(thread_sid, crate::session::chat::plugin_command_names),
		)
	})
	.await
	.expect("the input thread runs");

	assert!(without_scope.is_empty());
	assert_eq!(with_scope, vec!["/learn".to_string()]);
	crate::plugins::end_session(&sid);
}

#[test]
fn test_hint_says_what_to_type_when_no_role_is_configured() {
	// /role lists the role names when there are any; with none configured the
	// hint says what to type instead.
	let mut config = test_config();
	config.roles.clear();
	config.build_role_map();
	let completer = CommandCompleter::new(&config, "developer");

	assert_eq!(completer.hint("/role "), Some("Start typing role name...".to_string()));
}

#[test]
#[serial_test::serial]
fn test_complete_workflow_names_start_after_the_command() {
	// The tap registry is read below the data dir, which only a serial test can sandbox.
	let _sandbox = crate::directories::test_support::SharedDataDir::new();
	// Two workflows of the built-in tap: the registry lists what is on disk there.
	let workflows = crate::agent::taps::built_in_tap()
		.and_then(|tap| tap.workflows_dir())
		.expect("built-in tap workflows dir");
	std::fs::create_dir_all(&workflows).expect("create the workflows dir");
	std::fs::write(
		workflows.join("nightly-check.toml"),
		b"steps = []
",
	)
	.expect("write a workflow");
	std::fs::write(
		workflows.join("release.toml"),
		b"steps = []
",
	)
	.expect("write a workflow");
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");

	// The names replace what follows the command, in the registry's order.
	let (start, candidates) = completer.complete("/workflow ", 10);
	assert_eq!(start, "/workflow ".len());
	let names: Vec<&str> = candidates.iter().map(|pair| pair.replacement.as_str()).collect();
	assert_eq!(names, ["nightly-check", "release"]);

	// A typed prefix keeps only the names that extend it.
	let (start, typed) = completer.complete("/workflow ni", 12);
	assert_eq!(start, "/workflow ".len());
	let names: Vec<&str> = typed.iter().map(|pair| pair.replacement.as_str()).collect();
	assert_eq!(names, ["nightly-check"]);
}

#[test]
fn test_complete_prompt_names_carry_their_description_when_they_have_one() {
	let mut config = test_config();
	config.prompts = vec![
		crate::config::PromptConfig {
			name: "review".to_string(),
			prompt: "Review the change".to_string(),
			description: Some("review the diff".to_string()),
		},
		crate::config::PromptConfig {
			name: "release".to_string(),
			prompt: "Cut a release".to_string(),
			description: None,
		},
	];
	let completer = CommandCompleter::new(&config, "developer");

	let (start, candidates) = completer.complete("/prompt re", 10);

	assert_eq!(start, "/prompt ".len());
	let shown: Vec<(&str, &str)> = candidates
		.iter()
		.map(|pair| (pair.display.as_str(), pair.replacement.as_str()))
		.collect();
	assert_eq!(
		shown,
		vec![("review - review the diff", "review"), ("release", "release")]
	);
}

// Unix only: a @ query is completed as a path when it starts with a slash, a
// dot or a tilde, and a temp dir is absolute in that spelling only on unix. A
// Windows drive-letter path goes to the fuzzy file match instead.
#[cfg(unix)]
#[test]
fn test_complete_offers_paths_under_the_typed_at_prefix() {
	// A location outside the working directory is not in the rg index: its
	// directory is listed instead, and the typed prefix is kept as typed.
	let outside = tempfile::tempdir().expect("directory outside the index");
	std::fs::create_dir(outside.path().join("session")).expect("a directory to complete");
	std::fs::write(outside.path().join("session.rs"), b"").expect("a file to complete");
	let config = test_config();
	let completer = CommandCompleter::new(&config, "developer");
	let line = format!("see @{}/se", outside.path().display());

	let (start, candidates) = completer.complete(&line, line.len());

	// The replacement starts at the @ sign and carries its own; directories
	// come first, each closed with a slash, then files.
	assert_eq!(start, "see ".len());
	let listed: Vec<String> = candidates.iter().map(|pair| pair.replacement.clone()).collect();
	assert_eq!(
		listed,
		vec![
			format!("@{}/session/", outside.path().display()),
			format!("@{}/session.rs", outside.path().display())
		]
	);
}

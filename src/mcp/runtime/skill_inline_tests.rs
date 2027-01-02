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
use crate::mcp::runtime::fake_mcp_server::SessionScopeGuard;

fn kinds(line: &str) -> Vec<String> {
	parse_rule_line(line).iter().map(|c| c.to_string()).collect()
}

#[test]
fn rule_line_parses_several_checks() {
	assert_eq!(
		kinds("file(Cargo.toml) content(rust) bin(cargo)"),
		["file(Cargo.toml)", "content(rust)", "bin(cargo)"]
	);
}

#[test]
fn rule_line_keeps_nested_parens_inside_one_check() {
	// A regex with a group must survive intact — cutting at the first `)`
	// produced `match(\b(deploy|ship)` which compiles to nothing.
	let checks = parse_rule_line(r"match(\b(deploy|ship)\b) file(Cargo.toml)");
	assert_eq!(checks.len(), 2);
	match &checks[0] {
		ActivateCheck::Match(p) => {
			assert_eq!(p, r"\b(deploy|ship)\b");
			assert!(regex::Regex::new(p).is_ok(), "must be a valid regex");
		}
		other => panic!("expected Match, got {other}"),
	}
	assert_eq!(checks[1].to_string(), "file(Cargo.toml)");
}

#[test]
fn rule_line_stops_at_an_unclosed_check() {
	let checks = parse_rule_line("file(Cargo.toml) match(\\b(oops");
	assert_eq!(checks.len(), 1);
	assert_eq!(checks[0].to_string(), "file(Cargo.toml)");
}

#[test]
fn rule_line_of_junk_yields_nothing() {
	assert!(parse_rule_line("").is_empty());
	assert!(parse_rule_line("no parens here").is_empty());
	assert!(parse_rule_line("unknown(thing)").is_empty());
}

#[test]
fn grep_and_env_checks_split_their_arguments() {
	let checks = parse_rule_line("grep(fn main, *.rs) env(CI=true) env(HOME)");
	assert_eq!(checks.len(), 3);
	assert!(matches!(
		&checks[0],
		ActivateCheck::Grep { pattern, path }
			if pattern == "fn main" && path.as_deref() == Some("*.rs")
	));
	assert!(matches!(
		&checks[1],
		ActivateCheck::Env { var, value }
			if var == "CI" && value.as_deref() == Some("true")
	));
	assert!(matches!(
		&checks[2],
		ActivateCheck::Env { var, value } if var == "HOME" && value.is_none()
	));
}

#[test]
fn semantic_threshold_is_optional_and_phrase_may_contain_commas() {
	match &parse_rule_line("semantic(ship to prod, 0.42)")[0] {
		ActivateCheck::Semantic { phrase, threshold } => {
			assert_eq!(phrase, "ship to prod");
			assert!((threshold - 0.42).abs() < 1e-6);
		}
		other => panic!("expected Semantic, got {other}"),
	}
	// No trailing number → the whole argument is the phrase.
	match &parse_rule_line("semantic(deploy, release, ship)")[0] {
		ActivateCheck::Semantic { phrase, .. } => {
			assert_eq!(phrase, "deploy, release, ship")
		}
		other => panic!("expected Semantic, got {other}"),
	}
}

#[test]
fn word_pattern_respects_word_boundaries() {
	assert!(match_word_pattern("rust", "I love Rust code"));
	assert!(match_word_pattern("rust", "RUST"));
	// Substring inside a longer word must not match.
	assert!(!match_word_pattern("rust", "trustworthy"));
	// Regex metacharacters in the pattern are literal, not syntax: `.`
	// must match a real dot, not any character.
	assert!(match_word_pattern("a.c", "see a.c here"));
	assert!(!match_word_pattern("a.c", "see abc here"));
}

#[test]
fn space_or_array_values_parse_both_syntaxes() {
	assert_eq!(parse_space_or_array("git memory"), ["git", "memory"]);
	assert_eq!(parse_space_or_array(r#"["git", "memory"]"#), ["git", "memory"]);
	assert_eq!(parse_space_or_array("[git, memory]"), ["git", "memory"]);
	assert_eq!(parse_space_or_array("['git']"), ["git"]);
	assert!(parse_space_or_array("").is_empty());
	assert!(parse_space_or_array("[]").is_empty());
	assert!(parse_space_or_array("[ , ]").is_empty());
}

#[test]
fn skill_messages_are_detected_and_named() {
	let msg = "<skill name=\"deploy\">\nbody\n</skill>";
	assert!(is_skill_message(msg));
	assert_eq!(extract_skill_name(msg), Some("deploy"));
	// Leading whitespace is tolerated.
	assert!(is_skill_message("\n  <skill name=\"x\">"));

	assert!(!is_skill_message("just a message"));
	assert_eq!(extract_skill_name("just a message"), None);
	// Opening tag without a closing quote yields no name.
	assert_eq!(extract_skill_name("<skill name=\"unterminated"), None);
}

#[test]
fn frontmatter_is_stripped_only_when_present_and_closed() {
	let doc = "---\nname: x\n---\n\nbody text\n";
	assert_eq!(strip_frontmatter(doc), "body text\n");

	// No frontmatter — content is returned untouched.
	let plain = "just a body\n";
	assert_eq!(strip_frontmatter(plain), plain);

	// Unterminated frontmatter is left alone rather than swallowing the file.
	let unterminated = "---\nname: x\nbody\n";
	assert_eq!(strip_frontmatter(unterminated), unterminated);
}

// ---------------------------------------------------------------------------
// find_non_tap_skill — shared skill directories and plugin skills
// ---------------------------------------------------------------------------

#[test]
fn find_non_tap_skill_rejects_a_reference_that_is_not_one_path_component() {
	// A reference carrying a separator (or none at all) must never reach the
	// filesystem: it could resolve to a directory outside the skills roots.
	assert!(find_non_tap_skill("../escape").is_none());
	assert!(find_non_tap_skill("nested/name").is_none());
	assert!(find_non_tap_skill("/absolute").is_none());
	assert!(find_non_tap_skill("").is_none());
}

fn write_fixture_skill(dir: &std::path::Path, name: &str) {
	std::fs::create_dir_all(dir).expect("create skill directory");
	std::fs::write(
		dir.join("SKILL.md"),
		format!("---\nname: {name}\ndescription: Coverage fixture\n---\n\n# Body of {name}"),
	)
	.expect("write SKILL.md");
}

#[tokio::test]
async fn find_non_tap_skill_resolves_project_and_plugin_skills_and_skips_the_rest() {
	let workdir = tempfile::tempdir().expect("temp workdir");
	let project_root = workdir.path().join(".agents/skills");
	let plugin_root = workdir.path().join(".agents/plugins/covtest-plugin");

	write_fixture_skill(&project_root.join("covtest-project-skill"), "covtest-project-skill");
	// A skill directory whose SKILL.md is a directory: it exists but cannot be read.
	std::fs::create_dir_all(project_root.join("covtest-unreadable-skill/SKILL.md")).expect("create unreadable skill");
	// A frontmatter name that differs from the directory name must not resolve.
	write_fixture_skill(&project_root.join("covtest-mismatched-skill"), "covtest-other-name");

	std::fs::create_dir_all(&plugin_root).expect("create plugin root");
	std::fs::write(
		plugin_root.join("plugin.json"),
		format!(
			"{{\"$schema\":\"{}\",\"name\":\"covtest-plugin\"}}",
			crate::mcp::runtime::plugin::PLUGIN_SCHEMA
		),
	)
	.expect("write plugin.json");
	write_fixture_skill(&plugin_root.join("skills/covtest-plugin-skill"), "covtest-plugin-skill");
	std::fs::create_dir_all(plugin_root.join("skills/covtest-plugin-unreadable/SKILL.md"))
		.expect("create unreadable plugin skill");

	crate::mcp::workdir::with_working_directory(workdir.path().to_path_buf(), async {
		let skill = find_non_tap_skill("covtest-project-skill").expect("a readable project skill resolves");
		assert_eq!(skill.meta.name, "covtest-project-skill");
		assert_eq!(skill.dir, project_root.join("covtest-project-skill"));
		assert!(!skill.tap_owned);
		assert!(skill.content.contains("# Body of covtest-project-skill"));

		let plugin_skill = find_non_tap_skill("covtest-plugin-skill").expect("a readable plugin skill resolves");
		assert_eq!(plugin_skill.dir, plugin_root.join("skills/covtest-plugin-skill"));
		assert!(!plugin_skill.tap_owned);

		assert!(find_non_tap_skill("covtest-unreadable-skill").is_none());
		assert!(find_non_tap_skill("covtest-mismatched-skill").is_none());
		assert!(find_non_tap_skill("covtest-plugin-unreadable").is_none());
		assert!(find_non_tap_skill("covtest-absent-skill").is_none());
	})
	.await;
}

// ---------------------------------------------------------------------------
// A taps file that does not parse: every lookup degrades to "no skill" instead
// of resolving something stale or panicking.
// ---------------------------------------------------------------------------

/// A taps file that does not parse makes every tap lookup answer "nothing": a
/// skill is never resolved from a tap the process cannot read, and the
/// namespace listing stays empty even though the workdir holds a skill. Fails
/// if `find_tap_skill` (skill.rs:975-981), `find_all_skills_for_namespace`
/// (742-748) or `resolve_use` (1453-1459) stops handling the load failure.
#[tokio::test]
#[serial_test::serial]
async fn a_broken_taps_file_makes_every_skill_lookup_return_nothing() {
	let data = crate::directories::test_support::SharedDataDir::new();
	std::fs::write(data.path().join("taps.toml"), "this is not = = toml")
		.expect("write a taps file that does not parse");

	// A skill in the workdir, so an empty listing can only come from the taps
	// file, never from a machine that happens to have no skills installed.
	let workdir = tempfile::tempdir().expect("temp workdir");
	write_fixture_skill(
		&workdir.path().join(".agents/skills/covtest-broken-taps"),
		"covtest-broken-taps",
	);

	let sid = "__skilltest_broken_taps".to_string();
	let _session = SessionScopeGuard(sid.clone());
	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_role(&sid, "developer");

		crate::mcp::workdir::with_working_directory(workdir.path().to_path_buf(), async {
			assert!(
				find_non_tap_skill("covtest-broken-taps").is_some(),
				"the workdir skill is in place, so the listing below is not empty by accident"
			);
			assert!(find_tap_skill("anything").is_none(), "a tap skill cannot be resolved");
			assert!(
				find_all_skills_for_namespace(Some("developer")).is_empty(),
				"nothing is listed for a namespace either, not even the workdir skill"
			);
			assert!(
				resolve_use("other/thing", &UseRequest::Model).is_none(),
				"a qualified reference resolves to nothing"
			);
		})
		.await;
	})
	.await;
}

/// A skill directory a plugin registered is a skill source for lookup and for
/// listing, and it is never tap-owned. Fails if `find_non_tap_skill` stops
/// reading plugin-registered directories (skill.rs:1056-1072).
#[tokio::test]
#[serial_test::serial]
async fn a_skill_directory_a_plugin_registered_is_found_by_name_and_listed() {
	use crate::session::guardrails::plugin_tests::{stub_answering, PluginSession};

	let root = tempfile::tempdir().expect("root");
	let dir = root.path().join("plugin-registered-skill");
	write_fixture_skill(&dir, "plugin-registered-skill");

	let answer = serde_json::json!({"register": {"skill_dirs": [
		{"id": "registered", "path": dir.to_str().expect("utf-8 path"), "mode": "apply"}
	]}});
	let session = PluginSession::start("skill-registered-dir", stub_answering(answer)).await;
	let _scope = SessionScopeGuard(session.sid.clone());
	session.send_event().await;

	crate::session::context::with_session_id(session.sid.clone(), async {
		let skill =
			find_non_tap_skill("plugin-registered-skill").expect("a plugin-registered directory is a skill source");
		assert_eq!(skill.dir, dir);
		assert!(!skill.tap_owned);
		assert!(skill.content.contains("# Body of plugin-registered-skill"));

		let listed: Vec<String> = owned_and_local_skills(&[], None)
			.into_iter()
			.map(|(meta, _)| meta.name)
			.collect();
		assert!(
			listed.iter().any(|name| name == "plugin-registered-skill"),
			"listing sees the registered directory too: {listed:?}"
		);
	})
	.await;
}

/// Listing continues past a manifest it cannot read, never lets a later source
/// shadow a name an earlier one already holds, and lists a plugin skill no
/// shared directory holds. Fails if the read-failure branch at skill.rs:817-820,
/// the first-writer-wins rule at 823-825 or the plugin enumeration at 831-845
/// changes.
#[tokio::test]
async fn listing_skips_an_unreadable_manifest_and_keeps_the_first_source_for_a_name() {
	let workdir = tempfile::tempdir().expect("temp workdir");
	let project_root = workdir.path().join(".agents/skills");
	let plugin_root = workdir.path().join(".agents/plugins/covtest-listing");

	write_fixture_skill(&project_root.join("covtest-listing-good"), "covtest-listing-good");
	// SKILL.md as a directory: it exists, so the entry is a candidate, but it
	// cannot be read.
	std::fs::create_dir_all(project_root.join("covtest-listing-unreadable/SKILL.md")).expect("create unreadable skill");

	std::fs::create_dir_all(&plugin_root).expect("create plugin root");
	std::fs::write(
		plugin_root.join("plugin.json"),
		format!(
			"{{\"$schema\":\"{}\",\"name\":\"covtest-listing\"}}",
			crate::mcp::runtime::plugin::PLUGIN_SCHEMA
		),
	)
	.expect("write plugin.json");
	write_fixture_skill(&plugin_root.join("skills/covtest-listing-good"), "covtest-listing-good");
	write_fixture_skill(
		&plugin_root.join("skills/covtest-listing-plugin-only"),
		"covtest-listing-plugin-only",
	);

	crate::mcp::workdir::with_working_directory(workdir.path().to_path_buf(), async {
		let listed = owned_and_local_skills(&[], None);
		let names: Vec<&str> = listed.iter().map(|(meta, _)| meta.name.as_str()).collect();

		assert!(
			!names.contains(&"covtest-listing-unreadable"),
			"listing continues past a manifest it cannot read: {names:?}"
		);
		assert!(
			names.contains(&"covtest-listing-plugin-only"),
			"a plugin skill no shared directory holds is listed: {names:?}"
		);
		assert_eq!(
			names.iter().filter(|name| **name == "covtest-listing-good").count(),
			1,
			"a plugin skill never shadows a name the shared directories already hold: {names:?}"
		);
		let dir = &listed
			.iter()
			.find(|(meta, _)| meta.name == "covtest-listing-good")
			.expect("the name is listed")
			.1;
		assert!(
			dir.starts_with(&project_root),
			"the project copy is the one kept: {dir:?}"
		);
	})
	.await;
}

/// Extends `find_non_tap_skill_resolves_project_and_plugin_skills_and_skips_the_rest`,
/// which pins that a directory whose frontmatter name disagrees is not found by
/// the directory name: this adds that the frontmatter name alone resolves to
/// nothing either, because no directory carries it. Fails if `find_non_tap_skill`
/// stops comparing the two (skill.rs:1019-1028).
#[tokio::test]
async fn a_frontmatter_name_no_directory_carries_does_not_resolve() {
	let workdir = tempfile::tempdir().expect("temp workdir");
	let dir = workdir.path().join(".agents/skills/covtest-mismatch");
	write_fixture_skill(&dir, "covtest-other-name");

	crate::mcp::workdir::with_working_directory(workdir.path().to_path_buf(), async {
		assert!(
			find_non_tap_skill("covtest-other-name").is_none(),
			"the frontmatter name alone does not make it a skill: no directory carries it"
		);
	})
	.await;
}

#[test]
fn rule_line_handles_escaped_parens_and_char_classes() {
	let checks = parse_rule_line(r"match(fn\s+\w+\() file(Cargo.toml)");
	assert_eq!(
		checks.len(),
		2,
		"escaped `(` must not swallow the rest of the rule line"
	);
	assert!(matches!(&checks[0], ActivateCheck::Match(p) if p == r"fn\s+\w+\("));
	assert_eq!(checks[1].to_string(), "file(Cargo.toml)");

	let checks = parse_rule_line(r"match(\)) match(\\) match([()]) file(Cargo.toml)");
	assert_eq!(checks.len(), 4);
	assert!(matches!(&checks[0], ActivateCheck::Match(p) if p == r"\)"));
	assert!(matches!(&checks[1], ActivateCheck::Match(p) if p == r"\\"));
	assert!(matches!(&checks[2], ActivateCheck::Match(p) if p == r"[()]"));
	assert_eq!(checks[3].to_string(), "file(Cargo.toml)");

	let checks = parse_rule_line(r"grep(fn\s+\w+\(, *.rs) bin(cargo)");
	assert_eq!(checks.len(), 2);
	assert!(matches!(
		&checks[0],
		ActivateCheck::Grep { pattern, path }
			if pattern == r"fn\s+\w+\(" && path.as_deref() == Some("*.rs")
	));
	assert_eq!(checks[1].to_string(), "bin(cargo)");
}

#[test]
fn grep_args_preserve_regex_quantifier_commas() {
	let checks = parse_rule_line(r"grep(\d{2,4}, *.toml) grep(a{1,3}) grep(foo, bar, *.rs)");
	assert_eq!(checks.len(), 3);
	assert!(matches!(
		&checks[0],
		ActivateCheck::Grep { pattern, path }
			if pattern == r"\d{2,4}" && path.as_deref() == Some("*.toml")
	));
	assert!(matches!(
		&checks[1],
		ActivateCheck::Grep { pattern, path }
			if pattern == "a{1,3}" && path.is_none()
	));
	assert!(matches!(
		&checks[2],
		ActivateCheck::Grep { pattern, path }
			if pattern == "foo, bar" && path.as_deref() == Some("*.rs")
	));
	assert!(ActivateCheck::parse("grep()").is_none());
	assert!(ActivateCheck::parse("grep(   )").is_none());
}

#[test]
fn word_pattern_matches_symbol_edged_tokens_and_rejects_empty() {
	assert!(match_word_pattern("c++", "I write c++ code"));
	assert!(match_word_pattern("c++", "Learn C++"));
	assert!(match_word_pattern("c++", "use (c++)."));
	assert!(!match_word_pattern("c++", "c++foo"));
	assert!(!match_word_pattern("c++", "abc++"));

	assert!(match_word_pattern("c#", "write C# code"));
	assert!(!match_word_pattern("c#", "c#9"));

	assert!(match_word_pattern(".net", "build a .net app"));
	assert!(match_word_pattern(".net", ".NET core"));
	assert!(!match_word_pattern(".net", "foo.net"));
	assert!(!match_word_pattern(".net", ".network"));

	assert!(!match_word_pattern("", "anything"));
}

#[test]
fn grep_workdir_matches_relative_path_globs() {
	let dir = tempfile::tempdir().expect("tempdir");
	std::fs::create_dir_all(dir.path().join("src/sub")).expect("mkdir src/sub");
	std::fs::create_dir_all(dir.path().join("tests")).expect("mkdir tests");
	std::fs::write(dir.path().join("src/main.rs"), "fn main() {}").expect("write src/main.rs");
	std::fs::write(dir.path().join("src/sub/deep.rs"), "pub fn deep_marker() {}").expect("write deep.rs");
	std::fs::write(dir.path().join("tests/helper.rs"), "fn test_only_marker() {}").expect("write helper.rs");

	assert!(grep_workdir("fn main", Some("src/*.rs"), dir.path()));
	assert!(grep_workdir("fn main", Some("./src/*.rs"), dir.path()));
	assert!(!grep_workdir("test_only_marker", Some("src/*.rs"), dir.path()));
	assert!(!grep_workdir("deep_marker", Some("src/*.rs"), dir.path()));
	assert!(grep_workdir("deep_marker", Some("src/**/*.rs"), dir.path()));
	assert!(!grep_workdir("fn main", Some("other/*.rs"), dir.path()));
}

#[test]
fn frontmatter_handles_crlf_empty_and_exact_delimiters() {
	let crlf = "---\r\nname: win-skill\r\ndescription: CRLF skill\r\n---\r\n\r\nbody text\r\n";
	let meta = parse_skill_meta(crlf).expect("CRLF frontmatter must parse");
	assert_eq!(meta.name, "win-skill");
	assert_eq!(meta.description, "CRLF skill");
	assert_eq!(strip_frontmatter(crlf), "body text\r\n");

	assert_eq!(strip_frontmatter("---\n---\nbody\n"), "body\n");

	let not_fence = "---not-fence\nname: x\ndescription: d\n---\nbody\n";
	assert!(parse_skill_meta(not_fence).is_none());
	assert_eq!(strip_frontmatter(not_fence), not_fence);

	let four_dashes = "---\nname: x\n----\ndescription: d\n---\nbody\n";
	let meta = parse_skill_meta(four_dashes).expect("four-dash line must not close frontmatter");
	assert_eq!(meta.name, "x");
	assert_eq!(meta.description, "d");
	assert_eq!(strip_frontmatter(four_dashes), "body\n");

	let trailing_spaces = "---  \nname: spaced\ndescription: d\n--- \t\nbody\n";
	let meta = parse_skill_meta(trailing_spaces).expect("spaces after a fence must not hide the frontmatter");
	assert_eq!(meta.name, "spaced");
	assert_eq!(strip_frontmatter(trailing_spaces), "body\n");
}

#[test]
fn grep_args_split_only_on_a_structural_comma() {
	for (rule, expected_pattern, expected_path) in [
		(r"grep([,], *.rs)", "[,]", Some("*.rs")),
		(r"grep([],], *.rs)", "[],]", Some("*.rs")),
		(r"grep([^],], *.rs)", "[^],]", Some("*.rs")),
		(r"grep([^,])", "[^,]", None),
		(r"grep([\],], *.rs)", r"[\],]", Some("*.rs")),
		(r"grep(a\,b)", r"a\,b", None),
		(r"grep((a,b), *.rs)", "(a,b)", Some("*.rs")),
		(r"grep([({,], *.rs)", "[({,]", Some("*.rs")),
	] {
		let checks = parse_rule_line(rule);
		let [ActivateCheck::Grep { pattern, path }] = checks.as_slice() else {
			panic!("{rule} is one grep check");
		};
		assert_eq!(
			(pattern.as_str(), path.as_deref()),
			(expected_pattern, expected_path),
			"{rule}"
		);
	}
}

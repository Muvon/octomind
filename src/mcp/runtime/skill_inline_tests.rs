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

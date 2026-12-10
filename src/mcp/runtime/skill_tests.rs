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

use crate::mcp::runtime::fake_mcp_server::SessionScopeGuard;
use crate::session::chat::test_support::EnvGuard;

#[cfg(test)]
mod tests {
	use crate::directories::test_support::SharedDataDir;
	use crate::mcp::runtime::skill::{
		build_resource_catalog, has_activate_script, has_validate_script, parse_skill_meta,
	};
	use std::fs;

	// ---------------------------------------------------------------------------
	// parse_skill_meta
	// ---------------------------------------------------------------------------

	#[test]
	fn test_parse_skill_meta_valid_minimal() {
		let content = "---\nname: my-skill\ndescription: Does something useful\n---\n\n# Body";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.name, "my-skill");
		assert_eq!(meta.description, "Does something useful");
		assert!(meta.compatibility.is_none());
		assert!(meta.license.is_none());
		assert!(meta.allowed_tools.is_empty());
		assert!(meta.capabilities.is_empty());
		assert!(meta.domains.is_empty());
	}

	#[test]
	fn test_parse_skill_meta_all_fields() {
		let content = "---\nname: full-skill\ndescription: A complete skill\ncompatibility: developer\nlicense: MIT\nallowed-tools: shell view text_edit\n---\n\n# Instructions\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.name, "full-skill");
		assert_eq!(meta.description, "A complete skill");
		assert_eq!(meta.compatibility.as_deref(), Some("developer"));
		assert_eq!(meta.license.as_deref(), Some("MIT"));
		assert_eq!(meta.allowed_tools, vec!["shell", "view", "text_edit"]);
	}

	#[test]
	fn test_parse_skill_meta_quoted_values() {
		let content = "---\nname: \"quoted-skill\"\ndescription: 'single quoted'\n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.name, "quoted-skill");
		assert_eq!(meta.description, "single quoted");
	}

	#[test]
	fn test_parse_skill_meta_no_frontmatter() {
		let content = "# Just a markdown file\n\nNo frontmatter here.";
		assert!(parse_skill_meta(content).is_none());
	}

	#[test]
	fn test_parse_skill_meta_missing_name() {
		let content = "---\ndescription: No name field\n---\n";
		assert!(parse_skill_meta(content).is_none());
	}

	#[test]
	fn test_parse_skill_meta_missing_description() {
		let content = "---\nname: no-desc\n---\n";
		assert!(parse_skill_meta(content).is_none());
	}

	#[test]
	fn test_parse_skill_meta_unclosed_frontmatter() {
		// No closing ---
		let content = "---\nname: broken\ndescription: no close\n";
		assert!(parse_skill_meta(content).is_none());
	}

	#[test]
	fn test_parse_skill_meta_allowed_tools_single() {
		let content = "---\nname: s\ndescription: d\nallowed-tools: shell\n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.allowed_tools, vec!["shell"]);
	}

	#[test]
	fn test_parse_skill_meta_allowed_tools_empty_value() {
		// allowed-tools present but empty — should produce empty vec
		let content = "---\nname: s\ndescription: d\nallowed-tools: \n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert!(meta.allowed_tools.is_empty());
	}

	#[test]
	fn test_parse_skill_meta_leading_whitespace() {
		// File may have leading whitespace/newlines before ---
		let content = "\n\n---\nname: ws-skill\ndescription: whitespace before\n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.name, "ws-skill");
	}

	#[test]
	fn test_parse_skill_meta_unknown_fields_ignored() {
		let content = "---\nname: s\ndescription: d\nunknown-field: ignored\nanother: also-ignored\n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.name, "s");
		assert_eq!(meta.description, "d");
	}

	// ---------------------------------------------------------------------------
	// capabilities and domains parsing
	// ---------------------------------------------------------------------------

	#[test]
	fn test_parse_skill_meta_capabilities_space_delimited() {
		let content = "---\nname: s\ndescription: d\ncapabilities: git memory codesearch\n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.capabilities, vec!["git", "memory", "codesearch"]);
	}

	#[test]
	fn test_parse_skill_meta_capabilities_array_syntax() {
		let content = "---\nname: s\ndescription: d\ncapabilities: [\"git\", \"memory\"]\n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.capabilities, vec!["git", "memory"]);
	}

	#[test]
	fn test_parse_skill_meta_capabilities_array_unquoted() {
		let content = "---\nname: s\ndescription: d\ncapabilities: [git, memory]\n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.capabilities, vec!["git", "memory"]);
	}

	#[test]
	fn test_parse_skill_meta_domains_space_delimited() {
		let content = "---\nname: s\ndescription: d\ndomains: developer devops\n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.domains, vec!["developer", "devops"]);
	}

	#[test]
	fn a_skill_bound_to_retired_domains_is_bound_to_the_agents_that_replaced_them() {
		let content = "---\nname: s\ndescription: d\ndomains: content developer video\n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.domains, vec!["writer", "developer", "producer"]);
	}

	#[test]
	fn test_parse_skill_meta_domains_array_syntax() {
		let content = "---\nname: s\ndescription: d\ndomains: [\"developer\", \"devops\"]\n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.domains, vec!["developer", "devops"]);
	}

	#[test]
	fn test_parse_skill_meta_empty_capabilities() {
		let content = "---\nname: s\ndescription: d\ncapabilities: \n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert!(meta.capabilities.is_empty());
	}

	#[test]
	fn test_parse_skill_meta_all_new_fields() {
		let content = "---\nname: rust-dev\ndescription: Rust development\ncapabilities: git memory\ndomains: developer\nallowed-tools: shell text_edit\n---\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.name, "rust-dev");
		assert_eq!(meta.capabilities, vec!["git", "memory"]);
		assert_eq!(meta.domains, vec!["developer"]);
		assert_eq!(meta.allowed_tools, vec!["shell", "text_edit"]);
	}

	// ---------------------------------------------------------------------------
	// rules parsing
	// ---------------------------------------------------------------------------

	#[test]
	fn test_parse_rules_file() {
		let content = "---\nname: s\ndescription: d\nrules:\n  - file(Cargo.toml)\n---\nbody\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.rules.len(), 1);
		assert_eq!(meta.rules[0].len(), 1);
		assert!(matches!(&meta.rules[0][0], crate::mcp::runtime::skill::ActivateCheck::File(p) if p == "Cargo.toml"));
	}

	#[test]
	fn test_parse_rules_multiple_groups() {
		let content = "---\nname: s\ndescription: d\nrules:\n  - file(Cargo.toml)\n  - content(rust)\n---\nbody\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.rules.len(), 2);
		assert_eq!(meta.rules[0].len(), 1);
		assert_eq!(meta.rules[1].len(), 1);
		assert!(matches!(&meta.rules[0][0], crate::mcp::runtime::skill::ActivateCheck::File(p) if p == "Cargo.toml"));
		assert!(matches!(&meta.rules[1][0], crate::mcp::runtime::skill::ActivateCheck::Content(p) if p == "rust"));
	}

	#[test]
	fn test_parse_rules_multiple_checks_in_group() {
		let content = "---\nname: s\ndescription: d\nrules:\n  - content(rust) content(cargo)\n---\nbody\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.rules.len(), 1);
		assert_eq!(meta.rules[0].len(), 2);
		assert!(matches!(&meta.rules[0][0], crate::mcp::runtime::skill::ActivateCheck::Content(p) if p == "rust"));
		assert!(matches!(&meta.rules[0][1], crate::mcp::runtime::skill::ActivateCheck::Content(p) if p == "cargo"));
	}

	#[test]
	fn test_parse_rules_grep_with_path() {
		let content = "---\nname: s\ndescription: d\nrules:\n  - grep(fn main, *.rs)\n---\nbody\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.rules.len(), 1);
		assert_eq!(meta.rules[0].len(), 1);
		assert!(
			matches!(&meta.rules[0][0], crate::mcp::runtime::skill::ActivateCheck::Grep { pattern, path } if pattern == "fn main" && path.as_deref() == Some("*.rs"))
		);
	}

	#[test]
	fn test_parse_rules_env_and_match() {
		let content = "---\nname: s\ndescription: d\nrules:\n  - env(CI=true) match(\\bdeploy\\b)\n---\nbody\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.rules.len(), 1);
		assert_eq!(meta.rules[0].len(), 2);
		assert!(
			matches!(&meta.rules[0][0], crate::mcp::runtime::skill::ActivateCheck::Env { var, value } if var == "CI" && value.as_deref() == Some("true"))
		);
		assert!(matches!(&meta.rules[0][1], crate::mcp::runtime::skill::ActivateCheck::Match(p) if p == r"\bdeploy\b"));
	}

	#[test]
	fn test_parse_no_rules() {
		let content = "---\nname: s\ndescription: d\n---\nbody\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert!(meta.rules.is_empty());
	}

	#[test]
	fn test_parse_rules_with_other_fields() {
		let content = "---\nname: programming-rust\ndescription: Rust dev\ncapabilities: programming-rust\ndomains: developer\nrules:\n  - file(Cargo.toml)\n  - content(rust)\n---\nbody\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.name, "programming-rust");
		assert_eq!(meta.capabilities, vec!["programming-rust"]);
		assert_eq!(meta.domains, vec!["developer"]);
		assert_eq!(meta.rules.len(), 2);
	}

	#[test]
	fn test_parse_rules_bin() {
		let content = "---\nname: s\ndescription: d\nrules:\n  - bin(cargo)\n---\nbody\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.rules.len(), 1);
		assert!(matches!(&meta.rules[0][0], crate::mcp::runtime::skill::ActivateCheck::Bin(p) if p == "cargo"));
	}

	#[test]
	fn test_parse_rules_session() {
		let content = "---\nname: s\ndescription: d\nrules:\n  - session(developer)\n---\nbody\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.rules.len(), 1);
		assert!(matches!(&meta.rules[0][0], crate::mcp::runtime::skill::ActivateCheck::Session(p) if p == "developer"));
	}

	#[test]
	fn test_parse_rules_workdir() {
		let content = "---\nname: s\ndescription: d\nrules:\n  - workdir(rust)\n---\nbody\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.rules.len(), 1);
		assert!(matches!(&meta.rules[0][0], crate::mcp::runtime::skill::ActivateCheck::Workdir(p) if p == "rust"));
	}

	#[test]
	fn test_parse_rules_combined_new_checks() {
		let content = "---\nname: s\ndescription: d\nrules:\n  - bin(cargo) file(Cargo.toml)\n  - session(dev) workdir(rust)\n---\nbody\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.rules.len(), 2);
		assert_eq!(meta.rules[0].len(), 2);
		assert_eq!(meta.rules[1].len(), 2);
		assert!(matches!(&meta.rules[0][0], crate::mcp::runtime::skill::ActivateCheck::Bin(p) if p == "cargo"));
		assert!(matches!(&meta.rules[0][1], crate::mcp::runtime::skill::ActivateCheck::File(p) if p == "Cargo.toml"));
		assert!(matches!(&meta.rules[1][0], crate::mcp::runtime::skill::ActivateCheck::Session(p) if p == "dev"));
		assert!(matches!(&meta.rules[1][1], crate::mcp::runtime::skill::ActivateCheck::Workdir(p) if p == "rust"));
	}

	// ---------------------------------------------------------------------------
	// activate rule evaluation
	// ---------------------------------------------------------------------------

	#[test]
	fn test_activate_check_file_exists() {
		let dir = tempfile::tempdir().unwrap();
		fs::write(dir.path().join("Cargo.toml"), "").unwrap();
		let check = crate::mcp::runtime::skill::ActivateCheck::File("Cargo.toml".to_string());
		assert!(check.matches("", dir.path(), "", None));
		assert!(
			!crate::mcp::runtime::skill::ActivateCheck::File("go.mod".to_string()).matches("", dir.path(), "", None)
		);
	}

	#[test]
	fn test_activate_check_content_match() {
		let check = crate::mcp::runtime::skill::ActivateCheck::Content("rust".to_string());
		assert!(check.matches("lets code in rust", std::path::Path::new("."), "", None));
		assert!(check.matches("RUST is great", std::path::Path::new("."), "", None));
		assert!(!check.matches("lets code in python", std::path::Path::new("."), "", None));
	}

	#[test]
	fn test_activate_check_content_word_boundary() {
		let check = crate::mcp::runtime::skill::ActivateCheck::Content("rust".to_string());
		assert!(check.matches("lets code in rust", std::path::Path::new("."), "", None));
		assert!(check.matches("RUST is great", std::path::Path::new("."), "", None));
		assert!(!check.matches("lets code in python", std::path::Path::new("."), "", None));
		// Word boundary: "rust" should not match "thrust"
		assert!(!check.matches("thrust is powerful", std::path::Path::new("."), "", None));
	}

	#[test]
	fn test_activate_check_bin_found() {
		// "ls" exists on all platforms
		let check = crate::mcp::runtime::skill::ActivateCheck::Bin("ls".to_string());
		assert!(check.matches("", std::path::Path::new("."), "", None));
	}

	#[test]
	fn test_activate_check_bin_not_found() {
		let check = crate::mcp::runtime::skill::ActivateCheck::Bin("nonexistent_binary_xyz_12345".to_string());
		assert!(!check.matches("", std::path::Path::new("."), "", None));
	}

	#[test]
	fn test_activate_check_session_match() {
		let check = crate::mcp::runtime::skill::ActivateCheck::Session("octomind".to_string());
		assert!(check.matches("", std::path::Path::new("."), "260421-141708-octomind-a1b2c3", None));
		// Case-insensitive
		assert!(check.matches("", std::path::Path::new("."), "Octomind-Session", None));
	}

	#[test]
	fn test_activate_check_session_no_match() {
		let check = crate::mcp::runtime::skill::ActivateCheck::Session("python".to_string());
		assert!(!check.matches("", std::path::Path::new("."), "260421-141708-octomind-a1b2c3", None));
	}

	#[test]
	fn test_activate_check_workdir_match() {
		let check = crate::mcp::runtime::skill::ActivateCheck::Workdir("octomind".to_string());
		assert!(check.matches("", std::path::Path::new("/Users/dev/octomind"), "", None));
		// Case-insensitive
		assert!(check.matches("", std::path::Path::new("/Users/dev/Octomind"), "", None));
	}

	#[test]
	fn test_activate_check_workdir_no_match() {
		let check = crate::mcp::runtime::skill::ActivateCheck::Workdir("python".to_string());
		assert!(!check.matches("", std::path::Path::new("/Users/dev/octomind"), "", None));
	}

	// ---------------------------------------------------------------------------
	// activate check: semantic(...) — parse, render, match
	// ---------------------------------------------------------------------------

	#[test]
	fn test_activate_check_semantic_parse_default_threshold() {
		// `semantic(phrase)` parses with the global default threshold.
		let check =
			crate::mcp::runtime::skill::ActivateCheck::parse("semantic(deploying to prod)").expect("parse semantic");
		match check {
			crate::mcp::runtime::skill::ActivateCheck::Semantic { phrase, threshold } => {
				assert_eq!(phrase, "deploying to prod");
				assert!((threshold - crate::mcp::runtime::skill::SEMANTIC_DEFAULT_THRESHOLD).abs() < 1e-6);
			}
			other => panic!("expected Semantic variant, got {other:?}"),
		}
	}

	#[test]
	fn test_activate_check_semantic_parse_explicit_threshold() {
		// `semantic(phrase, 0.55)` parses the trailing float as threshold.
		let check =
			crate::mcp::runtime::skill::ActivateCheck::parse("semantic(deploy, 0.55)").expect("parse with threshold");
		match check {
			crate::mcp::runtime::skill::ActivateCheck::Semantic { phrase, threshold } => {
				assert_eq!(phrase, "deploy");
				assert!((threshold - 0.55).abs() < 1e-6);
			}
			other => panic!("expected Semantic variant, got {other:?}"),
		}
	}

	#[test]
	fn test_activate_check_semantic_parse_phrase_with_comma() {
		// `semantic(deploy, ship, release)` — last piece doesn't parse as
		// f32, so the whole arg is the phrase (commas preserved).
		let check = crate::mcp::runtime::skill::ActivateCheck::parse("semantic(deploy, ship, release)")
			.expect("parse phrase with commas");
		match check {
			crate::mcp::runtime::skill::ActivateCheck::Semantic { phrase, threshold } => {
				assert_eq!(phrase, "deploy, ship, release");
				assert!((threshold - crate::mcp::runtime::skill::SEMANTIC_DEFAULT_THRESHOLD).abs() < 1e-6);
			}
			other => panic!("expected Semantic variant, got {other:?}"),
		}
	}

	#[test]
	fn test_activate_check_semantic_parse_empty_rejects() {
		// Empty phrase is invalid; parser returns None.
		assert!(crate::mcp::runtime::skill::ActivateCheck::parse("semantic()").is_none());
		assert!(crate::mcp::runtime::skill::ActivateCheck::parse("semantic(   )").is_none());
		assert!(crate::mcp::runtime::skill::ActivateCheck::parse("semantic(, 0.5)").is_none());
	}

	#[test]
	fn test_activate_check_semantic_display_round_trip() {
		// Default-threshold renders as `semantic(phrase)`.
		let default_t = crate::mcp::runtime::skill::SEMANTIC_DEFAULT_THRESHOLD;
		let check = crate::mcp::runtime::skill::ActivateCheck::Semantic {
			phrase: "deploy".into(),
			threshold: default_t,
		};
		assert_eq!(check.to_string(), "semantic(deploy)");

		// Explicit threshold renders as `semantic(phrase, X)`.
		let check = crate::mcp::runtime::skill::ActivateCheck::Semantic {
			phrase: "deploy".into(),
			threshold: 0.6,
		};
		assert_eq!(check.to_string(), "semantic(deploy, 0.6)");
	}

	#[test]
	fn test_activate_check_semantic_matches_via_precomputed_scores() {
		use std::collections::HashMap;
		let check = crate::mcp::runtime::skill::ActivateCheck::Semantic {
			phrase: "deploying to production".into(),
			threshold: 0.45,
		};
		// Precomputed cosine above threshold → match.
		let mut scores = HashMap::new();
		scores.insert("deploying to production".to_string(), 0.6_f32);
		assert!(check.matches("any", std::path::Path::new("."), "", Some(&scores)));

		// Below threshold → no match.
		scores.insert("deploying to production".to_string(), 0.3_f32);
		assert!(!check.matches("any", std::path::Path::new("."), "", Some(&scores)));
	}

	#[test]
	fn test_activate_check_semantic_silent_false_without_context() {
		// When precomputed scores are unavailable (model not ready, etc.),
		// the semantic check evaluates to false rather than panicking — so
		// other checks in the same DNF group can still fire.
		let check = crate::mcp::runtime::skill::ActivateCheck::Semantic {
			phrase: "deploying to production".into(),
			threshold: 0.45,
		};
		assert!(!check.matches("any", std::path::Path::new("."), "", None));
	}

	#[test]
	fn test_activate_check_semantic_missing_phrase_in_scores_fails() {
		use std::collections::HashMap;
		// Score map exists but doesn't contain the phrase — fall through to false.
		let check = crate::mcp::runtime::skill::ActivateCheck::Semantic {
			phrase: "deploying to production".into(),
			threshold: 0.45,
		};
		let mut scores = HashMap::new();
		scores.insert("something else".to_string(), 0.99_f32);
		assert!(!check.matches("any", std::path::Path::new("."), "", Some(&scores)));
	}

	// ---------------------------------------------------------------------------
	// activate/validate script discovery
	// ---------------------------------------------------------------------------

	#[test]
	fn test_has_activate_script() {
		let dir = tempfile::tempdir().unwrap();
		assert!(!has_activate_script(dir.path()));
		fs::write(dir.path().join("activate"), "#!/bin/bash\nexit 0").unwrap();
		assert!(has_activate_script(dir.path()));
	}

	#[test]
	fn test_has_validate_script() {
		let dir = tempfile::tempdir().unwrap();
		assert!(!has_validate_script(dir.path()));
		fs::write(dir.path().join("validate"), "#!/bin/bash\nexit 0").unwrap();
		assert!(has_validate_script(dir.path()));
	}

	// ---------------------------------------------------------------------------
	// build_resource_catalog
	// ---------------------------------------------------------------------------

	#[test]
	fn test_build_resource_catalog_empty_dir() {
		let dir = tempfile::tempdir().unwrap();
		let result = build_resource_catalog(dir.path(), false);
		assert!(result.is_empty(), "no subdirs → empty catalog");
	}

	#[test]
	fn test_build_resource_catalog_no_known_subdirs() {
		let dir = tempfile::tempdir().unwrap();
		fs::create_dir(dir.path().join("other")).unwrap();
		fs::write(dir.path().join("other/file.txt"), "content").unwrap();
		let result = build_resource_catalog(dir.path(), false);
		assert!(result.is_empty(), "unknown subdir → not included");
	}

	#[test]
	fn test_build_resource_catalog_scripts_only() {
		let dir = tempfile::tempdir().unwrap();
		let scripts = dir.path().join("scripts");
		fs::create_dir(&scripts).unwrap();
		fs::write(scripts.join("deploy.sh"), "#!/bin/bash\necho hi").unwrap();

		let result = build_resource_catalog(dir.path(), false);
		assert!(result.contains("**scripts/**"));
		assert!(result.contains("deploy.sh"));
		assert!(result.contains(&scripts.join("deploy.sh").display().to_string()));
		assert!(!result.contains("**references/**"));
		assert!(!result.contains("**assets/**"));
	}

	#[test]
	fn test_build_resource_catalog_all_subdirs() {
		let dir = tempfile::tempdir().unwrap();

		let scripts = dir.path().join("scripts");
		fs::create_dir(&scripts).unwrap();
		fs::write(scripts.join("run.sh"), "#!/bin/bash").unwrap();

		let refs = dir.path().join("references");
		fs::create_dir(&refs).unwrap();
		fs::write(refs.join("guide.md"), "# Guide").unwrap();

		let assets = dir.path().join("assets");
		fs::create_dir(&assets).unwrap();
		fs::write(assets.join("template.json"), "{}").unwrap();

		let result = build_resource_catalog(dir.path(), false);
		assert!(result.contains("**scripts/**"));
		assert!(result.contains("run.sh"));
		assert!(result.contains("**references/**"));
		assert!(result.contains("guide.md"));
		assert!(result.contains("**assets/**"));
		assert!(result.contains("template.json"));
	}

	#[test]
	fn test_build_resource_catalog_empty_subdir_skipped() {
		let dir = tempfile::tempdir().unwrap();
		// scripts exists but is empty — should not appear in output
		fs::create_dir(dir.path().join("scripts")).unwrap();
		// references has a file
		let refs = dir.path().join("references");
		fs::create_dir(&refs).unwrap();
		fs::write(refs.join("note.md"), "note").unwrap();

		let result = build_resource_catalog(dir.path(), false);
		assert!(!result.contains("**scripts/**"), "empty scripts/ should be skipped");
		assert!(result.contains("**references/**"));
	}

	#[test]
	fn test_build_resource_catalog_sorted_entries() {
		let dir = tempfile::tempdir().unwrap();
		let scripts = dir.path().join("scripts");
		fs::create_dir(&scripts).unwrap();
		fs::write(scripts.join("z_last.sh"), "").unwrap();
		fs::write(scripts.join("a_first.sh"), "").unwrap();
		fs::write(scripts.join("m_middle.sh"), "").unwrap();

		let result = build_resource_catalog(dir.path(), false);
		let pos_a = result.find("a_first.sh").unwrap();
		let pos_m = result.find("m_middle.sh").unwrap();
		let pos_z = result.find("z_last.sh").unwrap();
		assert!(
			pos_a < pos_m && pos_m < pos_z,
			"entries should be sorted alphabetically"
		);
	}

	#[test]
	fn test_build_resource_catalog_subdirs_not_listed_as_files() {
		let dir = tempfile::tempdir().unwrap();
		let scripts = dir.path().join("scripts");
		fs::create_dir(&scripts).unwrap();
		// A nested directory inside scripts — should be ignored (not a file)
		fs::create_dir(scripts.join("nested")).unwrap();
		fs::write(scripts.join("real.sh"), "").unwrap();

		let result = build_resource_catalog(dir.path(), false);
		assert!(result.contains("real.sh"));
		assert!(
			!result.contains("nested"),
			"subdirectories should not appear as entries"
		);
	}

	#[test]
	fn test_build_resource_catalog_header_format() {
		let dir = tempfile::tempdir().unwrap();
		let refs = dir.path().join("references");
		fs::create_dir(&refs).unwrap();
		fs::write(refs.join("doc.md"), "content").unwrap();

		let result = build_resource_catalog(dir.path(), false);
		assert!(result.starts_with("\n\n## Skill Resources\n\n"));
	}

	// ---------------------------------------------------------------------------
	// ActivateCheck::matches — filesystem, env, and regex checks
	// ---------------------------------------------------------------------------

	use crate::mcp::runtime::skill::{migrate_legacy_global_skills, universal_skill_dirs, ActivateCheck};
	use crate::session::chat::test_support::EnvGuard;

	#[test]
	fn test_activate_check_grep_matches() {
		let dir = tempfile::tempdir().unwrap();
		fs::write(dir.path().join("main.rs"), "fn main() { println_body() }").unwrap();
		fs::write(dir.path().join("Cargo.toml"), "[package]").unwrap();

		let check = ActivateCheck::Grep {
			pattern: "fn main".to_string(),
			path: None,
		};
		assert!(check.matches("", dir.path(), "", None));

		// Path filter narrows the search to matching file names.
		let check = ActivateCheck::Grep {
			pattern: "fn main".to_string(),
			path: Some("*.rs".to_string()),
		};
		assert!(check.matches("", dir.path(), "", None));
		let check = ActivateCheck::Grep {
			pattern: "fn main".to_string(),
			path: Some("*.toml".to_string()),
		};
		assert!(!check.matches("", dir.path(), "", None));

		// No hit anywhere.
		let check = ActivateCheck::Grep {
			pattern: "no_such_symbol_xyz".to_string(),
			path: None,
		};
		assert!(!check.matches("", dir.path(), "", None));

		// Invalid regex falls back to literal substring search (no panic). The
		// literal must also be absent from the fixture files, otherwise the
		// fallback match finds it.
		let check = ActivateCheck::Grep {
			pattern: "no_such_literal_(".to_string(),
			path: None,
		};
		assert!(!check.matches("", dir.path(), "", None));
	}

	#[test]
	#[serial_test::serial]
	fn test_activate_check_env_matches() {
		let _env = EnvGuard::new(&["SKILLTEST_ENV_VAR"]);

		let check = ActivateCheck::Env {
			var: "SKILLTEST_ENV_VAR".to_string(),
			value: None,
		};
		std::env::remove_var("SKILLTEST_ENV_VAR");
		assert!(!check.matches("", std::path::Path::new("."), "", None));

		std::env::set_var("SKILLTEST_ENV_VAR", "");
		assert!(
			!check.matches("", std::path::Path::new("."), "", None),
			"empty value must not match"
		);

		std::env::set_var("SKILLTEST_ENV_VAR", "hello");
		assert!(check.matches("", std::path::Path::new("."), "", None));

		// Value-pinned variant: equality, not presence.
		let check = ActivateCheck::Env {
			var: "SKILLTEST_ENV_VAR".to_string(),
			value: Some("hello".to_string()),
		};
		assert!(check.matches("", std::path::Path::new("."), "", None));
		let check = ActivateCheck::Env {
			var: "SKILLTEST_ENV_VAR".to_string(),
			value: Some("other".to_string()),
		};
		assert!(!check.matches("", std::path::Path::new("."), "", None));
	}

	#[test]
	fn test_activate_check_match_regex() {
		let check = ActivateCheck::Match(r"\bdeploy\b".to_string());
		assert!(check.matches("please deploy now", std::path::Path::new("."), "", None));
		assert!(!check.matches("deployment soon", std::path::Path::new("."), "", None));

		// Invalid regex evaluates to false, never panics.
		let check = ActivateCheck::Match("[invalid".to_string());
		assert!(!check.matches("anything", std::path::Path::new("."), "", None));
	}

	#[test]
	fn test_activate_check_file_glob() {
		let dir = tempfile::tempdir().unwrap();
		fs::write(dir.path().join("Cargo.toml"), "[package]").unwrap();

		let check = ActivateCheck::File("*.toml".to_string());
		assert!(check.matches("", dir.path(), "", None));
		let check = ActivateCheck::File("*.md".to_string());
		assert!(!check.matches("", dir.path(), "", None));
	}

	#[test]
	fn test_universal_skill_dirs_includes_project_directory() {
		let workdir = tempfile::tempdir().unwrap();
		let project = workdir.path().join(".agents/skills");
		assert!(!universal_skill_dirs(workdir.path()).contains(&project));

		fs::create_dir_all(&project).unwrap();
		assert_eq!(universal_skill_dirs(workdir.path()).first(), Some(&project));
	}

	#[test]
	fn test_migrate_legacy_global_skills_moves_entries_and_removes_legacy_directory() {
		let home = tempfile::tempdir().unwrap();
		let legacy = home.path().join(".config/agents/skills");
		let global = home.path().join(".agents/skills");
		for name in ["first-skill", "second-skill"] {
			let skill = legacy.join(name);
			fs::create_dir_all(&skill).unwrap();
			fs::write(skill.join("SKILL.md"), name).unwrap();
		}

		migrate_legacy_global_skills(home.path());

		for name in ["first-skill", "second-skill"] {
			assert_eq!(fs::read_to_string(global.join(name).join("SKILL.md")).unwrap(), name);
		}
		assert!(!legacy.exists());
		assert!(legacy.parent().unwrap().is_dir());
	}

	#[test]
	fn test_migrate_legacy_global_skills_keeps_conflicting_entry() {
		let home = tempfile::tempdir().unwrap();
		let legacy = home.path().join(".config/agents/skills");
		let global = home.path().join(".agents/skills");
		let legacy_skill = legacy.join("shared-skill");
		let global_skill = global.join("shared-skill");
		fs::create_dir_all(&legacy_skill).unwrap();
		fs::write(legacy_skill.join("SKILL.md"), "legacy").unwrap();
		fs::create_dir_all(&global_skill).unwrap();
		fs::create_dir_all(legacy.join("unique-skill")).unwrap();

		migrate_legacy_global_skills(home.path());

		assert_eq!(fs::read_to_string(legacy_skill.join("SKILL.md")).unwrap(), "legacy");
		assert_eq!(fs::read_dir(&global_skill).unwrap().count(), 0);
		assert!(global.join("unique-skill").is_dir());
		assert!(!legacy.join("unique-skill").exists());
	}

	#[test]
	fn test_migrate_legacy_global_skills_without_legacy_directory() {
		let home = tempfile::tempdir().unwrap();

		migrate_legacy_global_skills(home.path());

		assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
	}

	#[test]
	fn test_migrate_legacy_global_skills_gives_up_when_global_directory_cannot_be_created() {
		let home = tempfile::tempdir().unwrap();
		let legacy = home.path().join(".config/agents/skills");
		let legacy_skill = legacy.join("kept-skill");
		fs::create_dir_all(&legacy_skill).unwrap();
		fs::write(legacy_skill.join("SKILL.md"), "legacy").unwrap();
		// A regular file where `.agents` must be a directory makes creating the
		// global skills directory fail, so the migration has to give up before
		// moving anything.
		fs::write(home.path().join(".agents"), "not a directory").unwrap();

		migrate_legacy_global_skills(home.path());

		assert_eq!(fs::read_to_string(legacy_skill.join("SKILL.md")).unwrap(), "legacy");
		assert!(home.path().join(".agents").is_file());
	}

	#[test]
	#[serial_test::serial]
	fn tap_lookup_and_listing_use_the_current_namespace_before_deduplicating() {
		use crate::mcp::runtime::skill::{find_all_skills_with_details, find_skill_by_name_pub};
		use crate::session::context::{cleanup_session, set_session_role, with_session_id_sync};

		let _data = SharedDataDir::new();
		let dir = _data.path();

		let tap = dir.join("taps/muvon/octomind-tap");
		let skill = |base: &str, dir: &str, name: &str, domains: &str, body: &str| {
			let path = tap.join(base).join(dir);
			fs::create_dir_all(&path).unwrap();
			fs::write(
				path.join("SKILL.md"),
				format!("---\nname: {name}\ndescription: Fixture\ndomains: {domains}\n---\n\n{body}\n"),
			)
			.unwrap();
		};
		skill("agents/alpha/skills", "skilltest-dup", "skilltest-dup", "*", "ALPHA");
		skill(
			"agents/doctor/skills",
			"skilltest-dup",
			"skilltest-dup",
			"writer",
			"DOCTOR",
		);
		skill(
			"agents/doctor/skills",
			"skilltest-exclusive",
			"skilltest-exclusive",
			"*",
			"EXCLUSIVE",
		);
		skill(
			"agents/doctor/skills",
			"skilltest-mismatch",
			"skilltest-other-name",
			"*",
			"BAD",
		);
		skill("skills", "skilltest-old-root", "skilltest-old-root", "*", "LEGACY");
		fs::write(tap.join("agents/alpha/default.toml"), "").unwrap();
		fs::write(tap.join("agents/doctor/blood.toml"), "").unwrap();

		for (role, expected) in [
			(Some("alpha"), Some("ALPHA")),
			(Some("doctor:blood"), Some("DOCTOR")),
			(Some("doctor"), Some("DOCTOR")),
			(Some("writer"), None),
			(None, None),
		] {
			let sid = "__skilltest_dup".to_string();
			if let Some(role) = role {
				set_session_role(&sid, role);
			}
			with_session_id_sync(sid.clone(), || {
				let found = find_skill_by_name_pub("skilltest-dup");
				assert_eq!(
					found
						.as_ref()
						.map(|(_, _, body)| body.trim_end().lines().last().unwrap()),
					expected
				);
				// Own and non-tap skills by bare name; every other namespace's by its reference.
				let names: Vec<_> = find_all_skills_with_details()
					.into_iter()
					.map(|entry| entry.reference)
					.filter(|name| name.contains("skilltest-"))
					.collect();
				let expected_names = match expected {
					Some("DOCTOR") => &["skilltest-dup", "skilltest-exclusive", "alpha/skilltest-dup"][..],
					Some(_) => &["skilltest-dup", "doctor/skilltest-dup", "doctor/skilltest-exclusive"][..],
					None => &[
						"alpha/skilltest-dup",
						"doctor/skilltest-dup",
						"doctor/skilltest-exclusive",
					][..],
				};
				assert_eq!(names, expected_names, "{role:?}");
				assert_eq!(
					find_skill_by_name_pub("skilltest-exclusive").is_some(),
					expected == Some("DOCTOR")
				);
				for name in ["skilltest-old-root", "skilltest-mismatch", "skilltest-other-name"] {
					assert!(find_skill_by_name_pub(name).is_none(), "{name}");
				}
				if let Some((meta, _, _)) = found {
					assert_eq!(meta.domains, [role.unwrap().split(':').next().unwrap()]);
				}
			});
			cleanup_session(&sid);
		}
	}

	#[test]
	fn test_parse_check_rejects_malformed_parens() {
		use crate::mcp::runtime::skill::ActivateCheck;
		// Close paren before the open paren: not a check.
		assert!(ActivateCheck::parse(")file(").is_none());
		// No parens at all.
		assert!(ActivateCheck::parse("file").is_none());
	}

	#[test]
	fn test_parse_grep_without_path() {
		use crate::mcp::runtime::skill::ActivateCheck;
		assert!(matches!(
			ActivateCheck::parse("grep(fn main)"),
			Some(ActivateCheck::Grep {
				pattern,
				path: None,
			}) if pattern == "fn main"
		));
	}

	#[test]
	fn test_display_renders_all_check_variants() {
		use crate::mcp::runtime::skill::ActivateCheck;
		assert_eq!(
			ActivateCheck::Grep {
				pattern: "fn main".to_string(),
				path: Some("*.rs".to_string()),
			}
			.to_string(),
			"grep(fn main, *.rs)"
		);
		assert_eq!(
			ActivateCheck::Grep {
				pattern: "fn main".to_string(),
				path: None,
			}
			.to_string(),
			"grep(fn main)"
		);
		assert_eq!(
			ActivateCheck::Env {
				var: "KEY".to_string(),
				value: Some("val".to_string()),
			}
			.to_string(),
			"env(KEY=val)"
		);
		assert_eq!(
			ActivateCheck::Env {
				var: "KEY".to_string(),
				value: None,
			}
			.to_string(),
			"env(KEY)"
		);
		assert_eq!(
			ActivateCheck::Match(r"\bdeploy\b".to_string()).to_string(),
			r"match(\bdeploy\b)"
		);
		assert_eq!(ActivateCheck::Bin("cargo".to_string()).to_string(), "bin(cargo)");
		assert_eq!(
			ActivateCheck::Session("octomind".to_string()).to_string(),
			"session(octomind)"
		);
		assert_eq!(ActivateCheck::Workdir("rust".to_string()).to_string(), "workdir(rust)");
	}

	#[test]
	fn test_grep_workdir_path_filter() {
		use crate::mcp::runtime::skill::ActivateCheck;
		let dir = tempfile::tempdir().unwrap();
		fs::write(dir.path().join("main.rs"), "fn main() {}").unwrap();
		fs::write(dir.path().join("notes.md"), "fn main mentioned in notes").unwrap();

		// grep_workdir is exercised through the Grep check's matcher: the
		// path filter must restrict the search and a miss must fall through
		// to the final `false`.
		let rs_only = ActivateCheck::Grep {
			pattern: "fn main".to_string(),
			path: Some("*.rs".to_string()),
		};
		let toml_only = ActivateCheck::Grep {
			pattern: "fn main".to_string(),
			path: Some("*.toml".to_string()),
		};
		let everywhere = ActivateCheck::Grep {
			pattern: "fn main".to_string(),
			path: None,
		};
		let nowhere = ActivateCheck::Grep {
			pattern: "no_such_symbol_anywhere".to_string(),
			path: None,
		};
		assert!(rs_only.matches("", dir.path(), "", None));
		assert!(!toml_only.matches("", dir.path(), "", None));
		assert!(everywhere.matches("", dir.path(), "", None));
		assert!(!nowhere.matches("", dir.path(), "", None));
	}

	#[test]
	fn test_parse_skill_meta_rules_skips_non_check_lines() {
		let content = "---\nname: s\ndescription: d\nunknown-key: ignored\nrules:\n  # a comment line, not a check\n  - content(rust)\n---\nbody\n";
		let meta = parse_skill_meta(content).expect("should parse");
		assert_eq!(meta.rules.len(), 1, "{:?}", meta.rules);
		assert_eq!(
			crate::mcp::runtime::skill::ActivateCheck::Content("rust".to_string()).to_string(),
			meta.rules[0][0].to_string()
		);
	}

	// unix-only: on Windows dirs::home_dir() uses the Known Folder API and
	// cannot be redirected via HOME/USERPROFILE.
	#[cfg(unix)]
	#[test]
	#[serial_test::serial]
	fn test_universal_skill_dirs_project_before_global() {
		let _env = EnvGuard::new(&["HOME"]);
		let home = tempfile::tempdir().unwrap();
		std::env::set_var("HOME", home.path());

		let workdir = tempfile::tempdir().unwrap();
		assert!(universal_skill_dirs(workdir.path()).is_empty());

		let project = workdir.path().join(".agents/skills");
		fs::create_dir_all(&project).unwrap();
		assert_eq!(universal_skill_dirs(workdir.path()), vec![project.clone()]);

		let global = home.path().join(".agents/skills");
		fs::create_dir_all(&global).unwrap();
		assert_eq!(universal_skill_dirs(workdir.path()), vec![project, global]);
	}

	#[tokio::test]
	#[serial_test::serial]
	async fn test_find_all_skills_dedupes_tap_over_project() {
		let data = SharedDataDir::new();

		let tap = data.path().join("taps").join("muvon").join("octomind-tap");
		fs::create_dir_all(tap.join("agents/doctor/skills/skilltest-dup")).unwrap();
		fs::write(tap.join("agents/doctor/default.toml"), "").unwrap();
		fs::write(
			tap.join("agents/doctor/skills/skilltest-dup").join("SKILL.md"),
			"---\nname: skilltest-dup\ndescription: Tap copy\n---\n\nTAP-COPY\n",
		)
		.unwrap();

		let sid = "__skilltests_dedup".to_string();
		let project = tempfile::tempdir().unwrap();
		fs::create_dir_all(project.path().join(".agents/skills/skilltest-dup")).unwrap();
		fs::write(
			project.path().join(".agents/skills/skilltest-dup/SKILL.md"),
			"---\nname: skilltest-dup\ndescription: Project copy\n---\n\nPROJECT-COPY\n",
		)
		.unwrap();

		crate::session::context::with_session_id(sid.clone(), async {
			crate::session::context::set_session_workdir(&sid, project.path().to_path_buf());

			crate::session::context::set_session_role(&sid, "doctor");
			let found = crate::mcp::runtime::skill::find_all_skills_with_details();
			let hits: Vec<&std::path::PathBuf> = found
				.iter()
				.filter(|entry| entry.reference == "skilltest-dup")
				.map(|entry| &entry.dir)
				.collect();
			assert_eq!(hits.len(), 1, "tap copy must win over the project copy");
			assert!(hits[0].starts_with(&tap), "expected the tap copy, got {:?}", hits[0]);

			crate::session::context::set_session_role(&sid, "writer");
			let found = crate::mcp::runtime::skill::find_skill_by_name_pub("skilltest-dup").unwrap();
			assert!(
				found.2.contains("PROJECT-COPY"),
				"foreign tap skill cannot shadow the project"
			);
		})
		.await;
		crate::session::context::cleanup_session(&sid);
	}
}

#[test]
fn skill_instruction_body_keeps_its_unnumbered_rendering() {
	let source = "---\nname: rules\ndescription: Conventions\n---\n\n# Rules\n  preserve indentation\n";
	assert_eq!(
		crate::mcp::runtime::skill::strip_frontmatter(source),
		"# Rules\n  preserve indentation\n"
	);
}

#[test]
fn qualified_reference_is_two_validated_names_never_a_path() {
	use crate::mcp::runtime::skill::qualified_skill_reference;

	assert_eq!(qualified_skill_reference("writer/xnotes"), Some(("writer", "xnotes")));
	assert_eq!(
		qualified_skill_reference("writer/2024-review"),
		Some(("writer", "2024-review"))
	);
	assert_eq!(qualified_skill_reference("xnotes"), None);
	for bad in [
		"../xnotes",
		"writer/../xnotes",
		"writer/",
		"/xnotes",
		"writer/xnotes/extra",
		"Writer/xnotes",
		"writer/Xnotes",
		"writer/-x",
		"writer/x-",
		"writer/x y",
		"writer/../",
	] {
		assert_eq!(qualified_skill_reference(bad), None, "{bad}");
	}
	let long = format!("writer/{}", "x".repeat(65));
	assert_eq!(
		qualified_skill_reference(&long),
		None,
		"a name is at most 64 characters"
	);
}

// ---------------------------------------------------------------------------
// Namespace change
// ---------------------------------------------------------------------------

/// `reinitialize_for_role` revokes and retires with the destination namespace. A skill
/// browsed under another namespace's reference is active as `<namespace>/<name>`; once
/// that namespace is the session's own, `list`, `use` and `forget` know it by its bare
/// name only, so the qualified key and body go with the change instead of converting.
#[tokio::test]
async fn a_namespace_change_retires_a_reference_loaded_skill_even_into_its_owner() {
	use crate::mcp::runtime::skill::{retire_tap_skill_bodies, revoke_tap_skills_except};
	use crate::session::context::{cleanup_session, has_active_skill, register_active_skill, with_session_id};

	let sid = "__skilltest_switch_into_owner".to_string();
	with_session_id(sid.clone(), async {
		register_active_skill(&sid, "y", Some("developer"));
		register_active_skill(&sid, "reviewer/z", Some("reviewer"));
		register_active_skill(&sid, "writer/x", Some("writer"));
		// A bare skill the destination namespace owns is the regular case the helpers keep.
		register_active_skill(&sid, "own-w", Some("writer"));
	})
	.await;

	let body = |name: &str, owner: &str, text: &str| crate::session::Message {
		role: "user".into(),
		content: format!("<skill name=\"{name}\" tap_namespace=\"{owner}\">\n{text}\n</skill>"),
		..Default::default()
	};
	let mut messages = [
		body("writer/x", "writer", "WRITER-X"),
		body("reviewer/z", "reviewer", "REVIEWER-Z"),
		body("y", "developer", "DEV-Y"),
		body("own-w", "writer", "OWN-W"),
	];

	with_session_id(sid.clone(), async {
		revoke_tap_skills_except(&sid, Some("writer"));
		assert!(
			!has_active_skill(&sid, "writer/x"),
			"the reference goes with the change"
		);
		assert!(!has_active_skill(&sid, "reviewer/z"));
		assert!(!has_active_skill(&sid, "y"));
		assert!(has_active_skill(&sid, "own-w"), "a bare skill of the destination stays");
	})
	.await;
	retire_tap_skill_bodies(&mut messages, Some("writer"));
	for retired in &messages[..3] {
		assert!(retired.content.contains("no longer active"), "{}", retired.content);
	}
	assert!(messages[3].content.contains("OWN-W"), "{}", messages[3].content);

	cleanup_session(&sid);
}

/// A TAP validator follow-up is an instruction like a skill body: retirement
/// replaces it with a note and drops the cache breakpoint, whatever
/// namespace is kept.
#[test]
fn a_validation_note_is_retired_unconditionally() {
	let mut messages = [
		crate::session::Message {
			role: "user".into(),
			content: "<validation skill=\"reviewer/check\">\nrun the checks\n</validation>".into(),
			cached: true,
			cache_ttl: Some("1h".to_string()),
			..Default::default()
		},
		crate::session::Message {
			role: "assistant".into(),
			content: "<validation skill=\"reviewer/check\">\nkeep me\n</validation>".into(),
			cached: true,
			..Default::default()
		},
	];

	crate::mcp::runtime::skill::retire_tap_skill_bodies(&mut messages, None);

	assert_eq!(
		messages[0].content,
		"<system-note>An earlier TAP skill validator is no longer active.</system-note>"
	);
	assert!(!messages[0].cached, "a retired body must not keep a cache marker");
	assert_eq!(messages[0].cache_ttl, None, "and must drop the TTL override");
	assert!(
		messages[1].content.contains("keep me"),
		"only user turns are instructions"
	);
}

/// A legacy skill body that names no source survives only when the same-named
/// local skill still exists under the working directory.
#[tokio::test]
#[serial_test::serial]
async fn a_legacy_skill_body_whose_skill_is_gone_is_retired() {
	// A temp home keeps the one-shot legacy-skill migration away from the real
	// ~/.agents/skills. Windows ignores HOME (Known Folder API); the unique
	// skill name keeps the lookup a miss there too.
	let _env = EnvGuard::new(&["HOME"]);
	let home = tempfile::tempdir().expect("home");
	std::env::set_var("HOME", home.path());
	let _data = crate::directories::test_support::SharedDataDir::new();
	let project = tempfile::tempdir().expect("project");
	std::fs::create_dir_all(project.path().join(".agents/skills")).expect("skills dir");
	let sid = "__skilltests_legacy_gone".to_string();

	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid, project.path().to_path_buf());
		let mut messages = [crate::session::Message {
			role: "user".into(),
			content: "<skill name=\"gone-skill-9c41\">\nOLD INSTRUCTIONS\n</skill>".into(),
			cached: true,
			..Default::default()
		}];

		crate::mcp::runtime::skill::retire_tap_skill_bodies(&mut messages, None);

		assert_eq!(
			messages[0].content,
			"<system-note>Earlier skill 'gone-skill-9c41' is no longer active; its instructions are not replayed.</system-note>"
		);
		assert!(!messages[0].cached, "a retired body must not keep a cache marker");
	})
	.await;

	crate::session::context::cleanup_session(&sid);
}

/// A body tagged with source local is positively identified: no lookup and no
/// rewrite, even when no skill of that name is installed here.
#[test]
fn a_locally_sourced_skill_body_is_left_alone() {
	let content = "<skill name=\"gone-skill-9c41\" source=\"local\">\nBODY\n</skill>";
	let mut messages = [crate::session::Message {
		role: "user".into(),
		content: content.into(),
		..Default::default()
	}];

	crate::mcp::runtime::skill::retire_tap_skill_bodies(&mut messages, None);

	assert_eq!(messages[0].content, content);
}

/// The legacy home/.config/agents/skills directory is folded into the shared
/// home/.agents/skills: a free name moves, and the emptied legacy directory
/// goes away.
#[test]
fn legacy_global_skills_are_moved_into_the_shared_directory() {
	let home = tempfile::tempdir().expect("home");
	let legacy = home.path().join(".config/agents/skills");
	let global = home.path().join(".agents/skills");
	std::fs::create_dir_all(legacy.join("moved-skill")).expect("legacy skill dir");
	std::fs::write(
		legacy.join("moved-skill/SKILL.md"),
		"---\nname: moved-skill\ndescription: Legacy\n---\n\nMOVED\n",
	)
	.expect("legacy skill file");

	crate::mcp::runtime::skill::migrate_legacy_global_skills(home.path());

	assert!(
		global.join("moved-skill/SKILL.md").is_file(),
		"a name nobody holds moves into the shared directory"
	);
	assert!(!legacy.exists(), "the emptied legacy directory is removed");
}

/// A legacy skill whose name the shared directory already holds stays where it
/// is: an empty shared directory is not replaced, so the legacy skill keeps its
/// body, and a legacy directory that still holds an entry is not removed.
#[test]
fn a_legacy_skill_whose_name_is_taken_stays_in_the_legacy_directory() {
	let home = tempfile::tempdir().expect("home");
	let legacy = home.path().join(".config/agents/skills");
	let global = home.path().join(".agents/skills");
	let body = "---\nname: kept-skill\ndescription: Legacy\n---\n\nLEGACY\n";
	std::fs::create_dir_all(global.join("kept-skill")).expect("shared skill dir");
	std::fs::create_dir_all(legacy.join("kept-skill")).expect("legacy skill dir");
	std::fs::write(legacy.join("kept-skill/SKILL.md"), body).expect("legacy skill file");

	crate::mcp::runtime::skill::migrate_legacy_global_skills(home.path());

	let mut shared = std::fs::read_dir(global.join("kept-skill")).expect("shared skill dir");
	assert!(
		shared.next().is_none(),
		"the shared directory is not replaced by the legacy skill"
	);
	assert_eq!(
		std::fs::read_to_string(legacy.join("kept-skill/SKILL.md")).expect("legacy file survives"),
		body,
		"the legacy skill keeps its own body"
	);
	assert!(
		legacy.exists(),
		"a legacy directory that still holds an entry is not removed"
	);
}

/// Puts the thread-local session working directory back when the test ends, so a
/// failing assertion cannot leave later tests reading a deleted tempdir.
#[cfg(unix)]
struct ThreadWorkdirGuard(std::path::PathBuf);

#[cfg(unix)]
impl ThreadWorkdirGuard {
	fn set(path: &std::path::Path) -> Self {
		let previous = std::env::current_dir().expect("current dir");
		crate::mcp::set_session_working_directory(path.to_path_buf());
		Self(previous)
	}
}

#[cfg(unix)]
impl Drop for ThreadWorkdirGuard {
	fn drop(&mut self) {
		crate::mcp::set_session_working_directory(self.0.clone());
	}
}

/// Listing and name lookup see the project's skills and skip everything in the
/// directory that is not a skill, while a path-shaped name resolves to nothing.
#[cfg(unix)]
#[test]
#[serial_test::serial]
fn a_project_skill_is_listed_and_found_by_name_never_by_path() {
	// unix-only: dirs::home_dir() reads HOME here; on Windows it uses the Known
	// Folder API, so the developer's real ~/.agents/skills could add entries.
	let _env = EnvGuard::new(&["HOME"]);
	let home = tempfile::tempdir().expect("home");
	std::env::set_var("HOME", home.path());
	let _data = crate::directories::test_support::SharedDataDir::new();
	let project = tempfile::tempdir().expect("project");
	let skills = project.path().join(".agents/skills");
	std::fs::create_dir_all(skills.join("alpha-skill")).expect("skill dir");
	std::fs::write(
		skills.join("alpha-skill/SKILL.md"),
		"---\nname: alpha-skill\ndescription: Alpha\n---\n\nALPHA BODY\n",
	)
	.expect("skill file");
	std::fs::write(skills.join("plain-file"), "not a directory").expect("plain file");
	std::fs::create_dir_all(skills.join("no-manifest")).expect("dir without SKILL.md");
	std::fs::create_dir_all(skills.join("bad-manifest")).expect("dir with a broken manifest");
	std::fs::write(skills.join("bad-manifest/SKILL.md"), "garbage\n").expect("broken manifest");

	let _workdir = ThreadWorkdirGuard::set(project.path());

	let listed: Vec<String> = crate::mcp::runtime::skill::find_all_skills_with_details()
		.into_iter()
		.map(|entry| entry.reference)
		.collect();
	assert_eq!(listed, ["alpha-skill"], "only the readable, named skill is listed");

	let found = crate::mcp::runtime::skill::find_skill_by_name_pub("alpha-skill").expect("found by name");
	assert!(found.2.contains("ALPHA BODY"), "the body comes back: {}", found.2);
	assert!(
		crate::mcp::runtime::skill::find_skill_by_name_pub("../alpha-skill").is_none(),
		"a name is one path component"
	);
	assert!(crate::mcp::runtime::skill::find_skill_by_name_pub("skills/alpha-skill").is_none());
}

// ---------------------------------------------------------------------------
// Legacy global-skill migration, frontmatter parsing, and body retirement.
// ---------------------------------------------------------------------------

/// A legacy path the process cannot read (a symlink loop) stops the migration
/// before the shared directory is created: nothing is half-migrated. Fails if
/// `migrate_legacy_global_skills` creates `~/.agents` for a legacy path it
/// cannot read (skill.rs:639-646).
// Unix only: the fixture needs std::os::unix::fs::symlink.
#[cfg(unix)]
#[test]
fn a_legacy_skills_path_that_cannot_be_read_stops_the_migration() {
	let home = tempfile::tempdir().expect("home");
	let agents = home.path().join(".config/agents");
	std::fs::create_dir_all(&agents).expect("agents dir");
	std::os::unix::fs::symlink("skills", agents.join("skills")).expect("symlink loop");

	crate::mcp::runtime::skill::migrate_legacy_global_skills(home.path());

	assert!(
		agents.join("skills").symlink_metadata().is_ok(),
		"the unreadable path is left exactly as it was"
	);
	assert!(
		!home.path().join(".agents").exists(),
		"the shared directory is not created when the legacy path cannot be read"
	);
}

/// A legacy path that is a symlink to a directory still has its entries migrated,
/// but the link itself is kept: `rmdir` does not follow it. Fails if the
/// migration stops moving entries behind a link (skill.rs:684-693) or starts
/// removing the link (694-698).
// Unix only: the fixture needs std::os::unix::fs::symlink.
#[cfg(unix)]
#[tokio::test]
#[serial_test::serial]
async fn a_symlinked_legacy_skills_path_migrates_its_entries_and_keeps_the_link() {
	let home = tempfile::tempdir().expect("home");
	let target = home.path().join(".config/legacy-target");
	std::fs::create_dir_all(target.join("moved-skill")).expect("legacy skill dir");
	std::fs::write(
		target.join("moved-skill/SKILL.md"),
		"---\nname: moved-skill\ndescription: Legacy\n---\n\nMOVED\n",
	)
	.expect("legacy skill file");
	std::fs::create_dir_all(home.path().join(".config/agents")).expect("agents dir");
	std::os::unix::fs::symlink("../legacy-target", home.path().join(".config/agents/skills")).expect("symlink");

	let sid = "__skilltests_legacy_symlink".to_string();
	let _session = SessionScopeGuard(sid.clone());
	// The info logs the migration emits need a thread config to read.
	crate::session::context::set_session_config(
		&sid,
		&toml::from_str(include_str!("../../../config-templates/default.toml")).expect("parse default config template"),
	);
	crate::session::context::with_session_id(sid.clone(), async {
		crate::mcp::runtime::skill::migrate_legacy_global_skills(home.path());
	})
	.await;

	assert!(
		home.path().join(".agents/skills/moved-skill/SKILL.md").is_file(),
		"the entry behind the link still migrates"
	);
	assert!(
		home.path().join(".config/agents/skills").symlink_metadata().is_ok(),
		"the link itself is not removed"
	);
	assert!(target.is_dir(), "and its target survives");
}

/// A frontmatter line that carries no colon is skipped: one stray line does not
/// invalidate a skill. Fails if the parser stops skipping such a line
/// (skill.rs:482-509).
#[test]
fn a_frontmatter_line_without_a_colon_is_skipped() {
	let content = "---\nname: colonless\ndescription: Has a stray line\njust-a-word\n---\n\nBODY\n";

	let meta =
		crate::mcp::runtime::skill::parse_skill_meta(content).expect("a stray line does not invalidate the skill");

	assert_eq!(meta.name, "colonless");
	assert_eq!(meta.description, "Has a stray line");
}

/// A legacy body that is the installed skill in its own rendering is positively
/// identified and kept; one that is not is retired, and a message that names no
/// skill is left alone. Fails if the positive-identification check at
/// skill.rs:1106-1111 or the name extraction at 1089-1091 changes.
#[tokio::test]
#[serial_test::serial]
async fn a_legacy_body_identical_to_the_installed_skill_is_kept_and_a_changed_one_is_retired() {
	let project = tempfile::tempdir().expect("project");
	let skill_dir = project.path().join(".agents/skills/kept-legacy-4f2a");
	std::fs::create_dir_all(&skill_dir).expect("skill dir");
	let content = "---\nname: kept-legacy-4f2a\ndescription: Legacy body\n---\n\nLEGACY-BODY\n";
	std::fs::write(skill_dir.join("SKILL.md"), content).expect("SKILL.md");

	let sid = "__skilltests_legacy_kept".to_string();
	let _session = SessionScopeGuard(sid.clone());
	crate::session::context::with_session_id(sid.clone(), async {
		crate::session::context::set_session_workdir(&sid, project.path().to_path_buf());

		let body = crate::mcp::runtime::skill::strip_frontmatter(content);
		let resources = crate::mcp::runtime::skill::build_resource_catalog(&skill_dir, false);
		let identical = format!("<skill name=\"kept-legacy-4f2a\">\n{body}{resources}\n</skill>");

		let mut messages = [
			crate::session::Message {
				role: "user".into(),
				content: identical.clone(),
				cached: true,
				..Default::default()
			},
			crate::session::Message {
				role: "user".into(),
				content: "<skill name=\"kept-legacy-4f2a\">\nSOMETHING ELSE\n</skill>".into(),
				cached: true,
				..Default::default()
			},
			crate::session::Message {
				role: "user".into(),
				content: "an ordinary user turn".into(),
				cached: true,
				..Default::default()
			},
		];

		crate::mcp::runtime::skill::retire_tap_skill_bodies(&mut messages, None);

		assert_eq!(
			messages[0].content, identical,
			"a body that is the installed skill in its own rendering is positively identified"
		);
		assert!(
			messages[1].content.contains("no longer active"),
			"a body that is not that rendering is retired: {}",
			messages[1].content
		);
		assert_eq!(
			messages[2].content, "an ordinary user turn",
			"a message that names no skill is left alone"
		);
	})
	.await;
}

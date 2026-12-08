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

#[test]
fn split_tap_id_accepts_owner_name() {
	assert_eq!(split_tap_id("acme/team").unwrap(), ("acme", "team"));
}

#[test]
fn split_tap_id_rejects_bad_shapes() {
	for bad in ["acme", "acme/", "/team", "a/b/c", ""] {
		assert!(split_tap_id(bad).is_err(), "should reject {:?}", bad);
	}
}

#[test]
fn parse_agent_name_accepts_a_namespace_name() {
	assert_eq!(parse_agent_name("legal").unwrap(), "legal");
	assert_eq!(parse_agent_name("legal-v2").unwrap(), "legal-v2");
}

#[test]
fn parse_agent_name_rejects_a_colon_because_the_starter_is_a_namespace() {
	let err = parse_agent_name("legal:chief").unwrap_err().to_string();
	assert!(err.contains("lowercase letters, digits and hyphens"), "{err}");
}

#[test]
fn parse_agent_name_rejects_names_a_tag_cannot_have() {
	for bad in ["", "Legal", "my_agent", "a b", "agent.v2", "2fast", "-dash"] {
		assert!(parse_agent_name(bad).is_err(), "should reject {:?}", bad);
	}
}

#[test]
fn build_tokens_defaults_the_agent_to_the_repo_name() {
	let tokens = build_tokens("acme", "team", None).unwrap();
	assert_eq!(tokens["__TAP_ID__"], "acme/team");
	assert_eq!(tokens["__TAP_OWNER__"], "acme");
	assert_eq!(tokens["__TAP_NAME__"], "team");
	assert_eq!(tokens["__TAP_REPOSITORY__"], "octomind-team");
	assert_eq!(tokens["__AGENT_NAME__"], "team");
	assert!(!tokens.contains_key("__AGENT_SPEC__"));
	assert_eq!(tokens["__YEAR__"].len(), 4);
}

#[test]
fn build_tokens_agent_names_the_starter_namespace() {
	let tokens = build_tokens("acme", "team", Some("legal")).unwrap();
	assert_eq!(tokens["__AGENT_NAME__"], "legal");
	assert!(build_tokens("acme", "team", Some("legal:contracts")).is_err());
}

#[test]
fn render_replaces_tokens_and_preserves_runtime_placeholders() {
	let tokens = build_tokens("acme", "team", None).unwrap();
	let out = render("run __AGENT_NAME__ in {{CWD}}", &tokens);
	assert_eq!(out, "run team in {{CWD}}");
}

#[test]
fn ensure_empty_dest_refuses_non_empty_dir() {
	let dir = tempfile::tempdir().unwrap();
	std::fs::write(dir.path().join("existing.txt"), "x").unwrap();
	assert!(ensure_empty_dest(dir.path()).is_err());
}

#[test]
fn ensure_empty_dest_accepts_missing_and_empty() {
	let dir = tempfile::tempdir().unwrap();
	assert!(ensure_empty_dest(dir.path()).is_ok());
	let missing = dir.path().join("new");
	assert!(ensure_empty_dest(&missing).is_ok());
	assert!(missing.is_dir());
}

#[test]
fn the_token_list_names_the_agent_by_name() {
	let tokens = build_tokens("acme", "team", None).unwrap();
	let mut names: Vec<&str> = tokens.keys().map(String::as_str).collect();
	names.sort_unstable();
	assert!(names.contains(&"__AGENT_NAME__"), "{names:?}");
	assert!(!names.iter().any(|name| name.contains("DOMAIN")), "{names:?}");
}

fn leftover_regex() -> Regex {
	Regex::new(TOKEN_PATTERN).unwrap()
}

#[test]
fn render_tree_renders_paths_and_contents() {
	let src = tempfile::tempdir().unwrap();
	let dest = tempfile::tempdir().unwrap();
	let agent_dir = src.path().join("agents").join("__AGENT_NAME__");
	std::fs::create_dir_all(&agent_dir).unwrap();
	std::fs::write(
		agent_dir.join("default.toml"),
		"# __TAP_ID__\nwelcome = \"ready in {{CWD}}\"\n",
	)
	.unwrap();

	let tokens = build_tokens("acme", "team", None).unwrap();
	render_tree(src.path(), dest.path(), &tokens, &leftover_regex()).unwrap();

	let rendered = dest.path().join("agents/team/default.toml");
	let content = std::fs::read_to_string(&rendered).unwrap();
	assert_eq!(content, "# acme/team\nwelcome = \"ready in {{CWD}}\"\n");
}

#[test]
fn render_tree_renders_the_agent_directory_with_its_owned_skills() {
	let src = tempfile::tempdir().unwrap();
	let dest = tempfile::tempdir().unwrap();
	let skill_dir = src.path().join("agents/__AGENT_NAME__/skills/__AGENT_NAME__-notes");
	std::fs::create_dir_all(&skill_dir).unwrap();
	std::fs::write(skill_dir.join("SKILL.md"), "name: __AGENT_NAME__-notes\n").unwrap();
	std::fs::write(src.path().join("agents/__AGENT_NAME__/default.toml"), "# __TAP_ID__\n").unwrap();

	let tokens = build_tokens("acme", "team", Some("legal")).unwrap();
	render_tree(src.path(), dest.path(), &tokens, &leftover_regex()).unwrap();

	assert!(dest.path().join("agents/legal/default.toml").is_file());
	assert_eq!(
		std::fs::read_to_string(dest.path().join("agents/legal/skills/legal-notes/SKILL.md")).unwrap(),
		"name: legal-notes\n"
	);
	assert!(!dest.path().join("agents/__AGENT_NAME__").exists());
}

#[test]
fn render_tree_fails_on_unresolved_token_in_a_directory_name() {
	let src = tempfile::tempdir().unwrap();
	let dest = tempfile::tempdir().unwrap();
	std::fs::create_dir_all(src.path().join("agents/__UNKNOWN_TOKEN__")).unwrap();

	let tokens = build_tokens("acme", "team", None).unwrap();
	let err = render_tree(src.path(), dest.path(), &tokens, &leftover_regex()).unwrap_err();
	assert!(err.to_string().contains("__UNKNOWN_TOKEN__"), "{err}");
}

#[test]
fn render_tree_fails_on_unresolved_token() {
	let src = tempfile::tempdir().unwrap();
	let dest = tempfile::tempdir().unwrap();
	std::fs::write(src.path().join("file.md"), "leftover __UNKNOWN_TOKEN__").unwrap();

	let tokens = build_tokens("acme", "team", None).unwrap();
	let err = render_tree(src.path(), dest.path(), &tokens, &leftover_regex()).unwrap_err();
	assert!(err.to_string().contains("__UNKNOWN_TOKEN__"));
}

#[cfg(unix)]
#[test]
fn render_tree_preserves_executable_bit() {
	use std::os::unix::fs::PermissionsExt;
	let src = tempfile::tempdir().unwrap();
	let dest = tempfile::tempdir().unwrap();
	let script = src.path().join("check.sh");
	std::fs::write(&script, "#!/bin/sh\n").unwrap();
	std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

	let tokens = build_tokens("acme", "team", None).unwrap();
	render_tree(src.path(), dest.path(), &tokens, &leftover_regex()).unwrap();

	let mode = std::fs::metadata(dest.path().join("check.sh"))
		.unwrap()
		.permissions()
		.mode();
	assert_eq!(mode & 0o111, 0o111);
}

/// Lay out the built-in tap's scaffold in the sandboxed data dir. The tap
/// directory already exists, so `ensure_default_tap` only stamps a refresh —
/// and a directory without `.git` skips even that — so the test stays offline.
fn install_scaffold(manifest: &str, files: &[(&str, &[u8])]) -> PathBuf {
	let tap_dir = taps::built_in_tap()
		.expect("built-in tap")
		.local_dir()
		.expect("tap dir");
	let scaffold_dir = tap_dir.join(SCAFFOLD_SUBDIR);
	fs::create_dir_all(&scaffold_dir).expect("scaffold dir");
	fs::write(scaffold_dir.join("scaffold.toml"), manifest).expect("scaffold manifest");
	for (relative, bytes) in files {
		let path = scaffold_dir.join("root").join(relative);
		if let Some(parent) = path.parent() {
			fs::create_dir_all(parent).expect("scaffold parent");
		}
		fs::write(path, bytes).expect("scaffold file");
	}
	scaffold_dir
}

/// A scaffold that needs only the tokens every build provides.
const FULL_MANIFEST: &str = "schema = 1\nroot = \"root\"\nrequired_tokens = [\"__TAP_ID__\", \"__AGENT_NAME__\"]\n";

/// The refusal `init_tap` answers with; the outcome carries no `Debug` to unwrap past.
fn init_err(tap_id: &str, agent: Option<&str>, dest: &Path) -> anyhow::Error {
	match init_tap(tap_id, agent, Some(dest)) {
		Ok(outcome) => panic!("{tap_id}: expected a refusal, got {}", outcome.tap_id),
		Err(error) => error,
	}
}

fn basic_files() -> Vec<(&'static str, &'static [u8])> {
	vec![
		("agents/__AGENT_NAME__/default.toml", b"# __TAP_ID__\n".as_slice()),
		("README.md", b"welcome to __TAP_NAME__\n".as_slice()),
	]
}

#[test]
#[serial_test::serial]
fn init_renders_git_inits_and_registers_the_tap() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	install_scaffold(FULL_MANIFEST, &basic_files());
	let workdir = tempfile::tempdir().expect("tempdir");
	let dest = workdir.path().join("generated");

	let outcome = init_tap("acme/thing", None, Some(&dest)).expect("init a tap");

	assert_eq!(outcome.tap_id, "acme/thing");
	assert_eq!(outcome.dest, dest);
	assert_eq!(
		outcome.agent_tag, "thing",
		"the starter agent defaults to the repo name"
	);
	assert_eq!(
		fs::read_to_string(dest.join("agents/thing/default.toml")).expect("rendered agent"),
		"# acme/thing\n"
	);
	assert_eq!(
		fs::read_to_string(dest.join("README.md")).expect("rendered readme"),
		"welcome to thing\n"
	);
	assert!(dest.join(".git").is_dir(), "the new tap is a repository");
	let registered: Vec<String> = taps::list_taps()
		.expect("taps")
		.into_iter()
		.map(|tap| tap.name)
		.collect();
	assert_eq!(registered, vec!["acme/thing".to_string()]);
	let tap = tap_dir_of("acme/thing");
	let link = fs::read_link(&tap).expect("registered as a link to the new repository");
	// Windows: `read_link` hands back the plain path while `canonicalize` keeps the
	// verbatim `\\?\` form, so compare both targets resolved.
	assert_eq!(
		fs::canonicalize(&link).expect("link target"),
		fs::canonicalize(&dest).expect("canonical dest")
	);
}

/// The directory a registered tap is linked at.
fn tap_dir_of(name: &str) -> PathBuf {
	let (owner, repo) = name.split_once('/').expect("owner/repo");
	crate::directories::get_octomind_data_dir()
		.expect("data dir")
		.join("taps")
		.join(owner)
		.join(format!("octomind-{repo}"))
}

#[test]
#[serial_test::serial]
fn init_uses_the_agent_name_it_is_given() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	install_scaffold(FULL_MANIFEST, &basic_files());
	let workdir = tempfile::tempdir().expect("tempdir");
	let dest = workdir.path().join("generated");

	let outcome = init_tap("acme/thing", Some("legal"), Some(&dest)).expect("init a tap");

	assert_eq!(outcome.agent_tag, "legal");
	assert!(dest.join("agents/legal/default.toml").is_file());
	assert!(!dest.join("agents/thing").exists());
}

#[test]
#[serial_test::serial]
fn init_refuses_the_built_in_and_already_registered_taps() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	install_scaffold(FULL_MANIFEST, &basic_files());
	let workdir = tempfile::tempdir().expect("tempdir");
	let built_in = taps::built_in_tap().expect("built-in tap").name;
	let err = init_err(&built_in, None, &workdir.path().join("a"));
	assert!(err.to_string().contains("built-in tap"), "{err}");

	init_tap("acme/thing", None, Some(&workdir.path().join("b"))).expect("first init");
	let err = init_err("acme/thing", None, &workdir.path().join("c"));
	assert!(err.to_string().contains("already registered"), "{err}");
}

#[test]
#[serial_test::serial]
fn init_reports_a_missing_scaffold_manifest() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	// The tap directory exists but carries no scaffold: creating it keeps
	// `ensure_default_tap` from cloning the tap over the network.
	let tap_dir = taps::built_in_tap()
		.expect("built-in tap")
		.local_dir()
		.expect("tap dir");
	fs::create_dir_all(&tap_dir).expect("create the tap directory");
	let workdir = tempfile::tempdir().expect("tempdir");

	let err = init_err("acme/thing", None, &workdir.path().join("generated"));

	assert!(err.to_string().contains("has no scaffold"), "{err}");
}

#[test]
#[serial_test::serial]
fn init_rejects_an_unsupported_manifest_schema() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	install_scaffold("schema = 2\nroot = \"root\"\n", &[]);
	let workdir = tempfile::tempdir().expect("tempdir");

	let err = init_err("acme/thing", None, &workdir.path().join("generated"));

	assert!(err.to_string().contains("schema 2 is not supported"), "{err}");
}

#[test]
#[serial_test::serial]
fn init_reports_a_missing_scaffold_root() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	install_scaffold("schema = 1\nroot = \"absent\"\n", &[]);
	let workdir = tempfile::tempdir().expect("tempdir");

	let err = init_err("acme/thing", None, &workdir.path().join("generated"));

	assert!(err.to_string().contains("root directory missing"), "{err}");
}

#[test]
#[serial_test::serial]
fn init_reports_scaffold_tokens_this_build_cannot_fill() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	install_scaffold(
		"schema = 1\nroot = \"root\"\nrequired_tokens = [\"__TAP_ID__\", \"__UNPROVIDED__\"]\n",
		&basic_files(),
	);
	let workdir = tempfile::tempdir().expect("tempdir");

	let err = init_err("acme/thing", None, &workdir.path().join("generated"));

	assert!(err.to_string().contains("__UNPROVIDED__"), "{err}");
}

#[test]
#[serial_test::serial]
fn init_refuses_a_destination_that_is_a_file_or_not_empty() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	install_scaffold(FULL_MANIFEST, &basic_files());
	let workdir = tempfile::tempdir().expect("tempdir");
	let file = workdir.path().join("taken");
	fs::write(&file, "not a directory").expect("write file");
	let err = init_err("acme/thing", None, &file);
	assert!(err.to_string().contains("not a directory"), "{err}");

	let occupied = workdir.path().join("occupied");
	fs::create_dir(&occupied).expect("create dir");
	fs::write(occupied.join("keep.txt"), "mine").expect("write file");
	let err = init_err("acme/thing", None, &occupied);
	assert!(err.to_string().contains("not empty"), "{err}");
	assert!(
		occupied.join("keep.txt").is_file(),
		"a pre-existing directory is left untouched"
	);
}

#[test]
#[serial_test::serial]
fn init_removes_the_destination_it_created_when_rendering_fails() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	install_scaffold(FULL_MANIFEST, &[("README.md", b"leftover __UNPROVIDED__\n".as_slice())]);
	let workdir = tempfile::tempdir().expect("tempdir");
	let dest = workdir.path().join("generated");

	let err = init_err("acme/thing", None, &dest);

	assert!(err.to_string().contains("__UNPROVIDED__"), "{err}");
	assert!(!dest.exists(), "a half-rendered tap is not left behind");
}

#[test]
#[serial_test::serial]
fn init_marks_the_declared_post_create_files_executable() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	install_scaffold(
		"schema = 1\nroot = \"root\"\n\n[post_create]\nexecutable = [\"scripts/check.sh\"]\n",
		&[("scripts/check.sh", b"#!/bin/sh\nexit 0\n".as_slice())],
	);
	let workdir = tempfile::tempdir().expect("tempdir");
	let dest = workdir.path().join("generated");

	init_tap("acme/thing", None, Some(&dest)).expect("init a tap");

	assert!(dest.join("scripts/check.sh").is_file(), "the declared file is rendered");
	#[cfg(unix)]
	{
		use std::os::unix::fs::PermissionsExt;
		let mode = fs::metadata(dest.join("scripts/check.sh"))
			.expect("script")
			.permissions()
			.mode();
		assert_eq!(mode & 0o111, 0o111, "the declared file runs after rendering");
	}
}

#[test]
#[serial_test::serial]
fn init_reports_a_declared_post_create_file_the_scaffold_does_not_have() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	install_scaffold(
		"schema = 1\nroot = \"root\"\n\n[post_create]\nexecutable = [\"scripts/missing.sh\"]\n",
		&basic_files(),
	);
	let workdir = tempfile::tempdir().expect("tempdir");
	let dest = workdir.path().join("generated");

	// The executable bit is only set on Unix, so elsewhere the entry is a no-op.
	#[cfg(unix)]
	{
		let err = init_err("acme/thing", None, &dest);
		assert!(err.to_string().contains("missing after render"), "{err}");
		assert!(!dest.exists(), "the failed tap is removed");
	}
	#[cfg(not(unix))]
	{
		init_tap("acme/thing", None, Some(&dest)).expect("no executable step here");
		assert!(dest.is_dir());
	}
}

// `sh` is what a scaffold's validation command is run with, and Windows has none to run.
#[cfg(unix)]
#[test]
#[serial_test::serial]
fn init_runs_the_scaffold_validation_and_reports_its_failure() {
	let _data = crate::directories::test_support::SharedDataDir::new();
	install_scaffold(
		"schema = 1\nroot = \"root\"\n\n[post_create]\nvalidate = \"test -f README.md\"\n",
		&basic_files(),
	);
	let workdir = tempfile::tempdir().expect("tempdir");
	let dest = workdir.path().join("generated");
	init_tap("acme/thing", None, Some(&dest)).expect("a passing validation");

	install_scaffold(
		"schema = 1\nroot = \"root\"\n\n[post_create]\nvalidate = \"echo broken >&2; exit 3\"\n",
		&basic_files(),
	);
	let failed = workdir.path().join("failed");
	let err = init_err("acme/other", None, &failed);
	assert!(err.to_string().contains("Scaffold validation failed"), "{err}");
	assert!(err.to_string().contains("broken"), "{err}");
	assert!(!failed.exists());
}

#[test]
fn render_tree_copies_a_binary_file_verbatim() {
	let src = tempfile::tempdir().expect("tempdir");
	let dest = tempfile::tempdir().expect("tempdir");
	let binary = [0xff_u8, 0xfe, 0x00, 0x10];
	fs::write(src.path().join("logo.bin"), binary).expect("write binary");

	let tokens = build_tokens("acme", "team", None).expect("tokens");
	render_tree(src.path(), dest.path(), &tokens, &leftover_regex()).expect("copy the tree");

	assert_eq!(
		fs::read(dest.path().join("logo.bin")).expect("copied byte for byte"),
		binary.to_vec()
	);
}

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
use crate::commands::test_support::EnvGuard;

/// The env var every test in this file uses; invented so no developer's shell,
/// project `.env` or octomind `.env` can supply it by accident.
const KEY_VAR: &str = "OCTOMIND_CONFIGURE_TEST_KEY";

fn setup_info(name: &'static str, api_key_env: Option<&'static str>, models: &[&str]) -> ProviderSetupInfo {
	ProviderSetupInfo {
		name,
		api_key_env,
		extra_env: &[],
		models: models.iter().map(|model| (*model).to_string()).collect(),
		models_url: None,
	}
}

/// A one-request HTTP stub answering with `status` and `body`, so the catalog
/// reader is exercised without the provider.
async fn spawn_catalog(status: &'static str, body: serde_json::Value) -> String {
	use tokio::io::{AsyncReadExt, AsyncWriteExt};

	let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
		.await
		.expect("bind catalog stub");
	let addr = listener.local_addr().expect("stub address");
	tokio::spawn(async move {
		let (mut sock, _) = listener.accept().await.expect("accept catalog request");
		let mut request = Vec::new();
		let mut chunk = [0u8; 1024];
		// Read the request head only: the answer does not depend on it.
		while !request.windows(4).any(|w| w == b"\r\n\r\n") {
			match sock.read(&mut chunk).await {
				Ok(0) | Err(_) => break,
				Ok(n) => request.extend_from_slice(&chunk[..n]),
			}
		}
		let body = body.to_string();
		let response = format!(
			"HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
			body.len()
		);
		let _ = sock.write_all(response.as_bytes()).await;
		let _ = sock.shutdown().await;
	});
	format!("http://{addr}/v1/models")
}

#[test]
fn configure_changes_only_two_names_and_preserves_comments() {
	let source = "# keep the header\n\
		telemetry = false # keep root settings\n\n\
		[model] # main profile\n\
		# keep the main comment\n\
		name   =   \"old:main\" # main inline\n\
		max_tokens = 1234\n\n\
		[compression.model]\n\
		name = \"old:compression\" # compression inline\n\
		reasoning_effort = \"none\"\n\n\
		[[roles]]\n\
		name = \"assistant\"\n\
		[roles.model]\n\
		name = \"leave:this-model\"\n";
	for source in [source.to_string(), source.replace('\n', "\r\n")] {
		let document = Document::parse(source.clone()).expect("parse config");
		let after =
			set_model_names(&document, &["openai:main".into(), "openai:compression".into()]).expect("edit names");
		let expected = source
			.replace("\"old:main\"", "\"openai:main\"")
			.replace("\"old:compression\"", "\"openai:compression\"");
		assert_eq!(after, expected);
	}
}

#[test]
fn configure_template_changes_only_the_two_model_names() {
	let source = include_str!("../../config-templates/default.toml");
	let document = Document::parse(source.to_string()).expect("parse embedded template");
	let after =
		set_model_names(&document, &["openai:main".into(), "openai:compression".into()]).expect("edit template");
	let differences: Vec<_> = source
		.lines()
		.zip(after.lines())
		.filter(|(before, after)| before != after)
		.collect();
	assert_eq!(source.lines().count(), after.lines().count());
	assert_eq!(differences.len(), MODEL_SLOTS.len());
	assert!(differences
		.iter()
		.all(|(before, _)| *before == "name = \"octohub:auto\""));
	for model in ["openai:main", "openai:compression"] {
		assert!(after.contains(&format!("name = \"{model}\"")));
	}
}

#[test]
fn configure_rejects_missing_or_malformed_model_names() {
	for source in ["[model]\n", "[model]\nname = 42\n"] {
		let document = Document::parse(source.to_string()).expect("parse config");
		let err = set_model_names(&document, &["openai:a".into(), "openai:b".into()])
			.expect_err("required name must not be created or coerced");
		assert!(err.to_string().contains("model.name"), "{err}");
	}
}

#[test]
fn configure_orders_key_found_providers_first_and_excludes_hub() {
	let provider = |name, api_key_env| ProviderSetupInfo {
		name,
		api_key_env,
		extra_env: &[],
		models: vec![],
		models_url: None,
	};
	let providers = providers_for_setup(
		vec![
			provider("without-key", Some("MISSING_KEY")),
			provider("octohub", Some("FOUND_KEY")),
			provider("first-with-key", Some("FOUND_KEY")),
			provider("no-key-needed", None),
			provider("local", Some("MISSING_KEY")),
			provider("second-with-key", Some("FOUND_KEY")),
		],
		|name| Ok((name == "FOUND_KEY").then_some(KeySource::Shell)),
	)
	.expect("provider metadata");
	let labels: Vec<_> = providers.iter().map(|(info, found)| (info.name, *found)).collect();
	assert_eq!(
		labels,
		[
			("first-with-key", Some(KeySource::Shell)),
			("second-with-key", Some(KeySource::Shell)),
			("local", None),
			("without-key", None),
			("no-key-needed", None),
		]
	);
}

#[test]
fn configure_propagates_environment_errors() {
	let providers = vec![ProviderSetupInfo {
		name: "openai",
		api_key_env: Some("OPENAI_API_KEY"),
		extra_env: &[],
		models: vec![],
		models_url: None,
	}];
	let err = providers_for_setup(providers, |name| bail!("{name}: invalid value"))
		.expect_err("environment errors must surface");
	assert_eq!(err.to_string(), "OPENAI_API_KEY: invalid value");
}

#[test]
fn configure_lists_hub_first_providers_then_skip() {
	let provider = |name, api_key_env| ProviderSetupInfo {
		name,
		api_key_env,
		extra_env: &[],
		models: vec![],
		models_url: None,
	};
	let providers = vec![
		(
			provider("openrouter", Some("OPENROUTER_API_KEY")),
			Some(KeySource::Shell),
		),
		(
			provider("openai", Some("OPENAI_API_KEY")),
			Some(KeySource::OctomindEnvFile),
		),
		(
			provider("deepseek", Some("DEEPSEEK_API_KEY")),
			Some(KeySource::ProjectEnvFile),
		),
		(provider("anthropic", Some("ANTHROPIC_API_KEY")), None),
		(provider("local", Some("LOCAL_API_KEY")), None),
		(provider("chatgpt", None), None),
		(provider("ollama", Some("OLLAMA_API_KEY")), None),
	];
	let plain = |labels: Vec<String>| -> Vec<String> {
		labels
			.iter()
			.map(|label| octomind::utils::text::strip_ansi(label))
			.collect()
	};
	assert_eq!(
		plain(setup_labels(&providers, false)),
		[
			"Octomind hub (recommended) — sign in, `auto` models, prepaid credits",
			"openrouter — key in shell environment",
			"openai — key in octomind's .env",
			"deepseek — key in ./.env",
			"anthropic — needs ANTHROPIC_API_KEY",
			"local — a model server on this computer, no key",
			"chatgpt — sign in with your ChatGPT plan",
			"ollama — Ollama Cloud, needs OLLAMA_API_KEY",
			"Skip for now — keep the current models",
		]
	);
	assert_eq!(
		plain(setup_labels(&providers, true))[0],
		"Octomind hub (recommended) — signed in"
	);
	assert!(matches!(setup_choice(0, providers.len()), SetupChoice::Hub));
	assert!(matches!(setup_choice(1, providers.len()), SetupChoice::Provider(0)));
	assert!(matches!(setup_choice(3, providers.len()), SetupChoice::Provider(2)));
	assert!(matches!(
		setup_choice(providers.len() + 1, providers.len()),
		SetupChoice::Skip
	));
}

#[test]
fn configure_yes_no_takes_enter_as_the_default_and_rejects_other_answers() {
	for default in [true, false] {
		assert_eq!(parse_yes("\n", default).unwrap(), default, "Enter");
		for yes in ["y\n", "YES\n", " yes "] {
			assert!(parse_yes(yes, default).unwrap(), "{yes:?}");
		}
		for no in ["n\n", "No\n"] {
			assert!(!parse_yes(no, default).unwrap(), "{no:?}");
		}
		assert!(parse_yes("maybe\n", default).is_err());
	}
}

#[test]
fn besydr_is_offered_only_to_an_own_provider_with_the_program_installed() {
	let installed = Some(Some(PathBuf::from("/opt/bin/besydr")));
	assert_eq!(
		besydr_to_offer(&SetupChoice::Provider(0), &installed),
		Some(Path::new("/opt/bin/besydr"))
	);
	assert_eq!(besydr_to_offer(&SetupChoice::Hub, &installed), None);
	assert_eq!(besydr_to_offer(&SetupChoice::Skip, &installed), None);
	// Listed but not installed, and not listed at all.
	assert_eq!(besydr_to_offer(&SetupChoice::Provider(0), &Some(None)), None);
	assert_eq!(besydr_to_offer(&SetupChoice::Provider(0), &None), None);
}

#[test]
fn besydr_command_reads_only_an_enabled_besydr_entry() {
	let new_config = octomind::config::plugins::new_config_text();
	assert_eq!(besydr_command(&new_config).unwrap().as_deref(), Some("besydr"));
	for config in [
		"plugins = []\n",
		"telemetry = false\n",
		r#"plugins = [{ name = "other", type = "stdio", command = "other" }]"#,
		r#"plugins = [{ name = "besydr", type = "stdio", command = "besydr", enabled = false }]"#,
	] {
		assert_eq!(besydr_command(config).unwrap(), None, "{config}");
	}
}

#[test]
fn besydr_row_shows_what_the_check_reported() {
	assert_eq!(besydr_row(true, "on, octohub:auto\n"), "on, octohub:auto");
	assert_eq!(
		besydr_row(false, "off, OCTOHUB_API_KEY is not set\n"),
		"off, needs a hub login or its own key (OCTOHUB_API_KEY is not set)"
	);
	for (success, stdout) in [
		(true, ""),
		(false, ""),
		(false, "  \n\t"),
		(false, "off"),
		(true, "off, no key"),
		(false, "on, octohub:auto"),
	] {
		assert_eq!(besydr_row(success, stdout), BESYDR_CHECK_FAILED, "{success} {stdout:?}");
	}
}

#[test]
fn besydr_question_leaves_out_the_state_it_could_not_read() {
	let with_state = besydr_question(Some("off, OCTOHUB_API_KEY is not set"));
	assert!(with_state.starts_with("\nBesydr runs beside octomind."), "{with_state}");
	assert!(
		with_state.ends_with("Now: off, OCTOHUB_API_KEY is not set\nSet up Besydr's models now? [y/N] "),
		"{with_state}"
	);
	assert!(!besydr_question(None).contains("Now:"));
}

#[cfg(unix)]
#[test]
fn besydr_check_reads_the_exit_status_and_standard_output() {
	use std::os::unix::fs::PermissionsExt;

	let dir = tempfile::tempdir().expect("temp dir");
	let program = dir.path().join("besydr");
	std::fs::write(&program, "#!/bin/sh\necho 'off, no key'\necho noise >&2\nexit 2\n").expect("write stub");
	std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("make stub executable");

	assert_eq!(check_besydr(&program), (false, "off, no key\n".to_string()));
	assert_eq!(check_besydr(&dir.path().join("absent")), (false, String::new()));
}

#[test]
fn setup_title_lists_both_routes_and_the_picker_keys() {
	// Color off or on (an icon sits beside the intro when it is on) must not change the words.
	let title = octomind::utils::text::strip_ansi(&setup_title());
	assert!(
		title.contains(&format!("Octomind v{}", env!("CARGO_PKG_VERSION"))),
		"{title}"
	);
	assert!(title.contains("Where should octomind get its models?"), "{title}");
	assert!(
		title.contains("Octomind hub: one sign-in, `auto` picks a model for each job"),
		"{title}"
	);
	assert!(
		title.contains("Your own provider: use a key you already have."),
		"{title}"
	);
	assert!(
		title.contains("On this computer: choose `local` for a model server you run."),
		"{title}"
	);
	assert!(title.contains(KEY_SOURCES_HINT), "{title}");
	assert!(title.contains(KEYS_HINT), "{title}");
	assert!(
		title.ends_with("Type to filter, ↑/↓ to move, Enter to choose, Esc to skip."),
		"the controls line closes the screen"
	);
}

#[test]
#[serial_test::serial]
fn env_present_ignores_unset_and_blank_values() {
	let _env = EnvGuard::new(&[KEY_VAR]);
	std::env::remove_var(KEY_VAR);
	assert!(!env_present(KEY_VAR).expect("unset is not an error"), "unset");

	std::env::set_var(KEY_VAR, "   ");
	assert!(
		!env_present(KEY_VAR).expect("blank is not an error"),
		"a blank value is no key"
	);

	std::env::set_var(KEY_VAR, "sk-1");
	assert!(env_present(KEY_VAR).expect("set is not an error"), "a value is a key");
}

#[test]
#[serial_test::serial]
fn key_source_names_the_shell_then_octominds_env_file() {
	let _env = EnvGuard::new(&[KEY_VAR, "OCTOMIND_DATA_DIR"]);
	// This file is part of the binary crate, where the library's cfg(test) data-dir
	// sandbox does not exist: point the variable at an empty directory instead, so
	// neither this machine's octomind.env nor its config dir can answer for the test.
	let data_dir = tempfile::tempdir().expect("temp data dir");
	std::env::set_var("OCTOMIND_DATA_DIR", data_dir.path());

	std::env::remove_var(KEY_VAR);
	assert_eq!(key_source(KEY_VAR).expect("no key is not an error"), None);

	std::env::set_var(KEY_VAR, "sk-1");
	assert_eq!(
		key_source(KEY_VAR).expect("shell lookup"),
		Some(KeySource::Shell),
		"with no file naming the key, the shell is where it came from"
	);

	let config_dir = get_config_dir().expect("config dir");
	std::fs::create_dir_all(&config_dir).expect("create config dir");
	std::fs::write(config_dir.join(ENV_FILE_NAME), format!("{KEY_VAR}=\"sk-2\"\n")).expect("write octomind .env");
	assert_eq!(
		key_source(KEY_VAR).expect("file lookup"),
		Some(KeySource::OctomindEnvFile),
		"octomind's .env is reported as the source once it holds the key"
	);
}

#[test]
fn env_file_keys_lists_only_names_carrying_a_value() {
	let dir = tempfile::tempdir().expect("temp dir");
	let path = dir.path().join(".env");
	std::fs::write(
		&path,
		format!("FILLED=sk-1\nEMPTY=\nBLANK=   \n# comment\n{KEY_VAR}=x\n"),
	)
	.expect("write .env");

	let keys = env_file_keys(&path).expect("read .env");
	let expected = std::collections::HashSet::from(["FILLED".to_string(), KEY_VAR.to_string()]);
	assert_eq!(keys, expected);

	let missing = dir.path().join("absent.env");
	assert!(
		env_file_keys(&missing).expect("a missing file sets nothing").is_empty(),
		"a missing .env is the normal case, not an error"
	);

	let err = env_file_keys(dir.path()).expect_err("a directory cannot be read as a .env");
	let message = format!("{err:#}");
	assert!(
		message.contains(&dir.path().display().to_string()),
		"the error names the file it could not read: {message}"
	);
}

#[test]
fn env_file_keys_reports_a_line_it_cannot_parse() {
	let dir = tempfile::tempdir().expect("temp dir");
	let path = dir.path().join(".env");
	std::fs::write(&path, "GOOD=1\nBROKEN=\"unterminated\n").expect("write .env");

	let err = env_file_keys(&path).expect_err("an unterminated quote is not a dotenv value");
	let message = format!("{err:#}");
	assert!(message.contains("could not parse"), "{message}");
}

#[tokio::test]
async fn provider_models_uses_the_bundled_list_without_a_catalog_url() {
	let provider = setup_info("bundled", None, &["llama-3", "qwen-2"]);
	assert_eq!(
		provider_models(&provider, None).await.expect("bundled list"),
		["llama-3", "qwen-2"],
		"a provider that ships its ids needs no request"
	);
}

#[test]
fn local_models_url_follows_the_chat_url() {
	for unset in [None, Some(""), Some(" ")] {
		assert_eq!(local_models_url(unset).as_deref(), Some(LOCAL_MODELS_URL), "{unset:?}");
	}
	assert_eq!(
		local_models_url(Some("http://192.168.1.5:1234/v1/chat/completions")).as_deref(),
		Some("http://192.168.1.5:1234/v1/models")
	);
	// A Messages endpoint does not say where its models are: the id is typed.
	assert_eq!(local_models_url(Some("http://localhost:8080/v1/messages")), None);
}

#[tokio::test]
async fn provider_models_lists_what_a_local_server_has() {
	let url = spawn_catalog(
		"200 OK",
		serde_json::json!({"object": "list", "data": [
			{"id": "qwen3.5:latest", "object": "model", "created": 10, "owned_by": "library"},
		]}),
	)
	.await;
	let provider = setup_info("local", Some("LOCAL_API_KEY"), &[]);
	assert_eq!(
		provider_models(&provider, Some(&url)).await.expect("local list"),
		["qwen3.5:latest"]
	);
}

#[tokio::test]
async fn provider_models_survives_an_unreachable_catalog() {
	let provider = setup_info("openrouter", Some("OPENROUTER_API_KEY"), &[]);
	assert!(
		// Nothing listens on port 1: the request fails at connect, offline and at once.
		provider_models(&provider, Some("http://127.0.0.1:1/v1/models"))
			.await
			.expect("a failed list is not a failed setup")
			.is_empty(),
		"without a catalog the setup falls back to typing the id"
	);
}

#[tokio::test]
async fn public_models_drops_models_without_tools_and_lists_newest_first() {
	let url = spawn_catalog(
		"200 OK",
		serde_json::json!({"data": [
			{"id": "old", "created": 10, "supported_parameters": ["tools", "temperature"]},
			{"id": "text-only", "created": 40, "supported_parameters": ["temperature"]},
			{"id": "undated", "supported_parameters": ["tools"]},
			{"id": "new", "created": 30, "supported_parameters": ["tools"]},
			{"id": "unlisted-parameters", "created": 20},
		]}),
	)
	.await;

	assert_eq!(
		public_models(&url).await.expect("read catalog"),
		["new", "unlisted-parameters", "old", "undated"],
		"newest first, a model that cannot call tools dropped, an unknown parameter list kept"
	);
}

#[tokio::test]
async fn public_models_reports_a_catalog_that_answers_with_an_error() {
	let url = spawn_catalog("500 Internal Server Error", serde_json::json!({"error": "boom"})).await;
	let err = public_models(&url).await.expect_err("a 500 is not a catalog");
	assert!(format!("{err:#}").contains("500"), "{err:#}");
}

#[tokio::test]
async fn public_models_reports_a_body_that_is_not_a_catalog() {
	let url = spawn_catalog("200 OK", serde_json::json!({"unexpected": true})).await;
	assert!(public_models(&url).await.is_err(), "a payload without data is an error");
}

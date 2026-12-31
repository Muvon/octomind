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

use anyhow::{bail, Context, Result};
use colored::Colorize;
use octolib::llm::providers::chatgpt;
use octolib::llm::{ProviderFactory, ProviderSetupInfo};
use octolib::terminal::{pick_index, read_secret, Picked};
use octomind::account;
use octomind::branding::{icon_beside, name_and_version};
use octomind::config::{PluginConfig, DEFAULT_PLUGIN_NAME};
use octomind::directories::get_config_dir;
use octomind::mcp::client::resolve_env_placeholders;
use octomind::plugins::install::find_installed;
use octomind::session::chat::{block_close_ok, block_line, block_open, block_row, key_width};
use std::collections::HashSet;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use toml_edit::{Document, Item, Value};

use super::login::{self, LoginArgs, LoginTarget};

const MODEL_SLOTS: [&[&str]; 2] = [&["model"], &["compression", "model"]];
const SLOT_NAMES: [&str; 2] = ["main", "compression"];
const HUB_MODEL: &str = "octohub:auto";
/// The provider for a server on this computer.
const LOCAL_PROVIDER: &str = "local";
const LOCAL_URL_ENV: &str = "LOCAL_API_URL";
/// Model list at the default address of the `local` provider, used unless LOCAL_API_URL is set.
const LOCAL_MODELS_URL: &str = "http://localhost:11434/v1/models";
const MODELS_URL_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);
const OTHER_MODEL_LABEL: &str = "other — type a model id that is not in this list";
const KEYS_HINT: &str = "Keys you enter are saved to octomind's own .env file, readable only by you.";
const KEY_SOURCES_HINT: &str = "Keys are read from your shell environment, ./.env, and octomind's own .env.";
const ENV_FILE_NAME: &str = ".env";
const BESYDR_INTRO: &str = "
Besydr runs beside octomind. It checks that the agent finished what you asked, stops tool calls
you ruled out, and keeps your corrections for later sessions. It uses two models of its own.
";
const BESYDR_PROMPT: &str = "Set up Besydr's models now? [y/N] ";
/// How `besydr config --check` starts its line when Besydr has no models it can call.
const BESYDR_OFF_PREFIX: &str = "off, ";
/// The same for a working setup.
const BESYDR_ON_PREFIX: &str = "on, ";
const BESYDR_NOT_INSTALLED: &str = "not installed yet, the first session installs it";
const BESYDR_CHECK_FAILED: &str = "unknown, run `besydr config`";

/// Where a provider key was found. Startup loads octomind's .env, then ./.env, each overriding the shell.
#[derive(Clone, Copy, Debug, PartialEq)]
enum KeySource {
	Shell,
	OctomindEnvFile,
	ProjectEnvFile,
}

impl KeySource {
	fn label(self) -> &'static str {
		match self {
			KeySource::Shell => "shell environment",
			KeySource::OctomindEnvFile => "octomind's .env",
			KeySource::ProjectEnvFile => "./.env",
		}
	}
}

enum SetupChoice {
	Hub,
	Provider(usize),
	Skip,
}

pub async fn execute(config_path: &Path, first_run: bool) -> Result<()> {
	if !io::stdin().is_terminal() || !io::stdout().is_terminal() {
		bail!("octomind configure requires an interactive terminal; use `octomind config --model provider:model` or edit config.toml at {}", config_path.display());
	}
	let source = match std::fs::read_to_string(config_path) {
		Ok(source) => source,
		Err(e) if e.kind() == io::ErrorKind::NotFound => octomind::config::plugins::new_config_text(),
		Err(e) => return Err(e).with_context(|| format!("could not read {}", config_path.display())),
	};
	let mut document = Document::parse(source).context("could not parse config.toml")?;
	let providers = providers_for_setup(ProviderFactory::provider_setup_info(), key_source)?;
	let hub_signed_in = env_present(account::HUB_KEY_ENV)?;
	let labels = setup_labels(&providers, hub_signed_in);
	let title = setup_title();
	// Esc on a later screen returns here with the same row highlighted.
	let mut row = 0;
	let (models, choice) = loop {
		// Esc is the same as Skip: on first run the defaults still get written, so startup is never blocked.
		let choice = match pick_index(&title, &labels, row)? {
			Picked::Index(index) => {
				row = index;
				setup_choice(index, providers.len())
			}
			Picked::Back => SetupChoice::Skip,
			Picked::Quit => bail!("setup cancelled"),
		};
		match choice {
			SetupChoice::Hub => {
				login::execute(&LoginArgs {
					target: LoginTarget::Octomind,
					force: !hub_signed_in,
					no_browser: false,
				})
				.await?;
				break (Some([HUB_MODEL.to_string(), HUB_MODEL.to_string()]), choice);
			}
			SetupChoice::Provider(i) => {
				if let Some(models) = configure_provider(&providers[i].0).await? {
					break (Some(models), choice);
				}
			}
			SetupChoice::Skip => {
				eprintln!("Skipped. Run `octomind configure` when you're ready.");
				break (None, choice);
			}
		}
	};
	if let Some(models) = &models {
		let source = set_model_names(&document, models)?;
		document = Document::parse(source).context("could not parse configured model names")?;
	}
	// First-run startup still creates the default template when setup is skipped.
	if models.is_some() || first_run {
		if let Some(parent) = config_path.parent().filter(|p| !p.as_os_str().is_empty()) {
			std::fs::create_dir_all(parent).with_context(|| format!("could not create {}", parent.display()))?;
		}
		std::fs::write(config_path, document.raw())
			.with_context(|| format!("could not write {}", config_path.display()))?;
	}

	// Octomind's own file is written, so nothing about Besydr may fail the command.
	let besydr = find_besydr(document.raw()).unwrap_or_else(|e| {
		eprintln!("Could not look for Besydr: {e:#}");
		None
	});
	if let Some(program) = besydr_to_offer(&choice, &besydr) {
		if let Err(e) = offer_besydr_setup(program) {
			eprintln!("Besydr setup did not finish ({e:#}). Run `octomind configure` to try again.");
		}
	}

	block_open("configure", None);
	let kw = key_width(["main", "compression", "provider", "key", "signed in", "besydr"]);
	for (path, slot) in MODEL_SLOTS.iter().zip(SLOT_NAMES) {
		let mut item = document.as_item();
		for key in *path {
			item = item
				.get(key)
				.with_context(|| format!("missing {} in config.toml", path.join(".")))?;
		}
		let model = item
			.get("name")
			.and_then(Item::as_str)
			.with_context(|| format!("{}.name: string required", path.join(".")))?;
		block_row(slot, model, kw);
		let (provider_name, _) = ProviderFactory::parse_model(model)?;
		let info = ProviderFactory::provider_setup_info()
			.into_iter()
			.find(|info| info.name.eq_ignore_ascii_case(&provider_name))
			.with_context(|| format!("unknown provider: {provider_name}"))?;
		block_row("provider", &provider_name, kw);
		match info.api_key_env {
			Some(name) => {
				let found = match key_source(name)? {
					Some(source) => format!("in {}", source.label()),
					None if key_required(&info) => format!("missing, set {name}"),
					None => "optional, not set".to_string(),
				};
				block_row("key", &found, kw);
			}
			// chatgpt bills the user's ChatGPT plan through a sign-in, not a key.
			None if info.name == "chatgpt" => {
				let signed_in = chatgpt::current_account()?.is_some();
				block_row("signed in", if signed_in { "yes" } else { "no" }, kw);
			}
			// Google Vertex reads a credentials file, not a key.
			None => {}
		}
	}
	// Checked after the question, so the row shows the state the person just set up.
	if let Some(program) = &besydr {
		let row = match program {
			Some(program) => {
				let (success, stdout) = check_besydr(program);
				besydr_row(success, &stdout)
			}
			None => BESYDR_NOT_INSTALLED.to_string(),
		};
		block_row("besydr", &row, kw);
	}
	block_line("change later: `octomind configure`, `/model` for one session,");
	block_line(&format!("or edit {}", config_path.display()));
	block_close_ok("configure", None);
	Ok(())
}

fn set_model_names(document: &Document<String>, models: &[String; 2]) -> Result<String> {
	let mut replacements = Vec::new();
	for (path, model) in MODEL_SLOTS.iter().zip(models) {
		let mut item = document.as_item();
		for key in *path {
			item = item
				.get(key)
				.with_context(|| format!("missing {} in config.toml", path.join(".")))?;
		}
		let value = item
			.get("name")
			.and_then(Item::as_value)
			.with_context(|| format!("{}.name: string required", path.join(".")))?;
		if value.as_str().is_none() {
			bail!("{}.name: string required", path.join("."));
		}
		let span = value.span().expect("parsed model names have source spans");
		replacements.push((span, Value::from(model.as_str()).to_string()));
	}
	// Whole-document serialization normalizes line endings; replace only the parsed string tokens.
	replacements.sort_by_key(|(span, _)| std::cmp::Reverse(span.start));
	let mut source = document.raw().to_string();
	for (span, replacement) in replacements {
		source.replace_range(span, &replacement);
	}
	Ok(source)
}

fn setup_title() -> String {
	let intro = [
		name_and_version(),
		"Where should octomind get its models?".bold().to_string(),
	];
	// The icon is drawn with color escapes only; without color it would print as bare block glyphs.
	let mut lines = if colored::control::SHOULD_COLORIZE.should_colorize() {
		icon_beside(&intro)
	} else {
		intro.to_vec()
	};
	lines.extend([
		String::new(),
		format!(
			"{} one sign-in, `auto` picks a model for each job, billed from credits you buy.",
			"Octomind hub:".bold()
		),
		format!("{} use a key you already have.", "Your own provider:".bold()),
		format!(
			"{} choose `{LOCAL_PROVIDER}` for a model server you run. No key needed.",
			"On this computer:".bold()
		),
		KEY_SOURCES_HINT.dimmed().to_string(),
		KEYS_HINT.dimmed().to_string(),
		String::new(),
		"Type to filter, ↑/↓ to move, Enter to choose, Esc to skip."
			.dimmed()
			.to_string(),
	]);
	lines.join("\n")
}

/// A local server works without its key, so setup must not demand one; every other provider needs it.
fn key_required(provider: &ProviderSetupInfo) -> bool {
	provider.name != LOCAL_PROVIDER
}

fn providers_for_setup(
	providers: Vec<ProviderSetupInfo>,
	find_key: impl Fn(&str) -> Result<Option<KeySource>>,
) -> Result<Vec<(ProviderSetupInfo, Option<KeySource>)>> {
	let mut providers = providers
		.into_iter()
		.filter(|provider| provider.name != "octohub")
		.map(|provider| {
			let key = match provider.api_key_env {
				Some(name) => find_key(name)?,
				None => None,
			};
			Ok((provider, key))
		})
		.collect::<Result<Vec<_>>>()?;
	// Of the providers without a key, the one that needs none comes first.
	providers.sort_by_key(|(provider, key)| (key.is_none(), key_required(provider)));
	Ok(providers)
}

fn env_present(name: &str) -> Result<bool> {
	match std::env::var(name) {
		Ok(value) => Ok(!value.trim().is_empty()),
		Err(std::env::VarError::NotPresent) => Ok(false),
		Err(std::env::VarError::NotUnicode(_)) => bail!("{name}: value must be valid Unicode"),
	}
}

/// Files are re-read on each call so a key typed during setup is reported from where it was saved.
fn key_source(name: &str) -> Result<Option<KeySource>> {
	if !env_present(name)? {
		return Ok(None);
	}
	// The file loaded last wins, so check it first.
	if env_file_keys(Path::new(ENV_FILE_NAME))?.contains(name) {
		return Ok(Some(KeySource::ProjectEnvFile));
	}
	if env_file_keys(&get_config_dir()?.join(ENV_FILE_NAME))?.contains(name) {
		return Ok(Some(KeySource::OctomindEnvFile));
	}
	Ok(Some(KeySource::Shell))
}

/// Names a dotenv file sets to a non-empty value; a missing file sets none.
fn env_file_keys(path: &Path) -> Result<HashSet<String>> {
	let entries = match dotenvy::from_path_iter(path) {
		Ok(entries) => entries,
		Err(dotenvy::Error::Io(e)) if e.kind() == io::ErrorKind::NotFound => return Ok(HashSet::new()),
		Err(e) => return Err(e).with_context(|| format!("could not read {}", path.display())),
	};
	let mut keys = HashSet::new();
	for entry in entries {
		let (name, value) = entry.with_context(|| format!("could not parse {}", path.display()))?;
		if !value.trim().is_empty() {
			keys.insert(name);
		}
	}
	Ok(keys)
}

fn setup_labels(providers: &[(ProviderSetupInfo, Option<KeySource>)], hub_signed_in: bool) -> Vec<String> {
	let hub_status = if hub_signed_in {
		"signed in".green()
	} else {
		"sign in, `auto` models, prepaid credits".normal()
	};
	let mut labels = vec![format!(
		"{} {} — {hub_status}",
		"Octomind hub".bold(),
		"(recommended)".bright_magenta()
	)];
	labels.extend(providers.iter().map(|(provider, key)| {
		let name = provider.name.bold();
		match (provider.api_key_env, key) {
			(Some(_), Some(source)) => format!("{name} — {}", format!("key in {}", source.label()).green()),
			// `ollama` calls ollama.com; a server on this computer is `local`.
			(Some(env), None) if provider.name == "ollama" => {
				format!("{name} — {}", format!("Ollama Cloud, needs {env}").dimmed())
			}
			(_, None) if provider.name == LOCAL_PROVIDER => {
				format!("{name} — {}", "a model server on this computer, no key".cyan())
			}
			(Some(env), None) if key_required(provider) => format!("{name} — {}", format!("needs {env}").dimmed()),
			(None, _) if provider.name == "chatgpt" => {
				format!("{name} — {}", "sign in with your ChatGPT plan".cyan())
			}
			_ => name.to_string(),
		}
	}));
	labels.push("Skip for now — keep the current models".dimmed().to_string());
	labels
}

/// Map a row of the first screen to its meaning: hub first, providers, skip last.
fn setup_choice(index: usize, provider_count: usize) -> SetupChoice {
	match index {
		0 => SetupChoice::Hub,
		i if i <= provider_count => SetupChoice::Provider(i - 1),
		_ => SetupChoice::Skip,
	}
}

/// Where the `local` server lists its models. `None` when its chat URL does not tell.
fn local_models_url(chat_url: Option<&str>) -> Option<String> {
	match chat_url.map(str::trim).filter(|url| !url.is_empty()) {
		Some(url) => url
			.strip_suffix("/chat/completions")
			.map(|base| format!("{base}/models")),
		None => Some(LOCAL_MODELS_URL.to_string()),
	}
}

/// Carriage return plus ANSI erase-line.
const CLEAR_LINE: &str = "\r\x1b[2K";
async fn provider_models(provider: &ProviderSetupInfo, url: Option<&str>) -> Result<Vec<String>> {
	let Some(url) = url else {
		return Ok(provider.models.clone());
	};
	eprint!("Loading {}'s model list…", provider.name);
	io::stderr().flush()?;
	let loaded = public_models(url).await;
	// Erase the status line: Esc from the list returns here, and a stale line would name the wrong provider.
	eprint!("{CLEAR_LINE}");
	match loaded {
		Ok(models) => Ok(models),
		// The list is a convenience: typing the id still configures the provider correctly.
		Err(e) => {
			eprintln!(
				"Could not load {}'s model list ({e:#}); type the model id instead.",
				provider.name
			);
			Ok(Vec::new())
		}
	}
}

async fn public_models(url: &str) -> Result<Vec<String>> {
	#[derive(serde::Deserialize)]
	struct Catalog {
		data: Vec<Entry>,
	}
	#[derive(serde::Deserialize)]
	struct Entry {
		id: String,
		#[serde(default)]
		created: i64,
		supported_parameters: Option<Vec<String>>,
	}
	let mut catalog: Catalog = reqwest::Client::new()
		.get(url)
		.timeout(MODELS_URL_TIMEOUT)
		.send()
		.await?
		.error_for_status()?
		.json()
		.await?;
	// Newest first: a fresh setup most likely wants a current model.
	catalog.data.sort_by_key(|entry| std::cmp::Reverse(entry.created));
	// Octomind's agents work through tool calls; a catalog that says a model has no tools is no use here.
	Ok(catalog
		.data
		.into_iter()
		.filter(|entry| match &entry.supported_parameters {
			Some(params) => params.iter().any(|p| p == "tools"),
			None => true,
		})
		.map(|entry| entry.id)
		.collect())
}

/// Collect any missing keys, then the two models. `None` means the user went back to the provider list.
async fn configure_provider(provider: &ProviderSetupInfo) -> Result<Option<[String; 2]>> {
	if provider.name == "chatgpt" {
		login::execute(&LoginArgs {
			target: LoginTarget::Chatgpt,
			force: false,
			no_browser: false,
		})
		.await?;
	}
	for name in provider
		.api_key_env
		.filter(|_| key_required(provider))
		.into_iter()
		.chain(provider.extra_env.iter().copied())
	{
		if !env_present(name)? {
			eprintln!("{} needs {name}. {KEYS_HINT}", provider.name);
			let Some(value) = read_secret(name)? else {
				return Ok(None);
			};
			account::write_env_var(name, &value)?;
			std::env::set_var(name, value);
		}
	}
	let models_url = if provider.name == LOCAL_PROVIDER {
		local_models_url(std::env::var(LOCAL_URL_ENV).ok().as_deref())
	} else {
		provider.models_url.map(str::to_string)
	};
	let catalog = provider_models(provider, models_url.as_deref()).await?;
	let models = choose_models(provider.name, &catalog)?;
	Ok(models.map(|models| models.map(|model| format!("{}:{model}", provider.name))))
}

/// Main and compression models; Esc on the compression list steps back to the main one.
fn choose_models(provider: &str, catalog: &[String]) -> Result<Option<[String; 2]>> {
	loop {
		let Some(main) = choose_model(provider, "main", catalog, None)? else {
			return Ok(None);
		};
		if confirm(
			&format!(
				"Use {main} for compression too? It shortens long conversations; a cheaper model often fits. [Y/n] "
			),
			true,
		)? {
			return Ok(Some([main.clone(), main]));
		}
		if let Some(compression) = choose_model(provider, "compression", catalog, Some(&main))? {
			return Ok(Some([main, compression]));
		}
	}
}

/// `None` means Esc on the model list. A typed model id has no back step.
fn choose_model(provider: &str, slot: &str, models: &[String], default: Option<&str>) -> Result<Option<String>> {
	if !models.is_empty() {
		let mut labels = models.to_vec();
		labels.push(OTHER_MODEL_LABEL.to_string());
		let selected = default
			.and_then(|model| models.iter().position(|m| m == model))
			.unwrap_or(0);
		let title = format!(
			"{}\n\n{}",
			format!("Choose the {slot} model on {provider}.").bold(),
			"Type to filter, ↑/↓ to move, Enter to choose, Esc to go back.".dimmed()
		);
		match pick_index(&title, &labels, selected)? {
			Picked::Index(index) if index < models.len() => return Ok(Some(models[index].clone())),
			Picked::Index(_) => {}
			Picked::Back => return Ok(None),
			Picked::Quit => bail!("setup cancelled"),
		}
	}
	let mut stderr = io::stderr();
	match default {
		Some(model) => write!(stderr, "{slot} model id on {provider} [{model}] (Enter keeps it): ")?,
		None => write!(
			stderr,
			"{slot} model id on {provider}, exactly as {provider} names it: "
		)?,
	}
	stderr.flush()?;
	let mut value = String::new();
	if io::stdin().read_line(&mut value)? == 0 {
		bail!("{slot} model: input ended");
	}
	let value = value.trim();
	match (value.is_empty(), default) {
		(true, Some(model)) => Ok(Some(model.to_string())),
		(true, None) => bail!("{slot} model: a non-empty model id is required"),
		(false, _) => Ok(Some(value.to_string())),
	}
}

/// Yes/no question on stderr; Enter means `default`.
fn confirm(question: &str, default: bool) -> Result<bool> {
	let mut stderr = io::stderr();
	write!(stderr, "{question}")?;
	stderr.flush()?;
	let mut answer = String::new();
	if io::stdin().read_line(&mut answer)? == 0 {
		bail!("input ended");
	}
	parse_yes(&answer, default)
}

fn parse_yes(answer: &str, default: bool) -> Result<bool> {
	match answer.trim().to_ascii_lowercase().as_str() {
		"" => Ok(default),
		"y" | "yes" => Ok(true),
		"n" | "no" => Ok(false),
		other => bail!("answer y or n, got `{other}`"),
	}
}

/// Program of the enabled Besydr entry in `config`, its `{{ENV:KEY}}` values filled in.
fn besydr_command(config: &str) -> Result<Option<String>> {
	#[derive(serde::Deserialize)]
	struct Plugins {
		#[serde(default)]
		plugins: Vec<PluginConfig>,
	}
	let parsed: Plugins = toml::from_str(config).context("could not read the plugins in config.toml")?;
	Ok(parsed
		.plugins
		.into_iter()
		.find(|plugin| plugin.name == DEFAULT_PLUGIN_NAME && plugin.enabled)
		.and_then(|plugin| plugin.command)
		.map(|command| resolve_env_placeholders(&command)))
}

/// `Some(None)`: the config lists Besydr, but its program is not on this machine.
fn find_besydr(config: &str) -> Result<Option<Option<PathBuf>>> {
	match besydr_command(config)? {
		Some(command) => Ok(Some(find_installed(&command, DEFAULT_PLUGIN_NAME)?)),
		None => Ok(None),
	}
}

/// The Besydr program to ask about. The hub already gives Besydr its models, and
/// setup never downloads a program that is missing.
fn besydr_to_offer<'a>(choice: &SetupChoice, besydr: &'a Option<Option<PathBuf>>) -> Option<&'a Path> {
	match choice {
		SetupChoice::Provider(_) => besydr.as_ref()?.as_deref(),
		SetupChoice::Hub | SetupChoice::Skip => None,
	}
}

fn offer_besydr_setup(program: &Path) -> Result<()> {
	let (success, stdout) = check_besydr(program);
	if !confirm(&besydr_question(check_line(success, &stdout)), false)? {
		return Ok(());
	}
	let status = std::process::Command::new(program)
		.arg("configure")
		.status()
		.with_context(|| format!("could not start {}", program.display()))?;
	if !status.success() {
		bail!("`besydr configure` ended with {status}");
	}
	Ok(())
}

fn besydr_question(now: Option<&str>) -> String {
	let now = now.map(|line| format!("Now: {line}\n")).unwrap_or_default();
	format!("{BESYDR_INTRO}{now}{BESYDR_PROMPT}")
}

/// Exit status and standard output of `besydr config --check`. A program that
/// cannot be started reads as a failed check.
fn check_besydr(program: &Path) -> (bool, String) {
	match std::process::Command::new(program).args(["config", "--check"]).output() {
		Ok(output) => (
			output.status.success(),
			String::from_utf8_lossy(&output.stdout).into_owned(),
		),
		Err(_) => (false, String::new()),
	}
}

/// The line the check reported, or `None` when it failed: an older Besydr
/// without the flag and a broken config print no such line.
fn check_line(success: bool, stdout: &str) -> Option<&str> {
	let prefix = if success { BESYDR_ON_PREFIX } else { BESYDR_OFF_PREFIX };
	Some(stdout.trim()).filter(|line| line.starts_with(prefix))
}

fn besydr_row(success: bool, stdout: &str) -> String {
	let Some(line) = check_line(success, stdout) else {
		return BESYDR_CHECK_FAILED.to_string();
	};
	match line.strip_prefix(BESYDR_OFF_PREFIX) {
		Some(reason) => format!("off, needs a hub login or its own key ({reason})"),
		None => line.to_string(),
	}
}

#[cfg(test)]
#[path = "configure_tests.rs"]
mod tests;

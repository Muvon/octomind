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

//! Tests for `octomind login`: argument parsing plus the full device flow run
//! against a local HTTP stub speaking the kisscore `[err, data]` envelope.
//! Env-touching tests are `#[serial]` because env vars are process-global.

use super::*;
use crate::commands::test_support::EnvGuard;
use clap::Parser;
use octomind::account::{self, Session};
use serial_test::serial;
use std::collections::VecDeque;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const DATA_DIR_KEY: &str = "OCTOMIND_DATA_DIR";

fn sandbox(tag: &str) -> std::path::PathBuf {
	let dir = std::env::temp_dir().join(format!("octomind-login-{tag}-{}", std::process::id()));
	std::fs::create_dir_all(&dir).expect("create sandbox data dir");
	dir
}

fn env_ok(data: serde_json::Value) -> String {
	serde_json::json!([null, data]).to_string()
}

fn env_err(code: &str) -> String {
	serde_json::json!([code, null]).to_string()
}

/// One-shot-per-connection HTTP stub serving raw bodies in order.
async fn spawn_api(bodies: Vec<String>) -> String {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind stub");
	let addr = listener.local_addr().expect("stub addr");
	let queue = std::sync::Arc::new(std::sync::Mutex::new(VecDeque::from(bodies)));

	tokio::spawn(async move {
		while let Ok((mut sock, _)) = listener.accept().await {
			let queue = queue.clone();
			tokio::spawn(async move {
				let mut buf = Vec::new();
				let mut tmp = [0u8; 8192];
				let header_end = loop {
					let n = sock.read(&mut tmp).await.unwrap_or(0);
					if n == 0 {
						return;
					}
					buf.extend_from_slice(&tmp[..n]);
					if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
						break pos + 4;
					}
				};
				let headers = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
				let content_length: usize = headers
					.lines()
					.find_map(|l| l.strip_prefix("content-length:"))
					.and_then(|v| v.trim().parse().ok())
					.unwrap_or(0);
				while buf.len() < header_end + content_length {
					let n = sock.read(&mut tmp).await.unwrap_or(0);
					if n == 0 {
						break;
					}
					buf.extend_from_slice(&tmp[..n]);
				}
				let body = queue
					.lock()
					.expect("stub queue")
					.pop_front()
					.unwrap_or_else(|| "[null, null]".to_string());
				let response = format!(
					"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
					body.len(),
					body
				);
				let _ = sock.write_all(response.as_bytes()).await;
				let _ = sock.shutdown().await;
			});
		}
	});

	format!("http://{addr}")
}

#[derive(clap::Parser)]
struct Cli {
	#[command(flatten)]
	args: LoginArgs,
}

#[test]
fn login_args_parse_flags_and_default_to_off() {
	let cli = Cli::try_parse_from(["octomind"]).expect("bare login parses");
	assert_eq!(cli.args.target, LoginTarget::Octomind);
	assert!(!cli.args.force);
	assert!(!cli.args.no_browser);

	let cli = Cli::try_parse_from(["octomind", "--force", "--no-browser"]).expect("flags parse");
	assert!(cli.args.force);
	assert!(cli.args.no_browser);
}

#[test]
fn login_args_select_the_chatgpt_target() {
	let cli = Cli::try_parse_from(["octomind", "chatgpt", "--no-browser"]).expect("chatgpt parses");
	assert_eq!(cli.args.target, LoginTarget::Chatgpt);
	assert!(cli.args.no_browser);

	assert!(Cli::try_parse_from(["octomind", "gemini"]).is_err());
}

#[tokio::test]
#[serial]
async fn execute_reports_an_existing_session_without_minting_new_credentials() {
	let _env = EnvGuard::new(&[DATA_DIR_KEY, account::API_URL_ENV, account::HUB_KEY_ENV]);
	let dir = sandbox("already");
	std::env::set_var(DATA_DIR_KEY, &dir);
	std::env::remove_var(account::HUB_KEY_ENV);
	let url = spawn_api(vec![env_ok(
		serde_json::json!({"email": "dev@example.com", "plan": "pro"}),
	)])
	.await;
	std::env::set_var(account::API_URL_ENV, &url);
	account::save_session(&Session {
		jwt: "j1".into(),
		refresh_token: "r1".into(),
		api_url: url.clone(),
	})
	.expect("seed session");

	execute(&LoginArgs {
		target: LoginTarget::Octomind,
		force: false,
		no_browser: false,
	})
	.await
	.expect("already-signed-in is a clean exit");

	let config_dir = octomind::directories::get_config_dir().expect("config dir");
	assert!(
		!config_dir.join(".env").exists(),
		"early return must not touch the hub key"
	);
}

#[tokio::test]
#[serial]
async fn execute_completes_the_device_flow_and_stores_credentials() {
	let _env = EnvGuard::new(&[DATA_DIR_KEY, account::API_URL_ENV, account::HUB_KEY_ENV]);
	let dir = sandbox("full-flow");
	std::env::set_var(DATA_DIR_KEY, &dir);
	std::env::remove_var(account::HUB_KEY_ENV);
	let url = spawn_api(vec![
		env_ok(serde_json::json!({
			"device_code": "dc-1",
			"user_code": "AB12-CD34",
			"verification_url": "https://octomind.run/app/login/cli?code=AB12-CD34",
			"verification_url_complete": "https://octomind.run/app/login/cli?code=AB12-CD34&complete",
			"interval": 1
		})),
		env_ok(serde_json::json!({
			"api_key": "hk-1",
			"jwt": "jwt-1",
			"refresh_token": "r-1",
			"key_name": "octomind-cli-x1"
		})),
		env_ok(serde_json::json!({"email": "dev@example.com", "plan": "pro"})),
	])
	.await;
	std::env::set_var(account::API_URL_ENV, &url);

	execute(&LoginArgs {
		target: LoginTarget::Octomind,
		force: true,
		no_browser: true,
	})
	.await
	.expect("device flow completes against the stub");

	let config_dir = octomind::directories::get_config_dir().expect("config dir");
	let env_body = std::fs::read_to_string(config_dir.join(".env")).expect(".env written");
	assert!(env_body.contains("OCTOHUB_API_KEY=\"hk-1\""), "{env_body}");
	let s = account::session().expect("panel session stored");
	assert_eq!(s.jwt, "jwt-1");
	assert_eq!(s.refresh_token, "r-1");
}

#[tokio::test]
#[serial]
async fn execute_surfaces_a_failed_login_start() {
	let _env = EnvGuard::new(&[DATA_DIR_KEY, account::API_URL_ENV]);
	let dir = sandbox("start-fail");
	std::env::set_var(DATA_DIR_KEY, &dir);
	let url = spawn_api(vec![env_err("boom")]).await;
	std::env::set_var(account::API_URL_ENV, &url);

	let err = execute(&LoginArgs {
		target: LoginTarget::Octomind,
		force: true,
		no_browser: true,
	})
	.await
	.expect_err("start failure propagates");
	assert!(err.to_string().contains("could not start login: boom"), "{err}");
}

#[tokio::test]
async fn saved_chatgpt_account_requires_successful_validation() {
	let account = chatgpt::Account {
		email: Some("dev@example.com".to_string()),
	};
	let validated = validated_chatgpt_account(Some(account), std::future::ready(Ok(Vec::new())))
		.await
		.expect("validated saved account");
	assert_eq!(validated.unwrap().email.as_deref(), Some("dev@example.com"));
}

#[tokio::test]
async fn rejected_chatgpt_session_does_not_report_signed_in() {
	let account = chatgpt::Account { email: None };
	let error = validated_chatgpt_account(Some(account), std::future::ready(Err(anyhow::anyhow!("invalid_grant"))))
		.await
		.expect_err("saved credentials alone are not a valid session");
	assert!(error.to_string().contains("octomind login chatgpt --force"));
	assert!(format!("{error:#}").contains("invalid_grant"));
}

#[tokio::test]
async fn missing_chatgpt_account_does_not_make_a_validation_request() {
	let account = validated_chatgpt_account(None, async { panic!("no saved account to validate") })
		.await
		.expect("start browser login instead");
	assert!(account.is_none());
}

#[test]
fn account_row_names_the_email_or_says_it_is_missing() {
	let named = chatgpt::Account {
		email: Some("dev@example.com".to_string()),
	};
	assert_eq!(email_label(&named), "dev@example.com");

	// A plan can be signed in without an email on the account; the row still has to read.
	let unnamed = chatgpt::Account { email: None };
	assert_eq!(email_label(&unnamed), "(no email on the account)");
}

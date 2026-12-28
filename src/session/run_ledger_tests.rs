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

fn response(cost: Option<f64>) -> Entry {
	Entry {
		step: String::new(),
		cost,
		aux: false,
		tokens: Tokens {
			input: 10,
			output: 2,
			..Default::default()
		},
	}
}

fn ledger_with(limit: Option<f64>, costs: &[Option<f64>]) -> (Ledger, tempfile::TempDir) {
	let (ledger, dir) = Ledger::create(limit).expect("create ledger");
	for cost in costs {
		ledger.append(response(*cost)).expect("append");
	}
	(ledger, dir)
}

#[test]
fn a_ledger_without_a_limit_only_records() {
	let (ledger, _dir) = ledger_with(None, &[Some(100.0), None]);
	assert!(!ledger.limit_reached().unwrap());
	assert!(ledger.budgets().unwrap().is_empty());
	assert_eq!(ledger.entries().unwrap().len(), 2);
}

#[test]
fn the_limit_is_reached_exactly_and_an_unknown_price_counts_as_zero() {
	for (limit, costs, reached) in [
		(1.0, vec![], false),
		(1.0, vec![Some(0.999)], false),
		(1.0, vec![Some(0.5), Some(0.5)], true),
		(1.0, vec![Some(1.001)], true),
		// Both sums fall short of the limit in floating point.
		(0.8, vec![Some(0.7), Some(0.1)], true),
		(0.3, vec![Some(0.1), Some(0.2)], true),
		(0.0, vec![], true),
		(0.0000000005, vec![], false),
		(0.0000000005, vec![None], false),
		(0.0000000005, vec![Some(0.0000000005)], true),
		(0.0000000005, vec![Some(0.0000000006)], true),
		(1.0, vec![None], false),
		(1.0, vec![Some(0.999), None], false),
		(1.0, vec![None, Some(1.0)], true),
	] {
		let (ledger, _dir) = ledger_with(Some(limit), &costs);
		assert_eq!(ledger.limit_reached().unwrap(), reached, "{limit} {costs:?}");
	}
}

/// Spending of `step`.
fn spend(ledger: &Ledger, step: &str, cost: f64) {
	at(ledger, step).append(response(Some(cost))).unwrap();
}

fn at(ledger: &Ledger, step: &str) -> Ledger {
	Ledger {
		step: step.to_string(),
		..ledger.clone()
	}
}

#[test]
fn a_limit_counts_and_binds_only_the_steps_below_it() {
	let (run, _dir) = Ledger::create(Some(2.0)).unwrap();
	spend(&run, "0", 0.75);
	at(&run, "1/42.").add_limit(0.5).unwrap();
	let states = |steps: [&str; 4]| steps.map(|step| at(&run, step).limit_reached().unwrap());
	let steps = ["0", "1", "1/42.0", "1/4"];

	// What the run and the step beside it have spent is not the nested workflow's.
	spend(&run, "0", 0.25);
	spend(&run, "1", 0.125);
	assert_eq!(states(steps), [false; 4]);
	spend(&run, "1/42.0", 0.25);
	spend(&run, "1/42.1/77.0", 0.125);
	assert_eq!(states(steps), [false; 4], "0.375 of 0.5");
	spend(&run, "1/42.1", 0.125);
	assert_eq!(
		states(steps),
		[false, false, true, false],
		"only the nested workflow has reached its limit"
	);
	assert_eq!(
		at(&run, "1/42.0").budgets().unwrap(),
		[
			Budget {
				limit: 2.0,
				spent: 1.625
			},
			Budget { limit: 0.5, spent: 0.5 }
		]
	);
	spend(&run, "0", 0.375);
	assert_eq!(states(steps), [true; 4], "the run's own limit binds all of them");
}

#[test]
fn entries_carry_the_step_of_the_ledger_that_wrote_them() {
	let (ledger, _dir) = Ledger::create(None).unwrap();
	let step = Ledger {
		step: "2".to_string(),
		..ledger.clone()
	};
	let mut written = response(None);
	written.aux = true;
	step.append(written.clone()).unwrap();
	written.step = "2".to_string();
	assert_eq!(ledger.entries().unwrap(), [written]);
}

#[test]
fn a_line_still_being_written_is_not_read_and_a_broken_one_is_an_error() {
	let (ledger, _dir) = ledger_with(Some(1.0), &[Some(0.25)]);
	let mut file = std::fs::OpenOptions::new().append(true).open(&ledger.path).unwrap();
	file.write_all(b"\t9.0").unwrap();
	assert_eq!(
		ledger.budgets().unwrap(),
		[Budget {
			limit: 1.0,
			spent: 0.25
		}]
	);
	file.write_all(b"\n").unwrap();
	let error = ledger.limit_reached().unwrap_err();
	assert!(error.to_string().contains("malformed"), "{error:#}");
}

#[test]
fn a_broken_limit_is_an_error_and_never_no_limit() {
	for usd in [f64::NAN, f64::INFINITY] {
		let (ledger, _dir) = Ledger::create(Some(usd)).unwrap();
		let error = ledger.limit_reached().unwrap_err();
		assert!(error.to_string().contains("malformed"), "{error:#}");
	}
}

#[test]
fn a_ledger_that_cannot_be_read_is_an_error() {
	let (ledger, dir) = Ledger::create(Some(1.0)).unwrap();
	drop(dir);
	assert!(ledger.limit_reached().is_err());
	assert!(ledger.append(response(Some(0.1))).is_err());
}

#[cfg(unix)]
#[test]
fn the_ledger_is_private_and_removed_with_its_directory() {
	use std::os::unix::fs::PermissionsExt;
	let (ledger, dir) = Ledger::create(None).unwrap();
	let mode = |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
	assert_eq!(mode(&ledger.path), 0o600);
	assert_eq!(mode(dir.path()), 0o700);
	drop(dir);
	assert!(!ledger.path.exists());
}

#[test]
fn a_child_process_gets_the_ledger_through_its_environment() {
	let (ledger, _dir) = Ledger::create(Some(0.5)).unwrap();
	let mut command = tokio::process::Command::new("unused");
	ledger.apply(&mut command);
	let env: std::collections::HashMap<_, _> = command.as_std().get_envs().collect();
	let value = |name: &str| env[std::ffi::OsStr::new(name)];
	assert_eq!(value(PATH_ENV), Some(ledger.path.as_os_str()));
	assert_eq!(value(STEP_ENV), Some(std::ffi::OsStr::new("")));
}

fn exchange(cost: Option<f64>) -> ProviderExchange {
	let usage = cost.map(|cost| serde_json::json!({"cost": cost}));
	ProviderExchange {
		request: serde_json::Value::Null,
		response: serde_json::json!({ "usage": usage }),
		timestamp: 0,
		usage: None,
		provider: "ollama".to_string(),
		rate_limit_headers: None,
	}
}

#[tokio::test]
async fn a_response_without_a_price_marks_its_session_unpriced() {
	crate::session::external_spend::isolated(async {
		let (ledger, _dir) = Ledger::create(None).unwrap();
		book(Some(&ledger), &exchange(Some(0.25)), ModelPurpose::Main).unwrap();
		assert!(!crate::session::external_spend::take_for("none").unpriced);
		book(Some(&ledger), &exchange(None), ModelPurpose::Compression).unwrap();
		let entries = ledger.entries().unwrap();
		assert_eq!(
			(entries[0].cost, entries[0].aux, entries[1].cost, entries[1].aux),
			(Some(0.25), false, None, true)
		);
		assert!(crate::session::external_spend::take_for("none").unpriced);
	})
	.await;
}

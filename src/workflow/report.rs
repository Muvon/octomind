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

//! What a workflow run tells its caller with `--format jsonl`: `workflow_report` events while it goes on and at its end,
//! and one closing `cost` event when it has finished.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use serde_json::Value;

use crate::protocol::{CostPayload, ServerMessage};
use crate::session::run_ledger::{Entry, Ledger, Tokens};

/// How often a run in flight looks for new spending to report.
const PROGRESS_INTERVAL: Duration = Duration::from_secs(5);

/// Not `cost`: callers take that one as the end of a finished run.
const REPORT_EVENT: &str = "workflow_report";

/// The state of a step that has started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StepResult {
	Running,
	Ok,
	Failed,
	CostLimit,
}

/// The bill of a set of ledger entries.
#[derive(Default)]
struct Bill {
	cost: f64,
	aux_cost: f64,
	/// The price of some request is not known. It counts as 0.
	unpriced: bool,
	/// The agents' own turns.
	tokens: Tokens,
	/// Helper requests: compression and supervision.
	aux_tokens: Tokens,
}

impl Bill {
	fn add(&mut self, entry: &Entry) {
		self.unpriced |= entry.cost.is_none();
		let cost = entry.cost.unwrap_or(0.0);
		self.cost += cost;
		if entry.aux {
			self.aux_cost += cost;
			self.aux_tokens.add(&entry.tokens);
		} else {
			self.tokens.add(&entry.tokens);
		}
	}

	fn payload(&self) -> CostPayload {
		CostPayload {
			session_tokens: self.tokens.total(),
			session_cost: self.cost,
			input_tokens: self.tokens.input,
			output_tokens: self.tokens.output,
			cache_read_tokens: self.tokens.cache_read,
			cache_write_tokens: self.tokens.cache_write,
			reasoning_tokens: self.tokens.reasoning,
			aux_input_tokens: self.aux_tokens.input,
			aux_output_tokens: self.aux_tokens.output + self.aux_tokens.reasoning,
			aux_cost: self.aux_cost,
			unpriced: self.unpriced,
			supervisor_accounting: Default::default(),
			// There is no single resumable session for a workflow.
			session_id: String::new(),
			pending_work: false,
			cancelled: false,
			end_reason: None,
			request_id: None,
		}
	}
}

/// The bill and the state of every step, shared between the executor and the task that
/// reports while a step works.
#[derive(Clone, Default)]
pub(super) struct Reporter {
	/// What the run has spent and may spend, shared with every process of it. Its
	/// `step` is the tag prefix of this workflow's steps.
	pub(super) ledger: Option<Ledger>,
	/// Steps that run a model, in declaration order. A step's index is its tag.
	pub(super) step_names: Vec<String>,
	/// Latest state of each step that started.
	results: Arc<Mutex<HashMap<String, StepResult>>>,
}

impl Reporter {
	pub(super) fn new(step_names: Vec<String>, ledger: Ledger) -> Self {
		Self {
			ledger: Some(ledger),
			step_names,
			results: Default::default(),
		}
	}

	pub(super) fn note(&self, step: &str, result: StepResult) {
		self.results
			.lock()
			.expect("no holder panics")
			.insert(step.to_string(), result);
	}

	/// The bill of the run, and of each step in `step_names`.
	fn bills(&self) -> Result<(Bill, Vec<Bill>)> {
		let mut total = Bill::default();
		let mut steps: Vec<Bill> = self.step_names.iter().map(|_| Bill::default()).collect();
		let Some(ledger) = &self.ledger else {
			return Ok((total, steps));
		};
		for entry in &ledger.entries()? {
			// A nested workflow reports only the steps it ran itself.
			let Some(tag) = entry.step.strip_prefix(&ledger.step) else {
				continue;
			};
			total.add(entry);
			let index = tag.split('/').next().and_then(|index| index.parse::<usize>().ok());
			if let Some(step) = index.and_then(|index| steps.get_mut(index)) {
				step.add(entry);
			}
		}
		Ok((total, steps))
	}

	/// The `cost` event that closes a finished run.
	pub(super) fn cost(&self) -> Result<ServerMessage> {
		Ok(ServerMessage::Cost(self.bills()?.0.payload()))
	}

	/// The report of the run. `end_reason` is `None` while the run goes on.
	pub(super) fn event(&self, end_reason: Option<&str>) -> Result<Value> {
		let (total, steps) = self.bills()?;
		let results = self.results.lock().expect("no holder panics");
		let steps: Vec<Value> = self
			.step_names
			.iter()
			.zip(&steps)
			.map(|(name, bill)| {
				let result = match (results.get(name), end_reason) {
					(None, None) => "pending",
					(None, Some(_)) => "skipped",
					(Some(StepResult::Ok), _) => "ok",
					(Some(StepResult::CostLimit), _) => "cost_limit",
					(Some(StepResult::Failed), _) => "failed",
					(Some(StepResult::Running), None) => "running",
					(Some(StepResult::Running), Some("canceled")) => "canceled",
					(Some(StepResult::Running), Some(_)) => "failed",
				};
				let mut step = serde_json::json!({
					"name": name,
					"cost": bill.cost,
					"tokens": bill.tokens.total(),
					"result": result,
				});
				if bill.unpriced {
					step["unpriced"] = true.into();
				}
				step
			})
			.collect();

		let mut event = serde_json::to_value(CostPayload {
			end_reason: end_reason.map(str::to_string),
			..total.payload()
		})?;
		event["type"] = REPORT_EVENT.into();
		event["steps"] = steps.into();
		Ok(event)
	}

	/// Print a report whenever the spending has grown, so the caller sees a long
	/// step work. Ends only when it is aborted.
	pub(super) async fn watch(self) {
		let mut known = 0;
		loop {
			tokio::time::sleep(PROGRESS_INTERVAL).await;
			let size = self
				.ledger
				.as_ref()
				.and_then(|ledger| std::fs::metadata(&ledger.path).ok())
				.map_or(0, |file| file.len());
			if size == known {
				continue;
			}
			known = size;
			match self.event(None) {
				Ok(event) => crate::println!("{event}"),
				Err(error) => crate::log_error!("The run's progress cannot be reported: {:#}", error),
			}
		}
	}
}

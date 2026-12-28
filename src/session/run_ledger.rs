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

//! What one unattended run has spent, shared by every process that works for it.
//!
//! A run is many processes: each workflow step is its own `octomind run`, and a
//! step may start helpers of its own. The process that starts the run creates one
//! private file and passes its path to the others through the environment. Every
//! model response appends one line to it, and every model request first adds the
//! file up, so the limit binds all of them together. The overshoot is at most one
//! request per process that is already waiting for an answer.

use std::io::Write;
use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::providers::{ModelPurpose, ProviderExchange};

pub const PATH_ENV: &str = "OCTOMIND_RUN_LEDGER";
/// Which step the process works for, so the run can report each step apart.
pub const STEP_ENV: &str = "OCTOMIND_RUN_STEP";

/// Costs are summed as floats: 0.7 + 0.1 must count as reaching 0.8.
pub const COST_TOLERANCE: f64 = 1e-9;
/// Starts a line that holds a limit. No step has this tag.
const LIMIT_LINE: &str = "limit";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tokens {
	pub input: u64,
	pub output: u64,
	pub cache_read: u64,
	pub cache_write: u64,
	pub reasoning: u64,
}

impl Tokens {
	pub fn total(&self) -> u64 {
		self.input + self.output + self.cache_read + self.cache_write + self.reasoning
	}

	pub fn add(&mut self, other: &Self) {
		self.input += other.input;
		self.output += other.output;
		self.cache_read += other.cache_read;
		self.cache_write += other.cache_write;
		self.reasoning += other.reasoning;
	}
}

/// One model response.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
	pub step: String,
	/// `None`: the price of the request is not known. It counts as 0.
	pub cost: Option<f64>,
	/// A helper request (compression, supervision) and not the agent's own turn.
	pub aux: bool,
	pub tokens: Tokens,
}

impl Entry {
	fn to_line(&self) -> String {
		let cost = self.cost.map_or_else(|| "?".to_string(), |cost| cost.to_string());
		let Tokens {
			input,
			output,
			cache_read,
			cache_write,
			reasoning,
		} = self.tokens;
		format!(
			"{}\t{cost}\t{}\t{input}\t{output}\t{cache_read}\t{cache_write}\t{reasoning}\n",
			self.step,
			u8::from(self.aux),
		)
	}

	fn parse(line: &str) -> Option<Self> {
		let mut fields = line.split('\t');
		let step = fields.next()?.to_string();
		let cost = match fields.next()? {
			"?" => None,
			cost => Some(cost.parse::<f64>().ok().filter(|cost| cost.is_finite())?),
		};
		let aux = fields.next()? == "1";
		let mut number = || fields.next()?.parse::<u64>().ok();
		let tokens = Tokens {
			input: number()?,
			output: number()?,
			cache_read: number()?,
			cache_write: number()?,
			reasoning: number()?,
		};
		Some(Self {
			step,
			cost,
			aux,
			tokens,
		})
	}
}

/// A limit in the file. It binds the processes whose step begins with `scope` and counts what they spend, so the limit of
/// a workflow that a step started does not count the steps beside it.
struct Limit {
	scope: String,
	usd: f64,
}

impl Limit {
	fn parse(line: &str) -> Option<Self> {
		let (scope, usd) = line.split_once('\t')?;
		Some(Self {
			scope: scope.to_string(),
			usd: usd.parse().ok().filter(|usd: &f64| usd.is_finite())?,
		})
	}
}

/// A limit and what has been spent under it, in USD.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Budget {
	pub limit: f64,
	pub spent: f64,
}

impl Budget {
	/// Whether no further request may go out.
	pub fn reached(&self) -> bool {
		// With no spend, there is no rounding error to tolerate.
		self.spent >= self.limit || (self.spent != 0.0 && self.spent + COST_TOLERANCE >= self.limit)
	}

	/// Spending exactly the limit and finishing is within it.
	pub fn exceeded(&self) -> bool {
		self.spent > self.limit + COST_TOLERANCE
	}
}

#[derive(Debug, Clone)]
pub struct Ledger {
	pub path: PathBuf,
	pub step: String,
}

impl Ledger {
	/// A new ledger in a private directory, removed when the guard drops. Without a limit it only records.
	pub fn create(limit: Option<f64>) -> Result<(Self, tempfile::TempDir)> {
		let mut builder = tempfile::Builder::new();
		builder.prefix("octomind-run-");
		let mut options = std::fs::OpenOptions::new();
		options.write(true).create_new(true);
		#[cfg(unix)]
		{
			use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
			builder.permissions(std::fs::Permissions::from_mode(0o700));
			options.mode(0o600);
		}
		let dir = builder.tempdir().context("failed to create the run ledger directory")?;
		let path = dir.path().join("ledger");
		options.open(&path).context("failed to create the run ledger")?;
		let ledger = Self {
			path,
			step: String::new(),
		};
		if let Some(limit) = limit {
			ledger.add_limit(limit)?;
		}
		Ok((ledger, dir))
	}

	/// The ledger the environment names.
	fn from_env() -> Option<Self> {
		Some(Self {
			path: std::env::var_os(PATH_ENV)?.into(),
			step: std::env::var(STEP_ENV).unwrap_or_default(),
		})
	}

	/// Hand the ledger to a child process.
	pub fn apply(&self, command: &mut tokio::process::Command) {
		command.env(PATH_ENV, &self.path).env(STEP_ENV, &self.step);
	}

	fn write(&self, line: &str) -> Result<()> {
		// One write in append mode: lines of concurrent processes do not mix.
		std::fs::OpenOptions::new()
			.append(true)
			.open(&self.path)
			.and_then(|mut file| file.write_all(line.as_bytes()))
			.with_context(|| format!("failed to write the run ledger {}", self.path.display()))
	}

	pub fn append(&self, mut entry: Entry) -> Result<()> {
		entry.step.clone_from(&self.step);
		self.write(&entry.to_line())
	}

	/// Limit what this step and everything below it may spend from now on.
	pub fn add_limit(&self, usd: f64) -> Result<()> {
		self.write(&format!("{LIMIT_LINE}\t{}\t{usd}\n", self.step))
	}

	fn read(&self) -> Result<(Vec<Entry>, Vec<Limit>)> {
		let content = std::fs::read_to_string(&self.path)
			.with_context(|| format!("failed to read the run ledger {}", self.path.display()))?;
		let (mut entries, mut limits) = (Vec::new(), Vec::new());
		// A line without its newline is still being written.
		for line in content.split_inclusive('\n').filter_map(|line| line.strip_suffix('\n')) {
			let known = match line.split_once('\t') {
				Some((LIMIT_LINE, limit)) => Limit::parse(limit).map(|limit| limits.push(limit)),
				_ => Entry::parse(line).map(|entry| entries.push(entry)),
			};
			known.with_context(|| format!("malformed run ledger line: {line}"))?;
		}
		Ok((entries, limits))
	}

	pub fn entries(&self) -> Result<Vec<Entry>> {
		Ok(self.read()?.0)
	}

	/// The limits that bind this step.
	pub fn budgets(&self) -> Result<Vec<Budget>> {
		let (entries, limits) = self.read()?;
		Ok(limits
			.iter()
			.filter(|limit| self.step.starts_with(&limit.scope))
			.map(|limit| Budget {
				limit: limit.usd,
				spent: entries
					.iter()
					.filter(|entry| entry.step.starts_with(&limit.scope))
					.filter_map(|entry| entry.cost)
					.sum(),
			})
			.collect())
	}

	/// Whether no further request may go out.
	pub fn limit_reached(&self) -> Result<bool> {
		Ok(self.budgets()?.iter().any(Budget::reached))
	}
}

#[cfg(test)]
tokio::task_local! { static TEST_LEDGER: Ledger; }

#[cfg(test)]
pub(crate) async fn with_ledger<F: std::future::Future>(ledger: Ledger, future: F) -> F::Output {
	TEST_LEDGER.scope(ledger, future).await
}

/// The ledger of the run this process works for, when there is one.
pub fn current() -> Result<Option<Ledger>> {
	#[cfg(test)]
	if let Ok(ledger) = TEST_LEDGER.try_with(Clone::clone) {
		return Ok(Some(ledger));
	}
	Ok(Ledger::from_env())
}

/// What a response cost, from the normalized usage or else the provider's own reply.
fn exchange_cost(exchange: &ProviderExchange) -> Option<f64> {
	exchange.usage.as_ref().and_then(|usage| usage.cost).or_else(|| {
		exchange
			.response
			.get("usage")
			.and_then(|usage| usage.get("cost"))
			.and_then(serde_json::Value::as_f64)
	})
}

/// Count a model response: in the session when its price is unknown, and in the
/// run ledger when there is one.
pub fn book(ledger: Option<&Ledger>, exchange: &ProviderExchange, purpose: ModelPurpose) -> Result<()> {
	let cost = exchange_cost(exchange);
	if cost.is_none() {
		crate::session::external_spend::record_unpriced();
	}
	let Some(ledger) = ledger else {
		return Ok(());
	};
	let tokens = exchange.usage.as_ref().map(|usage| Tokens {
		input: usage.input_tokens,
		output: usage.output_tokens,
		cache_read: usage.cache_read_tokens,
		cache_write: usage.cache_write_tokens,
		reasoning: usage.reasoning_tokens,
	});
	ledger.append(Entry {
		step: String::new(),
		cost,
		aux: purpose != ModelPurpose::Main,
		tokens: tokens.unwrap_or_default(),
	})
}

#[cfg(test)]
#[path = "run_ledger_tests.rs"]
mod tests;

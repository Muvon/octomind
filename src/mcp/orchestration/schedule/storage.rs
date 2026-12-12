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

//! Schedule storage: entries, store operations, and time parsing.

use anyhow::{bail, Result};
use chrono::{DateTime, Duration, Local, NaiveTime};
use serde::{Deserialize, Serialize};

/// How an entry decides to fire.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum TriggerMode {
	/// Fire at `trigger_at` (and repeat by `interval_secs` if set).
	#[default]
	Time,
	/// Fire when the session becomes idle. `trigger_at` is a placeholder.
	/// `interval_secs = Some(_)` means "fire every idle"; `None` means one-shot.
	Idle,
}

/// A direct tool invocation captured when a task is scheduled.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduledToolCall {
	pub name: String,
	pub arguments: serde_json::Value,
}

/// What a scheduled task executes when triggered.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ScheduleAction {
	Message {
		message: String,
	},
	ToolCall {
		tool_call: ScheduledToolCall,
		workdir: std::path::PathBuf,
	},
}

/// A single scheduled task.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScheduleEntry {
	/// Stable schedule handle; old snapshots retain their original IDs.
	pub id: String,
	/// Human-readable description of what this task is about.
	pub description: String,
	/// Message or direct tool invocation to execute when triggered.
	#[serde(flatten)]
	pub action: ScheduleAction,
	/// When to fire this entry. Meaningless when `trigger_mode == Idle`.
	pub trigger_at: DateTime<Local>,
	/// When this entry was created.
	pub created_at: DateTime<Local>,
	/// For time mode: repeat every this many seconds after firing.
	/// For idle mode: any `Some(_)` means "repeat on every idle"; `None` is one-shot.
	pub interval_secs: Option<i64>,
	/// How this entry fires. Defaults to `Time` for back-compat with old snapshots.
	#[serde(default)]
	pub trigger_mode: TriggerMode,
}

impl ScheduleEntry {
	pub fn new(
		id: String,
		description: String,
		action: ScheduleAction,
		trigger_at: DateTime<Local>,
		interval_secs: Option<i64>,
	) -> Self {
		Self {
			id,
			description,
			action,
			trigger_at,
			created_at: Local::now(),
			interval_secs,
			trigger_mode: TriggerMode::Time,
		}
	}

	/// Build an idle-mode entry. `repeating = true` fires on every idle until removed.
	pub fn new_idle(id: String, description: String, action: ScheduleAction, repeating: bool) -> Self {
		Self {
			id,
			description,
			action,
			trigger_at: Local::now(),
			created_at: Local::now(),
			interval_secs: if repeating { Some(0) } else { None },
			trigger_mode: TriggerMode::Idle,
		}
	}

	/// Create a rescheduled copy of this entry, keeping the same ID.
	/// The ID must stay stable: `remove <id>` is the only way to stop a repeating
	/// entry, and the only ID the model ever sees is the one handed out at `add`
	/// time (and echoed on each firing). Minting a fresh ID here made every
	/// repeating entry unstoppable.
	/// Only valid when interval_secs is Some — caller must check before calling.
	pub fn reschedule(&self) -> Self {
		let id = self.id.clone();
		let trigger_at = match self.trigger_mode {
			TriggerMode::Idle => Local::now(),
			TriggerMode::Time => {
				let secs = self.interval_secs.expect("reschedule called on non-repeating entry");
				let interval = Duration::seconds(secs);
				let now = Local::now();
				// Normally advance one interval from the last trigger. But if we
				// fell behind (session busy past several intervals), don't emit a
				// catch-up burst of identical messages — skip to one interval from
				// now. Also guards against DateTime overflow.
				self.trigger_at
					.checked_add_signed(interval)
					.filter(|next| *next > now)
					.unwrap_or_else(|| now + interval)
			}
		};
		Self {
			id,
			description: self.description.clone(),
			action: self.action.clone(),
			trigger_at,
			created_at: Local::now(),
			interval_secs: self.interval_secs,
			trigger_mode: self.trigger_mode,
		}
	}

	/// Human-friendly countdown string, e.g. "in 1h 23m" or "in 45s".
	/// Idle entries return "when idle".
	pub fn countdown(&self) -> String {
		if self.trigger_mode == TriggerMode::Idle {
			return "when idle".to_string();
		}
		let now = Local::now();
		let diff = self.trigger_at.signed_duration_since(now);
		if diff.num_seconds() <= 0 {
			return "now".to_string();
		}
		let total_secs = diff.num_seconds();
		let hours = total_secs / 3600;
		let mins = (total_secs % 3600) / 60;
		let secs = total_secs % 60;
		if hours > 0 {
			format!("in {}h {}m", hours, mins)
		} else if mins > 0 {
			format!("in {}m {}s", mins, secs)
		} else {
			format!("in {}s", secs)
		}
	}
}

/// Desired trigger-time change when editing a schedule entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WhenUpdate {
	/// Fire at the given local wall-clock time (`TriggerMode::Time`).
	Time(DateTime<Local>),
	/// Fire when the session becomes idle (`TriggerMode::Idle`).
	Idle,
}

/// Desired repeat-interval change when editing a schedule entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EveryUpdate {
	/// Repeat every positive number of seconds (`TriggerMode::Time` only).
	Seconds(i64),
	/// Repeat on every session idle (`TriggerMode::Idle` only).
	Idle,
	/// Clear any existing repeat interval (one-shot).
	Clear,
}

/// In-memory store for scheduled entries. Sorted by trigger_at ascending.
#[derive(Default)]
pub struct ScheduleStore {
	entries: Vec<ScheduleEntry>,
	scope: Option<String>,
	last_id: u64,
}

impl ScheduleStore {
	pub fn new() -> Self {
		Self::default()
	}

	/// A persisted session reserves a fresh namespace at open, not on every schedule add:
	/// an unavailable snapshot destination must not stop the live scheduler.
	pub(crate) fn open_namespace(&mut self, session: &str, restored: &[ScheduleEntry]) -> Result<()> {
		// A transcript can outlive its counter. Don't reuse a namespace still named in it.
		loop {
			let scope = format!("{}-", crate::directories::next_handle("schedule", Some(session))?);
			if !restored.iter().chain(&self.entries).any(|e| e.id.starts_with(&scope)) {
				self.scope = Some(scope);
				break;
			}
		}
		self.last_id = 0;
		Ok(())
	}

	pub(crate) fn next_id(&mut self) -> Result<String> {
		octolib::utils::scoped_id::advance(&mut self.last_id, self.scope.as_deref().unwrap_or("schedule"))
	}

	/// Add a new entry. Returns the entry ID.
	pub fn add(&mut self, entry: ScheduleEntry) -> String {
		let id = entry.id.clone();
		self.entries.push(entry);
		// Keep sorted by trigger time so pop_due and next_due are O(1).
		self.entries.sort_by_key(|e| e.trigger_at);
		id
	}

	/// Remove an entry by ID. Returns true if found and removed.
	pub fn remove(&mut self, id: &str) -> bool {
		let before = self.entries.len();
		self.entries.retain(|e| e.id != id);
		self.entries.len() < before
	}

	/// Edit an existing entry atomically. Only provided fields are updated.
	/// Returns `Ok(Some(entry))` with the updated entry, `Ok(None)` when `id`
	/// does not exist, or `Err(reason)` when the requested `when`/`every`
	/// update would produce an inconsistent idle/time combination (leaving the
	/// stored entry untouched).
	pub fn edit(
		&mut self,
		id: &str,
		description: Option<String>,
		action: Option<ScheduleAction>,
		when: Option<WhenUpdate>,
		every: Option<EveryUpdate>,
	) -> std::result::Result<Option<ScheduleEntry>, String> {
		let Some(e) = self.entries.iter_mut().find(|e| e.id == id) else {
			return Ok(None);
		};

		let target_mode = match when {
			Some(WhenUpdate::Time(_)) => TriggerMode::Time,
			Some(WhenUpdate::Idle) => TriggerMode::Idle,
			None => e.trigger_mode,
		};

		let target_interval = match (target_mode, when, every) {
			(TriggerMode::Time, Some(_), Some(EveryUpdate::Idle)) => {
				return Err(
					"cannot combine a time-based 'when' with idle scheduling — use when=\"idle\" or omit when"
						.to_string(),
				);
			}
			(TriggerMode::Idle, Some(_), Some(EveryUpdate::Seconds(_))) => {
				return Err(
					"cannot combine time-based 'every' with idle scheduling — use every=\"idle\" or omit every"
						.to_string(),
				);
			}
			(TriggerMode::Time, None, Some(EveryUpdate::Idle)) => {
				return Err(
					"cannot combine every=\"idle\" with a time-based entry — pass when=\"idle\" as well".to_string(),
				);
			}
			(TriggerMode::Idle, None, Some(EveryUpdate::Seconds(_))) => {
				return Err(
					"cannot combine time-based 'every' with an idle entry — pass a time-based 'when' as well"
						.to_string(),
				);
			}
			(_, _, Some(EveryUpdate::Clear)) => None,
			(TriggerMode::Time, _, Some(EveryUpdate::Seconds(secs))) => Some(secs),
			(TriggerMode::Idle, _, Some(EveryUpdate::Idle)) => Some(0),
			(TriggerMode::Time, _, None) => {
				// Idle repeating entries store `Some(0)` as a sentinel; carrying it into
				// `TriggerMode::Time` would create a 0-second repeating timer.
				if e.trigger_mode == TriggerMode::Idle && e.interval_secs.is_some() {
					return Err(
						"cannot switch a repeating idle entry to a time-based 'when' without updating 'every' — pass a time interval or every=\"none\""
							.to_string(),
					);
				}
				e.interval_secs
			}
			(TriggerMode::Idle, _, None) => {
				if e.trigger_mode == TriggerMode::Time && e.interval_secs.is_some() {
					return Err(
						"cannot switch a time-repeating entry to when=\"idle\" without updating 'every' — pass every=\"idle\" or every=\"none\""
							.to_string(),
					);
				}
				e.interval_secs
			}
		};

		if let Some(d) = description {
			e.description = d;
		}
		if let Some(a) = action {
			e.action = a;
		}
		match when {
			Some(WhenUpdate::Time(t)) => {
				e.trigger_mode = TriggerMode::Time;
				e.trigger_at = t;
			}
			Some(WhenUpdate::Idle) if e.trigger_mode != TriggerMode::Idle => {
				e.trigger_mode = TriggerMode::Idle;
				e.trigger_at = Local::now();
			}
			_ => {}
		}
		e.interval_secs = target_interval;
		let updated = e.clone();

		// Re-sort after potential time change.
		self.entries.sort_by_key(|e| e.trigger_at);
		Ok(Some(updated))
	}

	/// Pop the earliest time-mode entry that is due (trigger_at <= now).
	/// Idle entries are ignored — drain them via `pop_idle`.
	pub fn pop_due(&mut self) -> Option<ScheduleEntry> {
		let now = Local::now();
		let idx = self
			.entries
			.iter()
			.position(|e| e.trigger_mode == TriggerMode::Time && e.trigger_at <= now)?;
		Some(self.entries.remove(idx))
	}

	/// Pop the next idle-mode entry. Caller decides when "idle" actually holds.
	pub fn pop_idle(&mut self) -> Option<ScheduleEntry> {
		let idx = self.entries.iter().position(|e| e.trigger_mode == TriggerMode::Idle)?;
		Some(self.entries.remove(idx))
	}

	/// Returns true if any idle-mode entries are queued.
	pub fn has_idle(&self) -> bool {
		self.entries.iter().any(|e| e.trigger_mode == TriggerMode::Idle)
	}

	/// Duration until the next time-mode entry fires. Returns None if no time entries exist.
	pub fn next_due_duration(&self) -> Option<std::time::Duration> {
		let now = Local::now();
		self.entries
			.iter()
			.filter(|e| e.trigger_mode == TriggerMode::Time)
			.map(|e| e.trigger_at)
			.min()
			.map(|t| {
				let diff = t.signed_duration_since(now);
				if diff.num_milliseconds() <= 0 {
					std::time::Duration::ZERO
				} else {
					std::time::Duration::from_millis(diff.num_milliseconds() as u64)
				}
			})
	}

	pub fn is_empty(&self) -> bool {
		self.entries.is_empty()
	}

	pub fn entries(&self) -> &[ScheduleEntry] {
		&self.entries
	}

	/// Replace all entries with the given set, keeping the trigger-time ordering invariant.
	/// Used by session restore to seed the store from a persisted snapshot.
	pub fn seed_entries(&mut self, mut entries: Vec<ScheduleEntry>) {
		entries.sort_by_key(|e| e.trigger_at);
		self.entries = entries;
	}
}

// ---------------------------------------------------------------------------
// Time parsing
// ---------------------------------------------------------------------------

/// Parse a human-readable time expression into an absolute `DateTime<Local>`.
///
/// Supported formats:
/// - `"now"` -- fires on the next scheduler tick (immediately)
/// - Relative: `"in 5m"`, `"in 2h"`, `"in 1h30m"`, `"in 90s"`, `"in 2h 30m 10s"`
/// - Absolute time today: `"15:30"`, `"3:30pm"`, `"9am"` (if past, schedules for tomorrow)
/// - Absolute datetime: `"2026-03-22 15:30"`, `"2026-03-22 15:30:00"`
pub fn parse_when(input: &str) -> Result<DateTime<Local>> {
	let s = input.trim().to_lowercase();

	if s == "now" {
		return Ok(Local::now());
	}

	if let Some(stripped) = s.strip_prefix("in ") {
		return parse_relative(stripped);
	}

	// Try absolute datetime first (contains a space between date and time parts with dashes).
	if s.contains('-') && s.contains(' ') {
		return parse_absolute_datetime(&s);
	}

	// Try absolute time-of-day.
	parse_time_of_day(&s)
}

/// Parse relative duration like `"5m"`, `"2h"`, `"1h30m"`, `"2h 30m 10s"`.
fn parse_relative(s: &str) -> Result<DateTime<Local>> {
	let total_secs = parse_duration_secs(s)?;
	if total_secs == 0 {
		bail!("duration must be greater than zero");
	}
	Ok(Local::now() + Duration::seconds(total_secs))
}

/// Parse a duration string into total seconds.
/// Accepts: `"5m"`, `"2h"`, `"90s"`, `"1h30m"`, `"2h 30m 10s"` (spaces optional).
pub(crate) fn parse_duration_secs(s: &str) -> Result<i64> {
	// Remove spaces so "1h 30m" and "1h30m" both work.
	let s = s.replace(' ', "");
	if s.is_empty() {
		bail!("empty duration");
	}

	let mut total: i64 = 0;
	let mut num_buf = String::new();

	// Cap at ~10 years. Bigger values are always mistakes and, unchecked, would
	// overflow i64 / chrono's Duration and panic the scheduler on a model-supplied
	// string like "999999999999h".
	const MAX_DURATION_SECS: i64 = 10 * 365 * 24 * 3600;
	const FORMAT_HINT: &str =
		"units are single-letter h/m/s — e.g. \"35m\", \"2h\", \"90s\", \"1h30m\" (not \"min\"/\"sec\"/\"hr\")";

	for ch in s.chars() {
		if ch.is_ascii_digit() {
			num_buf.push(ch);
		} else {
			let n: i64 = if num_buf.is_empty() {
				bail!("unexpected '{}' in duration '{}': {}", ch, s, FORMAT_HINT)
			} else {
				num_buf.parse()?
			};
			num_buf.clear();
			let add = match ch {
				'h' => n.checked_mul(3600),
				'm' => n.checked_mul(60),
				's' => Some(n),
				_ => bail!("unknown unit '{}' in duration '{}': {}", ch, s, FORMAT_HINT),
			};
			total = add
				.and_then(|a| total.checked_add(a))
				.filter(|t| *t <= MAX_DURATION_SECS)
				.ok_or_else(|| anyhow::anyhow!("duration '{}' too large (max 10 years)", s))?;
		}
	}

	if !num_buf.is_empty() {
		bail!(
			"trailing number '{}' without unit in duration '{}': {}",
			num_buf,
			s,
			FORMAT_HINT
		);
	}

	Ok(total)
}

/// Parse `"15:30"`, `"3:30pm"`, `"9am"` into today's date at that time.
/// If the time is already past, schedules for tomorrow.
fn parse_time_of_day(s: &str) -> Result<DateTime<Local>> {
	let naive_time = parse_naive_time(s)?;
	let now = Local::now();
	let today = now.date_naive();
	let candidate = today
		.and_time(naive_time)
		.and_local_timezone(Local)
		.single()
		.ok_or_else(|| anyhow::anyhow!("ambiguous local time"))?;

	// If already past, schedule for tomorrow.
	if candidate <= now {
		let tomorrow = today.succ_opt().ok_or_else(|| anyhow::anyhow!("date overflow"))?;
		let next = tomorrow
			.and_time(naive_time)
			.and_local_timezone(Local)
			.single()
			.ok_or_else(|| anyhow::anyhow!("ambiguous local time"))?;
		Ok(next)
	} else {
		Ok(candidate)
	}
}

/// Parse time strings: `"15:30"`, `"15:30:00"`, `"3:30pm"`, `"9am"`.
fn parse_naive_time(s: &str) -> Result<NaiveTime> {
	// Strip am/pm suffix. Bare input is 24-hour time — the 12am/12pm special
	// cases must only apply when a meridiem was actually written, or "12:43"
	// silently becomes 00:43.
	let (s, meridiem) = if let Some(stripped) = s.strip_suffix("pm") {
		(stripped, Some(true))
	} else if let Some(stripped) = s.strip_suffix("am") {
		(stripped, Some(false))
	} else {
		(s, None)
	};

	let parts: Vec<&str> = s.split(':').collect();
	if parts.len() > 3 {
		bail!("invalid time '{s}': expected H[:MM[:SS]]");
	}
	let mut hour: u32 = parts.first().ok_or_else(|| anyhow::anyhow!("invalid time"))?.parse()?;
	let minute: u32 = parts.get(1).unwrap_or(&"0").parse()?;
	let second: u32 = parts.get(2).unwrap_or(&"0").parse()?;

	if meridiem.is_some() && !(1..=12).contains(&hour) {
		anyhow::bail!("invalid 12-hour time: hour {} must be 1-12 with am/pm", hour);
	}

	match meridiem {
		Some(true) if hour != 12 => hour += 12,
		// 12am = midnight
		Some(false) if hour == 12 => hour = 0,
		_ => {}
	}

	NaiveTime::from_hms_opt(hour, minute, second)
		.ok_or_else(|| anyhow::anyhow!("invalid time {}:{}:{}", hour, minute, second))
}

/// Parse `"2026-03-22 15:30"` or `"2026-03-22 15:30:00"`.
fn parse_absolute_datetime(s: &str) -> Result<DateTime<Local>> {
	// Try with seconds first, then without.
	if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S") {
		return dt
			.and_local_timezone(Local)
			.single()
			.ok_or_else(|| anyhow::anyhow!("ambiguous local datetime"));
	}
	if let Ok(dt) = chrono::NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M") {
		return dt
			.and_local_timezone(Local)
			.single()
			.ok_or_else(|| anyhow::anyhow!("ambiguous local datetime"));
	}
	bail!("could not parse datetime '{}' — expected format: YYYY-MM-DD HH:MM", s)
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
#[path = "storage_inline_tests.rs"]
mod inline_tests;

#[cfg(test)]
#[path = "storage_tests.rs"]
mod storage_tests;

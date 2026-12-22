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

//! Status checks of long background jobs. A job that outlives a normal build wakes
//! the model with what it printed last, so a hung or too broad command is noticed
//! while the wait is still short. The pause between two checks doubles: a healthy long
//! job costs a handful of turns however long it runs, and nothing here ever stops one.
//! Delegated agents and workflows are not jobs and get no checks.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use super::background_jobs::{self, DueJob};
use super::context::{self, SessionId};
use crate::mcp::client::{lose_tracking, observe_resource, ResourceObservation};

/// How often a session with jobs looks for one that is due.
const TICK: Duration = Duration::from_secs(5);

/// Silence shorter than this is not worth a word: many healthy commands pause.
const QUIET_NOTICE: Duration = Duration::from_secs(60);

/// What one job may show of its output, in lines and characters per line.
const MAX_STATUS_LINES: usize = 10;
const MAX_LINE_CHARS: usize = 200;

/// The ticker of each live session, started with its first job.
static TICKERS: LazyLock<Mutex<HashMap<SessionId, Option<tokio::task::JoinHandle<()>>>>> =
	LazyLock::new(Mutex::default);

pub(crate) fn init_for_session(session_id: &SessionId) {
	TICKERS.lock().unwrap().entry(session_id.clone()).or_default();
	if background_jobs::has_pending_for_session(session_id) {
		ensure_ticker(session_id);
	}
}

pub(crate) fn clear_for_session(session_id: &SessionId) {
	if let Some(ticker) = TICKERS.lock().unwrap().remove(session_id).flatten() {
		ticker.abort();
	}
}

/// Start the session's ticker unless it runs already. A session that was never
/// initialized, or is over, gets none.
pub(crate) fn ensure_ticker(session_id: &str) {
	let mut tickers = TICKERS.lock().unwrap();
	let Some(ticker) = tickers.get_mut(session_id) else {
		return;
	};
	ticker.get_or_insert_with(|| {
		let session_id = session_id.to_string();
		tokio::spawn(context::with_session_id(session_id.clone(), async move {
			loop {
				tokio::time::sleep(TICK).await;
				check(&session_id, Instant::now()).await;
			}
		}))
	});
}

/// Queue one message about every job that is due at `now`.
pub(crate) async fn check(session_id: &SessionId, now: Instant) {
	let mut reports = Vec::new();
	for job in background_jobs::take_due_for_session(session_id, now) {
		// A task's poller already keeps its latest output. A resource is read here.
		let reading = if job.task {
			None
		} else {
			match observe_resource(session_id, &job.registration, &job.uri).await {
				ResourceObservation::Seen(text) => Some(text),
				ResourceObservation::Unavailable(error) => Some(format!("The status could not be read: {error}")),
				ResourceObservation::Lost(loss) => {
					lose_tracking(session_id, &job.uri, job.registration, &loss);
					continue;
				}
				ResourceObservation::Gone => continue,
			}
		};
		reports.push((job, reading));
	}
	// A job can end while another one is read; its result is already on its way.
	reports.retain(|(job, _)| background_jobs::observer_is_current(session_id, &job.uri, job.registration));
	if reports.is_empty() {
		return;
	}
	let has_monitor = context::get_session_config(session_id)
		.as_ref()
		.is_some_and(crate::mcp::monitor_granted);
	let body = status_text(&reports, now, has_monitor);
	let jobs: Vec<DueJob> = reports.into_iter().map(|(job, _)| job).collect();
	background_jobs::push_status_check(session_id, &jobs, &body);
}

fn status_text(reports: &[(DueJob, Option<String>)], now: Instant, has_monitor: bool) -> String {
	let mut text = String::new();
	for (job, reading) in reports {
		text.push_str(&format!(
			"Job `{}` ({}) is still running after {}.\n",
			job.uri,
			job.label,
			duration_text(job.started_at.elapsed().unwrap_or_default())
		));
		let lines = match reading {
			Some(reading) => excerpt(reading),
			None => job.recent_output.iter().map(|line| shortened(line)).collect(),
		};
		if lines.is_empty() {
			text.push_str("No output seen so far.\n");
		} else {
			text.push_str(&format!("Latest output seen:\n{}\n", lines.join("\n")));
		}
		let quiet = job.last_output_at.map(|at| now.saturating_duration_since(at));
		if let Some(quiet) = quiet.filter(|quiet| *quiet >= QUIET_NOTICE) {
			text.push_str(&format!("Nothing new for {}.\n", duration_text(quiet)));
		}
		text.push('\n');
	}
	text.push_str(
		"This is a status check, not a result: every result still arrives by itself. If this looks normal, go on with \
		 other work, or reply with a short status and no tool call. If a job looks stuck, or does more than the task \
		 needs, stop it and run something narrower. Also stop a job whose result you no longer need, such as a server \
		 you started: the work cannot finish while it runs.",
	);
	if has_monitor && reports.iter().any(|(job, _)| job.task) {
		text.push_str(" To stop a task, call `monitor` with action `stop` and its ID.");
	}
	if reports.iter().any(|(job, _)| !job.task) {
		text.push_str(" A job that is a resource is stopped the way its tool described when it started.");
	}
	if let Some(next) = reports.iter().map(|(job, _)| job.next_check_in).min() {
		text.push_str(&format!(
			" The next status check comes by itself in {} if needed; do not check in between.",
			duration_text(next)
		));
	}
	text
}

/// The first line of a resource's text, which usually says its state, and the last ones.
fn excerpt(text: &str) -> Vec<String> {
	let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
	if lines.len() <= MAX_STATUS_LINES {
		return lines.into_iter().map(shortened).collect();
	}
	let tail = lines.len() - (MAX_STATUS_LINES - 1);
	std::iter::once(lines[0])
		.chain(lines[tail..].iter().copied())
		.map(shortened)
		.collect()
}

fn shortened(line: &str) -> String {
	let mut text: String = line.chars().take(MAX_LINE_CHARS).collect();
	if text.len() < line.len() {
		text.push('…');
	}
	text
}

fn duration_text(duration: Duration) -> String {
	match (duration.as_secs() + 30) / 60 {
		0 => "less than a minute".into(),
		1 => "1 minute".into(),
		minutes => format!("{minutes} minutes"),
	}
}

#[cfg(test)]
#[path = "job_wakeup_tests.rs"]
mod tests;

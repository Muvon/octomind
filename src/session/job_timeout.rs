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

//! Warn about long-running jobs, then cancel or release them unless extended.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use super::context::{self, SessionId};
use super::inbox::{push_inbox_message_for_session, InboxMessage, InboxSource};

pub(crate) const STOPPED: &str = "stopped: job timeout exceeded and was not extended";
pub(crate) const RELEASED: &str =
	"released: job timeout exceeded and was not extended; it may still be running on its server";

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
	TapRun,
	BackgroundJob,
}

pub(crate) enum Target<'a> {
	TapRun(&'a str),
	BackgroundTask,
	ResourceWatch,
}

enum Phase {
	Running,
	Hold,
}

struct Entry {
	source: InboxSource,
	release: bool,
	phase: Phase,
	// An interval too large for Instant's range cannot expire on this host.
	deadline: Option<Instant>,
	timeout: Duration,
	hold: Duration,
}

#[derive(Default)]
struct Session {
	jobs: HashMap<(String, Kind), Entry>,
	ticker: Option<tokio::task::JoinHandle<()>>,
}

static SESSIONS: LazyLock<Mutex<HashMap<SessionId, Session>>> = LazyLock::new(Mutex::default);

pub(crate) fn init_for_session(session_id: &SessionId) {
	SESSIONS.lock().unwrap().entry(session_id.clone()).or_default();
}

pub(crate) fn clear_for_session(session_id: &SessionId) {
	if let Some(ticker) = SESSIONS.lock().unwrap().remove(session_id).and_then(|s| s.ticker) {
		ticker.abort();
	}
}

pub(crate) fn track(session_id: &str, id: &str, target: Target<'_>) {
	let Some(config) = context::get_session_config(&session_id.to_string()).map(|config| config.jobs) else {
		return;
	};
	if config.timeout_seconds == 0 {
		return;
	}
	let (kind, source) = match target {
		Target::TapRun(role) => (
			Kind::TapRun,
			InboxSource::TapRun {
				id: id.to_string(),
				role: role.to_string(),
			},
		),
		_ => (
			Kind::BackgroundJob,
			InboxSource::BackgroundJobStatus { id: id.to_string() },
		),
	};
	let mut sessions = SESSIONS.lock().unwrap();
	let Some(session) = sessions.get_mut(session_id) else {
		return;
	};
	let timeout = Duration::from_secs(config.timeout_seconds);
	session.jobs.insert(
		(id.to_string(), kind),
		Entry {
			source,
			release: matches!(target, Target::ResourceWatch),
			phase: Phase::Running,
			deadline: Instant::now().checked_add(timeout),
			timeout,
			hold: Duration::from_secs(config.hold_seconds),
		},
	);

	// Start lazily: sessions without protected jobs need no ticker.
	session.ticker.get_or_insert_with(|| {
		let session_id = session_id.to_string();
		tokio::spawn(context::with_session_id(session_id.clone(), async move {
			loop {
				tokio::time::sleep(Duration::from_secs(5)).await;
				check(&session_id, Instant::now());
			}
		}))
	});
}

pub(crate) fn extend(session_id: &SessionId, id: &str) -> anyhow::Result<()> {
	extend_at(session_id, id, Instant::now())
}

fn extend_at(session_id: &SessionId, id: &str, now: Instant) -> anyhow::Result<()> {
	let mut sessions = SESSIONS.lock().unwrap();
	let missing = || anyhow::anyhow!("no extendable job '{id}' in this session");
	let session = sessions.get_mut(session_id).ok_or_else(missing)?;
	let mut candidates = session.jobs.iter_mut().filter(|((key, _), entry)| {
		key == id && !(matches!(entry.phase, Phase::Hold) && entry.deadline.is_some_and(|d| now >= d))
	});
	let (_, entry) = candidates.next().ok_or_else(missing)?;
	anyhow::ensure!(
		candidates.next().is_none(),
		"job id '{id}' is ambiguous in this session"
	);
	entry.phase = Phase::Running;
	entry.deadline = now.checked_add(entry.timeout);
	Ok(())
}

pub(crate) fn forget(session_id: &str, id: &str, kind: Kind) {
	if let Some(session) = SESSIONS.lock().unwrap().get_mut(session_id) {
		session.jobs.remove(&(id.to_string(), kind));
	}
}

// Called with the owning job locked. Recheck the deadline so a concurrent
// completion, resume or replacement cannot stop a different registration.
pub(crate) fn take_expired(session_id: &str, id: &str, kind: Kind, now: Instant) -> bool {
	let mut sessions = SESSIONS.lock().unwrap();
	let Some(session) = sessions.get_mut(session_id) else {
		return false;
	};
	let key = (id.to_string(), kind);
	if session.jobs.get(&key).is_some_and(|entry| {
		matches!(entry.phase, Phase::Hold) && entry.deadline.is_some_and(|deadline| now >= deadline)
	}) {
		session.jobs.remove(&key);
		return true;
	}
	false
}

fn interval_text(period: Duration) -> String {
	let seconds = period.as_secs();
	if seconds != 0 && seconds.is_multiple_of(60) {
		format!("{}m", seconds / 60)
	} else {
		format!("{seconds}s")
	}
}

fn check(session_id: &SessionId, now: Instant) {
	let mut expired = Vec::new();
	{
		let mut sessions = SESSIONS.lock().unwrap();
		let Some(session) = sessions.get_mut(session_id) else {
			return;
		};
		for ((id, kind), entry) in &mut session.jobs {
			if entry.deadline.is_none_or(|deadline| now < deadline) {
				continue;
			}
			if matches!(entry.phase, Phase::Hold) {
				expired.push((id.clone(), *kind));
				continue;
			}
			entry.phase = Phase::Hold;
			entry.deadline = now.checked_add(entry.hold);
			let label = entry.source.display_label();
			let (outcome, stop) = match &entry.source {
				_ if entry.release => ("released (no longer tracked)", ""),
				InboxSource::TapRun { .. } => ("stopped", " Use tap stop to stop now."),
				_ => ("stopped", " Use monitor stop to stop now."),
			};
			let timeout = interval_text(entry.timeout);
			let hold = interval_text(entry.hold);
			// Inbox enqueue only takes the inbox lock and wakes its consumer.
			push_inbox_message_for_session(session_id, InboxMessage {
				source: entry.source.clone(),
				content: format!(
					"{label} has been running for {timeout}. Use tap extend (session: {id}) to keep it going. Otherwise it will be {outcome} in {hold}.{stop}"
				),
			});
		}
	}
	// Owners take their own lock before touching the timeout registry.
	for (id, kind) in expired {
		match kind {
			Kind::TapRun => super::tap_runs::expire_job(&id, now),
			Kind::BackgroundJob => super::background_jobs::expire_job(session_id, &id, now),
		}
	}
}

#[cfg(test)]
#[path = "job_timeout_tests.rs"]
mod tests;

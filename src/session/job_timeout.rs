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

//! Warn about long-running background jobs, then cancel or release them unless
//! extended. Delegated agents and workflows are not jobs: they have no time limit.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::context::{self, SessionId};
use super::inbox::{push_timeout_warning, InboxMessage, InboxSource};

pub(crate) const RELEASED: &str =
	"Octomind stopped following this job because its time limit passed without an extension; it may still be running on its server.";

pub(crate) enum Target {
	BackgroundTask,
	ResourceWatch,
}

enum Phase {
	// An interval too large for Instant's range cannot expire on this host.
	Running(Option<Instant>),
	Warning(Arc<OnceLock<Instant>>),
}

#[derive(Clone, Copy)]
enum Ended {
	Finished,
	TimedOut,
	WatchReleased,
}

impl Ended {
	fn reason(self) -> &'static str {
		match self {
			Self::Finished => "it is no longer running",
			Self::TimedOut => "its timeout hold period ended",
			Self::WatchReleased => "Octomind stopped following it after its timeout",
		}
	}
}

struct Entry {
	release: bool,
	phase: Phase,
	timeout: Duration,
	hold: Duration,
}

impl Entry {
	fn hold_deadline(&self) -> Option<Instant> {
		match &self.phase {
			Phase::Running(_) => None,
			Phase::Warning(delivery) => delivery.get()?.checked_add(self.hold),
		}
	}

	fn hold_elapsed(&self, now: Instant) -> bool {
		self.hold_deadline().is_some_and(|deadline| now >= deadline)
	}
}

#[derive(Default)]
struct Session {
	jobs: HashMap<String, Entry>,
	ended: HashMap<String, Ended>,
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

pub(crate) fn track(session_id: &str, id: &str, target: Target) {
	let Some(config) = context::get_session_config(&session_id.to_string()).map(|config| config.jobs) else {
		return;
	};
	if config.timeout_seconds == 0 {
		return;
	}
	let mut sessions = SESSIONS.lock().unwrap();
	let Some(session) = sessions.get_mut(session_id) else {
		return;
	};
	let timeout = Duration::from_secs(config.timeout_seconds);
	session.ended.remove(id);
	session.jobs.insert(
		id.to_string(),
		Entry {
			release: matches!(target, Target::ResourceWatch),
			phase: Phase::Running(Instant::now().checked_add(timeout)),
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

pub(crate) fn extend(session_id: &SessionId, id: &str) -> anyhow::Result<Duration> {
	extend_at(session_id, id, Instant::now())
}

fn extend_at(session_id: &SessionId, id: &str, now: Instant) -> anyhow::Result<Duration> {
	let mut sessions = SESSIONS.lock().unwrap();
	let unavailable = |reason: &str| anyhow::anyhow!("Cannot extend job {id}: {reason}.");
	let unknown = || unavailable("this session has no timeout record for that job ID");
	let session = sessions.get_mut(session_id).ok_or_else(unknown)?;
	let Some(entry) = session.jobs.get_mut(id) else {
		return Err(session
			.ended
			.get(id)
			.map_or_else(unknown, |state| unavailable(state.reason())));
	};
	anyhow::ensure!(
		!entry.hold_elapsed(now),
		unavailable("its hold period ended and it can no longer be extended")
	);
	entry.phase = Phase::Running(now.checked_add(entry.timeout));
	Ok(entry.timeout)
}

pub(crate) fn forget(session_id: &str, id: &str) {
	if let Some(session) = SESSIONS.lock().unwrap().get_mut(session_id) {
		if session.jobs.remove(id).is_some() {
			session.ended.insert(id.to_string(), Ended::Finished);
		}
	}
}

// Called with the owning job locked. Recheck the deadline so a concurrent
// completion or replacement cannot stop a different registration.
pub(crate) fn take_expired(session_id: &str, id: &str, now: Instant) -> bool {
	let mut sessions = SESSIONS.lock().unwrap();
	let Some(session) = sessions.get_mut(session_id) else {
		return false;
	};
	let Some(entry) = session.jobs.get(id).filter(|entry| entry.hold_elapsed(now)) else {
		return false;
	};
	let ended = if entry.release {
		Ended::WatchReleased
	} else {
		Ended::TimedOut
	};
	session.jobs.remove(id);
	session.ended.insert(id.to_string(), ended);
	true
}

pub(crate) fn interval_text(period: Duration) -> String {
	let seconds = period.as_secs();
	match seconds {
		60 => "1 minute".into(),
		n if n != 0 && n.is_multiple_of(60) => format!("{} minutes", n / 60),
		1 => "1 second".into(),
		n => format!("{n} seconds"),
	}
}

fn warning_text(label: &str, id: &str, entry: &Entry, has_monitor: bool) -> String {
	let timeout = interval_text(entry.timeout);
	let hold = interval_text(entry.hold);
	let id = serde_json::json!(id);
	let mut message = format!("{label} reached its configured time limit of {timeout}.");
	if has_monitor {
		message.push_str(&format!(
			" To keep waiting, call the monitor tool with {{\"action\":\"extend\",\"id\":{id}}} for another full {timeout}. \
			 If the job is still running then, this warning will return and you can extend it again."
		));
	}
	let consequence = if entry.release {
		"stop following this job"
	} else {
		if has_monitor {
			message.push_str(&format!(
				" To request cancellation now, call the monitor tool with {{\"action\":\"stop\",\"id\":{id}}}."
			));
		}
		"request cancellation of this job"
	};
	message.push_str(&format!(" If you do nothing, Octomind will {consequence} in {hold}."));
	if entry.release {
		message.push_str(" The job may still be running on its server.");
	}
	message
}

pub(crate) fn check(session_id: &SessionId, now: Instant) {
	let has_monitor = context::get_session_config(session_id)
		.as_ref()
		.is_some_and(crate::mcp::monitor_granted);
	let mut expired = Vec::new();
	{
		let mut sessions = SESSIONS.lock().unwrap();
		let Some(session) = sessions.get_mut(session_id) else {
			return;
		};
		for (id, entry) in &mut session.jobs {
			match entry.phase {
				Phase::Running(Some(deadline)) if now >= deadline => {
					let delivery = Arc::new(OnceLock::new());
					let receipt = Arc::downgrade(&delivery);
					entry.phase = Phase::Warning(delivery);
					let source = InboxSource::BackgroundJobStatus { id: id.clone() };
					let content = warning_text(&source.display_label(), id, entry, has_monitor);
					push_timeout_warning(session_id, InboxMessage { source, content }, receipt);
				}
				Phase::Warning(_) if entry.hold_elapsed(now) => expired.push(id.clone()),
				_ => {}
			}
		}
	}
	// The job registry takes its own lock before touching the timeout registry.
	for id in expired {
		super::background_jobs::expire_job(session_id, &id, now);
	}
}

#[cfg(test)]
#[path = "job_timeout_tests.rs"]
mod tests;

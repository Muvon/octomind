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
use std::sync::{Arc, LazyLock, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::context::{self, SessionId};
use super::inbox::{push_timeout_warning, InboxMessage, InboxSource};

pub(crate) const STOPPED: &str = "stopped: job timeout exceeded and was not extended";
pub(crate) const RELEASED: &str =
	"Octomind stopped following this job because its time limit passed without an extension; it may still be running on its server.";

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
	source: InboxSource,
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
	jobs: HashMap<(String, Kind), Entry>,
	ended: HashMap<(String, Kind), Ended>,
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
	let key = (id.to_string(), kind);
	session.ended.remove(&key);
	session.jobs.insert(
		key,
		Entry {
			source,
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
				check(&session_id, Instant::now()).await;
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
	let mut candidates = session.jobs.iter_mut().filter(|((key, _), _)| key == id);
	let Some((_, entry)) = candidates.next() else {
		let mut ended = session.ended.iter().filter(|((key, _), _)| key == id);
		return match (ended.next(), ended.next()) {
			(Some((_, state)), None) => Err(unavailable(state.reason())),
			(None, _) => Err(unknown()),
			_ => anyhow::bail!("job id '{id}' is ambiguous in this session"),
		};
	};
	anyhow::ensure!(
		candidates.next().is_none(),
		"job id '{id}' is ambiguous in this session"
	);
	anyhow::ensure!(
		!entry.hold_elapsed(now),
		unavailable("its hold period ended and it can no longer be extended")
	);
	entry.phase = Phase::Running(now.checked_add(entry.timeout));
	Ok(entry.timeout)
}

pub(crate) fn forget(session_id: &str, id: &str, kind: Kind) {
	if let Some(session) = SESSIONS.lock().unwrap().get_mut(session_id) {
		let key = (id.to_string(), kind);
		if session.jobs.remove(&key).is_some() {
			session.ended.insert(key, Ended::Finished);
		}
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
	let Some(entry) = session.jobs.get(&key).filter(|entry| entry.hold_elapsed(now)) else {
		return false;
	};
	let ended = if entry.release {
		Ended::WatchReleased
	} else {
		Ended::TimedOut
	};
	session.jobs.remove(&key);
	session.ended.insert(key, ended);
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

fn warning_text(id: &str, kind: Kind, entry: &Entry, tools: &[crate::mcp::McpFunction]) -> String {
	let label = entry.source.display_label();
	let timeout = interval_text(entry.timeout);
	let hold = interval_text(entry.hold);
	let id = serde_json::json!(id);
	let has_tap = tools.iter().any(|tool| tool.name == "tap");
	let has_monitor = tools.iter().any(|tool| tool.name == "monitor");
	let mut message = format!("{label} reached its configured time limit of {timeout}.");
	if has_tap {
		message.push_str(&format!(
			" To keep waiting, call the tap tool with {{\"action\":\"extend\",\"session\":{id}}} for another full {timeout}. \
			 If the job is still running then, this warning will return and you can extend it again."
		));
	}
	let consequence = match (kind, entry.release) {
		(_, true) => "stop following this job",
		(Kind::TapRun, false) => {
			if has_tap {
				message.push_str(&format!(
					" To stop now, call the tap tool with {{\"action\":\"stop\",\"session\":{id}}}."
				));
			}
			"stop the run"
		}
		(Kind::BackgroundJob, false) => {
			if has_monitor {
				message.push_str(&format!(
					" To request cancellation now, call the monitor tool with {{\"action\":\"stop\",\"id\":{id}}}."
				));
			}
			"request cancellation of this job"
		}
	};
	message.push_str(&format!(" If you do nothing, Octomind will {consequence} in {hold}."));
	if entry.release {
		message.push_str(" The job may still be running on its server.");
	}
	message
}

async fn check(session_id: &SessionId, now: Instant) {
	let warning_due = SESSIONS.lock().unwrap().get(session_id).is_some_and(|session| {
		session
			.jobs
			.values()
			.any(|entry| matches!(entry.phase, Phase::Running(Some(deadline)) if now >= deadline))
	});
	let tools = if warning_due {
		match context::get_session_config(session_id) {
			Some(config) => crate::mcp::get_available_functions(&config).await,
			None => Vec::new(),
		}
	} else {
		Vec::new()
	};
	let mut expired = Vec::new();
	{
		let mut sessions = SESSIONS.lock().unwrap();
		let Some(session) = sessions.get_mut(session_id) else {
			return;
		};
		for ((id, kind), entry) in &mut session.jobs {
			match entry.phase {
				Phase::Running(Some(deadline)) if now >= deadline => {
					let delivery = Arc::new(OnceLock::new());
					let receipt = Arc::downgrade(&delivery);
					entry.phase = Phase::Warning(delivery);
					push_timeout_warning(
						session_id,
						InboxMessage {
							source: entry.source.clone(),
							content: warning_text(id, *kind, entry, &tools),
						},
						receipt,
					);
				}
				Phase::Warning(_) if entry.hold_elapsed(now) => expired.push((id.clone(), *kind)),
				_ => {}
			}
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

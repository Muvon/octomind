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

//! The live area's state and the only code that writes to the terminal while
//! it is shown. One process has one terminal, so the state is one global
//! behind a mutex; the lock is never held across an `.await` or while
//! calling the print macros (they take it themselves).

use super::completion::{Completion, Paint, Suggestion};
use super::composer::Composer;
use super::render::{self, Activity, BackgroundJob, Prompt, UsageRow, View};
use super::{shell_input, PendingClipboardItem};
use crate::session::cancellation::CancelHandle;
use crate::session::tap_runs::{self, TapJobInfo};
use crate::session::SessionInfo;
use crate::utils::terminal_output::{Stream, TypedMessage};
use crossterm::{cursor, queue, terminal};
use std::collections::VecDeque;
use std::io::Write;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant, SystemTime};

static SCREEN: Mutex<Option<Screen>> = Mutex::new(None);

/// One question at a time: a second asker waits for the first answer.
static QUESTION: Mutex<()> = Mutex::new(());
/// Between plain messages merged into one turn.
const QUEUED_MESSAGE_SEPARATOR: &str = "\n\n";
/// How often the background row is redrawn while nothing else moves: its
/// running times count whole seconds.
const BACKGROUND_CLOCK: Duration = Duration::from_secs(1);

/// A message typed while the agent was working.
pub(super) struct Queued {
	pub(super) text: String,
	pub(super) attachments: Vec<PendingClipboardItem>,
	/// Ctrl+G: add to the conversation without asking for a reply.
	pub(super) add_only: bool,
}

impl Queued {
	/// Plain chat text can join a running turn. Commands, shell lines and
	/// Ctrl+G additions keep their own handling at the turn boundary.
	fn joins_turn(&self) -> bool {
		!self.add_only
			&& !self.text.trim().is_empty()
			&& !self.text.starts_with('/')
			&& shell_input(&self.text).is_none()
	}
}

/// What the input thread hands to the session loop.
pub(super) enum Submission {
	Line(Queued),
	Cancelled,
	Exit,
}

pub(super) struct Menu {
	pub(super) items: Vec<Suggestion>,
	pub(super) selected: usize,
}

pub(super) struct Question {
	pub(super) label: String,
	pub(super) reply: std::sync::mpsc::Sender<Option<String>>,
	/// What was in the input box when the question came; restored after it.
	pub(super) draft: String,
	pub(super) draft_attachments: Vec<PendingClipboardItem>,
}

/// What the session spent, as the session loop last published it.
#[derive(Default)]
pub(super) struct Spend {
	/// Main agent, layers, compaction, built-in helpers and plugins.
	pub(super) rows: Vec<UsageRow>,
	/// Subagent runs from the session record, so runs of an earlier process
	/// count too; this process's runs are read live instead.
	pub(super) runs: Vec<TapJobInfo>,
}

/// Text derived from the input box, recomputed only when the box changes.
#[derive(Default)]
struct Derived {
	key: Option<(String, usize)>,
	painted: Vec<(Paint, String)>,
	hint: String,
}

pub(super) struct Screen {
	/// Terminal rows the live area takes now, and the row the cursor is on.
	drawn_rows: usize,
	cursor_row: usize,
	/// Width of each drawn line and where the cursor sits in them, to find the
	/// cursor's row again after the terminal re-wraps them on a resize.
	drawn_widths: Vec<usize>,
	cursor_line: usize,
	cursor_col: usize,
	/// Output written without its line break yet, shown on top of the area.
	partial: Option<(Stream, String)>,
	activity: Option<(String, Instant)>,
	/// What the session runs in the background, as last read by the input thread.
	pub(super) background: Vec<BackgroundJob>,
	/// Ctrl+T: list the background jobs one per row.
	pub(super) jobs_open: bool,
	pub(super) spend: Spend,
	/// This process's subagent runs, as last read by the input thread, so the
	/// spend list follows a running subagent's cost.
	live_runs: Vec<TapJobInfo>,
	/// Ctrl+S: list what the session spent, by spender and by model.
	pub(super) spend_open: bool,
	/// When the live area was last drawn, to keep the running times current.
	drawn_at: Instant,
	pub(super) composer: Composer,
	pub(super) completion: Completion,
	pub(super) menu: Option<Menu>,
	pub(super) queue: VecDeque<Queued>,
	pub(super) question: Option<Question>,
	/// The agent is working: Enter queues instead of sending.
	pub(super) busy: bool,
	/// An interrupt was sent for the current turn; a second one force-quits.
	pub(super) interrupted: bool,
	pub(super) cancel: CancelHandle,
	pub(super) submit: tokio::sync::mpsc::UnboundedSender<Submission>,
	/// Wakes the session loop when the input box changes.
	pub(super) changed: Arc<tokio::sync::Notify>,
	pub(super) session: String,
	pub(super) role: String,
	derived: Derived,
}

pub(super) fn lock() -> MutexGuard<'static, Option<Screen>> {
	SCREEN.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(super) fn with_screen<R>(f: impl FnOnce(&mut Screen) -> R) -> Option<R> {
	lock().as_mut().map(f)
}

pub(super) fn install(screen: Screen) {
	*lock() = Some(screen);
}

pub(super) fn uninstall() {
	let mut guard = lock();
	if let Some(screen) = guard.as_mut() {
		let mut out = std::io::stdout().lock();
		screen.erase(&mut out);
		if let Some((stream, text)) = screen.partial.take() {
			write_stream(&mut out, stream, &format!("{text}\n"));
		}
		let _ = out.flush();
	}
	*guard = None;
}

/// A live area for tests outside this module, installed for one session and
/// removed when dropped.
#[cfg(test)]
pub(crate) struct TestLiveArea;

#[cfg(test)]
impl TestLiveArea {
	pub(crate) fn install(session: &str, config: Arc<crate::config::Config>) -> Self {
		let (submit, _submissions) = tokio::sync::mpsc::unbounded_channel();
		install(Screen::new(
			Composer::default(),
			Completion::new(config, "assistant", Vec::new()),
			crate::session::cancellation::SessionCancellation::new().handle(),
			submit,
			Arc::new(tokio::sync::Notify::new()),
			session,
			"assistant",
		));
		Self
	}

	/// Input and output tokens of the main agent's row in the spend list.
	pub(crate) fn main_tokens(&self) -> Option<(u64, u64)> {
		with_screen(|screen| {
			screen
				.spend
				.rows
				.iter()
				.find(|row| row.kind == "main")
				.map(|row| (row.input_tokens, row.output_tokens))
		})
		.flatten()
	}
}

#[cfg(test)]
impl Drop for TestLiveArea {
	fn drop(&mut self) {
		uninstall();
	}
}

/// True while an interactive session shows the live area.
pub fn is_active() -> bool {
	lock().is_some()
}

/// Print `text` above the live area. False when there is no live area, so
/// the caller prints it the ordinary way.
pub fn write_output(stream: Stream, text: &str) -> bool {
	with_screen(|screen| screen.write(stream, text)).is_some()
}

/// Run `f`, which writes to the terminal itself, with the live area erased;
/// it is drawn again below whatever `f` printed.
pub fn with_live_area_hidden<R>(f: impl FnOnce() -> R) -> R {
	let mut guard = lock();
	let Some(screen) = guard.as_mut() else {
		drop(guard);
		return f();
	};
	let mut out = std::io::stdout().lock();
	screen.erase(&mut out);
	screen.commit_partial(&mut out);
	let _ = out.flush();
	drop(out);
	let result = f();
	let mut out = std::io::stdout().lock();
	screen.draw(&mut out);
	let _ = out.flush();
	result
}

/// Show (`Some`) or clear (`None`) the activity row. A new message keeps the
/// running timer; the timer starts when the row appears.
pub fn set_activity(message: Option<String>) {
	with_screen(|screen| {
		screen.activity = message.map(|message| {
			let started = screen
				.activity
				.as_ref()
				.map_or_else(Instant::now, |(_, started)| *started);
			(message, started)
		});
		screen.redraw();
	});
}

/// Publish what the session spent so far for the spend list (Ctrl+S).
pub fn set_usage(info: &SessionInfo, config: &crate::config::Config) {
	let spend = Spend {
		rows: usage_rows(info, &config.get_compression_model_profile().model),
		runs: info.agent_runs.clone(),
	};
	with_screen(|screen| {
		if screen.session != info.name {
			return;
		}
		screen.spend = spend;
		if screen.spend_open {
			screen.redraw();
		}
	});
}

/// The session's own spenders. Layer calls also count in the session's token
/// totals, so the main agent's tokens are what is left after them.
fn usage_rows(info: &SessionInfo, compression_model: &str) -> Vec<UsageRow> {
	let row = |kind, name: &str, model: Option<&str>, cost, input_tokens, output_tokens| UsageRow {
		kind,
		name: name.to_string(),
		model: model.map(str::to_string),
		cost: Some(cost),
		input_tokens,
		output_tokens,
		cache_read_tokens: 0,
		cache_write_tokens: 0,
	};
	let mut layers: Vec<UsageRow> = Vec::new();
	for layer in &info.layer_stats {
		let found = layers
			.iter_mut()
			.find(|row| row.name == layer.layer_type && row.model.as_deref() == Some(layer.model.as_str()));
		match found {
			Some(row) => {
				row.cost = row.cost.map(|cost| cost + layer.cost);
				row.input_tokens += layer.input_tokens;
				row.output_tokens += layer.output_tokens;
			}
			None => layers.push(row(
				"layer",
				&layer.layer_type,
				Some(layer.model.as_str()),
				layer.cost,
				layer.input_tokens,
				layer.output_tokens,
			)),
		}
	}
	let layer_input: u64 = layers.iter().map(|row| row.input_tokens).sum();
	let layer_output: u64 = layers.iter().map(|row| row.output_tokens).sum();
	let mut rows = vec![UsageRow {
		kind: "main",
		name: info.role.clone(),
		model: Some(info.model.clone()),
		cost: info.main_cost,
		input_tokens: info.input_tokens.saturating_sub(layer_input),
		output_tokens: info.output_tokens.saturating_sub(layer_output) + info.reasoning_tokens,
		cache_read_tokens: info.cache_read_tokens,
		cache_write_tokens: info.cache_write_tokens,
	}];
	rows.extend(layers);

	let compression = &info.compression_stats;
	rows.push(row(
		"helper",
		"compaction",
		Some(compression_model),
		compression.cost,
		compression.input_tokens,
		compression.output_tokens + compression.reasoning_tokens,
	));
	// The report's totals hold the built-in helpers and the plugins together;
	// the plugins are taken out by the same rule the report adds them in.
	let accounting = &info.supervisor_accounting;
	let mut plugins: Vec<UsageRow> = Vec::new();
	if accounting.plugin_reports.is_empty() {
		plugins.extend(accounting.plugin_usage.iter().map(|(label, usage)| {
			row(
				"plugin",
				label,
				None,
				usage.cost,
				usage.input_tokens,
				usage.output_tokens + usage.reasoning_tokens,
			)
		}));
	}
	plugins.extend(accounting.plugin_reports.iter().map(|(plugin, report)| {
		row(
			"plugin",
			plugin,
			None,
			report.totals.cost,
			report.totals.input_tokens,
			report.totals.output_tokens + report.totals.reasoning_tokens,
		)
	}));
	let totals = crate::session::accounting::report::SupervisorReport::for_session(info).totals;
	let plugin_cost: f64 = plugins.iter().filter_map(|row| row.cost).sum();
	let plugin_input: u64 = plugins.iter().map(|row| row.input_tokens).sum();
	let plugin_output: u64 = plugins.iter().map(|row| row.output_tokens).sum();
	rows.push(row(
		"helper",
		"built-in",
		None,
		(totals.cost - plugin_cost).max(0.0),
		totals.input_tokens.saturating_sub(plugin_input),
		(totals.output_tokens + totals.reasoning_tokens).saturating_sub(plugin_output),
	));
	rows.extend(plugins);
	rows
}

/// Ask one line in the input box. `None` when there is no live area;
/// `Some(None)` when the user dismissed the question.
pub fn ask_line(question: &str) -> Option<Option<String>> {
	if !is_active() {
		return None;
	}
	let _one_at_a_time = QUESTION.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
	let (reply, answer) = std::sync::mpsc::channel();
	with_screen(|screen| {
		let (draft, draft_attachments) = screen.composer.take();
		screen.menu = None;
		screen.question = Some(Question {
			label: crate::utils::text::strip_ansi(question).trim().to_string(),
			reply,
			draft,
			draft_attachments,
		});
		screen.redraw();
	})?;
	Some(answer.recv().ok().flatten())
}

/// Woken whenever the input thread queues a message for a busy session: a
/// `wait` call the agent is holding ends on it.
static TYPED: tokio::sync::Notify = tokio::sync::Notify::const_new();

/// Queued a message the agent has not read yet. `notify_one` keeps a permit
/// for a hold that starts listening later, so none is missed.
pub(super) fn note_typed() {
	TYPED.notify_one();
}

/// Ends when the user queues a message for the session the caller runs in.
pub async fn typed_wake() {
	TYPED.notified().await;
}

/// Whether a plain message the running turn can take now is queued for the
/// session the caller runs in. Nothing is taken: `take_typed_messages` does
/// that, where the turn adds its next results.
pub fn has_typed_messages() -> bool {
	let session = crate::session::context::current_session_id();
	with_screen(|screen| {
		session.as_deref() == Some(screen.session.as_str()) && screen.queue.front().is_some_and(Queued::joins_turn)
	})
	.unwrap_or(false)
}

/// Messages typed while the agent worked, for the running turn to take now.
/// Only plain chat at the front of the queue joins, so nothing overtakes a
/// queued command; each one is echoed into the transcript as it is taken.
pub fn take_typed_messages() -> Vec<TypedMessage> {
	let session = crate::session::context::current_session_id();
	let taken: Vec<Queued> = with_screen(|screen| {
		if session.as_deref() != Some(screen.session.as_str()) {
			return Vec::new();
		}
		let mut taken = Vec::new();
		while screen.queue.front().is_some_and(Queued::joins_turn) {
			taken.extend(screen.queue.pop_front());
		}
		if !taken.is_empty() {
			screen.redraw();
		}
		taken
	})
	.unwrap_or_default();

	taken
		.into_iter()
		.map(|queued| {
			super::session::echo_user_input(&queued.text);
			let mut message = TypedMessage {
				text: queued.text,
				images: Vec::new(),
				videos: Vec::new(),
			};
			for item in queued.attachments {
				match item {
					PendingClipboardItem::Image(image) => message.images.push(image),
					PendingClipboardItem::Video(video) => message.videos.push(video),
				}
			}
			message
		})
		.collect()
}

/// Terminal columns and rows. A terminal that reports no size (a fresh PTY)
/// gets the classic 80×24 rather than a one-column layout.
pub(super) fn terminal_size() -> (usize, usize) {
	const FALLBACK: (usize, usize) = (80, 24);
	terminal::size()
		.ok()
		.filter(|(w, h)| *w > 0 && *h > 0)
		.map_or(FALLBACK, |(w, h)| (usize::from(w), usize::from(h)))
}

/// The session's background work, oldest first: the jobs, agents and monitors
/// `/status` lists. Read by session id, so the input thread needs no session
/// context, and before taking the screen lock, so the job registries are never
/// locked inside it.
pub(super) fn background_jobs(session_id: &str, runs: &[TapJobInfo]) -> Vec<BackgroundJob> {
	let first_line = |text: &str| text.lines().next().unwrap_or_default().trim().to_string();
	let mut jobs: Vec<BackgroundJob> = crate::session::background_jobs::pending_resources_for_session(session_id)
		.into_iter()
		.map(|job| BackgroundJob {
			kind: "job",
			label: first_line(&job.label),
			detail: if job.delivering {
				Some("finishing".to_string())
			} else {
				job.status.as_deref().map(first_line)
			},
			started_at: job.started_at,
		})
		.collect();
	jobs.extend(
		runs.iter()
			.filter(|run| run.status == tap_runs::TapJobStatus::Running)
			.map(|run| BackgroundJob {
				kind: "agent",
				detail: run.live.last_action.as_deref().map(first_line),
				label: run.role.clone(),
				started_at: run.started_at,
			}),
	);
	jobs.extend(
		crate::mcp::orchestration::monitor::status_for_session(&session_id.to_string())
			.into_iter()
			.map(|monitor| BackgroundJob {
				kind: "monitor",
				label: first_line(&monitor.description),
				detail: Some(first_line(&monitor.command)),
				started_at: monitor.started_at,
			}),
	);
	jobs.sort_by_key(|job| job.started_at);
	jobs
}

fn write_stream(out: &mut impl Write, stream: Stream, text: &str) {
	match stream {
		Stream::Stdout => {
			let _ = out.write_all(text.as_bytes());
		}
		Stream::Stderr => {
			let _ = out.flush();
			let mut err = std::io::stderr().lock();
			let _ = err.write_all(text.as_bytes());
			let _ = err.flush();
		}
	}
}

impl Screen {
	pub(super) fn new(
		composer: Composer,
		completion: Completion,
		cancel: CancelHandle,
		submit: tokio::sync::mpsc::UnboundedSender<Submission>,
		changed: Arc<tokio::sync::Notify>,
		session: &str,
		role: &str,
	) -> Self {
		Self {
			drawn_rows: 0,
			cursor_row: 0,
			drawn_widths: Vec::new(),
			cursor_line: 0,
			cursor_col: 0,
			partial: None,
			activity: None,
			background: Vec::new(),
			jobs_open: false,
			spend: Spend::default(),
			live_runs: Vec::new(),
			spend_open: false,
			drawn_at: Instant::now(),
			composer,
			completion,
			menu: None,
			queue: VecDeque::new(),
			question: None,
			busy: false,
			interrupted: false,
			cancel,
			submit,
			changed,
			session: session.to_string(),
			role: role.to_string(),
			derived: Derived::default(),
		}
	}

	/// The next queued item for the turn boundary. Plain messages queued one
	/// after another merge into one message, so pipes, skills, plugin checks
	/// and retry treat them as one request; a command still goes alone.
	pub(super) fn pop_next_turn(&mut self) -> Option<Queued> {
		let mut next = self.queue.pop_front()?;
		if next.joins_turn() {
			while self.queue.front().is_some_and(Queued::joins_turn) {
				let more = self.queue.pop_front().expect("front checked above");
				next.text.push_str(QUEUED_MESSAGE_SEPARATOR);
				next.text.push_str(&more.text);
				next.attachments.extend(more.attachments);
			}
		}
		Some(next)
	}

	/// Print through the live area: erase it, write, draw it again below.
	pub(super) fn write(&mut self, stream: Stream, text: &str) {
		let mut out = std::io::stdout().lock();
		let _ = queue!(out, terminal::BeginSynchronizedUpdate);
		self.erase(&mut out);

		let mut pending = match self.partial.take() {
			Some((held, text)) if held == stream => text,
			Some((held, text)) => {
				write_stream(&mut out, held, &format!("{text}\n"));
				String::new()
			}
			None => String::new(),
		};
		pending.push_str(text);
		let complete = pending.rfind('\n').map_or(0, |index| index + 1);
		let (lines, rest) = pending.split_at(complete);
		if !lines.is_empty() {
			write_stream(&mut out, stream, lines);
		}
		if !rest.is_empty() {
			self.partial = Some((stream, rest.to_string()));
		}

		self.draw(&mut out);
		let _ = queue!(out, terminal::EndSynchronizedUpdate);
		let _ = out.flush();
	}

	/// Print pending output with its own line break, before something that
	/// must start on a fresh line.
	fn commit_partial(&mut self, out: &mut impl Write) {
		if let Some((stream, text)) = self.partial.take() {
			write_stream(out, stream, &format!("{text}\n"));
		}
	}

	pub(super) fn redraw(&mut self) {
		let mut out = std::io::stdout().lock();
		let _ = queue!(out, terminal::BeginSynchronizedUpdate);
		self.erase(&mut out);
		self.draw(&mut out);
		let _ = queue!(out, terminal::EndSynchronizedUpdate);
		let _ = out.flush();
	}

	/// Keep the spinner turning while the activity row shows, and the
	/// background row current: redrawn when its jobs change, and every second
	/// for their running times.
	pub(super) fn tick(&mut self, background: Vec<BackgroundJob>, runs: Vec<TapJobInfo>) {
		let changed = background != self.background;
		if changed {
			self.background = background;
			self.jobs_open &= !self.background.is_empty();
		}
		let spend_changed = runs != self.live_runs;
		if spend_changed {
			self.live_runs = runs;
		}
		let clock_due = !self.background.is_empty() && self.drawn_at.elapsed() >= BACKGROUND_CLOCK;
		if changed || (spend_changed && self.spend_open) || clock_due || self.activity.is_some() {
			self.redraw();
		}
	}

	/// Every spender with something to show: the published rows, then one row
	/// per subagent run, with this process's runs read live.
	pub(super) fn spenders(&self) -> Vec<UsageRow> {
		let mut runs = self.spend.runs.clone();
		tap_runs::merge_history(&mut runs, self.live_runs.clone());
		let mut rows = self.spend.rows.clone();
		rows.extend(runs.into_iter().filter_map(|run| {
			let usage = run.live.usage?;
			Some(UsageRow {
				kind: "agent",
				name: run.role,
				model: run.live.model,
				cost: Some(usage.cost),
				input_tokens: usage.input_tokens,
				output_tokens: usage.output_tokens + usage.reasoning_tokens,
				cache_read_tokens: usage.cache_read_tokens,
				cache_write_tokens: usage.cache_write_tokens,
			})
		}));
		rows.retain(|row| row.cost.is_some_and(|cost| cost > 0.0) || row.tokens() > 0);
		rows
	}

	/// Erase the live area and leave it off until the next draw.
	pub(super) fn erase_now(&mut self) {
		let mut out = std::io::stdout().lock();
		self.erase(&mut out);
		let _ = out.flush();
	}

	/// Remove the live area; the cursor ends where its top row was.
	pub(super) fn erase(&mut self, out: &mut impl Write) {
		if self.drawn_rows == 0 {
			return;
		}
		// Output can arrive before the resize event does, so the width is read
		// here rather than taken from that event.
		self.reflow(terminal_size().0);
		if self.cursor_row > 0 {
			let _ = queue!(out, cursor::MoveUp(self.cursor_row as u16));
		}
		let _ = queue!(
			out,
			cursor::MoveToColumn(0),
			terminal::Clear(terminal::ClearType::FromCursorDown)
		);
		self.drawn_rows = 0;
		self.cursor_row = 0;
	}

	/// Clear the visible screen (Ctrl+L); scrollback stays.
	pub(super) fn clear_screen(&mut self) {
		let mut out = std::io::stdout().lock();
		let _ = queue!(out, cursor::MoveTo(0, 0), terminal::Clear(terminal::ClearType::All));
		self.drawn_rows = 0;
		self.cursor_row = 0;
		self.draw(&mut out);
		let _ = out.flush();
	}

	/// Re-emit the paste switch: harmless when it is on, and it tells PTY test
	/// drivers that the box is waiting for input.
	pub(super) fn mark_prompt_ready(&mut self) {
		let _ = queue!(std::io::stdout(), crossterm::event::EnableBracketedPaste);
	}

	fn refresh_derived(&mut self) {
		let key = (self.composer.buffer().to_string(), self.composer.cursor());
		if self.derived.key.as_ref() == Some(&key) {
			return;
		}
		let buffer = self.composer.buffer();
		// Completion finds the session's plugin commands through its id, and
		// the input thread and printing tasks may carry none.
		let (painted, hint) = crate::session::context::with_session_id_sync(self.session.clone(), || {
			let hint = if self.composer.at_end() {
				self.completion.hint(buffer, self.composer.history())
			} else {
				String::new()
			};
			(self.completion.highlight(buffer), hint)
		});
		self.derived.painted = painted;
		self.derived.hint = hint;
		self.derived.key = Some(key);
	}

	/// The hint after the cursor, as shown now.
	pub(super) fn hint(&mut self) -> String {
		self.refresh_derived();
		self.derived.hint.clone()
	}

	pub(super) fn draw(&mut self, out: &mut impl Write) {
		let (width, height) = terminal_size();
		self.refresh_derived();

		let buffer = self.composer.buffer();
		let search_match = self.composer.search_match().unwrap_or_default().to_string();
		let (prompt, painted, cursor, hint) = if let Some(search) = self.composer.search() {
			(
				Prompt::Search(&search.term),
				vec![(Paint::Plain, search_match.clone())],
				search_match.len(),
				"",
			)
		} else if let Some(question) = &self.question {
			(
				Prompt::Question(&question.label),
				vec![(Paint::Plain, buffer.to_string())],
				self.composer.cursor(),
				"",
			)
		} else {
			(
				Prompt::Rail,
				self.derived.painted.clone(),
				self.composer.cursor(),
				self.derived.hint.as_str(),
			)
		};
		let status = if self.menu.is_none() && self.question.is_none() && self.composer.search().is_none() {
			self.completion
				.shell
				.status(buffer, self.composer.cursor(), width.saturating_sub(1))
		} else {
			String::new()
		};
		let spend = if self.spend_open { self.spenders() } else { Vec::new() };
		let view = View {
			width,
			height,
			partial: self.partial.as_ref().map_or("", |(_, text)| text.as_str()),
			activity: self.activity.as_ref().map(|(message, started)| Activity {
				message,
				elapsed: started.elapsed(),
			}),
			background: &self.background,
			jobs_open: self.jobs_open,
			spend: &spend,
			now: SystemTime::now(),
			// The running turn takes messages only from the front of the queue,
			// so one behind a command waits for the turn to end as well.
			queued: self
				.queue
				.iter()
				.scan(true, |front, queued| {
					*front = *front && queued.joins_turn();
					Some((queued.text.as_str(), *front))
				})
				.collect(),
			prompt,
			painted,
			cursor,
			hint,
			menu: self.menu.as_ref().map(|menu| (menu.items.as_slice(), menu.selected)),
			status: &status,
		};
		let frame = render::frame(&view);

		let _ = out.write_all(frame.lines.join("\r\n").as_bytes());
		let up = frame.rows - 1 - frame.cursor_row;
		if up > 0 {
			let _ = queue!(out, cursor::MoveUp(up as u16));
		}
		let _ = queue!(out, cursor::MoveToColumn(frame.cursor_col as u16));
		self.drawn_rows = frame.rows;
		self.cursor_row = frame.cursor_row;
		self.drawn_widths = frame.lines.iter().map(|line| render::output_width(line)).collect();
		self.cursor_line = frame.cursor_line;
		self.cursor_col = frame.cursor_col;
		self.drawn_at = Instant::now();
	}

	/// The terminal re-wraps the live area when the window changes width: find
	/// the cursor's row at `width` columns, so an erase reaches the area's top
	/// instead of leaving rows of it behind.
	fn reflow(&mut self, width: usize) {
		if self.drawn_rows > 0 {
			self.cursor_row = render::cursor_row_at(&self.drawn_widths, self.cursor_line, self.cursor_col, width);
		}
	}

	/// Print a line above the live area from code that holds the lock.
	pub(super) fn print_line(&mut self, text: &str) {
		self.write(Stream::Stdout, &format!("{text}\n"));
	}

	/// The completion menu for the text before the cursor, if it has rows.
	pub(super) fn open_menu(&mut self) {
		let items = crate::session::context::with_session_id_sync(self.session.clone(), || {
			self.completion
				.suggestions(self.composer.buffer(), self.composer.cursor())
		});
		self.menu = Some(Menu { items, selected: 0 });
	}

	/// Typing with the menu open filters it.
	pub(super) fn refresh_menu(&mut self) {
		if self.menu.is_some() {
			self.open_menu();
		}
	}

	/// Put the selected suggestion into the text. A directory keeps the menu
	/// open on its contents.
	pub(super) fn accept_menu(&mut self) {
		let Some(menu) = self.menu.take() else {
			return;
		};
		let Some(item) = menu.items.get(menu.selected) else {
			return;
		};
		let mut text = self.composer.buffer().to_string();
		let end = item.end.min(text.len());
		let start = item.start.min(end);
		let mut value = item.value.clone();
		if item.append_whitespace {
			value.push(' ');
		}
		text.replace_range(start..end, &value);
		self.composer.set_at(&text, start + value.len());
		if item.value.ends_with('/') {
			self.open_menu();
		}
	}

	/// The input box changed: wake anything waiting on it.
	pub(super) fn notify_changed(&self) {
		self.changed.notify_one();
	}
}

#[cfg(test)]
#[path = "screen_tests.rs"]
mod tests;

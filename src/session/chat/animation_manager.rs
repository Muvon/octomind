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

//! Global animation manager — owns a single persistent indicatif ProgressBar.
//!
//! Design rules (follow indicatif idioms, not against them):
//!
//! 1. One `ProgressBar` lives across the entire working period.  Between
//!    transitions (assistant response → tool execution → tool results → next
//!    API call) we only call `set_message()` to refresh cost/context.  We do
//!    NOT destroy and recreate the bar — that was the root cause of the
//!    "shadow render" where orphan tick threads drew the spinner line AFTER
//!    `stop_current()` returned.
//!
//! 2. All non-spinner output (tool results, assistant text, errors) flows
//!    through the spinner-aware print macros defined in `src/lib.rs`.  Those
//!    macros call `with_suspended_spinner` → `ProgressBar::suspend()` which
//!    is indicatif's documented mechanism for interleaving output with a
//!    live spinner.  No races, no ghost lines.
//!
//! 3. Real teardown (`stop_current`) is reserved for genuine boundaries:
//!    user prompt imminent (suspend/resume), API error, operation cancelled,
//!    session exit.  Teardown is fully awaited (not fire-and-forgotten) so
//!    indicatif's steady-tick thread is joined before we return and no
//!    ghost tick can redraw on top of subsequent output.
//!
//! 4. Elapsed time is rendered via indicatif's `with_key` so the timer is
//!    computed inside the steady-tick thread's draw call — immune to any
//!    mutex starvation from `suspend()` under heavy output.
//!
//! 5. In an interactive terminal session the input area at the bottom of the
//!    terminal draws the activity row itself, so no indicatif bar is created:
//!    the manager only hands it the message (see `Indicator::ActivityRow`).

use crate::log_debug;
use indicatif::{ProgressBar, ProgressState, ProgressStyle};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::watch;

/// Shared animation state for dynamic updates
#[derive(Clone)]
pub struct AnimationState {
	/// Current cost (stored as u64; multiply by 10000 for precision)
	pub cost: Arc<AtomicU64>,
	/// Current context tokens
	pub context_tokens: Arc<AtomicU64>,
	/// Max threshold for percentage calculation
	pub max_threshold: Arc<AtomicU64>,
}

impl AnimationState {
	pub fn new() -> Self {
		Self {
			cost: Arc::new(AtomicU64::new(0)),
			context_tokens: Arc::new(AtomicU64::new(0)),
			max_threshold: Arc::new(AtomicU64::new(0)),
		}
	}

	pub fn update_cost(&self, cost: f64) {
		self.cost.store((cost * 10000.0) as u64, Ordering::Relaxed);
	}

	pub fn get_cost(&self) -> f64 {
		self.cost.load(Ordering::Relaxed) as f64 / 10000.0
	}

	pub fn update_context_tokens(&self, tokens: u64) {
		self.context_tokens.store(tokens, Ordering::Relaxed);
	}

	pub fn get_context_tokens(&self) -> u64 {
		self.context_tokens.load(Ordering::Relaxed)
	}

	pub fn update_max_threshold(&self, threshold: usize) {
		self.max_threshold.store(threshold as u64, Ordering::Relaxed);
	}

	pub fn get_max_threshold(&self) -> usize {
		self.max_threshold.load(Ordering::Relaxed) as usize
	}
}

impl Default for AnimationState {
	fn default() -> Self {
		Self::new()
	}
}

/// What is showing the activity right now.
enum Indicator {
	/// indicatif's spinner line.
	Bar(ProgressBar),
	/// The activity row of the interactive input area.
	ActivityRow,
}

/// Global animation manager — singleton.
pub struct AnimationManager {
	/// The live indicator (None = not running).
	spinner: Arc<Mutex<Option<Indicator>>>,
	/// Shared animation state (cost/context/threshold) updated by callers.
	state: AnimationState,
	/// Optional session-level cancellation receiver for instant Ctrl+C response.
	cancel_rx: Arc<Mutex<Option<watch::Receiver<bool>>>>,
	/// Handle for the cancellation watcher task (so we can abort it on stop).
	cancel_watcher: Arc<Mutex<Option<tokio::task::JoinHandle<()>>>>,
	/// Suspended flag — prevents animation from starting during user prompts.
	suspended: Arc<AtomicBool>,
	/// Sticky activity label (the agent's self-reported "what I'm doing").
	/// Shown instead of "Working …" until overwritten or the spinner stops.
	label: Arc<Mutex<Option<String>>>,
	/// Transient phase (compression, verify-gate, recall…). Overrides the
	/// sticky label while set; `clear_phase` restores it.
	phase: Arc<Mutex<Option<String>>>,
}

impl AnimationManager {
	pub fn new() -> Self {
		Self {
			spinner: Arc::new(Mutex::new(None)),
			state: AnimationState::new(),
			cancel_rx: Arc::new(Mutex::new(None)),
			cancel_watcher: Arc::new(Mutex::new(None)),
			suspended: Arc::new(AtomicBool::new(false)),
			label: Arc::new(Mutex::new(None)),
			phase: Arc::new(Mutex::new(None)),
		}
	}

	/// Resolve the spinner label: transient phase > sticky label > "Working …".
	fn resolved_label(&self) -> String {
		if let Some(p) = self.phase.lock().unwrap().clone() {
			return p;
		}
		if let Some(l) = self.label.lock().unwrap().clone() {
			return l;
		}
		"Working …".to_string()
	}

	/// Rebuild the message from current state + resolved label and show it.
	fn refresh_message(&self, indicator: &Indicator) {
		let cost_bits = self.state.cost.load(Ordering::Relaxed);
		let ctx = self.state.context_tokens.load(Ordering::Relaxed);
		let thresh = self.state.max_threshold.load(Ordering::Relaxed);
		let message = build_spinner_message(cost_bits, ctx, thresh, &self.resolved_label());
		match indicator {
			Indicator::Bar(pb) => pb.set_message(message),
			Indicator::ActivityRow => crate::utils::terminal_output::set_activity(Some(message)),
		}
	}

	/// Get shared animation state for external updates.
	pub fn get_state(&self) -> AnimationState {
		self.state.clone()
	}

	/// Set cancellation receiver for instant Ctrl+C stop.
	pub fn set_cancel_receiver(&self, rx: watch::Receiver<bool>) {
		*self.cancel_rx.lock().unwrap() = Some(rx);
	}

	/// Clear cancellation receiver.
	pub fn clear_cancel_receiver(&self) {
		*self.cancel_rx.lock().unwrap() = None;
	}

	/// Suspend animation — stops current animation and blocks new ones from starting.
	/// Use this before displaying interactive user prompts.
	pub async fn suspend(&self) {
		self.suspended.store(true, Ordering::SeqCst);
		self.stop_current().await;
	}

	/// Resume animation — allows animation to start again.
	pub fn resume(&self) {
		self.suspended.store(false, Ordering::SeqCst);
	}

	/// Check if animation is suspended.
	pub fn is_suspended(&self) -> bool {
		self.suspended.load(Ordering::SeqCst)
	}

	/// Execute a closure while the spinner is suspended (indicatif handles
	/// draw/restore).  If no spinner is active, just runs the closure.
	///
	/// This is what the spinner-aware print macros in `src/lib.rs` call.
	pub fn with_suspended_spinner<F, R>(&self, f: F) -> R
	where
		F: FnOnce() -> R,
	{
		// Clone the ProgressBar out from under our mutex BEFORE calling
		// `pb.suspend(f)`. Holding `self.spinner` across `suspend` would
		// deadlock the moment `f` reenters via shadowed print macros.
		//
		// Callers must NOT nest `with_suspended_spinner`: indicatif's
		// `pb.suspend()` takes an internal RwLock and is not reentrant.
		// Wrap only the leaf write that bypasses our shadowed print macros
		// (e.g. a foreign-crate API that writes directly to stdout).
		//
		// We also flush stdout/stderr INSIDE the suspend closure before
		// returning. indicatif draws on stderr (unbuffered) but our caller
		// writes the user-visible text on stdout (line-buffered to a TTY).
		// Without an explicit flush, indicatif's redraw can land on the
		// terminal BEFORE the stdout bytes do, so the spinner re-paints on
		// the same row the caller meant to write — leaving residue like
		// "Working … ─────" glued together.
		let pb = match &*self.spinner.lock().unwrap() {
			Some(Indicator::Bar(pb)) => Some(pb.clone()),
			_ => None,
		};
		match pb {
			Some(pb) => pb.suspend(|| {
				let r = f();
				use std::io::Write;
				let _ = std::io::stdout().flush();
				let _ = std::io::stderr().flush();
				r
			}),
			None => f(),
		}
	}

	/// Start the spinner (idempotent).  If already running, just refreshes
	/// the message from current shared state.  Respects suspended flag and
	/// output mode.
	pub async fn start_animation(&self, mode: &crate::session::output::OutputMode) {
		if self.is_suspended() {
			return;
		}
		if !mode.should_show_animations() {
			return;
		}
		self.ensure_started_internal();
	}

	/// Start with explicit cost/context values.  Automatically detects
	/// interactive vs non-interactive mode.
	///
	/// In non-interactive terminal modes this prints a single static status line.
	pub async fn start_with_params(&self, cost: f64, context_tokens: u64, max_threshold: usize) {
		if self.is_suspended() {
			return;
		}

		let output_mode = crate::config::with_thread_config(|config| config.output_mode())
			.unwrap_or(crate::session::output::OutputMode::NonInteractive);

		// Non-interactive: static status line, no spinner.
		if !output_mode.should_show_animations() {
			if output_mode.is_terminal_mode() {
				if cost > 0.0 {
					println!(" ── cost: ${:.5} ────────────────────────────────────────", cost);
				} else if max_threshold > 0 {
					let percentage = (context_tokens as f64 / max_threshold as f64 * 100.0).min(100.0);
					println!(
						" ── context: {:.1}% ────────────────────────────────────────",
						percentage
					);
				}
			}
			return;
		}

		self.state.update_cost(cost);
		self.state.update_context_tokens(context_tokens);
		self.state.update_max_threshold(max_threshold);

		self.ensure_started_internal();
	}

	/// Refresh the displayed cost/context message on the live spinner.
	///
	/// Cheap and allocation-light: only calls `set_message` when values
	/// actually changed since last update.  Call this from hot paths
	/// (multi-hop tool loops) instead of stop/start churn.
	pub fn update_state(&self, cost: f64, context_tokens: u64, max_threshold: usize) {
		self.state.update_cost(cost);
		self.state.update_context_tokens(context_tokens);
		self.state.update_max_threshold(max_threshold);

		let guard = self.spinner.lock().unwrap();
		if let Some(ref indicator) = *guard {
			self.refresh_message(indicator);
		}
	}

	/// Set a transient phase label on the spinner (e.g. "Validating (rust)…").
	///
	/// Starts the spinner if not running (respects output mode / suspended flag),
	/// then replaces the standard "Working …" message with the given phase until
	/// `clear_phase()` is called or the spinner is stopped. Cost/context prefix
	/// is preserved so the user still sees `[$1.23|45%] Validating (rust)…`.
	pub async fn set_phase(&self, phase: &str) {
		if self.is_suspended() {
			return;
		}
		let output_mode = crate::config::with_thread_config(|c| c.output_mode())
			.unwrap_or(crate::session::output::OutputMode::NonInteractive);
		if !output_mode.should_show_animations() {
			return;
		}

		*self.phase.lock().unwrap() = Some(phase.to_string());
		self.ensure_started_internal();
	}

	/// Clear the phase label and restore the sticky activity label (or the
	/// standard "Working …" message). No-op if the spinner isn't running.
	pub fn clear_phase(&self) {
		*self.phase.lock().unwrap() = None;
		let guard = self.spinner.lock().unwrap();
		if let Some(ref indicator) = *guard {
			self.refresh_message(indicator);
		}
	}

	/// Set the phase only when a spinner is already on screen.
	///
	/// `set_phase` reads the thread-local output mode, which a spawned task
	/// does not inherit; callers that already know they are interactive (the
	/// MCP notification drain) use this instead. Never starts a spinner.
	pub fn set_phase_if_running(&self, phase: &str) {
		let guard = self.spinner.lock().unwrap();
		if let Some(ref indicator) = *guard {
			*self.phase.lock().unwrap() = Some(phase.to_string());
			self.refresh_message(indicator);
		}
	}

	/// Set (or clear with `None`) the sticky activity label — the agent's
	/// self-reported "what I'm doing". Unlike `set_phase` this never starts
	/// the spinner; it only refreshes a live one. Survives `update_state`
	/// refreshes and `clear_phase`; cleared on `stop_current`.
	pub fn set_label(&self, label: Option<String>) {
		*self.label.lock().unwrap() = label;
		let guard = self.spinner.lock().unwrap();
		if let Some(ref indicator) = *guard {
			self.refresh_message(indicator);
		}
	}

	/// Create the bar if not yet running, else refresh its message.
	///
	/// This is the core: we never destroy+recreate on transitions; we only
	/// ever create once per working period and refresh the displayed values.
	fn ensure_started_internal(&self) {
		let mut guard = self.spinner.lock().unwrap();

		if let Some(ref indicator) = *guard {
			// Already running — just refresh the message from current state.
			self.refresh_message(indicator);
			return;
		}

		if crate::utils::terminal_output::shows_activity() {
			let indicator = Indicator::ActivityRow;
			self.refresh_message(&indicator);
			*guard = Some(indicator);
			drop(guard);
			self.spawn_cancel_watcher();
			return;
		}

		// Create the bar.  indicatif's own steady-tick thread handles drawing.
		let pb = ProgressBar::new_spinner();
		pb.set_style(
			ProgressStyle::default_spinner()
				.with_key("elapsed_custom", |ps: &ProgressState, w: &mut dyn std::fmt::Write| {
					let elapsed = ps.elapsed();
					if elapsed.as_secs() > 0 {
						let _ = write!(
							w,
							"({} • Ctrl+C to interrupt)",
							crate::session::chat::animation::format_elapsed_time(elapsed)
						);
					} else {
						let _ = write!(w, "(Ctrl+C to interrupt)");
					}
				})
				.template(" {spinner:.cyan} {msg:.cyan} {elapsed_custom:.cyan.dim}")
				.unwrap()
				.tick_chars("⠋⠙⠹⠸⠼⠴⠦⠧"),
		);

		let indicator = Indicator::Bar(pb.clone());
		self.refresh_message(&indicator);
		pb.enable_steady_tick(Duration::from_millis(100));

		*guard = Some(indicator);
		drop(guard);

		// Spawn a small watcher for session cancellation (Ctrl+C).  It only
		// lives as long as the spinner does; stop_current aborts it.
		self.spawn_cancel_watcher();
	}

	/// Spawn a lightweight watcher that clears the indicator when the
	/// session cancellation channel fires.  Event-driven, no busy loop.
	fn spawn_cancel_watcher(&self) {
		let cancel_rx = self.cancel_rx.lock().unwrap().clone();
		let Some(mut rx) = cancel_rx else {
			return;
		};

		let spinner_ref = self.spinner.clone();
		let cancel_watcher = self.cancel_watcher.clone();

		// Abort any prior watcher before spawning a new one.
		if let Some(prior) = cancel_watcher.lock().unwrap().take() {
			prior.abort();
		}

		let handle = tokio::spawn(async move {
			loop {
				if *rx.borrow() {
					break;
				}
				if rx.changed().await.is_err() {
					return;
				}
			}

			// Drop the shared reference first so subsequent print macros don't
			// try to suspend a dead bar.
			let indicator = spinner_ref.lock().unwrap().take();
			match indicator {
				// Clear the bar inside spawn_blocking so we never block the async runtime.
				Some(Indicator::Bar(pb)) => {
					let _ = tokio::task::spawn_blocking(move || {
						pb.finish_and_clear();
						pb.disable_steady_tick();
					})
					.await;
				}
				Some(Indicator::ActivityRow) => crate::utils::terminal_output::set_activity(None),
				None => {}
			}
			log_debug!("Animation cancelled via session cancellation channel");
		});

		*cancel_watcher.lock().unwrap() = Some(handle);
	}

	#[cfg(test)]
	/// Test-only: inject/replace the live spinner so tests can observe
	/// suspension behavior against a recording draw target.
	pub(crate) fn install_test_spinner(&self, pb: Option<ProgressBar>) {
		*self.spinner.lock().unwrap() = pb.map(Indicator::Bar);
	}

	/// Stop the current animation fully — indicatif's tick thread is joined
	/// BEFORE this function returns so no ghost draw can race with
	/// subsequent output.
	pub async fn stop_current(&self) {
		// Keep output coordinated with the bar until its terminal line is clear.
		let indicator = {
			let mut spinner = self.spinner.lock().unwrap();
			if let Some(Indicator::Bar(pb)) = spinner.as_ref() {
				pb.finish_and_clear();
			}
			spinner.take()
		};

		// A new working period starts with a clean label/phase slate.
		*self.label.lock().unwrap() = None;
		*self.phase.lock().unwrap() = None;

		// Abort the cancellation watcher if any.
		if let Some(handle) = self.cancel_watcher.lock().unwrap().take() {
			handle.abort();
		}

		// Clear cancel receiver (clean slate for next cycle).
		self.clear_cancel_receiver();

		let pb = match indicator {
			Some(Indicator::Bar(pb)) => pb,
			Some(Indicator::ActivityRow) => {
				crate::utils::terminal_output::set_activity(None);
				return;
			}
			None => return,
		};

		// Teardown must finish before the caller renders an error or prompt.
		tokio::task::spawn_blocking(move || {
			pb.disable_steady_tick();
		})
		.await
		.expect("spinner tick thread cleanup failed");
	}

	/// True if a spinner is currently live.
	pub fn is_running(&self) -> bool {
		self.spinner.lock().unwrap().is_some()
	}
}

impl Default for AnimationManager {
	fn default() -> Self {
		Self::new()
	}
}

/// Build a spinner message: status body (plain, no embedded ANSI) + label.
/// The template's `{msg:.cyan}` directive paints the entire message cyan —
/// matching the original spinner appearance. Inline ANSI in the body would
/// locally override the cyan and break uniform line coloring, so we use the
/// plain body here and rely on glyph contrast for the bar.
fn build_spinner_message(cost_bits: u64, ctx: u64, thresh: u64, label: &str) -> String {
	let cost = cost_bits as f64 / 10000.0;
	let body = crate::session::chat::status_prefix::build_status_body_plain(cost, ctx, thresh);
	if body.is_empty() {
		label.to_string()
	} else {
		format!("{} {}", body, label)
	}
}

/// Global animation manager instance.
pub static GLOBAL_ANIMATION_MANAGER: std::sync::OnceLock<AnimationManager> = std::sync::OnceLock::new();

/// Get global animation manager instance.
pub fn get_animation_manager() -> &'static AnimationManager {
	GLOBAL_ANIMATION_MANAGER.get_or_init(AnimationManager::new)
}

#[cfg(test)]
#[path = "animation_manager_tests.rs"]
mod tests;

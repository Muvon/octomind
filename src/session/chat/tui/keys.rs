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

//! Keys and pastes, read on a thread of their own so the input box stays live
//! while the agent works and while a tool blocks on a question.
//!
//! Each event is applied to the screen under its lock; anything slow or
//! printing (clipboard probes, history file, help) runs after the lock is
//! released, as an [`Effect`].

use super::render::SPINNER_FRAME;
use super::screen::{self, Queued, Screen, Submission};
use super::{clipboard, shell_input};
use crate::session::cancellation::CancelHandle;
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub(super) enum Effect {
	Help,
	/// Ctrl+V (`None`) or a terminal paste: attach a clipboard image or video
	/// if there is one, else insert the text.
	Clipboard(Option<String>),
	SaveHistory {
		role: String,
		line: String,
	},
	Interrupt(CancelHandle),
	ForceExit,
	Suspend,
}

/// Read keys until `stop` is set; between keys, keep the spinner turning and
/// the background jobs current.
pub(super) fn input_loop(stop: Arc<AtomicBool>) {
	while !stop.load(Ordering::SeqCst) {
		match event::poll(SPINNER_FRAME) {
			Ok(true) => match event::read() {
				Ok(event) => {
					let effects = screen::with_screen(|screen| {
						let effects = handle(screen, event);
						screen.redraw();
						effects
					})
					.unwrap_or_default();
					run_effects(effects);
				}
				Err(error) => {
					crate::log_debug!("Terminal input stopped: {}", error);
					return;
				}
			},
			Ok(false) => {}
			Err(error) => {
				crate::log_debug!("Terminal input stopped: {}", error);
				return;
			}
		}
		let Some(session) = screen::with_screen(|screen| screen.session.clone()) else {
			continue;
		};
		let runs = crate::session::tap_runs::list_jobs_for(&session);
		let background = screen::background_jobs(&session, &runs);
		screen::with_screen(|screen| screen.tick(background, runs));
	}
}

pub(super) fn handle(screen: &mut Screen, event: Event) -> Vec<Effect> {
	let mut effects = Vec::new();
	match event {
		Event::Paste(text) => effects.push(Effect::Clipboard(Some(text))),
		Event::Resize(columns, _) => screen.reflow(usize::from(columns)),
		Event::Key(key) if key.kind != KeyEventKind::Release => {
			if screen.question.is_some() {
				question_key(screen, key);
			} else if screen.composer.search().is_some() {
				search_key(screen, key, &mut effects);
			} else if !(screen.menu.is_some() && menu_key(screen, key)) {
				edit_key(screen, key, &mut effects);
				screen.refresh_menu();
			}
			screen.notify_changed();
		}
		_ => {}
	}
	effects
}

fn ctrl(key: &KeyEvent, c: char) -> bool {
	key.code == KeyCode::Char(c) && key.modifiers == KeyModifiers::CONTROL
}

fn alt(key: &KeyEvent, c: char) -> bool {
	key.code == KeyCode::Char(c)
		&& key.modifiers.contains(KeyModifiers::ALT)
		&& !key.modifiers.contains(KeyModifiers::SHIFT)
}

/// Typed characters: no modifier, or Shift for capitals and symbols.
fn typed(key: &KeyEvent) -> Option<char> {
	match key.code {
		KeyCode::Char(c) if key.modifiers.difference(KeyModifiers::SHIFT).is_empty() => Some(c),
		_ => None,
	}
}

fn question_key(screen: &mut Screen, key: KeyEvent) {
	let dismissed = ctrl(&key, 'c') || key.code == KeyCode::Esc || (ctrl(&key, 'd') && screen.composer.is_empty());
	if key.code == KeyCode::Enter && key.modifiers.is_empty() || dismissed {
		let Some(question) = screen.question.take() else {
			return;
		};
		let (answer, _) = screen.composer.take();
		screen.composer.set(&question.draft);
		screen.composer.attachments = question.draft_attachments;
		let shown = if dismissed {
			"\x1b[2m(dismissed)\x1b[0m"
		} else {
			answer.as_str()
		};
		screen.print_line(&format!("\x1b[1m{}\x1b[0m {}", question.label, shown));
		let _ = question.reply.send((!dismissed).then_some(answer));
		return;
	}
	// Plain line editing only: no menus, history or commands inside an answer.
	let composer = &mut screen.composer;
	match key.code {
		KeyCode::Backspace => composer.backspace(),
		KeyCode::Delete => composer.delete(),
		KeyCode::Left => composer.left(),
		KeyCode::Right => composer.right(),
		KeyCode::Home => composer.home(),
		KeyCode::End => composer.end(),
		_ if ctrl(&key, 'a') => composer.home(),
		_ if ctrl(&key, 'e') => composer.end(),
		_ if ctrl(&key, 'u') => composer.cut_to_line_start(),
		_ if ctrl(&key, 'k') => composer.cut_to_line_end(),
		_ if ctrl(&key, 'w') => composer.backspace_word(),
		_ => {
			if let Some(c) = typed(&key) {
				composer.insert(&c.to_string());
			}
		}
	}
}

fn search_key(screen: &mut Screen, key: KeyEvent, effects: &mut Vec<Effect>) {
	if let Some(c) = typed(&key) {
		screen.composer.search_type(c);
	} else if key.code == KeyCode::Backspace {
		screen.composer.search_erase();
	} else if ctrl(&key, 'r') {
		screen.composer.search_older();
	} else if key.code == KeyCode::Esc || ctrl(&key, 'c') || ctrl(&key, 'g') {
		screen.composer.cancel_search();
	} else if key.code == KeyCode::Enter {
		screen.composer.accept_search();
		submit(screen, false, effects);
	} else {
		// Ctrl+E, arrows and the rest leave search with the match ready to edit.
		screen.composer.accept_search();
	}
}

/// Keys the open completion menu takes; false lets the key edit the text.
fn menu_key(screen: &mut Screen, key: KeyEvent) -> bool {
	let Some(menu) = screen.menu.as_mut() else {
		return false;
	};
	let count = menu.items.len().max(1);
	match key.code {
		KeyCode::Tab | KeyCode::Down => menu.selected = (menu.selected + 1) % count,
		KeyCode::BackTab | KeyCode::Up => menu.selected = (menu.selected + count - 1) % count,
		_ if ctrl(&key, 'n') => menu.selected = (menu.selected + 1) % count,
		_ if ctrl(&key, 'p') => menu.selected = (menu.selected + count - 1) % count,
		KeyCode::Enter if key.modifiers.is_empty() && !menu.items.is_empty() => screen.accept_menu(),
		KeyCode::Esc => screen.menu = None,
		KeyCode::Left | KeyCode::Right | KeyCode::Home | KeyCode::End => {
			screen.menu = None;
			return false;
		}
		_ => return false,
	}
	true
}

fn accept_hint(screen: &mut Screen) -> bool {
	let hint = screen.hint();
	if hint.is_empty() {
		return false;
	}
	screen.composer.insert(&hint);
	true
}

fn edit_key(screen: &mut Screen, key: KeyEvent, effects: &mut Vec<Effect>) {
	let composer = &mut screen.composer;
	let mods = key.modifiers;
	let word_mods = mods.intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
	match key.code {
		KeyCode::Enter if mods.contains(KeyModifiers::CONTROL) => send_now(screen, effects),
		KeyCode::Enter if mods.intersects(KeyModifiers::ALT | KeyModifiers::SHIFT) => composer.insert("\n"),
		KeyCode::Enter => submit(screen, false, effects),
		_ if ctrl(&key, 'j') => composer.insert("\n"),
		KeyCode::Tab => {
			screen.open_menu();
			if screen.menu.as_ref().is_some_and(|menu| menu.items.len() == 1) {
				screen.accept_menu();
			}
		}
		KeyCode::BackTab => composer.start_search(),
		_ if ctrl(&key, 'r') => composer.start_search(),
		KeyCode::Up if composer.on_first_line() => {
			if composer.is_empty() && !screen.queue.is_empty() {
				pull_back_queued(screen);
			} else {
				composer.history_prev();
			}
		}
		KeyCode::Up => composer.line_up(),
		KeyCode::Down if composer.on_last_line() => composer.history_next(),
		KeyCode::Down => composer.line_down(),
		_ if ctrl(&key, 'p') => composer.history_prev(),
		_ if ctrl(&key, 'n') => composer.history_next(),
		_ if ctrl(&key, 'c') => ctrl_c(screen, effects),
		KeyCode::Esc => {
			if screen.busy && !screen.interrupted {
				interrupt(screen, effects);
			}
		}
		_ if ctrl(&key, 'd') => {
			if !composer.is_empty() {
				composer.delete();
			} else if !screen.busy {
				let _ = screen.submit.send(Submission::Exit);
			}
		}
		_ if ctrl(&key, 'g') => submit(screen, true, effects),
		_ if ctrl(&key, 'v') => effects.push(Effect::Clipboard(None)),
		_ if ctrl(&key, 'l') => screen.clear_screen(),
		_ if ctrl(&key, 'z') => effects.push(Effect::Suspend),
		_ if ctrl(&key, 't') => screen.jobs_open = !screen.jobs_open && !screen.background.is_empty(),
		_ if ctrl(&key, 's') => screen.spend_open = !screen.spend_open && !screen.spenders().is_empty(),
		KeyCode::Home => composer.home(),
		_ if ctrl(&key, 'a') => composer.home(),
		_ if ctrl(&key, 'e') => {
			if !accept_hint(screen) {
				screen.composer.end();
			}
		}
		KeyCode::End => composer.end(),
		KeyCode::Left if word_mods => composer.word_left(),
		KeyCode::Right if word_mods => composer.word_right(),
		_ if alt(&key, 'b') => composer.word_left(),
		_ if alt(&key, 'f') => composer.word_right(),
		KeyCode::Left => composer.left(),
		_ if ctrl(&key, 'b') => composer.left(),
		KeyCode::Right | KeyCode::Char('f') if key.code == KeyCode::Right || ctrl(&key, 'f') => {
			if !(composer.at_end() && accept_hint(screen)) {
				screen.composer.right();
			}
		}
		KeyCode::Backspace if mods.contains(KeyModifiers::ALT) => composer.backspace_word(),
		KeyCode::Backspace => composer.backspace(),
		KeyCode::Char('h') if mods == KeyModifiers::CONTROL | KeyModifiers::ALT => composer.backspace_word(),
		_ if ctrl(&key, 'h') => composer.backspace(),
		_ if ctrl(&key, 'w') => composer.backspace_word(),
		KeyCode::Delete => composer.delete(),
		KeyCode::Char('d') if mods.contains(KeyModifiers::ALT) => composer.cut_word_right(),
		_ if ctrl(&key, 'u') => composer.cut_to_line_start(),
		_ if ctrl(&key, 'k') => composer.cut_to_line_end(),
		_ if ctrl(&key, 'y') => composer.yank(),
		_ => {
			if let Some(c) = typed(&key) {
				type_char(screen, c, effects);
			}
		}
	}
}

fn type_char(screen: &mut Screen, c: char, effects: &mut Vec<Effect>) {
	let composer = &mut screen.composer;
	if c == '?' && composer.is_empty() {
		effects.push(Effect::Help);
		return;
	}
	// Chat pickers must not take over literal shell redirections or user@host.
	let shell = shell_input(composer.buffer()).is_some();
	let at_line_start = composer.cursor() == 0 || composer.buffer()[..composer.cursor()].ends_with('\n');
	composer.insert(&c.to_string());
	if !shell && (c == '@' || (c == '>' && at_line_start)) {
		screen.open_menu();
	}
}

fn pull_back_queued(screen: &mut Screen) {
	if let Some(queued) = screen.queue.pop_back() {
		screen.composer.set(&queued.text);
		screen.composer.attachments = queued.attachments;
	}
}

/// Ctrl+C clears typed text first. With an empty box it interrupts a working
/// agent (twice forces exit), or, at an idle prompt, cancels like before.
fn ctrl_c(screen: &mut Screen, effects: &mut Vec<Effect>) {
	let had_text = !screen.composer.is_empty() || !screen.composer.attachments.is_empty();
	screen.composer.take();
	screen.menu = None;
	if screen.busy {
		if had_text {
			return;
		}
		if screen.interrupted {
			effects.push(Effect::ForceExit);
		} else {
			interrupt(screen, effects);
		}
	} else {
		let _ = screen.submit.send(Submission::Cancelled);
	}
}

fn interrupt(screen: &mut Screen, effects: &mut Vec<Effect>) {
	screen.interrupted = true;
	effects.push(Effect::Interrupt(screen.cancel.clone()));
}

/// Enter: send now at an idle prompt, queue while the agent works.
fn submit(screen: &mut Screen, add_only: bool, effects: &mut Vec<Effect>) {
	if !add_only && screen.composer.buffer().trim() == "?" {
		screen.composer.take();
		effects.push(Effect::Help);
		return;
	}
	screen.menu = None;
	let (text, attachments) = screen.composer.take();
	// A line starting with whitespace stays out of history, as in bash.
	if !text.trim().is_empty() && !text.starts_with(char::is_whitespace) {
		screen.composer.push_history(&text);
		effects.push(Effect::SaveHistory {
			role: screen.role.clone(),
			line: text.clone(),
		});
	}
	let queued = Queued {
		text,
		attachments,
		add_only,
	};
	if screen.busy {
		if !queued.text.trim().is_empty() || !queued.attachments.is_empty() {
			screen.queue.push_back(queued);
			super::screen::note_typed();
		}
	} else {
		screen.busy = true;
		let _ = screen.submit.send(Submission::Line(queued));
	}
}

/// Ctrl+Enter: send now. While the agent works, queue the message and
/// interrupt the turn, so the queue goes out at once instead of after the
/// running step.
fn send_now(screen: &mut Screen, effects: &mut Vec<Effect>) {
	let was_busy = screen.busy;
	submit(screen, false, effects);
	if was_busy && !screen.queue.is_empty() && !screen.interrupted {
		interrupt(screen, effects);
	}
}

fn run_effects(effects: Vec<Effect>) {
	for effect in effects {
		match effect {
			Effect::Help => super::session::print_shortcuts_help(),
			Effect::Clipboard(paste) => clipboard::attach_or_paste(paste),
			Effect::SaveHistory { role, line } => {
				if let Err(error) = crate::session::history::append_to_session_history_file(&role, &line) {
					crate::log_info!("Could not append to history file for role '{}': {}", role, error);
				}
			}
			Effect::Interrupt(cancel) => {
				// Cancel first: anything after it may wait on a lock.
				cancel.cancel();
				crate::telemetry::record_cancel();
			}
			Effect::ForceExit => {
				super::terminal::leave();
				std::eprintln!("\n\u{1f6d1} Forcing exit...");
				let _ = crate::mcp::server::cleanup_servers();
				std::process::exit(130);
			}
			Effect::Suspend => {
				screen::with_screen(|screen| screen.erase_now());
				super::terminal::suspend_process();
				screen::with_screen(|screen| screen.redraw());
			}
		}
	}
}

#[cfg(test)]
#[path = "keys_tests.rs"]
mod tests;

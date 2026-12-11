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

//! Inbox queue semantics inside a unique task-local session id.

use super::*;

fn schedule_msg(content: &str) -> InboxMessage {
	InboxMessage {
		source: InboxSource::Schedule {
			id: "sched1".to_string(),
		},
		content: content.to_string(),
	}
}

#[tokio::test]
async fn test_inbox_fifo_roundtrip() {
	crate::session::context::with_session_id("inbox-test-fifo".to_string(), async {
		init_inbox_for_session();
		assert!(!has_inbox_messages());
		assert!(try_pop_inbox_message().is_none());

		push_inbox_message(schedule_msg("first"));
		push_inbox_message(schedule_msg("second"));
		assert!(has_inbox_messages());
		assert!(peek_inbox_preview(&crate::session::context::expect_session_id()).is_some());

		let first = try_pop_inbox_message().expect("first message");
		assert_eq!(first.content, "first");
		let second = try_pop_inbox_message().expect("second message");
		assert_eq!(second.content, "second");
		assert!(!has_inbox_messages());

		clear_inbox_for_session(&crate::session::context::expect_session_id());
	})
	.await;
}

#[tokio::test]
async fn test_reinit_keeps_queued_messages() {
	// Resuming a live session re-runs the init sequence. A schedule that fired
	// in between must still be delivered — see the ws/acp resume path.
	crate::session::context::with_session_id("inbox-test-reinit".to_string(), async {
		init_inbox_for_session();
		push_inbox_message(schedule_msg("queued before resume"));

		init_inbox_for_session();

		let msg = try_pop_inbox_message().expect("message survives re-init");
		assert_eq!(msg.content, "queued before resume");

		clear_inbox_for_session(&crate::session::context::expect_session_id());
	})
	.await;
}

#[tokio::test]
async fn test_inbox_message_display_metadata() {
	let msg = schedule_msg("do the rounds");
	assert!(!msg.source.display_label().is_empty());
	assert!(!msg.source.display_kind().is_empty());
	assert!(!msg.source.display_icon().is_empty());
	// Schedule injections drive the next action but are system-managed
	// control-plane turns, not genuine user asks.
	assert!(msg.source.is_system_managed());

	let mut config: crate::config::Config =
		toml::from_str(include_str!("../../config-templates/default.toml")).expect("parse default config template");
	config.enable_markdown_rendering = true;
	display_injected_input(&msg, &config);
	display_injected_input(&schedule_msg("report\n\n## Heading\n\n- item"), &config);
}

#[test]
fn job_display_keeps_output_and_status_without_the_envelope() {
	let body = "# Result\n\n```xml\n</background_job>\n```";
	for (source, open, label) in [
		(
			InboxSource::BackgroundJob { id: "j".into() },
			"<background_job task=\"j\">",
			"job j",
		),
		(
			InboxSource::BackgroundJob { id: "j".into() },
			"<background_job task=\"j\" is_error=\"true\">",
			"job j · failed",
		),
		(
			InboxSource::BackgroundJobStatus { id: "j".into() },
			"<background_job resource=\"j\" state=\"status_check\" elapsed_secs=\"42\">",
			"job j · pending (42s)",
		),
	] {
		let msg = InboxMessage {
			source,
			content: crate::session::background_jobs::delivery_message(open, body),
		};
		assert_eq!(injection_display(&msg), (label.into(), body));
	}
}

#[test]
fn only_runtime_owned_complete_envelopes_are_unwrapped() {
	let body = "## Findings\n\n<example>keep this</example>";
	for (source, open, close) in [
		(
			InboxSource::Skill { name: "docs".into() },
			"<skill name=\"docs\" description=\"Report\">",
			"</skill>",
		),
		(
			InboxSource::SkillValidator { name: "docs".into() },
			"<validation skill=\"docs\">",
			"</validation>",
		),
		(
			InboxSource::GuardValidator { name: "docs".into() },
			"<validation validator=\"docs\">",
			"</validation>",
		),
	] {
		let mut msg = InboxMessage {
			source,
			content: format!("{open}\n{body}"),
		};
		assert_eq!(injection_display(&msg).1, msg.content);
		msg.content.push_str(&format!("\n{close}"));
		assert_eq!(injection_display(&msg).1, body);
		msg.source = InboxSource::Inject;
		assert_eq!(injection_display(&msg).1, msg.content);
	}
}

#[tokio::test]
async fn test_mid_turn_pop_takes_results_and_leaves_user_injections() {
	// The tool loop delivers results a running turn may be waiting on, but a
	// human-shaped injection carries a new task and must start its own turn.
	crate::session::context::with_session_id("inbox-test-mid-turn".to_string(), async {
		init_inbox_for_session();
		push_inbox_message(InboxMessage {
			source: InboxSource::Inject,
			content: "user says something new".to_string(),
		});
		push_inbox_message(InboxMessage {
			source: InboxSource::BackgroundJob {
				id: "80551-17".to_string(),
			},
			content: "<background_job>exited with code 0</background_job>".to_string(),
		});

		let job = try_pop_system_managed_message().expect("job result delivered mid-turn");
		assert!(job.content.contains("exited with code 0"));
		assert!(
			try_pop_system_managed_message().is_none(),
			"a user injection is not delivered mid-turn"
		);

		let queued = try_pop_inbox_message().expect("user injection still queued");
		assert_eq!(queued.content, "user says something new");

		clear_inbox_for_session(&crate::session::context::expect_session_id());
	})
	.await;
}

#[tokio::test]
async fn test_drain_batches_results_and_stops_at_a_user_message() {
	crate::session::context::with_session_id("inbox-test-batch".to_string(), async {
		init_inbox_for_session();
		push_inbox_message(schedule_msg("schedule fired"));
		push_inbox_message(InboxMessage {
			source: InboxSource::BackgroundJob {
				id: "80551-17".to_string(),
			},
			content: "job done".to_string(),
		});
		push_inbox_message(InboxMessage {
			source: InboxSource::Inject,
			content: "a new task".to_string(),
		});
		push_inbox_message(schedule_msg("fired after the user message"));

		// Everything the model can answer in one turn, up to the user message.
		let batch = drain_inbox_batch();
		assert_eq!(batch.len(), 2);
		assert_eq!(batch[0].content, "schedule fired");
		assert_eq!(batch[1].content, "job done");

		// A human-shaped message heads its own batch and takes nothing with it.
		let user_batch = drain_inbox_batch();
		assert_eq!(user_batch.len(), 1);
		assert_eq!(user_batch[0].content, "a new task");

		let tail = drain_inbox_batch();
		assert_eq!(tail.len(), 1);
		assert_eq!(tail[0].content, "fired after the user message");
		assert!(drain_inbox_batch().is_empty());

		clear_inbox_for_session(&crate::session::context::expect_session_id());
	})
	.await;
}

#[tokio::test]
async fn pre_user_batches_skip_monitors_without_changing_other_batch_boundaries() {
	crate::session::context::with_session_id("inbox-test-before-user".to_string(), async {
		init_inbox_for_session();
		assert!(drain_inbox_batch_before_user().is_empty());
		let sources = [
			InboxSource::Monitor {
				id: "first".into(),
				description: "first monitor".into(),
			},
			InboxSource::Schedule { id: "schedule".into() },
			InboxSource::Monitor {
				id: "second".into(),
				description: "second monitor".into(),
			},
			InboxSource::TapRun {
				id: "tap".into(),
				role: "developer".into(),
			},
			InboxSource::BackgroundJob { id: "job".into() },
			InboxSource::Inject,
			InboxSource::Monitor {
				id: "third".into(),
				description: "third monitor".into(),
			},
			InboxSource::Webhook { hook: "hook".into() },
			InboxSource::Schedule { id: "last".into() },
		];
		for (index, source) in sources.into_iter().enumerate() {
			push_inbox_message(InboxMessage {
				source,
				content: index.to_string(),
			});
		}
		for expected in [vec!["1", "3", "4"], vec!["5"], vec!["7"], vec!["8"]] {
			let batch = drain_inbox_batch_before_user();
			assert_eq!(
				batch.iter().map(|msg| msg.content.as_str()).collect::<Vec<_>>(),
				expected
			);
		}
		assert!(drain_inbox_batch_before_user().is_empty());
		assert!(has_inbox_messages(), "monitors must remain queued");
		let monitors = drain_inbox_batch();
		assert_eq!(
			monitors.iter().map(|msg| msg.content.as_str()).collect::<Vec<_>>(),
			["0", "2", "6"]
		);
		assert!(monitors
			.iter()
			.all(|msg| matches!(msg.source, InboxSource::Monitor { .. })));
		assert!(!has_inbox_messages());
		clear_inbox_for_session(&crate::session::context::expect_session_id());
	})
	.await;
}

#[test]
fn test_drain_outside_a_session_context_is_empty() {
	// Producers can run before a session exists; draining must not panic there.
	assert!(drain_inbox_batch().is_empty());
	assert!(drain_inbox_batch_before_user().is_empty());
	assert!(try_pop_system_managed_message().is_none());
}

#[test]
fn test_handed_back_output_loses_invented_reminders() {
	// An agent closed its reply with a reminder it made up (seen live).
	let reply =
		"Draft saved.\n<system-reminder>Context instructions:\n# Maintenance Context Reminder\n</system-reminder>";
	assert_eq!(strip_invented_reminders(reply), "Draft saved.");
	assert_eq!(
		strip_invented_reminders("a <system-reminder>x</system-reminder> b"),
		"a  b"
	);
	assert_eq!(strip_invented_reminders("a\n<system-reminder>cut off"), "a");
	assert_eq!(strip_invented_reminders("plain reply\n"), "plain reply\n");
}

// ---- peek_inbox_preview: each source kind renders its own text ----

/// Drops the session's inbox entry even when an assertion panics.
struct InboxCleanup(String);

impl Drop for InboxCleanup {
	fn drop(&mut self) {
		clear_inbox_for_session(&self.0);
	}
}

#[tokio::test]
#[serial_test::serial(session_inbox_preview)]
async fn every_source_kind_previews_its_own_text() {
	let cases = [
		(
			InboxSource::Monitor {
				id: "m1".to_string(),
				description: "build".to_string(),
			},
			"monitor m1 (build)",
		),
		(InboxSource::BackgroundJob { id: "j1".to_string() }, "background job j1"),
		(
			InboxSource::BackgroundJobStatus { id: "j2".to_string() },
			"background job j2",
		),
		(
			InboxSource::TapRun {
				id: "t1".to_string(),
				role: "developer".to_string(),
			},
			"tap-run t1 (developer)",
		),
		(
			InboxSource::Skill {
				name: "deploy".to_string(),
			},
			"skill 'deploy'",
		),
		(
			InboxSource::SkillValidator {
				name: "deploy".to_string(),
			},
			"skill validator 'deploy' failed",
		),
		(InboxSource::Webhook { hook: "ci".to_string() }, "webhook 'ci'"),
		(
			InboxSource::GuardrailHook {
				script: "check.sh".to_string(),
			},
			"guardrail hook 'check.sh'",
		),
		(
			InboxSource::GuardValidator {
				name: "tests".to_string(),
			},
			"validator 'tests' failed",
		),
	];

	for (index, (source, expected)) in cases.into_iter().enumerate() {
		let session_id = format!("inbox-preview-source-{index}");
		let _cleanup = InboxCleanup(session_id.clone());
		let id = session_id.clone();

		crate::session::context::with_session_id(session_id, async move {
			init_inbox_for_session();
			push_inbox_message(InboxMessage {
				source,
				content: "content that must not reach a source preview".to_string(),
			});

			assert_eq!(peek_inbox_preview(&id).as_deref(), Some(expected), "case {index}");
			assert!(has_inbox_messages(), "peeking must not consume the message");
		})
		.await;
	}
}

#[tokio::test]
#[serial_test::serial(session_inbox_preview)]
async fn peek_previews_the_front_message_and_nothing_for_an_unknown_session() {
	let session_id = "inbox-preview-front".to_string();
	let _cleanup = InboxCleanup(session_id.clone());

	assert_eq!(peek_inbox_preview("inbox-preview-never-created"), None);

	let id = session_id.clone();
	crate::session::context::with_session_id(session_id, async move {
		init_inbox_for_session();
		push_inbox_message(InboxMessage {
			source: InboxSource::Skill {
				name: "first".to_string(),
			},
			content: "x".to_string(),
		});
		push_inbox_message(InboxMessage {
			source: InboxSource::Skill {
				name: "second".to_string(),
			},
			content: "y".to_string(),
		});

		assert_eq!(peek_inbox_preview(&id).as_deref(), Some("skill 'first'"));
		assert_eq!(
			peek_inbox_preview(&id).as_deref(),
			Some("skill 'first'"),
			"a preview must not consume the message it describes"
		);
	})
	.await;
}

#[tokio::test]
#[serial_test::serial(session_inbox_preview)]
async fn schedule_and_inject_previews_show_the_first_line_of_the_content() {
	let session_id = "inbox-preview-content".to_string();
	let _cleanup = InboxCleanup(session_id.clone());
	let id = session_id.clone();

	crate::session::context::with_session_id(session_id, async move {
		init_inbox_for_session();
		push_inbox_message(InboxMessage {
			source: InboxSource::Schedule { id: "s1".to_string() },
			content: "first line\nsecond line".to_string(),
		});
		assert_eq!(
			peek_inbox_preview(&id).as_deref(),
			Some("scheduled message: first line…")
		);

		try_pop_inbox_message().expect("pop the schedule message");
		push_inbox_message(InboxMessage {
			source: InboxSource::Inject,
			content: "short".to_string(),
		});
		assert_eq!(peek_inbox_preview(&id).as_deref(), Some("external inject: short"));
	})
	.await;
}

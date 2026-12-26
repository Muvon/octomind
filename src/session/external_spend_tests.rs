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

use super::*;

#[test]
#[serial_test::serial]
fn zero_and_negative_costs_are_no_ops() {
	take(); // drain to a known state
	record(0.0);
	record(-1.0);
	record(-0.001);
	assert_eq!(take(), 0.0);
}

#[test]
#[serial_test::serial]
fn take_on_empty_accumulator_returns_zero() {
	take();
	assert_eq!(take(), 0.0);
}

#[test]
#[serial_test::serial]
fn record_then_take_returns_amount() {
	take();
	record(1.5);
	assert_eq!(take(), 1.5);
}

#[test]
#[serial_test::serial]
fn multiple_records_sum() {
	take();
	record(0.25);
	record(0.75);
	record(2.0);
	assert_eq!(take(), 3.0);
}

#[test]
#[serial_test::serial]
fn take_drains_accumulator() {
	take();
	record(2.5);
	assert_eq!(take(), 2.5);
	assert_eq!(take(), 0.0);
}

#[tokio::test]
#[serial_test::serial]
async fn spend_is_folded_only_by_the_session_that_spent_it() {
	// `octomind server` runs every session in one process: a tap run's spend in
	// one session used to land in whichever session folded next.
	use crate::session::context::with_session_id;
	take();
	with_session_id("spend-a".to_string(), async { record(0.75) }).await;
	let other = with_session_id("spend-b".to_string(), async { take() }).await;
	assert_eq!(other, 0.0, "another session must not fold this session's spend");
	let own = with_session_id("spend-a".to_string(), async { take() }).await;
	assert_eq!(own, 0.75);
}

#[tokio::test]
async fn receiving_session_identity_wins_over_ambient_scope() {
	isolated(async {
		use crate::session::context::with_session_id;
		take();
		let old = uuid::Uuid::new_v4().to_string();
		let new = uuid::Uuid::new_v4().to_string();
		with_session_id(old.clone(), async {
			record(0.25);
		})
		.await;
		with_session_id(new.clone(), async {
			record(0.5);
		})
		.await;
		with_session_id(old.clone(), async {
			assert_eq!(take_for(&new).cost, 0.5);
			assert_eq!(take_for(&old).cost, 0.25);
		})
		.await;
	})
	.await;
}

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

use super::election_lock;
use std::time::Duration;

#[test]
fn dropping_a_contended_election_does_not_pin_runtime_shutdown() {
	let dir = tempfile::tempdir().unwrap();
	let endpoint = dir.path().join("endpoint.json");
	let holder = std::fs::File::create(endpoint.with_extension("lock")).unwrap();
	holder.lock().unwrap();

	let (done, exited) = std::sync::mpsc::channel();
	let waiter = std::thread::spawn(move || {
		let runtime = tokio::runtime::Builder::new_current_thread()
			.enable_time()
			.max_blocking_threads(1)
			.build()
			.unwrap();
		runtime.block_on(async {
			{
				let mut election = std::pin::pin!(election_lock(&endpoint));
				assert!(futures::poll!(&mut election).is_pending());
			}
			// Drain any blocking job the first poll submitted before dropping
			// the runtime, so shutdown cannot race a not-yet-started worker.
			tokio::task::spawn_blocking(|| ()).await.unwrap();
		});
		drop(runtime);
		done.send(()).unwrap();
	});
	let result = exited.recv_timeout(Duration::from_secs(5));
	// Release even on failure, so a regressed blocking waiter can be joined.
	drop(holder);
	waiter.join().unwrap();
	result.expect("a cancelled election must not wait for the lock holder at shutdown");
}

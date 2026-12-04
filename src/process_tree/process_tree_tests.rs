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

use super::process_tree::ProcessTree;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::process::Command;

const TEST_ADDR: &str = "OCTOMIND_TEST_TREE_ADDR";
const TEST_DEPTH: &str = "OCTOMIND_TEST_TREE_DEPTH";

fn fixture(addr: std::net::SocketAddr, depth: u8) -> Command {
	let mut cmd = Command::new(std::env::current_exe().unwrap());
	cmd.args(["--exact", "process_tree_tests::tree_fixture"])
		.env(TEST_ADDR, addr.to_string())
		.env(TEST_DEPTH, depth.to_string())
		.stdin(Stdio::null())
		.stdout(Stdio::null())
		.stderr(Stdio::null())
		.kill_on_drop(true);
	cmd
}

#[tokio::test]
async fn tree_fixture() {
	let Ok(addr) = std::env::var(TEST_ADDR) else { return };
	let addr = addr.parse().unwrap();
	let depth: u8 = std::env::var(TEST_DEPTH).unwrap().parse().unwrap();
	// Independent tap at levels 0 and 1; an ordinary uninstrumented helper
	// at level 2. Each socket is owned exclusively by the process that opens it.
	let _child = match depth {
		0 | 1 => {
			let (guard, child) = ProcessTree::spawn(&mut fixture(addr, depth + 1)).unwrap();
			Some((Some(guard), child))
		}
		2 => Some((None, fixture(addr, 3).spawn().unwrap())),
		_ => None,
	};
	let _socket = TcpStream::connect(addr).await.unwrap();
	tokio::time::sleep(Duration::from_secs(60)).await;
}

async fn check_tree(abrupt: bool) {
	tokio::time::timeout(Duration::from_secs(20), async {
		let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
		let mut cmd = fixture(listener.local_addr().unwrap(), 0);
		let (tree, mut owner) = if abrupt {
			// The main process has no outside guard to clean up on its behalf.
			(None, cmd.spawn().unwrap())
		} else {
			let (tree, child) = ProcessTree::spawn(&mut cmd).unwrap();
			(Some(tree), child)
		};
		let mut peers = Vec::new();
		for _ in 0..4 {
			peers.push(listener.accept().await.unwrap().0);
		}
		assert!(owner.try_wait().unwrap().is_none(), "fixture exited before teardown");
		if abrupt {
			owner.start_kill().unwrap();
		}
		drop(tree);
		// Kill-on-job-close on Windows can yield exit code 0. The contract is that
		// the live owner exits and every descendant releases its socket before the deadline.
		owner.wait().await.unwrap();
		for mut peer in peers {
			// On Windows an abruptly terminated socket can reset instead of sending FIN.
			match peer.read(&mut [0]).await {
				Ok(0) => {}
				Err(err) if err.kind() == std::io::ErrorKind::ConnectionReset => {}
				result => panic!("descendant did not close its connection: {result:?}"),
			}
		}
	})
	.await
	.expect("every nested process must release its socket");
}

#[tokio::test]
async fn stopping_one_run_stops_its_nested_taps_and_helpers() {
	check_tree(false).await;
}

#[tokio::test]
async fn killing_the_main_process_stops_its_nested_taps_and_helpers() {
	check_tree(true).await;
}

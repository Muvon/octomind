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

//! Files that several sessions and processes read and rewrite at the same time:
//! session titles, the OAuth keystore, cached agent manifests. A rewrite lands
//! whole or not at all, and a read-modify-write held under `lock` never drops a
//! change another writer saved in between.

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::collections::HashMap;
use std::fs::File;
use std::io::Write;
use std::path::Path;

/// Take an exclusive lock on `lock_path`, held until the returned file drops.
/// Lock a stable sibling of the data file, never the data file itself:
/// [`replace`] swaps the data file's inode, so a lock on it guards nothing.
pub fn lock(lock_path: &Path) -> Result<File> {
	std::fs::create_dir_all(lock_path.parent().context("lock path has no parent")?)?;
	let file = File::options()
		.read(true)
		.write(true)
		.create(true)
		.truncate(false)
		.open(lock_path)
		.with_context(|| format!("failed to open {}", lock_path.display()))?;
	file.lock()
		.with_context(|| format!("failed to lock {}", lock_path.display()))?;
	Ok(file)
}

/// Replace `path` with `content`: a private (0600) temp file in the same
/// directory, synced, then renamed over the target. Rename is atomic on POSIX
/// and on NFS, so a reader sees the old content or the new, never a partial file.
pub fn replace(path: &Path, content: &[u8]) -> Result<()> {
	let dir = path.parent().context("file path has no parent")?;
	std::fs::create_dir_all(dir)?;
	let mut tmp = tempfile::NamedTempFile::new_in(dir)
		.with_context(|| format!("failed to create a temp file in {}", dir.display()))?;
	tmp.write_all(content)?;
	tmp.as_file().sync_all()?;
	rename_over(tmp, path).with_context(|| format!("failed to replace {}", path.display()))?;
	Ok(())
}

/// Rename the synced temp file over `path` in one call.
#[cfg(not(windows))]
fn rename_over(tmp: tempfile::NamedTempFile, path: &Path) -> std::io::Result<()> {
	tmp.persist(path).map(|_| ()).map_err(|e| e.error)
}

/// Total rename attempts: five in the retry loop plus one final. A handful of
/// short waits rides out a handle another process holds for a moment; more than
/// that is a real failure, not a race.
#[cfg(windows)]
const REPLACE_ATTEMPTS: u32 = 6;

/// Wait before the second attempt; it doubles after every failed attempt, so the
/// scheduled waits total exactly 20+40+80+160+320 = 620ms of sleeping and the
/// wall-clock time is at least that.
#[cfg(windows)]
const REPLACE_BACKOFF: std::time::Duration = std::time::Duration::from_millis(20);

/// The two errors Windows reports while another process holds a handle on the
/// target, or scans the fresh temp file, without share-delete. Both clear as
/// soon as that handle closes, so the same synced temp file is retried.
#[cfg(windows)]
fn is_transient_replace_error(err: &std::io::Error) -> bool {
	use windows_sys::Win32::Foundation::{ERROR_ACCESS_DENIED, ERROR_SHARING_VIOLATION};
	matches!(
		err.raw_os_error(),
		Some(code) if code == ERROR_ACCESS_DENIED as i32 || code == ERROR_SHARING_VIOLATION as i32
	)
}

/// Windows refuses to rename over a file another handle holds open without
/// share-delete, and says so with a transient error
/// ([`is_transient_replace_error`]); those are waited out with the same synced
/// temp file, every other error is returned on the spot.
#[cfg(windows)]
fn rename_over(mut tmp: tempfile::NamedTempFile, path: &Path) -> std::io::Result<()> {
	let mut wait = REPLACE_BACKOFF;
	for attempt in 1..REPLACE_ATTEMPTS {
		match tmp.persist(path) {
			Ok(_) => return Ok(()),
			Err(e) if is_transient_replace_error(&e.error) => {
				crate::log_debug!(
					"replace {}: {} on attempt {} of {}, retrying in {:?}",
					path.display(),
					e.error,
					attempt,
					REPLACE_ATTEMPTS,
					wait
				);
				tmp = e.file;
				std::thread::sleep(wait);
				wait *= 2;
			}
			Err(e) => return Err(e.error),
		}
	}
	tmp.persist(path).map(|_| ()).map_err(|e| e.error)
}

/// The map stored as JSON at `path`; a missing file is an empty map. A file that
/// does not parse is an error, never an empty map: a writer would save that
/// empty map back and erase every entry.
pub fn read_json_map<T: DeserializeOwned>(path: &Path) -> Result<HashMap<String, T>> {
	match std::fs::read_to_string(path) {
		Ok(json) => serde_json::from_str(&json).with_context(|| format!("failed to parse {}", path.display())),
		Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(HashMap::new()),
		Err(e) => Err(e).with_context(|| format!("failed to read {}", path.display())),
	}
}

/// Save `map` as pretty JSON at `path` through [`replace`].
pub fn write_json_map<T: Serialize>(path: &Path, map: &HashMap<String, T>) -> Result<()> {
	replace(path, serde_json::to_string_pretty(map)?.as_bytes())
}

#[cfg(test)]
#[path = "atomic_file_tests.rs"]
mod tests;

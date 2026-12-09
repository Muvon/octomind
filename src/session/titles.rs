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

// Session titles store: a JSON map of session name → metadata (title, role,
// model) kept next to the session files for O(1) lookup. Surfaces: the
// interactive picker, `/rename`, `/list`, `/info`, and the terminal title.
// Missing entries are never a blocker — a session without a metadata row
// behaves exactly as before this store existed.

use crate::utils::atomic_file;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Hard cap on a session title (same spirit as a web page title).
pub const MAX_TITLE_CHARS: usize = 160;

const TITLES_FILE: &str = "titles.json";
const TITLES_LOCK_FILE: &str = "titles.lock";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionMeta {
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub title: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub role: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub model: Option<String>,
}

fn titles_file() -> Result<PathBuf> {
	Ok(crate::directories::get_sessions_dir()?.join(TITLES_FILE))
}

/// Every session start rewrites the store, so many sessions starting at once
/// write it together: the change runs under the store's lock, or a writer would
/// save back a map that lacks what another one saved meanwhile.
///
/// A store that no longer parses (writes before this store became atomic could
/// leave a torn file) is moved aside and reported, and the change runs on an
/// empty map: the sidecar recovers and the unreadable bytes stay on disk. Any
/// other read failure is returned — an IO error must never be taken for an empty
/// store, or the write would erase it.
fn update_store(change: impl FnOnce(&mut HashMap<String, SessionMeta>)) -> Result<()> {
	let path = titles_file()?;
	let _lock = atomic_file::lock(&path.with_file_name(TITLES_LOCK_FILE))?;
	let mut map = match atomic_file::read_json_map::<SessionMeta>(&path) {
		Ok(map) => map,
		Err(e) if e.chain().any(|cause| cause.is::<serde_json::Error>()) => {
			let aside = quarantine(&path)?;
			crate::log_error!(
				"Session titles store {} does not parse ({:#}); moved it to {} and continuing with an empty store",
				path.display(),
				e,
				aside.display()
			);
			HashMap::new()
		}
		Err(e) => return Err(e),
	};
	change(&mut map);
	atomic_file::write_json_map(&path, &map)
}

/// Move a store that no longer parses aside, never overwriting an earlier
/// quarantine: the bytes stay on disk for inspection. Returns the new path.
fn quarantine(path: &Path) -> Result<PathBuf> {
	let mut aside = path.with_file_name(format!("{TITLES_FILE}.corrupt"));
	// The plain name is taken by an earlier quarantine: stamp, then keep
	// counting, so two quarantines in the same millisecond both survive.
	let mut stamp = chrono::Utc::now().timestamp_millis();
	while aside.exists() {
		aside = path.with_file_name(format!("{TITLES_FILE}.corrupt.{stamp}"));
		stamp += 1;
	}
	std::fs::rename(path, &aside).with_context(|| format!("failed to move {} aside", path.display()))?;
	Ok(aside)
}

/// Look up metadata for a session. Takes no lock: the store is only ever
/// replaced whole, so a reader sees one complete version of it. A store that
/// does not parse is reported at debug only — this runs for every session in
/// the picker and `/list`, and the first session start quarantines the file.
pub fn get_session_meta(session_name: &str) -> Option<SessionMeta> {
	match titles_file().and_then(|path| atomic_file::read_json_map::<SessionMeta>(&path)) {
		Ok(mut map) => map.remove(session_name),
		Err(e) => {
			crate::log_debug!("Session titles unreadable: {:#}", e);
			None
		}
	}
}

/// Set (or clear with None) the display title of a session, capped at
/// MAX_TITLE_CHARS. Also refreshes the stored role/model snapshot.
///
/// The store change waits for the store's lock and writes a synced file, so it
/// runs on a blocking task: no tokio worker is held for that wait.
pub async fn set_session_title(
	session_name: &str,
	title: Option<&str>,
	role: Option<&str>,
	model: Option<&str>,
) -> Result<Option<String>> {
	let applied = title
		.map(|t| t.trim().chars().take(MAX_TITLE_CHARS).collect::<String>())
		.filter(|t| !t.is_empty());
	let name = session_name.to_string();
	let role = role.map(str::to_string);
	let model = model.map(str::to_string);
	let stored_title = applied.clone();
	tokio::task::spawn_blocking(move || {
		update_store(|map| {
			let entry = map.entry(name).or_default();
			entry.title = stored_title;
			if let Some(r) = role {
				entry.role = Some(r);
			}
			if let Some(m) = model {
				entry.model = Some(m);
			}
		})
	})
	.await
	.context("session titles store task failed")??;
	Ok(applied)
}

/// Record the role/model a session ran with (called on session start/resume
/// so the picker can show and restore them even without an explicit title).
///
/// The store change waits for the store's lock and writes a synced file, so it
/// runs on a blocking task: no tokio worker is held for that wait.
pub async fn record_session_meta(session_name: &str, role: &str, model: &str) {
	let name = session_name.to_string();
	let role = role.to_string();
	let model = model.to_string();
	let recorded = tokio::task::spawn_blocking(move || {
		update_store(|map| {
			let entry = map.entry(name).or_default();
			entry.role = Some(role);
			entry.model = Some(model);
		})
	})
	.await
	.context("session titles store task failed")
	.and_then(|stored| stored);
	// Best-effort bookkeeping — never fail session startup over the sidecar.
	if let Err(e) = recorded {
		crate::log_debug!("Failed to update titles.json: {:#}", e);
	}
}

#[cfg(test)]
#[path = "titles_tests.rs"]
mod tests;

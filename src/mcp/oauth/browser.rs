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

//! Private, session-owned OAuth control plane. Nothing here enters model output or replay.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, LazyLock, Mutex};
use tokio::time::{Duration, Instant};
use url::{Host, Url};

pub(crate) const CAPABILITY: &str = "oauth_v1";
pub(crate) const TIMEOUT: Duration = Duration::from_secs(300);
const MAX_PENDING: usize = 32;
const RESULT_TTL: Duration = Duration::from_secs(60);

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Request {
	pub session_id: String,
	pub id: String,
	pub server: String,
	pub url: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub via: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Response {
	pub session_id: String,
	pub id: String,
	pub state: String,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub code: Option<String>,
	#[serde(default, skip_serializing_if = "Option::is_none")]
	pub error: Option<String>,
}

impl std::fmt::Debug for Response {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		f.debug_struct("OAuthResponse").finish_non_exhaustive()
	}
}

impl Response {
	pub(crate) fn valid(&self) -> bool {
		let valid = |s: &str, max| !s.is_empty() && s.len() <= max;
		valid(&self.session_id, 256)
			&& valid(&self.id, 128)
			&& valid(&self.state, 512)
			&& match (&self.code, &self.error) {
				(Some(code), None) => valid(code, 8192),
				(None, Some(error)) => valid(error, 256),
				_ => false,
			}
	}
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Status {
	Connected,
	Cancelled,
	Failed,
	Expired,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum Event {
	#[serde(rename = "oauth_request")]
	OAuthRequest(Request),
	#[serde(rename = "oauth_result")]
	OAuthResult {
		session_id: String,
		id: String,
		status: Status,
	},
}

type Sink = Box<dyn Fn(&Event) + Send + Sync>;
type Reply = Box<dyn FnOnce(Response) + Send>;

#[derive(Default)]
pub(crate) enum Owner {
	#[default]
	Detached,
	#[cfg(any(feature = "server", test))]
	Incapable,
	Capable(Sink),
}

impl Owner {
	fn accepts_requests(&self) -> bool {
		match self {
			Self::Detached | Self::Capable(_) => true,
			#[cfg(any(feature = "server", test))]
			Self::Incapable => false,
		}
	}
}

struct Pending {
	request: Request,
	state: String,
	expires: Instant,
	reply: Option<Reply>,
}

#[derive(Default)]
struct State {
	closed: bool,
	owner: Owner,
	pending: HashMap<String, Pending>,
	results: VecDeque<(Instant, String, Status)>,
}

pub(crate) struct Transport {
	session_id: String,
	pub redirect_uri: Url,
	state: Mutex<State>,
}

impl Transport {
	pub(crate) fn new(session_id: String, redirect_uri: Url) -> Arc<Self> {
		Arc::new(Self {
			session_id,
			redirect_uri,
			state: Mutex::default(),
		})
	}

	pub(crate) fn set_owner(&self, owner: Owner, resend: bool) {
		let mut state = self.state.lock().unwrap();
		if state.closed {
			return;
		}
		state.owner = owner;
		if resend {
			let now = Instant::now();
			state.results.retain(|(expires, _, _)| *expires > now);
			if let Owner::Capable(sink) = &state.owner {
				for (_, id, status) in &state.results {
					sink(&self.result(id.clone(), *status));
				}
				for pending in state.pending.values() {
					if pending.reply.is_some() && pending.expires > now {
						sink(&Event::OAuthRequest(pending.request.clone()));
					}
				}
			}
		}
	}

	pub(crate) fn begin(self: &Arc<Self>, mut request: Request, reply: Reply) -> Option<Lease> {
		let url = Url::parse(&request.url).ok()?;
		if !secure_url(&url) || request.id.is_empty() || request.id.len() > 128 {
			return None;
		}
		let mut query = url.query_pairs();
		let state_value = query.find(|(key, _)| key == "state")?.1.into_owned();
		if state_value.is_empty()
			|| query.any(|(key, _)| key == "state")
			|| !url
				.query_pairs()
				.any(|(key, val)| key == "redirect_uri" && val == self.redirect_uri.as_str())
		{
			return None;
		}
		request.session_id.clone_from(&self.session_id);
		let mut state = self.state.lock().unwrap();
		let id = request.id.clone();
		if state.closed
			|| !state.owner.accepts_requests()
			|| state.pending.len() >= MAX_PENDING
			|| state.pending.contains_key(&id)
		{
			return None;
		}
		state.results.retain(|(_, completed_id, _)| completed_id != &id);
		state.pending.insert(
			id.clone(),
			Pending {
				request: request.clone(),
				state: state_value,
				expires: Instant::now() + TIMEOUT,
				reply: Some(reply),
			},
		);
		if let Owner::Capable(sink) = &state.owner {
			sink(&Event::OAuthRequest(request));
		}
		Some(Lease {
			transport: self.clone(),
			id,
		})
	}

	pub(crate) fn resolve(&self, response: Response) -> bool {
		if response.session_id != self.session_id || !response.valid() {
			return false;
		}
		let reply = self
			.state
			.lock()
			.unwrap()
			.pending
			.get_mut(&response.id)
			.and_then(|pending| {
				(pending.state == response.state && pending.expires > Instant::now())
					.then(|| pending.reply.take())
					.flatten()
			});
		if let Some(reply) = reply {
			reply(response);
			true
		} else {
			false
		}
	}

	fn finish(&self, id: &str, status: Status) {
		let mut state = self.state.lock().unwrap();
		if state.pending.remove(id).is_some() {
			// A queued frame can be lost even when the old socket still looks live.
			// Keep only the terminal status, never the request URL or callback.
			let now = Instant::now();
			state.results.retain(|(expires, _, _)| *expires > now);
			if state.results.len() == MAX_PENDING {
				state.results.pop_front();
			}
			state.results.push_back((now + RESULT_TTL, id.to_string(), status));
			if let Owner::Capable(sink) = &state.owner {
				sink(&self.result(id.to_string(), status));
			}
		}
	}

	fn result(&self, id: String, status: Status) -> Event {
		Event::OAuthResult {
			session_id: self.session_id.clone(),
			id,
			status,
		}
	}

	pub(crate) fn close(&self) {
		let mut state = self.state.lock().unwrap();
		for (id, _) in std::mem::take(&mut state.pending) {
			if let Owner::Capable(sink) = &state.owner {
				sink(&Event::OAuthResult {
					session_id: self.session_id.clone(),
					id,
					status: Status::Cancelled,
				});
			}
		}
		state.closed = true;
		state.owner = Owner::Detached;
		state.results.clear();
	}
}

/// Owned by the origin or by the exact ACP peer that forwarded this request.
pub(crate) struct Lease {
	transport: Arc<Transport>,
	id: String,
}

impl Lease {
	pub(crate) fn finish(self, status: Status) {
		self.transport.finish(&self.id, status);
	}
}

impl Drop for Lease {
	fn drop(&mut self) {
		self.transport.finish(&self.id, Status::Cancelled);
	}
}

type Transports = Mutex<HashMap<String, Arc<Transport>>>;
static TRANSPORTS: LazyLock<Transports> = LazyLock::new(Default::default);

pub(crate) fn install(session_id: String, transport: Arc<Transport>) {
	TRANSPORTS.lock().unwrap().insert(session_id, transport);
}

pub(crate) fn for_session(session_id: &str) -> Option<Arc<Transport>> {
	TRANSPORTS.lock().unwrap().get(session_id).cloned()
}

pub(crate) fn current() -> Option<Arc<Transport>> {
	// A detached negotiated route still accepts requests for the next owner.
	for_session(&crate::session::context::current_session_id()?).filter(|transport| {
		let state = transport.state.lock().unwrap();
		!state.closed && state.owner.accepts_requests()
	})
}

pub(crate) fn clear_session(session_id: &str) {
	if let Some(transport) = TRANSPORTS.lock().unwrap().remove(session_id) {
		transport.close();
	}
}

fn secure_url(url: &Url) -> bool {
	url.host().is_some()
		&& url.username().is_empty()
		&& url.password().is_none()
		&& match url.scheme() {
			"https" => true,
			"http" => match url.host() {
				Some(Host::Domain(host)) => host == "localhost",
				Some(Host::Ipv4(ip)) => ip.is_loopback(),
				Some(Host::Ipv6(ip)) => ip.is_loopback(),
				None => false,
			},
			_ => false,
		}
}

pub(crate) fn redirect_uri(raw: &str) -> Option<Url> {
	let url = Url::parse(raw).ok()?;
	(secure_url(&url) && url.fragment().is_none() && url.query().is_none()).then_some(url)
}

#[cfg(test)]
#[path = "browser_tests.rs"]
mod tests;

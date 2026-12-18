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

//! The parent's ACP connection is the only client that may answer its child's OAuth requests.

use agent_client_protocol::v1::schema::ExtRequest;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::{Client, Error, UntypedMessage};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};
use url::Url;

use crate::mcp::oauth::browser;

pub(super) const REDIRECT_META: &str = "octomind.oauth_redirect_uri";
pub(super) const EVENT_METHOD: &str = "_octomind/oauth_event";
pub(super) const RESPONSE_METHOD: &str = "_octomind/oauth_response";

#[derive(Default)]
pub(super) struct Peer(Mutex<HashMap<String, Weak<browser::Transport>>>);

impl Peer {
	pub(super) fn install(&self, session_id: &str, uri: Url, conn: ConnectionTo<Client>) {
		let transport = browser::Transport::new(session_id.to_string(), uri);
		transport.set_owner(
			browser::Owner::Capable(Box::new(move |event| {
				if let Ok(notification) = UntypedMessage::new(EVENT_METHOD, event) {
					let _ = conn.send_notification(notification);
				}
			})),
			false,
		);
		let mut sessions = self.0.lock().unwrap();
		sessions.retain(|_, link| link.strong_count() != 0);
		sessions.insert(session_id.to_string(), Arc::downgrade(&transport));
		browser::install(session_id.to_string(), transport);
	}

	pub(super) fn resolve(&self, ext: &ExtRequest) -> agent_client_protocol::Result<serde_json::Value> {
		let response: browser::Response =
			serde_json::from_str(ext.params.get()).map_err(|_| Error::invalid_params())?;
		let transport = self.0.lock().unwrap().get(&response.session_id).and_then(Weak::upgrade);
		if transport.is_some_and(|transport| transport.resolve(response)) {
			Ok(serde_json::Value::Null)
		} else {
			Err(Error::invalid_params())
		}
	}

	pub(super) fn disconnect(&self) {
		let mut sessions = self.0.lock().unwrap();
		for link in sessions.drain().filter_map(|(_, link)| link.upgrade()) {
			link.close();
		}
	}
}

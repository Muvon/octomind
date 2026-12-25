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
fn oauth_reply_is_single_use_and_late_reply_is_refused() {
	let uri = redirect_uri("https://octomind.run/oauth/callback").unwrap();
	let link = Transport::new("session".into(), uri.clone());
	let (events, rx) = std::sync::mpsc::channel();
	link.set_owner(
		Owner::Capable(Box::new(move |event| {
			events.send(serde_json::to_value(event).unwrap()).unwrap()
		})),
		false,
	);
	let mut url = Url::parse("https://example.org/authorize").unwrap();
	url.query_pairs_mut()
		.append_pair("redirect_uri", uri.as_str())
		.append_pair("state", "state");
	let request = Request {
		session_id: "session".into(),
		id: "oauth-id".into(),
		server: "mcp".into(),
		url: url.into(),
		resource: None,
		via: None,
	};
	let reply = Response {
		session_id: "session".into(),
		id: request.id.clone(),
		state: "state".into(),
		code: None,
		error: Some("access_denied".into()),
	};
	let (send, received) = std::sync::mpsc::channel();
	let lease = link
		.begin(request.clone(), Box::new(move |reply| send.send(reply).unwrap()))
		.unwrap();
	assert_eq!(rx.try_recv().unwrap()["type"], "oauth_request");
	let mut invalid = reply.clone();
	invalid.code = Some("extra-code".into());
	assert!(!link.resolve(invalid));
	assert!(link.resolve(reply.clone()));
	assert!(!link.resolve(reply.clone()));
	assert_eq!(received.try_recv().unwrap().error.as_deref(), Some("access_denied"));
	drop(lease);
	assert_eq!(rx.try_recv().unwrap()["status"], "cancelled");

	let lease = link
		.begin(request, Box::new(|_| panic!("late reply must not reach origin")))
		.unwrap();
	link.state.lock().unwrap().pending.get_mut(&reply.id).unwrap().expires = Instant::now();
	assert!(!link.resolve(reply));
	lease.finish(Status::Expired);
	assert_eq!(rx.try_recv().unwrap()["type"], "oauth_request");
	assert_eq!(rx.try_recv().unwrap()["status"], "expired");
}

#[tokio::test]
async fn oauth_detached_route_delivers_new_requests_and_only_private_terminal_statuses() {
	let id = "oauth-rebind-test".to_string();
	let uri = redirect_uri("https://octomind.run/oauth/callback").unwrap();
	let link = Transport::new(id.clone(), uri.clone());
	install(id.clone(), link.clone());
	crate::session::context::with_session_id(id.clone(), async {
		link.set_owner(Owner::Incapable, false);
		assert!(current().is_none());
		link.set_owner(Owner::Detached, false);
		assert!(Arc::ptr_eq(&current().unwrap(), &link));

		let mut url = Url::parse("https://example.org/authorize").unwrap();
		url.query_pairs_mut()
			.append_pair("redirect_uri", uri.as_str())
			.append_pair("state", "state");
		let request = Request {
			session_id: "nested-origin".into(),
			id: "request-id".into(),
			server: "mcp".into(),
			url: url.into(),
			resource: Some("https://mcp.example.org/mcp".into()),
			via: Some("nested-tap".into()),
		};
		let (reply, callback) = std::sync::mpsc::channel();
		let lease = current()
			.unwrap()
			.begin(request.clone(), Box::new(move |v| reply.send(v).unwrap()))
			.unwrap();
		let (send, events) = std::sync::mpsc::channel();
		link.set_owner(
			Owner::Capable(Box::new(move |v| send.send(serde_json::to_value(v).unwrap()).unwrap())),
			true,
		);
		let delivered = events.try_recv().unwrap();
		assert_eq!(delivered["session_id"], id);
		assert_eq!(delivered["id"], request.id);
		assert_eq!(delivered["via"], "nested-tap");
		assert_eq!(delivered["resource"], "https://mcp.example.org/mcp");
		assert!(link.resolve(Response {
			session_id: id.clone(),
			id: request.id.clone(),
			state: "state".into(),
			code: Some("secret-code".into()),
			error: None,
		}));
		assert_eq!(callback.try_recv().unwrap().code.as_deref(), Some("secret-code"));
		link.set_owner(Owner::Detached, false);
		lease.finish(Status::Connected);
		link.set_owner(Owner::Incapable, true);
		let (send, events) = std::sync::mpsc::channel();
		link.set_owner(
			Owner::Capable(Box::new(move |v| send.send(serde_json::to_value(v).unwrap()).unwrap())),
			true,
		);
		assert_eq!(
			events.try_recv().unwrap(),
			serde_json::json!({
				"type": "oauth_result", "session_id": id, "id": request.id, "server": "mcp", "status": "connected",
			})
		);
		assert!(events.try_recv().is_err());

		link.state.lock().unwrap().results[0].expires = Instant::now();
		let (send, events) = std::sync::mpsc::channel();
		link.set_owner(
			Owner::Capable(Box::new(move |v| send.send(serde_json::to_value(v).unwrap()).unwrap())),
			true,
		);
		assert!(events.try_recv().is_err());
	})
	.await;
	clear_session(&id);
}

#[test]
fn oauth_callback_permits_https_or_local_http_only() {
	for allowed in [
		"https://octomind.run/oauth/callback",
		"http://localhost:3000/oauth/callback",
		"http://[::1]:3000/oauth/callback",
	] {
		assert!(redirect_uri(allowed).is_some(), "{allowed}");
	}
	for denied in [
		"http://octomind.run/oauth/callback",
		"https://user@octomind.run/oauth/callback",
		"https://octomind.run/oauth/callback?extra=true",
		"https://octomind.run/oauth/callback#fragment",
	] {
		assert!(redirect_uri(denied).is_none(), "{denied}");
	}
}

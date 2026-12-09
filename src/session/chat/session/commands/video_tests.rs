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

//! Handler-level tests for the `/video` session command: both model-capability
//! refusals, the two attach-failure arms, and a successful attach that leaves the
//! video pending for the next message.

use super::*;
use crate::session::video::VideoData;

/// A session whose model is an unknown proxy route: unknown models stay
/// permissive, so the attach path runs.
fn multimodal_session() -> ChatSession {
	let mut session = ChatSession::for_tests(Vec::new());
	session.model = "openrouter:vendor/unknown-multimodal-model".to_string();
	session.session.info.model = session.model.clone();
	session
}

/// Run one `/video` invocation and return its typed output.
async fn run(session: &mut ChatSession, params: &[&str]) -> CommandOutput {
	let result = handle_video(session, params)
		.await
		.unwrap_or_else(|e| panic!("video {params:?} errored: {e}"));
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected typed output");
	};
	*output
}

#[tokio::test]
async fn unresolvable_model_reports_the_video_check_error() {
	let mut session = ChatSession::for_tests(Vec::new());
	let model = session.model.clone();
	let output = run(&mut session, &["clip.mp4"]).await;
	let CommandOutput::Video {
		video_attached,
		path,
		error,
	} = output
	else {
		panic!("expected Video output");
	};
	assert!(!video_attached);
	assert_eq!(path, None);
	let error = error.expect("error text");
	assert!(
		error.starts_with(&format!("Unable to check video support for current model '{model}'")),
		"unexpected error: {error}"
	);
	assert!(!session.has_pending_video(), "a refused attach must not stage a video");
}

#[tokio::test]
async fn known_non_video_model_refuses_the_attach() {
	let mut session = ChatSession::for_tests(Vec::new());
	session.model = "deepseek:deepseek-v4-pro".to_string();
	let output = run(&mut session, &["clip.mp4"]).await;
	let CommandOutput::Video {
		video_attached,
		path,
		error,
	} = output
	else {
		panic!("expected Video output");
	};
	assert!(!video_attached);
	assert_eq!(path, None);
	let error = error.expect("error text");
	assert!(error.contains("deepseek:deepseek-v4-pro"), "unexpected error: {error}");
	assert!(error.contains("does not support video"), "unexpected error: {error}");
	assert!(!session.has_pending_video());
}

#[tokio::test]
async fn missing_file_reports_the_attach_failure_with_the_requested_path() {
	let dir = tempfile::tempdir().expect("tempdir");
	let missing = dir.path().join("absent.mp4");
	let requested = missing.to_str().expect("utf-8 path").to_string();

	let mut session = multimodal_session();
	let output = run(&mut session, &[&requested]).await;
	let CommandOutput::Video {
		video_attached,
		path,
		error,
	} = output
	else {
		panic!("expected Video output");
	};
	assert!(!video_attached);
	assert_eq!(path.as_deref(), Some(requested.as_str()));
	let error = error.expect("error text");
	assert!(
		error.starts_with("Failed to attach video: Video file not found:"),
		"unexpected error: {error}"
	);
	assert!(
		error.contains(&requested),
		"error must name the requested path: {error}"
	);
	assert!(!session.has_pending_video());
}

#[tokio::test]
async fn unsupported_extension_is_rejected_before_reading_the_file() {
	let dir = tempfile::tempdir().expect("tempdir");
	let txt = dir.path().join("notes.txt");
	std::fs::write(&txt, b"not a video").expect("write txt");

	let mut session = multimodal_session();
	let output = run(&mut session, &[txt.to_str().expect("utf-8 path")]).await;
	let CommandOutput::Video {
		video_attached,
		path,
		error,
	} = output
	else {
		panic!("expected Video output");
	};
	assert!(!video_attached);
	assert_eq!(path.as_deref(), Some(txt.to_str().expect("utf-8 path")));
	let error = error.expect("error text");
	assert!(
		error.starts_with("Failed to attach video: Unsupported video format. Supported:"),
		"unexpected error: {error}"
	);
	assert!(error.contains("mp4"), "the supported list must be shown: {error}");
	assert!(!session.has_pending_video());
}

#[tokio::test]
async fn mp4_file_attaches_and_stays_pending_for_the_next_message() {
	let dir = tempfile::tempdir().expect("tempdir");
	let mp4 = dir.path().join("clip.mp4");
	// The bytes are never decoded: only the extension, size and base64 payload
	// matter, and ffprobe/ffmpeg stay optional.
	std::fs::write(&mp4, b"\x00\x00\x00\x18ftypmp42fake-bytes").expect("write mp4");
	let full = mp4.to_str().expect("utf-8 path").to_string();

	let mut session = multimodal_session();
	let output = run(&mut session, &[&full]).await;
	let CommandOutput::Video {
		video_attached,
		path,
		error,
	} = output
	else {
		panic!("expected Video output");
	};
	assert!(video_attached);
	assert_eq!(path.as_deref(), Some(full.as_str()));
	assert_eq!(error, None);

	let attachment = session.take_pending_video().expect("pending video");
	assert_eq!(attachment.media_type, "video/mp4");
	assert!(
		matches!(&attachment.data, VideoData::Base64(data) if !data.is_empty()),
		"the video must be attached inlined"
	);
	assert!(!session.has_pending_video(), "taking the video clears the pending slot");
}

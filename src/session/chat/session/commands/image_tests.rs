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

//! Handler-level tests for the `/image` session command: both model-capability
//! refusals, the attach-failure arm, and a successful attach that leaves the image
//! pending for the next message.

use super::*;
use crate::session::image::ImageData;

/// A session whose model is an unknown proxy route: unknown models stay
/// permissive, so the attach path runs.
fn multimodal_session() -> ChatSession {
	let mut session = ChatSession::for_tests(Vec::new());
	session.model = "openrouter:vendor/unknown-multimodal-model".to_string();
	session.session.info.model = session.model.clone();
	session
}

fn write_tiny_png(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
	let path = dir.join(name);
	let img = image::RgbImage::from_pixel(4, 4, image::Rgb([0u8, 128, 255]));
	img.save(&path).expect("save test image");
	path
}

/// Run one `/image` invocation and return its typed output.
async fn run(session: &mut ChatSession, params: &[&str]) -> CommandOutput {
	let result = handle_image(session, params)
		.await
		.unwrap_or_else(|e| panic!("image {params:?} errored: {e}"));
	let CommandResult::HandledWithOutput(output) = result else {
		panic!("expected typed output");
	};
	*output
}

#[tokio::test]
async fn unresolvable_model_reports_the_vision_check_error() {
	let mut session = ChatSession::for_tests(Vec::new());
	let model = session.model.clone();
	// The default test model carries no provider prefix, so the capability
	// lookup cannot answer at all — a different failure than a refusal.
	let output = run(&mut session, &["shot.png"]).await;
	let CommandOutput::Image {
		image_attached,
		path,
		error,
	} = output
	else {
		panic!("expected Image output");
	};
	assert!(!image_attached);
	assert_eq!(path, None);
	let error = error.expect("error text");
	assert!(
		error.starts_with(&format!("Unable to check vision support for current model '{model}'")),
		"unexpected error: {error}"
	);
	assert!(!session.has_pending_image(), "a refused attach must not stage an image");
}

#[tokio::test]
async fn known_text_only_model_refuses_the_attach() {
	let mut session = ChatSession::for_tests(Vec::new());
	session.model = "deepseek:deepseek-v4-pro".to_string();
	let output = run(&mut session, &["shot.png"]).await;
	let CommandOutput::Image {
		image_attached,
		path,
		error,
	} = output
	else {
		panic!("expected Image output");
	};
	assert!(!image_attached);
	assert_eq!(path, None);
	let error = error.expect("error text");
	assert!(error.contains("deepseek:deepseek-v4-pro"), "unexpected error: {error}");
	assert!(error.contains("does not support vision"), "unexpected error: {error}");
	assert!(!session.has_pending_image());
}

#[tokio::test]
async fn missing_file_reports_the_attach_failure_with_the_requested_path() {
	let dir = tempfile::tempdir().expect("tempdir");
	let missing = dir.path().join("absent.png");
	let requested = missing.to_str().expect("utf-8 path").to_string();

	let mut session = multimodal_session();
	let output = run(&mut session, &[&requested]).await;
	let CommandOutput::Image {
		image_attached,
		path,
		error,
	} = output
	else {
		panic!("expected Image output");
	};
	assert!(!image_attached);
	assert_eq!(path.as_deref(), Some(requested.as_str()));
	let error = error.expect("error text");
	assert!(
		error.starts_with("Failed to attach image: Image file not found:"),
		"unexpected error: {error}"
	);
	assert!(
		error.contains(&requested),
		"error must name the requested path: {error}"
	);
	assert!(!session.has_pending_image());
}

#[tokio::test]
async fn png_file_attaches_and_stays_pending_for_the_next_message() {
	let dir = tempfile::tempdir().expect("tempdir");
	let png = write_tiny_png(dir.path(), "tiny image.png");
	let full = png.to_str().expect("utf-8 path").to_string();
	// The handler joins its params with a space, so a path containing one
	// arrives as two params and must still resolve to the same file.
	let (head, tail) = full.rsplit_once(' ').expect("path with a space");

	let mut session = multimodal_session();
	let output = run(&mut session, &[head, tail]).await;
	let CommandOutput::Image {
		image_attached,
		path,
		error,
	} = output
	else {
		panic!("expected Image output");
	};
	assert!(image_attached);
	assert_eq!(path.as_deref(), Some(full.as_str()));
	assert_eq!(error, None);

	let attachment = session.take_pending_image().expect("pending image");
	assert_eq!(attachment.media_type, "image/png");
	assert!(
		matches!(&attachment.data, ImageData::Base64(data) if !data.is_empty()),
		"the image must be attached inlined"
	);
	assert!(!session.has_pending_image(), "taking the image clears the pending slot");
}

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

//! Attachment-loading tests against real image files generated on the fly:
//! format detection, base64 payload production, and the rejection arms
//! (missing file, unsupported format).

use super::*;
use image::metadata::Orientation;
use image::ImageDecoder as _;

fn write_test_image(dir: &std::path::Path, name: &str) -> std::path::PathBuf {
	let path = dir.join(name);
	let img = image::RgbImage::from_fn(4, 4, |x, y| image::Rgb([(x * 60) as u8, (y * 60) as u8, 128]));
	img.save(&path).expect("save test image");
	path
}

#[test]
fn test_load_from_path_png_and_jpeg() {
	let tmp = tempfile::tempdir().expect("tempdir");

	let png = write_test_image(tmp.path(), "tiny.png");
	let attachment = ImageProcessor::load_from_path(&png).expect("load png");
	assert_eq!(attachment.media_type, "image/png");
	assert_eq!(attachment.dimensions, Some((4, 4)));
	match &attachment.data {
		ImageData::Base64(b64) => assert!(!b64.is_empty()),
		ImageData::Url(u) => panic!("file load must produce base64, got url {u}"),
	}

	let jpg = write_test_image(tmp.path(), "tiny.jpg");
	let attachment = ImageProcessor::load_from_path(&jpg).expect("load jpeg");
	assert_eq!(attachment.media_type, "image/jpeg");
}

fn quadrant_image(width: u32, height: u32) -> image::RgbImage {
	let (mid_x, mid_y) = (width / 2, height / 2);
	image::RgbImage::from_fn(width, height, |x, y| {
		let rgb = match (x < mid_x, y < mid_y) {
			(true, true) => [255, 0, 0],
			(false, true) => [0, 255, 0],
			(true, false) => [0, 0, 255],
			(false, false) => [255, 255, 0],
		};
		image::Rgb(rgb)
	})
}

fn encode_jpeg(img: &image::RgbImage) -> Vec<u8> {
	let mut buf = std::io::Cursor::new(Vec::new());
	DynamicImage::ImageRgb8(img.clone())
		.write_to(&mut buf, ImageFormat::Jpeg)
		.expect("encode jpeg");
	buf.into_inner()
}

fn with_exif_orientation(jpeg: &[u8], orientation: u16) -> Vec<u8> {
	assert_eq!(&jpeg[..2], &[0xFF, 0xD8], "jpeg must start with SOI");

	let mut tiff = Vec::new();
	tiff.extend_from_slice(b"II\x2a\x00");
	tiff.extend_from_slice(&8u32.to_le_bytes());
	tiff.extend_from_slice(&1u16.to_le_bytes());
	tiff.extend_from_slice(&0x0112u16.to_le_bytes());
	tiff.extend_from_slice(&3u16.to_le_bytes());
	tiff.extend_from_slice(&1u32.to_le_bytes());
	tiff.extend_from_slice(&orientation.to_le_bytes());
	tiff.extend_from_slice(&[0, 0]);
	tiff.extend_from_slice(&0u32.to_le_bytes());

	let mut app1 = Vec::from(*b"Exif\0\0");
	app1.extend_from_slice(&tiff);

	let mut out = Vec::from(&jpeg[..2]);
	out.extend_from_slice(&[0xFF, 0xE1]);
	out.extend_from_slice(&((app1.len() + 2) as u16).to_be_bytes());
	out.extend_from_slice(&app1);
	out.extend_from_slice(&jpeg[2..]);
	out
}

fn oriented_jpeg(width: u32, height: u32, exif_orientation: u16) -> Vec<u8> {
	let bytes =
		with_exif_orientation(&encode_jpeg(&quadrant_image(width, height)), exif_orientation);
	let orientation = ImageReader::new(std::io::Cursor::new(&bytes))
		.with_guessed_format()
		.expect("guess format")
		.into_decoder()
		.expect("decoder")
		.orientation()
		.expect("read orientation");
	assert_eq!(
		orientation,
		Orientation::from_exif(exif_orientation as u8).expect("valid exif orientation")
	);
	bytes
}

fn base64_payload(attachment: &ImageAttachment) -> Vec<u8> {
	let ImageData::Base64(b64) = &attachment.data else {
		panic!("expected base64 image data");
	};
	base64::engine::general_purpose::STANDARD
		.decode(b64)
		.expect("valid base64")
}

fn decode_attachment(attachment: &ImageAttachment) -> DynamicImage {
	image::load_from_memory(&base64_payload(attachment)).expect("decode payload")
}

fn payload_orientation(payload: &[u8]) -> Orientation {
	ImageReader::new(std::io::Cursor::new(payload))
		.with_guessed_format()
		.expect("guess format")
		.into_decoder()
		.expect("decoder")
		.orientation()
		.expect("read orientation")
}

fn mean_patch(image: &DynamicImage, x0: u32, y0: u32, size: u32) -> [f32; 3] {
	let rgb = image.to_rgb8();
	let mut sum = [0u32; 3];
	for y in y0..y0 + size {
		for x in x0..x0 + size {
			let p = rgb.get_pixel(x, y);
			for c in 0..3 {
				sum[c] += p[c] as u32;
			}
		}
	}
	let n = (size * size) as f32;
	[sum[0] as f32 / n, sum[1] as f32 / n, sum[2] as f32 / n]
}

fn assert_rotated_quadrants(image: &DynamicImage, source_width: u32, source_height: u32) {
	assert_eq!((image.width(), image.height()), (source_height, source_width));
	let (half_w, half_h) = (image.width() / 2, image.height() / 2);
	let patch = 4;
	let offset = patch / 2;
	let samples = [
		(half_w / 2 - offset, half_h / 2 - offset, [0.0, 0.0, 255.0]),
		(half_w + half_w / 2 - offset, half_h / 2 - offset, [255.0, 0.0, 0.0]),
		(half_w / 2 - offset, half_h + half_h / 2 - offset, [255.0, 255.0, 0.0]),
		(
			half_w + half_w / 2 - offset,
			half_h + half_h / 2 - offset,
			[0.0, 255.0, 0.0],
		),
	];
	for (x0, y0, want) in samples {
		let got = mean_patch(image, x0, y0, patch);
		for c in 0..3 {
			assert!(
				(got[c] - want[c]).abs() <= 60.0,
				"patch at ({x0},{y0}) channel {c}: got {got:?}, want {want:?}"
			);
		}
	}
}

#[test]
fn test_load_from_path_applies_exif_orientation() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let path = tmp.path().join("photo.jpg");
	std::fs::write(&path, oriented_jpeg(32, 16, 6)).expect("write oriented jpeg");

	let attachment = ImageProcessor::load_from_path(&path).expect("load oriented jpeg");
	assert_eq!(attachment.media_type, "image/jpeg");
	assert_eq!(attachment.dimensions, Some((16, 32)));
	let img = decode_attachment(&attachment);
	assert_rotated_quadrants(&img, 32, 16);

	let payload = base64_payload(&attachment);
	assert_eq!(payload_orientation(&payload), Orientation::NoTransforms);
}

#[test]
fn test_load_without_exif_keeps_dimensions() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let source = quadrant_image(32, 16);

	let jpg = tmp.path().join("plain.jpg");
	source.save(&jpg).expect("save jpeg");
	let attachment = ImageProcessor::load_from_path(&jpg).expect("load plain jpeg");
	assert_eq!(attachment.media_type, "image/jpeg");
	assert_eq!(attachment.dimensions, Some((32, 16)));
	let img = decode_attachment(&attachment);
	assert_eq!((img.width(), img.height()), (32, 16));
	assert_eq!(payload_orientation(&base64_payload(&attachment)), Orientation::NoTransforms);

	let png = tmp.path().join("plain.png");
	source.save(&png).expect("save png");
	let attachment = ImageProcessor::load_from_path(&png).expect("load plain png");
	assert_eq!(attachment.media_type, "image/png");
	assert_eq!(attachment.dimensions, Some((32, 16)));
	let img = decode_attachment(&attachment);
	assert_eq!((img.width(), img.height()), (32, 16));
	assert_eq!(payload_orientation(&base64_payload(&attachment)), Orientation::NoTransforms);
}

#[test]
fn test_oversized_decoded_dimensions_rejected_before_allocation() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let mut bytes = encode_jpeg(&quadrant_image(32, 16));
	let sof = bytes
		.windows(2)
		.position(|w| w == &[0xFF, 0xC0])
		.expect("jpeg has SOF0");
	bytes[sof + 5..sof + 7].copy_from_slice(&u16::MAX.to_be_bytes());
	bytes[sof + 7..sof + 9].copy_from_slice(&u16::MAX.to_be_bytes());

	let path = tmp.path().join("huge-header.jpg");
	std::fs::write(&path, bytes).expect("write");

	let err = ImageProcessor::load_from_path(&path).expect_err("must reject over-limit decode");
	let image_err = err.downcast_ref::<image::ImageError>().expect("image error");
	assert!(
		matches!(image_err, image::ImageError::Limits(_)),
		"unexpected error: {image_err}"
	);
}

#[test]
fn test_load_from_extensionless_media_id() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let png = write_test_image(tmp.path(), "source.png");
	let media_id = tmp.path().join("AbCdEf0123456789GhIjKlMn");
	std::fs::rename(png, &media_id).expect("rename to opaque media id");

	let attachment = ImageProcessor::load_from_path(&media_id).expect("load opaque media id");
	assert_eq!(attachment.media_type, "image/png");
	assert_eq!(attachment.dimensions, Some((4, 4)));
}

#[test]
fn test_load_rejections() {
	let tmp = tempfile::tempdir().expect("tempdir");

	// Missing file
	assert!(ImageProcessor::load_from_path(&tmp.path().join("absent.png")).is_err());

	// Present but not an image
	let not_image = tmp.path().join("notes.png");
	std::fs::write(&not_image, "this is text, not pixels").expect("write");
	assert!(ImageProcessor::load_from_path(&not_image).is_err());
}

#[test]
fn test_support_predicates() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let png = write_test_image(tmp.path(), "ok.png");
	assert!(ImageProcessor::is_supported_image(&png));
	assert!(!ImageProcessor::is_supported_image(std::path::Path::new(
		"/tmp/whatever.txt"
	)));

	assert!(ImageProcessor::is_supported_image_by_name("shot.PNG"));
	assert!(ImageProcessor::is_supported_image_by_name("photo.webp"));
	assert!(!ImageProcessor::is_supported_image_by_name("legacy.bmp"));
	assert!(!ImageProcessor::is_supported_image_by_name("notes.md"));

	assert!(!ImageProcessor::supported_extensions().contains(&"bmp"));

	assert!(ImageProcessor::is_url("https://example.com/x.png"));
	assert!(ImageProcessor::is_url("http://example.com/x.png"));
	assert!(!ImageProcessor::is_url("./local/x.png"));
}

#[tokio::test]
async fn test_known_non_vision_model_refuses_image_attach_with_model_name() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let png = write_test_image(tmp.path(), "known-text-only.png");
	let mut session = crate::session::chat::session::ChatSession::for_tests(Vec::new());
	session.model = "deepseek:deepseek-v4-pro".to_string();

	let error = session
		.attach_image_from_path(png.to_str().expect("utf-8 path"))
		.await
		.expect_err("known text-only model must refuse image");
	assert!(error.to_string().contains("deepseek:deepseek-v4-pro"));
	assert!(error.to_string().contains("does not support vision"));
	assert!(!session.has_pending_image());
}

#[tokio::test]
async fn test_unknown_proxy_model_still_attaches_image() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let png = write_test_image(tmp.path(), "unknown-model.png");
	let mut session = crate::session::chat::session::ChatSession::for_tests(Vec::new());
	session.model = "openrouter:vendor/totally-unknown-model-xyz".to_string();

	session
		.attach_image_from_path(png.to_str().expect("utf-8 path"))
		.await
		.expect("unknown proxy model must remain permissive");
	assert!(session.has_pending_image());
}

#[test]
fn test_known_non_video_model_refuses_video_attach_with_model_name() {
	let mut session = crate::session::chat::session::ChatSession::for_tests(Vec::new());
	session.model = "deepseek:deepseek-v4-pro".to_string();

	let error = session
		.ensure_model_supports_video()
		.expect_err("known non-video model must refuse video");
	assert!(error.to_string().contains("deepseek:deepseek-v4-pro"));
	assert!(error.to_string().contains("does not support video"));
}

#[test]
fn test_unknown_proxy_model_remains_permissive_for_video() {
	let mut session = crate::session::chat::session::ChatSession::for_tests(Vec::new());
	session.model = "openrouter:vendor/totally-unknown-model-xyz".to_string();

	session
		.ensure_model_supports_video()
		.expect("unknown proxy model must remain permissive for video");
}

// --- URL loading against a local HTTP server ---

async fn serve_image(status: &'static str, content_type: &'static str, path: &'static str, body: Vec<u8>) -> String {
	let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.expect("bind");
	let addr = listener.local_addr().expect("addr");
	tokio::spawn(async move {
		use tokio::io::{AsyncReadExt, AsyncWriteExt};
		let (mut socket, _) = listener.accept().await.expect("accept");
		let mut buf = [0u8; 2048];
		let _ = socket.read(&mut buf).await;
		let header = format!(
			"HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
			body.len()
		);
		socket.write_all(header.as_bytes()).await.expect("write head");
		socket.write_all(&body).await.expect("write body");
	});
	format!("http://{addr}{path}")
}

fn png_bytes() -> Vec<u8> {
	let tmp = tempfile::tempdir().expect("tempdir");
	let path = write_test_image(tmp.path(), "payload.png");
	std::fs::read(path).expect("read png")
}

#[tokio::test]
async fn test_load_from_url_success() {
	let url = serve_image("200 OK", "image/png", "/pic.png", png_bytes()).await;
	let attachment = ImageProcessor::load_from_url(&url).await.expect("load from url");
	assert_eq!(attachment.media_type, "image/png");
	assert!(matches!(attachment.source_type, SourceType::Url));
	assert_eq!(attachment.dimensions, Some((4, 4)));
	assert!(matches!(attachment.data, ImageData::Base64(_)));
}

#[tokio::test]
async fn test_load_from_url_applies_exif_orientation() {
	let fixture = oriented_jpeg(32, 16, 6);
	assert_eq!(&fixture[..2], &[0xFF, 0xD8]);
	assert!(fixture.windows(6).any(|w| w == b"Exif\0\0"));

	let url = serve_image("200 OK", "image/jpeg", "/photo.jpg", fixture).await;
	let attachment = ImageProcessor::load_from_url(&url).await.expect("load from url");
	assert_eq!(attachment.media_type, "image/jpeg");
	assert!(matches!(attachment.source_type, SourceType::Url));
	assert_eq!(attachment.dimensions, Some((16, 32)));

	let payload = base64_payload(&attachment);
	assert_eq!(
		image::guess_format(&payload).expect("sniff payload format"),
		ImageFormat::Jpeg
	);
	let img = image::load_from_memory(&payload).expect("decode payload");
	assert_rotated_quadrants(&img, 32, 16);
	assert_eq!(payload_orientation(&payload), Orientation::NoTransforms);
}

#[tokio::test]
async fn test_load_from_url_rejections() {
	// Invalid URL
	let err = ImageProcessor::load_from_url("not a url")
		.await
		.expect_err("invalid url");
	assert!(err.to_string().contains("Invalid URL"));

	// Filename does not look like an image
	let url = serve_image("200 OK", "image/png", "/file.txt", png_bytes()).await;
	let err = ImageProcessor::load_from_url(&url).await.expect_err("non-image name");
	assert!(err.to_string().contains("does not appear to point"));

	// HTTP error status
	let url = serve_image("404 Not Found", "image/png", "/pic.png", Vec::new()).await;
	let err = ImageProcessor::load_from_url(&url).await.expect_err("http error");
	assert!(err.to_string().contains("HTTP 404"));

	// Non-image content type
	let url = serve_image("200 OK", "text/plain", "/pic.png", b"hello".to_vec()).await;
	let err = ImageProcessor::load_from_url(&url)
		.await
		.expect_err("wrong content type");
	assert!(err.to_string().contains("does not return an image"));

	// Oversized download (checked before decoding)
	let url = serve_image("200 OK", "image/png", "/pic.png", vec![0u8; 6 * 1024 * 1024]).await;
	let err = ImageProcessor::load_from_url(&url).await.expect_err("too large");
	assert!(err.to_string().contains("too large"));
}

#[test]
fn test_oversized_file_rejected_before_decode() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let big = tmp.path().join("big.png");
	std::fs::write(&big, vec![0u8; 5 * 1024 * 1024 + 1]).expect("write big");
	let err = ImageProcessor::load_from_path(&big).expect_err("must reject >5MB");
	assert!(err.to_string().contains("too large"));
}

#[test]
fn test_resize_if_needed_shrinks_oversized_dimensions() {
	let img = DynamicImage::ImageRgb8(image::RgbImage::from_fn(2000, 100, |_, _| image::Rgb([1, 2, 3])));
	let resized = ImageProcessor::resize_if_needed(img);
	assert!(resized.width() <= ImageProcessor::MAX_WIDTH);
	assert!(resized.height() <= ImageProcessor::MAX_HEIGHT);
	assert_eq!(resized.height(), 78);
}

#[test]
fn test_shrink_tool_image_caps_the_longest_side_and_keeps_the_format() {
	let encoded = |width, height, format| {
		let mut bytes = std::io::Cursor::new(Vec::new());
		DynamicImage::ImageRgb8(image::RgbImage::new(width, height))
			.write_to(&mut bytes, format)
			.expect("encode image");
		bytes.into_inner()
	};
	const CAP: u32 = ImageProcessor::MAX_TOOL_IMAGE_SIDE;

	assert_eq!(
		ImageProcessor::shrink_tool_image(&encoded(40, CAP, ImageFormat::Png)),
		None
	);
	assert_eq!(ImageProcessor::shrink_tool_image(b"not an image"), None);
	assert_eq!(ImageProcessor::shrink_tool_image(&[]), None);

	for (width, height, format, expected) in [
		(40, CAP + 1, ImageFormat::Png, (40, CAP)),
		(400, 12_000, ImageFormat::Jpeg, (100, CAP)),
		(12_000, 400, ImageFormat::WebP, (CAP, 100)),
	] {
		let shrunk = ImageProcessor::shrink_tool_image(&encoded(width, height, format)).expect("over the cap");
		assert_eq!(dimensions_from_bytes(&shrunk), Some(expected));
		assert_eq!(image::guess_format(&shrunk).unwrap(), format);
	}
}

#[test]
fn test_format_to_media_type_rejects_unsupported() {
	assert!(ImageProcessor::format_to_media_type(ImageFormat::Bmp).is_err());
	assert!(ImageProcessor::media_type_to_format("image/bmp").is_err());
	assert!(ImageProcessor::media_type_to_format("image/gif").is_ok());
}

#[cfg(feature = "tui")]
#[test]
fn test_convert_clipboard_image_encodes_png() {
	// 2x2 RGBA clipboard buffer
	let rgba: Vec<u8> = vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255];
	let img_data = arboard::ImageData {
		width: 2,
		height: 2,
		bytes: std::borrow::Cow::from(rgba),
	};
	let attachment = ImageProcessor::convert_clipboard_image(img_data).expect("convert");
	assert_eq!(attachment.media_type, "image/png");
	assert!(matches!(attachment.source_type, SourceType::Clipboard));
	assert_eq!(attachment.dimensions, Some((2, 2)));
	assert!(matches!(attachment.data, ImageData::Base64(_)));
}

#[test]
fn test_load_from_clipboard_without_image_is_not_an_error() {
	// Headless environments cannot open the clipboard (Err); graphical ones
	// with an empty clipboard yield Ok(None). Both are acceptable.
	let result = ImageProcessor::load_from_clipboard();
	assert!(result.is_err() || result.as_ref().unwrap().is_none());
}

#[test]
fn test_show_preview_prints_metadata_without_failing() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let png = write_test_image(tmp.path(), "preview.png");
	let attachment = ImageProcessor::load_from_path(&png).expect("load");
	ImageProcessor::show_preview(&attachment).expect("preview must not fail");
}

#[test]
#[serial_test::serial]
fn test_render_inline_escape_selects_protocol_by_terminal() {
	let tmp = tempfile::tempdir().expect("tempdir");
	let png = write_test_image(tmp.path(), "inline.png");
	let attachment = ImageProcessor::load_from_path(&png).expect("load");

	// No inline-graphics terminal → None
	std::env::remove_var("KITTY_WINDOW_ID");
	std::env::remove_var("TERM");
	std::env::remove_var("TERM_PROGRAM");
	assert!(ImageProcessor::render_inline_escape(&attachment).is_none());

	// Kitty graphics via TERM_PROGRAM=ghostty
	std::env::set_var("TERM_PROGRAM", "ghostty");
	let (escape, rows) = ImageProcessor::render_inline_escape(&attachment).expect("kitty");
	assert!(escape.starts_with("\x1b_Ga=T,f=100,q=2,c=40,r="));
	assert!(escape.contains("m=0;"));
	assert!((1..=30).contains(&rows));

	// iTerm2 OSC 1337 via TERM_PROGRAM=vscode
	std::env::set_var("TERM_PROGRAM", "vscode");
	let (escape, rows) = ImageProcessor::render_inline_escape(&attachment).expect("iterm2");
	assert!(escape.starts_with("\x1b]1337;File=inline=1;width=40;height="));
	assert!(escape.ends_with("\x07"));
	assert!((1..=30).contains(&rows));

	// Kitty via TERM containing "kitty"
	std::env::remove_var("TERM_PROGRAM");
	std::env::set_var("TERM", "xterm-kitty");
	let (escape, _) = ImageProcessor::render_inline_escape(&attachment).expect("kitty via TERM");
	assert!(escape.starts_with("\x1b_G"));

	std::env::remove_var("TERM");
}

#[test]
fn test_build_kitty_escape_splits_long_payloads_into_chunks() {
	let escape = ImageProcessor::build_kitty_escape(&"A".repeat(5000), 40, 10);
	// 5000 bytes → two escapes: the first carries metadata + m=1, the last m=0
	assert_eq!(escape.matches("\x1b_G").count(), 2);
	assert!(escape.contains("m=1;"));
	assert!(escape.contains("m=0;"));
}

#[test]
fn test_shrink_for_preview_resizes_large_images_only() {
	let small_b64 = {
		let img = DynamicImage::ImageRgb8(image::RgbImage::from_fn(100, 50, |_, _| image::Rgb([9, 9, 9])));
		let mut buf = Vec::new();
		img.write_to(&mut std::io::Cursor::new(&mut buf), ImageFormat::Png)
			.expect("encode");
		base64::engine::general_purpose::STANDARD.encode(&buf)
	};
	let shrunk = ImageProcessor::shrink_for_preview(&small_b64).expect("shrink small");
	assert!(!shrunk.is_empty());

	let big_b64 = {
		let img = DynamicImage::ImageRgb8(image::RgbImage::from_fn(400, 400, |_, _| image::Rgb([7, 7, 7])));
		let mut buf = Vec::new();
		img.write_to(&mut std::io::Cursor::new(&mut buf), ImageFormat::Png)
			.expect("encode");
		base64::engine::general_purpose::STANDARD.encode(&buf)
	};
	let shrunk = ImageProcessor::shrink_for_preview(&big_b64).expect("shrink big");
	let bytes = base64::engine::general_purpose::STANDARD
		.decode(shrunk)
		.expect("valid b64");
	let img = image::load_from_memory(&bytes).expect("valid image");
	assert!(img.width() <= 320 && img.height() <= 320);
}

#[test]
fn test_dimensions_from_bytes_reads_the_header() {
	// A real 4x4 PNG: the helper reports the encoded size, not a decode.
	let img = image::RgbImage::from_fn(4, 4, |_, _| image::Rgb([0, 0, 0]));
	let mut png = std::io::Cursor::new(Vec::new());
	DynamicImage::ImageRgb8(img)
		.write_to(&mut png, ImageFormat::Png)
		.expect("encode png");
	assert_eq!(dimensions_from_bytes(png.get_ref()), Some((4, 4)));

	// Bytes whose format cannot be sniffed keep the caller on the cap path.
	assert_eq!(dimensions_from_bytes(b"not an image"), None);
	assert_eq!(dimensions_from_bytes(&[]), None);
}

#[test]
fn test_support_predicates_edge_cases() {
	// Non-UTF-8 extension, missing extension, extensionless names
	assert!(!ImageProcessor::is_supported_image(std::path::Path::new(
		"/tmp/pic.\u{FF}"
	)));
	assert!(!ImageProcessor::is_supported_image(std::path::Path::new("/tmp/README")));
	assert!(!ImageProcessor::is_supported_image_by_name("noext"));
	assert!(ImageProcessor::guess_media_type_from_url("no-dot").is_none());
	assert_eq!(
		ImageProcessor::guess_media_type_from_url("https://x/a.PNG"),
		Some("image/png".to_string())
	);
}

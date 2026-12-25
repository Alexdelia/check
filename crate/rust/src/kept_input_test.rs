use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::PathBuf;
use std::time::{Duration, UNIX_EPOCH};

use tree::{ObjectFormat, ObjectId};

use crate::kept_input::KeptInput;

#[test]
fn every_path_survives_the_file() {
	let id = ObjectId::of_blob(ObjectFormat::Sha256, b"x");
	let kept = KeptInput {
		environment: "path".to_owned(),
		input_map: [b"plain".as_slice(), "\u{e9}".as_bytes(), b"\xff\x00\""]
			.map(|name| (PathBuf::from(OsString::from_vec(name.to_vec())), id))
			.into(),
		setting: "flag".to_owned(),
		started: UNIX_EPOCH + Duration::new(7, 9),
	};
	assert_eq!(KeptInput::from_json(&kept.to_json().unwrap()), Some(kept));
}

#[test]
fn text_that_is_not_ours_is_nothing() {
	let written = |path: &str, id: &str| {
		format!(
			r#"{{"input_map":{{"{path}":"{id}"}},"started":{{"secs_since_epoch":1,"nanos_since_epoch":0}}}}"#
		)
	};
	let id = "0".repeat(40);
	assert!(KeptInput::from_json(written("a", &id).as_bytes()).is_some());
	for json in [
		"{}".to_owned(),
		written("a", "short"),
		written("\u{4e00}", &id),
	] {
		assert_eq!(KeptInput::from_json(json.as_bytes()), None, "{json}");
	}
}

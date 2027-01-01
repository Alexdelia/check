use std::fs;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use tempfile::TempDir;

use crate::input_stamp::InputStamp;

const KNOWN: &str = "known";
const UNKNOWN: &str = "unknown";

#[test]
fn file_with_a_stamp_is_changed_only_when_its_stamp_is_another() {
	let folder = TempDir::new().unwrap();
	let root = folder.path();
	for name in [KNOWN, UNKNOWN] {
		fs::write(root.join(name), "a").unwrap();
	}
	let long_ago = Timestamp::UNIX_EPOCH;
	let stamp = InputStamp::of(root, &[PathBuf::from(KNOWN)]);
	let is_written = |name: &str| stamp.is_written_since(root, Path::new(name), long_ago);

	assert!(!is_written(KNOWN));
	assert!(is_written(UNKNOWN));
	fs::write(root.join(KNOWN), "longer").unwrap();
	assert!(is_written(KNOWN));
}

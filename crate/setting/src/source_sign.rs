use std::ffi::OsStr;
use std::path::Path;

use source::Code;

const RUST_EXTENSION: &str = "rs";

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct SourceSign {
	pub hides_inclusion: bool,
	pub holds_example: bool,
}

impl SourceSign {
	pub(crate) fn of(path: &Path, content: &[u8]) -> Self {
		if path.extension() != Some(OsStr::new(RUST_EXTENSION)) {
			return Self::default();
		}
		let code = Code::of(&String::from_utf8_lossy(content));
		Self {
			hides_inclusion: code.hides_inclusion(),
			holds_example: code.holds_example(),
		}
	}
}

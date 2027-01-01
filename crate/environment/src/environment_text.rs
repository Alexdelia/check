use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use once::KeyEncoder;

use crate::content_text::content_text;
use crate::file_hash::file_hash;
use crate::found_environment::{CONDA_MARK, PYTHON_MARK};
use crate::memo::Memo;
use crate::package_part::LibraryReader;
use crate::python_package::name_list;
use crate::{EnvironmentKind, FoundEnvironment};

const DOMAIN: &str = "found environment";
pub(crate) const FLUTTER_MARK_LIST: [&str; 4] = [
	"bin/cache/dart-sdk/version",
	"bin/cache/flutter.version.json",
	"bin/internal/engine.version",
	"version",
];
pub(crate) const LIBRARY: &str = "lib";
const PYTHON: &str = "python";
const VERSION: u32 = 3;

pub(crate) fn environment_text(
	found: &FoundEnvironment,
	memo: Memo<'_>,
	read: LibraryReader,
) -> String {
	let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
	if found.kind == EnvironmentKind::Flutter {
		for mark in FLUTTER_MARK_LIST {
			encoder.push_text(&content_text(&found.root.join(mark)));
		}
		encoder.push_byte_list(real_byte_list(&found.root).as_slice());
		return encoder.key().to_string();
	}
	encoder.push_text(&content_text(&found.root.join(PYTHON_MARK)));
	let python = found.program_folder.join(PYTHON);
	encoder.push_byte_list(real_byte_list(&python).as_slice());
	encoder.push_optional_text(file_hash(memo, &python).ok().as_deref());
	encoder.push_text(&read(&found.root.join(LIBRARY), memo.now));
	for package in name_list(&found.root.join(CONDA_MARK)) {
		encoder.push_byte_list(package.as_bytes());
	}
	encoder.key().to_string()
}

fn real_byte_list(path: &Path) -> Vec<u8> {
	fs::canonicalize(path)
		.unwrap_or_default()
		.into_os_string()
		.as_bytes()
		.to_vec()
}

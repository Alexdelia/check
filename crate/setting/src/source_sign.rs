use std::ffi::OsStr;
use std::path::Path;

use source::{Code, Walk};

const PACKAGE_VARIABLE: &str = "CARGO_";
const RUST_EXTENSION: &str = "rs";
const UNDOCUMENTED_LIST: [&str; 3] = ["benches", "examples", "tests"];

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct SourceSign {
	pub hides_access: bool,
	pub hides_inclusion: bool,
	pub holds_example: bool,
}

impl SourceSign {
	pub(crate) fn of(path: &Path, content: &[u8]) -> Self {
		if path.extension() != Some(OsStr::new(RUST_EXTENSION)) {
			return Self::default();
		}
		let code = Code::of(&String::from_utf8_lossy(content));
		let hides_inclusion = code.hides_inclusion();
		if !is_documented(path) {
			return Self {
				hides_inclusion,
				..Self::default()
			};
		}
		let example = code.example();
		let holds_foreign_example = code.includes_documentation();
		Self {
			hides_access: hides_inclusion
				|| holds_foreign_example
				|| hides_access(&code)
				|| example.as_ref().is_some_and(hides_access),
			hides_inclusion,
			holds_example: holds_foreign_example || example.is_some(),
		}
	}
}

fn hides_access(code: &Code) -> bool {
	let access = code.file_access();
	let variable = code.variable_read();
	code.leaves()
		|| access.is_opaque
		|| access.walk != Walk::Absent
		|| variable.has_unknown
		|| variable
			.name_list
			.iter()
			.any(|name| !name.starts_with(PACKAGE_VARIABLE))
}

fn is_documented(path: &Path) -> bool {
	!path.components().any(|part| {
		UNDOCUMENTED_LIST
			.iter()
			.any(|name| part.as_os_str() == *name)
	})
}

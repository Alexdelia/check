use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use source::{Code, Walk};

const BUILD_SCRIPT: &str = "build.rs";
const CARGO_FILE_LIST: [&str; 2] = ["Cargo.lock", "Cargo.toml"];
const DECLARATION: &str = "rerun-if-";
const RUST_NAME_LIST: [&str; 2] = [".rs", "Cargo."];
const RUST_EXTENSION: &str = "rs";

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ScriptRun {
	pub is_silent: bool,
	pub package: PathBuf,
	pub watched_list: Vec<PathBuf>,
}

impl ScriptRun {
	pub(crate) fn declares(&self, path: &Path) -> bool {
		if self.is_silent {
			return path.starts_with(&self.package);
		}
		self.watched_list
			.iter()
			.any(|watched| path.starts_with(watched))
	}

	pub(crate) fn may_read(&self, path: &Path) -> bool {
		!self.declares(path) && (!is_followed_by_cargo(path) || self.reads_rust())
	}

	fn reads_rust(&self) -> bool {
		fs::read_to_string(self.package.join(BUILD_SCRIPT)).map_or(true, |text| {
			let code = Code::of(&text);
			code.file_access().walk != Walk::Absent
				|| code
					.literal_list()
					.filter(|literal| !literal.contains(DECLARATION))
					.any(|literal| RUST_NAME_LIST.iter().any(|name| literal.contains(name)))
		})
	}
}

pub(crate) fn is_followed_by_cargo(path: &Path) -> bool {
	path.extension() == Some(OsStr::new(RUST_EXTENSION))
		|| path
			.file_name()
			.is_some_and(|name| CARGO_FILE_LIST.iter().any(|known| name == *known))
}

pub(crate) fn is_silent(instruction: &str) -> bool {
	!instruction.contains(DECLARATION)
}

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

const EXECUTABLE_BIT_LIST: u32 = 0o111;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Companion {
	pub is_executable: bool,
	pub path: PathBuf,
}

impl Companion {
	#[must_use]
	pub fn found(root: &Path, path: PathBuf) -> Self {
		let is_executable = fs::metadata(root.join(&path))
			.is_ok_and(|metadata| metadata.permissions().mode() & EXECUTABLE_BIT_LIST != 0);
		Self {
			is_executable,
			path,
		}
	}
}

use std::path::{Path, PathBuf};

use setting::FILE_NAME;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingFile {
	pub origin: SettingOrigin,
	pub path: PathBuf,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SettingOrigin {
	Root,
	Typed,
	Variable,
}

impl SettingFile {
	#[must_use]
	pub fn is_at_the_root(&self) -> bool {
		self.path == Path::new(FILE_NAME)
	}
}

impl Default for SettingFile {
	fn default() -> Self {
		Self {
			origin: SettingOrigin::Root,
			path: PathBuf::from(FILE_NAME),
		}
	}
}

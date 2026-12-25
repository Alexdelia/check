use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum Subject {
	Directory(PathBuf),
	File(PathBuf),
	Project,
}

impl Subject {
	#[must_use]
	pub fn path(&self) -> Option<&Path> {
		match self {
			Self::Directory(path) | Self::File(path) => Some(path),
			Self::Project => None,
		}
	}
}

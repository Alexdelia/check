use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;
use std::path::{Path, PathBuf};

use setting::SettingError;
use tree::GitError;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OpenError {
	pub column: Option<u32>,
	pub help: Option<String>,
	pub kind: OpenErrorKind,
	pub line: Option<u32>,
	pub message: String,
	pub path: Option<PathBuf>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpenErrorKind {
	Missing,
	Setting,
	System,
	Usage,
}

impl OpenError {
	pub(crate) fn file(path: &Path, error: &io::Error) -> Self {
		Self {
			path: Some(path.to_path_buf()),
			..Self::new(OpenErrorKind::System, format!("cannot read: {error}"))
		}
	}

	pub(crate) fn missing(file: &Path, place: &str) -> Self {
		Self::new(
			OpenErrorKind::Missing,
			format!("no {file} in {place}", file = file.display()),
		)
		.with_help("check init")
	}

	pub(crate) const fn new(kind: OpenErrorKind, message: String) -> Self {
		Self {
			column: None,
			help: None,
			kind,
			line: None,
			message,
			path: None,
		}
	}

	pub(crate) fn setting(message: String, help: &str) -> Self {
		Self::new(OpenErrorKind::Setting, message).with_help(help)
	}

	pub(crate) fn usage(message: &str) -> Self {
		Self::new(OpenErrorKind::Usage, message.to_owned())
	}

	pub(crate) fn with_help(self, help: &str) -> Self {
		Self {
			help: Some(help.to_owned()),
			..self
		}
	}
}

impl Display for OpenError {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.write_str(&self.message)
	}
}

impl Error for OpenError {}

impl From<GitError> for OpenError {
	fn from(error: GitError) -> Self {
		let message = error.to_string();
		if let GitError::Unmerged { path } = error {
			Self {
				path: Some(path),
				..Self::usage(&message).with_help("resolve the conflict, then git add")
			}
		} else {
			Self::new(OpenErrorKind::System, message)
		}
	}
}

impl From<SettingError> for OpenError {
	fn from(error: SettingError) -> Self {
		Self {
			column: error.column,
			help: error.help,
			kind: OpenErrorKind::Setting,
			line: error.line,
			message: error.message,
			path: Some(error.path),
		}
	}
}

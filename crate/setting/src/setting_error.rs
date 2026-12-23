use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SettingError {
	pub column: Option<u32>,
	pub help: Option<String>,
	pub line: Option<u32>,
	pub message: String,
	pub path: PathBuf,
}

impl SettingError {
	pub(crate) const fn unplaced(path: PathBuf, message: String) -> Self {
		Self {
			column: None,
			help: None,
			line: None,
			message,
			path,
		}
	}

	pub(crate) fn with_help(self, help: impl Into<String>) -> Self {
		Self {
			help: Some(help.into()),
			..self
		}
	}
}

impl Display for SettingError {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		write!(f, "{path}", path = self.path.display())?;
		for number in [self.line, self.column].into_iter().flatten() {
			write!(f, ":{number}")?;
		}
		write!(f, ": {message}", message = self.message)
	}
}

impl Error for SettingError {}

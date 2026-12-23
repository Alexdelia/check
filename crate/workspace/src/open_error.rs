use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;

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

impl Display for OpenError {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.write_str(&self.message)
	}
}

impl Error for OpenError {}

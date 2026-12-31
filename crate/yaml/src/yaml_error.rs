use std::error::Error;
use std::fmt::{self, Display, Formatter};

use granit_parser::{Marker, ScanError};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct YamlError {
	pub column: u32,
	pub line: u32,
	pub message: String,
}

impl YamlError {
	pub(crate) fn at(place: &Marker, message: impl Into<String>) -> Self {
		Self {
			column: number(place.col().saturating_add(1)),
			line: number(place.line()),
			message: message.into(),
		}
	}
}

impl Display for YamlError {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		write!(
			f,
			"{line}:{column}: {message}",
			column = self.column,
			line = self.line,
			message = self.message
		)
	}
}

impl Error for YamlError {}

impl From<ScanError> for YamlError {
	fn from(error: ScanError) -> Self {
		Self::at(error.marker(), error.info())
	}
}

pub(crate) fn number(count: usize) -> u32 {
	u32::try_from(count).unwrap_or(u32::MAX)
}

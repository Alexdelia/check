use std::path::Path;

use finding::Finding;

use crate::locator::Location;

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Violation {
	column: Option<u32>,
	line: Option<u32>,
	message: String,
}

impl Violation {
	pub(crate) fn at<M>(location: Location, message: M) -> Self
	where
		M: Into<String>,
	{
		Self {
			column: Some(location.column),
			line: Some(location.line),
			message: message.into(),
		}
	}

	pub(crate) fn finding(self, path: &Path, code: &str) -> Finding {
		let named = Finding::error(self.message).at(path).coded(code);
		let finding = match self.line {
			Some(line) => named.line(line),
			None => named,
		};
		match self.column {
			Some(column) => finding.column(column),
			None => finding,
		}
	}

	pub(crate) fn on_file<M>(message: M) -> Self
	where
		M: Into<String>,
	{
		Self {
			column: None,
			line: None,
			message: message.into(),
		}
	}

	pub(crate) fn on_line<M>(line: u32, message: M) -> Self
	where
		M: Into<String>,
	{
		Self {
			column: None,
			line: Some(line),
			message: message.into(),
		}
	}
}

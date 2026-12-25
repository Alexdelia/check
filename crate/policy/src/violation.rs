use std::path::Path;

use finding::Finding;

use crate::locator::Location;

#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Violation {
	column: Option<u32>,
	line: u32,
	message: String,
}

impl Violation {
	pub(crate) fn at<M>(location: Location, message: M) -> Self
	where
		M: Into<String>,
	{
		Self {
			column: Some(location.column),
			line: location.line,
			message: message.into(),
		}
	}

	pub(crate) fn finding(self, path: &Path, code: &str) -> Finding {
		let finding = Finding::error(self.message)
			.at(path)
			.coded(code)
			.line(self.line);
		match self.column {
			Some(column) => finding.column(column),
			None => finding,
		}
	}

	pub(crate) fn on_line<M>(line: u32, message: M) -> Self
	where
		M: Into<String>,
	{
		Self {
			column: None,
			line,
			message: message.into(),
		}
	}
}

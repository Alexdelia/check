use crate::SettingError;
use crate::source::Source;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Place<'text> {
	pub offset: usize,
	pub source: &'text Source,
}

impl Place<'_> {
	pub(crate) fn error(self, message: impl Into<String>) -> SettingError {
		let (line, column) = self.source.position(self.offset);
		SettingError {
			column: Some(column),
			help: None,
			line: Some(line),
			message: message.into(),
			path: self.source.path.clone(),
		}
	}

	pub(crate) fn line(self) -> u32 {
		let (line, _) = self.source.position(self.offset);
		line
	}

	pub(crate) fn line_text(self) -> String {
		format!(
			"{path}:{line}",
			line = self.line(),
			path = self.source.path.display()
		)
	}
}

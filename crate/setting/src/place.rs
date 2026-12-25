use crate::SettingError;
use crate::source::Source;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Place<'text> {
	pub offset: usize,
	pub source: &'text Source,
}

impl Place<'_> {
	pub(crate) fn error(self, message: impl Into<String>) -> SettingError {
		let (line, column) = position(&self.source.text, self.offset);
		SettingError {
			column: Some(column),
			help: None,
			line: Some(line),
			message: message.into(),
			path: self.source.path.clone(),
		}
	}

	pub(crate) fn line(self) -> u32 {
		let (line, _) = position(&self.source.text, self.offset);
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

fn counted(before: usize) -> u32 {
	u32::try_from(before).map_or(u32::MAX, |count| count.saturating_add(1))
}

fn position(text: &str, offset: usize) -> (u32, u32) {
	let before = text.get(..offset).unwrap_or(text);
	let line = before.rsplit('\n').next().unwrap_or_default();
	(
		counted(before.matches('\n').count()),
		counted(line.chars().count()),
	)
}

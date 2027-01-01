use std::path::PathBuf;

use crate::SettingError;
use crate::key_path::key_path;
use crate::source::Source;

const NIX_PLACE: &str = "setting written in nix";

#[derive(Clone, Copy, Debug)]
pub(crate) struct Place<'text> {
	pub offset: usize,
	pub source: &'text Source,
}

impl Place<'_> {
	pub(crate) fn error(self, message: impl Into<String>) -> SettingError {
		if self.source.is_from_nix {
			return SettingError::unplaced(PathBuf::from(self.nix_text()), message.into());
		}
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
		if self.source.is_from_nix {
			return self.nix_text();
		}
		format!(
			"{path}:{line}",
			line = self.line(),
			path = self.source.path.display()
		)
	}

	fn nix_text(self) -> String {
		key_path(&self.source.text, self.offset).unwrap_or_else(|| NIX_PLACE.to_owned())
	}
}

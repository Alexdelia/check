use std::path::{Path, PathBuf};

use crate::{PresetInput, ROOT_PLACEHOLDER};

const OPTION_END: &str = "--";
const STDIN: &str = "-";

pub(super) struct ToolArgv<'input> {
	input: &'input PresetInput<'input>,
	list: Vec<String>,
}

impl<'input> ToolArgv<'input> {
	pub(super) fn argument(self, default: &[&str]) -> Self {
		match self.input.argument {
			Some(given) => self.chained(given.iter().cloned()),
			None => self.with(default),
		}
	}

	fn chained<I>(mut self, argument_list: I) -> Self
	where
		I: IntoIterator<Item = String>,
	{
		self.list.extend(argument_list);
		self
	}

	pub(super) fn config(self, flag: &str) -> Self {
		let value = self.input.config_argument();
		self.option(flag, value)
	}

	pub(super) fn done(self) -> Vec<String> {
		self.list
	}

	pub(super) fn file_last(self) -> Vec<String> {
		self.with(&[OPTION_END]).list
	}

	pub(super) fn new(input: &'input PresetInput<'input>, fixed: &[&str]) -> Self {
		Self {
			input,
			list: owned(fixed),
		}
	}

	pub(super) fn option(self, flag: &str, value: Option<String>) -> Self {
		match value {
			Some(given) => self.with(&[flag]).chained([given]),
			None => self,
		}
	}

	pub(super) fn stdin_last(self) -> Vec<String> {
		self.with(&[STDIN]).list
	}

	pub(super) fn with(self, fixed: &[&str]) -> Self {
		self.chained(owned(fixed))
	}
}

pub(super) fn config_path_list(input: &PresetInput<'_>) -> Vec<PathBuf> {
	input.config.map(Path::to_path_buf).into_iter().collect()
}

pub(super) fn owned(text_list: &[&str]) -> Vec<String> {
	text_list.iter().map(|&text| text.to_owned()).collect()
}

pub(super) fn rooted(path: &Path) -> String {
	if path.is_absolute() {
		path.display().to_string()
	} else {
		format!("{ROOT_PLACEHOLDER}/{path}", path = path.display())
	}
}

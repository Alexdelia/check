use std::path::{Path, PathBuf};

use crate::{PresetInput, ROOT_PLACEHOLDER};

pub(super) const OPTION_END: &str = "--";
pub(super) const STDIN: &str = "-";

pub(super) struct ToolArgv<'input> {
	input: &'input PresetInput<'input>,
	list: Vec<String>,
}

impl<'input> ToolArgv<'input> {
	pub(super) fn argument(self, default: &[String]) -> Self {
		let chosen = self.input.argument.unwrap_or(default);
		self.with(chosen)
	}

	pub(super) fn done(self) -> Vec<String> {
		self.list
	}

	pub(super) fn new(input: &'input PresetInput<'input>, fixed: &[String]) -> Self {
		Self {
			input,
			list: fixed.to_vec(),
		}
	}

	pub(super) fn option(self, flag: Option<&str>, value: Option<String>) -> Self {
		match flag.zip(value) {
			Some((name, given)) => self.with(&[name.to_owned(), given]),
			None => self,
		}
	}

	pub(super) fn with(mut self, word_list: &[String]) -> Self {
		self.list.extend_from_slice(word_list);
		self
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

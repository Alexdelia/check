use std::path::PathBuf;

use setting::Stage;
use toml::Value;

use super::file_choice::file_choice;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum ToolOrigin {
	#[default]
	Formatter,
	Hook,
	KnownHook,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ToolUse {
	pub condition_list: Vec<String>,
	pub env_list: Vec<(String, String)>,
	pub exclude_list: Vec<String>,
	pub exclude_regex_list: Vec<String>,
	pub file_list: Vec<String>,
	pub given_list: Vec<PathBuf>,
	pub later_list: Vec<PathBuf>,
	pub origin: ToolOrigin,
	pub rewrites: bool,
	pub script_list: Vec<PathBuf>,
	pub stage: Option<Stage>,
	pub subject: String,
	pub takes_file: bool,
	pub word_list: Vec<String>,
}

impl ToolUse {
	pub(crate) fn exclude(&self) -> Option<Value> {
		let is_empty = self.exclude_list.is_empty() && self.exclude_regex_list.is_empty();
		(!is_empty).then(|| file_choice(&self.exclude_list, &self.exclude_regex_list))
	}

	pub(crate) fn file(&self) -> Option<Value> {
		let is_empty = self.file_list.is_empty() && self.condition_list.is_empty();
		(!is_empty).then(|| file_choice(&self.file_list, &self.condition_list))
	}
}

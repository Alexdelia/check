use std::path::PathBuf;
use std::sync::Arc;

use crate::{Check, PartialExclude, ShellSetting};

#[derive(Clone, Debug, Default)]
pub struct Project {
	pub base: Option<String>,
	pub check_list: Vec<Check>,
	pub disabled_list: Vec<String>,
	pub exclude: Arc<PartialExclude>,
	pub hook: HookSetting,
	pub shell: ShellSetting,
	pub source_list: Vec<PathBuf>,
	pub warning_list: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HookSetting {
	pub fix: bool,
	pub protect_list: Vec<String>,
}

impl Default for HookSetting {
	fn default() -> Self {
		Self {
			fix: true,
			protect_list: Vec::new(),
		}
	}
}

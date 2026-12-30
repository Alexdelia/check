use std::path::PathBuf;
use std::sync::Arc;

use crate::{Check, PartialExclude};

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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HookSetting {
	pub fix: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShellSetting {
	pub attribute: Option<String>,
	pub input_list: Vec<String>,
	pub nix: bool,
}

impl Default for HookSetting {
	fn default() -> Self {
		Self { fix: true }
	}
}

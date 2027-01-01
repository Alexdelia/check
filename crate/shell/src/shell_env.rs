use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

pub(crate) const CONFIG_VARIABLE: &str = "CHECK_SHELL_CONFIG";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShellEnv {
	pub config: Option<PathBuf>,
	pub path_list: Vec<PathBuf>,
	pub said: String,
	pub tool_folder_list: Option<Vec<PathBuf>>,
	pub variable_map: BTreeMap<OsString, OsString>,
}

pub(crate) fn config_path(variable_map: &BTreeMap<OsString, OsString>) -> Option<PathBuf> {
	variable_map
		.get(OsStr::new(CONFIG_VARIABLE))
		.filter(|value| !value.is_empty())
		.map(PathBuf::from)
}

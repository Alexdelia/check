use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ShellEnv {
	pub data_path_list: Vec<PathBuf>,
	pub path_list: Vec<PathBuf>,
	pub variable_map: BTreeMap<OsString, OsString>,
}

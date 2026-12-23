use std::collections::BTreeMap;
use std::env::split_paths;
use std::ffi::OsString;

use crate::ShellEnv;

const LOGIN_NAME_LIST: [&str; 14] = [
	"HOME", "LOGNAME", "OLDPWD", "PATH", "PWD", "SHELL", "SHLVL", "TEMP", "TEMPDIR", "TERM", "TMP",
	"TMPDIR", "USER", "_",
];

#[must_use]
pub fn inherited_env(variable_map: &BTreeMap<OsString, OsString>) -> ShellEnv {
	ShellEnv {
		data_path_list: Vec::new(),
		path_list: variable_map
			.iter()
			.filter(|(name, _)| *name == "PATH")
			.flat_map(|(_, value)| split_paths(value).collect::<Vec<_>>())
			.collect(),
		variable_map: variable_map
			.iter()
			.filter(|(name, _)| !LOGIN_NAME_LIST.iter().any(|login| *name == login))
			.map(|(name, value)| (name.clone(), value.clone()))
			.collect(),
	}
}

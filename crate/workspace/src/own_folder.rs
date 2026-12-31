use std::path::PathBuf;

use environment::Caller;
use setting::{ShellSetting, ShellSource};
use shell::ShellEnv;

pub(crate) fn own_folder_list(
	env: &ShellEnv,
	setting: &ShellSetting,
	caller: &Caller,
) -> Vec<PathBuf> {
	let known_list = if matches!(setting.source, Some(ShellSource::Command(_))) {
		[caller.search_path(), caller.terminal_folder_list.clone()].concat()
	} else {
		Vec::new()
	};
	env.path_list
		.iter()
		.filter(|folder| !known_list.contains(folder))
		.cloned()
		.collect()
}

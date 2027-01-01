use std::ffi::OsString;

use environment::Caller;
use setting::{ShellSetting, ShellSource};
use shell::command_name;

use crate::ShellState;
use crate::wanted_shell::handed_variable_list;

pub(crate) fn idle_shell_warning(
	shell: &ShellState,
	setting: &ShellSetting,
	caller: &Caller,
) -> Option<String> {
	let (ShellState::Ready(env), Some(ShellSource::Command(word_list))) = (shell, &setting.source)
	else {
		return None;
	};
	let handed_list = handed_variable_list(setting, caller);
	let is_handed_on = |(name, value): (&OsString, &OsString)| {
		handed_list
			.iter()
			.any(|(known, given)| known == name && given == value)
	};
	let is_idle = env.own_folder_list().is_empty() && env.variable_map.iter().all(is_handed_on);
	is_idle.then(|| {
		format!(
			"{name} gave no program and no variable, the checks see this machine as it is",
			name = command_name(word_list)
		)
	})
}

use environment::Caller;
use setting::{ShellSetting, ShellSource};
use shell::command_name;

use crate::ShellState;
use crate::own_folder::own_folder_list;

pub(crate) fn idle_shell_warning(
	shell: &ShellState,
	setting: &ShellSetting,
	caller: &Caller,
) -> Option<String> {
	let (ShellState::Ready(env), Some(ShellSource::Command(word_list))) = (shell, &setting.source)
	else {
		return None;
	};
	let is_idle = env.variable_map.is_empty() && own_folder_list(env, setting, caller).is_empty();
	is_idle.then(|| {
		format!(
			"{name} gave no program and no variable, the checks see this machine as it is",
			name = command_name(word_list)
		)
	})
}

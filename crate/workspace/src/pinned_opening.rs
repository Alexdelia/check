use std::path::Path;

use environment::Caller;
use setting::ShellSetting;

use crate::own_folder::own_folder_list;
use crate::pinned_program::pinned_program;
use crate::{Host, PinnedOpening, SettingFile, SettingOrigin, ShellState};

pub(crate) const PINNED_VARIABLE: &str = "CHECK_PINNED";

pub(crate) fn pinned_opening(
	host: &Host<'_>,
	root: &Path,
	shell: &ShellState,
	setting: &ShellSetting,
	file: &SettingFile,
) -> Option<PinnedOpening> {
	let running = host.running.as_ref()?;
	let ShellState::Ready(env) = shell else {
		return None;
	};
	if is_pinned_already(host.caller) {
		return None;
	}
	Some(PinnedOpening {
		named_by_variable: (file.origin == SettingOrigin::Variable).then(|| root.join(&file.path)),
		program: pinned_program(running, &own_folder_list(env, setting, host.caller))?,
	})
}

fn is_pinned_already(caller: &Caller) -> bool {
	caller
		.variable(PINNED_VARIABLE)
		.is_some_and(|value| !value.is_empty())
}

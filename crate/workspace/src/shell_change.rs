use setting::ShellSetting;

use crate::dev_shell::DevShell;
use crate::shell_source::shell_key;
use crate::{ShellState, View};

#[derive(Clone, Copy)]
pub(crate) struct ShellSide<'side> {
	pub setting: &'side ShellSetting,
	pub view: View<'side>,
}

pub(crate) fn is_shell_changed(
	dev_shell: &DevShell<'_>,
	base: ShellSide<'_>,
	target: ShellSide<'_>,
	present: &ShellState,
) -> bool {
	if *present == ShellState::None && target.setting.nix
		|| base.view.listing == target.view.listing
	{
		return false;
	}
	if !(base.setting.nix && target.setting.nix) {
		return base.setting.nix != target.setting.nix;
	}
	let (Ok(base_key), Ok(target_key)) = (
		shell_key(&base.view, base.setting),
		shell_key(&target.view, target.setting),
	) else {
		return true;
	};
	if base_key == target_key {
		return false;
	}
	let base_env = dev_shell.cached(base.setting, &base_key);
	match present {
		ShellState::Ready(env) => base_env.as_ref() != Some(env),
		ShellState::Failed(_) | ShellState::None => true,
	}
}

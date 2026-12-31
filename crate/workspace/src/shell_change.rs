use setting::ShellSetting;

use crate::dev_shell::DevShell;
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
	let is_left_out = matches!(present, ShellState::Absent(_) | ShellState::None);
	if is_left_out && target.setting.source.is_some() || base.view.listing == target.view.listing {
		return false;
	}
	let (Ok(base_wanted), Ok(target_wanted)) = (
		dev_shell.wanted(&base.view, base.setting),
		dev_shell.wanted(&target.view, target.setting),
	) else {
		return true;
	};
	let (Some(before), Some(after)) = (&base_wanted, &target_wanted) else {
		return base_wanted.is_some() != target_wanted.is_some();
	};
	if before.key == after.key {
		return false;
	}
	match present {
		ShellState::Ready(env) => dev_shell.cached(before).as_ref() != Some(env),
		ShellState::Absent(_) | ShellState::Failed(_) | ShellState::None => true,
	}
}

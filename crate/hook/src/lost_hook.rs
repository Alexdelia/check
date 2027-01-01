use std::path::Path;

use capture::Capture;

use crate::git_query::{GitQuery, RepositorySource};
use crate::hooks_path_repair::hooks_path_repair;
use crate::own_hooks_path::{is_own_folder, is_same};
use crate::{HookError, HookSetting};

const INSTALL: &str = "check hook install";

pub(crate) fn lost_hook(
	capture: &dyn Capture,
	start: &Path,
	own: &Path,
) -> Result<Option<HookError>, HookError> {
	if HookSetting::of(own) == HookSetting::NotInstalled {
		return Ok(None);
	}
	let git = GitQuery::new(capture, start, RepositorySource::Start);
	let Some(setting) = git.hooks_path_setting()? else {
		return Ok(None);
	};
	let used = git.config_base().join(setting.value());
	if is_same(&used, own) || HookSetting::of(&used) != HookSetting::NotInstalled {
		return Ok(None);
	}
	let repair = if is_own_folder(&git, &setting)? {
		INSTALL.to_owned()
	} else {
		hooks_path_repair(&git, &setting)?
	};
	let message = format!(
		"git runs no hook of check: core.hooksPath is '{value}'",
		value = setting.value().display()
	);
	Ok(Some(
		HookError::new(&message)
			.of_setting()
			.with_help(&format!("{repair}, or check hook uninstall")),
	))
}

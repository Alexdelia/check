use std::path::{Path, PathBuf};

use crate::HookError;
use crate::git_query::GitQuery;
use crate::hooks_path_repair::hooks_path_repair;
use crate::hooks_path_setting::{HooksPathSetting, SettingScope};
use crate::stopped_hook::stopped_hook_text;

pub(crate) fn not_a_directory(
	git: &GitQuery<'_>,
	setting: Option<&HooksPathSetting>,
	path: &Path,
) -> Result<HookError, HookError> {
	let error = HookError::at(path, "not a directory, so git runs no hook");
	Ok(match setting {
		Some(found) => error
			.of_setting()
			.with_help(&hooks_path_repair(git, found)?),
		None => error,
	})
}

pub(crate) fn outside_setting(
	git: &GitQuery<'_>,
	setting: &HooksPathSetting,
	path: &Path,
) -> Result<Option<HookError>, HookError> {
	if !matches!(
		setting.scope(),
		SettingScope::Command | SettingScope::Outside
	) {
		return Ok(None);
	}
	let stopped = stopped_hook_text(&[path.to_path_buf()], &git.default_hook_directory()?);
	Ok(Some(
		HookError::at(
			path,
			format!(
				"core.hooksPath is set outside this repository, by {origin}: a hook installed here runs in every repository with that setting{stopped}",
				origin = setting.origin_path().display()
			),
		)
		.of_setting()
		.with_help(&hooks_path_repair(git, setting)?),
	))
}

pub(crate) fn relative_setting(
	git: &GitQuery<'_>,
	setting: &HooksPathSetting,
) -> Result<HookError, HookError> {
	let stopped = stopped_hook_text(
		&relative_folder_list(git, setting)?,
		&git.default_hook_directory()?,
	);
	Ok(HookError::at(
		git.start(),
		format!(
			"core.hooksPath is the relative path '{value}': git resolves it in each worktree and silently runs no hook where it is missing{stopped}",
			value = setting.value().display()
		),
	)
	.of_setting()
	.with_help(&hooks_path_repair(git, setting)?))
}

pub(crate) fn relative_folder_list(
	git: &GitQuery<'_>,
	setting: &HooksPathSetting,
) -> Result<Vec<PathBuf>, HookError> {
	if setting.value().as_os_str().is_empty() {
		return Ok(Vec::new());
	}
	let other_list = if setting.scope() == SettingScope::Worktree {
		Vec::new()
	} else {
		git.worktree_list()?
	};
	Ok(git
		.worktree_root()
		.into_iter()
		.chain(other_list)
		.map(|root| root.join(setting.value()))
		.collect())
}

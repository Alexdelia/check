use std::fs;
use std::path::{Path, PathBuf};

use crate::HookError;
use crate::git_query::GitQuery;
use crate::hooks_path_error::relative_folder_list;
use crate::hooks_path_setting::{HooksPathSetting, SettingScope};

pub(crate) fn is_own_folder(
	git: &GitQuery<'_>,
	setting: &HooksPathSetting,
) -> Result<bool, HookError> {
	let own = git.default_hook_directory()?;
	if setting.value().is_absolute() {
		return Ok(is_same(setting.value(), &own));
	}
	Ok(relative_folder_list(git, setting)?
		.iter()
		.any(|folder| is_same(folder, &own)))
}

pub(crate) fn is_same(folder: &Path, own: &Path) -> bool {
	folder == own
		|| fs::canonicalize(folder)
			.is_ok_and(|real| fs::canonicalize(own).is_ok_and(|other| real == other))
}

pub(crate) fn own_folder_taken_out(git: &GitQuery<'_>) -> Result<Option<PathBuf>, HookError> {
	let Some(setting) = git.hooks_path_setting()? else {
		return Ok(None);
	};
	let scope = match setting.scope() {
		SettingScope::Local => "--local",
		SettingScope::Worktree => "--worktree",
		SettingScope::Command | SettingScope::Outside => return Ok(None),
	};
	let is_repairable = setting.is_alone()
		&& is_own_folder(git, &setting)?
		&& git.is_own_origin(scope, setting.origin())?;
	if !is_repairable {
		return Ok(None);
	}
	git.unset_hooks_path(scope)?;
	Ok(Some(setting.value().to_path_buf()))
}

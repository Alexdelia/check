use crate::HookError;
use crate::git_query::GitQuery;
use crate::hooks_path_setting::{HooksPathSetting, SettingScope};
use crate::shell_word::shown_shell_word;

const LOCAL: &str = "--local";
const WORKTREE: &str = "--worktree";

pub(crate) fn hooks_path_repair(
	git: &GitQuery<'_>,
	setting: &HooksPathSetting,
) -> Result<String, HookError> {
	let scope = match setting.scope() {
		SettingScope::Command => {
			return Ok(
				"remove core.hooksPath from the git command line or the GIT_CONFIG_* variables"
					.to_owned(),
			);
		}
		SettingScope::Local => LOCAL,
		SettingScope::Outside => return override_command(git, LOCAL),
		SettingScope::Worktree => WORKTREE,
	};
	if !git.is_own_origin(scope, setting.origin())? {
		return Ok(included_file_repair(git, setting));
	}
	if setting.is_alone() {
		return unset_command(git, scope);
	}
	override_command(git, scope)
}

fn included_file_repair(git: &GitQuery<'_>, setting: &HooksPathSetting) -> String {
	let file = git.config_base().join(setting.origin_path());
	format!(
		"core.hooksPath comes from a file that the git config includes, remove it there: git config --file {file} --unset-all core.hooksPath",
		file = shown_shell_word(&file)
	)
}

fn override_command(git: &GitQuery<'_>, scope: &str) -> Result<String, HookError> {
	Ok(format!(
		"git {repository} config {scope} --replace-all core.hooksPath {directory}",
		repository = git.repository_option()?,
		directory = shown_shell_word(&git.default_hook_directory()?)
	))
}

fn unset_command(git: &GitQuery<'_>, scope: &str) -> Result<String, HookError> {
	Ok(format!(
		"git {repository} config {scope} --unset-all core.hooksPath",
		repository = git.repository_option()?
	))
}

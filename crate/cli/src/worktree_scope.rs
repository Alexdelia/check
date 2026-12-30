use std::path::{Path, PathBuf};

use app::{Environment, RunSetting, RunSettingSource};
use cli_core::config::warning;
use ui::RunScope;
use workspace::configured_folder;

use crate::user_setting::UserSetting;

pub(crate) const GIT_ENTRY: &str = ".git";

#[derive(Clone, Copy, Debug)]
pub(crate) struct WorktreeScope;

impl RunSettingSource for WorktreeScope {
	fn run_setting(&self, env: &Environment) -> RunSetting {
		let scope = env.cwd.as_ref().ok().map(|start| run_scope(start));
		match UserSetting::of(env) {
			Ok(setting) => RunSetting {
				retention: setting.retention,
				scope,
				warning: None,
			},
			Err(error) => RunSetting {
				retention: UserSetting::default().retention,
				scope,
				warning: Some(warning(&error)),
			},
		}
	}
}

pub(crate) fn worktree_folder(start: &Path) -> PathBuf {
	start
		.ancestors()
		.find(|folder| folder.join(GIT_ENTRY).exists())
		.or_else(|| configured_folder(start))
		.unwrap_or(start)
		.to_path_buf()
}

fn run_scope(start: &Path) -> RunScope {
	let root = worktree_folder(start);
	RunScope {
		label: root.file_name().map_or_else(
			|| root.display().to_string(),
			|name| name.to_string_lossy().into_owned(),
		),
		path: root.display().to_string(),
	}
}

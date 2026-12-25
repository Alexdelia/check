use std::path::{Path, PathBuf};

use app::{Environment, RunSetting, RunSettingSource};
use cli_core::config::warning;
use setting::FILE_NAME;
use ui::RunScope;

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
	let holding = |name: &str| start.ancestors().find(|folder| folder.join(name).exists());
	holding(GIT_ENTRY)
		.or_else(|| holding(FILE_NAME))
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

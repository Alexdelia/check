use std::fs;
use std::path::{Path, PathBuf};

use capture::Capture;

use crate::git_query::{GitQuery, RepositorySource};
use crate::hook_file::known_program;
use crate::hook_status::status_list;
use crate::hooks_path_error::{not_a_directory, outside_setting, relative_setting};
use crate::install::install;
use crate::legacy_file::runnable_legacy;
use crate::lost_hook::lost_hook;
use crate::own_hooks_path::own_folder_taken_out;
use crate::uninstall::uninstall;
use crate::{HookChange, HookError, HookEvent, HookSetting, HookStatus};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HookDirectory {
	outside_setting: Option<HookError>,
	path: PathBuf,
}

impl HookDirectory {
	pub fn find(capture: &dyn Capture, start: &Path) -> Result<Self, HookError> {
		Self::found_by(&GitQuery::new(capture, start, RepositorySource::Start))
	}

	pub fn find_own(capture: &dyn Capture, start: &Path) -> Result<Self, HookError> {
		let git = GitQuery::new(capture, start, RepositorySource::Start);
		Ok(Self {
			outside_setting: None,
			path: git.default_hook_directory()?,
		})
	}

	pub fn find_running(
		capture: &dyn Capture,
		working_directory: &Path,
	) -> Result<Self, HookError> {
		Self::found_by(&GitQuery::new(
			capture,
			working_directory,
			RepositorySource::RunningHook,
		))
	}

	fn found_by(git: &GitQuery<'_>) -> Result<Self, HookError> {
		let setting = git.hooks_path_setting()?;
		if let Some(relative) = setting.as_ref().filter(|found| found.value().is_relative()) {
			return Err(relative_setting(git, relative)?);
		}
		let path = git.hook_directory()?;
		if fs::metadata(&path).is_ok_and(|metadata| !metadata.is_dir()) {
			return Err(not_a_directory(git, setting.as_ref(), &path)?);
		}
		Ok(Self {
			outside_setting: match setting.as_ref() {
				Some(found) => outside_setting(git, found, &path)?,
				None => None,
			},
			path,
		})
	}

	pub fn install(
		&self,
		program: &Path,
		setting: Option<&Path>,
	) -> Result<Vec<HookChange>, HookError> {
		install(&self.path, program, setting)
	}

	#[must_use]
	pub fn legacy(&self, event: HookEvent) -> Option<PathBuf> {
		runnable_legacy(&self.path, event)
	}

	pub fn lost(
		capture: &dyn Capture,
		start: &Path,
		own: &Path,
	) -> Result<Option<HookError>, HookError> {
		lost_hook(capture, start, own)
	}

	#[must_use]
	pub const fn outside_setting(&self) -> Option<&HookError> {
		self.outside_setting.as_ref()
	}

	#[must_use]
	pub fn path(&self) -> &Path {
		&self.path
	}

	#[must_use]
	pub fn program(&self) -> Option<PathBuf> {
		HookEvent::list()
			.into_iter()
			.find_map(|event| known_program(&event.hook_path(&self.path)))
	}

	#[must_use]
	pub fn setting(&self) -> HookSetting {
		HookSetting::of(&self.path)
	}

	pub fn status(
		&self,
		program: &Path,
		setting: Option<&Path>,
	) -> Result<Vec<HookStatus>, HookError> {
		status_list(&self.path, program, setting)
	}

	pub fn take_out_own_folder(
		capture: &dyn Capture,
		start: &Path,
	) -> Result<Option<PathBuf>, HookError> {
		own_folder_taken_out(&GitQuery::new(capture, start, RepositorySource::Start))
	}

	pub fn uninstall(&self) -> Result<Vec<HookChange>, HookError> {
		uninstall(&self.path)
	}
}

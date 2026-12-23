use std::fs;
use std::path::{Path, PathBuf};

use crate::directory_lock::directory_lock;
use crate::hook_file::{HookFile, HookOwner};
use crate::legacy_file::LegacyFile;
use crate::{HookAction, HookChange, HookError, HookEvent};

#[derive(Debug)]
struct UninstallStep {
	event: HookEvent,
	hook: PathBuf,
	kept: LegacyFile,
	legacy: PathBuf,
	owner: Option<HookOwner>,
}

impl UninstallStep {
	fn change(&self, action: HookAction, path: &Path) -> HookChange {
		HookChange {
			action,
			event: self.event,
			path: path.to_path_buf(),
			warning: None,
		}
	}

	fn perform(&self) -> Result<Option<HookChange>, HookError> {
		let is_free = matches!(self.owner, None | Some(HookOwner::Check));
		if self.kept == LegacyFile::OwnCopy {
			remove(&self.legacy)?;
		}
		if self.kept == LegacyFile::KeptAside && is_free {
			fs::rename(&self.legacy, &self.hook)
				.map_err(|error| HookError::at(&self.legacy, error))?;
			return Ok(Some(self.change(HookAction::Restored, &self.hook)));
		}
		if self.owner == Some(HookOwner::Check) {
			remove(&self.hook)?;
			return Ok(Some(self.change(HookAction::Removed, &self.hook)));
		}
		Ok((self.kept == LegacyFile::OwnCopy)
			.then(|| self.change(HookAction::Removed, &self.legacy)))
	}

	fn plan(directory: &Path, event: HookEvent) -> Result<Self, HookError> {
		let hook = event.hook_path(directory);
		let legacy = event.legacy_path(directory);
		Ok(Self {
			event,
			kept: LegacyFile::read(&legacy)?,
			legacy,
			owner: HookFile::read(&hook)?.map(|file| file.owner()),
			hook,
		})
	}
}

pub(crate) fn uninstall(directory: &Path) -> Result<Vec<HookChange>, HookError> {
	let lock = directory_lock(directory);
	let result = uninstall_locked(directory);
	drop(lock);
	result
}

fn remove(path: &Path) -> Result<(), HookError> {
	fs::remove_file(path).map_err(|error| HookError::at(path, error))
}

fn uninstall_locked(directory: &Path) -> Result<Vec<HookChange>, HookError> {
	let planned = HookEvent::list()
		.into_iter()
		.map(|event| UninstallStep::plan(directory, event))
		.collect::<Result<Vec<_>, _>>()?;
	planned
		.iter()
		.filter_map(|step| step.perform().transpose())
		.collect()
}

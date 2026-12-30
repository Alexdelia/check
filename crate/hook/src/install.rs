use std::fs::{self, Permissions};
use std::io::{self, Write as _};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use tempfile::{Builder, NamedTempFile};

use crate::directory_lock::directory_lock;
use crate::hook_file::{HOOK_MODE, HookFile, HookOwner};
use crate::hook_script::hook_script;
use crate::hook_status::status_list;
use crate::legacy_file::LegacyFile;
use crate::legacy_warning::legacy_warning;
use crate::{HookAction, HookChange, HookError, HookEvent, HookState, HookStatus};

const TEMPORARY_PREFIX: &str = ".check-hook-";

#[derive(Debug)]
pub(crate) struct InstallStep {
	action: HookAction,
	event: HookEvent,
	hook: PathBuf,
	legacy: PathBuf,
	script: Vec<u8>,
}

#[derive(Debug)]
pub(crate) struct WrittenStep {
	step: InstallStep,
	temporary: Option<NamedTempFile>,
}

impl InstallStep {
	pub(crate) fn plan(
		directory: &Path,
		program: &Path,
		event: HookEvent,
		setting: Option<&Path>,
	) -> Result<Self, HookError> {
		let hook = event.hook_path(directory);
		let legacy = event.legacy_path(directory);
		let script = hook_script(event, program, setting)?;
		let action = action(HookFile::read(&hook)?.as_ref(), &script);
		if action == HookAction::KeptAside
			&& LegacyFile::read(&legacy)? == LegacyFile::KeptAside
			&& !is_same_file(&hook, &legacy)
		{
			return Err(occupied(&hook, &legacy));
		}
		Ok(Self {
			action,
			event,
			hook,
			legacy,
			script,
		})
	}

	pub(crate) fn write(self, directory: &Path) -> Result<WrittenStep, HookError> {
		let temporary = (self.action != HookAction::Kept)
			.then(|| temporary_hook(directory, &self.script))
			.transpose()
			.map_err(|error| {
				HookError::at(directory, format!("cannot write a git hook here: {error}"))
			})?;
		Ok(WrittenStep {
			step: self,
			temporary,
		})
	}
}

impl WrittenStep {
	pub(crate) fn place(self) -> Result<HookChange, HookError> {
		let Self { step, temporary } = self;
		if step.action == HookAction::KeptAside {
			keep_aside(&step.hook, &step.legacy)?;
		}
		if let Some(file) = temporary {
			drop(
				file.persist(&step.hook)
					.map_err(|error| HookError::at(&step.hook, error.error))?,
			);
		}
		Ok(HookChange {
			action: step.action,
			event: step.event,
			path: if step.action == HookAction::KeptAside {
				step.legacy
			} else {
				step.hook
			},
			warning: None,
		})
	}
}

pub(crate) fn install(
	directory: &Path,
	program: &Path,
	setting: Option<&Path>,
) -> Result<Vec<HookChange>, HookError> {
	let found = status_list(directory, program, setting)?;
	if found
		.iter()
		.all(|status| status.state == HookState::Current)
	{
		return Ok(found.into_iter().map(kept).collect());
	}
	fs::create_dir_all(directory).map_err(|error| HookError::at(directory, error))?;
	let lock = directory_lock(directory);
	let result = install_locked(directory, program, setting);
	drop(lock);
	result
}

fn install_locked(
	directory: &Path,
	program: &Path,
	setting: Option<&Path>,
) -> Result<Vec<HookChange>, HookError> {
	let planned = HookEvent::list()
		.into_iter()
		.map(|event| InstallStep::plan(directory, program, event, setting))
		.collect::<Result<Vec<_>, _>>()?;
	let written = planned
		.into_iter()
		.map(|step| step.write(directory))
		.collect::<Result<Vec<_>, _>>()?;
	let placed = written
		.into_iter()
		.map(WrittenStep::place)
		.collect::<Result<Vec<_>, _>>()?;
	Ok(placed
		.into_iter()
		.map(|change| HookChange {
			warning: legacy_warning(directory, change.event),
			..change
		})
		.collect())
}

fn action(file: Option<&HookFile>, script: &[u8]) -> HookAction {
	match file {
		None => HookAction::Created,
		Some(found) if found.is_current(script) => HookAction::Kept,
		Some(found) if found.owner() == HookOwner::Foreign => HookAction::KeptAside,
		Some(_) => HookAction::Replaced,
	}
}

fn is_same_file(hook: &Path, legacy: &Path) -> bool {
	let identity = |path: &Path| {
		fs::symlink_metadata(path)
			.ok()
			.map(|metadata| (metadata.dev(), metadata.ino()))
	};
	identity(hook).is_some_and(|found| identity(legacy) == Some(found))
}

pub(crate) fn keep_aside(hook: &Path, legacy: &Path) -> Result<(), HookError> {
	if is_same_file(hook, legacy) {
		return Ok(());
	}
	if LegacyFile::read(legacy)? == LegacyFile::OwnCopy {
		fs::remove_file(legacy).map_err(|error| HookError::at(legacy, error))?;
	}
	fs::hard_link(hook, legacy).map_err(|error| {
		HookError::at(
			hook,
			format!(
				"cannot keep this foreign hook as {legacy}: {error}",
				legacy = legacy.display()
			),
		)
		.with_help("rename it by hand, then install again")
	})
}

fn kept(status: HookStatus) -> HookChange {
	HookChange {
		action: HookAction::Kept,
		event: status.event,
		path: status.path,
		warning: status.warning,
	}
}

fn occupied(hook: &Path, legacy: &Path) -> HookError {
	HookError::at(
		hook,
		format!(
			"cannot keep this foreign hook as {legacy}: that file exists already",
			legacy = legacy.display()
		),
	)
	.with_help("merge the 2 files into the .legacy one, remove the other, then install again")
}

fn temporary_hook(directory: &Path, script: &[u8]) -> io::Result<NamedTempFile> {
	let mut temporary = Builder::new()
		.prefix(TEMPORARY_PREFIX)
		.tempfile_in(directory)?;
	temporary.write_all(script)?;
	let file = temporary.as_file();
	file.set_permissions(Permissions::from_mode(HOOK_MODE))?;
	file.sync_all()?;
	Ok(temporary)
}

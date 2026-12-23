use std::fs;
use std::iter;
use std::path::{Path, PathBuf};

use crate::hook_file::{HookFile, HookOwner, is_executable, starts_check};
use crate::{HookError, HookEvent};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum LegacyFile {
	KeptAside,
	Missing,
	OwnCopy,
}

impl LegacyFile {
	pub(crate) fn read(path: &Path) -> Result<Self, HookError> {
		let owner = HookFile::read(path)?.map(|file| file.owner());
		Ok(match owner {
			None => Self::Missing,
			Some(HookOwner::Check) => Self::OwnCopy,
			Some(HookOwner::Foreign | HookOwner::Generator) => Self::KeptAside,
		})
	}
}

pub(crate) fn runnable_legacy(directory: &Path, event: HookEvent) -> Option<PathBuf> {
	iter::successors(Some(event), |linking| linked_event(directory, *linking))
		.take(HookEvent::list().len())
		.map(|linked| linked.legacy_path(directory))
		.find(|path| is_executable(path) && !starts_check(path))
}

fn linked_event(directory: &Path, event: HookEvent) -> Option<HookEvent> {
	let target = fs::canonicalize(event.legacy_path(directory)).ok()?;
	HookEvent::list()
		.into_iter()
		.find(|other| fs::canonicalize(other.hook_path(directory)).is_ok_and(|hook| hook == target))
}

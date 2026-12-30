use std::path::{Path, PathBuf};

use crate::HookEvent;
use crate::hook_file::{HookFile, HookOwner};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum HookSetting {
	Default,
	Given(PathBuf),
	NotInstalled,
}

impl HookSetting {
	#[must_use]
	pub fn given(self) -> Option<PathBuf> {
		match self {
			Self::Default | Self::NotInstalled => None,
			Self::Given(path) => Some(path),
		}
	}

	#[must_use]
	pub fn of(directory: &Path) -> Self {
		let file_list: Vec<HookFile> = HookEvent::list()
			.into_iter()
			.filter_map(|event| HookFile::read(&event.hook_path(directory)).ok()?)
			.filter(|file| file.owner() == HookOwner::Check)
			.collect();
		file_list.iter().find_map(HookFile::setting).map_or_else(
			|| {
				if file_list.is_empty() {
					Self::NotInstalled
				} else {
					Self::Default
				}
			},
			Self::Given,
		)
	}
}

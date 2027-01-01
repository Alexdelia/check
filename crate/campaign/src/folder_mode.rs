use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use crate::tree_state::{FileState, TreeState};
use crate::trouble::{Attempt, OnDisk as _};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct FolderMode {
	pub mode_map: BTreeMap<PathBuf, u32>,
}

impl FolderMode {
	pub(crate) fn changed<'known>(
		&'known self,
		after: &'known Self,
	) -> impl Iterator<Item = (&'known Path, u32)> {
		self.mode_map
			.iter()
			.filter(|(path, mode)| {
				after
					.mode_map
					.get(*path)
					.is_some_and(|found| found != *mode)
			})
			.map(|(path, mode)| (path.as_path(), *mode))
	}

	pub(crate) fn read(base: &Path, tree: &TreeState) -> Attempt<Self> {
		let folder_set: BTreeSet<&Path> = tree
			.file_map
			.keys()
			.flat_map(|path| path.ancestors().skip(1))
			.collect();
		let mode_map = folder_set
			.into_iter()
			.filter_map(|folder| {
				FileState::read(&base.join(folder))
					.map(|found| found.map(|state| (folder.to_path_buf(), state.mode)))
					.transpose()
			})
			.collect::<Attempt<_>>()?;
		Ok(Self { mode_map })
	}

	pub(crate) fn restored(&self, after: &Self, base: &Path) -> Attempt<()> {
		self.changed(after).try_for_each(|(folder, mode)| {
			let path = base.join(folder);
			fs::set_permissions(&path, Permissions::from_mode(mode)).at("change the mode of", &path)
		})
	}
}

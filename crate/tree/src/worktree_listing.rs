use std::collections::BTreeSet;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::listed_file::ListedFile;
use crate::local_file_system::DeviceMap;
use crate::{Entry, Stamp, Tree};

#[derive(Clone, Debug, Default)]
pub struct WorktreeListing {
	pub stamp_list: Vec<Option<Stamp>>,
	pub tree: Tree,
	pub untracked_set: BTreeSet<PathBuf>,
}

impl WorktreeListing {
	#[must_use]
	pub fn is_tracked(&self, path: &Path) -> bool {
		self.tree.contains(path) && !self.untracked_set.contains(path)
	}

	#[must_use]
	pub const fn new(tree: Tree, untracked_set: BTreeSet<PathBuf>) -> Self {
		Self {
			stamp_list: Vec::new(),
			tree,
			untracked_set,
		}
	}

	pub(crate) fn of(
		mut file_list: Vec<ListedFile>,
		untracked_set: BTreeSet<PathBuf>,
		begun: SystemTime,
		device_map: &DeviceMap,
	) -> Self {
		file_list.sort_by(|left, right| by_byte(left).cmp(by_byte(right)));
		file_list.dedup_by(|later, kept| later.path == kept.path);
		let (entry_list, stamp_list): (Vec<(PathBuf, Entry)>, Vec<Option<Stamp>>) = file_list
			.into_iter()
			.map(|file| {
				let stamp = file
					.sight
					.filter(|seen| device_map.is_local(seen.device) && seen.stamp.is_old_at(begun))
					.map(|seen| seen.stamp);
				((file.path, file.entry), stamp)
			})
			.unzip();
		Self {
			stamp_list,
			tree: Tree::from_entry_list(entry_list),
			untracked_set,
		}
	}

	#[must_use]
	pub fn stamp(&self, path: &Path) -> Option<Stamp> {
		let position = self.tree.position(path)?;
		*self.stamp_list.get(position)?
	}

	#[must_use]
	pub fn without(self, is_left_out: &dyn Fn(&Path) -> bool) -> Self {
		let kept_list: Vec<(PathBuf, Entry, Option<Stamp>)> = self
			.tree
			.iter()
			.enumerate()
			.filter(|(_, (path, _))| !is_left_out(path))
			.map(|(position, (path, entry))| {
				let stamp = self.stamp_list.get(position).copied().flatten();
				(path.to_path_buf(), *entry, stamp)
			})
			.collect();
		let mut untracked_set = self.untracked_set;
		untracked_set.retain(|path| !is_left_out(path));
		Self {
			stamp_list: kept_list.iter().map(|kept| kept.2).collect(),
			tree: Tree::from_entry_list(
				kept_list
					.into_iter()
					.map(|(path, entry, _)| (path, entry))
					.collect(),
			),
			untracked_set,
		}
	}
}

impl Eq for WorktreeListing {}

impl PartialEq for WorktreeListing {
	fn eq(&self, other: &Self) -> bool {
		self.tree == other.tree && self.untracked_set == other.untracked_set
	}
}

fn by_byte(file: &ListedFile) -> &[u8] {
	file.path.as_os_str().as_bytes()
}

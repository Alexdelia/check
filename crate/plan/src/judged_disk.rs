use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use trace::{Access, Judged, JudgedKind};
use tree::{EntryKind, Tree};

use crate::entry_text::entry_text;

const REPOSITORY: &str = ".git";

#[derive(Clone, Copy, Debug)]
pub(crate) struct JudgedDisk<'tree> {
	pub disk: &'tree Tree,
	pub folder_list: &'tree [PathBuf],
	pub judged: &'tree Tree,
}

impl JudgedDisk<'_> {
	fn child_list(&self, folder: &Path) -> Vec<(OsString, JudgedKind)> {
		let mut child_map: BTreeMap<OsString, JudgedKind> = BTreeMap::new();
		for (path, entry) in self.judged.below(folder) {
			let Ok(inside) = path.strip_prefix(folder) else {
				continue;
			};
			let mut name_iter = inside.iter();
			let Some(name) = name_iter.next() else {
				continue;
			};
			let kind = match entry.kind {
				_ if name_iter.next().is_some() => JudgedKind::Folder,
				EntryKind::Submodule => JudgedKind::Folder,
				EntryKind::Symlink => JudgedKind::Link,
				EntryKind::Executable | EntryKind::File => JudgedKind::File,
			};
			let _: Option<JudgedKind> = child_map.insert(name.to_owned(), kind);
		}
		child_map.into_iter().collect()
	}

	fn is_around(&self, name: &Path) -> bool {
		name.ancestors().skip(1).any(|folder| {
			self.judged
				.get(folder)
				.is_some_and(|entry| entry.kind != EntryKind::Symlink)
		})
	}

	fn is_as_found(&self, name: &Path) -> bool {
		name.starts_with(REPOSITORY)
			|| self
				.folder_list
				.iter()
				.any(|folder| name.starts_with(folder))
	}

	fn is_in_a_submodule(&self, name: &Path) -> bool {
		[self.judged, self.disk].iter().any(|tree| {
			tree.submodule_around(name).is_some()
				|| tree
					.get(name)
					.is_some_and(|entry| entry.kind == EntryKind::Submodule)
		})
	}

	pub(crate) fn of(&self, name: &Path, access: Access) -> Judged {
		if self.is_as_found(name) {
			return Judged::AsFound;
		}
		if self.is_in_a_submodule(name) {
			return if self.disk == self.judged {
				Judged::AsFound
			} else {
				Judged::Other
			};
		}
		if let Some(entry) = self.judged.get(name) {
			return match entry.kind {
				EntryKind::Executable | EntryKind::File => Judged::File {
					id: entry_text(entry),
					is_executable: entry.kind == EntryKind::Executable,
				},
				EntryKind::Submodule | EntryKind::Symlink => {
					if self.disk.get(name) == Some(entry) {
						Judged::AsFound
					} else {
						Judged::Other
					}
				}
			};
		}
		if name.as_os_str().is_empty() || self.judged.has_folder(name) {
			return Judged::Folder(self.child_list(name));
		}
		let is_only_on_the_disk = self.disk.contains(name) || self.disk.has_folder(name);
		if is_only_on_the_disk || access == Access::Absent || self.is_around(name) {
			Judged::Absent
		} else {
			Judged::AsFound
		}
	}
}

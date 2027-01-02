use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use trace::{Access, RecordedInput, Trace};
use tree::Tree;
use workspace::Workspace;

use crate::used_place::UsedPlace;

const HIDDEN: &[u8] = b".";
const LARGEST_FOLDER: usize = 200;
const LARGEST_SIZE: u64 = 1 << 20;
const MADE_LIST: [&str; 4] = [
	".flutter-plugins",
	".flutter-plugins-dependencies",
	"Cargo.lock",
	"pubspec.lock",
];
const REPOSITORY: &str = ".git";

pub(crate) struct UnheldFile<'place> {
	disk: &'place Tree,
	environment_name_list: Vec<PathBuf>,
	judged: &'place Tree,
	used_place: &'place UsedPlace,
	worktree: &'place Path,
}

impl<'place> UnheldFile<'place> {
	fn add_folder(&self, folder: &Path, found_set: &mut BTreeSet<PathBuf>) -> bool {
		let Ok(entry_list) = fs::read_dir(self.worktree.join(folder)) else {
			return true;
		};
		for entry in entry_list.flatten() {
			let name = folder.join(entry.file_name());
			if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
				if self.is_ignored(&name) && !self.add_folder(&name, found_set) {
					return false;
				}
			} else {
				found_set
					.extend(Some(name).filter(|file| self.is_held_by_the_worktree_alone(file)));
			}
			if found_set.len() > LARGEST_FOLDER {
				return false;
			}
		}
		true
	}

	fn beside(&self, folder: &Path) -> BTreeSet<PathBuf> {
		let mut found_set = BTreeSet::new();
		let Ok(entry_list) = fs::read_dir(self.worktree.join(folder)) else {
			return found_set;
		};
		for entry in entry_list.flatten() {
			let file_name = entry.file_name();
			if file_name.as_encoded_bytes().starts_with(HIDDEN) {
				continue;
			}
			let name = folder.join(file_name);
			if !entry.file_type().is_ok_and(|kind| kind.is_dir()) {
				found_set
					.extend(Some(name).filter(|file| self.is_held_by_the_worktree_alone(file)));
				continue;
			}
			let mut inside_set = BTreeSet::new();
			if self.is_ignored(&name) && self.add_folder(&name, &mut inside_set) {
				found_set.append(&mut inside_set);
			}
		}
		found_set
	}

	pub(crate) fn is_held_by_the_worktree_alone(&self, name: &Path) -> bool {
		self.is_ignored(name)
			&& fs::symlink_metadata(self.worktree.join(name))
				.is_ok_and(|metadata| metadata.is_file())
	}

	fn is_ignored(&self, name: &Path) -> bool {
		let is_known = |tree: &Tree| tree.contains(name) || tree.has_folder(name);
		let tool_state = self.used_place.tool_state();
		name.is_relative()
			&& !name.as_os_str().is_empty()
			&& !name.starts_with(REPOSITORY)
			&& !is_known(self.judged)
			&& !is_known(self.disk)
			&& !self
				.environment_name_list
				.iter()
				.any(|folder| name.starts_with(folder))
			&& !tool_state.is_known_by_name(name)
			&& !tool_state.is_known_by_writing(name, self.judged)
			&& !self.used_place.covers(&self.worktree.join(name))
	}

	pub(crate) fn of(workspace: &'place Workspace, used_place: &'place UsedPlace) -> Option<Self> {
		if workspace.is_worktree() {
			return None;
		}
		Some(Self {
			disk: &workspace.disk_at_start()?.tree,
			environment_name_list: used_place.environment_name_list(),
			judged: &workspace.listing.tree,
			used_place,
			worktree: &workspace.root,
		})
	}

	pub(crate) fn recorded_list(&self, recorded: &RecordedInput) -> Vec<PathBuf> {
		recorded
			.path_list()
			.filter(|(_, access)| *access != Access::Absent)
			.map(|(path, _)| path)
			.filter(|path| self.is_held_by_the_worktree_alone(path))
			.map(Path::to_path_buf)
			.collect()
	}

	pub(crate) fn used_list(&self, trace: &Trace, place: &Path) -> Vec<PathBuf> {
		trace
			.access_map
			.iter()
			.filter(|(path, access)| {
				**access != Access::Absent
					&& !trace.written_set.contains(*path)
					&& !trace.created_set.contains(*path)
			})
			.filter_map(|(path, _)| path.strip_prefix(place).ok())
			.filter(|path| self.is_held_by_the_worktree_alone(path))
			.map(Path::to_path_buf)
			.collect()
	}

	pub(crate) fn wanted_set(&self, trace: &Trace, place: &Path) -> BTreeSet<PathBuf> {
		let mut wanted_set = BTreeSet::new();
		for (path, access) in &trace.access_map {
			let Ok(name) = path.strip_prefix(place) else {
				continue;
			};
			match access {
				Access::Absent if self.is_held_by_the_worktree_alone(name) => {
					let _: bool = wanted_set.insert(name.to_path_buf());
				}
				Access::List => wanted_set.extend(self.beside(name)),
				Access::Absent | Access::Read | Access::Stat => {}
			}
		}
		wanted_set.retain(|name| {
			fs::symlink_metadata(place.join(name)).is_err()
				&& fs::metadata(self.worktree.join(name))
					.is_ok_and(|metadata| metadata.len() <= LARGEST_SIZE)
		});
		wanted_set
	}
}

pub(crate) fn is_made_before(path: &Path) -> bool {
	path.file_name()
		.is_some_and(|name| MADE_LIST.iter().any(|made| name == OsStr::new(made)))
}

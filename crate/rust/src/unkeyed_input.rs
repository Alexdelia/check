use std::collections::BTreeSet;
use std::fmt::{self, Debug, Formatter};
use std::fs;
use std::path::{Path, PathBuf};

use tree::{EntryKind, Tree};

use crate::compiled_source::normal;
use crate::unit_folder::is_immutable;

const MADE_LIST: [&str; 2] = [".git", "target"];
const PATH_LIMIT: usize = 5;

pub struct KeyedPlace<'run> {
	pub input: &'run dyn Fn(&Path) -> bool,
	pub outside_list: &'run [PathBuf],
	pub root: &'run Path,
	pub tree: &'run Tree,
}

impl KeyedPlace<'_> {
	fn holds(&self, path: &Path) -> bool {
		path.strip_prefix(self.root).map_or_else(
			|_| self.is_in_outside_package(path),
			|inside| self.lists(inside) || self.is_in_outside_package(path),
		)
	}

	fn is_in_outside_package(&self, path: &Path) -> bool {
		self.outside_list.iter().any(|outside| {
			let folder = normal(&self.root.join(outside));
			let real = fs::canonicalize(&folder).unwrap_or_else(|_| folder.clone());
			[folder, real].iter().any(|place| {
				path.strip_prefix(place)
					.is_ok_and(|inside| MADE_LIST.iter().all(|made| !inside.starts_with(made)))
			})
		})
	}

	fn is_known(&self, path: &Path) -> bool {
		let is_told = |place: &Path| is_immutable(place) || self.holds(place);
		is_told(path) || fs::canonicalize(path).is_ok_and(|real| is_told(&real))
	}

	fn lists(&self, inside: &Path) -> bool {
		let is_file = self
			.tree
			.get(inside)
			.is_some_and(|entry| entry.kind.is_regular());
		if is_file {
			return (self.input)(inside);
		}
		inside.ancestors().skip(1).any(|folder| {
			self.tree.get(folder).is_some_and(|entry| {
				matches!(entry.kind, EntryKind::Submodule | EntryKind::Symlink)
			}) && (self.input)(folder)
		})
	}

	#[must_use]
	pub fn unkeyed_input_list(&self, compiled_set: &BTreeSet<PathBuf>) -> Vec<PathBuf> {
		compiled_set
			.iter()
			.filter(|path| path.is_file() && !self.is_known(path))
			.map(|path| path.strip_prefix(self.root).unwrap_or(path).to_path_buf())
			.collect::<BTreeSet<_>>()
			.into_iter()
			.take(PATH_LIMIT)
			.collect()
	}
}

impl Debug for KeyedPlace<'_> {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("KeyedPlace")
			.field("outside_list", &self.outside_list)
			.field("root", &self.root)
			.finish_non_exhaustive()
	}
}

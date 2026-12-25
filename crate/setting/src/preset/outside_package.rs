use std::collections::BTreeSet;
use std::iter;
use std::path::{Component, Path, PathBuf};

use toml::Table;

use crate::PresetInput;
use crate::manifest::{
	MANIFEST, excludes, outside_list as outside_path_list, outside_member_list, path_list,
	workspace, workspace_pointer,
};
use crate::preset::cargo_reach::reached_manifest_list;
use crate::project_view::ProjectView;
use crate::relative_path::climbed;

const LONGEST_CLIMB: usize = 32;

struct OutsideSearch<'search, 'project> {
	found: BTreeSet<PathBuf>,
	pending: Vec<PathBuf>,
	project: &'search ProjectView<'project>,
	seen: BTreeSet<PathBuf>,
}

impl OutsideSearch<'_, '_> {
	fn add(&mut self, manifest: &Table, directory: &Path) {
		let member_list = if is_outside(directory) {
			Vec::new()
		} else {
			outside_member_list(manifest, directory)
		};
		for path in outside_path_list(manifest, directory)
			.into_iter()
			.chain(member_list)
		{
			self.pending.push(path.clone());
			let _: bool = self.found.insert(path);
		}
		let unlisted_list = path_list(manifest, directory)
			.into_iter()
			.filter(|path| !self.project.lists_manifest(path));
		self.pending.extend(unlisted_list);
		self.add_workspace(manifest, directory);
	}

	fn add_workspace(&mut self, manifest: &Table, directory: &Path) {
		if workspace(manifest).is_some() {
			return;
		}
		if let Some(pointer) = workspace_pointer(manifest) {
			let root = climbed(directory, Path::new(pointer));
			let _: bool = self.add_workspace_root(&root, directory);
			return;
		}
		let mut passed_list = Vec::new();
		for ancestor in ancestor_list(directory) {
			passed_list.push(ancestor.clone());
			let is_root = self
				.project
				.any_manifest(&ancestor)
				.is_some_and(|found| holds_member(&found, &ancestor, directory));
			if is_root {
				for passed in &passed_list {
					let _: bool = self.add_workspace_root(passed, directory);
				}
				return;
			}
		}
	}

	fn add_workspace_root(&mut self, root: &Path, member: &Path) -> bool {
		if !is_outside(root) || member == root {
			return false;
		}
		self.pending.push(root.to_path_buf());
		self.found.insert(root.join(MANIFEST))
	}

	fn follow(&mut self) {
		while let Some(directory) = self.pending.pop() {
			if self.seen.insert(directory.clone())
				&& let Some(manifest) = self.project.any_manifest(&directory)
			{
				self.add(&manifest, &directory);
			}
		}
	}
}

pub(super) fn outside_list(input: &PresetInput<'_>) -> Vec<PathBuf> {
	let mut search = OutsideSearch {
		found: BTreeSet::new(),
		pending: Vec::new(),
		project: input.project,
		seen: BTreeSet::new(),
	};
	for (directory, manifest) in reached_manifest_list(input) {
		search.add(manifest, directory);
	}
	search.follow();
	search.found.into_iter().collect()
}

fn ancestor_list(directory: &Path) -> impl Iterator<Item = PathBuf> {
	iter::successors(Some(directory.to_path_buf()), |folder| {
		Some(climbed(folder, Path::new("..")))
	})
	.skip(1)
	.take(LONGEST_CLIMB)
}

fn holds_member(manifest: &Table, root: &Path, member: &Path) -> bool {
	workspace(manifest).is_some_and(|table| !excludes(table, root, member))
}

fn is_outside(path: &Path) -> bool {
	path.is_absolute() || path.components().next() == Some(Component::ParentDir)
}

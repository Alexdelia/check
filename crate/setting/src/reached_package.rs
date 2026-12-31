use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use source::SourceTree as _;
use toml::Table;

use crate::listed_source::ListedSource;
use crate::manifest::{dependency_path_list, is_left_out, workspace, workspace_pointer};
use crate::package_edition::Declared;
use crate::project_view::ProjectView;
use crate::relative_path::resolved;
use crate::workspace_member::member_list;

#[derive(Clone, Debug, Default)]
pub(crate) struct ReachedPackage {
	pub edition_map: BTreeMap<PathBuf, Option<String>>,
	pub unreadable_set: BTreeSet<PathBuf>,
}

struct PackageWalk<'walk, 'project> {
	manifest_map: &'walk BTreeMap<PathBuf, Table>,
	project: &'walk ProjectView<'project>,
	reached: ReachedPackage,
	root_set: BTreeSet<PathBuf>,
	seen_set: BTreeSet<PathBuf>,
	tree: &'walk ListedSource<'walk, 'project>,
	waiting_list: Vec<PathBuf>,
}

impl PackageWalk<'_, '_> {
	fn add(&mut self, folder: PathBuf) {
		let Some(manifest) = self.manifest_map.get(&folder) else {
			if self.tree.holds_manifest(&folder) {
				let _: bool = self.reached.unreadable_set.insert(folder);
			}
			return;
		};
		let root = self.root(&folder, manifest);
		let root_manifest = self.manifest_map.get(&root);
		let edition = match Declared::read(manifest) {
			Declared::Edition(edition) => Some(edition),
			Declared::Inherited => Declared::inherited(root_manifest.into_iter(), self.project),
			Declared::Missing => {
				self.add_member_list(&root, root_manifest);
				return;
			}
		};
		let dependency_list = dependency_path_list(manifest, &folder, root_manifest, &root);
		self.waiting_list.extend(
			dependency_list
				.into_iter()
				.map(|path| self.tree.real_path(&path)),
		);
		drop(self.reached.edition_map.insert(folder, edition));
		self.add_member_list(&root, root_manifest);
	}

	fn add_member_list(&mut self, root: &Path, manifest: Option<&Table>) {
		if !self.root_set.insert(root.to_path_buf()) {
			return;
		}
		self.waiting_list.push(root.to_path_buf());
		if let Some(table) = manifest.and_then(workspace) {
			self.waiting_list
				.extend(member_list(table, root, self.tree, self.manifest_map));
		}
	}

	fn root(&self, folder: &Path, manifest: &Table) -> PathBuf {
		if workspace(manifest).is_some() {
			return folder.to_path_buf();
		}
		folder
			.ancestors()
			.filter_map(|above| Some((above, self.manifest_map.get(above)?)))
			.find_map(|(above, found)| match workspace(found) {
				Some(table) => (!is_left_out(table, above, folder)).then(|| above.to_path_buf()),
				None => resolved(above, Path::new(workspace_pointer(found)?))
					.map(|path| self.tree.real_path(&path)),
			})
			.unwrap_or_else(|| folder.to_path_buf())
	}
}

pub(crate) fn reached_package(
	start_list: Vec<PathBuf>,
	project: &ProjectView<'_>,
	tree: &ListedSource<'_, '_>,
	manifest_map: &BTreeMap<PathBuf, Table>,
) -> ReachedPackage {
	let mut walk = PackageWalk {
		manifest_map,
		project,
		reached: ReachedPackage::default(),
		root_set: BTreeSet::new(),
		seen_set: BTreeSet::new(),
		tree,
		waiting_list: start_list,
	};
	while let Some(folder) = walk.waiting_list.pop() {
		if walk.seen_set.insert(folder.clone()) {
			walk.add(folder);
		}
	}
	walk.reached
}

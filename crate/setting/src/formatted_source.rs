use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use source::reached_module;

use crate::listed_source::ListedSource;
use crate::manifest::MANIFEST;
use crate::package_target::{Package, target_set};
use crate::project_view::ProjectView;
use crate::reached_package::reached_package;

pub(crate) type FormattedSource = BTreeMap<PathBuf, Option<String>>;

struct SourceSearch<'search, 'project> {
	found: FormattedSource,
	tree: &'search ListedSource<'search, 'project>,
}

impl SourceSearch<'_, '_> {
	fn add_each<I>(&mut self, path_iterator: I, edition: Option<&String>)
	where
		I: IntoIterator<Item = PathBuf>,
	{
		for path in path_iterator {
			let known = self.found.entry(path).or_default();
			*known = known.take().max(edition.cloned());
		}
	}

	fn add_package(&mut self, folder: &Path, edition: Option<&String>) {
		self.add_each(own_file_list(folder, self.tree), edition);
	}

	fn add_reached(&mut self, root_set: &BTreeSet<PathBuf>, edition: Option<&String>) {
		let reached = reached_module(root_set.iter().map(PathBuf::as_path), self.tree);
		self.add_each(reached.path_set, edition);
		let refused_set: BTreeSet<&Path> = reached
			.refusing_set
			.iter()
			.map(|path| nearest_package(path, self.tree))
			.collect();
		for folder in refused_set {
			self.add_package(folder, edition);
		}
	}
}

pub(crate) fn formatted_source(
	project: &ProjectView<'_>,
	directory: &Path,
) -> Option<FormattedSource> {
	let tree = ListedSource::new(project)?;
	let manifest_map = project.listed_manifest_map()?;
	let start_list = start_list(directory, &tree);
	let reached = reached_package(start_list, project, &tree, manifest_map);
	if reached.edition_map.is_empty() && reached.unreadable_set.is_empty() {
		return None;
	}
	let mut search = SourceSearch {
		found: FormattedSource::new(),
		tree: &tree,
	};
	let mut root_map: BTreeMap<Option<String>, BTreeSet<PathBuf>> = BTreeMap::new();
	for (folder, edition) in &reached.edition_map {
		let Some(manifest) = manifest_map.get(folder) else {
			continue;
		};
		let package = Package {
			edition: edition.as_deref(),
			folder,
			manifest,
		};
		let found = target_set(&package, &tree);
		if found.is_refused {
			search.add_package(folder, edition.as_ref());
		}
		for target in found.target_list {
			let _: bool = root_map
				.entry(target.edition)
				.or_default()
				.insert(target.path);
		}
	}
	for (edition, root_set) in &root_map {
		search.add_reached(root_set, edition.as_ref());
	}
	for folder in &reached.unreadable_set {
		search.add_package(folder, None);
	}
	Some(search.found)
}

fn nearest_package<'path>(path: &'path Path, tree: &ListedSource<'_, '_>) -> &'path Path {
	path.ancestors()
		.skip(1)
		.find(|folder| tree.holds_manifest(folder))
		.unwrap_or_else(|| Path::new(""))
}

fn own_file_list(folder: &Path, tree: &ListedSource<'_, '_>) -> Vec<PathBuf> {
	tree.rust_file_list(folder)
		.filter(|path| nearest_package(path, tree) == folder)
		.map(Path::to_path_buf)
		.collect()
}

fn start_list(directory: &Path, tree: &ListedSource<'_, '_>) -> Vec<PathBuf> {
	if let Some(nearest) = directory
		.ancestors()
		.find(|folder| tree.holds_manifest(folder))
	{
		return vec![nearest.to_path_buf()];
	}
	let mut found_list: Vec<PathBuf> = Vec::new();
	for folder in tree
		.below(directory)
		.filter(|path| path.ends_with(MANIFEST))
		.filter_map(Path::parent)
	{
		found_list.retain(|known| !known.starts_with(folder));
		if !found_list.iter().any(|known| folder.starts_with(known)) {
			found_list.push(folder.to_path_buf());
		}
	}
	found_list
}

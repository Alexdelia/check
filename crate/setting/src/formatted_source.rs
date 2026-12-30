use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use source::module_file_set;

use crate::listed_source::ListedSource;
use crate::manifest::MANIFEST;
use crate::package_target::{Package, target_set};
use crate::project_view::ProjectView;
use crate::reached_package::reached_package;

pub(crate) type FormattedSource = BTreeMap<PathBuf, Option<String>>;

pub(crate) fn formatted_source(
	project: &ProjectView<'_>,
	directory: &Path,
) -> Option<FormattedSource> {
	let tree = ListedSource::new(project)?;
	let manifest_map = project.listed_manifest_map()?;
	let start_list = start_list(directory, &tree);
	let reached = reached_package(start_list, project, &tree, manifest_map);
	let mut source_map = FormattedSource::new();
	let mut root_map: BTreeMap<Option<String>, BTreeSet<PathBuf>> = BTreeMap::new();
	let mut add_each = |path_list: Vec<PathBuf>, edition: Option<&String>| {
		for path in path_list {
			let known = source_map.entry(path).or_default();
			*known = known.take().max(edition.cloned());
		}
	};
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
			add_each(own_file_list(folder, &tree), edition.as_ref());
		}
		for target in found.target_list {
			let _: bool = root_map
				.entry(target.edition)
				.or_default()
				.insert(target.path);
		}
	}
	for (edition, root_set) in &root_map {
		let root_list = root_set.iter().map(PathBuf::as_path);
		add_each(
			module_file_set(root_list, &tree).into_iter().collect(),
			edition.as_ref(),
		);
	}
	for folder in &reached.unreadable_set {
		add_each(own_file_list(folder, &tree), None);
	}
	(!source_map.is_empty()).then_some(source_map)
}

fn nearest_package<'path>(path: &'path Path, tree: &ListedSource<'_, '_>) -> Option<&'path Path> {
	path.ancestors()
		.skip(1)
		.find(|folder| tree.holds_manifest(folder))
}

fn own_file_list(folder: &Path, tree: &ListedSource<'_, '_>) -> Vec<PathBuf> {
	tree.rust_file_list(folder)
		.filter(|path| nearest_package(path, tree) == Some(folder))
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

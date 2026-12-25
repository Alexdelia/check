use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::manifest::{excludes, holds_workspace, path_list, workspace};
use crate::project_view::ProjectView;
use crate::{PresetInput, PresetReach};

pub(super) fn cargo_reach(input: &PresetInput<'_>) -> PresetReach {
	PresetReach {
		directory_list: directory_list(input.project, input.directory),
		named: true,
		neighbour: false,
	}
}

fn directory_list(project: &ProjectView<'_>, directory: &Path) -> Option<Vec<PathBuf>> {
	if directory.as_os_str().is_empty() {
		return None;
	}
	let base = workspace_root(project, directory);
	if base.as_os_str().is_empty() {
		return None;
	}
	let mut found = vec![base.clone()];
	let mut pending = manifest_directory_list(project, &base);
	let mut seen: BTreeSet<PathBuf> = pending.iter().cloned().collect();
	while let Some(current) = pending.pop() {
		let Some(manifest) = project.manifest(&current) else {
			continue;
		};
		for path in path_list(&manifest, &current) {
			if path.as_os_str().is_empty() {
				return None;
			}
			if !found.iter().any(|known| path.starts_with(known)) {
				found.push(path.clone());
				pending.extend(manifest_directory_list(project, &path));
			}
			if seen.insert(path.clone()) {
				pending.push(path);
			}
		}
	}
	Some(found)
}

fn manifest_directory_list(project: &ProjectView<'_>, base: &Path) -> Vec<PathBuf> {
	project
		.listed_manifest_map()
		.into_iter()
		.flat_map(|manifest_map| manifest_map.keys())
		.filter(|directory| directory.starts_with(base))
		.cloned()
		.chain([base.to_path_buf()])
		.collect()
}

fn workspace_root(project: &ProjectView<'_>, directory: &Path) -> PathBuf {
	let manifest_list: Vec<_> = directory
		.ancestors()
		.filter_map(|ancestor| Some((ancestor, project.manifest(ancestor)?)))
		.collect();
	let package = manifest_list
		.first()
		.map_or(directory, |(nearest, _)| *nearest);
	manifest_list
		.iter()
		.find(|(ancestor, manifest)| {
			holds_workspace(manifest)
				&& workspace(manifest).is_none_or(|table| !excludes(table, ancestor, package))
		})
		.map_or(package, |(ancestor, _)| *ancestor)
		.to_path_buf()
}

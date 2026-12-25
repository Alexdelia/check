use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::cargo_unit::hides_what_a_build_reads;
use crate::manifest::{self, excludes, holds_workspace, path_list, workspace};
use crate::preset::cargo::INPUT;
use crate::project_view::{NameScope, ProjectView};
use crate::{PresetInput, PresetReach};

pub(super) fn build_reach(input: &PresetInput<'_>) -> PresetReach {
	let directory_list = directory_list(input.project, input.directory);
	let whole = hides_what_a_build_reads(input.project, |directory| {
		is_reached(directory_list.as_deref(), directory)
	});
	cargo_reach(directory_list, whole)
}

fn cargo_reach(directory_list: Option<Vec<PathBuf>>, whole: bool) -> PresetReach {
	PresetReach {
		named: directory_list.is_some() || !whole,
		directory_list,
		whole,
		..PresetReach::default()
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

pub(super) fn example_reach(input: &PresetInput<'_>) -> PresetReach {
	let reach = build_reach(input);
	if reach.whole
		|| !input
			.project
			.source_scan(NameScope::LeftOut(INPUT.exclude))
			.walks_in_example
	{
		return reach;
	}
	cargo_reach(reach.directory_list, true)
}

fn is_reached(directory_list: Option<&[PathBuf]>, directory: &Path) -> bool {
	directory_list.is_none_or(|found| found.iter().any(|reached| directory.starts_with(reached)))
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

pub(super) fn outside_list(input: &PresetInput<'_>) -> Vec<PathBuf> {
	let directory_list = directory_list(input.project, input.directory);
	let found: BTreeSet<PathBuf> = input
		.project
		.listed_manifest_map()
		.into_iter()
		.flatten()
		.filter(|(directory, _)| is_reached(directory_list.as_deref(), directory))
		.flat_map(|(directory, manifest)| manifest::outside_list(manifest, directory))
		.collect();
	found.into_iter().collect()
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

pub(super) fn test_reach(input: &PresetInput<'_>) -> PresetReach {
	cargo_reach(directory_list(input.project, input.directory), true)
}

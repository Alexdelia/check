use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use toml::Table;

use crate::cargo_unit::hides_what_a_build_reads;
use crate::manifest::{excludes, holds_workspace, path_list, workspace};
use crate::preset::cargo::INPUT;
use crate::project_view::{NameScope, ProjectView};
use crate::source_sign::SourceSign;
use crate::{PresetInput, PresetReach};

pub(super) fn build_reach(input: &PresetInput<'_>) -> PresetReach {
	signed_reach(input, |sign_list| {
		sign_list.iter().any(|sign| sign.hides_inclusion)
	})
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
		let Some(manifest) = project.any_manifest(&current) else {
			continue;
		};
		for path in path_list(&manifest, &current) {
			if path.as_os_str().is_empty() {
				return None;
			}
			if !found.iter().any(|known| path.starts_with(known)) {
				found.extend(unlisted_entry(project, &path));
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
	signed_reach(input, |sign_list| {
		let holds = |is_wanted: fn(&SourceSign) -> bool| sign_list.iter().any(is_wanted);
		holds(|sign| sign.hides_inclusion)
			|| (holds(|sign| sign.holds_example) && holds(|sign| sign.hides_access))
	})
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

pub(super) fn reached_manifest_list<'input>(
	input: &PresetInput<'input>,
) -> Vec<(&'input PathBuf, &'input Table)> {
	let directory_list = directory_list(input.project, input.directory);
	input
		.project
		.listed_manifest_map()
		.into_iter()
		.flatten()
		.filter(|(directory, _)| is_reached(directory_list.as_deref(), directory))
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

pub(super) fn test_reach(input: &PresetInput<'_>) -> PresetReach {
	cargo_reach(directory_list(input.project, input.directory), true)
}

fn signed_reach(input: &PresetInput<'_>, hides: impl Fn(&[SourceSign]) -> bool) -> PresetReach {
	let directory_list = directory_list(input.project, input.directory);
	let is_reached = |path: &Path| is_reached(directory_list.as_deref(), path);
	let whole = hides_what_a_build_reads(input.project, is_reached) || {
		let scan = input.project.source_scan(NameScope::LeftOut(INPUT.exclude));
		let sign_list: Vec<SourceSign> = scan
			.sign_list
			.iter()
			.filter(|(source, _)| is_reached(source))
			.map(|(_, sign)| *sign)
			.collect();
		hides(&sign_list)
	};
	cargo_reach(directory_list, whole)
}

fn unlisted_entry(project: &ProjectView<'_>, directory: &Path) -> Option<PathBuf> {
	if !project.is_listed() || project.lists_manifest(directory) {
		return None;
	}
	let holds_nothing = |folder: &Path| {
		project
			.path_list()
			.iter()
			.all(|path| *path == folder || !path.starts_with(folder))
	};
	let mut ancestor_list: Vec<&Path> = directory.ancestors().collect();
	ancestor_list.reverse();
	ancestor_list
		.into_iter()
		.find(|folder| holds_nothing(folder))
		.map(Path::to_path_buf)
}

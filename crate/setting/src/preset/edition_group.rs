use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use toml::Table;

use crate::PresetInput;
use crate::formatted_source::FormattedSource;
use crate::manifest::path_list;
use crate::package_edition::Declared;
use crate::project_view::ProjectView;

pub(super) type EditionMap = BTreeMap<PathBuf, String>;

pub(super) fn edition_map(input: &PresetInput<'_>) -> EditionMap {
	input.project.listed_manifest_map().map_or_else(
		|| {
			edition_of(
				&walked_manifest_map(input.project, input.directory),
				input.project,
			)
		},
		|manifest_map| edition_of(manifest_map, input.project),
	)
}

fn edition_of(manifest_map: &BTreeMap<PathBuf, Table>, project: &ProjectView<'_>) -> EditionMap {
	manifest_map
		.iter()
		.filter_map(|(directory, manifest)| {
			let edition = match Declared::read(manifest) {
				Declared::Edition(edition) => edition,
				Declared::Inherited => Declared::inherited(
					directory
						.ancestors()
						.filter_map(|ancestor| manifest_map.get(ancestor)),
					project,
				)?,
				Declared::Missing => return None,
			};
			Some((directory.clone(), edition))
		})
		.collect()
}

pub(super) fn group_map(edition_map: &EditionMap, default: Option<&str>) -> EditionMap {
	edition_map
		.iter()
		.filter(|&(directory, edition)| {
			let above = directory
				.ancestors()
				.skip(1)
				.find_map(|ancestor| edition_map.get(ancestor))
				.map(String::as_str)
				.or(default);
			above != Some(edition)
		})
		.map(|(directory, edition)| (directory.clone(), edition.clone()))
		.collect()
}

pub(super) fn own_group_map(
	formatted: &FormattedSource,
	group_map: &EditionMap,
	default: Option<&str>,
) -> EditionMap {
	formatted
		.iter()
		.filter_map(|(path, edition)| Some((path, edition.as_ref()?)))
		.filter(|&(path, edition)| {
			let given = path
				.ancestors()
				.find_map(|folder| group_map.get(folder))
				.map(String::as_str)
				.or(default);
			given != Some(edition)
		})
		.map(|(path, edition)| (path.clone(), edition.clone()))
		.collect()
}

fn walked_manifest_map(project: &ProjectView<'_>, directory: &Path) -> BTreeMap<PathBuf, Table> {
	let mut pending: Vec<PathBuf> = directory.ancestors().map(Path::to_path_buf).collect();
	let mut seen: BTreeSet<PathBuf> = pending.iter().cloned().collect();
	let mut manifest_map = BTreeMap::new();
	while let Some(current) = pending.pop() {
		let Some(manifest) = project.manifest(&current) else {
			continue;
		};
		pending.extend(
			path_list(&manifest, &current)
				.into_iter()
				.filter(|path| seen.insert(path.clone())),
		);
		drop(manifest_map.insert(current, manifest));
	}
	manifest_map
}

use std::path::{Path, PathBuf};

use crate::glob_text::literal_glob;
use crate::named_path::NamedPath;
use crate::project_view::ProjectView;
use crate::{PresetFile, PresetReach};

const EVERY_FILE: &str = "**";
const FLAKE_LOCK: &str = "flake.lock";

pub(crate) fn include_list(file: PresetFile, reach: &PresetReach) -> Vec<String> {
	reach.directory_list.as_ref().map_or_else(
		|| file.include.iter().map(|&text| text.to_owned()).collect(),
		|directory_list| {
			directory_list
				.iter()
				.map(PathBuf::as_path)
				.chain([Path::new(FLAKE_LOCK)])
				.filter_map(literal_glob)
				.collect()
		},
	)
}

pub(crate) fn named_glob_list(
	file: PresetFile,
	project: &ProjectView<'_>,
	reach: &PresetReach,
) -> Vec<String> {
	if !reach.named {
		return Vec::new();
	}
	let mut glob_list: Vec<String> = project
		.named_list(file.exclude)
		.iter()
		.filter(|named| concerns(named, reach))
		.filter_map(|named| literal_glob(&named.target))
		.collect();
	glob_list.sort_unstable();
	glob_list.dedup();
	glob_list
}

pub(crate) fn reads_every_file(file: PresetFile) -> bool {
	file.exclude.is_empty() && file.include.contains(&EVERY_FILE)
}

fn concerns(named: &NamedPath, reach: &PresetReach) -> bool {
	covers(reach, &named.source) && (!named.by_name || covers(reach, &named.target))
}

fn covers(reach: &PresetReach, path: &Path) -> bool {
	reach.directory_list.as_ref().is_none_or(|directory_list| {
		directory_list
			.iter()
			.any(|directory| path.starts_with(directory))
	})
}

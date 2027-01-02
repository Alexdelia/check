use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::manifest::package;
use crate::preset::nearest_config::NearestConfig;
use crate::preset::tool_argv::config_path_list;
use crate::relative_path::resolved;
use crate::{PresetInput, PresetReach};

const CONFIG: &[&str] = &["deny.toml", ".deny.toml", ".cargo/deny.toml"];
const FILE_KEY: &str = "license-file";

pub(super) fn deny_reach(input: &PresetInput<'_>) -> PresetReach {
	let reads_whole = NearestConfig::used(input, CONFIG).is_some_and(|config| {
		config
			.table()
			.map_or(true, |table| judges_the_workspace(&table))
	});
	if reads_whole {
		PresetReach::every_file()
	} else {
		PresetReach::default()
	}
}

pub(super) fn license_path_list(input: &PresetInput<'_>) -> Vec<PathBuf> {
	let clarified_list = NearestConfig::used(input, CONFIG)
		.and_then(|config| config.table().ok())
		.map_or_default(|table| clarified_name_list(&table));
	let no_manifest = Table::new();
	let manifest_list = input
		.project
		.listed_manifest_map()
		.into_iter()
		.flatten()
		.map(|(folder, manifest)| (folder.as_path(), manifest))
		.chain([(input.directory, &no_manifest)]);
	let mut found = config_path_list(input);
	for (folder, manifest) in manifest_list {
		let named_list = manifest_name_list(manifest)
			.into_iter()
			.chain(clarified_list.iter().map(String::as_str));
		for name in named_list {
			let path = resolved(folder, Path::new(name)).unwrap_or_else(|| folder.join(name));
			if !found.contains(&path) && exists(input, &path) {
				found.push(path);
			}
		}
	}
	found
}

fn clarified_name_list(config: &Table) -> Vec<String> {
	let part_list = |holder: Option<&Value>, key: &str| -> Vec<Value> {
		holder
			.and_then(|value| value.get(key)?.as_array())
			.cloned()
			.unwrap_or_default()
	};
	part_list(config.get("licenses"), "clarify")
		.iter()
		.flat_map(|clarify| part_list(Some(clarify), "license-files"))
		.filter_map(|file| Some(file.get("path")?.as_str()?.to_owned()))
		.collect()
}

fn exists(input: &PresetInput<'_>, path: &Path) -> bool {
	input.project.path_list().contains(&path) || (input.read)(path).is_some()
}

fn judges_the_workspace(config: &Table) -> bool {
	config
		.get("bans")
		.and_then(|bans| bans.get("build")?.get("include-workspace"))
		.is_some_and(|value| value.as_bool() != Some(false))
}

fn manifest_name_list(manifest: &Table) -> Vec<&str> {
	let shared = manifest.get("workspace");
	[
		package(manifest),
		shared.and_then(|workspace| workspace.get("package")),
	]
	.into_iter()
	.flatten()
	.filter_map(|known| known.get(FILE_KEY)?.as_str())
	.collect()
}

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

use crate::folder_copy::entry_list;
use crate::unit::unit_place::{Layout, UnitPlace, whole_file_list};
use crate::unit_folder::{BUILD_FOLDER, is_unit_name};

const FINGERPRINT: &str = "fingerprint";
const HASH_SIZE: usize = 16;
const OLD_FINGERPRINT: &str = ".fingerprint";
const OLD_OUTPUT_LIST: [&str; 2] = ["deps", "examples"];

type OutputMap = BTreeMap<String, Vec<PathBuf>>;

pub(super) fn unit_listing(target_dir: &Path) -> io::Result<Vec<UnitPlace>> {
	let mut unit_list = Vec::new();
	for profile in profile_list(target_dir)? {
		unit_list.extend(new_unit_list(&profile));
		unit_list.extend(old_unit_list(&profile));
	}
	Ok(unit_list)
}

fn hash_in(name: &str) -> Option<&str> {
	name.split(['-', '.'])
		.rfind(|part| part.len() == HASH_SIZE && is_unit_name(part))
}

fn is_profile(folder: &Path) -> bool {
	[BUILD_FOLDER, OLD_FINGERPRINT]
		.iter()
		.any(|name| folder.join(name).is_dir())
}

fn new_unit_list(profile: &Path) -> Vec<UnitPlace> {
	folder_list(&profile.join(BUILD_FOLDER))
		.iter()
		.flat_map(|package| folder_list(package))
		.filter_map(|unit| {
			let hash = text(&unit);
			let fingerprint = unit.join(FINGERPRINT);
			(is_unit_name(&hash) && fingerprint.is_dir()).then(|| UnitPlace {
				hash,
				layout: Layout::New,
				output_list: whole_file_list(&unit)
					.into_iter()
					.filter(|path| !path.starts_with(&fingerprint))
					.collect(),
				package: unit.parent().map_or_else(String::new, text),
				fingerprint,
				own_folder: unit,
			})
		})
		.collect()
}

fn old_output_map(profile: &Path) -> OutputMap {
	let mut output_map = OutputMap::new();
	for folder in OLD_OUTPUT_LIST {
		for path in entry_list(&profile.join(folder)).unwrap_or_default() {
			let name = text(&path);
			if let Some(hash) = hash_in(&name) {
				let file_list = if path.is_dir() {
					whole_file_list(&path)
				} else {
					vec![path]
				};
				output_map
					.entry(hash.to_owned())
					.or_default()
					.extend(file_list);
			}
		}
	}
	output_map
}

fn old_unit_list(profile: &Path) -> Vec<UnitPlace> {
	let output_map = old_output_map(profile);
	folder_list(&profile.join(OLD_FINGERPRINT))
		.into_iter()
		.filter_map(|fingerprint| {
			let name = text(&fingerprint);
			let (package, hash) = name.rsplit_once('-')?;
			if !is_unit_name(hash) {
				return None;
			}
			let own_folder = profile.join(BUILD_FOLDER).join(&name);
			let mut output_list = output_map.get(hash).cloned().unwrap_or_default();
			output_list.extend(whole_file_list(&own_folder));
			Some(UnitPlace {
				hash: hash.to_owned(),
				layout: Layout::Old,
				output_list,
				own_folder,
				package: package.to_owned(),
				fingerprint,
			})
		})
		.collect()
}

fn folder_list(folder: &Path) -> Vec<PathBuf> {
	entry_list(folder)
		.unwrap_or_default()
		.into_iter()
		.filter(|path| path.is_dir())
		.collect()
}

fn profile_list(target_dir: &Path) -> io::Result<Vec<PathBuf>> {
	if !target_dir.is_dir() {
		return Ok(Vec::new());
	}
	let (mut profile_list, other_list): (Vec<PathBuf>, Vec<PathBuf>) = entry_list(target_dir)?
		.into_iter()
		.filter(|path| path.is_dir())
		.partition(|path| is_profile(path));
	profile_list.extend(
		other_list
			.iter()
			.flat_map(|path| folder_list(path))
			.filter(|path| is_profile(path)),
	);
	Ok(profile_list)
}

fn text(path: impl AsRef<Path>) -> String {
	path.as_ref()
		.file_name()
		.unwrap_or_default()
		.to_string_lossy()
		.into_owned()
}

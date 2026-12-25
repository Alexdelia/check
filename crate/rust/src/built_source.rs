use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::cargo_clean::profile_folder_list;
use crate::compiled_source::{GIT_FOLDER, instruction_list, normal};
use crate::dependency_file::listed_source_list;
use crate::folder_copy::entry_list;
use crate::unit_folder::{BUILD_FOLDER, is_immutable};

const DEPENDENCY_EXTENSION: &str = "d";
const MANIFEST: &str = "Cargo.toml";
const OLD_UNIT_FOLDER: &str = "deps";
const OUTPUT_FOLDER: &str = "out";
const UNIT_SEPARATOR: char = '-';

#[derive(Clone, Copy, Debug)]
pub struct BuiltSource<'run> {
	pub base_list: &'run [PathBuf],
	pub package_list: &'run [PathBuf],
	pub root: &'run Path,
	pub target_dir: &'run Path,
}

impl BuiltSource<'_> {
	fn listed(&self, folder: &Path) -> Vec<PathBuf> {
		entry_list(folder)
			.unwrap_or_default()
			.iter()
			.filter(|path| path.extension() == Some(OsStr::new(DEPENDENCY_EXTENSION)))
			.filter_map(|path| fs::read(path).ok())
			.flat_map(|content| listed_source_list(&content))
			.filter(|source| !is_immutable(Path::new(source)))
			.flat_map(|source| {
				placed(
					Path::new(&source),
					self.base_list.iter().map(|base| self.root.join(base)),
				)
			})
			.collect()
	}

	fn package_folder_list(&self, name: &str) -> Vec<PathBuf> {
		let line = format!("name = \"{name}\"");
		self.package_list
			.iter()
			.map(|folder| self.root.join(folder))
			.filter(|folder| {
				fs::read_to_string(folder.join(MANIFEST))
					.is_ok_and(|text| text.lines().any(|found| found.trim() == line))
			})
			.collect()
	}

	pub fn read(&self) -> io::Result<BTreeSet<PathBuf>> {
		let mut found = BTreeSet::new();
		for profile in profile_folder_list(self.target_dir)? {
			found.extend(self.listed(&profile.path.join(OLD_UNIT_FOLDER)));
			for package in entry_list(&profile.path.join(BUILD_FOLDER)).unwrap_or_default() {
				let name = package.file_name().unwrap_or_default().to_string_lossy();
				let old_name = name
					.rsplit_once(UNIT_SEPARATOR)
					.map_or(&*name, |(before, _)| before);
				found.extend(self.watched(&package, old_name));
				for unit in entry_list(&package).unwrap_or_default() {
					found.extend(self.listed(&unit.join(OUTPUT_FOLDER)));
					found.extend(self.watched(&unit, &name));
				}
			}
		}
		found.retain(|path| !path.starts_with(self.target_dir));
		Ok(found)
	}

	fn watched(&self, run: &Path, package: &str) -> Vec<PathBuf> {
		let watched_list = instruction_list(run);
		if watched_list.is_empty() {
			return Vec::new();
		}
		let folder_list = self.package_folder_list(package);
		watched_list
			.iter()
			.filter(|watched| !is_in_git(watched))
			.flat_map(|watched| placed(Path::new(watched), folder_list.iter().cloned()))
			.collect()
	}
}

fn placed(source: &Path, folder_list: impl Iterator<Item = PathBuf>) -> Vec<PathBuf> {
	if source.is_absolute() {
		return vec![normal(source)];
	}
	let candidate_list: Vec<PathBuf> = folder_list
		.map(|folder| normal(&folder.join(source)))
		.collect();
	candidate_list
		.iter()
		.find(|path| path.exists())
		.map(|path| vec![path.clone()])
		.unwrap_or(candidate_list)
}

fn is_in_git(watched: &str) -> bool {
	Path::new(watched)
		.components()
		.any(|part| part.as_os_str() == GIT_FOLDER)
}

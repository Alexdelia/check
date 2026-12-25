use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::built_unit::BuiltUnitSet;
use crate::cargo_clean::profile_folder_list;
use crate::compiled_source::{GIT_FOLDER, instruction_list, instruction_text, normal};
use crate::dependency_file::listed_source_list;
use crate::folder_copy::entry_list;
use crate::script_run::{ScriptRun, is_silent};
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
	pub unit_set: Option<&'run BuiltUnitSet>,
}

impl BuiltSource<'_> {
	fn listed(&self, folder: &Path) -> Vec<PathBuf> {
		entry_list(folder)
			.unwrap_or_default()
			.iter()
			.filter(|path| path.extension() == Some(OsStr::new(DEPENDENCY_EXTENSION)))
			.filter(|path| self.unit_set.is_none_or(|unit_set| unit_set.built(path)))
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
				for unit in entry_list(&package).unwrap_or_default() {
					found.extend(self.listed(&unit.join(OUTPUT_FOLDER)));
				}
			}
		}
		found.extend(
			self.script_run_list()?
				.into_iter()
				.flat_map(|run| run.watched_list),
		);
		found.retain(|path| !path.starts_with(self.target_dir) && !is_in_git(path));
		Ok(found)
	}

	fn script_run(&self, run: &Path, package: &str) -> Vec<ScriptRun> {
		let Some(instruction) = instruction_text(run)
			.filter(|_| self.unit_set.is_none_or(|unit_set| unit_set.ran(run)))
		else {
			return Vec::new();
		};
		let watched_list = instruction_list(run);
		self.package_folder_list(package)
			.into_iter()
			.map(|folder| ScriptRun {
				is_silent: is_silent(&instruction),
				watched_list: watched_list
					.iter()
					.map(|watched| normal(&folder.join(watched)))
					.collect(),
				package: folder,
			})
			.collect()
	}

	pub(crate) fn script_run_list(&self) -> io::Result<Vec<ScriptRun>> {
		let mut run_list = Vec::new();
		for profile in profile_folder_list(self.target_dir)? {
			for package in entry_list(&profile.path.join(BUILD_FOLDER)).unwrap_or_default() {
				let name = package.file_name().unwrap_or_default().to_string_lossy();
				let old_name = name
					.rsplit_once(UNIT_SEPARATOR)
					.map_or(&*name, |(before, _)| before);
				run_list.extend(self.script_run(&package, old_name));
				for unit in entry_list(&package).unwrap_or_default() {
					run_list.extend(self.script_run(&unit, &name));
				}
			}
		}
		Ok(run_list)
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

fn is_in_git(watched: &Path) -> bool {
	watched
		.components()
		.any(|part| part.as_os_str() == GIT_FOLDER)
}

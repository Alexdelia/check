use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

use trace::Access;

use crate::compiled_source::{instruction_list, normal};
use crate::dependency_file::listed_source_list;
use crate::unit::member::Member;
use crate::unit::unit_place::{UnitPlace, whole_file_list};
use crate::unit_folder::is_immutable;

const CONFIGURATION_LIST: [&str; 2] = [".clippy.toml", "clippy.toml"];
const DEPENDENCY_EXTENSION: &str = "d";
const SKIPPED_LIST: [&str; 2] = [".git", "target"];

pub(super) struct UnitSource<'run> {
	pub member: &'run Member,
	pub root: &'run Path,
	pub target_dir: &'run Path,
	pub unit: &'run UnitPlace,
}

impl UnitSource<'_> {
	fn compiled_list(&self) -> Vec<PathBuf> {
		self.unit
			.output_list
			.iter()
			.filter(|path| path.extension() == Some(OsStr::new(DEPENDENCY_EXTENSION)))
			.filter_map(|path| fs::read(path).ok())
			.flat_map(|content| listed_source_list(&content))
			.map(PathBuf::from)
			.collect()
	}

	fn configuration_list(&self) -> impl Iterator<Item = (PathBuf, Access)> {
		self.member
			.directory
			.ancestors()
			.flat_map(|folder| CONFIGURATION_LIST.map(|name| folder.join(name)))
			.map(|path| (path, Access::Read))
	}

	pub(super) fn is_foreign(&self) -> bool {
		let compiled_list = self.compiled_list();
		!compiled_list.is_empty() && compiled_list.iter().all(|path| is_immutable(path))
	}

	pub(super) fn path_list(&self) -> Vec<(PathBuf, Access)> {
		let compiled = self
			.compiled_list()
			.into_iter()
			.map(|path| normal(&self.root.join(path)))
			.map(|path| (path, Access::Read));
		let watched = self
			.unit
			.instruction_file()
			.map_or_default(|_| watched_list(&self.unit.own_folder, &self.member.directory));
		compiled
			.chain(watched)
			.chain(self.configuration_list())
			.filter(|(path, _)| !path.starts_with(self.target_dir) && !is_immutable(path))
			.collect()
	}
}

fn watched_list(folder: &Path, package: &Path) -> Vec<(PathBuf, Access)> {
	instruction_list(folder)
		.iter()
		.map(|watched| normal(&package.join(watched)))
		.flat_map(|path| {
			if !path.is_dir() {
				return vec![(path, Access::Read)];
			}
			let beneath = whole_file_list(&path)
				.into_iter()
				.filter(|file| !is_skipped(file.strip_prefix(&path).unwrap_or(file)))
				.map(|file| (file, Access::Read));
			beneath.chain([(path.clone(), Access::List)]).collect()
		})
		.collect()
}

fn is_skipped(inside: &Path) -> bool {
	inside
		.components()
		.any(|part| SKIPPED_LIST.iter().any(|name| part.as_os_str() == *name))
}

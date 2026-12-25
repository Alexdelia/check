use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use crate::cargo_message::CargoLog;
use crate::folder_copy::entry_list;

const LIBRARY_PREFIX: &str = "lib";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct BuiltUnitSet {
	file_set: BTreeSet<(u64, u64)>,
	script_set: BTreeSet<PathBuf>,
}

impl BuiltUnitSet {
	pub fn add(&mut self, other: Self) {
		self.file_set.extend(other.file_set);
		self.script_set.extend(other.script_set);
	}

	pub(crate) fn built(&self, dependency_file: &Path) -> bool {
		let Some(stem) = dependency_file.file_stem().and_then(OsStr::to_str) else {
			return true;
		};
		dependency_file
			.parent()
			.and_then(|folder| entry_list(folder).ok())
			.unwrap_or_default()
			.iter()
			.filter(|path| {
				path.file_stem()
					.and_then(OsStr::to_str)
					.is_some_and(|name| {
						name == stem || name.strip_prefix(LIBRARY_PREFIX) == Some(stem)
					})
			})
			.filter_map(|path| identity(path))
			.any(|known| self.file_set.contains(&known))
	}

	#[must_use]
	pub fn of(stdout: &[u8]) -> Option<Self> {
		let log = CargoLog::read(stdout);
		if log.artifact_list.is_empty() {
			return None;
		}
		Some(Self {
			file_set: log
				.artifact_list
				.iter()
				.flat_map(|artifact| &artifact.file_list)
				.filter_map(|path| identity(path))
				.collect(),
			script_set: log
				.script_list
				.iter()
				.filter_map(|script| script.output_folder.parent())
				.map(Path::to_path_buf)
				.collect(),
		})
	}

	pub(crate) fn ran(&self, script: &Path) -> bool {
		self.script_set.contains(script)
	}
}

fn identity(path: &Path) -> Option<(u64, u64)> {
	let metadata = fs::metadata(path).ok()?;
	Some((metadata.dev(), metadata.ino()))
}

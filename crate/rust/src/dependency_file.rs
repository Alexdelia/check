use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use crate::folder_copy::entry_list;
use crate::unit_folder::BUILD_FOLDER;

const DEPENDENCY_EXTENSION: &str = "d";
const LIBRARY_PREFIX: &str = "lib";
const OLD_UNIT_FOLDER: &str = "deps";
const OUTPUT_FOLDER: &str = "out";

pub(crate) fn source_list(output: &Path, package: &str) -> Vec<String> {
	let beside_list = beside_source_list(output);
	if !beside_list.is_empty() {
		return beside_list;
	}
	let same_name_list: Vec<PathBuf> = unit_folder_list(output, package)
		.iter()
		.flat_map(|folder| entry_list(folder).unwrap_or_default())
		.collect();
	let twin_list: Vec<&PathBuf> = same_name_list
		.iter()
		.filter(|path| is_same_file(path, output))
		.collect();
	if twin_list.is_empty() {
		return same_name_list
			.iter()
			.filter(|path| path.file_name() == output.file_name())
			.flat_map(|path| beside_source_list(path))
			.collect();
	}
	twin_list
		.into_iter()
		.flat_map(|path| beside_source_list(path))
		.collect()
}

pub(crate) fn listed_source_list(content: &[u8]) -> Vec<String> {
	String::from_utf8_lossy(content)
		.lines()
		.filter(|line| !line.starts_with('#'))
		.filter_map(|line| line.strip_suffix(':'))
		.map(|source| source.replace("\\ ", " "))
		.collect()
}

fn beside_source_list(output: &Path) -> Vec<String> {
	let Some(name) = output.file_stem().map(OsStr::to_string_lossy) else {
		return Vec::new();
	};
	[name.strip_prefix(LIBRARY_PREFIX), Some(&name)]
		.into_iter()
		.flatten()
		.map(|stem| output.with_file_name(format!("{stem}.{DEPENDENCY_EXTENSION}")))
		.filter_map(|path| fs::read(path).ok())
		.flat_map(|content| listed_source_list(&content))
		.collect()
}

fn is_same_file(left: &Path, right: &Path) -> bool {
	let identity = |path: &Path| {
		fs::metadata(path)
			.ok()
			.map(|metadata| (metadata.dev(), metadata.ino()))
	};
	left != right && identity(left).is_some_and(|known| Some(known) == identity(right))
}

fn unit_folder_list(output: &Path, package: &str) -> Vec<PathBuf> {
	output
		.ancestors()
		.skip(1)
		.take(2)
		.flat_map(|folder| {
			entry_list(&folder.join(BUILD_FOLDER).join(package))
				.unwrap_or_default()
				.into_iter()
				.map(|unit| unit.join(OUTPUT_FOLDER))
				.chain([folder.to_path_buf(), folder.join(OLD_UNIT_FOLDER)])
		})
		.collect()
}

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use trace::{Access, Trace, type_cache_around};

use crate::stale_bytecode::{BYTECODE_FOLDER, source_of};
use crate::stale_type_cache::{empty_type_cache, is_written_in_the_second_of_an_edit};
use crate::write_time::{change_time, modification_time, modification_time_of};

const COMPILED_WITHIN: Duration = Duration::from_secs(1);
const SOURCE_END: &str = "py";
const SOURCE_END_LIST: [&str; 2] = [SOURCE_END, "pyi"];

pub(crate) fn removed_stale_use(trace: &Trace) -> BTreeSet<PathBuf> {
	let mut stale_set = stale_bytecode(trace);
	stale_set.extend(stale_type_cache(trace));
	stale_set
}

fn is_compiled_in_place(bytecode: &Path) -> bool {
	change_time(bytecode)
		.zip(modification_time(bytecode))
		.is_some_and(|(changed, modified)| changed.abs_diff(modified) < COMPILED_WITHIN)
}

fn is_older_than_its_source(bytecode: &Path, source: &Path) -> bool {
	let is_linked_elsewhere = fs::metadata(source).map_or(true, |found| found.nlink() > 1);
	let is_older = change_time(bytecode)
		.zip(change_time(source))
		.is_some_and(|(made, changed)| made <= changed);
	is_older && !is_linked_elsewhere && is_compiled_in_place(bytecode)
}

fn source_beside(bytecode: &Path) -> Option<PathBuf> {
	let folder = bytecode.parent()?;
	let stem = source_of(bytecode.file_name()?)?;
	(folder.file_name()? == BYTECODE_FOLDER)
		.then(|| Some(folder.parent()?.join(stem).with_added_extension(SOURCE_END)))?
}

fn stale_bytecode(trace: &Trace) -> BTreeSet<PathBuf> {
	trace
		.access_map
		.iter()
		.filter(|(path, access)| **access == Access::Read && !trace.written_set.contains(*path))
		.filter_map(|(path, _)| {
			let source = source_beside(path)?;
			let is_removed =
				is_older_than_its_source(path, &source) && fs::remove_file(path).is_ok();
			is_removed.then_some(source)
		})
		.collect()
}

fn stale_type_cache(trace: &Trace) -> BTreeSet<PathBuf> {
	let source_list: Vec<&PathBuf> = trace
		.access_map
		.iter()
		.filter(|(_, access)| matches!(access, Access::Read | Access::Stat))
		.map(|(path, _)| path)
		.filter(|path| is_source(path.extension()))
		.collect();
	let cache_set: BTreeSet<&Path> = trace
		.first_seen_map
		.keys()
		.filter_map(|path| type_cache_around(path))
		.collect();
	let mut stale_set = BTreeSet::new();
	for cache in cache_set {
		let written = trace
			.first_seen_map
			.iter()
			.filter(|(path, _)| path.starts_with(cache) && *path != cache)
			.filter_map(|(_, stamp)| modification_time_of(stamp))
			.max();
		let found_list: Vec<PathBuf> = source_list
			.iter()
			.filter(|source| {
				written.is_some_and(|moment| is_written_in_the_second_of_an_edit(moment, source))
			})
			.map(|source| (*source).clone())
			.collect();
		if !found_list.is_empty() && empty_type_cache(cache).is_ok() {
			stale_set.extend(found_list);
		}
	}
	stale_set
}

fn is_source(end: Option<&OsStr>) -> bool {
	end.is_some_and(|found| SOURCE_END_LIST.iter().any(|known| found == *known))
}

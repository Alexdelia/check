use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use trace::is_type_memory;

use crate::write_time::{change_time, modification_time};

const TYPE_CACHE: &str = ".mypy_cache";

pub(crate) fn empty_stale_type_cache(source_list: &[PathBuf], folder: &Path) {
	for cache in inner_folder_list(&folder.join(TYPE_CACHE)) {
		let is_stale = newest_write(&cache).is_some_and(|written| {
			source_list
				.iter()
				.any(|source| is_written_in_the_second_of_an_edit(written, source))
		});
		if is_stale {
			let _: Option<()> = empty_type_cache(&cache).ok();
		}
	}
}

pub(crate) fn empty_type_cache(cache: &Path) -> io::Result<()> {
	for found in fs::read_dir(cache)? {
		let entry = found?;
		if entry.file_type()?.is_dir() {
			empty_type_cache(&entry.path())?;
		} else if is_type_memory(&entry.file_name()) {
			fs::remove_file(entry.path())?;
		}
	}
	Ok(())
}

fn inner_folder_list(cache: &Path) -> Vec<PathBuf> {
	fs::read_dir(cache)
		.into_iter()
		.flatten()
		.flatten()
		.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
		.map(|entry| entry.path())
		.collect()
}

pub(crate) fn is_written_in_the_second_of_an_edit(written: Duration, source: &Path) -> bool {
	change_time(source)
		.zip(modification_time(source))
		.is_some_and(|(changed, modified)| {
			written > Duration::from_secs(modified.as_secs()) && written < changed
		})
}

fn newest_write(folder: &Path) -> Option<Duration> {
	fs::read_dir(folder)
		.ok()?
		.flatten()
		.filter_map(|entry| {
			if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
				newest_write(&entry.path())
			} else {
				modification_time(&entry.path())
			}
		})
		.max()
}

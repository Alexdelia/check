use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::folder_removal::remove_folder;
use crate::write_time::{change_time, modification_time};

const TYPE_CACHE: &str = ".mypy_cache";

pub(crate) fn empty_stale_type_cache(source_list: &[PathBuf], folder: &Path) {
	let cache = folder.join(TYPE_CACHE);
	let Some(written) = newest_write(&cache) else {
		return;
	};
	if source_list
		.iter()
		.any(|source| is_written_in_the_second_of_an_edit(written, source))
	{
		let _: Option<()> = empty_type_cache(&cache).ok();
	}
}

pub(crate) fn empty_type_cache(cache: &Path) -> io::Result<()> {
	for found in fs::read_dir(cache)? {
		let entry = found?;
		if entry.file_type()?.is_dir() {
			remove_folder(&entry.path())?;
		} else {
			fs::remove_file(entry.path())?;
		}
	}
	Ok(())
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

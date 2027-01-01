use std::fs;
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
	let is_stale = source_list.iter().any(|source| {
		let (Some(changed), Some(modified)) = (change_time(source), modification_time(source))
		else {
			return false;
		};
		written > Duration::from_secs(modified.as_secs()) && written < changed
	});
	if !is_stale {
		return;
	}
	for entry in fs::read_dir(&cache).into_iter().flatten().flatten() {
		let path = entry.path();
		let is_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());
		let _: Option<()> = if is_folder {
			remove_folder(&path).ok()
		} else {
			fs::remove_file(&path).ok()
		};
	}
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

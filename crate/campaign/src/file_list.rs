use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use crate::trouble::{Attempt, OnDisk as _};

pub(crate) fn file_list(base: &Path, skipped_list: &[PathBuf]) -> Attempt<Vec<PathBuf>> {
	let mut found = Vec::new();
	let mut folder_list = vec![PathBuf::new()];
	while let Some(folder) = folder_list.pop() {
		let full = base.join(&folder);
		let entry_list = match fs::read_dir(&full) {
			Ok(entry_list) => entry_list,
			Err(error) if error.kind() == ErrorKind::NotFound => continue,
			Err(error) => return Err(error).at("list", &full),
		};
		for entry in entry_list {
			let known = entry.at("list", &full)?;
			let path = folder.join(known.file_name());
			if skipped_list.contains(&path) {
				continue;
			}
			if known.file_type().at("read", &full)?.is_dir() {
				folder_list.push(path);
			} else {
				found.push(path);
			}
		}
	}
	found.sort_unstable();
	Ok(found)
}

use std::ffi::OsString;
use std::fs;
use std::path::Path;

use crate::View;

pub(crate) fn disk_name_list(view: &View<'_>, folder: &Path) -> Vec<OsString> {
	fs::read_dir(view.worktree.join(folder))
		.into_iter()
		.flatten()
		.filter_map(|entry| Some(entry.ok()?.file_name()))
		.collect()
}

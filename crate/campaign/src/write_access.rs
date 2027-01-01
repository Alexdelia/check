use std::collections::BTreeSet;
use std::fs::{self, Permissions};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::PathBuf;

use crate::git::Git;
use crate::trouble::{Attempt, OnDisk as _};

const FILE_ACCESS: u32 = 0o600;
const FOLDER_ACCESS: u32 = 0o700;
const MODE: u32 = 0o7777;

pub(crate) fn writable(git: &Git<'_>) -> Attempt<()> {
	let base = git.place.repository();
	let tracked = git.path_list(&["ls-files", "-z", "--cached"])?;
	let path_set: BTreeSet<PathBuf> = tracked
		.iter()
		.flat_map(|path| path.ancestors())
		.map(|path| base.join(path))
		.collect();
	for path in path_set {
		let Ok(metadata) = path.symlink_metadata() else {
			continue;
		};
		if metadata.is_symlink() {
			continue;
		}
		let access = if metadata.is_dir() {
			FOLDER_ACCESS
		} else {
			FILE_ACCESS
		};
		let mode = metadata.mode() & MODE;
		if mode & access != access {
			fs::set_permissions(&path, Permissions::from_mode(mode | access))
				.at("change the mode of", &path)?;
		}
	}
	Ok(())
}

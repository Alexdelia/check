use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::file_list::file_list;
use crate::tree_state::remove;
use crate::trouble::Attempt;

const LOCK: &str = "lock";
const OBJECT_FOLDER: &str = "objects";

pub(crate) fn lock_set(repository: &Path) -> Attempt<BTreeSet<PathBuf>> {
	Ok(
		file_list(&repository.join(".git"), &[PathBuf::from(OBJECT_FOLDER)])?
			.into_iter()
			.filter(|path| path.extension() == Some(OsStr::new(LOCK)))
			.map(|path| Path::new(".git").join(path))
			.collect(),
	)
}

pub(crate) fn unlocked(repository: &Path) -> Attempt<()> {
	lock_set(repository)?
		.iter()
		.try_for_each(|path| remove(&repository.join(path)))
}

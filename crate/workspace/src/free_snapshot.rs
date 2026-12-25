use std::fs;
use std::path::{Path, PathBuf};

use lockfile::LockFile;
use tree::{Git, GitError, ObjectId, Snapshot};

use crate::file_failure::at;

const FIRST_NAME: &str = "0";
const NAME_LIST: [&str; 4] = [FIRST_NAME, "1", "2", "3"];

pub(crate) fn free_snapshot(
	git: &Git<'static>,
	tree_id: &ObjectId,
	folder: &Path,
) -> Result<Snapshot, GitError> {
	at(folder, |path| fs::create_dir_all(path))?;
	for name in NAME_LIST {
		let directory = folder.join(name);
		let turn = at(&turn_file(folder, name), LockFile::try_exclusive)?;
		if turn.is_some() && !at(&directory.join("lock"), LockFile::is_held)? {
			return Snapshot::open(git, tree_id, &directory);
		}
	}
	let _turn = at(&turn_file(folder, FIRST_NAME), LockFile::exclusive)?;
	Snapshot::open(git, tree_id, &folder.join(FIRST_NAME))
}

fn turn_file(folder: &Path, name: &str) -> PathBuf {
	folder.join(format!("{name}.turn"))
}

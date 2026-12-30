use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use lockfile::LockFile;
use tree::{Git, GitError, ObjectId, Snapshot};

use crate::file_failure::at;

const NAME_LIST: [&str; 4] = ["0", "1", "2", "3"];

pub(crate) fn awaited_snapshot(
	git: &Git<'static>,
	tree_id: &ObjectId,
	folder: &Path,
	pause: &dyn Fn() -> io::Result<()>,
) -> Result<Snapshot, GitError> {
	loop {
		if let Some(snapshot) = free_snapshot(git, tree_id, folder)? {
			return Ok(snapshot);
		}
		at(folder, |_| pause())?;
	}
}

pub(crate) fn free_snapshot(
	git: &Git<'static>,
	tree_id: &ObjectId,
	folder: &Path,
) -> Result<Option<Snapshot>, GitError> {
	at(folder, |path| fs::create_dir_all(path))?;
	for name in NAME_LIST {
		let directory = folder.join(name);
		let turn = at(&turn_file(folder, name), LockFile::try_exclusive)?;
		if turn.is_some() && !at(&directory.join("lock"), LockFile::is_held)? {
			return Snapshot::open(git, tree_id, &directory).map(Some);
		}
	}
	Ok(None)
}

fn turn_file(folder: &Path, name: &str) -> PathBuf {
	folder.join(format!("{name}.turn"))
}

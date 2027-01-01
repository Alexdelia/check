use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::git_env::{WITHOUT_HOOK, with_index};
use crate::private_tree::PrivateTree;
use crate::record::entry_record;
use crate::stored_tree::{index_tree, private_index};
use crate::{Git, GitError};

const EXECUTABLE_MODE: u32 = 0o700;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StagedFile {
	pub content: Vec<u8>,
	pub is_executable: bool,
	pub path: PathBuf,
}

impl StagedFile {
	pub(crate) fn write(&self, folder: &Path) -> io::Result<()> {
		let place = folder.join(&self.path);
		place.parent().map_or(Ok(()), fs::create_dir_all)?;
		fs::write(&place, &self.content)?;
		if self.is_executable {
			fs::set_permissions(place, Permissions::from_mode(EXECUTABLE_MODE))?;
		}
		Ok(())
	}
}

pub(crate) fn stage(
	git: &Git<'_>,
	index_file: Option<&Path>,
	file_list: &[StagedFile],
) -> Result<(), GitError> {
	if file_list.is_empty() {
		return Ok(());
	}
	let record_list = staged_record(git, index_file, file_list)?;
	let index = index_file.map(|path| git.directory().join(path));
	let call = git.configured_call(&[WITHOUT_HOOK], &["update-index", "-z", "--index-info"]);
	git.passed(&with_index(call, index.as_deref()).with_stdin(record_list))
		.map(drop)
}

fn staged_record(
	git: &Git<'_>,
	index_file: Option<&Path>,
	file_list: &[StagedFile],
) -> Result<Vec<u8>, GitError> {
	let scratch = TempDir::new().map_err(|error| GitError::file(git.directory(), error))?;
	let index = private_index(git, index_file, scratch.path())?;
	PrivateTree::new(git, file_list)?.stage(&index)?;
	let tree = index_tree(git, Some(&index))?;
	let mut record_list = Vec::new();
	for file in file_list {
		let entry = GitError::at(&file.path, |path| {
			tree.get(path)
				.ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
		})?;
		record_list.extend(entry_record(&file.path, entry));
	}
	Ok(record_list)
}

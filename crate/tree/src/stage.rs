use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use crate::private_tree::PrivateTree;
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
	let index = index_file.map(|path| git.directory().join(path));
	PrivateTree::new(git, file_list)?.stage(index.as_deref())
}

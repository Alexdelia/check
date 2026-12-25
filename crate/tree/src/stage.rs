use std::collections::BTreeSet;
use std::fs::{self, Metadata, Permissions};
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::git_env::with_index;
use crate::{Git, GitError};

const ATTRIBUTE_FILE: &str = ".gitattributes";
const EXECUTABLE_MODE: u32 = 0o700;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StagedFile {
	pub content: Vec<u8>,
	pub is_executable: bool,
	pub path: PathBuf,
}

impl StagedFile {
	fn write(&self, folder: &Path) -> io::Result<()> {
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
	let root = git.directory();
	let folder = TempDir::new().map_err(|error| GitError::file(root, error))?;
	copy_attribute(root, folder.path(), file_list)?;
	let mut input = Vec::new();
	for file in file_list {
		file.write(folder.path())
			.map_err(|error| GitError::file(&file.path, error))?;
		input.extend_from_slice(file.path.as_os_str().as_bytes());
		input.push(0);
	}
	let index = index_file.map(|path| root.join(path));
	let private = git.at_root(folder.path().to_path_buf());
	let call = with_index(
		private.steady_call(&["add", "--pathspec-from-file=-", "--pathspec-file-nul"]),
		index.as_deref(),
	)
	.env("GIT_LITERAL_PATHSPECS", "1")
	.with_stdin(input);
	private.passed(&call).map(drop)
}

fn copy_attribute(root: &Path, folder: &Path, file_list: &[StagedFile]) -> Result<(), GitError> {
	let name_set: BTreeSet<PathBuf> = file_list
		.iter()
		.flat_map(|file| file.path.ancestors().skip(1))
		.map(|above| above.join(ATTRIBUTE_FILE))
		.collect();
	for name in name_set {
		let source = root.join(&name);
		if fs::symlink_metadata(&source).is_ok_and(|metadata: Metadata| metadata.is_file()) {
			let place = folder.join(&name);
			let _: u64 = place
				.parent()
				.map_or(Ok(()), fs::create_dir_all)
				.and_then(|()| fs::copy(&source, &place))
				.map_err(|error| GitError::file(&name, error))?;
		}
	}
	Ok(())
}

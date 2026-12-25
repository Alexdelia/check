use std::collections::BTreeSet;
use std::fs::{self, Metadata};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use capture::Captured;
use tempfile::TempDir;

use crate::git_env::with_index;
use crate::{Git, GitError, StagedFile};

const ATTRIBUTE_FILE: &str = ".gitattributes";

pub(crate) struct PrivateTree<'call> {
	file_list: &'call [StagedFile],
	folder: TempDir,
	git: Git<'call>,
}

impl<'call> PrivateTree<'call> {
	pub(crate) fn answer(
		&self,
		argument_list: &[&str],
		index_file: Option<&Path>,
		input: Vec<u8>,
	) -> Result<Captured, GitError> {
		let call = with_index(self.git.steady_call(argument_list), index_file)
			.env("GIT_LITERAL_PATHSPECS", "1")
			.with_stdin(input);
		self.git.passed(&call)
	}

	pub(crate) fn name_input(&self) -> Vec<u8> {
		self.file_list
			.iter()
			.flat_map(|file| file.path.as_os_str().as_bytes().iter().copied().chain([0]))
			.collect()
	}

	pub(crate) fn new(
		git: &'call Git<'_>,
		file_list: &'call [StagedFile],
	) -> Result<Self, GitError> {
		let root = git.directory();
		let folder = TempDir::new().map_err(|error| GitError::file(root, error))?;
		copy_attribute(root, folder.path(), file_list)?;
		for file in file_list {
			GitError::at(&file.path, |_| file.write(folder.path()))?;
		}
		Ok(Self {
			file_list,
			git: git.at_root(folder.path().to_path_buf()),
			folder,
		})
	}

	pub(crate) fn read(&self) -> Result<Vec<Vec<u8>>, GitError> {
		self.file_list
			.iter()
			.map(|file| GitError::at(&file.path, |path| fs::read(self.folder.path().join(path))))
			.collect()
	}

	pub(crate) fn remove(&self) -> Result<(), GitError> {
		for file in self.file_list {
			GitError::at(&file.path, |path| {
				fs::remove_file(self.folder.path().join(path))
			})?;
		}
		Ok(())
	}

	pub(crate) fn stage(&self, index_file: Option<&Path>) -> Result<(), GitError> {
		self.answer(
			&[
				"-c",
				"core.safecrlf=false",
				"add",
				"--pathspec-from-file=-",
				"--pathspec-file-nul",
			],
			index_file,
			self.name_input(),
		)
		.map(drop)
	}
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

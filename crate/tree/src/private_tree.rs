use std::collections::BTreeSet;
use std::fs::{self, Metadata};
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use capture::{Call, Captured};
use tempfile::TempDir;

use crate::attribute_answer::ATTRIBUTE_FILE;
use crate::git_env::with_index;
use crate::record::path_record;
use crate::{Git, GitError, StagedFile};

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
		self.git
			.passed(&self.call(argument_list, index_file).with_stdin(input))
	}

	pub(crate) fn call(&self, argument_list: &[&str], index_file: Option<&Path>) -> Call {
		with_index(self.git.steady_call(argument_list), index_file)
			.env("GIT_LITERAL_PATHSPECS", "1")
	}

	pub(crate) fn name_input(&self) -> Vec<u8> {
		self.file_list
			.iter()
			.flat_map(|file| path_record(&file.path))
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

	pub(crate) fn quoted_input(&self) -> Vec<u8> {
		self.file_list
			.iter()
			.flat_map(|file| quoted(&file.path))
			.collect()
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

	pub(crate) fn stage(&self, index_file: &Path) -> Result<(), GitError> {
		self.answer(
			&[
				"-c",
				"core.safecrlf=false",
				"add",
				"--pathspec-from-file=-",
				"--pathspec-file-nul",
			],
			Some(index_file),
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

pub(crate) fn quoted(path: &Path) -> Vec<u8> {
	let mut line = vec![b'"'];
	for byte in path.as_os_str().as_bytes() {
		match byte {
			b'\n' => line.extend_from_slice(b"\\n"),
			b'\r' => line.extend_from_slice(b"\\r"),
			b'"' | b'\\' => line.extend_from_slice(&[b'\\', *byte]),
			_ => line.push(*byte),
		}
	}
	line.extend_from_slice(b"\"\n");
	line
}

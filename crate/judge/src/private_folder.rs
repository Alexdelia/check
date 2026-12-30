use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Component, Path, PathBuf};

use tempfile::{Builder, TempDir};

const FOLDER_PREFIX: &str = "judge-";

#[derive(Clone, Debug)]
pub(crate) struct CopyRequest {
	pub config_name_list: Vec<String>,
	pub config_path_list: Vec<PathBuf>,
	pub directory: PathBuf,
	pub file_list: Vec<PathBuf>,
	pub root: PathBuf,
	pub scratch: PathBuf,
}

#[derive(Debug)]
pub(crate) struct PrivateFolder {
	pub companion_set: BTreeSet<PathBuf>,
	pub root: PathBuf,
	pub temporary: TempDir,
}

impl CopyRequest {
	fn companion_set(&self) -> BTreeSet<PathBuf> {
		let folder_set: BTreeSet<&Path> = self
			.file_list
			.iter()
			.flat_map(|file| file.ancestors().skip(1))
			.chain(self.directory.ancestors())
			.collect();
		folder_set
			.into_iter()
			.flat_map(|folder| self.config_name_list.iter().map(|name| folder.join(name)))
			.chain(self.config_path_list.iter().cloned())
			.filter(|path| is_inside(path) && self.root.join(path).is_file())
			.filter(|path| !self.file_list.contains(path))
			.collect()
	}
}

impl PrivateFolder {
	pub(crate) fn discard(self) -> io::Result<()> {
		self.temporary.close()
	}

	pub(crate) fn fill(request: &CopyRequest) -> Result<Self, String> {
		let temporary = temporary_folder(&request.scratch)
			.map_err(|cause| format!("cannot make a private folder: {cause}"))?;
		let folder = Self {
			companion_set: request.companion_set(),
			root: temporary.path().to_path_buf(),
			temporary,
		};
		fs::create_dir_all(folder.root.join(&request.directory))
			.map_err(|cause| uncopied(&request.directory, &cause))?;
		for path in &folder.companion_set {
			copy_content(&request.root.join(path), &folder.root.join(path))
				.map_err(|cause| uncopied(path, &cause))?;
		}
		for path in &request.file_list {
			if !is_inside(path) {
				return Err(uncopied(
					path,
					&io::Error::other("it is not in the project"),
				));
			}
			copy_file(&request.root.join(path), &folder.root.join(path))
				.map_err(|cause| uncopied(path, &cause))?;
		}
		Ok(folder)
	}
}

fn copy_content(source: &Path, copy: &Path) -> io::Result<()> {
	copy.parent().map_or(Ok(()), fs::create_dir_all)?;
	fs::copy(source, copy).map(|_| ())
}

fn copy_file(source: &Path, copy: &Path) -> io::Result<()> {
	if !source.is_symlink() {
		return copy_content(source, copy);
	}
	copy.parent().map_or(Ok(()), fs::create_dir_all)?;
	fs::write(copy, fs::read_link(source)?.as_os_str().as_bytes())
}

fn is_inside(path: &Path) -> bool {
	path.components()
		.all(|component| matches!(component, Component::Normal(_)))
}

pub(crate) fn temporary_folder(scratch: &Path) -> io::Result<TempDir> {
	fs::create_dir_all(scratch)?;
	Builder::new()
		.prefix(FOLDER_PREFIX)
		.tempdir_in(fs::canonicalize(scratch)?)
}

fn uncopied(path: &Path, cause: &io::Error) -> String {
	format!("cannot copy {path}: {cause}", path = path.display())
}

use std::io;
use std::path::{self, Path, PathBuf};
use std::sync::Arc;
use std::{fs, iter};

use tempfile::{Builder, TempDir};

use crate::judged_file::JudgedFile;
use crate::relative_path::clean;
use crate::{FormatRequest, Reader};

const FOLDER_PREFIX: &str = "format-";

pub(crate) struct CopyRequest {
	companion_list: Vec<PathBuf>,
	file_list: Vec<Arc<JudgedFile>>,
	reader: Reader,
	root: PathBuf,
	scratch: PathBuf,
}

#[derive(Debug)]
pub(crate) struct CopyFolder {
	private: TempDir,
	project: PathBuf,
	top: PathBuf,
}

impl CopyRequest {
	pub(crate) fn new(request: &FormatRequest<'_>, file_list: &[Arc<JudgedFile>]) -> Self {
		Self {
			companion_list: request.companion_list.to_vec(),
			file_list: file_list.to_vec(),
			reader: Arc::clone(request.reader),
			root: request.root.to_path_buf(),
			scratch: request.scratch.to_path_buf(),
		}
	}
}

impl CopyFolder {
	pub(crate) fn discard(self) -> io::Result<()> {
		self.private.close()
	}

	pub(crate) fn fill(request: &CopyRequest) -> Result<Self, String> {
		let folder = Self::new(&request.scratch, &request.root)
			.map_err(|cause| format!("cannot make a private folder: {cause}"))?;
		for path in &request.companion_list {
			let content = (request.reader)(path)
				.map_err(|cause| format!("cannot read {path}: {cause}", path = path.display()))?;
			if let Some(known) = content {
				folder.write(path, &known)?;
			}
		}
		for file in &request.file_list {
			let run_folder = folder.root().join(&file.folder);
			fs::create_dir_all(&run_folder).map_err(|cause| uncopied(&file.folder, &cause))?;
			folder.write(&file.path, &file.content)?;
		}
		Ok(folder)
	}

	fn new(scratch: &Path, root: &Path) -> io::Result<Self> {
		fs::create_dir_all(scratch)?;
		let private = Builder::new().prefix(FOLDER_PREFIX).tempdir_in(scratch)?;
		let top = fs::canonicalize(private.path())?;
		let project = clean(&path::absolute(root)?);
		fs::create_dir_all(mirrored(&top, &project))?;
		Ok(Self {
			private,
			project,
			top,
		})
	}

	pub(crate) fn place(&self, path: &Path) -> PathBuf {
		mirrored(&self.top, &clean(&self.project.join(path)))
	}

	pub(crate) fn readable(&self, words: &[u8]) -> Vec<u8> {
		String::from_utf8_lossy(words)
			.replace(&*self.top.to_string_lossy(), "")
			.into_bytes()
	}

	pub(crate) fn restore(&self, batch: &[Arc<JudgedFile>]) -> Result<(), String> {
		batch
			.iter()
			.try_for_each(|file| self.write(&file.path, &file.content))
	}

	pub(crate) fn root(&self) -> PathBuf {
		self.place(Path::new(""))
	}

	fn write(&self, path: &Path, content: &[u8]) -> Result<(), String> {
		let place = self.place(path);
		iter::once(place.parent())
			.flatten()
			.try_for_each(fs::create_dir_all)
			.and_then(|()| fs::write(&place, content))
			.map_err(|cause| uncopied(path, &cause))
	}
}

fn mirrored(top: &Path, absolute: &Path) -> PathBuf {
	top.join(absolute.strip_prefix("/").unwrap_or(absolute))
}

fn uncopied(path: &Path, cause: &io::Error) -> String {
	format!("cannot copy {path}: {cause}", path = path.display())
}

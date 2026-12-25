use std::fs::Permissions;
use std::io::{self, ErrorKind};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{self, Path, PathBuf};
use std::sync::Arc;
use std::{fs, iter};

use tempfile::{Builder, TempDir};

use crate::Companion;
use crate::judged_file::JudgedFile;
use crate::plain_file::plain_metadata;
use crate::relative_path::clean;

const EXECUTABLE_MODE: u32 = 0o700;
const FOLDER_PREFIX: &str = "format-";

#[derive(Debug)]
pub(crate) struct CopyRequest {
	pub companion_list: Arc<[ReadCompanion]>,
	pub file_list: Vec<Arc<JudgedFile>>,
	pub root: PathBuf,
	pub scratch: PathBuf,
}

#[derive(Debug)]
pub(crate) struct ReadCompanion {
	pub companion: Companion,
	pub content: Vec<u8>,
}

#[derive(Debug)]
pub(crate) struct CopyFolder {
	private: TempDir,
	project: PathBuf,
	top: PathBuf,
}

#[derive(Debug)]
pub(crate) enum Made {
	Content(Vec<u8>),
	Nothing,
	Unreadable(io::Error),
}

impl CopyFolder {
	pub(crate) fn fill(request: &CopyRequest) -> Result<Self, String> {
		let folder = Self::new(&request.scratch, &request.root)
			.map_err(|cause| format!("cannot make a private folder: {cause}"))?;
		for ReadCompanion { companion, content } in &*request.companion_list {
			let place = folder.write(&companion.path, content)?;
			if companion.is_executable {
				fs::set_permissions(place, Permissions::from_mode(EXECUTABLE_MODE))
					.map_err(|cause| uncopied(&companion.path, &cause))?;
			}
		}
		for file in &request.file_list {
			let run_folder = folder.root().join(&file.folder);
			fs::create_dir_all(&run_folder).map_err(|cause| uncopied(&file.folder, &cause))?;
			drop(folder.write(&file.path, &file.content)?);
		}
		Ok(folder)
	}

	pub(crate) fn made(self, file_list: &[Arc<JudgedFile>]) -> Vec<Made> {
		let made_list = file_list
			.iter()
			.map(|file| made(&self.place(&file.path)))
			.collect();
		let _: Option<()> = self.private.close().ok();
		made_list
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

	fn place(&self, path: &Path) -> PathBuf {
		mirrored(&self.top, &clean(&self.project.join(path)))
	}

	pub(crate) fn root(&self) -> PathBuf {
		self.place(Path::new(""))
	}

	pub(crate) fn top(&self) -> &Path {
		&self.top
	}

	fn write(&self, path: &Path, content: &[u8]) -> Result<PathBuf, String> {
		let place = self.place(path);
		iter::once(place.parent())
			.flatten()
			.try_for_each(fs::create_dir_all)
			.and_then(|()| fs::write(&place, content))
			.map(|()| place)
			.map_err(|cause| uncopied(path, &cause))
	}
}

fn made(place: &Path) -> Made {
	match plain_metadata(place).and_then(|metadata| {
		if metadata.is_some() {
			fs::read(place)
		} else {
			Err(ErrorKind::NotFound.into())
		}
	}) {
		Ok(content) => Made::Content(content),
		Err(cause) if cause.kind() == ErrorKind::NotFound => Made::Nothing,
		Err(cause) => Made::Unreadable(cause),
	}
}

fn mirrored(top: &Path, absolute: &Path) -> PathBuf {
	top.join(absolute.strip_prefix("/").unwrap_or(absolute))
}

fn uncopied(path: &Path, cause: &io::Error) -> String {
	format!("cannot copy {path}: {cause}", path = path.display())
}

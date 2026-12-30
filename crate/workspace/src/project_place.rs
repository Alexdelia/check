use std::fs;
use std::path::{Path, PathBuf};

use capture::Capture;
use setting::FILE_NAME;
use tree::Git;

use crate::own_path::own_path;
use crate::{OpenError, OpenErrorKind, SettingRequest};

#[derive(Debug)]
pub struct ProjectPlace {
	pub git: Option<Git<'static>>,
	pub root: PathBuf,
}

impl ProjectPlace {
	pub fn around(
		capture: &'static dyn Capture,
		directory: &Path,
		setting: &SettingRequest,
	) -> Result<Self, OpenError> {
		match Self::find(capture, directory, setting) {
			Err(error) if error.kind == OpenErrorKind::Missing => Ok(Self {
				git: None,
				root: real_folder(directory)?,
			}),
			found => found,
		}
	}

	#[must_use]
	pub fn common_dir(&self) -> &Path {
		self.git.as_ref().map_or(&self.root, Git::common_dir)
	}

	pub fn find(
		capture: &'static dyn Capture,
		directory: &Path,
		setting: &SettingRequest,
	) -> Result<Self, OpenError> {
		let Some(git) = Git::discover(capture, directory)? else {
			return Ok(Self {
				git: None,
				root: root_without_git(directory, setting)?,
			});
		};
		let root = git.root().map(Path::to_path_buf).ok_or_else(|| {
			OpenError::usage("no worktree here").with_help("run check in a checkout")
		})?;
		Ok(Self {
			git: Some(git),
			root,
		})
	}

	#[must_use]
	pub fn own_path(&self, path: &Path) -> Option<PathBuf> {
		own_path(&self.root, path)
	}
}

#[must_use]
pub fn configured_folder(start: &Path) -> Option<&Path> {
	start
		.ancestors()
		.find(|folder| folder.join(FILE_NAME).is_file())
}

fn real_folder(directory: &Path) -> Result<PathBuf, OpenError> {
	fs::canonicalize(directory).map_err(|error| OpenError::file(directory, &error))
}

fn root_without_git(directory: &Path, setting: &SettingRequest) -> Result<PathBuf, OpenError> {
	let real = real_folder(directory)?;
	if setting.typed.is_some() {
		return Ok(real);
	}
	match configured_folder(&real) {
		Some(folder) => Ok(folder.to_path_buf()),
		None if setting.variable.is_some() => Ok(real),
		None => Err(OpenError::missing(
			Path::new(FILE_NAME),
			&format!("{start} or above", start = real.display()),
		)),
	}
}

use std::fs;
use std::path::{Path, PathBuf};

use setting::FILE_NAME;
use tree::Git;

use crate::{Host, OpenError};

#[derive(Debug)]
pub(crate) struct ProjectPlace {
	pub git: Option<Git<'static>>,
	pub root: PathBuf,
}

impl ProjectPlace {
	pub(crate) fn common_dir(&self) -> &Path {
		self.git.as_ref().map_or(&self.root, Git::common_dir)
	}

	pub(crate) fn find(host: &Host<'_>) -> Result<Self, OpenError> {
		let start = &host.caller.directory;
		let Some(git) = Git::discover(host.capture, start)? else {
			return Ok(Self {
				git: None,
				root: configured_folder(start)?,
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
}

fn configured_folder(start: &Path) -> Result<PathBuf, OpenError> {
	let real = fs::canonicalize(start).map_err(|error| OpenError::file(start, &error))?;
	real.ancestors()
		.find(|folder| folder.join(FILE_NAME).is_file())
		.map(Path::to_path_buf)
		.ok_or_else(|| OpenError::missing(&format!("{start} or above", start = real.display())))
}

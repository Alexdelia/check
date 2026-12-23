use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::ShellRequest;
use crate::git_folder::GitFolder;
use crate::spelling::tidy_path;

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Place {
	Common,
	Git,
	Root,
	Temporary,
}

#[derive(Clone, Debug)]
pub(crate) struct PlaceFolder {
	git: GitFolder,
	root: PathBuf,
	temporary: PathBuf,
}

impl PlaceFolder {
	pub(crate) fn at(&self, place: Place) -> &Path {
		match place {
			Place::Common => &self.git.common,
			Place::Git => &self.git.own,
			Place::Root => &self.root,
			Place::Temporary => &self.temporary,
		}
	}

	pub(crate) fn of(request: &ShellRequest<'_>) -> Self {
		let root = tidy_path(request.root);
		Self {
			git: GitFolder::of(&root),
			root,
			temporary: tidy_path(request.temporary),
		}
	}
}

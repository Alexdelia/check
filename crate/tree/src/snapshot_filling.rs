use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use tempfile::TempDir;

use crate::copy_folder::TREE_FOLDER;
use crate::removal::{removed, unlocked, unlocked_alone};

const FILLING_FOLDER: &str = "filling";
const INDEX_NAME: &str = "index";

#[derive(Debug)]
pub(crate) struct Filling {
	directory: PathBuf,
	place: TempDir,
}

impl Filling {
	fn folder(&self) -> PathBuf {
		self.directory.join(FILLING_FOLDER)
	}

	pub(crate) fn index(&self) -> PathBuf {
		self.place.path().join(INDEX_NAME)
	}

	pub(crate) fn keep(self) -> io::Result<()> {
		fs::rename(self.index(), kept_index(&self.directory))?;
		discard(&self.folder());
		Ok(())
	}

	pub(crate) fn start(directory: &Path, root: &Path) -> io::Result<Self> {
		let folder = directory.join(FILLING_FOLDER);
		fs::create_dir_all(&folder)?;
		let filling = Self {
			directory: directory.to_path_buf(),
			place: TempDir::new_in(&folder)?,
		};
		match fs::rename(kept_index(directory), filling.index()) {
			Err(error) if error.kind() == ErrorKind::NotFound => filling.start_over(root)?,
			outcome => outcome?,
		}
		Ok(filling)
	}

	fn start_over(&self, root: &Path) -> io::Result<()> {
		unlocked_alone(root)?;
		fs::rename(root, self.place.path().join(TREE_FOLDER))?;
		fs::create_dir_all(root)
	}
}

fn discard(folder: &Path) {
	let _: Option<()> = unlocked(folder).and_then(|()| removed(folder)).ok();
}

pub(crate) fn kept_index(directory: &Path) -> PathBuf {
	directory.join(INDEX_NAME)
}

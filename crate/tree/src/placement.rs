use std::ffi::OsStr;
use std::fs::{self, Metadata};
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

use crate::Tree;

const OUTSIDE_REASON: &str = "is not a path below the snapshot";
const REPOSITORY_FOLDER: &str = ".git";

fn component_list(path: &Path) -> io::Result<Vec<&OsStr>> {
	let name_list: Vec<&OsStr> = path
		.components()
		.filter(|component| *component != Component::CurDir)
		.map(|component| match component {
			Component::Normal(name) if name != OsStr::new(REPOSITORY_FOLDER) => Ok(name),
			Component::Normal(_)
			| Component::CurDir
			| Component::ParentDir
			| Component::Prefix(_)
			| Component::RootDir => Err(refused(path, OUTSIDE_REASON)),
		})
		.collect::<io::Result<_>>()?;
	if name_list.is_empty() {
		return Err(refused(path, OUTSIDE_REASON));
	}
	Ok(name_list)
}

fn found(path: &Path) -> io::Result<Option<Metadata>> {
	match fs::symlink_metadata(path) {
		Ok(metadata) => Ok(Some(metadata)),
		Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
		Err(error) => Err(error),
	}
}

pub(crate) fn place(root: &Path, tracked: &Tree, path: &Path, content: &[u8]) -> io::Result<()> {
	let name_list = component_list(path)?;
	let relative: PathBuf = name_list.iter().collect();
	if tracked.contains(&relative) {
		return Err(refused(path, "is a file of the tree"));
	}
	let mut target = root.to_path_buf();
	for name in name_list {
		if target != root && found(&target)?.is_none() {
			fs::create_dir_all(&target)?;
		}
		target.push(name);
		if found(&target)?.is_some_and(|metadata| metadata.is_symlink()) {
			return Err(refused(path, "goes through a symlink"));
		}
	}
	fs::write(target, content)
}

fn refused(path: &Path, reason: &str) -> io::Error {
	io::Error::new(
		ErrorKind::InvalidInput,
		format!("`{path}` {reason}", path = path.display()),
	)
}

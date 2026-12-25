use std::ffi::OsStr;
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use ignore::{DirEntry, WalkBuilder};

use crate::disk::{self, OnDisk};
use crate::draft_name::is_draft_path;
use crate::git_error::printable;
use crate::{Entry, ObjectFormat, ObjectId, Tree, parallel};

const GIT_DIRECTORY: &str = ".git";

fn hashed(root: &Path, path: &Path) -> io::Result<Option<(PathBuf, Entry)>> {
	match disk::read(root, path).map_err(|error| naming(path, &error))? {
		OnDisk::Content(byte_list, kind) => Ok(Some((
			path.to_path_buf(),
			Entry {
				id: ObjectId::of_blob(ObjectFormat::Sha1, &byte_list),
				kind,
			},
		))),
		OnDisk::Absent | OnDisk::Directory => Ok(None),
	}
}

fn listed(root: &Path) -> io::Result<Vec<PathBuf>> {
	WalkBuilder::new(root)
		.standard_filters(false)
		.git_ignore(true)
		.require_git(false)
		.filter_entry(|entry| entry.depth() == 0 || entry.file_name() != OsStr::new(GIT_DIRECTORY))
		.build()
		.filter_map(|walked| match walked {
			Ok(entry) => relative_file(root, &entry).map(Ok),
			Err(error) => Some(Err(walk_error(&error))),
		})
		.collect()
}

fn naming(path: &Path, error: &io::Error) -> io::Error {
	io::Error::new(
		error.kind(),
		format!("`{path}`: {error}", path = printable(path)),
	)
}

pub fn plain_tree(root: &Path) -> io::Result<Tree> {
	let path_list = listed(root)?;
	parallel::map(&path_list, |path| hashed(root, path))
		.into_iter()
		.filter_map(Result::transpose)
		.collect::<io::Result<_>>()
		.map(Tree::from_entry_list)
}

fn relative_file(root: &Path, entry: &DirEntry) -> Option<PathBuf> {
	entry
		.file_type()
		.filter(|kind| !kind.is_dir() && !is_draft_path(entry.file_name().as_bytes()))
		.and_then(|_| entry.path().strip_prefix(root).ok())
		.map(Path::to_path_buf)
}

fn walk_error(error: &ignore::Error) -> io::Error {
	let message = error.to_string();
	let kind = error
		.io_error()
		.map_or(io::ErrorKind::Other, io::Error::kind);
	io::Error::new(kind, message)
}

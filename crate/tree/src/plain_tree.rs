use std::io;
use std::path::{Path, PathBuf};

use ignore::{DirEntry, WalkBuilder};

use crate::disk::{self, OnDisk};
use crate::git_error::printable;
use crate::{Entry, ObjectFormat, ObjectId, Tree, is_version_store, parallel};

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

fn is_store(entry: &DirEntry) -> bool {
	let is_folder = entry.file_type().is_some_and(|kind| kind.is_dir());
	is_version_store(entry.file_name(), is_folder)
}

fn listed(root: &Path) -> io::Result<Vec<PathBuf>> {
	WalkBuilder::new(root)
		.standard_filters(false)
		.git_ignore(true)
		.require_git(false)
		.filter_entry(|entry| entry.depth() == 0 || !is_store(entry))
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
		.filter(|kind| !kind.is_dir())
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

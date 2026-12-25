use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::git_folder::GitFolder;
use crate::path_boundary::{ends_path, starts_path};
use crate::place::Place;
use crate::spelling::path_spelling_list;

#[derive(Clone, Debug)]
pub(crate) struct KnownPath {
	path: PathBuf,
	place: Place,
	sibling_list: Vec<PathBuf>,
}

impl KnownPath {
	pub(crate) fn length(&self) -> usize {
		self.path.as_os_str().len()
	}

	pub(crate) fn new(place: Place, path: PathBuf) -> Self {
		Self {
			sibling_list: sibling_list(&path),
			path,
			place,
		}
	}

	pub(crate) const fn place(&self) -> Place {
		self.place
	}

	pub(crate) fn starts_at(&self, value: &[u8], position: usize) -> bool {
		value
			.split_at_checked(position)
			.is_some_and(|(before, from)| {
				names(from, &self.path)
					&& starts_path(before)
					&& !self.sibling_list.iter().any(|sibling| names(from, sibling))
			})
	}
}

pub(crate) fn known_path_list(
	root: &Path,
	git: &GitFolder,
	hook_list: &[PathBuf],
	temporary_list: &[PathBuf],
) -> Vec<KnownPath> {
	let common_list = if git.is_linked() {
		path_spelling_list(&git.common)
	} else {
		Vec::new()
	};
	[
		(Place::Common, common_list),
		(Place::Git, path_spelling_list(&git.own)),
		(Place::Hook, hook_list.to_vec()),
		(Place::Root, path_spelling_list(root)),
		(Place::Temporary, temporary_list.to_vec()),
	]
	.into_iter()
	.flat_map(|(place, path_list)| {
		path_list
			.into_iter()
			.map(move |path| KnownPath::new(place, path))
	})
	.collect()
}

fn names(from: &[u8], path: &Path) -> bool {
	from.strip_prefix(path.as_os_str().as_bytes())
		.is_some_and(ends_path)
}

fn sibling_list(path: &Path) -> Vec<PathBuf> {
	let Some((parent, name)) = path.parent().zip(path.file_name()) else {
		return Vec::new();
	};
	fs::read_dir(parent)
		.into_iter()
		.flatten()
		.filter_map(Result::ok)
		.map(|entry| entry.file_name())
		.filter(|other| other != name && other.as_bytes().starts_with(name.as_bytes()))
		.map(|other| parent.join(other))
		.collect()
}

use std::cell::RefCell;
use std::io::{self, ErrorKind};
use std::path::Path;

use setting::{FILE_NAME, Listing, Project, load, load_remembered};
use tree::EntryKind;

use crate::followed_link::read_followed;
use crate::shared_content::SharedContent;
use crate::{OpenError, View};

const BASE_SOURCE_LIST: [&str; 2] = ["base", "extend"];

pub(crate) fn configured_base(view: &View<'_>) -> Option<String> {
	let file = Path::new(FILE_NAME);
	let text = setting_text(view, file).ok()??;
	if !BASE_SOURCE_LIST.iter().any(|key| text.contains(key)) {
		return None;
	}
	load(file, &|path| setting_text(view, path)).ok()?.base
}

fn content_list(
	view: &View<'_>,
	shared: &SharedContent,
	path_list: &[&Path],
) -> Vec<io::Result<Option<Vec<u8>>>> {
	shared
		.read_list(view, path_list)
		.into_iter()
		.zip(path_list)
		.map(|(content, path)| {
			if is_symlink(view, path) {
				linked_content(view, path)
			} else {
				content
			}
		})
		.collect()
}

fn is_symlink(view: &View<'_>, path: &Path) -> bool {
	view.listing
		.tree
		.get(path)
		.is_some_and(|entry| entry.kind == EntryKind::Symlink)
}

fn linked_content(view: &View<'_>, path: &Path) -> io::Result<Option<Vec<u8>>> {
	match read_followed(view, path) {
		Err(error) if error.kind() != ErrorKind::NotFound => Ok(None),
		content => content,
	}
}

pub(crate) fn loaded_project(
	view: &View<'_>,
	shared: &SharedContent,
) -> Result<Project, OpenError> {
	let path_list: Vec<&Path> = view
		.listing
		.tree
		.iter()
		.filter(|located| located.1.kind != EntryKind::Submodule)
		.map(|located| located.0)
		.collect();
	let failure = RefCell::new(None);
	let read_list = |wanted_list: &[&Path]| {
		content_list(view, shared, wanted_list)
			.into_iter()
			.zip(wanted_list)
			.map(|(content, path)| {
				content.unwrap_or_else(|error| {
					drop(failure.replace(Some(OpenError::file(path, &error))));
					None
				})
			})
			.collect()
	};
	let loaded = load_remembered(
		Path::new(FILE_NAME),
		&|path| setting_text(view, path),
		&Listing {
			path_list: &path_list,
			read_list: &read_list,
		},
		&shared.scan_store(view),
	);
	match failure.take() {
		Some(error) => Err(error),
		None => Ok(loaded?),
	}
}

pub(crate) fn setting_text(view: &View<'_>, path: &Path) -> io::Result<Option<String>> {
	read_followed(view, path)?
		.map(|byte_list| {
			String::from_utf8(byte_list)
				.map_err(|error| io::Error::new(ErrorKind::InvalidData, error))
		})
		.transpose()
}

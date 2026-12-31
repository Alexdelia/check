use std::cell::RefCell;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use setting::{Listing, NixSetting, Project, ProjectView, SettingError, load_view};
use tree::EntryKind;

use crate::absent_file::absent_file;
use crate::disk_name::disk_name_list;
use crate::followed_link::{link_target, read_followed};
use crate::own_path::own_path;
use crate::shared_content::SharedContent;
use crate::{OpenError, View};

const BASE_SOURCE_LIST: [&str; 2] = ["base", "extend"];

#[derive(Debug)]
pub(crate) struct ProjectReader<'reader> {
	pub file: &'reader Path,
	pub shared: SharedContent,
}

impl ProjectReader<'_> {
	pub(crate) fn configured_base(
		&self,
		view: &View<'_>,
		nix_setting: Option<&NixSetting>,
	) -> Option<String> {
		let text = match nix_setting {
			None => setting_text(view, self.file).ok()??,
			Some(from_nix) => from_nix.text.clone(),
		};
		if !BASE_SOURCE_LIST.iter().any(|key| text.contains(key)) {
			return None;
		}
		unlisted_project(view, self.file, nix_setting).ok()?.base
	}

	fn content_list(
		&self,
		view: &View<'_>,
		path_list: &[&Path],
	) -> Vec<io::Result<Option<Vec<u8>>>> {
		self.shared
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

	pub(crate) fn project(
		&self,
		view: &View<'_>,
		nix_setting: Option<&NixSetting>,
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
			self.content_list(view, wanted_list)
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
		let listing = Listing {
			path_list: &path_list,
			read_list: &read_list,
		};
		let loaded = load_view(
			self.file,
			ProjectView::new(&|path| setting_text(view, path), Some(listing))
				.with_memory(&self.shared.scan_store(view))
				.with_own_path(&|path| place_of(view, path))
				.with_disk_name(&|folder| disk_name_list(view, folder))
				.with_absence(&|path| absent_file(view, path))
				.with_nix_setting(nix_setting),
		);
		match failure.take() {
			Some(error) => Err(error),
			None => Ok(loaded?),
		}
	}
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

fn place_of(view: &View<'_>, path: &Path) -> Option<PathBuf> {
	if path.is_absolute() {
		return own_path(view.worktree, path).filter(|own| !own.as_os_str().is_empty());
	}
	link_target(view, path).ok().flatten()
}

pub(crate) fn setting_text(view: &View<'_>, path: &Path) -> io::Result<Option<String>> {
	read_followed(view, path)?
		.map(|byte_list| {
			String::from_utf8(byte_list)
				.map_err(|error| io::Error::new(ErrorKind::InvalidData, error))
		})
		.transpose()
}

pub(crate) fn unlisted_project(
	view: &View<'_>,
	file: &Path,
	nix_setting: Option<&NixSetting>,
) -> Result<Project, SettingError> {
	load_view(
		file,
		ProjectView::new(&|path| setting_text(view, path), None)
			.with_own_path(&|path| place_of(view, path))
			.with_absence(&|path| absent_file(view, path))
			.with_nix_setting(nix_setting),
	)
}

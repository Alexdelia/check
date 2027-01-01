use std::fs::{self, DirEntry, FileType, Metadata};
use std::io;
use std::path::Path;

use crate::is_version_store;
use crate::record::path_of;

const REPOSITORY_NAME: &str = ".git";

#[derive(Debug)]
pub(crate) struct FolderContent {
	pub inner_list: Vec<InnerPlace>,
	pub metadata: Metadata,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct InnerPlace {
	pub is_folder: bool,
	pub path: Vec<u8>,
}

impl FolderContent {
	pub(crate) fn read(root: &Path, folder: &[u8]) -> Option<Self> {
		let place = root.join(path_of(folder));
		let metadata = fs::symlink_metadata(&place).ok()?;
		if !metadata.is_dir() {
			return None;
		}
		let mut inner_list = Vec::new();
		for found in fs::read_dir(&place).ok()? {
			let entry = found.ok()?;
			if entry.file_name() == REPOSITORY_NAME {
				if folder.is_empty() {
					continue;
				}
				return None;
			}
			inner_list.extend(inner_place(folder, &entry).ok()?);
		}
		Some(Self {
			inner_list,
			metadata,
		})
	}
}

impl InnerPlace {
	pub(crate) fn listed_name(&self) -> Vec<u8> {
		let end: &[u8] = if self.is_folder { b"/" } else { b"" };
		[self.path.as_slice(), end].concat()
	}
}

fn inner_place(folder: &[u8], entry: &DirEntry) -> io::Result<Option<InnerPlace>> {
	let kind = entry.file_type()?;
	let name = entry.file_name();
	let is_listed = [FileType::is_dir, FileType::is_file, FileType::is_symlink]
		.iter()
		.any(|is_kind| is_kind(&kind));
	if !is_listed || is_version_store(&name, kind.is_dir()) {
		return Ok(None);
	}
	let path = if folder.is_empty() {
		name.as_encoded_bytes().to_vec()
	} else {
		[folder, b"/", name.as_encoded_bytes()].concat()
	};
	Ok(Some(InnerPlace {
		is_folder: kind.is_dir(),
		path,
	}))
}

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write as _};
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};

use crate::removal::removed;

const PERMISSION_MASK: u32 = 0o777;
const PRIVATE_FILE: u32 = 0o600;
const PRIVATE_FOLDER: u32 = 0o700;

#[derive(Debug)]
pub(crate) struct ExactFolder {
	file_map: BTreeMap<PathBuf, Vec<u8>>,
	folder_set: BTreeSet<PathBuf>,
}

impl ExactFolder {
	fn clear_strangers(&self, root: &Path, folder: &Path, kept: &Path) -> io::Result<()> {
		for entry in fs::read_dir(root.join(folder))? {
			let found = entry?;
			let name = folder.join(found.file_name());
			if name == kept {
				continue;
			}
			if !found.file_type()?.is_dir() {
				if !self.file_map.contains_key(&name) {
					removed(&root.join(name))?;
				}
			} else if self.folder_set.contains(&name) {
				self.clear_strangers(root, &name, kept)?;
			} else {
				removed(&root.join(name))?;
			}
		}
		Ok(())
	}

	pub(crate) fn hold(&self, root: &Path, kept: &Path) -> io::Result<()> {
		hold_folder(root)?;
		for folder in &self.folder_set {
			hold_folder(&root.join(folder))?;
		}
		self.clear_strangers(root, Path::new(""), kept)?;
		self.file_map
			.iter()
			.try_for_each(|(name, content)| hold_file(&root.join(name), content))
	}

	pub(crate) fn new(file_map: BTreeMap<PathBuf, Vec<u8>>, folder_list: &[&str]) -> Self {
		let folder_set = file_map
			.keys()
			.flat_map(|name| name.ancestors().skip(1))
			.chain(folder_list.iter().map(Path::new))
			.filter(|folder| *folder != Path::new(""))
			.map(Path::to_path_buf)
			.collect();
		Self {
			file_map,
			folder_set,
		}
	}
}

fn hold_file(path: &Path, content: &[u8]) -> io::Result<()> {
	let is_held = fs::symlink_metadata(path).is_ok_and(|metadata| {
		metadata.is_file() && metadata.permissions().mode() & PERMISSION_MASK == PRIVATE_FILE
	}) && fs::read(path).is_ok_and(|found| found == content);
	if is_held {
		return Ok(());
	}
	removed(path)?;
	OpenOptions::new()
		.create_new(true)
		.mode(PRIVATE_FILE)
		.write(true)
		.open(path)?
		.write_all(content)
}

fn hold_folder(path: &Path) -> io::Result<()> {
	if fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir()) {
		return Ok(());
	}
	removed(path)?;
	DirBuilder::new().mode(PRIVATE_FOLDER).create(path)
}

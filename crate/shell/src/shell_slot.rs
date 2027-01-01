use std::io::{self, ErrorKind};
use std::path::Path;

use lockfile::LockFile;

use crate::key_file::KeyFile;

#[derive(Debug)]
pub(crate) struct ShellSlot<'folder> {
	directory: &'folder Path,
	key: String,
	lock: LockFile,
	name: &'folder str,
}

impl<'folder> ShellSlot<'folder> {
	pub(crate) fn end(self) {
		let file = KeyFile::new(self.directory, &self.key);
		file.remove_temporary();
		drop(self.lock);
		let is_spare = self.key != self.name && KeyFile::new(self.directory, self.name).is_kept();
		if is_spare {
			file.remove_unused();
		} else {
			let _: Option<bool> = LockFile::remove_if_free(&file.lock()).ok();
		}
	}

	pub(crate) fn free(directory: &'folder Path, name: &'folder str) -> io::Result<Self> {
		(0_u32..)
			.find_map(|number| Self::numbered(directory, name, number).transpose())
			.unwrap_or_else(|| Err(ErrorKind::WouldBlock.into()))
	}

	pub(crate) fn key(&self) -> &str {
		&self.key
	}

	fn numbered(
		directory: &'folder Path,
		name: &'folder str,
		number: u32,
	) -> io::Result<Option<Self>> {
		let key = if number == 0 {
			name.to_owned()
		} else {
			format!("{name}-{number}")
		};
		let file = KeyFile::new(directory, &key);
		let Some(lock) = LockFile::try_exclusive(&file.lock())? else {
			return Ok(None);
		};
		file.remove_temporary();
		Ok(Some(Self {
			directory,
			key,
			lock,
			name,
		}))
	}
}

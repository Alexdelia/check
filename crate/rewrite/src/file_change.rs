use std::io;
use std::path::{Path, PathBuf};

use crate::ready_change::{ReadyChange, ReplacedFile};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FileChange {
	pub content: Vec<u8>,
	pub judged: Vec<u8>,
	pub path: PathBuf,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Applied {
	Moved,
	Written,
}

impl FileChange {
	pub fn apply(&self, root: &Path) -> io::Result<Applied> {
		let Some(ready) = ReadyChange::new(self, root)? else {
			return Ok(Applied::Moved);
		};
		ready
			.replace()?
			.map_or(Ok(Applied::Moved), ReplacedFile::settle)
	}
}

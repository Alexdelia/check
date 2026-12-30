use std::fs::{self, DirBuilder, Metadata};
use std::io::{self, ErrorKind};
use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _};
use std::path::Path;

use tempfile::tempfile;

const PRIVATE_MODE: u32 = 0o700;
const SHARED_MODE_BIT_LIST: u32 = 0o077;

pub fn private_parent(folder: &Path) -> io::Result<Metadata> {
	let own = tempfile()?.metadata()?;
	DirBuilder::new()
		.recursive(true)
		.mode(PRIVATE_MODE)
		.create(folder)?;
	let metadata = fs::symlink_metadata(folder)?;
	let is_private = metadata.is_dir()
		&& metadata.uid() == own.uid()
		&& metadata.mode() & SHARED_MODE_BIT_LIST == 0;
	if is_private {
		return Ok(own);
	}
	Err(io::Error::new(
		ErrorKind::PermissionDenied,
		format!(
			"{folder} is not a folder that only this user can open, remove it or set TMPDIR",
			folder = folder.display()
		),
	))
}

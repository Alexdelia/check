use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

pub(crate) fn ensure_real_folder(folder: &Path) -> io::Result<()> {
	made(folder).map_err(|error| {
		io::Error::new(
			error.kind(),
			format!("{folder}: {error}", folder = folder.display()),
		)
	})
}

fn made(folder: &Path) -> io::Result<()> {
	match fs::symlink_metadata(folder) {
		Ok(found) if found.is_dir() => return Ok(()),
		Ok(_) => fs::remove_file(folder)?,
		Err(error) if error.kind() == ErrorKind::NotFound => {}
		Err(error) => return Err(error),
	}
	fs::DirBuilder::new().create(folder)
}

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use once::ContentHash;

const EXECUTE_BIT_SET: u32 = 0o111;
const REFUSED: &str = "refused";
const TOO_MANY_LINKS: i32 = 40;

#[derive(Debug, Default)]
pub(crate) struct DiskFile {
	known_map: Mutex<HashMap<PathBuf, Option<String>>>,
}

impl DiskFile {
	pub(crate) fn value(&self, path: &Path) -> io::Result<Option<String>> {
		let known = self
			.known_map
			.lock()
			.unwrap_or_else(PoisonError::into_inner)
			.get(path)
			.cloned();
		if let Some(value) = known {
			return Ok(value);
		}
		let value = read(path)?;
		drop(
			self.known_map
				.lock()
				.unwrap_or_else(PoisonError::into_inner)
				.insert(path.to_path_buf(), value.clone()),
		);
		Ok(value)
	}
}

fn content_text(path: &Path) -> io::Result<Option<String>> {
	let metadata = fs::metadata(path)?;
	if !metadata.is_file() {
		return Ok(None);
	}
	let hash = File::open(path).and_then(ContentHash::of_reader)?;
	Ok(Some(
		if metadata.permissions().mode() & EXECUTE_BIT_SET == 0 {
			hash.to_string()
		} else {
			format!("executable {hash}")
		},
	))
}

fn read(path: &Path) -> io::Result<Option<String>> {
	content_text(path).or_else(|error| {
		if is_absent(&error) {
			Ok(None)
		} else if error.kind() == ErrorKind::PermissionDenied {
			Ok(Some(REFUSED.to_owned()))
		} else {
			Err(io::Error::new(
				error.kind(),
				format!("{path}: {error}", path = path.display()),
			))
		}
	})
}

fn is_absent(error: &io::Error) -> bool {
	error.raw_os_error() == Some(TOO_MANY_LINKS)
		|| matches!(
			error.kind(),
			ErrorKind::InvalidFilename
				| ErrorKind::InvalidInput
				| ErrorKind::NotADirectory
				| ErrorKind::NotFound
		)
}

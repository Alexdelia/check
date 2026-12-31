use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use once::{Key, KeyEncoder};

use crate::{DartFile, DartTree};

const DART_EXTENSION: &str = "dart";
const DOMAIN: &str = "dart-content";
const LEFT_OUT_LIST: [&str; 2] = [".dart_tool", ".git"];
const LINK_LOOP: i32 = if cfg!(target_os = "linux") { 40 } else { 62 };
const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug)]
pub struct DiskTree<'root> {
	root: &'root Path,
}

impl<'root> DiskTree<'root> {
	#[must_use]
	pub const fn new(root: &'root Path) -> Self {
		Self { root }
	}
}

impl DartTree for DiskTree<'_> {
	fn content(&self, path: &Path) -> io::Result<Option<Key>> {
		Ok(self.read(path)?.map(|file| file.content))
	}

	fn dart_file_list(&self, folder: &Path) -> io::Result<Vec<PathBuf>> {
		let real_root = fs::canonicalize(self.root)?;
		let mut seen_set = BTreeSet::new();
		let mut waiting_list = vec![folder.to_path_buf()];
		let mut found_list = Vec::new();
		while let Some(inner) = waiting_list.pop() {
			let Some(real) = present(fs::canonicalize(self.root.join(&inner)))? else {
				continue;
			};
			let is_outside = inner != folder && !real.starts_with(&real_root);
			if is_outside || !seen_set.insert(real) {
				continue;
			}
			for entry in fs::read_dir(self.root.join(&inner))? {
				let name = entry?.file_name();
				let path = inner.join(&name);
				let is_folder = self.root.join(&path).is_dir();
				if is_folder && !LEFT_OUT_LIST.iter().any(|left_out| name == *left_out) {
					waiting_list.push(path);
					continue;
				}
				if !is_folder && path.extension() == Some(OsStr::new(DART_EXTENSION)) {
					found_list.push(path);
				}
			}
		}
		found_list.sort_unstable();
		Ok(found_list)
	}

	fn read(&self, path: &Path) -> io::Result<Option<DartFile>> {
		let Some(byte_list) = present(fs::read(self.root.join(path)))? else {
			return Ok(None);
		};
		let mut encoder = KeyEncoder::new(DOMAIN, VERSION);
		encoder.push_byte_list(&byte_list);
		Ok(Some(DartFile {
			byte_list,
			content: encoder.key(),
		}))
	}
}

fn present<Value>(result: io::Result<Value>) -> io::Result<Option<Value>> {
	match result {
		Ok(value) => Ok(Some(value)),
		Err(error)
			if matches!(
				error.kind(),
				ErrorKind::InvalidFilename
					| ErrorKind::IsADirectory
					| ErrorKind::NotADirectory
					| ErrorKind::NotFound
			) || error.raw_os_error() == Some(LINK_LOOP) =>
		{
			Ok(None)
		}
		Err(error) => Err(error),
	}
}

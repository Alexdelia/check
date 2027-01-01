use std::io;
use std::path::{Path, PathBuf};

use once::Key;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DartFile {
	pub byte_list: Vec<u8>,
	pub content: Key,
}

pub trait DartTree {
	fn content(&self, path: &Path) -> io::Result<Option<Key>>;

	fn dart_file_list(&self, folder: &Path) -> io::Result<Vec<PathBuf>>;

	fn read(&self, path: &Path) -> io::Result<Option<DartFile>>;
}

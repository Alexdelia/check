use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(crate) struct Inode {
	device: u64,
	number: u64,
}

impl Inode {
	pub(crate) fn of_shared_file(path: &Path) -> Option<Self> {
		fs::symlink_metadata(path)
			.ok()
			.filter(|metadata| metadata.is_file() && metadata.nlink() > 1)
			.map(|metadata| Self {
				device: metadata.dev(),
				number: metadata.ino(),
			})
	}
}

pub(crate) fn shared_set(path_set: &BTreeSet<PathBuf>) -> BTreeSet<Inode> {
	path_set
		.iter()
		.filter_map(|path| Inode::of_shared_file(path))
		.collect()
}

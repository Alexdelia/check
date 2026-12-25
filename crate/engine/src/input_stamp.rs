use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct FileStamp {
	changed: (i64, i64),
	device: u64,
	inode: u64,
	modified: (i64, i64),
	size: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct InputStamp {
	stamp_map: BTreeMap<PathBuf, Option<FileStamp>>,
}

impl InputStamp {
	pub(crate) fn difference(&self, later: &Self) -> Option<PathBuf> {
		self.stamp_map
			.iter()
			.find(|(path, stamp)| later.stamp_map.get(*path) != Some(*stamp))
			.map(|(path, _)| path.clone())
	}

	pub(crate) fn of(root: &Path, input_set: &BTreeSet<PathBuf>) -> Self {
		Self {
			stamp_map: input_set
				.iter()
				.map(|path| (path.clone(), file_stamp(&root.join(path))))
				.collect(),
		}
	}
}

fn file_stamp(path: &Path) -> Option<FileStamp> {
	let metadata = fs::symlink_metadata(path)
		.ok()
		.filter(|metadata| !metadata.is_dir())?;
	Some(FileStamp {
		changed: (metadata.ctime(), metadata.ctime_nsec()),
		device: metadata.dev(),
		inode: metadata.ino(),
		modified: (metadata.mtime(), metadata.mtime_nsec()),
		size: metadata.len(),
	})
}

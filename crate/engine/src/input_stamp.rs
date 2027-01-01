use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

use jiff::Timestamp;

use crate::change_time::is_changed_since;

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
	pub(crate) fn is_newer_than(&self, time: Timestamp) -> bool {
		let limit = (time.as_second(), i64::from(time.subsec_nanosecond()));
		self.stamp_map
			.values()
			.flatten()
			.any(|stamp| stamp.changed > limit)
	}

	pub(crate) fn is_written_since(&self, root: &Path, path: &Path, started: Timestamp) -> bool {
		let place = root.join(path);
		self.stamp_map.get(path).map_or_else(
			|| is_changed_since(&place, started),
			|stamp| file_stamp(&place) != *stamp,
		)
	}

	pub(crate) fn of<'path, L>(root: &Path, path_list: L) -> Self
	where
		L: IntoIterator<Item = &'path PathBuf>,
	{
		Self {
			stamp_map: path_list
				.into_iter()
				.map(|path| (path.clone(), file_stamp(&root.join(path))))
				.collect(),
		}
	}

	pub(crate) fn written_set(&self, root: &Path) -> BTreeSet<PathBuf> {
		self.stamp_map
			.iter()
			.filter(|(path, stamp)| file_stamp(&root.join(path)) != **stamp)
			.map(|(path, _)| path.clone())
			.collect()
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

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

const GIT_STATE_LIST: [&str; 2] = ["HEAD", "index"];
const SAME_MOMENT: Duration = Duration::from_millis(100);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PlaceStamp {
	changed: (i64, i64),
	device: u64,
	inode: u64,
	modified: (i64, i64),
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct Stir {
	pub folder_set: BTreeSet<PathBuf>,
	pub is_git_moved: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct FolderWatch {
	git_map: BTreeMap<PathBuf, Option<PlaceStamp>>,
	stamp_map: BTreeMap<PathBuf, Option<PlaceStamp>>,
	started: SystemTime,
}

impl Default for FolderWatch {
	fn default() -> Self {
		Self {
			git_map: BTreeMap::new(),
			stamp_map: BTreeMap::new(),
			started: SystemTime::UNIX_EPOCH,
		}
	}
}

impl FolderWatch {
	pub(crate) fn of(
		root: &Path,
		git_dir: Option<&Path>,
		folder_set: BTreeSet<PathBuf>,
		started: SystemTime,
	) -> Self {
		if folder_set.is_empty() {
			return Self::default();
		}
		Self {
			git_map: git_dir
				.into_iter()
				.flat_map(|folder| GIT_STATE_LIST.map(|name| folder.join(name)))
				.map(|path| {
					let stamp = place_stamp(&path);
					(path, stamp)
				})
				.collect(),
			stamp_map: folder_set
				.into_iter()
				.map(|folder| {
					let stamp = place_stamp(&root.join(&folder));
					(folder, stamp)
				})
				.collect(),
			started,
		}
	}

	pub(crate) fn stir(&self, root: &Path) -> Stir {
		let is_git_moved = moved_iter(&self.git_map, Path::new("")).next().is_some();
		Stir {
			folder_set: moved_iter(&self.stamp_map, root)
				.filter(|folder| {
					is_git_moved
						|| !gained_a_file(&root.join(folder), self.started).unwrap_or(false)
				})
				.cloned()
				.collect(),
			is_git_moved,
		}
	}
}

fn gained_a_file(folder: &Path, started: SystemTime) -> io::Result<bool> {
	let metadata = fs::symlink_metadata(folder)?;
	let since_epoch = Duration::new(
		u64::try_from(metadata.ctime()).unwrap_or_default(),
		u32::try_from(metadata.ctime_nsec()).unwrap_or_default(),
	);
	let Some(changed) = SystemTime::UNIX_EPOCH.checked_add(since_epoch) else {
		return Ok(false);
	};
	for entry in fs::read_dir(folder)? {
		let born = entry?.metadata()?.created()?;
		let distance = changed
			.duration_since(born)
			.unwrap_or_else(|error| error.duration());
		if born > started && distance <= SAME_MOMENT {
			return Ok(true);
		}
	}
	Ok(false)
}

fn moved_iter<'watch>(
	stamp_map: &'watch BTreeMap<PathBuf, Option<PlaceStamp>>,
	root: &'watch Path,
) -> impl Iterator<Item = &'watch PathBuf> {
	stamp_map
		.iter()
		.filter(move |(path, stamp)| place_stamp(&root.join(path)) != **stamp)
		.map(|(path, _)| path)
}

fn place_stamp(path: &Path) -> Option<PlaceStamp> {
	let metadata = fs::symlink_metadata(path).ok()?;
	Some(PlaceStamp {
		changed: (metadata.ctime(), metadata.ctime_nsec()),
		device: metadata.dev(),
		inode: metadata.ino(),
		modified: (metadata.mtime(), metadata.mtime_nsec()),
	})
}

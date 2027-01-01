use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};

const TOP: &str = "TOP";

#[derive(Debug, Default)]
pub(crate) struct DiskState(BTreeMap<PathBuf, (u64, i64, i64)>);

impl DiskState {
	fn add(&mut self, folder: &Path, name: &Path) {
		for entry in fs::read_dir(folder).unwrap().map(Result::unwrap) {
			let state = entry.metadata().unwrap();
			let inside = name.join(entry.file_name());
			if state.is_dir() {
				self.add(&entry.path(), &inside);
			}
			let (second, nanosecond) = if state.is_dir() {
				(0, 0)
			} else {
				(state.ctime(), state.ctime_nsec())
			};
			let seen = (state.ino(), second, nanosecond);
			assert_eq!(self.0.insert(inside, seen), None);
		}
	}

	pub(crate) fn difference(&self, later: &Self) -> BTreeSet<PathBuf> {
		self.0
			.keys()
			.chain(later.0.keys())
			.filter(|path| self.0.get(*path) != later.0.get(*path))
			.cloned()
			.collect()
	}

	pub(crate) fn lacks(&self, path: &Path) -> bool {
		path.starts_with(TOP) && !self.0.contains_key(path)
	}

	pub(crate) fn of(folder: &Path) -> Self {
		let mut state = Self::default();
		state.add(folder, Path::new(TOP));
		state
	}
}

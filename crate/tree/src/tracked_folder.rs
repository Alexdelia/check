use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};

use crate::index_file::{IndexFile, IndexedFile};

#[derive(Debug)]
pub(crate) struct TrackedFolder<'index> {
	digest_map: HashMap<&'index [u8], u64>,
}

impl<'index> TrackedFolder<'index> {
	fn add(&mut self, folder: &'index [u8], name_digest: u64) {
		let total = self.digest_map.entry(folder).or_default();
		*total = total.wrapping_add(name_digest);
	}

	pub(crate) fn contains(&self, folder: &[u8]) -> bool {
		self.digest_map.contains_key(folder)
	}

	pub(crate) fn count(&self) -> usize {
		self.digest_map.len()
	}

	pub(crate) fn name_digest(&self, folder: &[u8]) -> u64 {
		self.digest_map.get(folder).copied().unwrap_or_default()
	}

	pub(crate) fn of(index: &'index IndexFile) -> Self {
		let mut found = Self {
			digest_map: HashMap::from([(b"".as_slice(), 0)]),
		};
		let mut current: (&[u8], u64) = (b"", 0);
		for file in index.file_list() {
			let path = index.path(file);
			let folder = parent(path);
			if folder != current.0 {
				found.add(current.0, current.1);
				found.reach(folder);
				current = (folder, 0);
			}
			current.1 = current.1.wrapping_add(name_digest(path, file));
		}
		found.add(current.0, current.1);
		found
	}

	pub(crate) fn path_list(&self) -> Vec<&'index [u8]> {
		let mut path_list: Vec<&[u8]> = self.digest_map.keys().copied().collect();
		path_list.sort_unstable();
		path_list
	}

	fn reach(&mut self, folder: &'index [u8]) {
		let mut above = folder;
		while !above.is_empty() && !self.contains(above) {
			self.add(above, 0);
			above = parent(above);
		}
	}
}

fn name_digest(path: &[u8], file: &IndexedFile) -> u64 {
	let mut hasher = DefaultHasher::new();
	(path, file.is_submodule()).hash(&mut hasher);
	hasher.finish()
}

pub(crate) fn parent(path: &[u8]) -> &[u8] {
	path.iter()
		.rposition(|byte| *byte == b'/')
		.and_then(|end| path.get(..end))
		.unwrap_or_default()
}

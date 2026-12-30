use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

use crate::{Entry, EntryKind, ObjectFormat, ObjectId};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Tree {
	entry_list: Vec<(PathBuf, Entry)>,
}

impl Tree {
	#[must_use]
	pub fn contains(&self, path: &Path) -> bool {
		self.get(path).is_some()
	}

	#[must_use]
	pub(crate) fn content_id(&self, format: ObjectFormat) -> ObjectId {
		let mut listing = Vec::new();
		for (path, entry) in self.iter() {
			let header = format!("{kind:?} {id} ", id = entry.id, kind = entry.kind);
			listing.extend_from_slice(header.as_bytes());
			listing.extend_from_slice(path.as_os_str().as_bytes());
			listing.push(0);
		}
		ObjectId::of_blob(format, &listing)
	}

	#[must_use]
	pub fn difference(&self, base: &Self) -> BTreeSet<PathBuf> {
		let present = self
			.iter()
			.filter(|located| base.get(located.0) != Some(located.1));
		let deleted = base.iter().filter(|located| !self.contains(located.0));
		present
			.chain(deleted)
			.map(|(path, _)| path.to_path_buf())
			.collect()
	}

	#[must_use]
	pub fn from_entry_list(mut entry_list: Vec<(PathBuf, Entry)>) -> Self {
		entry_list.reverse();
		entry_list.sort_by(|left, right| by_byte(&left.0, &right.0));
		entry_list.dedup_by(|later, kept| by_byte(&later.0, &kept.0).is_eq());
		Self { entry_list }
	}

	#[must_use]
	pub fn get(&self, path: &Path) -> Option<&Entry> {
		self.entry_list
			.binary_search_by(|located| by_byte(&located.0, path))
			.ok()
			.and_then(|position| self.entry_list.get(position))
			.map(|located| &located.1)
	}

	#[must_use]
	pub fn has_folder(&self, path: &Path) -> bool {
		let start = path.join("");
		let position = self
			.entry_list
			.partition_point(|located| by_byte(&located.0, &start).is_lt());
		self.entry_list
			.get(position)
			.is_some_and(|located| located.0.starts_with(path))
	}

	#[must_use]
	pub const fn is_empty(&self) -> bool {
		self.entry_list.is_empty()
	}

	pub fn iter(&self) -> impl Iterator<Item = (&Path, &Entry)> {
		self.entry_list
			.iter()
			.map(|located| (located.0.as_path(), &located.1))
	}

	#[must_use]
	pub const fn len(&self) -> usize {
		self.entry_list.len()
	}

	#[must_use]
	pub fn submodule_around<'path>(&self, path: &'path Path) -> Option<&'path Path> {
		path.ancestors().skip(1).find(|folder| {
			self.get(folder)
				.is_some_and(|entry| entry.kind == EntryKind::Submodule)
		})
	}
}

fn by_byte(left: &Path, right: &Path) -> Ordering {
	left.as_os_str()
		.as_bytes()
		.cmp(right.as_os_str().as_bytes())
}

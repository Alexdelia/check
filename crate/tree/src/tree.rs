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
	pub fn below(&self, folder: &Path) -> impl Iterator<Item = (&Path, &Entry)> {
		let start = if folder.as_os_str().is_empty() {
			PathBuf::new()
		} else {
			folder.join("")
		};
		let position = self
			.entry_list
			.partition_point(|located| by_byte(&located.0, &start).is_lt());
		self.entry_list
			.get(position..)
			.unwrap_or_default()
			.iter()
			.take_while(move |located| {
				located
					.0
					.as_os_str()
					.as_bytes()
					.starts_with(start.as_os_str().as_bytes())
			})
			.map(|located| (located.0.as_path(), &located.1))
	}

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
		let mut path_set = BTreeSet::new();
		let mut base_iter = base.entry_list.iter().peekable();
		for (path, entry) in &self.entry_list {
			while let Some((gone, _)) = base_iter.next_if(|(other, _)| by_byte(other, path).is_lt())
			{
				let _: bool = path_set.insert(gone.clone());
			}
			let before = base_iter.next_if(|(other, _)| by_byte(other, path).is_eq());
			if before.is_none_or(|(_, known)| known != entry) {
				let _: bool = path_set.insert(path.clone());
			}
		}
		path_set.extend(base_iter.map(|(gone, _)| gone.clone()));
		path_set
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
		self.position(path)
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

	pub(crate) fn position(&self, path: &Path) -> Option<usize> {
		self.entry_list
			.binary_search_by(|located| by_byte(&located.0, path))
			.ok()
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

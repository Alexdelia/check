use std::fs;
use std::path::{Path, PathBuf};

use crate::Access;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Annex {
	pub above_list: Vec<(PathBuf, PathBuf)>,
	pub folder_list: Vec<PathBuf>,
	pub moved_list: Vec<(PathBuf, PathBuf)>,
	pub origin: PathBuf,
	pub place: PathBuf,
}

impl Annex {
	#[must_use]
	pub fn above(&self, path: &Path) -> Option<PathBuf> {
		if path.starts_with(&self.place) {
			return None;
		}
		moved(&self.above_list, path)
			.filter(|origin| !self.above_list.iter().any(|(_, folder)| folder == origin))
	}

	#[must_use]
	pub fn holds(&self, name: &Path) -> bool {
		self.folder_list
			.iter()
			.any(|folder| name.starts_with(folder))
	}

	pub(crate) fn is_copied(&self, path: &Path) -> bool {
		self.is_in_the_copy(fs::canonicalize(path).as_deref().unwrap_or(path))
	}

	pub(crate) fn is_copied_name(&self, path: &Path) -> bool {
		let folder = path.parent().and_then(|above| fs::canonicalize(above).ok());
		let found = folder.zip(path.file_name());
		found.is_some_and(|(above, name)| self.is_in_the_copy(&above.join(name)))
	}

	fn is_in_the_copy(&self, real: &Path) -> bool {
		let place = fs::canonicalize(&self.place);
		place.is_ok_and(|folder| real.starts_with(&folder))
			|| self
				.moved_list
				.iter()
				.any(|(copy, _)| real == *copy && copy.is_file())
	}

	#[must_use]
	pub fn name<'path>(&self, absolute: &'path Path) -> Option<&'path Path> {
		absolute
			.strip_prefix(&self.origin)
			.ok()
			.filter(|name| self.holds(name))
	}

	#[must_use]
	pub fn origin_of(&self, path: &Path, access: Access) -> Option<PathBuf> {
		moved(&self.moved_list, path)
			.or_else(|| self.above(path).filter(|_| access != Access::List))
	}
}

fn moved(moved_list: &[(PathBuf, PathBuf)], path: &Path) -> Option<PathBuf> {
	moved_list.iter().find_map(|(place, origin)| {
		let inside = path.strip_prefix(place).ok()?;
		Some(if inside.as_os_str().is_empty() {
			origin.clone()
		} else {
			origin.join(inside)
		})
	})
}

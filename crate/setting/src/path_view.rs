use std::cell::OnceCell;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

use globset::{Candidate, GlobSet};

use crate::LetterSet;

pub(crate) struct PathView<'path> {
	parent_list: OnceCell<Vec<Candidate<'path>>>,
	path: &'path Path,
	whole: Candidate<'path>,
}

impl<'path> PathView<'path> {
	pub(crate) fn covered_by(
		&self,
		path_set: &GlobSet,
		directory_set: &GlobSet,
		letter_set: &LetterSet,
	) -> bool {
		path_set.is_match_candidate(&self.whole)
			|| letter_set.matches(self.path)
			|| (!directory_set.is_empty()
				&& self
					.parent_list
					.get_or_init(|| parent_list(self.path))
					.iter()
					.any(|parent| directory_set.is_match_candidate(parent)))
	}

	pub(crate) fn new(path: &'path Path) -> Self {
		Self {
			parent_list: OnceCell::new(),
			path,
			whole: Candidate::new(path),
		}
	}

	pub(crate) const fn path(&self) -> &Path {
		self.path
	}
}

fn parent_list(path: &Path) -> Vec<Candidate<'_>> {
	path.ancestors()
		.skip(1)
		.map(|parent| Candidate::from_bytes(parent.as_os_str().as_bytes()))
		.collect()
}

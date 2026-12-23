use std::path::Path;

use globset::GlobSet;

use crate::LetterSet;
use crate::glob_cache::GlobCache;
use crate::path_view::PathView;
use crate::pattern::Pattern;

#[derive(Clone, Debug, Default)]
pub struct PatternSet {
	pub directory: GlobSet,
	pub letter: LetterSet,
	pub path: GlobSet,
}

impl PatternSet {
	pub(crate) fn build(cache: &GlobCache, pattern_list: &[Pattern]) -> Result<Self, String> {
		let directory = pattern_list
			.iter()
			.filter_map(|pattern| pattern.directory.as_ref());
		let letter = pattern_list.iter().flat_map(|pattern| &pattern.letter_list);
		let path = pattern_list
			.iter()
			.filter_map(|pattern| pattern.path.as_ref());
		Ok(Self {
			directory: cache.set(directory)?,
			letter: LetterSet::build(letter)?,
			path: cache.set(path)?,
		})
	}

	pub(crate) fn covers(&self, view: &PathView<'_>) -> bool {
		view.covered_by(&self.path, &self.directory, &self.letter)
	}

	#[must_use]
	pub fn matches(&self, path: &Path) -> bool {
		self.covers(&PathView::new(path))
	}
}

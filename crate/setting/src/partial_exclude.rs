use std::path::Path;

use crate::PatternSet;
use crate::glob_cache::GlobCache;
use crate::path_view::PathView;
use crate::pattern::{Pattern, is_negated, pattern_list};

#[derive(Clone, Debug, Default)]
pub struct PartialExclude {
	pub exclude: PatternSet,
	pub keep: PatternSet,
	pub pattern_list: Vec<String>,
}

impl PartialExclude {
	pub(crate) fn build(cache: &GlobCache, text_list: &[String]) -> Result<Self, String> {
		let (keep, taken) = split(text_list)?;
		Ok(Self {
			exclude: PatternSet::build(cache, &taken)?,
			keep: PatternSet::build(cache, &keep)?,
			pattern_list: text_list.to_vec(),
		})
	}

	#[must_use]
	pub fn excludes(&self, path: &Path) -> bool {
		self.takes(&PathView::new(path))
	}

	pub(crate) fn gives_back(&self) -> bool {
		gives_back(&self.pattern_list)
	}

	pub(crate) fn takes(&self, view: &PathView<'_>) -> bool {
		self.exclude.covers(view) && !self.keep.covers(view)
	}
}

pub(crate) fn gives_back(text_list: &[String]) -> bool {
	text_list.iter().any(|text| is_negated(text))
}

pub(crate) fn split(text_list: &[String]) -> Result<(Vec<Pattern>, Vec<Pattern>), String> {
	Ok(pattern_list(text_list)?
		.into_iter()
		.partition(|pattern| pattern.negated))
}

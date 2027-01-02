use std::path::Path;

use crate::glob_cache::GlobCache;
use crate::path_choice::PathChoice;
use crate::path_view::PathView;
use crate::pattern::{Pattern, is_negated, pattern_list};
use crate::{PathRegex, PatternSet};

#[derive(Clone, Debug, Default)]
pub struct PartialExclude {
	pub exclude: PatternSet,
	pub keep: PatternSet,
	pub pattern_list: Vec<String>,
	pub regex_list: Vec<PathRegex>,
}

impl PartialExclude {
	pub(crate) fn build(cache: &GlobCache, choice: &PathChoice) -> Result<Self, String> {
		let (keep, taken) = split(&choice.glob_list)?;
		Ok(Self {
			exclude: PatternSet::build(cache, &taken)?,
			keep: PatternSet::build(cache, &keep)?,
			pattern_list: choice.glob_list.clone(),
			regex_list: choice.regex_list.clone(),
		})
	}

	#[must_use]
	pub fn excludes(&self, path: &Path) -> bool {
		self.takes(&PathView::new(path))
	}

	pub(crate) const fn is_empty(&self) -> bool {
		self.pattern_list.is_empty() && self.regex_list.is_empty()
	}

	pub(crate) fn is_plain(&self) -> bool {
		self.regex_list.is_empty() && !self.pattern_list.iter().any(|text| is_negated(text))
	}

	pub(crate) fn is_unsure(&self, view: &PathView<'_>) -> bool {
		self.regex_list
			.iter()
			.any(|regex| regex.gave_up(view.path()))
			&& !self.keep.covers(view)
	}

	pub(crate) fn takes(&self, view: &PathView<'_>) -> bool {
		(self.exclude.covers(view)
			|| self
				.regex_list
				.iter()
				.any(|regex| regex.finds(view.path()) == Some(true)))
			&& !self.keep.covers(view)
	}
}

pub(crate) fn split(text_list: &[String]) -> Result<(Vec<Pattern>, Vec<Pattern>), String> {
	Ok(pattern_list(text_list)?
		.into_iter()
		.partition(|pattern| pattern.negated))
}

use std::path::Path;

use crate::PathRegex;
use crate::glob_cache::GlobCache;
use crate::path_choice::PathChoice;
use crate::path_view::PathView;
use crate::pattern::is_negated;
use crate::pattern_order::{LastPattern, PatternOrder};

#[derive(Clone, Debug, Default)]
pub struct PartialExclude {
	pub order: PatternOrder,
	pub pattern_list: Vec<String>,
	pub regex_list: Vec<PathRegex>,
}

impl PartialExclude {
	pub(crate) fn build(cache: &GlobCache, choice: &PathChoice) -> Result<Self, String> {
		Ok(Self {
			order: PatternOrder::build(cache, &choice.glob_list)?,
			pattern_list: choice.glob_list.clone(),
			regex_list: choice.regex_list.clone(),
		})
	}

	#[must_use]
	pub fn excludes(&self, path: &Path) -> bool {
		self.takes(&PathView::new(path))
	}

	pub(crate) fn is_plain(&self) -> bool {
		self.regex_list.is_empty() && !self.pattern_list.iter().any(|text| is_negated(text))
	}

	pub(crate) fn is_unsure(&self, view: &PathView<'_>) -> bool {
		self.regex_list
			.iter()
			.any(|regex| regex.gave_up(view.path()))
			&& self.order.last(view).is_none()
	}

	pub(crate) fn takes(&self, view: &PathView<'_>) -> bool {
		self.order.last(view).map_or_else(
			|| {
				self.regex_list
					.iter()
					.any(|regex| regex.finds(view.path()) == Some(true))
			},
			|last| last == LastPattern::Names,
		)
	}
}

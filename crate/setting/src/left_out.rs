use std::path::Path;

use crate::glob_cache::GlobCache;
use crate::glob_scan::GlobScan;
use crate::path_view::PathView;
use crate::pattern::is_negated;
use crate::pattern_order::{LastPattern, PatternOrder};

const HOME_FOLDER: &str = "~/";
const NEGATION: char = '!';

#[derive(Clone, Debug, Default)]
pub struct LeftOut {
	every_file: Place,
	named_file: Place,
}

#[derive(Clone, Debug, Default)]
struct Place {
	home: PatternOrder,
	project: PatternOrder,
}

impl LeftOut {
	pub(crate) fn build(cache: &GlobCache, given_list: &[String]) -> Result<Self, String> {
		let spares_a_named_file =
			|text: &String| is_negated(text) && GlobScan::of(text).holds_wildcard();
		let literal_list: Vec<String> = given_list
			.iter()
			.filter(|text| !spares_a_named_file(text))
			.cloned()
			.collect();
		Ok(Self {
			every_file: Place::build(cache, given_list)?,
			named_file: Place::build(cache, &literal_list)?,
		})
	}

	const fn place(&self, is_named: bool) -> &Place {
		if is_named {
			&self.named_file
		} else {
			&self.every_file
		}
	}

	#[must_use]
	pub fn takes_from_home(&self, below_home: &Path, is_named: bool) -> bool {
		takes(
			&self.place(is_named).home,
			&Path::new(HOME_FOLDER).join(below_home),
		)
	}

	#[must_use]
	pub fn takes_from_project(&self, below_root: &Path, is_named: bool) -> bool {
		takes(&self.place(is_named).project, below_root)
	}
}

impl Place {
	fn build(cache: &GlobCache, given_list: &[String]) -> Result<Self, String> {
		let (home_list, project_list): (Vec<String>, Vec<String>) =
			given_list.iter().cloned().partition(|text| {
				text.strip_prefix(NEGATION)
					.unwrap_or(text)
					.starts_with(HOME_FOLDER)
			});
		Ok(Self {
			home: PatternOrder::build(cache, &home_list)?,
			project: PatternOrder::build(cache, &project_list)?,
		})
	}
}

fn takes(order: &PatternOrder, path: &Path) -> bool {
	order.last(&PathView::new(path)) == Some(LastPattern::TakesAway)
}

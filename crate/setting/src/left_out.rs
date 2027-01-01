use std::path::Path;

use crate::PatternSet;
use crate::glob_cache::GlobCache;
use crate::pattern::pattern_list;

const HOME_FOLDER: &str = "~/";

#[derive(Clone, Debug, Default)]
pub struct LeftOut {
	home: PatternSet,
	project: PatternSet,
}

impl LeftOut {
	pub(crate) fn build(cache: &GlobCache, taken_list: &[String]) -> Result<Self, String> {
		let (home_list, project_list): (Vec<String>, Vec<String>) = taken_list
			.iter()
			.cloned()
			.partition(|text| text.starts_with(HOME_FOLDER));
		Ok(Self {
			home: PatternSet::build(cache, &pattern_list(&home_list)?)?,
			project: PatternSet::build(cache, &pattern_list(&project_list)?)?,
		})
	}

	#[must_use]
	pub fn takes_from_home(&self, below_home: &Path) -> bool {
		self.home.matches(&Path::new(HOME_FOLDER).join(below_home))
	}

	#[must_use]
	pub fn takes_from_project(&self, below_root: &Path) -> bool {
		self.project.matches(below_root)
	}
}

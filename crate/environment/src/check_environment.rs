use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fmt::{self, Debug, Formatter};
use std::path::PathBuf;

use crate::Place;
use crate::recipe::Recipe;
use crate::withheld::named_list;

#[derive(Clone, Default, Eq, PartialEq)]
pub struct CheckEnvironment {
	pub link_list: Vec<PathBuf>,
	pub missing_list: Vec<String>,
	pub part_map: BTreeMap<String, String>,
	pub(crate) recipe: Recipe,
	pub(crate) withheld_set: BTreeSet<String>,
}

impl CheckEnvironment {
	#[must_use]
	pub fn variable_list(&self, place: &Place<'_>) -> Vec<(OsString, OsString)> {
		self.recipe
			.variable_map(place, !self.link_list.is_empty())
			.into_iter()
			.collect()
	}

	#[must_use]
	pub fn withheld_list(&self, text: &str) -> Vec<String> {
		named_list(&self.withheld_set, text)
	}
}

impl Debug for CheckEnvironment {
	fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
		f.debug_struct("CheckEnvironment")
			.field("link_list", &self.link_list)
			.field("missing_list", &self.missing_list)
			.field("part_map", &self.part_map)
			.finish_non_exhaustive()
	}
}

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use crate::{Place, Recipe};

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CheckEnvironment {
	pub link_list: Vec<PathBuf>,
	pub missing_list: Vec<String>,
	pub part_map: BTreeMap<String, String>,
	pub project_program_list: Vec<PathBuf>,
	pub recipe: Recipe,
}

impl CheckEnvironment {
	#[must_use]
	pub fn variable_list(&self, place: &Place<'_>) -> Vec<(OsString, OsString)> {
		self.recipe.variable_list(place, !self.link_list.is_empty())
	}

	#[must_use]
	pub fn withheld_list(&self, text: &str) -> Vec<String> {
		self.recipe.withheld_list(text)
	}
}

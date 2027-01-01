use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;

use jiff::Timestamp;
use once::{KeyEncoder, Store};

use crate::memo::Memo;
use crate::python_package::fresh_library_text;
use crate::{PackagePart, Place, Recipe, SharedPackage};

const BUILD_DOMAIN: &str = "check build environment";
const BUILD_VERSION: u32 = 1;
const PROGRAM_PREFIX: &str = "program ";

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CheckEnvironment {
	pub guessed: Option<String>,
	pub link_list: Vec<PathBuf>,
	pub missing_list: Vec<String>,
	pub package_part: PackagePart,
	pub part_map: BTreeMap<String, String>,
	pub project_program_list: Vec<PathBuf>,
	pub recipe: Recipe,
	pub shared: SharedPackage,
	pub uncompared: Option<String>,
	pub warning_list: Vec<String>,
}

impl CheckEnvironment {
	#[must_use]
	pub fn build_text(&self) -> String {
		let mut encoder = KeyEncoder::new(BUILD_DOMAIN, BUILD_VERSION);
		for (name, text) in &self.part_map {
			if !name.starts_with(PROGRAM_PREFIX) {
				encoder.push_text(name);
				encoder.push_text(text);
			}
		}
		encoder.key().to_string()
	}

	#[must_use]
	pub fn moved_package(&self, now: Timestamp, store: &Store) -> Option<String> {
		self.package_part
			.difference(&self.part_map, Memo { now, store }, fresh_library_text)
	}

	#[must_use]
	pub fn variable_list(&self, place: &Place<'_>) -> Vec<(OsString, OsString)> {
		self.recipe.variable_list(place, !self.link_list.is_empty())
	}

	#[must_use]
	pub fn withheld_list(&self, text: &str) -> Vec<String> {
		self.recipe.withheld_list(text)
	}
}

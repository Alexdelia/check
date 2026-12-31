mod biome_extend;
mod biome_reach;
#[cfg(test)]
mod biome_reach_test;
mod byte_size;
mod cargo;
mod cargo_reach;
#[cfg(test)]
mod cargo_reach_test;
#[cfg(test)]
mod cargo_test;
mod catalog;
#[cfg(test)]
mod catalog_test;
mod clippy;
#[cfg(test)]
mod command_test;
#[cfg(test)]
mod config_test;
mod container;
mod dependency;
mod edition;
mod edition_group;
#[cfg(test)]
mod edition_group_test;
#[cfg(test)]
mod edition_test;
mod extended_config;
#[cfg(test)]
mod extended_config_test;
#[cfg(test)]
mod file_test;
#[cfg(test)]
mod format_test;
mod git_ignore;
mod jsonc;
#[cfg(test)]
mod jsonc_test;
mod license_file;
#[cfg(test)]
mod license_file_test;
#[cfg(test)]
mod loader_test;
#[cfg(test)]
mod lookup_test;
mod lua;
#[cfg(test)]
mod naming_key_test;
mod nearest_config;
mod nix;
#[cfg(test)]
mod option_test;
mod option_value;
mod outline;
mod outside_package;
#[cfg(test)]
mod outside_package_test;
#[cfg(test)]
mod parser_test;
mod policy;
mod python;
mod rustfmt;
mod shell;
mod shell_source;
#[cfg(test)]
mod shell_source_test;
mod taplo_config;
#[cfg(test)]
mod test_support;
mod text;
mod tombi_schema;
#[cfg(test)]
mod tombi_schema_test;
mod toml_file;
mod tool_argv;
mod web;
mod workflow;
mod workflow_source;
#[cfg(test)]
mod workflow_source_test;
mod yaml;
mod yaml_name;
#[cfg(test)]
mod yaml_name_test;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{CacheRule, Kind, ProjectView, Stage, UnitRule};

pub use cargo::cargo_code;
pub use catalog::{preset, preset_list};

const EVERY_FILE: &str = "**";
pub const FILE_PLACEHOLDER: &str = "{file}";
pub const ROOT_PLACEHOLDER: &str = "{root}";
pub const VARIANT_PLACEHOLDER: &str = "{variant}";

#[derive(Clone, Copy, Debug)]
pub struct Preset {
	pub build: fn(&PresetInput<'_>) -> Result<Kind, String>,
	pub cache: CacheRule,
	pub config_detect: &'static [&'static str],
	pub config_place: &'static [&'static str],
	pub description: &'static str,
	pub detect: &'static [&'static str],
	pub env: &'static [&'static str],
	pub file: PresetFile,
	pub hint: Option<&'static str>,
	pub lane: Option<&'static str>,
	pub name: &'static str,
	pub network: bool,
	pub option: &'static [&'static str],
	pub program: Option<&'static str>,
	pub reach: fn(&PresetInput<'_>) -> PresetReach,
	pub slot: Option<u32>,
	pub stage: Stage,
	pub unit: PresetUnit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PresetUnit {
	File,
	Project,
}

#[derive(Clone, Copy, Debug)]
pub struct PresetFile {
	pub exclude: &'static [&'static str],
	pub include: &'static [&'static str],
	pub shebang: &'static [&'static str],
	pub text: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PresetReach {
	pub directory_list: Option<Vec<PathBuf>>,
	pub input_list: Vec<String>,
	pub named: bool,
	pub path_set: Option<Arc<BTreeSet<PathBuf>>>,
	pub whole: bool,
}

pub struct PresetInput<'input> {
	pub argument: Option<&'input [String]>,
	pub config: Option<&'input Path>,
	pub directory: &'input Path,
	pub option_map: &'input BTreeMap<String, toml::Value>,
	pub project: &'input ProjectView<'input>,
	pub read: &'input dyn Fn(&Path) -> Option<String>,
}

impl PresetReach {
	pub(crate) fn every_file() -> Self {
		Self {
			input_list: vec![EVERY_FILE.to_owned()],
			..Self::default()
		}
	}
}

impl From<PresetUnit> for UnitRule {
	fn from(unit: PresetUnit) -> Self {
		match unit {
			PresetUnit::File => Self::File,
			PresetUnit::Project => Self::Project,
		}
	}
}

impl PresetInput<'_> {
	#[must_use]
	pub fn config_argument(&self) -> Option<String> {
		self.config.map(tool_argv::rooted)
	}
}

impl fmt::Debug for PresetInput<'_> {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		f.debug_struct("PresetInput")
			.field("argument", &self.argument)
			.field("config", &self.config)
			.field("directory", &self.directory)
			.field("option_map", &self.option_map)
			.finish_non_exhaustive()
	}
}

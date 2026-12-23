mod byte_size;
mod cargo;
mod catalog;
#[cfg(test)]
mod catalog_test;
#[cfg(test)]
mod command_test;
#[cfg(test)]
mod config_test;
mod container;
mod dependency;
mod edition;
#[cfg(test)]
mod edition_test;
#[cfg(test)]
mod file_test;
#[cfg(test)]
mod format_test;
#[cfg(test)]
mod loader_test;
#[cfg(test)]
mod lookup_test;
mod lua;
mod nearest_config;
mod nix;
#[cfg(test)]
mod option_test;
mod option_value;
mod outline;
#[cfg(test)]
mod parser_test;
mod policy;
mod python;
mod rustfmt;
mod shell;
mod taplo_config;
#[cfg(test)]
mod test_support;
mod text;
mod toml_file;
mod tool_argv;
mod web;
mod workflow;
mod yaml;

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use crate::{CacheRule, Kind, Stage, UnitRule};

pub use catalog::{preset, preset_list};

pub const FILE_PLACEHOLDER: &str = "{file}";
pub const ROOT_PLACEHOLDER: &str = "{root}";
pub const VARIANT_PLACEHOLDER: &str = "{variant}";

#[derive(Clone, Copy, Debug)]
pub struct Preset {
	pub build: fn(&PresetInput<'_>) -> Result<Kind, String>,
	pub cache: CacheRule,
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

pub struct PresetInput<'input> {
	pub argument: Option<&'input [String]>,
	pub config: Option<&'input Path>,
	pub directory: &'input Path,
	pub option_map: &'input BTreeMap<String, toml::Value>,
	pub read: &'input dyn Fn(&Path) -> Option<String>,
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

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
mod dependency;
mod edition;
mod edition_group;
#[cfg(test)]
mod edition_group_test;
#[cfg(test)]
mod edition_test;
mod exclude_given;
mod extended_config;
#[cfg(test)]
mod extended_config_test;
#[cfg(test)]
mod file_test;
mod flake_output;
mod follower;
#[cfg(test)]
mod format_test;
mod gitleaks_extend;
pub(crate) mod given_config;
#[cfg(test)]
mod given_config_test;
#[cfg(test)]
mod home_config_test;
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
#[cfg(test)]
mod naming_key_test;
mod nearest_config;
#[cfg(test)]
mod option_test;
mod option_value;
mod outside_package;
#[cfg(test)]
mod outside_package_test;
#[cfg(test)]
mod parser_test;
mod policy;
#[cfg(test)]
mod policy_option_test;
mod preset_code;
mod preset_file;
mod preset_judge;
mod preset_section;
#[cfg(test)]
mod preset_subject_test;
mod preset_tool;
mod replacement;
#[cfg(test)]
mod replacement_test;
#[cfg(test)]
mod resolution_test;
mod ruff_extend;
mod rustfmt;
mod shell_source;
#[cfg(test)]
mod shell_source_test;
mod statix_config;
mod taplo_config;
#[cfg(test)]
mod test_support;
mod tombi_schema;
#[cfg(test)]
mod tombi_schema_test;
mod tool_argv;
mod tool_template;
mod workflow_source;
#[cfg(test)]
mod workflow_source_test;
mod yaml_name;
#[cfg(test)]
mod yaml_name_test;
mod yamllint_extend;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{CacheRule, Kind, ProjectView, Stage, Subject, UnitFolder, UnitRule};

pub use cargo::cargo_code;
pub(crate) use catalog::Catalog;
pub use catalog::{preset, preset_list, preset_name_list};
#[cfg(test)]
pub(crate) use preset_file::parsed;
pub use preset_judge::PresetJudge;
pub(crate) use preset_judge::{Plain, PresetBuild, Reach, Templated};
pub use replacement::Replacement;

const EVERY_FILE: &str = "**";
pub const FILE_PLACEHOLDER: &str = "{file}";
pub const ROOT_PLACEHOLDER: &str = "{root}";
pub const VARIANT_PLACEHOLDER: &str = "{variant}";

#[derive(Clone, Copy, Debug)]
pub struct Preset {
	pub cache: CacheRule,
	pub description: &'static str,
	pub env: &'static [&'static str],
	pub file: PresetFile,
	pub fix: bool,
	pub hint: Option<&'static str>,
	pub judge: PresetJudge,
	pub lane: Option<&'static str>,
	pub name: &'static str,
	pub network: bool,
	pub option: &'static [&'static str],
	pub program: Option<&'static str>,
	pub replaces: &'static [Replacement],
	pub slot: Option<u32>,
	pub stage: Stage,
	pub subject: Subject,
	pub unit: PresetUnit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PresetUnit {
	File,
	Folder,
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
	pub folder_set: &'input BTreeSet<PathBuf>,
	pub option_map: &'input BTreeMap<String, toml::Value>,
	pub project: &'input ProjectView<'input>,
	pub read: &'input dyn Fn(&Path) -> Option<String>,
	pub target: Option<&'input [String]>,
}

impl Preset {
	pub(crate) fn kind(&self, input: &PresetInput<'_>) -> Result<Kind, String> {
		self.judge.kind(input)
	}

	pub(crate) fn reach(&self, input: &PresetInput<'_>) -> PresetReach {
		self.judge.reach(&self.file, input)
	}

	#[must_use]
	pub fn unit_rule(&self) -> UnitRule {
		match self.unit {
			PresetUnit::File => UnitRule::File,
			PresetUnit::Folder => {
				let tool = self.judge.tool();
				UnitRule::Directory(UnitFolder {
					marker_list: tool.map_or_else(Vec::new, |found| found.config_list.clone()),
					rule: tool.map_or_default(|found| found.start),
				})
			}
			PresetUnit::Project => UnitRule::Project,
		}
	}
}

impl PresetReach {
	pub(crate) fn every_file() -> Self {
		Self {
			input_list: vec![EVERY_FILE.to_owned()],
			..Self::default()
		}
	}
}

impl<'input> PresetInput<'input> {
	#[must_use]
	pub fn config_argument(&self) -> Option<String> {
		self.config.map(tool_argv::rooted)
	}

	pub(crate) const fn in_folder(&self, folder: &'input Path) -> Self {
		Self {
			directory: folder,
			..*self
		}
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

use std::collections::BTreeSet;

use finding::Parser;

use crate::check_value::CheckValue;
use crate::config_name::ConfigName;
use crate::preset::exclude_given::ExcludeGiven;
use crate::preset::preset_section::PresetSection;
use crate::{DirectoryRule, FileArgument, FormatAnswer, PresetUnit};

#[derive(Debug)]
pub(crate) struct PresetTool {
	pub answer: FormatAnswer,
	pub argument: Vec<String>,
	pub command: Vec<String>,
	pub config_flag: Option<String>,
	pub config_given: bool,
	pub config_list: Vec<ConfigName>,
	pub config_word: Vec<String>,
	pub exclude_given: Option<ExcludeGiven>,
	pub file_argument: FileArgument,
	pub file_limit: Option<usize>,
	pub finding_exit: Vec<i32>,
	pub fix: Option<Vec<String>>,
	pub home: Vec<String>,
	pub is_format: bool,
	pub listing: Vec<String>,
	pub name: &'static str,
	pub optional_program: Vec<String>,
	pub package_env: Vec<String>,
	pub parser: Parser,
	pub pass_exit: Vec<i32>,
	pub program: Vec<String>,
	pub read_name_list: Vec<String>,
	pub start: DirectoryRule,
	pub target: Vec<String>,
	pub target_key: Vec<String>,
	pub warning_fails: bool,
}

impl PresetTool {
	pub(super) fn config_name_list(&self) -> Vec<&str> {
		unique(self.config_list.iter().map(ConfigName::name))
	}

	pub(super) fn new(name: &'static str, value: CheckValue, given: PresetSection) -> Self {
		let read_name_list = unique(
			given
				.config
				.iter()
				.map(ConfigName::name)
				.chain(given.also_read.iter().map(String::as_str)),
		)
		.into_iter()
		.map(str::to_owned)
		.collect();
		let start_of_unit = if given.unit == Some(PresetUnit::Folder) {
			DirectoryRule::Outermost
		} else {
			DirectoryRule::Root
		};
		let is_format = value.format.is_some();
		Self {
			answer: given.answer,
			argument: value.argument.unwrap_or_default(),
			command: value.command.or(value.format).unwrap_or_default(),
			config_flag: given.config_flag,
			config_given: given.config_given,
			config_list: given.config,
			config_word: given.config_word,
			exclude_given: given.exclude_given,
			file_argument: if given.copied {
				FileArgument::Folder
			} else {
				FileArgument::Append
			},
			file_limit: (value.file.is_some() && value.batch != Some(true)).then_some(1),
			finding_exit: value.finding_exit.unwrap_or_default(),
			fix: value.fix,
			home: given.home,
			is_format,
			listing: given.listing,
			name,
			optional_program: given.optional_program,
			package_env: given.package_env,
			parser: value.parser.unwrap_or_default(),
			pass_exit: value.pass_exit.unwrap_or_else(|| vec![0_i32]),
			program: value.program.unwrap_or_default(),
			read_name_list,
			start: given.start.unwrap_or(start_of_unit),
			target: value.target.unwrap_or_default(),
			target_key: given.target_key,
			warning_fails: value.warning_fails.unwrap_or_default(),
		}
	}
}

fn unique<'name>(name_list: impl Iterator<Item = &'name str>) -> Vec<&'name str> {
	name_list.collect::<BTreeSet<_>>().into_iter().collect()
}

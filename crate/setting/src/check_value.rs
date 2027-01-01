use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use finding::Parser;

use crate::check_table::CheckTable;
use crate::entry::Entry;
use crate::input_value::InputValue;
use crate::parser_reader::parser;
use crate::path_choice::PathChoice;
use crate::project_view::ProjectView;
use crate::value_reader::{
	cache, command, env_map, exit_list, marker, name_list, pass_env_list, slot, stage, variant_list,
};
use crate::{CacheRule, SettingError, Stage};

#[derive(Clone, Debug)]
pub(crate) struct CheckValue {
	pub after: Option<Vec<String>>,
	pub argument: Option<Vec<String>>,
	pub batch: Option<bool>,
	pub cache: Option<CacheRule>,
	pub command: Option<Vec<String>>,
	pub config: Option<PathBuf>,
	pub description: Option<String>,
	pub directory: Option<PathBuf>,
	pub enable: Option<bool>,
	pub env: BTreeMap<String, String>,
	pub exclude: Option<PathChoice>,
	pub file: Option<PathChoice>,
	pub finding_exit: Option<Vec<i32>>,
	pub fix: Option<Vec<String>>,
	pub format: Option<Vec<String>>,
	pub hint: Option<String>,
	pub input: Option<InputValue>,
	pub lane: Option<String>,
	pub marker: Option<String>,
	pub network: Option<bool>,
	pub parser: Option<Parser>,
	pub pass_env: Option<Vec<String>>,
	pub pass_exit: Option<Vec<i32>>,
	pub preset: Option<String>,
	pub program: Option<Vec<String>>,
	pub slot: Option<u32>,
	pub stage: Option<Stage>,
	pub target: Option<Vec<String>>,
	pub timeout: Option<Duration>,
	pub variant: Option<Vec<Vec<String>>>,
	pub warning_fails: Option<bool>,
}

impl CheckValue {
	pub(crate) fn read(
		table: &CheckTable<'_>,
		view: &ProjectView<'_>,
	) -> Result<Self, SettingError> {
		Ok(Self {
			after: table.read("after", name_list)?,
			argument: table.read("argument", Entry::string_list)?,
			batch: table.read("batch", Entry::boolean)?,
			cache: table.read("cache", cache)?,
			command: table.read("command", command)?,
			config: table.read("config", |entry| entry.outside_path(view))?,
			description: table.read("description", Entry::text)?,
			directory: table.read("directory", Entry::path)?,
			enable: table.read("enable", Entry::boolean)?,
			env: env_map(&table.env_map)?,
			exclude: table.read("exclude", PathChoice::of_exclude)?,
			file: table.read("file", PathChoice::of_file)?,
			finding_exit: table.read("finding_exit", exit_list)?,
			fix: table.read("fix", command)?,
			format: table.read("format", command)?,
			hint: table.read("hint", Entry::text)?,
			input: table.read("input", InputValue::read)?,
			lane: table.read("lane", Entry::text)?,
			marker: table.read("marker", marker)?,
			network: table.read("network", Entry::boolean)?,
			parser: table.read("parser", parser)?,
			pass_env: table.read("pass_env", pass_env_list)?,
			pass_exit: table.read("pass_exit", exit_list)?,
			preset: table.read("preset", Entry::text)?,
			program: table.read("program", name_list)?,
			slot: table.read("slot", slot)?,
			stage: table.read("stage", stage)?,
			target: table.read("target", Entry::string_list)?,
			timeout: table.read("timeout", Entry::duration)?,
			variant: table.read("variant", variant_list)?,
			warning_fails: table.read("warning_fails", Entry::boolean)?,
		})
	}
}

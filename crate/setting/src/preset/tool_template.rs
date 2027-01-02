use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::slice;

use crate::config_table::ConfigTable;
use crate::preset::follower;
use crate::preset::preset_tool::PresetTool;
use crate::preset::tool_argv::{OPTION_END, STDIN, ToolArgv, rooted};
use crate::{ArgvGroup, CommandGroup, Kind, PresetInput, ToolCommand, ToolFormat};

struct FoundConfig {
	path: PathBuf,
	table: ConfigTable,
}

#[derive(Clone, Copy)]
pub(super) struct ToolTemplate<'tool> {
	tool: &'tool PresetTool,
}

impl<'tool> ToolTemplate<'tool> {
	pub(super) fn argv(
		self,
		input: &PresetInput<'_>,
		before: &[String],
		end: &[String],
	) -> Vec<String> {
		let asked = self.asked_config(input);
		let config = input.config.map(Path::to_path_buf).or_else(|| {
			Some(
				asked
					.as_ref()
					.filter(|_| self.tool.config_given)?
					.path
					.clone(),
			)
		});
		let table = asked.map_or(ConfigTable::Absent, |found| found.table);
		let exclude = self
			.tool
			.exclude_given
			.as_ref()
			.map_or_else(Vec::new, |given| given.word_list(&table));
		ToolArgv::new(input, before)
			.option(
				self.tool.config_flag.as_deref(),
				config.as_deref().map(rooted),
			)
			.with(&exclude)
			.with(self.target(input, &table))
			.argument(&self.tool.argument)
			.with(end)
			.done()
	}

	fn asked_config(self, input: &PresetInput<'_>) -> Option<FoundConfig> {
		let asks_config = self.tool.config_given
			|| self.tool.exclude_given.is_some()
			|| !self.tool.target_key.is_empty();
		if !asks_config {
			return None;
		}
		if let Some(path) = input.config {
			let text = (input.read)(path)?;
			let table = self
				.tool
				.config_list
				.iter()
				.find(|name| path.ends_with(&name.path))
				.map_or_else(
					|| ConfigTable::read(path, &text, None),
					|name| name.table_in(&text),
				);
			return Some(FoundConfig {
				path: path.to_path_buf(),
				table,
			});
		}
		input
			.directory
			.ancestors()
			.find_map(|directory| self.config_in(input, directory))
	}

	pub(super) fn command(self, input: &PresetInput<'_>) -> ToolCommand {
		let line = |at: &PresetInput<'_>| CommandGroup {
			argv: self.words(at, &self.tool.command),
			directory: at.directory.to_path_buf(),
			fix: self.tool.fix.as_ref().map(|fix| self.words(at, fix)),
		};
		let own = line(input);
		ToolCommand {
			argv_group_list: input
				.folder_set
				.iter()
				.map(|folder| line(&input.in_folder(folder)))
				.filter(|group| group.argv != own.argv || group.fix != own.fix)
				.collect(),
			argv: own.argv,
			config_name_list: self.tool.read_name_list.clone(),
			config_path_list: self.config_path_list(input),
			file_argument: self.tool.file_argument,
			file_limit: self.tool.file_limit,
			finding_exit_list: self.tool.finding_exit.clone(),
			fix: own.fix,
			home_config_list: self.tool.home.clone(),
			listing: self.tool.listing.clone(),
			optional_program_list: self.tool.optional_program.clone(),
			package_env: self.tool.package_env.clone(),
			parser: self.tool.parser.clone(),
			pass_exit_list: self.tool.pass_exit.clone(),
			program_list: self.tool.program.clone(),
			warning_fails: self.tool.warning_fails,
			..ToolCommand::default()
		}
	}

	fn config_in(self, input: &PresetInput<'_>, directory: &Path) -> Option<FoundConfig> {
		let mut without_table = None;
		for name in &self.tool.config_list {
			let path = directory.join(&name.path);
			let Some(text) = (input.read)(&path) else {
				continue;
			};
			let found = FoundConfig {
				table: name.table_in(&text),
				path,
			};
			if found.table.is_there() {
				return Some(found);
			}
			without_table = without_table.or(Some(found));
		}
		without_table.filter(|_| self.tool.config_given)
	}

	fn config_path_list(self, input: &PresetInput<'_>) -> Vec<PathBuf> {
		let mut known_set = BTreeSet::new();
		self.read_path_list(input)
			.into_iter()
			.chain(
				input
					.folder_set
					.iter()
					.flat_map(|folder| self.read_path_list(&input.in_folder(folder))),
			)
			.filter(|path| known_set.insert(path.clone()))
			.collect()
	}

	pub(super) fn format(self, input: &PresetInput<'_>) -> ToolFormat {
		let argv = self.words(input, &self.tool.command);
		let group_list: Vec<ArgvGroup> = input
			.folder_set
			.iter()
			.map(|folder| ArgvGroup {
				argv: self.words(&input.in_folder(folder), &self.tool.command),
				ask_argv: None,
				directory: folder.clone(),
			})
			.collect();
		ToolFormat {
			answer: self.tool.answer.clone(),
			argv_group_list: if group_list.iter().all(|group| group.argv == argv) {
				Vec::new()
			} else {
				group_list
			},
			argv,
			config_name_list: self.tool.read_name_list.clone(),
			config_path_list: self.config_path_list(input),
			home_config_list: self.tool.home.clone(),
			listing: self.tool.listing.clone(),
			program_list: self.tool.program.clone(),
			stdin: self.tool.command.last().is_some_and(|word| word == STDIN),
			..ToolFormat::default()
		}
	}

	pub(super) const fn new(tool: &'tool PresetTool) -> Self {
		Self { tool }
	}

	fn read_path_list(self, input: &PresetInput<'_>) -> Vec<PathBuf> {
		let usable = PresetInput {
			config: input.config.filter(|_| self.tool.config_flag.is_some()),
			..*input
		};
		let given = usable.config.map(Path::to_path_buf).or_else(|| {
			self.tool
				.config_given
				.then(|| self.asked_config(&usable))
				.flatten()
				.map(|found| found.path)
		});
		given
			.into_iter()
			.chain(follower::path_list(self.tool.name, &usable))
			.collect()
	}

	fn target<'word>(self, input: &PresetInput<'word>, table: &ConfigTable) -> &'word [String]
	where
		'tool: 'word,
	{
		match input.target {
			Some(given) => given,
			None if table.names(&self.tool.target_key) => &[],
			None => &self.tool.target,
		}
	}

	fn words(self, input: &PresetInput<'_>, command: &[String]) -> Vec<String> {
		match command {
			[before @ .., last] if last == OPTION_END || last == STDIN => {
				self.argv(input, before, slice::from_ref(last))
			}
			_ => self.argv(input, command, &[]),
		}
	}
}

pub(super) fn template(tool: &PresetTool, input: &PresetInput<'_>) -> Result<Kind, String> {
	let name_list = tool.config_name_list();
	follower::verify(tool.name, input, &name_list)?;
	for folder in input.folder_set {
		follower::verify(tool.name, &input.in_folder(folder), &name_list)?;
	}
	Ok(if tool.is_format {
		Kind::Format(ToolTemplate::new(tool).format(input))
	} else {
		Kind::Command(ToolTemplate::new(tool).command(input))
	})
}

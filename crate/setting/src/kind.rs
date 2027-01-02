use std::path::PathBuf;

use finding::Parser;
use policy::Policy;

use crate::FILE_PLACEHOLDER;

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
	Command(ToolCommand),
	Format(ToolFormat),
	Policy(Policy),
	Test(TestRule),
}

impl Kind {
	pub(crate) fn is_given_file(&self) -> bool {
		let Self::Command(command) = self else {
			return false;
		};
		command
			.argv_group_list
			.iter()
			.map(|group| &group.argv)
			.chain(&command.variant_list)
			.chain([&command.argv])
			.flatten()
			.any(|argument| argument == FILE_PLACEHOLDER)
	}
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ArgvGroup {
	pub argv: Vec<String>,
	pub ask_argv: Option<Vec<String>>,
	pub directory: PathBuf,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CommandGroup {
	pub argv: Vec<String>,
	pub directory: PathBuf,
	pub fix: Option<Vec<String>>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum FileArgument {
	#[default]
	Append,
	Folder,
	Placeholder,
	Unused,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ToolCommand {
	pub argv: Vec<String>,
	pub argv_group_list: Vec<CommandGroup>,
	pub compiles: bool,
	pub config_name_list: Vec<String>,
	pub config_path_list: Vec<PathBuf>,
	pub file_argument: FileArgument,
	pub file_limit: Option<usize>,
	pub finding_exit_list: Vec<i32>,
	pub fix: Option<Vec<String>>,
	pub home_config_list: Vec<String>,
	pub listing: Vec<String>,
	pub optional_program_list: Vec<String>,
	pub outside_list: Vec<PathBuf>,
	pub package_env: Vec<String>,
	pub parser: Parser,
	pub pass_exit_list: Vec<i32>,
	pub program_list: Vec<String>,
	pub rewritten_name_list: Vec<String>,
	pub variant_list: Vec<Vec<String>>,
	pub warning_fails: bool,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ToolFormat {
	pub argv: Vec<String>,
	pub argv_group_list: Vec<ArgvGroup>,
	pub ask_argv: Option<Vec<String>>,
	pub beside: bool,
	pub config_name_list: Vec<String>,
	pub config_path_list: Vec<PathBuf>,
	pub home_config_list: Vec<String>,
	pub list_argv: Option<Vec<String>>,
	pub listing: Vec<String>,
	pub program_list: Vec<String>,
	pub stdin: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TestRule {
	pub argument_list: Vec<String>,
	pub config: Option<PathBuf>,
	pub coverage: Option<CoverageRule>,
	pub outside_list: Vec<PathBuf>,
	pub profile: Option<String>,
	pub program_list: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CoverageRule {
	pub function: f64,
	pub line: f64,
	pub region: f64,
}

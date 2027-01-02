use std::path::PathBuf;
use std::time::Duration;

use clap::builder::NonEmptyStringValueParser;
use clap::{Args, ValueEnum, value_parser};
use setting::Stage;

use crate::check_candidate::check_candidate;
use crate::duration_argument::duration_argument;

#[derive(Args, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RunArgument {
	#[command(flatten)]
	pub action: ActionArgument,
	#[command(flatten)]
	pub config: ConfigArgument,
	#[command(flatten)]
	pub format: FormatArgument,
	#[command(flatten)]
	pub output: OutputArgument,
	#[command(flatten)]
	pub refused: RefusedArgument,
	#[command(flatten)]
	pub selection: SelectionArgument,
	#[command(flatten)]
	pub target: TargetArgument,
}

#[derive(Args, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ActionArgument {
	#[arg(
		long,
		overrides_with = "no_fail_fast",
		display_order = 21,
		help = "end at the first KO, not 5s after it"
	)]
	pub fail_fast: bool,
	#[arg(
		long,
		display_order = 14,
		help = "repair what can be repaired, then check again"
	)]
	pub fix: bool,
	#[arg(
		short = 'j',
		long = "jobs",
		value_name = "N",
		value_parser = value_parser!(u32).range(1_i64..),
		display_order = 22,
		help = "processor slots of this run"
	)]
	pub job_count: Option<u32>,
	#[arg(
		long,
		alias = "dry-run",
		conflicts_with = "fix",
		display_order = 15,
		help = "say what would run and why, run nothing"
	)]
	pub plan: bool,
	#[arg(
		long,
		value_name = "DURATION",
		value_parser = duration_argument,
		display_order = 24,
		help = "time limit per check, such as 90s or 5m; without it 9m without a sign of life"
	)]
	pub timeout: Option<Duration>,
	#[arg(
		long,
		value_name = "DURATION",
		value_parser = duration_argument,
		display_order = 24,
		help = "end before this time, such as 100s; the next call goes on from there"
	)]
	pub within: Option<Duration>,
}

#[derive(Args, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ConfigArgument {
	#[arg(
		long = "config",
		value_name = "PATH",
		display_order = 20,
		help = "settings to use instead of the check.toml of the root; also CHECK_CONFIG=path"
	)]
	pub path: Option<PathBuf>,
}

#[derive(Args, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct FormatArgument {
	#[arg(long = "format", hide = true, help = "only checks that format")]
	pub is_only: bool,
}

#[derive(Args, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct OutputArgument {
	#[arg(
		long,
		display_order = 25,
		help = "print 1 JSON document on stdout, nothing else"
	)]
	pub json: bool,
	#[arg(
		short,
		long,
		display_order = 26,
		help = "every row, reasons, processes"
	)]
	pub verbose: bool,
}

#[derive(Args, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RefusedArgument {
	#[arg(long, hide = true, alias = "all-files", help = "refused, see --full")]
	pub all: bool,
	#[arg(long, hide = true, help = "refused, see --force")]
	pub no_cache: bool,
	#[arg(
		long,
		hide = true,
		overrides_with = "fail_fast",
		help = "go on to the end after a KO"
	)]
	pub no_fail_fast: bool,
}

#[derive(Args, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct SelectionArgument {
	#[arg(
		long = "file",
		alias = "files",
		value_name = "PATH",
		conflicts_with = "full",
		display_order = 16,
		help = "only what this file or folder can affect, repeatable"
	)]
	pub file_list: Vec<PathBuf>,
	#[arg(
		long,
		display_order = 13,
		help = "run again even when the result is stored"
	)]
	pub force: bool,
	#[arg(
		long,
		conflicts_with = "base",
		display_order = 12,
		help = "every file, not only what the branch touched"
	)]
	pub full: bool,
	#[arg(
		value_name = "NAME",
		add = check_candidate(),
		help = "only these checks, whatever their stage"
	)]
	pub name_list: Vec<String>,
	#[arg(
		long,
		display_order = 23,
		help = "leave out checks that need the network"
	)]
	pub offline: bool,
	#[arg(
		long = "skip",
		value_name = "NAME",
		value_delimiter = ',',
		add = check_candidate(),
		display_order = 10,
		help = "leave checks out: a or a,b, repeatable; also CHECK_SKIP=a,b"
	)]
	pub skip_list: Vec<String>,
	#[arg(
		long,
		alias = "hook-stage",
		value_name = "STAGE",
		hide_possible_values = true,
		display_order = 11,
		help = "highest stage to run: commit, push (default) or manual"
	)]
	pub stage: Option<StageChoice>,
}

#[derive(Args, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct TargetArgument {
	#[arg(
		long,
		value_name = "REV",
		value_parser = NonEmptyStringValueParser::new(),
		display_order = 17,
		help = "compare with the merge base of this revision"
	)]
	pub base: Option<String>,
	#[arg(
		long,
		value_name = "REV",
		value_parser = NonEmptyStringValueParser::new(),
		conflicts_with = "staged",
		display_order = 19,
		help = "judge a commit instead of the worktree"
	)]
	pub commit: Option<String>,
	#[arg(
		long,
		display_order = 18,
		help = "judge the index instead of the worktree"
	)]
	pub staged: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
pub(crate) enum StageChoice {
	#[value(alias = "pre-commit")]
	Commit,
	Manual,
	#[value(alias = "pre-push")]
	Push,
}

impl From<StageChoice> for Stage {
	fn from(choice: StageChoice) -> Self {
		match choice {
			StageChoice::Commit => Self::Commit,
			StageChoice::Manual => Self::Manual,
			StageChoice::Push => Self::Push,
		}
	}
}

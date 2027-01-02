use std::ffi::OsString;
use std::path::PathBuf;
use std::time::Duration;

use clap::builder::PossibleValuesParser;
use clap::builder::TypedValueParser as _;
use clap::{Arg, ArgAction, Args, Parser, Subcommand};
use hook::HookEvent;

use crate::check_candidate::check_candidate;
use crate::duration_argument::duration_argument;
use crate::run_argument::{ConfigArgument, RunArgument};

const AFTER_HELP: &str = "\
`OK 3|0/3 CACHE 11 SKIP 1`: passed|failed/run, CACHE proven before, SKIP not concerned, WAIT left for the next call
exit, the first that fits:
  129 130 143 stopped by a signal, 64 usage, 78 bad or missing check.toml
  73 no temporary folder, or the file is there already, 74 cannot write
  1 a check or the dev shell failed, 69 a program, the network or a run is missing
  71 git or the system failed, 75 not finished: call it again, 0 passed
more of a failure: check report --all
why a check runs: check --plan";

#[derive(Debug, Parser)]
#[command(
	args_conflicts_with_subcommands = true,
	after_help = AFTER_HELP,
	mut_subcommand("report", |report| report.arg(report_json()))
)]
pub(crate) struct Cli {
	#[command(subcommand)]
	pub command: Option<Command>,
	#[command(flatten)]
	pub run: RunArgument,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
	#[command(about = "trace a check once, list the files it reads and does not declare")]
	Audit(AuditArgument),
	#[command(about = "stored results, snapshots and dev shells: size and cleanup")]
	Cache {
		#[command(subcommand)]
		command: Option<CacheCommand>,
	},
	#[command(flatten)]
	Core(cli_core::Command),
	#[command(subcommand, about = "git hooks that run check")]
	Hook(HookCommand),
	#[command(
		about = "write a check.toml for this repository, never over an existing one",
		after_help = "hooks of .pre-commit-config.yaml become checks, their files and exclude stay word for word: { regex = '..' }"
	)]
	Init(InitArgument),
	#[command(about = "checks of check.toml: name, stage, unit, preset or command")]
	List(ListArgument),
	#[command(about = "print the JSON schema of check.toml, for the editor")]
	Schema,
}

#[derive(Args, Clone, Debug)]
pub(crate) struct AuditArgument {
	#[command(flatten)]
	pub config: ConfigArgument,
	#[arg(value_name = "NAME", add = check_candidate(), help = "check to trace")]
	pub name: String,
}

#[derive(Clone, Copy, Debug, Subcommand)]
pub(crate) enum CacheCommand {
	#[command(about = "remove what no running check holds")]
	Clean {
		#[arg(
			long,
			value_name = "DURATION",
			value_parser = duration_argument,
			help = "only what was not used for this long, such as 7d"
		)]
		older_than: Option<Duration>,
	},
	#[command(about = "size and age per repository, the default")]
	Status,
}

#[derive(Clone, Debug, Subcommand)]
pub(crate) enum HookCommand {
	#[command(about = "write the git hooks, a hook already there runs first")]
	Install(InstallArgument),
	#[command(about = "run the checks of a git hook, called by the hook itself")]
	Run {
		#[command(flatten)]
		config: ConfigArgument,
		#[arg(
			value_name = "EVENT",
			value_parser = PossibleValuesParser::new(HookEvent::list().map(HookEvent::name))
				.try_map(|name| HookEvent::from_name(&name).ok_or("unknown event")),
			help = "git hook"
		)]
		event: HookEvent,
		#[arg(
			last = true,
			value_name = "ARGS",
			help = "arguments git gave to the hook"
		)]
		argument_list: Vec<OsString>,
	},
	#[command(about = "say which git hooks run check")]
	Status,
	#[command(about = "remove the git hooks, restore the ones that were there")]
	Uninstall,
}

#[derive(Args, Clone, Debug)]
pub(crate) struct InitArgument {
	#[arg(
		long,
		value_name = "PATH",
		help = "write this file instead of the check.toml of the root"
	)]
	pub config: Option<PathBuf>,
	#[arg(long, help = "print the file, write nothing")]
	pub print: bool,
}

#[derive(Args, Clone, Debug)]
pub(crate) struct InstallArgument {
	#[command(flatten)]
	pub config: ConfigArgument,
	#[arg(
		long = "for",
		value_name = "FILE",
		hide = true,
		help = "only when this file lies here, the dev shell of a flake gives it"
	)]
	pub shell_file: Option<PathBuf>,
}

#[derive(Args, Clone, Debug)]
pub(crate) struct ListArgument {
	#[command(flatten)]
	pub config: ConfigArgument,
	#[arg(long, help = "print 1 JSON document on stdout, nothing else")]
	pub json: bool,
	#[arg(long, help = "every preset with its program, used here or not")]
	pub preset: bool,
}

impl Cli {
	pub(crate) const fn wants_json(&self) -> bool {
		match &self.command {
			None => self.run.output.json,
			Some(Command::List(argument)) => argument.json,
			Some(Command::Schema) => true,
			Some(_) => false,
		}
	}
}

fn report_json() -> Arg {
	Arg::new("json")
		.long("json")
		.action(ArgAction::SetTrue)
		.conflicts_with("list")
		.help("print the stored report.json, 1 JSON document on stdout")
}

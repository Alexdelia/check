use std::env::{args_os, var_os, vars_os};
use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use app::{AppId, Context, DefaultRunSetting, Exit, session_launcher_after, unaugmented};
use capture::System;
use clap::{Args, Parser, Subcommand, ValueEnum};
use engine::{
	CutRule, EngineHost, HookRequest, Output, RunOption, RunRequest, THEME, TypedScope, run,
	run_hook,
};
use environment::Caller;
use hook::HookEvent;
use launcher::{FileLimit, LAUNCHER, WatchStep};
use plan::{CheckChoice, PlanOption};
use proc::UninheritedEnv;
use setting::Stage;
use shell::environment_word;
use ui::{OutputOption, Theme};
use workspace::{BaseRule, CacheFolder, OpenRequest, SettingRequest, Target};

const APP: AppId = AppId {
	about: "one run of the engine, for its tests",
	env_prefix: "CHECK",
	name: "check",
	scope: None,
	version: "0.0.0",
};
const CONFIG_VARIABLE: &str = "CHECK_CONFIG";
const SHOWN_THEME: &Theme = &THEME;
const STANDARD_INPUT: &str = "/dev/stdin";
const TEST_LIMIT: Duration = Duration::from_secs(100);

#[derive(Debug, Parser)]
struct Cli {
	#[command(subcommand)]
	command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
	Hook {
		event: String,
		argument_list: Vec<OsString>,
	},
	Run(RunArgument),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, ValueEnum)]
enum Flag {
	FailFast,
	Fix,
	Force,
	Formats,
	Full,
	Json,
	Offline,
	Plan,
	Staged,
	Verbose,
}

#[derive(Args, Debug)]
struct RunArgument {
	#[arg(long)]
	base: Option<String>,
	#[arg(long)]
	commit: Option<String>,
	#[arg(long)]
	config: Option<PathBuf>,
	#[arg(long)]
	file: Vec<String>,
	flag_list: Vec<Flag>,
	#[arg(long)]
	jobs: Option<u32>,
	#[arg(long)]
	name: Vec<String>,
	#[arg(long)]
	stage: Option<String>,
	#[arg(long)]
	timeout: Option<u64>,
	#[arg(long)]
	wait: Option<u64>,
	#[arg(long)]
	within: Option<u64>,
}

impl RunArgument {
	fn cut_rule(&self) -> CutRule {
		CutRule {
			after_failure: if self.has(Flag::FailFast) {
				Some(Duration::ZERO)
			} else {
				self.wait.map(Duration::from_millis)
			},
			limit: self.within.map(Duration::from_millis),
		}
	}

	fn has(&self, flag: Flag) -> bool {
		self.flag_list.contains(&flag)
	}

	fn output(&self) -> Output {
		if self.has(Flag::Plan) {
			Output::Plan {
				json: self.has(Flag::Json),
			}
		} else if self.has(Flag::Json) {
			Output::Json
		} else {
			Output::Report
		}
	}

	fn request(&self) -> RunRequest {
		RunRequest {
			fix: self.has(Flag::Fix),
			open: OpenRequest {
				base: match &self.base {
					Some(revision) => BaseRule::Revision(revision.clone()),
					None if self.has(Flag::Staged) => BaseRule::Head,
					None => BaseRule::Configured,
				},
				is_forced: false,
				is_full: self.has(Flag::Full),
				setting: SettingRequest {
					is_hook: false,
					typed: self.config.clone(),
					variable: var_os(CONFIG_VARIABLE).map(PathBuf::from),
				},
				target: self.target(),
			},
			option: PlanOption {
				choice: if self.has(Flag::Formats) {
					CheckChoice::Format
				} else {
					CheckChoice::Every
				},
				force: self.has(Flag::Force),
				full: self.has(Flag::Full),
				name_list: self.name.clone(),
				offline: self.has(Flag::Offline),
				path_list: self.file.iter().map(PathBuf::from).collect(),
				skip_list: Vec::new(),
				stage: match self.stage.as_deref() {
					Some("commit") => Stage::Commit,
					Some("manual") => Stage::Manual,
					_ => Stage::Push,
				},
			},
			run: RunOption {
				cut: self.cut_rule(),
				job_count: self.jobs,
				output: self.output(),
				timeout: Some(self.timeout.map_or(TEST_LIMIT, Duration::from_millis)),
				verbose: self.has(Flag::Verbose),
			},
			typed: TypedScope {
				file_list: self.file.clone(),
				has_stage: self.stage.is_some(),
			},
		}
	}

	fn target(&self) -> Target {
		match &self.commit {
			Some(revision) => Target::Commit(revision.clone()),
			None if self.has(Flag::Staged) => Target::Index(None),
			None => Target::Worktree,
		}
	}
}

fn main() -> ExitCode {
	let word_list: Vec<OsString> = args_os().collect();
	if let Some(exit) = environment_word(&word_list, vars_os()) {
		return ExitCode::from(exit);
	}
	let step = WatchStep::default();
	if let Some(exit) = session_launcher_after(APP, SHOWN_THEME, LAUNCHER, &word_list, step) {
		return ExitCode::from(exit);
	}
	app::main::<Cli, _>(
		APP,
		UninheritedEnv::NONE,
		SHOWN_THEME,
		&DefaultRunSetting,
		unaugmented,
		|cli, argument_list, option, context| {
			performed(&cli.command, argument_list, option, context)
		},
	)
}

fn performed(
	command: &Command,
	argument_list: &[OsString],
	option: OutputOption,
	context: Context<'_>,
) -> Exit {
	let Ok(directory) = &context.env.cwd else {
		return Exit::OsError;
	};
	let caller = Caller {
		directory: directory.clone(),
		variable_map: vars_os().collect(),
		..Caller::default()
	};
	let Ok(Some(cache)) = CacheFolder::find(&caller) else {
		return Exit::Usage;
	};
	let running = (context.binary)().ok();
	let host = EngineHost {
		cache: &cache,
		caller: &caller,
		capture: &System,
		file_limit: Some(FileLimit::raised()),
		has_terminal: false,
		running: running.as_ref(),
		started: Duration::ZERO,
	};
	match command {
		Command::Hook {
			event,
			argument_list: hook_argument_list,
		} => {
			let Some(known) = HookEvent::from_name(event) else {
				return Exit::Usage;
			};
			let request = HookRequest {
				argument_list: hook_argument_list.clone(),
				event: known,
				setting: SettingRequest::default(),
				stdin: if known == HookEvent::PrePush {
					fs::read(STANDARD_INPUT).unwrap_or_default()
				} else {
					Vec::new()
				},
			};
			run_hook(&host, &request, argument_list, option, context)
		}
		Command::Run(argument) => run(&host, &argument.request(), argument_list, option, context),
	}
}

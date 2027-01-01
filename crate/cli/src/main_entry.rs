use std::env::{args_os, vars_os};
use std::ffi::OsString;
use std::process::ExitCode;

use app::{AppId, session_launcher_after};
use cli_core::proc::UninheritedEnv;
use clock::SystemClock;
use launcher::{LAUNCHER, WatchStep};
use shell::environment_word;
use ui::Theme;
use ui::run_dir::RunScopeName;

use crate::command::Cli;
use crate::dispatch::dispatch;
use crate::json_refusal::json_refusal;
use crate::target_runner::target_runner;
use crate::value_tip::value_tip_refusal;
use crate::worktree_scope::WorktreeScope;

pub(crate) const APP: AppId = AppId {
	about: "run the checks of check.toml on what the branch touched, results are stored by content",
	env_prefix: "CHECK",
	name: "check",
	scope: Some(RunScopeName {
		any_flag: "--any-worktree",
		noun: "worktree",
	}),
	version: env!("CARGO_PKG_VERSION"),
};
pub(crate) const THEME: &Theme = &engine::THEME;

pub fn main_entry() -> ExitCode {
	let argument_list: Vec<OsString> = args_os().collect();
	if let Some(exit) = environment_word(&argument_list, vars_os()) {
		return ExitCode::from(exit);
	}
	let step = WatchStep::default();
	if let Some(exit) = session_launcher_after(APP, THEME, LAUNCHER, &argument_list, step) {
		return ExitCode::from(exit);
	}
	let clock = SystemClock::start();
	let ended = target_runner(APP, THEME, &argument_list)
		.or_else(|| json_refusal(APP, THEME, &argument_list))
		.or_else(|| value_tip_refusal(APP, &argument_list));
	if let Some(exit) = ended {
		return ExitCode::from(exit);
	}
	cli_core::main::<Cli, _>(
		APP,
		UninheritedEnv::NONE,
		THEME,
		&WorktreeScope,
		|cli, typed, option, context| dispatch(&cli, clock, typed, option, context),
	)
}

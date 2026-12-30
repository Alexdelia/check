use std::ffi::OsString;
use std::path::PathBuf;

use app::{Context, Exit};
use clock::{Clock as _, SystemClock};
use engine::{EngineHost, Output, RunOption, RunRequest, TypedScope, open_file_limit};
use plan::PlanOption;
use setting::Stage;
use ui::OutputOption;
use workspace::{BaseRule, CacheFolder, OpenRequest, Target};

use crate::failure::Failure;
use crate::housekeeping::Housekeeping;
use crate::misplaced_word::misplaced_word;
use crate::process_host::ProcessHost;
use crate::project_root::{ProjectRoot, SettingSource};
use crate::refused_option::refused_option;
use crate::run_argument::RunArgument;
use crate::screen::Screen;
use crate::unknown_name::{unknown_name, unknown_skip};
use crate::user_setting::UserSetting;

const SKIP_VARIABLE: &str = "CHECK_SKIP";

pub(crate) fn run_command(
	run: &RunArgument,
	host: &ProcessHost,
	clock: SystemClock,
	argument_list: &[OsString],
	option: OutputOption,
	mut context: Context<'_>,
) -> Exit {
	let (cache, mut request) = match prepared(run, host, argument_list) {
		Ok(prepared) => prepared,
		Err(failure) => return Screen::new(&mut context, option, run.output.json).failed(&failure),
	};
	let user = UserSetting::of(context.env).unwrap_or_default();
	request.run.job_count = request.run.job_count.or(user.job_count);
	let housekeeping = Housekeeping::before_run(&cache, clock.now(), user.cache_retention);
	let engine_host = EngineHost {
		cache: &cache,
		caller: &host.caller,
		capture: host.capture,
		open_file_limit: open_file_limit(),
		running: host.running.as_ref(),
		started: clock.elapsed(),
	};
	let exit = engine::run(
		&engine_host,
		&request,
		argument_list,
		option,
		context.reborrowed(),
	);
	housekeeping.done(host, &context);
	exit
}

pub(crate) fn request(
	run: &RunArgument,
	path_list: Vec<PathBuf>,
	variable_list: Vec<String>,
) -> RunRequest {
	RunRequest {
		fix: run.action.fix,
		open: opened(run),
		option: PlanOption {
			force: run.selection.force,
			full: run.selection.full,
			name_list: run.selection.name_list.clone(),
			offline: run.selection.offline,
			path_list,
			skip_list: [run.selection.skip_list.clone(), variable_list].concat(),
			stage: run.selection.stage.map_or(Stage::Push, Stage::from),
		},
		run: RunOption {
			fail_fast: run.action.fail_fast,
			job_count: run.action.job_count,
			output: if run.action.plan {
				Output::Plan {
					json: run.output.json,
				}
			} else if run.output.json {
				Output::Json
			} else {
				Output::Report
			},
			timeout: run.action.timeout,
			verbose: run.output.verbose,
		},
		typed: TypedScope {
			file_list: run
				.selection
				.file_list
				.iter()
				.map(|path| path.display().to_string())
				.collect(),
			has_stage: run.selection.stage.is_some(),
		},
	}
}

fn opened(run: &RunArgument) -> OpenRequest {
	OpenRequest {
		base: match (&run.target.base, run.target.staged) {
			(Some(revision), _) => BaseRule::Revision(revision.clone()),
			(None, true) => BaseRule::Head,
			(None, false) => BaseRule::Configured,
		},
		target: match (&run.target.commit, run.target.staged) {
			(Some(revision), _) => Target::Commit(revision.clone()),
			(None, true) => Target::Index(None),
			(None, false) => Target::Worktree,
		},
	}
}

pub(crate) fn prepared(
	run: &RunArgument,
	host: &ProcessHost,
	argument_list: &[OsString],
) -> Result<(CacheFolder, RunRequest), Failure> {
	let typed = argument_list.get(1..).unwrap_or_default();
	if let Some(failure) =
		refused_option(run).or_else(|| misplaced_word(&run.selection.name_list, typed))
	{
		return Err(failure);
	}
	let variable_list = skipped_by_variable(host);
	let mut path_list = Vec::new();
	let names_nothing = run.selection.name_list.is_empty()
		&& run.selection.skip_list.is_empty()
		&& run.selection.file_list.is_empty()
		&& variable_list.is_empty();
	if !names_nothing {
		let root = ProjectRoot::find(host)?;
		verify_name(run, &variable_list, host, &root)?;
		path_list = run
			.selection
			.file_list
			.iter()
			.map(|path| root.inside(&host.caller.directory, path))
			.collect::<Result<_, _>>()?;
	}
	let cache = if run.target.staged || run.target.commit.is_some() {
		host.cache_for_commit()?
	} else {
		host.cache_or_nowhere()?
	};
	Ok((cache, request(run, path_list, variable_list)))
}

fn skipped_by_variable(host: &ProcessHost) -> Vec<String> {
	host.caller
		.variable(SKIP_VARIABLE)
		.map_or_default(|value| value.to_string_lossy().into_owned())
		.split(',')
		.map(str::trim)
		.filter(|name| !name.is_empty())
		.map(str::to_owned)
		.collect()
}

fn verify_name(
	run: &RunArgument,
	variable_list: &[String],
	host: &ProcessHost,
	root: &ProjectRoot,
) -> Result<(), Failure> {
	let source = match (&run.target.commit, run.target.staged) {
		(Some(revision), _) => SettingSource::Commit(revision.clone()),
		(None, true) => SettingSource::Index,
		(None, false) => SettingSource::Worktree,
	};
	let Ok(project) = root.setting(&source) else {
		return Ok(());
	};
	let check_list: Vec<String> = project
		.check_list
		.into_iter()
		.map(|check| check.name)
		.collect();
	unknown_name(
		&run.selection.name_list,
		&check_list,
		&host.caller.directory,
	)
	.or_else(|| unknown_skip(&run.selection.skip_list, variable_list, &check_list))
	.map_or(Ok(()), Err)
}

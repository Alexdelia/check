use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use app::{Context, Exit};
use clock::{Clock as _, SystemClock};
use engine::{CutRule, EngineHost, Output, RunOption, RunRequest, TypedScope};
use launcher::FileLimit;
use plan::{CheckChoice, PlanOption};
use setting::Stage;
use ui::OutputOption;
use workspace::{
	BaseRule, CacheFolder, FoundSetting, OpenRequest, ProjectPlace, SettingRequest, Target,
};

use crate::failure::Failure;
use crate::housekeeping::Housekeeping;
use crate::misplaced_word::misplaced_word;
use crate::process_host::ProcessHost;
use crate::refused_option::refused_option;
use crate::run_argument::RunArgument;
use crate::screen::Screen;
use crate::unknown_name::{KnownName, unknown_name, unknown_skip};
use crate::user_setting::UserSetting;

const AFTER_FAILURE: Duration = Duration::from_secs(5);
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
		file_limit: Some(FileLimit::raised()),
		has_terminal: host.has_terminal,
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
	setting: SettingRequest,
) -> RunRequest {
	RunRequest {
		fix: run.action.fix,
		open: opened(run, setting),
		option: PlanOption {
			choice: if run.format.is_only {
				CheckChoice::Format
			} else {
				CheckChoice::Every
			},
			force: run.selection.force,
			full: run.selection.full,
			name_list: run.selection.name_list.clone(),
			offline: run.selection.offline,
			path_list,
			skip_list: [run.selection.skip_list.clone(), variable_list].concat(),
			stage: run.selection.stage.map_or(Stage::Push, Stage::from),
		},
		run: RunOption {
			cut: cut_rule(run),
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

pub(crate) fn cut_rule(run: &RunArgument) -> CutRule {
	let goes_to_the_end = run.selection.full || run.selection.force || run.refused.no_fail_fast;
	CutRule {
		after_failure: if run.action.fail_fast {
			Some(Duration::ZERO)
		} else {
			(!goes_to_the_end).then_some(AFTER_FAILURE)
		},
		limit: run.action.within,
	}
}

fn opened(run: &RunArgument, setting: SettingRequest) -> OpenRequest {
	OpenRequest {
		base: match (&run.target.base, run.target.staged) {
			(Some(revision), _) => BaseRule::Revision(revision.clone()),
			(None, true) => BaseRule::Head,
			(None, false) => BaseRule::Configured,
		},
		is_forced: run.selection.force,
		is_full: run.selection.full,
		setting,
		target: match (&run.target.commit, run.target.staged) {
			(Some(revision), _) => Target::Commit(revision.clone()),
			(None, true) => Target::Index(None),
			(None, false) => Target::Worktree,
		},
	}
}

fn own_file(place: &ProjectPlace, directory: &Path, given: &Path) -> Result<PathBuf, Failure> {
	if given.as_os_str().is_empty() {
		return Err(Failure::usage("--file is given an empty path"));
	}
	place.own_path(&directory.join(given)).ok_or_else(|| {
		Failure::usage(format!(
			"'{given}' is outside of {root}",
			given = given.display(),
			root = place.root.display()
		))
	})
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
	let setting = host.setting_request(run.config.path.as_deref());
	let variable_list = skipped_by_variable(host);
	let mut path_list = Vec::new();
	let names_nothing = run.selection.name_list.is_empty()
		&& run.selection.skip_list.is_empty()
		&& run.selection.file_list.is_empty()
		&& variable_list.is_empty();
	if !names_nothing {
		let place = host.place(&setting)?;
		verify_name(run, &variable_list, host, &place)?;
		path_list = run
			.selection
			.file_list
			.iter()
			.map(|path| own_file(&place, &host.caller.directory, path))
			.collect::<Result<_, _>>()?;
	}
	let cache = if run.target.staged || run.target.commit.is_some() {
		host.cache_for_commit()?
	} else {
		host.cache_or_nowhere()?
	};
	Ok((cache, request(run, path_list, variable_list, setting)))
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
	place: &ProjectPlace,
) -> Result<(), Failure> {
	let typed = run.config.path.as_deref();
	let request = opened(run, host.setting_request(typed));
	let Ok(found) = FoundSetting::read(place, &host.caller.directory, &request) else {
		return Ok(());
	};
	let known = KnownName::new(host, typed, found);
	unknown_name(&run.selection.name_list, &known)
		.or_else(|| unknown_skip(&run.selection.skip_list, variable_list, &known))
		.map_or(Ok(()), Err)
}

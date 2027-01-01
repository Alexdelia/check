use std::cell::RefCell;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::fs::canonicalize;
use std::io;
use std::path::{Path, PathBuf};
use std::slice;
use std::sync::Arc;
use std::time::Duration;

use app::Exit;
use cli_core::once::Store;
use clock::{Clock as _, SystemClock};
use launcher::FileLimit;
use plan::{
	Block, CheckChoice, PlanOption, PlanRequest, PlanState, PlannedCheck, ReadyCheck, plan,
};
use setting::{Kind, Stage};
use tokio::runtime::Runtime;
use trace::{KEPT_FILE_COUNT, Supervisor, probe};
use verdict::{Subject, VerdictStore};
use workspace::{Host, OpenRequest, Opening, STORE_FOLDER, Workspace, open};

use super::audit_folder::AuditFolder;
use super::audit_notice::{nothing_to_trace, told, verify_end};
use super::declared_input::{AuditResult, DeclaredInput};
use super::traced_run::TracedRun;
use super::traced_step::TracedStep;
use crate::command::AuditArgument;
use crate::failure::Failure;
use crate::process_host::ProcessHost;
use crate::screen::Screen;
use crate::unknown_name::{KnownName, unknown_name};

const CARGO_LANE: &str = "cargo";
const PAUSE: Duration = Duration::from_millis(100);
const SHARE_OF_KEPT_FILE: u64 = 4;

pub(crate) fn audit_command(
	argument: &AuditArgument,
	host: &ProcessHost,
	clock: SystemClock,
	runtime: fn() -> io::Result<Runtime>,
	screen: &mut Screen<'_>,
) -> Result<Exit, Failure> {
	let name = argument.name.as_str();
	let request = host.worktree_request(argument.config.path.as_deref());
	verify_name(argument, host, &request)?;
	probe().map_err(|reason| {
		Failure::new(
			Exit::Unavailable,
			format!("cannot trace what {name} reads: {reason}"),
		)
	})?;
	let workspace = opened(host, &request, clock, runtime, screen)?;
	let planned = planned(name, host, clock, &workspace)?;
	let ready = match &planned.state {
		PlanState::Blocked(block) => return Err(blocked(name, block)),
		PlanState::Ready(ready) => ready,
		PlanState::Skipped(_) => return nothing_to_trace("no file matches", screen),
	};
	if matches!(planned.check.kind, Kind::Policy(_)) {
		return nothing_to_trace("the check runs no program", screen);
	}
	let parent = workspace.repository.temporary();
	let folder = AuditFolder::create(&parent, &ready.environment.link_list)
		.map_err(|error| Failure::at(&parent, &error))?;
	let root = canonicalize(&workspace.root).unwrap_or_else(|_| workspace.root.clone());
	let run = TracedRun {
		check: &planned.check,
		env_list: environment(&planned, ready, &folder, &root),
		folder: &folder,
		host,
		now: clock.now(),
		ready,
		root: &root,
		tree: &workspace.listing.tree,
	};
	let supervisor = Supervisor::open(folder.trace(), kept_file_count())
		.map_err(|error| Failure::at(folder.trace(), &error))?;
	let step = run.step(&supervisor);
	let judgment = runtime()
		.and_then(|started| started.block_on(run.judged(&step)))
		.map_err(|error| Failure::new(Exit::OsError, format!("cannot run {name}: {error}")))?;
	if let Some(error) = step.error.take() {
		return Err(Failure::new(
			Exit::OsError,
			format!("the trace of {name} is not usable: {error}"),
		));
	}
	if let Some(ended) = &judgment {
		verify_end(name, ended, screen)?;
	}
	told(name, &result(&planned, ready, &step), screen)
}

fn kept_file_count() -> usize {
	usize::try_from(FileLimit::raised().own.div_euclid(SHARE_OF_KEPT_FILE))
		.unwrap_or(usize::MAX)
		.min(KEPT_FILE_COUNT)
}

fn blocked(name: &str, block: &Block) -> Failure {
	match block {
		Block::MissingFile(path) => {
			Failure::new(Exit::Config, format!("{name}: {path} does not exist"))
		}
		Block::MissingProgram(program_list) => Failure::new(
			Exit::Unavailable,
			format!(
				"{name}: not on the PATH: {list}",
				list = program_list.join(", ")
			),
		),
		Block::Shell => Failure::new(Exit::Code(1), "the dev shell does not build")
			.with_command(&["check", name]),
	}
}

fn declared(planned: &PlannedCheck, ready: &ReadyCheck) -> DeclaredInput {
	let subject_set: BTreeSet<PathBuf> = ready
		.run_list
		.iter()
		.filter_map(|unit| match &unit.subject {
			Subject::File(path) => Some(path.clone()),
			Subject::Directory(_) | Subject::Project => None,
		})
		.collect();
	let is_part = |path: &Path| {
		let name = path.to_string_lossy();
		ready
			.record
			.part_map
			.keys()
			.any(|part| part.split_once(' ').is_some_and(|(_, given)| given == name))
	};
	let shared_set = ready
		.input_set
		.iter()
		.filter(|path| !subject_set.contains(*path) || is_part(path))
		.cloned()
		.collect();
	let is_format = matches!(planned.check.kind, Kind::Format(_));
	DeclaredInput {
		own_set: if is_format {
			BTreeSet::new()
		} else {
			subject_set
		},
		shared_set,
	}
}

fn environment(
	planned: &PlannedCheck,
	ready: &ReadyCheck,
	folder: &AuditFolder,
	root: &Path,
) -> Vec<(OsString, OsString)> {
	let target = (planned.check.lane.as_deref() == Some(CARGO_LANE))
		.then(|| ("CARGO_TARGET_DIR".into(), folder.target().into()));
	ready
		.environment
		.variable_list(&folder.place(root))
		.into_iter()
		.chain(target)
		.collect()
}

fn opened(
	host: &ProcessHost,
	request: &OpenRequest,
	clock: SystemClock,
	runtime: fn() -> io::Result<Runtime>,
	screen: &mut Screen<'_>,
) -> Result<Workspace, Failure> {
	let told = RefCell::new(screen);
	let source = Host {
		cache: host.cache()?,
		caller: &host.caller,
		capture: host.capture,
		has_terminal: host.has_terminal,
		notice: &|text| {
			let _: Option<()> = told.borrow_mut().notice(text).ok();
		},
		pause: &|| {
			runtime()?.block_on(clock.sleep(PAUSE));
			Ok(())
		},
		running: None,
		shell_built_after: None,
		store: Path::new(STORE_FOLDER),
	};
	match open(&source, request)? {
		Opening::Pinned(pinned) => Err(Failure::usage(format!(
			"this project pins {program}, run the audit with it",
			program = pinned.program.display()
		))),
		Opening::Ready(workspace) => Ok(*workspace),
	}
}

fn planned(
	name: &str,
	host: &ProcessHost,
	clock: SystemClock,
	workspace: &Workspace,
) -> Result<PlannedCheck, Failure> {
	let store = VerdictStore::new(Store::open_with_clock(
		&workspace.cache.verdict(),
		Arc::new(clock),
	));
	let found = plan(&PlanRequest {
		caller: &workspace.caller,
		capture: host.capture,
		now: clock.now(),
		option: &PlanOption {
			choice: CheckChoice::Every,
			force: true,
			full: true,
			name_list: vec![name.to_owned()],
			offline: false,
			path_list: Vec::new(),
			skip_list: Vec::new(),
			stage: Stage::Manual,
		},
		store: &store,
		workspace,
	})
	.map_err(|error| Failure::new(Exit::OsError, error.to_string()))?;
	found
		.check_list
		.into_iter()
		.find(|planned| planned.check.name == name)
		.ok_or_else(|| Failure::usage(format!("no check is named '{name}'")))
}

fn result(planned: &PlannedCheck, ready: &ReadyCheck, step: &TracedStep<'_>) -> AuditResult {
	let compared = declared(planned, ready).compared(&step.read_list.take());
	if planned.check.recorded {
		compared.of_recorded(planned.check.counted.as_ref())
	} else {
		compared
	}
}

fn verify_name(
	argument: &AuditArgument,
	host: &ProcessHost,
	request: &OpenRequest,
) -> Result<(), Failure> {
	let found = host.found_setting(request)?;
	let known = KnownName::new(host, argument.config.path.as_deref(), found);
	unknown_name(slice::from_ref(&argument.name), &known).map_or(Ok(()), Err)
}

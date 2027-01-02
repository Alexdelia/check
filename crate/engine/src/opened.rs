use std::collections::BTreeSet;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use app::Exit;
use clock::Clock;
use environment::Caller;
use jiff::Timestamp;
use once::Store;
use plan::{PlanOption, PlanRequest, PlannedCheck, Scope, plan};
use proc::Interrupt;
use setting::Stage;
use tokio::runtime::Runtime;
use verdict::VerdictStore;
use workspace::{CacheFolder, Host, PinnedOpening, STORE_FOLDER, Workspace, open};

use crate::hook_difference::HookDifference;
use crate::long_capture::LongCapture;
use crate::lost_hook_warning::lost_hook_warning;
use crate::pinned::PINNED_VARIABLE;
use crate::run_error::RunError;
use crate::toolchain_step::RefusedMap;
use crate::{EngineHost, RunRequest};

const RETRY: Duration = Duration::from_millis(100);

#[derive(Debug)]
pub(crate) struct Opened {
	pub check_list: Vec<Arc<PlannedCheck>>,
	pub disabled_list: Vec<String>,
	pub is_forced: bool,
	pub is_offline: bool,
	pub listed: Timestamp,
	pub refused_map: RefusedMap,
	pub scope: Scope,
	pub store: VerdictStore,
	pub warning_list: Vec<String>,
	pub workspace: Arc<Workspace>,
}

#[derive(Debug)]
pub(crate) enum Opening {
	Pinned(PinnedOpening),
	Ready(Box<Opened>),
}

#[derive(Clone)]
pub(crate) struct ProjectSource {
	cache: CacheFolder,
	caller: Arc<Caller>,
	capture: &'static LongCapture,
	clock: Arc<dyn Clock>,
	has_terminal: bool,
	running: Option<PathBuf>,
	runtime: fn() -> io::Result<Runtime>,
}

impl ProjectSource {
	fn by_hand(&self, request: &RunRequest, workspace: &Workspace) -> Vec<String> {
		if request.open.setting.is_hook {
			return Vec::new();
		}
		let difference = HookDifference::of(workspace).map(|difference| difference.warning());
		lost_hook_warning(self.capture.base(), workspace)
			.or(difference)
			.into_iter()
			.collect()
	}

	pub(crate) fn interrupt(&self) -> Option<Interrupt> {
		self.capture.interrupt()
	}

	pub(crate) fn new(
		host: &EngineHost<'_>,
		clock: Arc<dyn Clock>,
		runtime: fn() -> io::Result<Runtime>,
	) -> Self {
		Self {
			cache: host.cache.clone(),
			caller: Arc::new(host.caller.clone()),
			capture: LongCapture::of_process(host.capture, host.lowered_limit(), runtime),
			clock,
			has_terminal: host.has_terminal,
			running: host.running.cloned(),
			runtime,
		}
	}

	pub(crate) fn opening(
		&self,
		request: &RunRequest,
		notice: &dyn Fn(&str),
	) -> Result<Opening, RunError> {
		let listed = self.clock.now();
		let host = Host {
			cache: self.cache.clone(),
			caller: &self.caller,
			capture: self.capture,
			has_terminal: self.has_terminal,
			notice,
			pause: &|| self.pause(),
			running: self.running.clone(),
			shell_built_after: self.shell_built_after(request),
			store: Path::new(STORE_FOLDER),
		};
		let workspace: Arc<Workspace> = match open(&host, &request.open)? {
			workspace::Opening::Pinned(pinned) => return Ok(Opening::Pinned(pinned)),
			workspace::Opening::Ready(workspace) => Arc::from(workspace),
		};
		let now = self.clock.now();
		let store = VerdictStore::new(Store::open_with_clock(
			&self.cache.verdict(),
			Arc::clone(&self.clock),
		));
		let plan = plan(&PlanRequest {
			caller: &workspace.caller,
			capture: self.capture.base(),
			now,
			option: &request.option,
			store: &store,
			workspace: &workspace,
		})
		.map_err(|error| refused(&error))?;
		let warning_list = [
			workspace.warning_list.as_slice(),
			&plan.warning_list,
			self.by_hand(request, &workspace).as_slice(),
		]
		.concat();
		Ok(Opening::Ready(Box::new(Opened {
			check_list: plan.check_list.into_iter().map(Arc::new).collect(),
			disabled_list: disabled_list(&workspace, &request.option),
			refused_map: RefusedMap::new(),
			is_forced: request.option.force,
			is_offline: request.option.offline,
			listed,
			scope: plan.scope,
			store,
			warning_list: told_once(warning_list),
			workspace,
		})))
	}

	fn pause(&self) -> io::Result<()> {
		(self.runtime)()?.block_on(self.clock.sleep(RETRY));
		Ok(())
	}

	pub(crate) fn reopened(mut self, request: &RunRequest) -> Result<Opened, RunError> {
		drop(
			Arc::make_mut(&mut self.caller)
				.variable_map
				.insert(PINNED_VARIABLE.into(), "1".into()),
		);
		match self.opening(request, &|_| {})? {
			Opening::Pinned(pinned) => Err(RunError::new(
				Exit::Unavailable,
				format!(
					"the repair changed the pinned program to {program}",
					program = pinned.program.display()
				),
			)),
			Opening::Ready(opened) => Ok(*opened),
		}
	}

	fn shell_built_after(&self, request: &RunRequest) -> Option<SystemTime> {
		let is_built_by_parent = self
			.caller
			.variable(PINNED_VARIABLE)
			.is_some_and(|value| !value.is_empty());
		(request.option.force && !is_built_by_parent)
			.then(|| SystemTime::try_from(self.clock.now()).ok())
			.flatten()
	}
}

fn disabled_list(workspace: &Workspace, option: &PlanOption) -> Vec<String> {
	if option.name_list.is_empty() && option.stage != Stage::Message {
		workspace.project.disabled_list.clone()
	} else {
		Vec::new()
	}
}

fn refused(error: &io::Error) -> RunError {
	let exit = if error.kind() == ErrorKind::InvalidInput {
		Exit::Usage
	} else {
		Exit::OsError
	};
	RunError {
		help: (exit == Exit::Usage && error.to_string().starts_with("no check is named"))
			.then(|| "check list".to_owned()),
		..RunError::new(exit, error.to_string())
	}
}

fn told_once(warning_list: Vec<String>) -> Vec<String> {
	warning_list
		.into_iter()
		.collect::<BTreeSet<_>>()
		.into_iter()
		.collect()
}

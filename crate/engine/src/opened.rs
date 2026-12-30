use std::collections::BTreeSet;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use app::Exit;
use clock::Clock;
use environment::Caller;
use jiff::Timestamp;
use once::Store;
use plan::{PlanRequest, PlannedCheck, Scope, plan};
use proc::Interrupt;
use tokio::runtime::Runtime;
use verdict::VerdictStore;
use workspace::{CacheFolder, Host, Workspace, open};

use crate::long_capture::LongCapture;
use crate::pinned::PINNED_VARIABLE;
use crate::run_error::RunError;
use crate::{EngineHost, RunRequest};

const RETRY: Duration = Duration::from_millis(100);

#[derive(Debug)]
pub(crate) struct Opened {
	pub check_list: Vec<Arc<PlannedCheck>>,
	pub is_forced: bool,
	pub listed: Timestamp,
	pub scope: Scope,
	pub store: VerdictStore,
	pub warning_list: Vec<String>,
	pub workspace: Arc<Workspace>,
}

#[derive(Debug)]
pub(crate) enum Opening {
	Pinned(PathBuf),
	Ready(Box<Opened>),
}

#[derive(Clone)]
pub(crate) struct ProjectSource {
	cache: CacheFolder,
	caller: Arc<Caller>,
	capture: &'static LongCapture,
	clock: Arc<dyn Clock>,
	running: Option<PathBuf>,
	runtime: fn() -> io::Result<Runtime>,
}

impl ProjectSource {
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
			capture: LongCapture::of_process(host.capture, runtime),
			clock,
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
			notice,
			pause: &|| self.pause(),
			running: self.running.clone(),
			shell_built_after: self.shell_built_after(request),
		};
		let workspace = match open(&host, &request.open)? {
			workspace::Opening::Pinned(program) => return Ok(Opening::Pinned(program)),
			workspace::Opening::Ready(workspace) => Arc::from(workspace),
		};
		let now = self.clock.now();
		let store = VerdictStore::new(Store::open_with_clock(
			&self.cache.verdict(),
			Arc::clone(&self.clock),
		));
		let plan = plan(&PlanRequest {
			caller: &self.caller,
			capture: self.capture.base(),
			now,
			option: &request.option,
			store: &store,
			workspace: &workspace,
		})
		.map_err(|error| refused(&error))?;
		Ok(Opening::Ready(Box::new(Opened {
			check_list: plan.check_list.into_iter().map(Arc::new).collect(),
			is_forced: request.option.force,
			listed,
			scope: plan.scope,
			store,
			warning_list: told_once(&workspace.warning_list, &plan.warning_list),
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
			Opening::Pinned(program) => Err(RunError::new(
				Exit::Unavailable,
				format!(
					"the repair changed the pinned program to {program}",
					program = program.display()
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

fn refused(error: &io::Error) -> RunError {
	let exit = if error.kind() == ErrorKind::InvalidInput {
		Exit::Usage
	} else {
		Exit::Unavailable
	};
	RunError {
		help: (exit == Exit::Usage && error.to_string().starts_with("no check is named"))
			.then(|| "check list".to_owned()),
		..RunError::new(exit, error.to_string())
	}
}

fn told_once(workspace: &[String], plan: &[String]) -> Vec<String> {
	workspace
		.iter()
		.chain(plan)
		.collect::<BTreeSet<_>>()
		.into_iter()
		.cloned()
		.collect()
}

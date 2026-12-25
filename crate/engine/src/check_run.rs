use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::env;
use std::io;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::thread::available_parallelism;

use capture::{LocalFuture, on_thread};
use pipeline::MachineBudget;
use proc::Session;
use tokio::sync::{OnceCell, Semaphore};
use tree::WorktreeListing;
use ui::{Notice, prose};

use crate::check_end::Warning;
use crate::message::message;
use crate::opened::Opened;
use crate::private_folder::{CheckFolder, PrivateFolder};
use crate::ref_name::RefName;
use crate::relisting::{Relisting, Turn};
use crate::workplace::PlaceChoice;
use crate::{EngineHost, RunOption};

pub const TARGET_RUNNER: &str = "target-runner";
const TRACER: &str = "strace";

pub(crate) struct CheckRun<'run> {
	pub budget: MachineBudget,
	pub disk: Relisting<WorktreeListing>,
	pub executing: Cell<usize>,
	pub folder: OnceCell<Arc<PrivateFolder>>,
	pub folder_count: Cell<usize>,
	pub folder_parent: PathBuf,
	pub host: &'run EngineHost<'run>,
	pub is_cache_told: Cell<bool>,
	pub is_failed_fast: Cell<bool>,
	pub job_count: u32,
	pub lane_set: RefCell<BTreeSet<PathBuf>>,
	pub opened: &'run Opened,
	pub option: RunOption,
	pub permit: Semaphore,
	pub permit_count: usize,
	pub place: PlaceChoice,
	pub queue: Semaphore,
	pub ref_name: RefName<'run>,
	pub runner: Vec<String>,
	pub session: &'run Session<'run>,
	pub snapshot_change: Relisting<Vec<PathBuf>>,
	pub turn: Rc<Turn>,
	pub warned: RefCell<BTreeSet<String>>,
	pub warning_list: RefCell<Vec<String>>,
}

impl<'run> CheckRun<'run> {
	pub(crate) fn check_folder<'call>(
		&'call self,
		link_list: &'call [PathBuf],
	) -> LocalFuture<'call, io::Result<CheckFolder>> {
		Box::pin(async move {
			let folder = Arc::clone(self.private_folder().await?);
			let number = self.folder_count.get().saturating_add(1);
			self.folder_count.set(number);
			let known = link_list.to_vec();
			on_thread(move || CheckFolder::create(folder.path(), number, &known)).await?
		})
	}

	pub(crate) fn finish(self) -> LocalFuture<'run, ()> {
		let folder = self.folder;
		let place = self.place;
		Box::pin(async move {
			let _: Option<()> = on_thread(move || {
				drop(place);
				drop(folder);
			})
			.await
			.ok();
		})
	}

	pub(crate) fn new(
		session: &'run Session<'run>,
		host: &'run EngineHost<'run>,
		opened: &'run Opened,
		option: RunOption,
		folder_parent: PathBuf,
		ref_name: RefName<'run>,
	) -> Self {
		let job_count = option.job_count.unwrap_or_else(processor_count).max(1);
		let permit_count = usize::try_from(job_count)
			.unwrap_or(usize::MAX)
			.min(Semaphore::MAX_PERMITS);
		let turn = Rc::new(Turn::default());
		Self {
			budget: MachineBudget::open_with_clock(
				&opened.workspace.cache.slot(),
				job_count,
				session.clock().detached(),
			),
			disk: Relisting::new(&turn),
			executing: Cell::new(0),
			folder: OnceCell::new(),
			folder_count: Cell::new(0),
			folder_parent,
			host,
			is_cache_told: Cell::new(false),
			is_failed_fast: Cell::new(false),
			job_count,
			lane_set: RefCell::default(),
			opened,
			option,
			permit: Semaphore::new(permit_count),
			permit_count,
			place: PlaceChoice::default(),
			queue: Semaphore::new(1),
			ref_name,
			runner: host.running.map_or_default(|program| {
				vec![program.display().to_string(), TARGET_RUNNER.to_owned()]
			}),
			session,
			snapshot_change: Relisting::new(&turn),
			turn,
			warned: RefCell::default(),
			warning_list: RefCell::default(),
		}
	}

	fn private_folder(&self) -> LocalFuture<'_, io::Result<&Arc<PrivateFolder>>> {
		Box::pin(self.folder.get_or_try_init(async || {
			let parent = self.folder_parent.clone();
			on_thread(move || PrivateFolder::create(&parent).map(Arc::new)).await?
		}))
	}

	pub(crate) fn private_path(&self) -> Option<PathBuf> {
		self.folder.get().map(|folder| folder.path().to_path_buf())
	}

	pub(crate) fn ticket(&self) -> u64 {
		self.turn.next()
	}

	pub(crate) fn tracer(&self) -> Option<PathBuf> {
		let search_path = self.host.caller.variable("PATH")?;
		env::split_paths(search_path)
			.map(|folder| folder.join(TRACER))
			.find(|path| path.is_file())
	}

	pub(crate) fn warn_cache(&self, error: &io::Error) {
		if !self.is_cache_told.replace(true) {
			self.warn_once(&Warning::unwritable(error));
		}
	}

	pub(crate) fn warn_once(&self, warning: &Warning) {
		if !self.warned.borrow_mut().insert(warning.message.clone()) {
			return;
		}
		self.warning_list.borrow_mut().push(warning.message.clone());
		let prose = prose!("{}", message(&warning.message));
		match &warning.help {
			Some(help) => {
				self.session
					.warn_with_help(None, prose, prose!("{}", message(help)));
			}
			None => self.session.warn(None, prose),
		}
	}

	pub(crate) fn warn_run(&self, notice: &Notice) {
		self.session.warn(None, notice.clone());
	}
}

fn processor_count() -> u32 {
	available_parallelism().map_or(1, |count| u32::try_from(count.get()).unwrap_or(u32::MAX))
}

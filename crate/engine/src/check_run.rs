use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::io;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::thread::available_parallelism;

use capture::{LocalFuture, on_thread};
use proc::Session;
use tokio::sync::{OnceCell, Semaphore};
use tree::WorktreeListing;
use ui::{Notice, prose};

use crate::check_end::Warning;
use crate::company::Company;
use crate::compiled_source::CompiledSource;
use crate::message::message;
use crate::open_file::OpenFileShare;
use crate::opened::Opened;
use crate::private_folder::{CheckFolder, PrivateFolder};
use crate::project_file_share::ProjectFileShare;
use crate::ref_name::RefName;
use crate::relisting::{Relisting, Turn};
use crate::slot_budget::SlotBudget;
use crate::unowned_change::UnownedChange;
use crate::workplace::{PlaceChoice, PlaceKind};
use crate::{EngineHost, RunOption};

pub const TARGET_RUNNER: &str = "target-runner";
const TRACER: &str = "strace";

pub(crate) struct CheckRun<'run> {
	pub check_count: usize,
	pub company: Company,
	pub compiled: RefCell<BTreeMap<String, CompiledSource>>,
	pub disk: Relisting<WorktreeListing>,
	pub executing: Cell<usize>,
	pub folder: OnceCell<Arc<PrivateFolder>>,
	pub folder_count: Cell<usize>,
	pub folder_parent: PathBuf,
	pub host: &'run EngineHost<'run>,
	pub is_cache_told: Cell<bool>,
	pub is_failed_fast: Cell<bool>,
	pub lane_set: RefCell<BTreeSet<PathBuf>>,
	pub opened: &'run Opened,
	pub option: RunOption,
	pub permit: Semaphore,
	pub permit_count: usize,
	pub place: PlaceChoice,
	pub project_file: ProjectFileShare,
	pub ref_name: RefName<'run>,
	pub runner: Vec<String>,
	pub session: &'run Session<'run>,
	pub slot: SlotBudget,
	pub snapshot_company: Company,
	pub snapshot_listing: Relisting<WorktreeListing>,
	pub turn: Rc<Turn>,
	pub unowned: RefCell<UnownedChange>,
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

	pub(crate) const fn company(&self, kind: PlaceKind) -> &Company {
		match kind {
			PlaceKind::Snapshot => &self.snapshot_company,
			PlaceKind::StandIn | PlaceKind::Worktree => &self.company,
		}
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
		let OpenFileShare {
			check_count,
			job_count,
		} = OpenFileShare::of(
			host.open_file_limit,
			option.job_count.unwrap_or_else(processor_count),
		);
		let permit_count = usize::try_from(job_count)
			.unwrap_or(usize::MAX)
			.min(Semaphore::MAX_PERMITS);
		let turn = Rc::new(Turn::default());
		Self {
			check_count,
			company: Company::default(),
			compiled: RefCell::default(),
			disk: Relisting::new(&turn),
			executing: Cell::new(0),
			folder: OnceCell::new(),
			folder_count: Cell::new(0),
			folder_parent,
			host,
			is_cache_told: Cell::new(false),
			is_failed_fast: Cell::new(false),
			lane_set: RefCell::default(),
			opened,
			option,
			permit: Semaphore::new(permit_count),
			permit_count,
			place: PlaceChoice::default(),
			project_file: ProjectFileShare::default(),
			ref_name,
			runner: host.running.map_or_default(|program| {
				vec![program.display().to_string(), TARGET_RUNNER.to_owned()]
			}),
			session,
			slot: SlotBudget::new(&opened.workspace.cache.slot(), job_count, session.clock()),
			snapshot_company: Company::default(),
			snapshot_listing: Relisting::new(&turn),
			turn,
			unowned: RefCell::default(),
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

	pub(crate) fn tell_unowned(&self) {
		let message_list = self.unowned.borrow().message_list();
		for text in message_list {
			self.warn_once(&Warning::new(text));
		}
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
